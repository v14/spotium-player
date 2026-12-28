//! Spotium: a small, smooth Spotify app. The interface is Luau on zgx, in
//! `ui/`; the engine is `spotium-engine`; `docs/bridge.md` is what the two
//! say to each other.

mod background;
mod bars;
mod card;
mod host;
mod keys;
mod mac;
mod media;
mod menus;
mod network;
mod options_view;
mod page;
mod player;
mod state;
mod themes;
mod view;
mod wake;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use spotium_engine::backend::{Backend, Waker};
use spotium_engine::history::History;
use spotium_engine::kept::Kept;
use spotium_engine::paths::{AppDirs, Found};
use spotium_engine::settings::{ProxyConfig, Settings};
use spotium_engine::vis::AudioTap;
use zgx_desktop::{Application, ApplicationEvent};
use zgx_script::ScriptHost;

use crate::host::{App, Here};
use crate::mac::{Inbox, Mac, News};
use crate::state::State;
use crate::state::background::Background;
use crate::state::resume::RESUME_FILE;
use crate::state::sorts::SORTS_FILE;
use crate::wake::Wake;

/// Decoded pictures kept in memory: a few hundred covers.
const PICTURES: usize = 96 * 1024 * 1024;

/// The folder the interface is in, and whether it is being worked on.
fn interface() -> Option<(PathBuf, bool)> {
    if let Some(dir) = std::env::var_os("SPOTIUM_UI") {
        return Some((dir.into(), true));
    }
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let beside = program.parent()?;
    let shipped = [beside.join("../Resources/ui"), beside.join("ui")]
        .into_iter()
        .find(|dir| dir.join("app.luau").is_file());
    if let Some(dir) = shipped {
        return Some((dir, false));
    }
    let source = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui"));
    source.join("app.luau").is_file().then_some((source, true))
}

