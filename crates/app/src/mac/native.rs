//! AppKit and Carbon.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{c_long, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSBitmapImageRep,
    NSDeviceRGBColorSpace, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSWorkspace,
};
use objc2_foundation::{
    NSActivityOptions, NSBundle, NSError, NSObject, NSProcessInfo, NSSize, NSString, NSURL,
    ns_string,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
    UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use spotium_engine::util::tray_template_rgba;

use super::{Inbox, News, Shown};
use crate::keys::{self, Chord};
use crate::state::options::SHORTCUTS;

/// The Spotify app, to the Mac.
pub const SPOTIFY: &str = "com.spotify.client";
/// The status item's icon, in points. Drawn at twice that.
const ICON: usize = 18;

/// Quit was chosen, so the window that is asked to close really is to.
static QUITTING: AtomicBool = AtomicBool::new(false);
static SHOULD_TERMINATE: OnceLock<Imp> = OnceLock::new();
/// Whether [`QUITTING`] can be relied on.
static KNOWS_QUIT: AtomicBool = AtomicBool::new(false);

thread_local! {
    static TARGET: OnceCell<Retained<Target>> = const { OnceCell::new() };
    static PLAYING: Cell<bool> = const { Cell::new(false) };
}

/// A window that hides must be one that can come back and an app that can
/// still be quit; without that it closes as it always did.
pub fn may_close() -> bool {
    !KNOWS_QUIT.load(Ordering::Relaxed) || QUITTING.swap(false, Ordering::Relaxed)
}

define_class!(
    /// What the menus' items are sent to.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Arc<Inbox>]
    struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: Option<&AnyObject>) {
            self.ivars().send(News::Pressed("toggle"));
        }

        #[unsafe(method(next:))]
        fn next(&self, _sender: Option<&AnyObject>) {
            self.ivars().send(News::Pressed("next"));
        }

        #[unsafe(method(previous:))]
        fn previous(&self, _sender: Option<&AnyObject>) {
            self.ivars().send(News::Pressed("previous"));
        }

        #[unsafe(method(show:))]
        fn show(&self, _sender: Option<&AnyObject>) {
            self.ivars().send(News::Pressed("show"));
        }

        #[unsafe(method(mini:))]
        fn mini(&self, _sender: Option<&AnyObject>) {
            self.ivars().send(News::Mini);
        }
    }

    // SAFETY: the method has the protocol's signature.
    unsafe impl UNUserNotificationCenterDelegate for Target {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn clicked(
            &self,
            _center: &UNUserNotificationCenter,
            _response: &UNNotificationResponse,
            done: &block2::DynBlock<dyn Fn()>,
        ) {
            self.ivars().send(News::Pressed("show"));
            done.call(());
        }
    }
);

impl Target {
    fn new(mtm: MainThreadMarker, inbox: &Arc<Inbox>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Arc::clone(inbox));
        // SAFETY: NSObject's init, on a fresh allocation with its ivars set.
        unsafe { msg_send![super(this), init] }
    }
}

fn add(mtm: MainThreadMarker, menu: &NSMenu, title: &str, action: Sel, target: &AnyObject) {
    // SAFETY: the selectors are `Target`'s, which take the sender, or
    // `terminate:` of the application.
    let item = unsafe {
        let title = NSString::from_str(title);
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &title,
            Some(action),
            ns_string!(""),
        );
        item.setTarget(Some(target));
        item
    };
    menu.addItem(&item);
}

/// Play or pause, next and previous.
fn add_controls(mtm: MainThreadMarker, menu: &NSMenu, target: &Target, playing: bool) {
    let toggle = if playing { "Pause" } else { "Play" };
    add(mtm, menu, toggle, sel!(toggle:), target);
    add(mtm, menu, "Next", sel!(next:), target);
    add(mtm, menu, "Previous", sel!(previous:), target);
}

/// Made for each press on the Dock icon. The system adds its own items.
extern "C-unwind" fn dock_menu(
    _delegate: *mut AnyObject,
    _selector: Sel,
    _app: *mut AnyObject,
) -> *mut NSMenu {
    let made = MainThreadMarker::new().and_then(|mtm| {
        let target = TARGET.with(|target| target.get().cloned())?;
        let menu = NSMenu::new(mtm);
        add_controls(mtm, &menu, &target, PLAYING.get());
        Some(menu)
    });
    made.map_or(ptr::null_mut(), Retained::autorelease_return)
}

