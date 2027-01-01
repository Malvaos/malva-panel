//! Malva Panel: the top bar, its menus and popovers, and the notification centre. Rust with a Slint interface.
//!
//! * `ui/panel.slint`        the windows: `BarWindow`, `PopoverWindow` (one window that shows whichever popover is open), `BannerWindow`.
//! * `src/lib.rs` and below  what the panel knows: the computer's state, notifications, clipboard, windows (tested).
//! * this file               threads that read the computer, a timer that feeds the results to the windows, and the callbacks.
//!
//! Slint cannot make a Wayland layer-shell surface, so the windows are placed from outside (see `placement.rs`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{
    CloseRequestResponse, ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString,
    Timer, TimerMode, VecModel, Weak,
};

use malva_panel::battery::{self, Battery};
use malva_panel::clipboard::{self, History, Kind};
use malva_panel::layouts::{self, Layout};
use malva_panel::media::{self, Media};
use malva_panel::network::{self, Network};
use malva_panel::notices::Notices;
use malva_panel::notify::{Notification, Urgency};
use malva_panel::perms::{self, Use};
use malva_panel::placement::{self, BAR_HEIGHT, BAR_TITLE, POPOVER_TITLE};
use malva_panel::power::{self, Action};
use malva_panel::recent::{self, Recent};
use malva_panel::settings::Settings;
use malva_panel::weather::{self, Weather};
use malva_panel::windows::{self, Snapshot};
use malva_panel::{
    audio, brightness, calendar_widget, civil, clockfmt, server, sysutil, theme, view,
};

slint::include_modules!();

/// The room round a popover for its shadow: must match `pad` in ui/components/popover-host.slint and the banner.
const PAD: i32 = 28;
const BANNER_TITLE: &str = "Malva Panel Banner";
const HELP: &str = "\
Malva Panel

Usage: malva-panel [options]

