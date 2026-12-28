//! What closes an open menu besides a click outside it: a right click
//! elsewhere, or a click with Control held on a Mac, which opens the menu of
//! what it is on by the same press, and scrolling what is behind it. zgx
//! leaves the menu standing for each.

use std::time::{Duration, Instant};

use zgx::input::{InputEvent, Modifiers, PointerButton};
use zgx::scene::PopupRole;
use zgx::widgets::Ui;

/// Scrolling this long apart is another scroll. One still running down when
/// a menu opens is not meant for the menu.
const PAUSE: Duration = Duration::from_millis(150);
/// How far a scroll goes before it closes a menu: more than fingers that
/// only rest on the trackpad.
const FAR: f32 = 12.;

/// The scroll going on.
#[derive(Default)]
struct Scroll {
    last: Option<Instant>,
    /// Whether it began with a menu open.
    over_menu: bool,
    far: f32,
}

impl Scroll {
    /// Whether to close the menu for this much more of it.
    fn closes(&mut self, by: f32, menu: bool, now: Instant) -> bool {
        let new = self.last.is_none_or(|last| now - last > PAUSE);
        self.last = Some(now);
        if new {
            self.over_menu = menu;
            self.far = 0.;
        }
        self.far += by.abs();
        menu && self.over_menu && self.far >= FAR
    }
}

/// Which popups are open: whether one is a menu, and whether the point is
/// in one of any kind.
fn open(ui: &Ui, x: f32, y: f32) -> (bool, bool) {
    let scene = ui.scene.borrow();
    let (mut menu, mut inside) = (false, false);
    for &popup in scene.popups() {
        let role = scene.popup_role(popup);
        if role == Some(PopupRole::Tooltip) {
            continue;
        }
        let Some(at) = scene.popup_bounds(popup) else {
            continue;
        };
        menu |= role == Some(PopupRole::Menu);
        inside |= x >= at.x && x < at.x + at.width && y >= at.y && y < at.y + at.height;
    }
    (menu, inside)
}

/// Whether a press asks for the menu of what it is on.
fn asks(button: PointerButton, held: Modifiers) -> bool {
    button == PointerButton::Secondary
        || (cfg!(target_os = "macos") && button == PointerButton::Primary && held.control)
}