/// Notes that the app is quitting, then lets winit answer as it does.
extern "C-unwind" fn should_terminate(
    delegate: *mut AnyObject,
    selector: Sel,
    app: *mut AnyObject,
) -> usize {
    QUITTING.store(true, Ordering::Relaxed);
    let Some(winit) = SHOULD_TERMINATE.get() else {
        return 1;
    };
    // SAFETY: the implementation this one took the place of, which has the
    // signature AppKit gives `applicationShouldTerminate:`.
    unsafe {
        let winit: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
            std::mem::transmute(*winit);
        winit(delegate, selector, app)
    }
}

/// winit owns the application's delegate and has to: the two things it does
/// not do are added to its class.
fn extend_delegate(app: &NSApplication) {
    let Some(delegate) = app.delegate() else {
        log::warn!("the application has no delegate: closing the window quits");
        return;
    };
    let delegate: &AnyObject = AsRef::<AnyObject>::as_ref(&*delegate);
    let class = delegate.class();
    if !class.responds_to(sel!(applicationDockMenu:)) {
        let menu: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut NSMenu =
            dock_menu;
        // SAFETY: the class lives as long as the process, and the encoding is
        // the function's: an object, from self, _cmd and an object.
        let added = unsafe {
            let menu: Imp = std::mem::transmute(menu);
            let class = ptr::from_ref::<AnyClass>(class).cast_mut();
            objc2::ffi::class_addMethod(class, sel!(applicationDockMenu:), menu, c"@@:@".as_ptr())
        };
        if !added.as_bool() {
            log::warn!("the Dock menu could not be added");
        }
    }
    let Some(method) = class.instance_method(sel!(applicationShouldTerminate:)) else {
        log::warn!("quitting cannot be told from closing: closing the window quits");
        return;
    };
    if SHOULD_TERMINATE.set(method.implementation()).is_ok() {
        let answer: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
            should_terminate;
        // SAFETY: the same signature as the implementation it replaces.
        unsafe {
            method.set_implementation(std::mem::transmute::<
                extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
                Imp,
            >(answer));
        }
        KNOWS_QUIT.store(true, Ordering::Relaxed);
    }
}

pub struct Native {
    bar: Option<Retained<NSStatusItem>>,
    awake: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    keys: HotKeys,
    /// Whether notifications can be sent: only from an app bundle.
    bundled: bool,
}

impl Native {
    pub fn start(inbox: &Arc<Inbox>) -> Self {
        let bundled = NSBundle::mainBundle().bundleIdentifier().is_some();
        if let Some(mtm) = MainThreadMarker::new() {
            let target = Target::new(mtm, inbox);
            if bundled {
                // Kept weakly there, and for good here.
                UNUserNotificationCenter::currentNotificationCenter()
                    .setDelegate(Some(ProtocolObject::from_ref(&*target)));
            }
            TARGET.with(|slot| slot.set(target)).ok();
            extend_delegate(&NSApplication::sharedApplication(mtm));
        }
        Self {
            bar: None,
            awake: None,
            keys: HotKeys::new(inbox),
            bundled,
        }
    }

    pub fn show(&mut self, before: &Shown, shown: &Shown) {
        PLAYING.set(shown.playing);
        if before.awake != shown.awake {
            self.stay_awake(shown.awake);
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if !shown.bar {
            if let Some(bar) = self.bar.take() {
                NSStatusBar::systemStatusBar().removeStatusItem(&bar);
            }
            return;
        }
        let bar = self.bar.get_or_insert_with(|| status_item(mtm));
        if let Some(menu) = bar_menu(mtm, shown) {
            bar.setMenu(Some(&menu));
        }
        if let Some(button) = bar.button(mtm) {
            let song = shown.song.as_deref().unwrap_or("Spotium");
            button.setToolTip(Some(&NSString::from_str(song)));
        }
    }

    /// The display may go dark, the music goes on.
    fn stay_awake(&mut self, on: bool) {
        let process = NSProcessInfo::processInfo();
        if let Some(activity) = self.awake.take() {
            // SAFETY: what `beginActivityWithOptions` returned, ended once.
            unsafe { process.endActivity(&activity) };
        }
        if on {
            self.awake = Some(process.beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiated,
                ns_string!("Playing music"),
            ));
        }
    }

    pub fn in_front(&self) -> bool {
        MainThreadMarker::new().is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
    }