Options:
  --light, --dark   use this theme (default: the desktop's)
  --no-place        do not move or size the windows (for trying it in a window)
  -V, --version     print the version
  -h, --help        show this help

Settings: ~/.config/malva-panel/settings.conf. Notifications: send them to $XDG_RUNTIME_DIR/malva/notify.sock (see the README).
";

struct Args {
    dark: Option<bool>,
    place: bool,
}

fn parse_args() -> Args {
    let mut a = Args {
        dark: None,
        place: true,
    };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--light" => a.dark = Some(false),
            "--dark" => a.dark = Some(true),
            "--no-place" => a.place = false,
            "-V" | "--version" => {
                println!("malva-panel {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            other => eprintln!("malva-panel: ignoring unknown option {other}"),
        }
    }
    a
}

/// What the slow reader thread found.
#[derive(Clone, Default)]
struct Sys {
    battery: Option<Battery>,
    network: Network,
    volume: Option<f32>,
    brightness: Option<f32>,
    media: Option<Media>,
}

enum Msg {
    Notice(Notification),
    Clip(String),
    Windows(Snapshot),
    Sys(Box<Sys>),
    Perms(Vec<Use>),
    Net(Network),
    Media(Option<Media>),
    Weather(Option<Weather>),
    Focus(Option<String>),
    Dark(bool),
}

struct State {
    settings: Settings,
    settings_path: PathBuf,
    notices: Notices,
    log_path: PathBuf,
    clips: History,
    clip_query: String,
    open: String,
    opened_at: Instant,
    order: Vec<String>,
    apps: Vec<windows::App>,
    active: Option<String>,
    layouts: Vec<Layout>,
    lang: usize,
    sys: Sys,
    perms: Vec<Use>,
    weather: Option<Weather>,
    cal_dir: PathBuf,
    pending: Option<Action>,
    recent: Vec<Recent>,
    screen: (i32, i32),
    place: bool,
    last_edit: Instant,
    size_applied: (i32, i32, String),
    banner_for: Option<u32>,
    banner_timer: Timer,
    pending_brightness: Option<f32>,
    pending_volume: Option<f32>,
    brightness_timer: Timer,
    volume_timer: Timer,
    watch_focus: Arc<AtomicBool>,
    tx: Sender<Msg>,
}

#[derive(Clone)]
struct Ctx {
    st: Rc<RefCell<State>>,
    bar: Weak<BarWindow>,
    pop: Weak<PopoverWindow>,
    ban: Weak<BannerWindow>,
}

fn now() -> i64 {
    civil::local_now()
}

fn shared(s: &str) -> SharedString {
    SharedString::from(s)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn entry(r: &view::EntryRow) -> Entry {
    Entry {
        text: shared(&r.text),
        keys: shared(&r.keys),
        kind: r.kind,
    }
}

impl Ctx {
    fn windows(&self) -> Option<(BarWindow, PopoverWindow, BannerWindow)> {
        Some((
            self.bar.upgrade()?,
            self.pop.upgrade()?,
            self.ban.upgrade()?,
        ))
    }

    /// Everything the bar shows.
    fn push_bar(&self) {
        let Some((bar, _, _)) = self.windows() else {
            return;
        };
        let s = self.st.borrow();
        let n = now();
        bar.set_running(model(
            s.apps
                .iter()
                .map(|a| RunningApp {
                    name: shared(&a.name),
                    windows: a.windows as i32,
                })
                .collect(),
        ));
        bar.set_current_app(
            s.active
                .as_ref()
                .and_then(|c| s.apps.iter().position(|a| &a.class == c))
                .map(|i| i as i32)
                .unwrap_or(-1),
        );
        bar.set_date(shared(&clockfmt::date(n)));
        bar.set_time(shared(&clockfmt::clock(n, s.settings.twelve_hour)));
        bar.set_dnd(s.settings.do_not_disturb);
        bar.set_open(shared(if s.open == "recent" || s.open == "confirm" {
            "system"
        } else {
            &s.open
        }));
        bar.set_show_lang(s.layouts.len() > 1);
        bar.set_lang(shared(
            s.layouts
                .get(s.lang)
                .map(|l| l.short.as_str())
                .unwrap_or("EN"),
        ));
        bar.set_permission_count(s.perms.len() as i32);
        match &s.sys.battery {
            Some(b) => {
                bar.set_has_battery(true);
                bar.set_battery_text(shared(&battery::bar_text(b)));
                bar.set_battery_glyph(shared(battery::glyph(b)));
            }
            None => bar.set_has_battery(false),
        }
        bar.set_wifi_glyph(shared(s.sys.network.wifi_glyph()));
        bar.set_wifi_label(shared(&s.sys.network.wifi_label()));
    }

    /// Everything the popovers show; cheap enough to do whenever anything changes.
    fn push_pop(&self) {
        let Some((_, pop, _)) = self.windows() else {
            return;
        };
        let icons = pop.global::<Icons>();
        let (code, text) = (icons.get_code(), icons.get_compose());
        let s = self.st.borrow();
        let n = now();
        let tw = s.settings.twelve_hour;
        pop.set_open(shared(&s.open));
        // clipboard
        let rows = view::clip_rows(&s.clips, &s.clip_query, n, 8);
        pop.set_clips(model(
            rows.iter()
                .map(|r| ListItem {
                    title: shared(&r.title),
                    detail: shared(&r.detail),
                    icon: if r.kind == Kind::Code {
                        code.clone()
                    } else {
                        text.clone()
                    },
                    accessory: 0,
                })
                .collect(),
        ));
        pop.set_clips_filtered(!s.clip_query.trim().is_empty());
        // language
        pop.set_lang_entries(model(
            view::language_entries(&s.layouts)
                .iter()
                .map(entry)
                .collect(),
        ));
        pop.set_lang_index(s.lang as i32);
        pop.set_recent_entries(model(
            view::recent_entries(&s.recent).iter().map(entry).collect(),
        ));
        // privacy
        pop.set_perms(model(
            s.perms
                .iter()
                .map(|u| Permission {
                    glyph: shared(u.glyph),
                    label: shared(u.label),
                    app: shared(&u.app),
                })
                .collect(),
        ));
        // accessibility
        pop.set_reduce_motion(s.settings.reduce_motion);
        pop.set_high_contrast(s.settings.high_contrast);
        pop.set_reduce_transparency(s.settings.reduce_transparency);
        pop.set_text_size(s.settings.text_size);
        // control centre
        let net = &s.sys.network;
        pop.set_wifi_present(net.wifi_present);
        pop.set_bluetooth_present(net.bluetooth_present);
        pop.set_cellular_present(net.cellular_present);
        pop.set_wifi(net.wifi_present && net.wifi_on);
        pop.set_bluetooth(net.bluetooth_present && net.bluetooth_on);
        pop.set_cellular(net.cellular_present && net.cellular_on);
        pop.set_airplane(net.airplane());
        pop.set_dnd(s.settings.do_not_disturb);
        if s.last_edit.elapsed() > Duration::from_secs(3) {
            if let Some(v) = s.sys.volume {
                pop.set_volume(v);
            }
            if let Some(b) = s.sys.brightness {
                pop.set_brightness(b);
            }
        }
        pop.set_has_brightness(s.sys.brightness.is_some());
        match &s.sys.battery {
            Some(b) => {
                pop.set_has_battery(true);
                pop.set_battery_level(f32::from(b.percent) / 100.0);
                pop.set_battery_text(shared(&battery::detail(b)));
                pop.set_battery_low(battery::is_low(b));
            }
            None => pop.set_has_battery(false),
        }
        match &s.sys.media {
            Some(m) => {
                pop.set_has_media(true);
                pop.set_media_title(shared(&m.title));
                pop.set_media_artist(shared(&m.artist));
                pop.set_media_playing(m.playing);
            }
            None => pop.set_has_media(false),
        }
        // notifications and widgets
        let (rows, older) = view::notice_rows(&s.notices, n, tw, 5);
        pop.set_notices(model(
            rows.iter()
                .map(|r| Notice {
                    id: r.id as i32,
                    app: shared(&r.app),
                    glyph: shared(r.glyph),
                    title: shared(&r.title),
                    body: shared(&r.body),
                    time: shared(&r.time),
                    gone: false,
                })
                .collect(),
        ));
        pop.set_older(older as i32);
        let w = calendar_widget::read(&s.cal_dir, n, civil::local_offset_secs(), tw);
        pop.set_cal_weekday(shared(&w.weekday));
        pop.set_cal_day(shared(&w.day));
        pop.set_cal_title(shared(&w.title));
        pop.set_cal_detail(shared(&w.detail));
        match &s.weather {
            Some(w) => {
                pop.set_has_weather(true);
                pop.set_w_place(shared(&w.place));
                pop.set_w_temperature(shared(&w.temperature));
                pop.set_w_condition(shared(&w.condition));
                pop.set_w_range(shared(&w.range));
                pop.set_w_icon(shared(&w.icon));
            }
            None => pop.set_has_weather(false),
        }
    }

    /// Sizes and places the popover window for what it now shows.
    fn apply_geometry(&self) {
        let Some((_, pop, _)) = self.windows() else {
            return;
        };
        let mut s = self.st.borrow_mut();
        let (w, h) = (pop.get_win_w().ceil() as i32, pop.get_win_h().ceil() as i32);
        if w <= 2 * PAD || h <= 2 * PAD {
            return;
        }
        let (x, y) = placement::popover_origin(placement::anchor_of(&s.open), s.screen.0, w, PAD);
        pop.window().set_size(LogicalSize::new(w as f32, h as f32));
        pop.window()
            .set_position(LogicalPosition::new(x as f32, y as f32));
        s.size_applied = (w, h, s.open.clone());
        if s.place {
            std::thread::spawn(move || placement::place(POPOVER_TITLE, x, y, w, h));
        }
    }

    fn open_popover(&self, name: &str) {
        let Some((_, pop, _)) = self.windows() else {
            return;
        };
        {
            let mut s = self.st.borrow_mut();
            s.open = name.to_string();
            s.opened_at = Instant::now();
            s.watch_focus.store(true, Ordering::Relaxed);
            if name == "recent" {
                s.recent = recent::read(8);
            }
            if name == "clip" {
                s.clip_query.clear();
            }
        }
        self.push_pop();
        self.push_bar();
        let _ = pop.show();
        self.apply_geometry();
        // the compositor maps the window a moment after `show`: place it again once it is there
        let ctx = self.clone();
        Timer::single_shot(Duration::from_millis(120), move || ctx.apply_geometry());
        let ctx = self.clone();
        Timer::single_shot(Duration::from_millis(400), move || ctx.apply_geometry());
    }

    fn close_popover(&self) {
        let Some((_, pop, _)) = self.windows() else {
            return;
        };
        {
            let mut s = self.st.borrow_mut();
            s.open.clear();
            s.pending = None;
            s.watch_focus.store(false, Ordering::Relaxed);
        }
        let _ = pop.hide();
        self.push_pop();
        self.push_bar();
    }

    fn toggle(&self, name: &str) {
        let same = self.st.borrow().open == name;
        if same {
            self.close_popover();
        } else {
            self.open_popover(name);
        }
    }

    /// Adds a message from the panel itself to the notification centre.
    fn local_notice(&self, title: &str, body: &str) {
        let mut n = Notification::new("System", title, body);
        n.icon = "alert".into();
        let mut s = self.st.borrow_mut();
        s.notices.add(&n, now());
        let _ = std::fs::write(&s.log_path, s.notices.to_log());
    }

    fn show_banner(&self, id: u32) {
        let Some((_, _, ban)) = self.windows() else {
            return;
        };
        let mut s = self.st.borrow_mut();
        if s.notices.get(id).is_none() {
            return;
        }
        let (rows, _) = view::notice_rows(&s.notices, now(), s.settings.twelve_hour, 1);
        let Some(row) = rows.first() else { return };
        ban.set_glyph(shared(row.glyph));
        ban.set_heading(shared(&row.title));
        ban.set_body(shared(&row.body));
        ban.set_time(shared(&row.time));
        s.banner_for = Some(id);
        let _ = ban.show();
        let (w, h) = (ban.get_win_w().ceil() as i32, ban.get_win_h().ceil() as i32);
        let (x, y) = placement::popover_origin(placement::Anchor::Right, s.screen.0, w, PAD);
        ban.window().set_size(LogicalSize::new(w as f32, h as f32));
        ban.window()
            .set_position(LogicalPosition::new(x as f32, y as f32));
        if s.place {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                placement::place(BANNER_TITLE, x, y, w, h);
            });
        }
        let weak = self.ban.clone();
        s.banner_timer
            .start(TimerMode::SingleShot, Duration::from_secs(6), move || {
                if let Some(b) = weak.upgrade() {
                    let _ = b.hide();
                }
            });
    }

    fn hide_banner(&self) {
        if let Some(b) = self.ban.upgrade() {
            let _ = b.hide();
        }
        self.st.borrow_mut().banner_for = None;
    }

    /// Clicking a notification: bring its application forward (when it is running) and drop the notification.
    fn open_notice(&self, id: u32) {
        let class = {
            let s = self.st.borrow();
            s.notices.get(id).and_then(|n| {
                let want = n.app.trim().trim_start_matches("malva-").to_lowercase();
                s.apps
                    .iter()
                    .find(|a| {
                        a.name.to_lowercase() == want
                            || a.class.to_lowercase().trim_start_matches("malva-") == want
                    })
                    .map(|a| a.class.clone())
            })
        };
        if let Some(c) = class {
            std::thread::spawn(move || windows::focus(&c));
        }
        self.dismiss(id);
    }

    fn dismiss(&self, id: u32) {
        {
            let mut s = self.st.borrow_mut();
            s.notices.dismiss(id);
            let _ = std::fs::write(&s.log_path, s.notices.to_log());
        }
        self.push_pop();
    }

    fn save_settings(&self) {
        let s = self.st.borrow();
        let _ = s.settings.save(&s.settings_path);
    }

    fn run_action(&self, a: Action) {
        let overrides = self.st.borrow().settings.commands.clone();
        if !power::run(a, &overrides) {
            self.local_notice("Nothing to run", "No program is installed for that menu entry. Set it in ~/.config/malva-panel/settings.conf (see the README).");
            self.push_pop();
        }
    }

    /// Takes what the reader threads and the notification socket have sent.
    fn drain(&self, rx: &Receiver<Msg>) {
        let mut bar = false;
        let mut pop = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Notice(n) => {
                    let (id, show, open_notif) = {
                        let mut s = self.st.borrow_mut();
                        let id = s.notices.add(&n, now());
                        let _ = std::fs::write(&s.log_path, s.notices.to_log());
                        (
                            id,
                            !s.settings.do_not_disturb || n.urgency == Urgency::Critical,
                            s.open == "notif",
                        )
                    };
                    if show && !open_notif {
                        self.show_banner(id);
                    }
                    pop = true;
                }
                Msg::Clip(t) => {
                    let mut s = self.st.borrow_mut();
                    if s.clips.push(&t, now()) && s.open == "clip" {
                        pop = true;
                    }
                }
                Msg::Windows(snap) => {
                    let mut s = self.st.borrow_mut();
                    let apps = windows::apps(&snap, &s.order);
                    if apps != s.apps || snap.active != s.active {
                        s.order = apps.iter().map(|a| a.class.clone()).collect();
                        s.apps = apps;
                        s.active = snap.active;
                        bar = true;
                    }
                }
                Msg::Sys(sys) => {
                    let mut s = self.st.borrow_mut();
                    s.sys = *sys;
                    bar = true;
                    pop = true;
                }
                Msg::Perms(p) => {
                    let mut s = self.st.borrow_mut();
                    if p != s.perms {
                        s.perms = p;
                        bar = true;
                        pop = true;
                    }
                }
                Msg::Net(n) => {
                    self.st.borrow_mut().sys.network = n;
                    bar = true;
                    pop = true;
                }
                Msg::Media(m) => {
                    self.st.borrow_mut().sys.media = m;
                    pop = true;
                }
                Msg::Weather(w) => {
                    self.st.borrow_mut().weather = w;
                    pop = true;
                }
                Msg::Focus(title) => {
                    let close = {
                        let s = self.st.borrow();
                        // only when the focus is known to be somewhere else: no answer (no hyprctl, no xdotool) never closes anything
                        let elsewhere = title
                            .as_deref()
                            .map(|t| {
                                !t.is_empty()
                                    && t != POPOVER_TITLE
                                    && t != BAR_TITLE
                                    && t != BANNER_TITLE
                            })
                            .unwrap_or(false);
                        !s.open.is_empty()
                            && s.opened_at.elapsed() > Duration::from_millis(700)
                            && elsewhere
                    };
                    if close {
                        self.close_popover();
                    }
                }
                Msg::Dark(d) => {
                    if let Some((b, p, n)) = self.windows() {
                        b.global::<Theme>().set_dark(d);
                        p.global::<Theme>().set_dark(d);
                        n.global::<Theme>().set_dark(d);
                    }
                }
            }
        }
        if bar {
            self.push_bar();
        }
        if pop && !self.st.borrow().open.is_empty() {
            self.push_pop();
        }
    }
}

