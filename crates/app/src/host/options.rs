//! The keys and actions of `docs/bridge/sound.md`, and what stands behind
//! them outside the state: the Mac, the sizes on disk, and the visualiser.

use spotium_engine::backend::{Command, Waker};
use spotium_engine::paths::AppDirs;
use spotium_engine::storage::{Size, Usage};
use spotium_engine::vis::{AudioTap, LAG, WIDE_SAMPLES, WideAnalyser};

use super::*;
use crate::bars::{self, Beat};
use crate::mac::{self, Mac, Order};
use crate::options_view;
use crate::state::options::{Equalizer, Given, ProxyForm};

type Act = fn(&mut State, Value, Instant);

/// Between two pictures of the visualiser.
const FRAME: Duration = Duration::from_millis(33);
/// The same while only the small bars beside what plays show: they are a few
/// points tall, and need no more to move smoothly.
const BEAT: Duration = Duration::from_millis(50);
/// The same while there is nothing to hear.
const SILENT: Duration = Duration::from_millis(250);

pub(super) struct OptionKeys {
    settings: Shared,
    sleep: Shared,
    visualiser: Shared,
    beat: Shared,
    mini: Shared,
    upcoming: Shared,
    spotify_app: Shared,
}

impl OptionKeys {
    pub(super) fn new(host: &ScriptHost, state: &State) -> Self {
        Self {
            settings: host.shared("settings", options_view::settings(state)),
            sleep: host.shared("sleep", Value::Nil),
            visualiser: host.shared("visualiser", Value::Nil),
            beat: host.shared("beat", Value::Nil),
            mini: host.shared("mini", Value::Bool(false)),
            upcoming: host.shared("upcoming", Value::Nil),
            spotify_app: host.shared("spotify_app", options_view::spotify_app(state)),
        }
    }

    pub(super) fn values(
        &self,
        state: &State,
        dirty: &Dirty,
        stamp: &Cell<u64>,
        now: Instant,
    ) -> Vec<(Shared, Value)> {
        let mut values = Vec::new();
        if dirty.options || dirty.settings {
            values.push((self.settings.clone(), options_view::settings(state)));
        }
        if dirty.sleep {
            stamp.set(stamp.get() + 1);
            let left = options_view::sleep(state, stamp.get(), now);
            values.push((self.sleep.clone(), left));
        }
        if dirty.mini {
            values.push((self.mini.clone(), state.options.mini.into()));
        }
        if dirty.upcoming {
            values.push((self.upcoming.clone(), options_view::upcoming(state)));
        }
        if dirty.spotify_app {
            let app = options_view::spotify_app(state);
            values.push((self.spotify_app.clone(), app));
        }
        values
    }
}

/// This computer, as far as the state asks things of it.
pub struct Here {
    /// Dresses the window: light, dark, or as the Mac is.
    pub wear: themes::Wear,
    pub dirs: AppDirs,
    pub tap: Arc<AudioTap>,
    pub mac: Mac,
    pub waker: Waker,
}

pub(super) struct Desk {
    dirs: AppDirs,
    tap: Arc<AudioTap>,
    pub(super) mac: RefCell<Mac>,
    waker: Waker,
    usage: RefCell<Usage>,
    /// The main window was closed, and the music goes on.
    hidden: Cell<bool>,
    /// Somebody looks at the visualiser, and at the small bars.
    drawing: Cell<(bool, bool)>,
    draw: Wake,
}

impl Desk {
    pub(super) fn new(dirs: AppDirs, tap: Arc<AudioTap>, mac: Mac, waker: Waker) -> Self {
        Self {
            dirs,
            tap,
            mac: RefCell::new(mac),
            waker,
            usage: RefCell::default(),
            hidden: Cell::new(false),
            drawing: Cell::default(),
            draw: Wake::default(),
        }
    }

    /// After a change of the state.
    pub(super) fn show(&self, state: &State) {
        self.mac.borrow_mut().show(state);
        let options = &state.options;
        let seen = options.mini || !self.hidden.get();
        let drawing = (options.visualiser && seen, options.beat && seen);
        if self.drawing.replace(drawing) != drawing {
            self.draw.wake();
        }
    }
}

impl App {
    pub(super) fn restart(&self, playing: Option<Box<spotium_engine::player::LoadSpec>>) {
        let config = {
            let state = self.state.borrow();
            state.engine_config(&self.desk.dirs, Arc::clone(&self.desk.tap))
        };
        let command = Command::RestartEngine(config, playing);
        self.backend.borrow().send(command);
    }

    pub(super) fn order(&self, order: Order) {
        if order == Order::Show {
            self.desk.hidden.set(false);
        }
        self.desk.mac.borrow_mut().order(order);
    }

    /// Asks how the Mac is set, and has it know the listener's shortcuts.
    pub fn begin(&self) {
        let shortcuts = self.state.borrow().settings.shortcuts.clone();
        self.order(Order::Look);
        self.order(Order::Shortcuts(shortcuts));
        let state = self.state.borrow();
        self.desk.show(&state);
        self.dress.show(&state);
    }

    /// Whether the window may close. Otherwise it is to be hidden, as the
    /// music goes on.
    pub fn may_close(&self) -> bool {
        if mac::may_close() {
            return true;
        }
        self.desk.hidden.set(true);
        self.desk.show(&self.state.borrow());
        false
    }