    pub fn notify(&self, title: &str, body: &str) {
        if !self.bundled {
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // One identifier: the next song takes the last one's place.
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            ns_string!("song"),
            &content,
            None,
        );
        let asked = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            if granted.as_bool() {
                UNUserNotificationCenter::currentNotificationCenter()
                    .addNotificationRequest_withCompletionHandler(&request, None);
            }
        });
        // The Mac asks the listener the first time, and answers by itself after.
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &asked,
            );
    }

    /// Takes these shortcuts in place of the ones there were, and says which
    /// could not be had.
    pub fn shortcuts(&mut self, wanted: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        self.keys.set(wanted)
    }
}

pub fn wear(dark: Option<bool>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let appearance = dark.and_then(|dark| {
        // SAFETY: AppKit's own names, there as long as the process.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        NSAppearance::appearanceNamed(name)
    });
    NSApplication::sharedApplication(mtm).setAppearance(appearance.as_deref());
}

fn status_item(mtm: MainThreadMarker) -> Retained<NSStatusItem> {
    /// As wide as it is high.
    const SQUARE: f64 = -2.0;
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(SQUARE);
    if let Some(button) = item.button(mtm) {
        match icon() {
            Some(icon) => button.setImage(Some(&icon)),
            None => button.setTitle(ns_string!("♪")),
        }
    }
    item
}

fn icon() -> Option<Retained<NSImage>> {
    let size = ICON * 2;
    let mut pixels = tray_template_rgba(size);
    let side = isize::try_from(size).ok()?;
    let mut plane = pixels.as_mut_ptr();
    // SAFETY: `plane` is `side` rows of `side` pixels of four bytes, as it is
    // described. They are borrowed, so the image below takes a copy of them.
    let image = unsafe {
        let drawn = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            &raw mut plane,
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            side * 4,
            32,
        )?;
        let data = drawn.TIFFRepresentation()?;
        NSImage::initWithData(NSImage::alloc(), &data)?
    };
    image.setSize(NSSize::new(ICON as f64, ICON as f64));
    // The Mac draws it in the menu bar's own colour.
    image.setTemplate(true);
    Some(image)
}

fn bar_menu(mtm: MainThreadMarker, shown: &Shown) -> Option<Retained<NSMenu>> {
    let target = TARGET.with(|target| target.get().cloned())?;
    let menu = NSMenu::new(mtm);
    if let Some(song) = &shown.song {
        // Without an action, it is only text.
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(song));
        item.setEnabled(false);
        menu.addItem(&item);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
    }
    add_controls(mtm, &menu, &target, shown.playing);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add(mtm, &menu, "Mini Player", sel!(mini:), &target);
    add(mtm, &menu, "Open Spotium", sel!(show:), &target);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    let app = NSApplication::sharedApplication(mtm);
    add(mtm, &menu, "Quit Spotium", sel!(terminate:), &app);
    Some(menu)
}

// Links and the Spotify app

fn app_for(link: &str) -> Option<Retained<NSURL>> {
    let link = NSURL::URLWithString(&NSString::from_str(link))?;
    NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&link)
}

fn spotify() -> Option<Retained<NSURL>> {
    NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(SPOTIFY))
}

fn path(url: &NSURL) -> Option<String> {
    url.path().map(|path| path.to_string())
}

fn opens_spotify_links() -> bool {
    let own = path(&NSBundle::mainBundle().bundleURL());
    app_for("spotify:").and_then(|app| path(&app)) == own
}

pub fn look(inbox: &Inbox) {
    inbox.send(News::SpotifyLinks(opens_spotify_links()));
    inbox.send(News::SpotifyInstalled(spotify().is_some()));
}

/// Has Spotium open `spotify:` links, or the Spotify app again.
pub fn spotify_links(on: bool, inbox: &Inbox) {
    let bundle = NSBundle::mainBundle();
    let problem = |text: &str| {
        inbox.send(News::Refused(text.to_string()));
        inbox.send(News::SpotifyLinks(opens_spotify_links()));
    };
    let app = if on {
        bundle.bundleIdentifier().map(|_| bundle.bundleURL())
    } else {
        spotify()
    };
    let Some(app) = app else {
        problem(if on {
            "That works once Spotium is in the Applications folder"
        } else {
            "The Spotify app is not here to open its links"
        });
        return;
    };
    let (tell, told) = std::sync::mpsc::channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // Nobody listens any more after a minute.
        let _ = tell.send(error.is_null());
    });
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &app,
            ns_string!("spotify"),
            Some(&done),
        );
    // The Mac may ask the listener first.
    match told.recv_timeout(std::time::Duration::from_secs(60)) {
        Ok(true) => inbox.send(News::SpotifyLinks(opens_spotify_links())),
        _ => problem("The Mac did not change what opens Spotify links"),
    }
}