/// Runs `f` after `ms`, once, keeping only the latest `value` when it is called again in between (sliders send a stream).
fn throttle(timer: &Timer, ms: u64, f: impl FnMut() + 'static) {
    if !timer.running() {
        timer.start(TimerMode::SingleShot, Duration::from_millis(ms), f);
    }
}

fn spawn_readers(
    tx: Sender<Msg>,
    settings: &Settings,
    forced_dark: Option<bool>,
    watch_focus: Arc<AtomicBool>,
    initial_dark: bool,
) {
    // windows and clipboard, once a second
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut last = String::new();
            loop {
                if tx.send(Msg::Windows(windows::snapshot())).is_err() {
                    break;
                }
                if let Some(t) = clipboard::read_text() {
                    if t != last {
                        last = t.clone();
                        if tx.send(Msg::Clip(t)).is_err() {
                            break;
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }
    // the computer's state, every few seconds
    {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            let sys = Sys {
                battery: battery::read(),
                network: network::read(),
                volume: audio::read().map(|v| if v.muted { 0.0 } else { v.level }),
                brightness: brightness::read(),
                media: media::read(),
            };
            if tx.send(Msg::Sys(Box::new(sys))).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(5));
        });
    }
    // who is using the camera or the microphone: a privacy indicator should be quick
    {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            if tx.send(Msg::Perms(perms::read())).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        });
    }
    // the window that has the focus, only while a popover is open: a click anywhere else closes it
    {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            if watch_focus.load(Ordering::Relaxed)
                && tx.send(Msg::Focus(placement::active_title())).is_err()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        });
    }
    if forced_dark.is_none() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut last = initial_dark;
            loop {
                std::thread::sleep(Duration::from_secs(20));
                let d = theme::resolve(None, theme::system_prefers_dark());
                if d != last {
                    last = d;
                    if tx.send(Msg::Dark(d)).is_err() {
                        break;
                    }
                }
            }
        });
    }
    let cmd = settings.weather_command.clone();
    if !cmd.trim().is_empty() {
        std::thread::spawn(move || loop {
            if tx.send(Msg::Weather(weather::read(&cmd))).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(15 * 60));
        });
    }
}