fn start_log(found: &Found) {
    let dirs = &found.dirs;
    let ready = dirs.ensure();
    // An app opened from the Dock has no terminal to write to.
    let started = fastframe_log::Logging::new("spotium", env!("CARGO_PKG_VERSION"))
        // Until 1.0 a run on a real account explains itself. These lines hold
        // counts and kinds, no names or addresses. librespot's own do not.
        .filter("warn,spotium=debug,spotium_engine=debug")
        .file(dirs.log_file())
        .max_file_size(10 * 1024 * 1024)
        .panic_log(dirs.panic_log())
        // A link in a message can carry a token.
        .panic_message(fastframe_log::PanicMessage::Redacted(
            fastframe_log::redact::links,
        ))
        .init();
    if let Err(error) = started {
        eprintln!("not logging: {error}");
    }
    found.log();
    if let Err(error) = ready {
        log::warn!("unable to create the application's folders: {error}");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, developing) = interface().ok_or("Spotium's interface is missing: no ui folder")?;
    let script = zgx_run::script_path(&dir);

    let found = AppDirs::discover();
    start_log(&found);
    let dirs = found.dirs;
    let settings_file = dirs.settings_file();
    let mut settings = Settings::load(&settings_file);
    settings.proxy_password_legacy |= dirs.proxy_secret_file().try_exists().unwrap_or(true);
    let proxy = settings.proxy_config().unwrap_or_else(ProxyConfig::Invalid);
    let client_id = settings.web_client_id.clone();
    let mut state = State::new(settings, proxy);
    state.found_themes(&dirs.themes_dir());
    let tap = AudioTap::new();
    let engine = state.engine_config(&dirs, Arc::clone(&tap));

    // The interface's modules compile on a worker while the window opens.
    zgx_script::compile_ahead(&script, &[]);
    let (options, _) = zgx_run::window_options(&script, None)?;
    let visible = options.visible;

    let wake = Arc::new(Wake::default());
    let waker = {
        let wake = Arc::clone(&wake);
        Waker::new(move || wake.wake())
    };
    let history_file = dirs.history_file();
    let history = History::load(&history_file);
    let kept_file = dirs.state.join("pages.json");
    let folder = dirs.state.clone();
    let storage = folder.join("interface");
    let background = Background::load(
        settings_file.with_file_name("background.json"),
        dirs.state.join("background"),
    );
    let backend = Backend::spawn(dirs.clone(), engine, client_id, waker.clone(), true);
    let backend = Rc::new(RefCell::new(backend));
    state.history = history;
    state.pages.kept = Kept::load(&kept_file);
    state.pages.file = kept_file;
    let kept = |name| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
    state.found_place(&kept(RESUME_FILE));
    state.found_sorts(&kept(SORTS_FILE));
    state.background = background;

    let engine = Rc::clone(&backend);
    let inbox = Inbox::new(Arc::clone(&wake));
    let asked = Arc::clone(&inbox);
    let ran = Application::new()
        .window(options)
        .desktop_id("spotium")
        .application_id("dev.v14.spotium")?
        .on_application_event(move |event, _| match event {
            ApplicationEvent::OpenUrls(links) => {
                for link in links {
                    asked.send(News::Link(link));
                }
            }
            ApplicationEvent::Reopen => asked.send(News::Pressed("show")),
        })
        .run(move |cx| {
            fastframe_file::mark_ui_thread();
            let host = ScriptHost::new(&cx.ui.runtime, script)
                .app_id("spotium")
                .storage(storage)
                .image_cache(PICTURES);
            // As `zgx_run::run_hosting` does it, which keeps the window's
            // context, and with it the task below, to itself.
            host.window_chrome(
                cx.window_info.titlebar_area.clone(),
                cx.window_info.controls.clone(),
            );
            host.window_zoom(&cx.ui);
            host.window_hold(&cx.ui);
            host.window_controls(&cx.ui);
            host.window_state(&cx.ui);
            host.window_size(cx.viewport.clone());
            host.window_maximized(cx.maximized.clone());
            let transition = cx.full_screen_transition.clone();
            host.window_full_screen(cx.window_info.fullscreen.clone(), move || {
                use zgx_desktop::FullScreenTransition::{Entering, Leaving};
                transition.get().map(|transition| match transition {
                    Entering(duration) => (true, duration.as_secs_f64()),
                    Leaving(duration) => (false, duration.as_secs_f64()),
                })
            });
            let window = cx.window.clone();
            host.window_visible(visible, move |visible| window.set_visible(visible));
            host.on_error(|error| log::error!("the interface: {error}"));

            let window = cx.window.clone();
            let here = Here {
                wear: Box::new(move |appearance| {
                    window.set_theme(appearance);
                    mac::wear(appearance);
                }),
                dirs,
                tap,
                mac: Mac::start(cx.window.clone(), inbox),
                waker,
            };
            let app = App::new(
                &host,
                state,
                engine,
                wake,
                settings_file,
                history_file,
                here,
            );
            app.begin();
            cx.tasks.spawn(Rc::clone(&app).follow());
            cx.tasks.spawn(Rc::clone(&app).visualise());
            // What went wrong is on screen, and in the log by the line above.
            let _ = host.reload();
            if developing {
                cx.tasks.spawn(host.watch(Duration::from_millis(250)));
            }
            let menus = zgx_run::serve_commands(&host, cx);
            let windows = zgx_run::follow_windows(&host, cx);
            let shown = {
                let (app, shown) = (Rc::clone(&app), cx.ui.observe_shown());
                cx.ui.runtime.effect(move || app.window_shown(shown.get()))
            };
            menus::follow(&mut cx.ui);
            cx.render(host.view());
            // Closing the window leaves the music on; quitting ends both.
            let (window, closing) = (cx.window.clone(), Rc::clone(&app));
            cx.on_close_requested(move || {
                let may = closing.may_close();
                if !may {
                    window.set_visible(false);
                }
                may
            });
            cx.on_closed(move || {
                host.save();
                app.close();
                drop((menus, windows, shown));
            });
        });
    // Off Spotify Connect, and the audio device let go.
    backend.borrow_mut().shutdown();
    ran
}