// Global shortcuts. AppKit has none that take the key from other apps, so
// these are Carbon's, which need no permission from the listener.

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

type EventHandler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: EventHandler,
        types: c_long,
        list: *const EventType,
        data: *mut c_void,
        reference: *mut *mut c_void,
    ) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: c_long,
        actual_size: *mut c_long,
        data: *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        reference: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(reference: *mut c_void) -> i32;
}

const SIGNATURE: u32 = u32::from_be_bytes(*b"spot");
const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");

extern "C" fn hot_key(_next: *mut c_void, event: *mut c_void, data: *mut c_void) -> i32 {
    /// eventNotHandledErr: somebody else's.
    const NOT_OURS: i32 = -9874;
    let mut id = HotKeyId::default();
    // SAFETY: `event` is the one being handled, and `id` has room for what
    // is asked for.
    let read = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            ptr::null_mut(),
            size_of::<HotKeyId>() as c_long,
            ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    let shortcut = SHORTCUTS.get(id.id as usize);
    let (0, SIGNATURE, Some((name, _))) = (read, id.signature, shortcut) else {
        return NOT_OURS;
    };
    // SAFETY: the inbox given with the handler, which is never freed.
    let inbox = unsafe { &*data.cast::<Inbox>() };
    inbox.send(News::Pressed(name));
    0
}

fn modifiers(chord: Chord) -> u32 {
    let bit = |on: bool, bit: u32| if on { 1 << bit } else { 0 };
    bit(chord.cmd, 8) | bit(chord.shift, 9) | bit(chord.alt, 11) | bit(chord.ctrl, 12)
}

struct HotKeys {
    inbox: Arc<Inbox>,
    listens: Cell<bool>,
    taken: RefCell<Vec<*mut c_void>>,
}

impl HotKeys {
    fn new(inbox: &Arc<Inbox>) -> Self {
        Self {
            inbox: Arc::clone(inbox),
            listens: Cell::new(false),
            taken: RefCell::default(),
        }
    }

    /// Nothing listens before the first shortcut is set.
    fn listen(&self) {
        if self.listens.replace(true) {
            return;
        }
        let list = EventType {
            class: KEYBOARD,
            kind: PRESSED,
        };
        let data = Arc::into_raw(Arc::clone(&self.inbox)).cast_mut();
        // SAFETY: the handler stays for the life of the process, and so does
        // the inbox it is given.
        let installed = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                hot_key,
                1,
                &raw const list,
                data.cast(),
                ptr::null_mut(),
            )
        };
        if installed != 0 {
            log::warn!("global shortcuts do not work here: {installed}");
        }
    }

    fn set(&self, wanted: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        for key in self.taken.take() {
            // SAFETY: what `RegisterEventHotKey` gave, let go once.
            unsafe { UnregisterEventHotKey(key) };
        }
        let mut problems = BTreeMap::new();
        for (at, (name, _)) in SHORTCUTS.iter().enumerate() {
            let Some(chord) = wanted.get(*name).and_then(|keys| keys::parse(keys).ok()) else {
                continue;
            };
            self.listen();
            let id = HotKeyId {
                signature: SIGNATURE,
                id: at as u32,
            };
            let mut key = ptr::null_mut();
            // SAFETY: plain values, and `key` has room for the answer.
            let registered = unsafe {
                RegisterEventHotKey(
                    chord.code(),
                    modifiers(chord),
                    id,
                    GetApplicationEventTarget(),
                    0,
                    &raw mut key,
                )
            };
            if registered == 0 {
                self.taken.borrow_mut().push(key);
            } else {
                log::warn!("a shortcut could not be registered: {registered}");
                problems.insert(name.to_string(), "Another app uses these keys".to_string());
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modifiers_are_carbons() {
        let chord = keys::parse("cmd+shift+p").unwrap();
        assert_eq!(modifiers(chord), 0x300);
        let chord = keys::parse("ctrl+alt+p").unwrap();
        assert_eq!(modifiers(chord), 0x1800);
    }

    #[test]
    fn the_menu_bar_icon_can_be_drawn() {
        let icon = icon().unwrap();
        assert!(icon.isTemplate());
        assert_eq!(icon.size().width, 18.0);
    }

    #[test]
    fn a_window_closes_when_quitting_cannot_be_known() {
        assert!(may_close());
    }
}