fn main() {
    let args = parse_args();
    let _ = slint::set_xdg_app_id("malva-panel");

    let settings_path = sysutil::config_dir("malva-panel").join("settings.conf");
    let settings = Settings::load(&settings_path);
    let data = sysutil::data_dir("malva-panel");
    let log_path = data.join("notices.log");
    let notices = std::fs::read_to_string(&log_path)
        .map(|t| Notices::from_log(&t, 100))
        .unwrap_or_default();
    let screen = placement::screen_size().unwrap_or((1280, 720));
    let dark = theme::resolve(args.dark, theme::system_prefers_dark());

    let (tx, rx) = mpsc::channel::<Msg>();
    let watch_focus = Arc::new(AtomicBool::new(false));

    // notifications arrive on a socket
    {
        let (ntx, nrx) = mpsc::channel::<Notification>();
        match server::bind(&malva_panel::notify::socket_path()) {
            Ok(sock) => {
                server::spawn(sock, ntx);
                let tx = tx.clone();
                std::thread::spawn(move || {
                    while let Ok(n) = nrx.recv() {
                        if tx.send(Msg::Notice(n)).is_err() {
                            break;
                        }
                    }
                });
            }
            Err(e) => eprintln!("malva-panel: the notification socket is not available ({e}); is another panel running?"),
        }
    }

    let bar = BarWindow::new().expect("cannot open the bar");
    let pop = PopoverWindow::new().expect("cannot open the popover window");
    let ban = BannerWindow::new().expect("cannot open the banner window");
    for d in [
        bar.global::<Theme>(),
        pop.global::<Theme>(),
        ban.global::<Theme>(),
    ] {
        d.set_dark(dark);
    }

    let layouts = layouts::read();
    let state = State {
        settings: settings.clone(),
        settings_path,
        notices,
        log_path,
        clips: History::default(),
        clip_query: String::new(),
        open: String::new(),
        opened_at: Instant::now(),
        order: Vec::new(),
        apps: Vec::new(),
        active: None,
        layouts,
        lang: 0,
        sys: Sys::default(),
        perms: Vec::new(),
        weather: None,
        cal_dir: sysutil::data_dir("malva-calendar"),
        pending: None,
        recent: Vec::new(),
        screen,
        place: args.place,
        last_edit: Instant::now() - Duration::from_secs(60),
        size_applied: (0, 0, String::new()),
        banner_for: None,
        banner_timer: Timer::default(),
        pending_brightness: None,
        pending_volume: None,
        brightness_timer: Timer::default(),
        volume_timer: Timer::default(),
        watch_focus: watch_focus.clone(),
        tx: tx.clone(),
    };
    let ctx = Ctx {
        st: Rc::new(RefCell::new(state)),
        bar: bar.as_weak(),
        pop: pop.as_weak(),
        ban: ban.as_weak(),
    };

    spawn_readers(tx, &settings, args.dark, watch_focus, dark);

    // ---- the bar
    {
        let c = ctx.clone();
        bar.on_toggle(move |name| c.toggle(name.as_str()));
        let c = ctx.clone();
        bar.on_switch_app(move |i| {
            let class =
                c.st.borrow()
                    .apps
                    .get(i.max(0) as usize)
                    .map(|a| a.class.clone());
            if let Some(class) = class {
                std::thread::spawn(move || windows::focus(&class));
            }
        });
        bar.window().on_close_requested(|| {
            let _ = slint::quit_event_loop();
            CloseRequestResponse::HideWindow
        });
    }

    // ---- the Malva menu
    {
        let c = ctx.clone();
        pop.on_system_action(move |i| {
            let Some(a) = power::action_of_index(i) else {
                return;
            };
            match (a, power::confirmation(a)) {
                (Action::Recent, _) => c.open_popover("recent"),
                (_, Some((title, message, label))) => {
                    let Some((_, p, _)) = c.windows() else { return };
                    p.set_confirm_title(shared(title));
                    p.set_confirm_message(shared(message));
                    p.set_confirm_label(shared(label));
                    c.st.borrow_mut().pending = Some(a);
                    c.open_popover("confirm");
                }
                _ => {
                    c.close_popover();
                    c.run_action(a);
                }
            }
        });
        let c = ctx.clone();
        pop.on_recent_picked(move |i| {
            let path =
                c.st.borrow()
                    .recent
                    .get(i.max(0) as usize)
                    .map(|r| r.path.display().to_string());
            c.close_popover();
            if let Some(p) = path {
                sysutil::spawn_detached("xdg-open", &[&p]);
            }
        });
        let c = ctx.clone();
        pop.on_confirmed(move || {
            let a = c.st.borrow_mut().pending.take();
            c.close_popover();
            if let Some(a) = a {
                c.run_action(a);
            }
        });
        let c = ctx.clone();
        pop.on_cancelled(move || c.open_popover("system"));
        let c = ctx.clone();
        pop.on_closed(move || c.close_popover());
    }

    // ---- clipboard
    {
        let c = ctx.clone();
        pop.on_clip_picked(move |i| {
            let text = {
                let s = c.st.borrow();
                s.clips
                    .matching(&s.clip_query)
                    .get(i.max(0) as usize)
                    .map(|x| x.text.clone())
            };
            c.close_popover();
            if let Some(t) = text {
                c.st.borrow_mut().clips.push(&t, now());
                std::thread::spawn(move || {
                    clipboard::write_text(&t);
                });
            }
        });
        let c = ctx.clone();
        pop.on_clip_clear(move || {
            c.st.borrow_mut().clips.clear();
            c.push_pop();
        });
        let c = ctx.clone();
        pop.on_clip_search(move |q| {
            c.st.borrow_mut().clip_query = q.to_string();
            c.push_pop();
        });
    }

    // ---- input language
    {
        let c = ctx.clone();
        pop.on_lang_picked(move |i| {
            let i = i.max(0) as usize;
            let (n, picked) = {
                let s = c.st.borrow();
                (s.layouts.len(), s.layouts.get(i).cloned())
            };
            match picked {
                Some(l) => {
                    c.st.borrow_mut().lang = i;
                    std::thread::spawn(move || layouts::switch(i, &l.code));
                    c.close_popover();
                }
                None if i == view::settings_row(n) => {
                    c.close_popover();
                    c.run_action(Action::Settings);
                }
                None => {}
            }
        });
    }

    // ---- accessibility
    {
        let c = ctx.clone();
        pop.on_a11y_changed(move || {
            let Some((_, p, _)) = c.windows() else { return };
            let cmds = {
                let mut s = c.st.borrow_mut();
                s.settings.reduce_motion = p.get_reduce_motion();
                s.settings.high_contrast = p.get_high_contrast();
                s.settings.reduce_transparency = p.get_reduce_transparency();
                s.settings.text_size = p.get_text_size();
                s.settings.gsettings_commands()
            };
            c.save_settings();
            std::thread::spawn(move || {
                for cmd in cmds {
                    let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
                    let _ = sysutil::run(&cmd[0], &args, Duration::from_millis(800));
                }
            });
        });
    }

    // ---- control centre
    {
        let c = ctx.clone();
        pop.on_radio(move |name| {
            let Some((_, p, _)) = c.windows() else { return };
            let name = name.to_string();
            let on = match name.as_str() {
                "airplane" => p.get_airplane(),
                "wifi" => p.get_wifi(),
                "bluetooth" => p.get_bluetooth(),
                _ => p.get_cellular(),
            };
            let tx = c.st.borrow().tx.clone();
            std::thread::spawn(move || {
                network::set(&name, on);
                let _ = tx.send(Msg::Net(network::read()));
            });
        });
        let c = ctx.clone();
        pop.on_brightness_edited(move |v| {
            let mut s = c.st.borrow_mut();
            s.last_edit = Instant::now();
            s.pending_brightness = Some(v);
            let cc = c.clone();
            throttle(&s.brightness_timer, 80, move || {
                let v = cc.st.borrow_mut().pending_brightness.take();
                if let Some(v) = v {
                    std::thread::spawn(move || {
                        brightness::set(v);
                    });
                }
            });
        });
        let c = ctx.clone();
        pop.on_volume_edited(move |v| {
            let mut s = c.st.borrow_mut();
            s.last_edit = Instant::now();
            s.pending_volume = Some(v);
            let cc = c.clone();
            throttle(&s.volume_timer, 80, move || {
                let v = cc.st.borrow_mut().pending_volume.take();
                if let Some(v) = v {
                    std::thread::spawn(move || audio::set(v));
                }
            });
        });
        let c = ctx.clone();
        pop.on_media(move |action| {
            let (player, tx) = {
                let s = c.st.borrow();
                (s.sys.media.as_ref().map(|m| m.player.clone()), s.tx.clone())
            };
            if let Some(p) = player {
                let a = action.to_string();
                std::thread::spawn(move || {
                    media::control(&p, &a);
                    std::thread::sleep(Duration::from_millis(350));
                    let _ = tx.send(Msg::Media(media::read()));
                });
            }
        });
        let c = ctx.clone();
        pop.on_dnd_changed(move |v| {
            c.st.borrow_mut().settings.do_not_disturb = v;
            c.save_settings();
            c.push_bar();
            c.push_pop();
        });
        let c = ctx.clone();
        pop.on_dark_changed(move |v| {
            if let Some((b, _, n)) = c.windows() {
                b.global::<Theme>().set_dark(v);
                n.global::<Theme>().set_dark(v);
            }
            std::thread::spawn(move || {
                let cmd = theme::set_command(v);
                let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
                let _ = sysutil::run(&cmd[0], &args, Duration::from_millis(800));
            });
        });
    }

    // ---- notifications and banners
    {
        let c = ctx.clone();
        pop.on_notice_dismiss(move |id| c.dismiss(id.max(0) as u32));
        let c = ctx.clone();
        pop.on_notice_open(move |id| c.open_notice(id.max(0) as u32));
        let c = ctx.clone();
        pop.on_notices_clear(move || {
            {
                let mut s = c.st.borrow_mut();
                s.notices.clear();
                let _ = std::fs::write(&s.log_path, s.notices.to_log());
            }
            c.push_pop();
        });
        let c = ctx.clone();
        ban.on_clicked(move || {
            let id = c.st.borrow().banner_for;
            c.hide_banner();
            if let Some(id) = id {
                c.open_notice(id);
            }
        });
        let c = ctx.clone();
        ban.on_dismissed(move || c.hide_banner());
    }

    // ---- timers: take what the threads found, keep the clock right, follow the popover's size
    let drain = Timer::default();
    {
        let c = ctx.clone();
        drain.start(TimerMode::Repeated, Duration::from_millis(150), move || {
            c.drain(&rx)
        });
    }
    let clock = Timer::default();
    {
        let c = ctx.clone();
        let last = Rc::new(RefCell::new(0i64));
        clock.start(TimerMode::Repeated, Duration::from_secs(2), move || {
            let minute = now() / 60;
            if *last.borrow() != minute {
                *last.borrow_mut() = minute;
                c.push_bar();
            }
        });
    }
    let follow = Timer::default();
    {
        let c = ctx.clone();
        follow.start(TimerMode::Repeated, Duration::from_millis(150), move || {
            let Some((_, p, _)) = c.windows() else { return };
            let changed = {
                let s = c.st.borrow();
                !s.open.is_empty()
                    && s.size_applied
                        != (
                            p.get_win_w().ceil() as i32,
                            p.get_win_h().ceil() as i32,
                            s.open.clone(),
                        )
            };
            if changed {
                c.apply_geometry();
            }
        });
    }

    // ---- put the bar in place and run
    bar.window()
        .set_size(LogicalSize::new(screen.0 as f32, BAR_HEIGHT as f32));
    bar.window().set_position(LogicalPosition::new(0.0, 0.0));
    ctx.push_bar();
    ctx.push_pop();
    bar.show().expect("cannot show the bar");
    if args.place {
        let w = screen.0;
        std::thread::spawn(move || {
            for ms in [250, 700, 1500] {
                std::thread::sleep(Duration::from_millis(ms));
                placement::dock_bar(w);
            }
        });
    }
    slint::run_event_loop_until_quit().expect("the event loop stopped");
    let _ = std::fs::write(&ctx.st.borrow().log_path, ctx.st.borrow().notices.to_log());
}