/// Listens for as long as the window is there.
pub fn follow(ui: &mut Ui) {
    // The keys held are only kept up once somebody has asked for them.
    let held = ui.modifiers();
    let (root, weak) = (ui.root(), ui.downgrade());
    let mut scroll = Scroll::default();
    ui.on_document_event(root, move |event| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let close = match *event {
            InputEvent::PointerDown { x, y, button } => {
                asks(button, held.get()) && !open(&ui, x, y).1
            }
            InputEvent::Scroll {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                let (menu, inside) = open(&ui, x, y);
                let far = delta_x.abs() + delta_y.abs();
                scroll.closes(far, menu && !inside, Instant::now())
            }
            _ => false,
        };
        if close {
            ui.dismiss_popups();
        }
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use zgx::compose::prelude::*;
    use zgx::scene::Rect;

    use super::*;

    type Asked = Rc<RefCell<Vec<&'static str>>>;

    /// Two songs under each other, each with a menu that says it was asked
    /// for, in a window whose menus are windows of their own.
    fn window() -> (Ui, Asked) {
        let mut ui = Ui::new(400., 300.);
        ui.set_popup_screens(vec![Rect::new(0., 0., 1000., 1000.)]);
        follow(&mut ui);
        let asked = Asked::default();
        let song = |name: &'static str| {
            let asked = Rc::clone(&asked);
            div().size(400., 150.).context_menu(move |_| {
                asked.borrow_mut().push(name);
                vec![menu_item(name).on_click(|| {})]
            })
        };
        let (first, second) = (song("first"), song("second"));
        std::mem::forget(ui.mount(column().size(400., 300.).child(first).child(second)));
        ui.prepare_frame();
        (ui, asked)
    }
    fn press(ui: &mut Ui, x: f32, y: f32) {
        let button = PointerButton::Secondary;
        ui.dispatch(InputEvent::PointerDown { x, y, button });
        ui.dispatch(InputEvent::PointerUp { x, y, button });
        ui.prepare_frame();
        ui.prepare_frame();
    }
    /// A press of the left button, with Control held or not.
    #[cfg(target_os = "macos")]
    fn click(ui: &mut Ui, x: f32, y: f32, control: bool) {
        let button = PointerButton::Primary;
        let held = Modifiers {
            control,
            ..Modifiers::default()
        };
        zgx::input::set_held_modifiers(&ui.runtime, held);
        ui.dispatch_with_modifiers(InputEvent::PointerDown { x, y, button }, held);
        ui.dispatch_with_modifiers(InputEvent::PointerUp { x, y, button }, held);
        ui.prepare_frame();
        ui.prepare_frame();
    }
    fn wheel(ui: &mut Ui, x: f32, y: f32, delta_y: f32) {
        ui.dispatch(InputEvent::Scroll {
            x,
            y,
            delta_x: 0.,
            delta_y,
        });
        ui.prepare_frame();
        ui.prepare_frame();
    }
    fn menus(ui: &Ui) -> usize {
        let scene = ui.scene.borrow();
        let shown = |id: &&_| scene.popup_bounds(**id).is_some();
        scene.popups().iter().filter(shown).count()
    }

    #[test]
    fn a_right_click_elsewhere_moves_the_menu_there() {
        let (mut ui, asked) = window();
        press(&mut ui, 20., 20.);
        assert_eq!(*asked.borrow(), ["first"]);
        assert_eq!(menus(&ui), 1);
        press(&mut ui, 380., 280.);
        assert_eq!(*asked.borrow(), ["first", "second"]);
        assert_eq!(menus(&ui), 1, "the other one, and only that");
        press(&mut ui, 380., 20.);
        assert_eq!(*asked.borrow(), ["first", "second", "first"]);
        assert_eq!(menus(&ui), 1);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_click_with_control_held_moves_the_menu_too() {
        let (mut ui, asked) = window();
        click(&mut ui, 20., 20., true);
        assert_eq!(*asked.borrow(), ["first"]);
        click(&mut ui, 380., 280., true);
        assert_eq!(*asked.borrow(), ["first", "second"]);
        assert_eq!(menus(&ui), 1, "the other one, and only that");
        click(&mut ui, 380., 20., false);
        assert_eq!(asked.borrow().len(), 2, "without Control it only closes");
        assert_eq!(menus(&ui), 0);
    }

    #[test]
    fn a_right_click_in_the_menu_leaves_it() {
        let (mut ui, asked) = window();
        press(&mut ui, 20., 20.);
        press(&mut ui, 30., 32.);
        assert_eq!(asked.borrow().len(), 1);
        assert_eq!(menus(&ui), 1);
    }

    #[test]
    fn scrolling_behind_the_menu_closes_it() {
        let (mut ui, _) = window();
        press(&mut ui, 20., 20.);
        wheel(&mut ui, 30., 32., 40.);
        assert_eq!(menus(&ui), 1, "over the menu it is the menu's");
        std::thread::sleep(PAUSE + Duration::from_millis(20));
        wheel(&mut ui, 380., 280., 40.);
        assert_eq!(menus(&ui), 0);
    }

    #[test]
    fn a_scroll_running_down_as_the_menu_opens_leaves_it() {
        let (mut ui, _) = window();
        wheel(&mut ui, 380., 280., 40.);
        press(&mut ui, 20., 20.);
        wheel(&mut ui, 380., 280., 40.);
        assert_eq!(menus(&ui), 1);
    }

    #[test]
    fn only_a_scroll_that_goes_somewhere_counts() {
        let (mut scroll, start) = (Scroll::default(), Instant::now());
        assert!(!scroll.closes(4., true, start));
        assert!(!scroll.closes(4., true, start + Duration::from_millis(20)));
        assert!(scroll.closes(4., true, start + Duration::from_millis(40)));
        assert!(!scroll.closes(4., true, start + PAUSE * 3));
    }
}