    /// The room the songs kept take, while the settings show it.
    pub(super) fn measure(&self) {
        let (shown, changed) = {
            let options = &mut self.state.borrow_mut().options;
            (options.shown, std::mem::take(&mut options.cache_changed))
        };
        let mut usage = self.desk.usage.borrow_mut();
        if changed {
            usage.invalidate();
        }
        if !shown {
            return;
        }
        usage.update(&self.desk.dirs, &self.desk.waker);
        let used = match usage.sizes[1] {
            Size::Bytes(bytes) => Some(bytes),
            // The last number stands until there is a new one.
            Size::Checking if !changed => return,
            _ => None,
        };
        drop(usage);
        if self.state.borrow().options.cache_used != used {
            self.change(move |state, _| state.cache_used(used));
        }
    }

    /// Moves the visualiser's bars, and the small ones beside what plays,
    /// while somebody looks at them. Both come from one reading and change
    /// together, so the window is drawn once for the two.
    pub async fn visualise(self: Rc<Self>) {
        let keys = &self.keys.options;
        let (bars_key, beat_key) = (keys.visualiser.clone(), keys.beat.clone());
        let mut analyser = WideAnalyser::default();
        let mut beat = Beat::default();
        let mut last_bars = None;
        let mut last_beat = None;
        loop {
            let (bars, small) = self.desk.drawing.get();
            if !bars && last_bars.take().is_some() {
                bars_key.set(Value::Nil);
            }
            if !small && last_beat.take().is_some() {
                beat = Beat::default();
                beat_key.set(Value::Nil);
            }
            if !bars && !small {
                analyser = WideAnalyser::default();
                self.desk.draw.wait(None).await;
                continue;
            }
            let now = Instant::now();
            let sound = self.desk.tap.window(WIDE_SAMPLES, LAG);
            let levels = bars::fewer(&analyser.step(&sound, now));
            if bars {
                let heights = (levels, bars::fewer(&analyser.peaks()));
                if last_bars != Some(heights) {
                    bars_key.set(options_view::bars(&heights.0, &heights.1));
                    last_bars = Some(heights);
                }
            }
            if small {
                let steps = beat.step(&levels, now);
                if last_beat != Some(steps) {
                    beat_key.set(options_view::beat(steps));
                    last_beat = Some(steps);
                }
            }
            let rest = if analyser.settled() && beat.settled() {
                SILENT
            } else if bars {
                FRAME
            } else {
                BEAT
            };
            self.desk.draw.wait(Some(now + rest)).await;
        }
    }
}

fn switch(arg: &Value, key: &str) -> Option<bool> {
    match arg.field(key) {
        Some(Value::Bool(on)) => Some(*on),
        _ => None,
    }
}

fn amount(arg: &Value, key: &str) -> Option<f64> {
    arg.field(key).and_then(Value::as_f64)
}

pub(super) const ACTIONS: &[(&str, Act)] = &[
    ("settings_shown", |state, arg, _| {
        state.settings_shown(on(&arg, "on"));
    }),
    ("set", |state, arg, now| {
        let given = match arg.field("value") {
            Some(Value::Bool(on)) => Given::On(*on),
            Some(Value::Str(text)) => Given::Text(text.to_string()),
            Some(value) => match value.as_f64() {
                Some(number) => Given::Number(number),
                None => return,
            },
            None => return,
        };
        state.set(&string(&arg, "name"), given, now);
    }),
    ("equalizer", |state, arg, now| {
        let asked = Equalizer {
            on: switch(&arg, "on"),
            preamp: amount(&arg, "preamp"),
            band: amount(&arg, "band").map(|band| band.max(0.0) as usize),
            db: amount(&arg, "db"),
            preset: said(&arg, "preset"),
        };
        state.equalizer(asked, now);
    }),
    ("equalizer_save", |state, arg, now| {
        state.equalizer_save(&string(&arg, "name"), now);
    }),
    ("equalizer_delete", |state, arg, now| {
        state.equalizer_delete(&string(&arg, "name"), now);
    }),
    ("local_files", |state, arg, now| {
        state.local_files(on(&arg, "on"), now);
    }),
    ("cache_clear", |state, _, _| state.cache_clear()),
    ("proxy", |state, arg, _| {
        // A port may well come as a number.
        let port = amount(&arg, "port").map(|port| port.to_string());
        state.set_proxy(ProxyForm {
            mode: string(&arg, "mode"),
            host: string(&arg, "host"),
            port: port.unwrap_or_else(|| string(&arg, "port")),
            username: string(&arg, "username"),
            password: said(&arg, "password"),
        });
    }),
    ("shortcut", |state, arg, now| {
        state.shortcut(&string(&arg, "id"), said(&arg, "keys").as_deref(), now);
    }),
    ("sleep", |state, arg, now| {
        state.sleep(amount(&arg, "minutes"), on(&arg, "end_of_song"), now);
    }),
    ("skip", |state, arg, now| {
        state.skip(number(&arg, "seconds"), now);
    }),
    ("visualiser_shown", |state, arg, _| {
        state.visualiser_shown(on(&arg, "on"));
    }),
    ("beat_shown", |state, arg, _| {
        state.beat_shown(on(&arg, "on"));
    }),
    ("mini_player", |state, arg, _| {
        state.mini(switch(&arg, "on"));
    }),
    ("spotify_app", |state, arg, now| {
        state.spotify_app(on(&arg, "on"), now);
    }),
    ("pre_save", |state, arg, _| {
        state.pre_save(&string(&arg, "uri"), on(&arg, "on"));
    }),
    ("upcoming_close", |state, _, _| state.upcoming_close()),
];
