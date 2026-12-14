use crate::{
    access::{self, Node, Snapshot},
    audio::AppVolume,
    data::{self, App, Appearance, ColorTheme, Config, Material},
    geometry::{MeteorFrame, meteors, rounding},
    platform::{self, OUTSIDE, TOGGLE, TRAY},
    render::{Font, Prepared, Rect, Renderer, rect},
    shell::{self, AppAction, CatalogWork, Event, Icon, Work, Worker},
    strings::{self, Text},
    ui::{self, Action, Layout, Palette, Panel, ROW},
};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            LibraryLoader::GetModuleHandleW,
            SystemInformation::GetLocalTime,
            Threading::*,
        },
        UI::{
            Accessibility::*, Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HRESULT, HSTRING, Owned, Result, w},
};

const PREPARE: u32 = WM_APP + 5;
const EDIT_UPDATE: u32 = WM_APP + 6;
const FOCUS_EDIT: u32 = WM_APP + 7;
const ACCESS_CHANGED: u32 = WM_APP + 11;
const START_REFRESH: usize = 3;
const TIP: usize = 2;
const CLOCK: usize = 4;
const MIXER_REFRESH: usize = 5;
const OPEN_SCALE: f32 = 0.978;
const DETAILS_SECONDS: f32 = 0.24;
const MAX_BLUR_DIP: f32 = 24.0;
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}

struct MeteorAnimation {
    started: Instant,
    speed: u32,
    duration_ms: u32,
}

#[derive(Clone, Copy)]
struct Transition {
    from: f32,
    to: f32,
    at: Instant,
    seconds: f32,
}
impl Transition {
    fn fixed(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            at: Instant::now(),
            seconds: 0.0,
        }
    }
    fn progress(self, now: Instant) -> f32 {
        if self.seconds == 0.0 {
            1.0
        } else {
            (now.saturating_duration_since(self.at).as_secs_f32() / self.seconds).min(1.0)
        }
    }
    fn value(self, now: Instant) -> f32 {
        self.to + (self.from - self.to) * (1.0 - self.progress(now)).powi(3)
    }
    fn set(&mut self, to: f32, seconds: f32) {
        if (self.to - to).abs() < 0.01 {
            return;
        }
        let at = Instant::now();
        *self = Self {
            from: self.value(at),
            to,
            at,
            seconds,
        };
    }
}

struct State {
    hwnd: HWND,
    edit: HWND,
    module: HINSTANCE,
    keyboard_hook: Option<platform::KeyboardHook>,
    start_button: Option<crate::start_button::Watch>,
    mouse_hook: Option<HHOOK>,
    config: Config,
    prefs: Appearance,
    worker: Worker,
    renderer: Option<Renderer>,
    preparing: Option<std::sync::mpsc::Receiver<Result<Prepared>>>,
    open_when_ready: bool,
    theme: platform::Theme,
    apps: Vec<App>,
    usage: HashMap<String, u32>,
    icons: HashMap<String, Icon>,
    pending_icons: HashSet<String>,
    query: Vec<u16>,
    composing: Vec<u16>,
    selection: (u32, u32),
    hits: Vec<usize>,
    details: Option<String>,
    details_rotation: HashMap<String, Transition>,
    web_term: Option<String>,
    selected: usize,
    panel: Panel,
    clock: (String, String),
    previous: HWND,
    screen: RECT,
    top: i32,
    width: f32,
    dpi: f32,
    frame_dpi: f32,
    max_height: f32,
    clip: (i32, i32, i32, i32, i32),
    height: Transition,
    alpha: Transition,
    power: Transition,
    beam: Option<MeteorAnimation>,
    visible: bool,
    closing: bool,
    restore: bool,
    hovering: Option<Action>,
    focus: Option<Action>,
    tip: bool,
    drag: Option<Action>,
    capture_shortcut: bool,
    timer: HANDLE,
    frame_due: Option<Instant>,
    interval: Duration,
    scroll: f32,
    last_scan: Instant,
    volume: f32,
    muted: bool,
    mixer_apps: Option<Vec<AppVolume>>,
    mixer_revision: u64,
    mixer_requested: Option<u64>,
    autostart: bool,
    autostart_pending: bool,
    dirty: bool,
    launch_pending: bool,
    elevation_pending: bool,
    taskbar_created: u32,
    open_message: u32,
}
impl State {
    fn new(
        hwnd: HWND,
        edit: HWND,
        module: HINSTANCE,
        config: Config,
        prefs: Appearance,
        worker: Worker,
        timer: HANDLE,
    ) -> Self {
        Self {
            hwnd,
            edit,
            module,
            config,
            prefs,
            worker,
            renderer: None,
            preparing: None,
            open_when_ready: false,
            theme: platform::Theme::read(),
            keyboard_hook: None,
            start_button: None,
            mouse_hook: None,
            apps: Vec::new(),
            usage: HashMap::new(),
            icons: HashMap::new(),
            pending_icons: HashSet::new(),
            query: Vec::new(),
            composing: Vec::new(),
            selection: (0, 0),
            hits: Vec::new(),
            details: None,
            details_rotation: HashMap::new(),
            web_term: None,
            selected: 0,
            panel: Panel::Search,
            clock: (String::new(), String::new()),
            previous: HWND::default(),
            screen: RECT::default(),
            top: 0,
            width: 620.0,
            dpi: 1.0,
            frame_dpi: 1.0,
            max_height: 456.0,
            clip: (0, 0, 0, 0, 0),
            height: Transition::fixed(62.0),
            alpha: Transition::fixed(0.0),
            power: Transition::fixed(0.0),
            beam: None,
            visible: false,
            closing: false,
            restore: false,
            hovering: None,
            focus: None,
            tip: false,
            drag: None,
            capture_shortcut: false,
            timer,
            frame_due: None,
            interval: Duration::from_secs(1) / 60,
            scroll: 0.0,
            last_scan: Instant::now(),
            volume: 0.0,
            muted: false,
            mixer_apps: None,
            mixer_revision: 0,
            mixer_requested: None,
            autostart: false,
            autostart_pending: true,
            dirty: false,
            launch_pending: false,
            elevation_pending: false,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            open_message: unsafe { RegisterWindowMessageW(platform::OPEN_MESSAGE) },
        }
    }
    fn notice(&self, text: Text) {
        platform::tray(self.hwnd, NIM_MODIFY, Some(self.config.text(text)));
    }
    fn initialize(&mut self) {
        self.prepare_graphics();
        platform::hook_target(self.hwnd);
        platform::tray(self.hwnd, NIM_ADD, None);
        self.worker.request_catalog(CatalogWork::Refresh);
        self.worker
            .request(Work::Autostart(None, self.prefs.run_as_admin));
        self.register_shortcut();
    }
    fn register_shortcut(&mut self) {
        // Release the previous binding before installing the configured one.
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
        }
        self.keyboard_hook.take();
        self.start_button.take();
        let win = self.config.shortcut.eq_ignore_ascii_case("win");
        unsafe {
            if !win
                && !platform::shortcut(&self.config.shortcut).is_some_and(|(mods, key)| {
                    RegisterHotKey(Some(self.hwnd), 1, mods, key).is_ok()
                })
            {
                self.notice(strings::SHORTCUT_UNAVAILABLE);
            }
            if win || self.config.replace_start {
                self.keyboard_hook = platform::KeyboardHook::start(self.module);
                if self
                    .keyboard_hook
                    .as_ref()
                    .is_some_and(|hook| hook.handles_mouse)
                {
                    self.start_button = crate::start_button::Watch::new();
                }
                if self.keyboard_hook.is_none() {
                    self.notice(strings::WIN_UNAVAILABLE);
                }
            }
        }
    }
    fn appearance(&mut self) {
        self.theme = platform::Theme::read();
        self.theme.apply(self.hwnd);
        if !self.theme.motion {
            self.beam = None;
            self.alpha = Transition::fixed(self.alpha.to);
            self.height = Transition::fixed(self.height.to);
            self.power = Transition::fixed(self.power.to);
            self.details_rotation.clear();
        }
    }
    fn position(&mut self, anchor: HWND) {
        let monitor = platform::monitor(anchor);
        self.screen = monitor.rcMonitor;
        let pt = POINT {
            x: self.screen.left + 1,
            y: self.screen.top + 1,
        };
        let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        let mut x = 96;
        let mut y = 96;
        unsafe {
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        }
        self.dpi = x as f32 / 96.0;
        let w = (self.screen.right - self.screen.left) as f32 / self.dpi;
        self.width = (self.prefs.width as f32).min((w - 16.0).max(100.0));
        let work_bottom = if self.config.show_taskbar
            && monitor.rcWork.bottom >= self.screen.bottom - (40.0 * self.dpi).round() as i32
        {
            // PixelPerch tucks its dock so rcWork is full-screen; reserve space when we ask the dock out.
            self.screen.bottom - (72.0 * self.dpi).ceil() as i32
        } else {
            monitor.rcWork.bottom
        };
        (self.top, self.max_height) = crate::geometry::viewport(
            self.screen.top,
            self.screen.bottom,
            work_bottom,
            self.dpi,
            self.prefs.input_size as f32,
        );
        let interval = platform::frame_interval(mon);
        if self.interval != interval {
            self.stop_frames();
            self.interval = interval;
        }
    }
    fn layout(&self, now: Instant) -> Layout {
        Layout::make(
            self.width,
            &self.prefs,
            self.panel,
            &self.hits,
            &self.apps,
            self.details_row(),
            self.web_term.is_some(),
            self.power.value(now),
            self.scroll,
            self.mixer_apps.as_deref(),
        )
    }
    fn mixer_app(&self, id: u64) -> Option<&AppVolume> {
        self.mixer_apps.as_deref()?.iter().find(|app| app.id == id)
    }
    fn mixer_icon_id(app: &AppVolume) -> Option<&str> {
        if app.system {
            return None;
        }
        app.aumid.as_deref().or(app.path.as_deref())
    }
    fn mixer_name<'a>(&self, app: &'a AppVolume) -> Cow<'a, str> {
        if app.system {
            self.config.text(strings::SYSTEM_SOUNDS).into()
        } else if let Some(name) = &app.name {
            name.as_str().into()
        } else {
            format!("{} {}", self.config.text(strings::AUDIO_PROCESS), app.pid).into()
        }
    }
    fn refresh_mixer(&mut self) {
        if self.visible
            && !self.closing
            && self.panel == Panel::Volume
            && self.mixer_requested.is_none()
            && !self.drag.is_some_and(|action| action.mixer_id().is_some())
        {
            let revision = self.mixer_revision;
            self.mixer_requested = Some(revision);
            self.worker.request(Work::ReadMixer(revision));
        }
    }
    fn close_mixer(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), MIXER_REFRESH);
        }
        if self.drag.is_some_and(|action| action.mixer_id().is_some()) {
            self.drag = None;
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        self.mixer_apps = None;
        self.mixer_requested = None;
        self.mixer_revision = self.mixer_revision.wrapping_add(1);
        self.worker.request(Work::CloseMixer);
    }
    fn receive_mixer(&mut self, revision: u64, result: Option<Vec<AppVolume>>) {
        if self.mixer_requested != Some(revision) {
            return;
        }
        self.mixer_requested = None;
        if self.mixer_revision != revision
            || self.drag.is_some_and(|action| action.mixer_id().is_some())
        {
            return;
        }
        let mut apps = match result {
            Some(apps) => apps,
            None if self.mixer_apps.is_some() => return,
            None => Vec::new(),
        };
        for app in &mut apps {
            if let Some(id) = &app.aumid
                && let Some(indexed) = self
                    .apps
                    .iter()
                    .find(|indexed| indexed.id.eq_ignore_ascii_case(id))
            {
                app.name = Some(indexed.name.clone());
            }
        }
        apps.sort_by_cached_key(|app| (!app.system, self.mixer_name(app).to_lowercase(), app.id));
        let new: Vec<_> = apps
            .iter()
            .filter_map(Self::mixer_icon_id)
            .filter(|&id| self.pending_icons.insert(id.to_owned()))
            .map(str::to_owned)
            .collect();
        if !new.is_empty() {
            self.worker.request_catalog(CatalogWork::Icons(new));
        }
        if self.mixer_apps.as_ref() == Some(&apps) {
            return;
        }
        let same_rows = self.mixer_apps.as_ref().is_some_and(|previous| {
            previous
                .iter()
                .map(|app| app.id)
                .eq(apps.iter().map(|app| app.id))
        });
        self.mixer_apps = Some(apps);
        if !same_rows {
            if self
                .focus
                .and_then(Action::mixer_id)
                .is_some_and(|id| self.mixer_app(id).is_none())
            {
                self.focus = Some(Action::Level);
                self.access_change(EVENT_OBJECT_FOCUS);
            }
            self.hovering = None;
            self.tip = false;
            let max = (self.layout(Instant::now()).height - self.max_height).max(0.0);
            self.scroll = self.scroll.min(max);
            self.access_change(EVENT_OBJECT_REORDER);
        }
        self.relayout();
    }
    fn set_mixer(&mut self, id: u64, level: Option<u32>, mute: Option<bool>) {
        let Some(app) = self
            .mixer_apps
            .as_mut()
            .and_then(|apps| apps.iter_mut().find(|app| app.id == id))
        else {
            return;
        };
        if let Some(level) = level {
            app.level = level;
        }
        if let Some(mute) = mute {
            app.muted = mute;
        }
        self.mixer_revision = self.mixer_revision.wrapping_add(1);
        self.worker.request(Work::SetAppVolume(id, level, mute));
        self.invalidate();
    }
    fn details_row(&self) -> Option<usize> {
        let id = self.details.as_deref()?;
        self.hits
            .iter()
            .position(|&index| self.apps[index].id == id)
    }
    fn accessible_controls<'a>(
        &self,
        layout: &'a Layout,
    ) -> impl Iterator<Item = (Action, Rect)> + 'a {
        let height = self.height.to;
        layout
            .controls
            .iter()
            .copied()
            .filter(move |(action, area)| {
                area.bottom > 0.0
                    && area.top < height
                    && (layout.is_header(*action) || area.bottom > layout.bar)
            })
    }
    fn access_snapshot(&self) -> Snapshot {
        let (left, top, width, height, _) = self.clip;
        let mut nodes = vec![Node {
            name: "Komet".into(),
            value: None,
            role: ROLE_SYSTEM_CLIENT,
            state: 0,
            bounds: [left, top, width, height],
        }];
        let mut focus = None;
        let mut selected = None;
        let current = self
            .focus
            .or((self.panel == Panel::Search).then_some(Action::Search));
        let layout = self.layout(Instant::now());
        let pixel = |d: f32| (d * self.frame_dpi).round() as i32;
        let bounds = |area: Rect| {
            [
                left + pixel(area.left),
                top + pixel(area.top),
                pixel(area.right - area.left),
                pixel(area.bottom - area.top),
            ]
        };
        for (action, area) in self.accessible_controls(&layout) {
            const FOCUSABLE: u32 = 0x0010_0000;
            const SELECTABLE: u32 = 0x0020_0000;
            let id = nodes.len() as i32;
            let mut state = FOCUSABLE;
            if current == Some(action) {
                state |= STATE_SYSTEM_FOCUSED;
                focus = Some(id);
            }
            let web_label;
            let mixer_label;
            let (label, role, value) = match action {
                Action::WebSearch => {
                    web_label = self.web_label();
                    state |= SELECTABLE | STATE_SYSTEM_SELECTED;
                    selected = Some(id);
                    (web_label.as_str(), ROLE_SYSTEM_LISTITEM, None)
                }
                Action::App(row) => {
                    state |= SELECTABLE;
                    if row == self.selected {
                        state |= STATE_SYSTEM_SELECTED;
                        selected = Some(id);
                    }
                    (
                        &self.apps[self.hits[row]].name[..],
                        ROLE_SYSTEM_LISTITEM,
                        None,
                    )
                }
                Action::AppDetails(row) => {
                    state |= if self.details_row() == Some(row) {
                        STATE_SYSTEM_EXPANDED
                    } else {
                        STATE_SYSTEM_COLLAPSED
                    };
                    (action.label(&self.config), ROLE_SYSTEM_PUSHBUTTON, None)
                }
                Action::AppCommand(AppAction::RunAsAdmin) => (
                    self.config.text(strings::RUN_ADMIN),
                    ROLE_SYSTEM_PUSHBUTTON,
                    None,
                ),
                Action::AppCommand(AppAction::OpenLocation) => (
                    self.config.text(strings::OPEN_LOCATION),
                    ROLE_SYSTEM_PUSHBUTTON,
                    None,
                ),
                Action::Search => (
                    action.label(&self.config),
                    ROLE_SYSTEM_TEXT,
                    Some(String::from_utf16_lossy(&self.query)),
                ),
                Action::ColorTheme => (
                    action.label(&self.config),
                    ROLE_SYSTEM_PUSHBUTTON,
                    Some(self.theme_label(self.prefs.color_theme).into()),
                ),
                Action::Shortcut => (
                    action.label(&self.config),
                    ROLE_SYSTEM_PUSHBUTTON,
                    Some(if self.capture_shortcut {
                        self.config.text(strings::SHORTCUT_PRESS).to_owned()
                    } else {
                        self.config.shortcut.clone()
                    }),
                ),
                Action::MixerLevel(id) => {
                    let Some(app) = self.mixer_app(id) else {
                        continue;
                    };
                    mixer_label = self.mixer_name(app);
                    (
                        mixer_label.as_ref(),
                        ROLE_SYSTEM_SLIDER,
                        Some(app.level.to_string()),
                    )
                }
                Action::MixerMute(id) => {
                    let Some(app) = self.mixer_app(id) else {
                        continue;
                    };
                    if app.muted {
                        state |= STATE_SYSTEM_CHECKED;
                    }
                    let verb = self.config.text(if app.muted {
                        strings::UNMUTE
                    } else {
                        strings::MUTE
                    });
                    mixer_label = Cow::Owned(format!("{verb} {}", self.mixer_name(app)));
                    (mixer_label.as_ref(), ROLE_SYSTEM_CHECKBUTTON, None)
                }
                Action::Beam
                | Action::ShowClock
                | Action::Autostart
                | Action::ShowTaskbar
                | Action::Admin
                | Action::Mode => {
                    let on = match action {
                        Action::Beam => self.prefs.shine,
                        Action::ShowClock => self.prefs.show_clock,
                        Action::Autostart => self.autostart,
                        Action::ShowTaskbar => self.config.show_taskbar,
                        Action::Admin => self.prefs.run_as_admin,
                        _ => self.prefs.material == Material::Glass,
                    };
                    if on {
                        state |= STATE_SYSTEM_CHECKED;
                    }
                    (action.label(&self.config), ROLE_SYSTEM_CHECKBUTTON, None)
                }
                Action::Confirm => {
                    if let Panel::Confirm(choice) = self.panel {
                        (choice.label(&self.config), ROLE_SYSTEM_PUSHBUTTON, None)
                    } else {
                        continue;
                    }
                }
                Action::Power if matches!(self.panel, Panel::Power | Panel::Confirm(_)) => (
                    self.config.text(strings::CLOSE_POWER),
                    ROLE_SYSTEM_PUSHBUTTON,
                    None,
                ),
                _ if action.limits().is_some() => (
                    action.label(&self.config),
                    ROLE_SYSTEM_SLIDER,
                    Some(self.setting(action).to_string()),
                ),
                _ => (action.label(&self.config), ROLE_SYSTEM_PUSHBUTTON, None),
            };
            nodes.push(Node {
                name: label.into(),
                value,
                role,
                state,
                bounds: bounds(area),
            });
        }
        if let Some(area) = layout.clock {
            nodes.push(Node {
                name: format!("{}, {}", self.clock.0, self.clock.1),
                value: None,
                role: ROLE_SYSTEM_STATICTEXT,
                state: 0,
                bounds: bounds(area),
            });
        }
        if let Some(area) = layout.mixer_empty {
            nodes.push(Node {
                name: self.config.text(strings::NO_APP_AUDIO).into(),
                value: None,
                role: ROLE_SYSTEM_STATICTEXT,
                state: 0,
                bounds: bounds(area),
            });
        }
        Snapshot {
            nodes,
            focus,
            selected,
            default_action: self.config.text(strings::ACTIVATE),
        }
    }
    fn access_change(&self, event: u32) {
        if self.visible {
            unsafe {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    ACCESS_CHANGED,
                    WPARAM(event as usize),
                    LPARAM(0),
                );
            }
        }
    }
    fn relayout(&mut self) {
        let height = self.layout(Instant::now()).height;
        self.scroll = self.scroll.min((height - self.max_height).max(0.0));
        self.height.set(
            height.min(self.max_height),
            if self.theme.motion { 0.15 } else { 0.0 },
        );
        self.invalidate();
    }
    fn scroll_by(&mut self, delta: f32) {
        let max = (self.layout(Instant::now()).height - self.max_height).max(0.0);
        let next = (self.scroll + delta).clamp(0.0, max);
        if self.scroll != next {
            self.scroll = next;
            self.hovering = None;
            self.tip = false;
            self.access_change(EVENT_OBJECT_REORDER);
            self.invalidate();
        }
    }
    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn refresh_clock(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), CLOCK);
            if self.visible && !self.closing && self.prefs.show_clock {
                let local = GetLocalTime();
                self.clock = (
                    format!("{:02}:{:02}", local.wHour, local.wMinute),
                    format!("{:02}/{:02}/{:04}", local.wDay, local.wMonth, local.wYear),
                );
                let remaining =
                    60_000 - u32::from(local.wSecond) * 1_000 - u32::from(local.wMilliseconds);
                SetTimer(Some(self.hwnd), CLOCK, remaining, None);
            }
        }
        self.invalidate();
    }
    fn toggle(&mut self) {
        if self.elevation_pending {
            return;
        }
        if self.visible && !self.closing {
            self.dismiss(true);
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        let anchor = if fg == self.hwnd { self.previous } else { fg };
        let above_fullscreen = platform::fullscreen(anchor);
        if fg != self.hwnd {
            self.previous = fg;
        }
        if self.renderer.is_none() {
            if self.preparing.is_none() {
                self.prepare_graphics();
            }
            self.open_when_ready = !self.open_when_ready;
            return;
        }
        self.appearance();
        self.position(if above_fullscreen {
            anchor
        } else {
            HWND::default()
        });
        if !self.visible {
            self.worker.request(Work::Audio(None, None));
            self.query.clear();
            self.composing.clear();
            self.hits.clear();
            self.web_term = None;
            self.selected = 0;
            self.selection = (0, 0);
            self.height = Transition::fixed(self.prefs.input_size as f32);
            self.alpha = Transition::fixed(if self.theme.motion { 0.0 } else { 1.0 });
            unsafe {
                let _ = SetWindowTextW(self.edit, w!(""));
            }
        }
        self.visible = true;
        self.closing = false;
        // Tell PixelPerch whether Komet wants the dock shown (1) or kept tucked (0).
        platform::broadcast(platform::TASKBAR_MESSAGE, usize::from(self.config.show_taskbar));
        self.refresh_clock();
        self.scroll = 0.0;
        self.focus = None;
        self.set_panel(Panel::Search);
        self.alpha
            .set(1.0, if self.theme.motion { 0.115 } else { 0.0 });
        self.play_meteors();
        self.paint(None);
        if !self.visible {
            return;
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            // Even if Windows withholds keyboard focus, a user-invoked launcher belongs above
            // ordinary windows. This changes only our own z-order and avoids attaching input queues.
            let _ = SetWindowPos(
                self.hwnd,
                Some(if above_fullscreen {
                    HWND_TOPMOST
                } else {
                    HWND_TOP
                }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = SetForegroundWindow(self.hwnd);
            if GetForegroundWindow() == self.hwnd {
                let _ = SetFocus(Some(self.edit));
            }
            platform::watch_outside(true);
            if self.mouse_hook.is_none()
                && !self
                    .keyboard_hook
                    .as_ref()
                    .is_some_and(|hook| hook.handles_mouse)
            {
                self.mouse_hook = SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(platform::mouse_hook),
                    Some(self.module),
                    0,
                )
                .ok();
            }
        }
        if self.last_scan.elapsed() > Duration::from_secs(900) {
            self.worker.request_catalog(CatalogWork::Refresh);
            self.last_scan = Instant::now();
        }
    }
    fn dismiss(&mut self, restore: bool) {
        if !self.visible || self.closing {
            return;
        }
        self.closing = true;
        self.restore = restore;
        self.beam = None;
        self.flush();
        self.alpha
            .set(0.0, if self.theme.motion { 0.09 } else { 0.0 });
        if self.theme.motion {
            self.invalidate();
        } else {
            self.hide();
        }
    }
    fn hide(&mut self) {
        self.visible = false;
        self.closing = false;
        self.capture_shortcut = false;
        if self.panel == Panel::Volume {
            self.close_mixer();
        }
        self.stop_frames();
        platform::watch_outside(false);
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIP);
            let _ = KillTimer(Some(self.hwnd), CLOCK);
            if let Some(h) = self.mouse_hook.take() {
                let _ = UnhookWindowsHookEx(h);
            }
            let restore = self.restore
                && GetForegroundWindow() == self.hwnd
                && IsWindow(Some(self.previous)).as_bool();
            if restore {
                let _ = SetForegroundWindow(self.previous);
            }
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
    fn flush(&mut self) {
        if self.dirty {
            self.worker.request(Work::Save(self.prefs.clone()));
            self.dirty = false;
        }
    }
    fn edit_changed(&mut self) {
        let mut buf = [0u16; 257];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf).max(0) as usize };
        unsafe {
            let (a, b) = (&mut self.selection.0, &mut self.selection.1);
            SendMessageW(
                self.edit,
                EM_GETSEL,
                Some(WPARAM(a as *mut u32 as usize)),
                Some(LPARAM(b as *mut u32 as isize)),
            );
        }
        if self.query != buf[..n] {
            self.query.clear();
            self.query.extend_from_slice(&buf[..n]);
            self.selected = 0;
            self.set_panel(Panel::Search);
            self.search();
        }
        self.invalidate();
    }
    fn web_label(&self) -> String {
        let prefix = self.config.text(strings::WEB_SEARCH);
        format!(
            "{prefix} \"{}\"",
            self.web_term.as_deref().unwrap_or_default()
        )
    }
    fn search(&mut self) {
        let limit =
            (((self.max_height - self.prefs.input_size as f32 - 9.0) / ROW) as usize).clamp(1, 8);
        let query = String::from_utf16_lossy(&self.query);
        let term = query.trim();
        self.hits = data::search(&self.apps, &self.usage, term, limit);
        if self.details.is_some() && self.details_row().is_none() {
            self.details = None;
            self.scroll = 0.0;
        }
        self.web_term = (self.hits.is_empty() && !term.is_empty()).then(|| term.to_owned());
        self.selected = self.selected.min(self.hits.len().saturating_sub(1));
        let new: Vec<_> = self
            .hits
            .iter()
            .filter_map(|&i| {
                let id = &self.apps[i].id;
                self.pending_icons.insert(id.clone()).then(|| id.clone())
            })
            .collect();
        self.access_change(EVENT_OBJECT_REORDER);
        if !new.is_empty() {
            self.worker.request_catalog(CatalogWork::Icons(new));
        }
        self.relayout();
    }
    fn read_worker(&mut self) {
        while let Ok(event) = self.worker.events.try_recv() {
            match event {
                Event::Apps(apps) => {
                    self.apps = apps;
                    crate::pages::append(&mut self.apps, self.config.language);
                    if self.visible {
                        self.search();
                    }
                }
                Event::History(usage) => {
                    self.usage = usage;
                    if self.visible && !self.closing && !self.query.is_empty() {
                        self.search();
                    }
                }
                Event::Icon(id, Some(icon)) => {
                    let visible = self.visible
                        && match self.panel {
                            Panel::Search => {
                                self.hits.iter().any(|&index| self.apps[index].id == id)
                            }
                            Panel::Volume => self.mixer_apps.as_deref().is_some_and(|apps| {
                                apps.iter()
                                    .any(|app| Self::mixer_icon_id(app) == Some(id.as_str()))
                            }),
                            _ => false,
                        };
                    self.icons.insert(id, icon);
                    if visible {
                        self.invalidate();
                    }
                }
                Event::Icon(_, None) => {}
                Event::Launch(ok) => {
                    self.launch_pending = false;
                    if ok {
                        self.dismiss(false);
                    } else {
                        self.notice(strings::LAUNCH_ERROR);
                    }
                }
                Event::AppAction(ok) => {
                    if ok {
                        self.dismiss(false);
                    } else {
                        self.notice(strings::APP_ACTION_ERROR);
                    }
                }
                Event::Audio(Some((v, m))) => {
                    if self.drag != Some(Action::Level) {
                        self.volume = v;
                        self.muted = m;
                    }
                    self.invalidate();
                }
                Event::Audio(None) => {}
                Event::Mixer(revision, apps) => self.receive_mixer(revision, apps),
                Event::Autostart(on, failed) => {
                    self.autostart = on;
                    self.autostart_pending = false;
                    if failed {
                        self.notice(strings::AUTOSTART_ERROR);
                    }
                    self.invalidate();
                }
                Event::ElevationFinished(true) => {
                    self.prefs.run_as_admin = true;
                    unsafe { PostQuitMessage(0) }
                }
                Event::ElevationFinished(false) => self.elevation_pending = false,
                Event::SaveFailed => self.notice(strings::SAVE_ERROR),
            }
        }
    }
    fn set_panel(&mut self, panel: Panel) {
        if panel != Panel::Settings {
            self.capture_shortcut = false;
        }
        if self.panel == Panel::Settings && panel != Panel::Settings {
            self.flush();
        }
        if self.panel == Panel::Volume && panel != Panel::Volume {
            self.close_mixer();
        }
        let focus = match panel {
            Panel::Settings => Some(Action::Mode),
            Panel::Volume => Some(Action::Level),
            Panel::Power => Some(Action::Power),
            Panel::Confirm(_) => Some(Action::Cancel),
            Panel::Search => None,
        };
        let focus_changed = self.panel != panel || self.focus != focus;
        self.panel = panel;
        self.details = None;
        self.details_rotation.clear();
        self.scroll = 0.0;
        self.focus = focus;
        self.access_change(EVENT_OBJECT_REORDER);
        if focus_changed {
            self.access_change(EVENT_OBJECT_FOCUS);
        }
        self.hovering = None;
        self.tip = false;
        let open = matches!(panel, Panel::Power | Panel::Confirm(_));
        self.power.set(
            if open { 1.0 } else { 0.0 },
            if self.theme.motion { 0.18 } else { 0.0 },
        );
        if panel == Panel::Volume {
            self.worker.request(Work::Audio(None, None));
            self.refresh_mixer();
            unsafe {
                SetTimer(Some(self.hwnd), MIXER_REFRESH, 200, None);
            }
        }
        self.relayout();
    }
    fn setting(&self, a: Action) -> u32 {
        match a {
            Action::Width => self.prefs.width,
            Action::Input => self.prefs.input_size,
            Action::Radius => self.prefs.roundness(),
            Action::Opacity => self.prefs.opacity,
            Action::Blur => self.prefs.blur,
            Action::Rim => self.prefs.rim,
            Action::MeteorSpeed => self.prefs.meteor_speed,
            Action::MeteorDuration => self.prefs.meteor_duration_ms,
            Action::Level => (self.volume * 100.0).round() as u32,
            Action::MixerLevel(id) => self.mixer_app(id).map_or(0, |app| app.level),
            _ => 0,
        }
    }
    fn set_number(&mut self, a: Action, value: u32) {
        let Some((min, max)) = a.limits() else {
            return;
        };
        let value = value.clamp(min, max);
        if self.setting(a) == value {
            return;
        }
        match a {
            Action::Width => {
                self.prefs.width = value;
                self.position(self.hwnd);
            }
            Action::Input => {
                self.prefs.input_size = value;
                self.position(self.hwnd);
                self.search();
            }
            Action::Radius => self.prefs.set_roundness(value),
            Action::Opacity => self.prefs.opacity = value,
            Action::Blur => self.prefs.blur = value,
            Action::Rim => self.prefs.rim = value,
            Action::MeteorSpeed => self.prefs.meteor_speed = value,
            Action::MeteorDuration => self.prefs.meteor_duration_ms = value,
            Action::Level => {
                self.volume = value as f32 / 100.0;
                let unmute = (self.muted && value > 0).then_some(false);
                if unmute.is_some() {
                    self.muted = false;
                }
                self.worker.request(Work::Audio(Some(self.volume), unmute));
                self.invalidate();
                return;
            }
            Action::MixerLevel(id) => {
                let unmute = self
                    .mixer_app(id)
                    .is_some_and(|app| app.muted && value > 0)
                    .then_some(false);
                self.set_mixer(id, Some(value), unmute);
                return;
            }
            _ => return,
        }
        if matches!(a, Action::MeteorSpeed | Action::MeteorDuration) && self.drag.is_none() {
            self.play_meteors();
        }
        self.dirty = true;
        self.relayout();
    }
    fn play_meteors(&mut self) {
        self.beam =
            (self.visible && !self.closing && self.theme.motion && self.prefs.shine).then(|| {
                MeteorAnimation {
                    started: Instant::now(),
                    speed: self.prefs.meteor_speed,
                    duration_ms: self.prefs.meteor_duration_ms,
                }
            });
    }
    fn activate(&mut self, a: Action) {
        if self.elevation_pending {
            return;
        }
        match a {
            Action::Search => {
                self.set_panel(Panel::Search);
                unsafe {
                    let _ = SetFocus(Some(self.edit));
                }
            }
            Action::Appearance => self.set_panel(if self.panel == Panel::Settings {
                Panel::Search
            } else {
                Panel::Settings
            }),
            Action::Volume => self.set_panel(if self.panel == Panel::Volume {
                Panel::Search
            } else {
                Panel::Volume
            }),
            Action::Power => {
                self.set_panel(if matches!(self.panel, Panel::Power | Panel::Confirm(_)) {
                    Panel::Search
                } else {
                    Panel::Power
                })
            }
            Action::Lock if self.panel == Panel::Power => self.power_action(a),
            Action::Restart | Action::Shutdown if self.panel == Panel::Power => {
                self.set_panel(Panel::Confirm(a))
            }
            Action::Cancel => self.set_panel(Panel::Power),
            Action::Confirm => {
                if let Panel::Confirm(action) = self.panel {
                    self.power_action(action);
                }
            }
            Action::Mode => {
                self.prefs.material = if self.prefs.material == Material::Standard {
                    Material::Glass
                } else {
                    Material::Standard
                };
                self.dirty = true;
                self.flush();
                self.invalidate();
            }
            Action::ColorTheme => self.choose_color_theme(),
            Action::Beam => {
                self.prefs.shine = !self.prefs.shine;
                self.play_meteors();
                self.dirty = true;
                self.flush();
                self.scroll = self
                    .scroll
                    .min((self.layout(Instant::now()).height - self.max_height).max(0.0));
                self.access_change(EVENT_OBJECT_REORDER);
                self.relayout();
            }
            Action::ShowClock => {
                self.prefs.show_clock = !self.prefs.show_clock;
                self.dirty = true;
                self.flush();
                self.refresh_clock();
                self.access_change(EVENT_OBJECT_REORDER);
            }
            Action::ShowTaskbar => {
                self.config.show_taskbar = !self.config.show_taskbar;
                data::save_ini(
                    "showTaskbar",
                    if self.config.show_taskbar {
                        "true"
                    } else {
                        "false"
                    },
                );
                platform::broadcast(platform::TASKBAR_MESSAGE, usize::from(self.config.show_taskbar));
                self.position(self.hwnd);
                self.relayout();
            }
            Action::Shortcut => {
                self.capture_shortcut = !self.capture_shortcut;
                self.invalidate();
            }
            Action::Autostart if !self.autostart_pending => {
                self.autostart_pending = true;
                self.worker.request(Work::Autostart(
                    Some(!self.autostart),
                    self.prefs.run_as_admin && platform::elevated(),
                ));
            }
            Action::Admin if !self.autostart_pending => {
                let enable = !self.prefs.run_as_admin;
                if enable && !platform::elevated() {
                    if !crate::startup::can_elevate() {
                        self.notice(strings::ADMIN_ACCOUNT_REQUIRED);
                        return;
                    }
                    self.elevation_pending = true;
                    self.dismiss(false);
                    self.worker.request(Work::Elevate(self.prefs.clone()));
                } else {
                    self.prefs.run_as_admin = enable;
                    self.dirty = true;
                    self.flush();
                    if self.autostart {
                        self.autostart_pending = true;
                        self.worker.request(Work::Autostart(Some(true), enable));
                    }
                    self.invalidate();
                }
            }
            Action::Mute => {
                self.muted = !self.muted;
                self.worker.request(Work::Audio(None, Some(self.muted)));
                self.invalidate();
            }
            Action::MixerMute(id) => {
                if let Some(app) = self.mixer_app(id) {
                    self.set_mixer(id, None, Some(!app.muted));
                }
            }
            Action::WebSearch if !self.launch_pending => {
                if let Some(term) = &self.web_term {
                    self.launch_pending = true;
                    self.worker
                        .request(Work::OpenUrl(data::google_search(term)));
                }
            }
            Action::App(i) if !self.launch_pending => {
                if let Some(&app) = self.hits.get(i) {
                    self.launch_pending = true;
                    self.worker.request(Work::Launch(self.apps[app].id.clone()));
                }
            }
            Action::AppDetails(row) => self.toggle_details(row),
            Action::AppCommand(command) => {
                if let Some(id) = self.details.clone() {
                    self.worker.request(Work::AppAction(id, command));
                }
            }
            _ => {}
        }
    }
    fn bind_shortcut(&mut self, text: String) {
        self.capture_shortcut = false;
        if text.eq_ignore_ascii_case(&self.config.shortcut) {
            self.invalidate();
            return;
        }
        data::save_ini("shortcut", &text);
        self.config.shortcut = text;
        self.register_shortcut();
        self.invalidate();
    }
    fn capture(&mut self, key: VIRTUAL_KEY) -> bool {
        if key == VK_ESCAPE {
            self.capture_shortcut = false;
            self.invalidate();
            return true;
        }
        // A modifier on its own only prepares the chord.
        if matches!(key, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN) {
            return true;
        }
        let held = |code: VIRTUAL_KEY| unsafe { GetKeyState(code.0 as i32) < 0 };
        if let Some(text) = platform::key_chord(
            held(VK_CONTROL),
            held(VK_SHIFT),
            held(VK_MENU),
            u32::from(key.0),
        ) {
            self.bind_shortcut(text);
        }
        // Keep swallowing input so a refused key does not reach the search box.
        true
    }
    fn power_action(&mut self, action: Action) {
        if platform::power(action).is_ok() {
            self.dismiss(false);
        } else {
            self.notice(strings::POWER_ERROR);
        }
    }
    fn scrub(&mut self, a: Action, x: f32, layout: &Layout) {
        let Some(r) = layout.area(a) else {
            return;
        };
        let r = ui::slider_area(r, a);
        let (min, max) = a.limits().unwrap();
        let fraction = ((x - r.left - 6.0) / (r.right - r.left - 12.0)).clamp(0.0, 1.0);
        self.set_number(a, min + (fraction * (max - min) as f32).round() as u32);
    }
    fn mouse(&mut self, msg: u32, x: f32, y: f32) {
        if self.closing {
            return;
        }
        let l = self.layout(Instant::now());
        if msg == WM_MOUSEMOVE
            && let Some(a) = self.drag
        {
            self.scrub(a, x, &l);
            return;
        }
        let hit = l.hit(x, y);
        if msg == WM_LBUTTONDOWN {
            // Touching another row ends a key capture.
            if self.capture_shortcut && hit != Some(Action::Shortcut) {
                self.capture_shortcut = false;
                self.invalidate();
            }
            if let Some(a) = hit {
                self.focus = None;
                if a == Action::Search
                    && let Some(area) = l.area(a)
                {
                    let width = (area.right - area.left - 51.0).max(1.0);
                    if let Some(index) = self.renderer.as_ref().and_then(|r| {
                        r.hit_query(
                            &self.query,
                            self.selection.1,
                            x - area.left - 40.0,
                            width,
                            self.query_font(),
                        )
                    }) {
                        unsafe {
                            SendMessageW(
                                self.edit,
                                EM_SETSEL,
                                Some(WPARAM(index as usize)),
                                Some(LPARAM(index as isize)),
                            );
                        }
                        self.selection = (index, index);
                    }
                }
                if a.limits().is_some() {
                    self.drag = Some(a);
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.scrub(a, x, &l);
                } else {
                    self.activate(a);
                }
            }
        } else if self.hovering != hit {
            self.hovering = hit;
            self.tip = false;
            self.invalidate();
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIP);
                if hit.is_some_and(|a| {
                    a != Action::Search && ui::icon(a, self.panel, self.muted).is_some()
                }) {
                    SetTimer(Some(self.hwnd), TIP, 600, None);
                }
            }
        }
    }
    fn key(&mut self, key: VIRTUAL_KEY, shift: bool) -> bool {
        if !self.visible || self.closing {
            return false;
        }
        if self.capture_shortcut {
            return self.capture(key);
        }
        match key {
            VK_ESCAPE => {
                if self.panel == Panel::Search {
                    if let Some(row) = self.details_row() {
                        self.toggle_details(row);
                    } else {
                        self.dismiss(true);
                    }
                } else if matches!(self.panel, Panel::Confirm(_)) {
                    self.set_panel(Panel::Power);
                } else {
                    self.set_panel(Panel::Search);
                }
            }
            VK_PRIOR | VK_NEXT if matches!(self.panel, Panel::Settings | Panel::Volume) => {
                let step = (self.max_height - self.prefs.input_size as f32 - 41.0).max(41.0);
                self.scroll_by(if key == VK_NEXT { step } else { -step });
            }
            VK_TAB => {
                let layout = self.layout(Instant::now());
                let all: Vec<_> = layout
                    .controls
                    .iter()
                    .filter(|(a, _)| !matches!(a, Action::App(_) | Action::WebSearch))
                    .collect();
                let current = self.focus.unwrap_or(Action::Search);
                let index = all.iter().position(|(a, _)| *a == current);
                let next = match (index, shift) {
                    (Some(i), true) => (i + all.len() - 1) % all.len(),
                    (Some(i), false) => (i + 1) % all.len(),
                    (None, true) => all.len() - 1,
                    (None, false) => 0,
                };
                let &(action, r) = all[next];
                self.focus = Some(action);
                self.access_change(EVENT_OBJECT_FOCUS);
                if (matches!(self.panel, Panel::Settings | Panel::Volume) || self.details.is_some())
                    && !layout.is_header(action)
                {
                    let max = (layout.height - self.max_height).max(0.0);
                    let adjustment =
                        (r.bottom + 8.0 - self.max_height).max(0.0) + (r.top - layout.bar).min(0.0);
                    self.scroll = (self.scroll + adjustment).clamp(0.0, max);
                }
                self.invalidate();
            }
            VK_RETURN if self.focus.is_some_and(|a| a != Action::Search) => {
                self.activate(self.focus.unwrap())
            }
            VK_RETURN if self.panel == Panel::Search => self.activate(if self.web_term.is_some() {
                Action::WebSearch
            } else {
                Action::App(self.selected)
            }),
            VK_SPACE if self.focus.is_some_and(|a| a != Action::Search) => {
                self.activate(self.focus.unwrap())
            }
            VK_LEFT | VK_RIGHT if self.focus.is_some_and(|a| a.limits().is_some()) => {
                let a = self.focus.unwrap();
                let value = self.setting(a);
                let step = if a == Action::MeteorDuration { 100 } else { 1 };
                self.set_number(
                    a,
                    if key == VK_LEFT {
                        value.saturating_sub(step)
                    } else {
                        value + step
                    },
                );
            }
            VK_UP | VK_DOWN if self.panel == Panel::Search => {
                self.focus = None;
                self.selected = if key == VK_UP {
                    self.selected.saturating_sub(1)
                } else {
                    (self.selected + 1).min(self.hits.len().saturating_sub(1))
                };
                self.invalidate();
            }
            _ => return false,
        }
        true
    }
    fn popup(&self, mut point: POINT, labels: &[&str], checked: Option<usize>) -> Option<usize> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, label) in labels.iter().enumerate() {
                let flags = if checked == Some(i) {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let _ = AppendMenuW(menu, flags, i + 1, &HSTRING::from(*label));
            }
            let _ = ClientToScreen(self.hwnd, &mut point);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                self.hwnd,
                None,
            )
            .0 as usize;
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            selected.checked_sub(1).filter(|&i| i < labels.len())
        }
    }

    fn query_font(&self) -> Font {
        if self.prefs.color_theme == ColorTheme::Coder && self.theme.contrast.is_none() {
            Font::Code
        } else {
            Font::Query
        }
    }

    fn theme_label(&self, color: ColorTheme) -> &'static str {
        self.config.text(match color {
            ColorTheme::System => strings::SYSTEM_THEME,
            ColorTheme::Light => strings::LIGHT_THEME,
            ColorTheme::Dark => strings::DARK_THEME,
            ColorTheme::Graphite => strings::GRAPHITE,
            ColorTheme::Porcelain => strings::PORCELAIN,
            ColorTheme::Linen => strings::LINEN,
            ColorTheme::Pixel => strings::PIXEL,
            ColorTheme::MaterialUI => strings::MATERIAL_UI,
            ColorTheme::Coder => strings::CODER,
            ColorTheme::GayMode => strings::GAY_MODE,
        })
    }

    fn choose_color_theme(&mut self) {
        let choices = ColorTheme::ALL;
        let labels = choices.map(|color| self.theme_label(color));
        let Some(area) = self.layout(Instant::now()).area(Action::ColorTheme) else {
            return;
        };
        let point = POINT {
            x: ((area.right - 150.0) * self.frame_dpi).round() as i32,
            y: (area.bottom * self.frame_dpi).round() as i32,
        };
        let checked = choices
            .iter()
            .position(|color| *color == self.prefs.color_theme);
        if let Some(index) = self.popup(point, &labels, checked) {
            self.prefs.color_theme = choices[index];
            self.dirty = true;
            self.flush();
            self.invalidate();
        }
    }

    fn toggle_details(&mut self, row: usize) {
        let Some(&index) = self.hits.get(row) else {
            return;
        };
        if self.apps[index].is_page() {
            return;
        }
        let id = self.apps[index].id.clone();
        let previous = self.details.take();
        let expanded = previous.as_ref() != Some(&id);
        if self.theme.motion {
            if let Some(previous) = previous {
                self.details_rotation
                    .entry(previous)
                    .or_insert_with(|| Transition::fixed(1.0))
                    .set(0.0, DETAILS_SECONDS);
            }
            if expanded {
                self.details_rotation
                    .entry(id.clone())
                    .or_insert_with(|| Transition::fixed(0.0))
                    .set(1.0, DETAILS_SECONDS);
            }
        }
        self.details = expanded.then_some(id);
        self.selected = row;
        self.focus = Some(Action::AppDetails(row));
        self.hovering = None;
        self.scroll = 0.0;
        if self.details.is_some() {
            let layout = self.layout(Instant::now());
            if let Some(last) = layout.area(Action::AppCommand(AppAction::OpenLocation)) {
                self.scroll = (last.bottom + 6.0 - self.max_height).max(0.0);
            }
        }
        self.access_change(EVENT_OBJECT_REORDER);
        self.access_change(EVENT_OBJECT_FOCUS);
        self.relayout();
    }

    fn tray_menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                1,
                &HSTRING::from(self.config.text(strings::OPEN)),
            );
            let flags = MF_STRING
                | if self.autostart {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(
                menu,
                flags,
                2,
                &HSTRING::from(Action::Autostart.label(&self.config)),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                3,
                &HSTRING::from(self.config.text(strings::QUIT)),
            );
            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let _ = SetForegroundWindow(self.hwnd);
            let action = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                self.hwnd,
                None,
            )
            .0;
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            match action {
                1 => self.toggle(),
                2 => self.activate(Action::Autostart),
                3 => PostQuitMessage(0),
                _ => {}
            }
        }
    }
    fn stop_frames(&mut self) {
        if self.frame_due.take().is_some() {
            unsafe {
                let _ = CancelWaitableTimer(self.timer);
            }
        }
    }
    fn schedule_frame(&mut self, previous: Instant) {
        let now = Instant::now();
        // Keep the display cadence when a frame runs late, skipping expired deadlines.
        let intervals =
            now.saturating_duration_since(previous).as_nanos() / self.interval.as_nanos();
        let next = previous + self.interval * (intervals as u32 + 1);
        let delay = next.duration_since(now).as_nanos().div_ceil(100).max(1) as i64;
        unsafe {
            if SetWaitableTimer(self.timer, &-delay, 0, None, None, false).is_ok() {
                self.frame_due = Some(next);
            }
        }
    }
    fn prepare_graphics(&mut self) {
        let (send, receive) = std::sync::mpsc::channel();
        let target = self.hwnd.0 as usize;
        let thread = std::thread::Builder::new()
            .name("Graphics initialization".into())
            .spawn(move || {
                if send.send(Prepared::load()).is_ok() {
                    unsafe {
                        let _ =
                            PostMessageW(Some(HWND(target as _)), PREPARE, WPARAM(0), LPARAM(0));
                    }
                }
            });
        if thread.is_ok() {
            self.preparing = Some(receive);
        }
    }

    fn graphics_ready(&mut self) {
        let Some(result) = self.preparing.take().and_then(|job| job.try_recv().ok()) else {
            return;
        };
        let requested = std::mem::take(&mut self.open_when_ready);
        match result.and_then(|prepared| Renderer::attach(self.hwnd, prepared)) {
            Ok(renderer) => {
                self.renderer = Some(renderer);
                if requested {
                    self.toggle();
                }
            }
            Err(error) => {
                eprintln!("Graphics initialization: {error}");
                self.notice(strings::GRAPHICS_ERROR);
            }
        }
    }

    fn paint(&mut self, previous_frame: Option<Instant>) {
        if self.renderer.is_none() {
            return;
        }
        if !self.visible {
            return;
        }
        let now = Instant::now();
        if self.closing && self.alpha.progress(now) >= 1.0 {
            self.hide();
            return;
        }
        let height = self.height.value(now).max(32.0).min(self.max_height);
        let layout = self.layout(now);
        let alpha = self.alpha.value(now);
        let meteor = self.beam.as_ref().and_then(|animation| {
            meteors(
                now.duration_since(animation.started).as_secs_f32(),
                animation.speed,
                animation.duration_ms,
            )
        });
        if meteor.is_none() {
            self.beam = None;
        }
        self.details_rotation
            .retain(|_, turn| turn.progress(now) < 1.0);
        let animate = self.height.progress(now) < 1.0
            || self.alpha.progress(now) < 1.0
            || self.power.progress(now) < 1.0
            || !self.details_rotation.is_empty()
            || meteor.is_some();
        if !animate {
            self.stop_frames();
        }
        let outer_roundness = if self.prefs.material == Material::Glass {
            100.0
        } else {
            self.prefs.roundness() as f32
        };
        let radius = rounding(layout.width, layout.bar, outer_roundness);
        let scale = if self.theme.motion {
            OPEN_SCALE + (1.0 - OPEN_SCALE) * alpha
        } else {
            1.0
        };
        self.frame_dpi = self.dpi * scale;
        let pixel = |d: f32| (d * self.frame_dpi).round() as i32;
        let (w, h) = (pixel(layout.width), pixel(height));
        let r = pixel(radius).min(w.min(h) / 2);
        let bounds = rect(
            0.0,
            0.0,
            w as f32 / self.frame_dpi,
            h as f32 / self.frame_dpi,
        );
        let radius = r as f32 / self.frame_dpi;
        let x = self.screen.left + (self.screen.right - self.screen.left - w) / 2;
        let y = self.top;
        if self.clip != (x, y, w, h, r) {
            // Clip the native backdrop before exposing any newly expanded area.
            platform::region(self.hwnd, w, h, r);
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            }
            self.clip = (x, y, w, h, r);
        }
        let mut renderer = self.renderer.take().unwrap();
        let blur_radius = if self.theme.transparency {
            MAX_BLUR_DIP * self.dpi * (self.prefs.blur as f32 / 100.0)
        } else {
            0.0
        };
        let has_backdrop = renderer.update_backdrop((w, h, r), alpha, blur_radius);
        let palette = Palette::new(&self.theme, &self.prefs, has_backdrop);
        // Reserve the steady-size surface so a scale transition doesn't reallocate it.
        let target = (
            (layout.width * self.dpi).round() as i32,
            (self.max_height.min(480.0).max(height) * self.dpi).round() as i32,
        );
        let result = renderer.frame(target, (w, h), self.frame_dpi, alpha, |frame| {
            self.draw(frame, &layout, bounds, radius, &palette, meteor, now)
        });
        if result.is_ok() {
            self.renderer = Some(renderer);
            if animate && self.frame_due.is_none() {
                self.schedule_frame(previous_frame.unwrap_or(now));
            }
        } else {
            eprintln!("Graphics frame: {result:?}");
            self.hide();
            self.prepare_graphics();
        }
    }
    fn draw(
        &self,
        f: &mut crate::render::Frame<'_>,
        l: &Layout,
        bounds: Rect,
        radius: f32,
        p: &Palette,
        meteor: Option<MeteorFrame>,
        now: Instant,
    ) {
        let percent = self.prefs.roundness() as f32;
        ui::decoration(f, bounds, radius, p, &self.prefs, &self.theme);
        if let Some(area) = l.clock {
            let w = area.right - area.left;
            f.text_center(
                &self.clock.0,
                rect(area.left, area.top + 3.0, w, 19.0),
                Font::ClockTime,
                p.ink,
            );
            f.text_center(
                &self.clock.1,
                rect(area.left, area.top + 22.0, w, 15.0),
                Font::ClockDate,
                p.ink,
            );
        }
        if let Some(area) = l.mixer_empty {
            f.text_center(
                self.config.text(strings::NO_APP_AUDIO),
                area,
                Font::Small,
                p.hint,
            );
        }
        for &(a, area) in &l.controls {
            if area.top >= bounds.bottom || (!l.is_header(a) && area.bottom <= l.bar) {
                continue;
            }
            let clipped = !l.is_header(a) && area.top < l.bar;
            if clipped {
                f.push_clip(rect(0.0, l.bar, l.width, (bounds.bottom - l.bar).max(0.0)));
            }
            let hot = self.hovering == Some(a) || self.focus == Some(a);
            let mixer_label;
            let label = if let Action::MixerLevel(id) = a
                && let Some(app) = self.mixer_app(id)
            {
                mixer_label = self.mixer_name(app);
                mixer_label.as_ref()
            } else {
                a.label(&self.config)
            };
            let w = area.right - area.left;
            let h = area.bottom - area.top;
            let round = rounding(w, h, percent);
            if a == Action::Search {
                f.rounded(area, round, p.well, Some(p.well_edge));
                let font = self.query_font();
                if font == Font::Code {
                    f.text_center(
                        ">_",
                        rect(area.left + 10.0, area.top, 24.0, h),
                        font,
                        p.accent,
                    );
                } else {
                    let icon = match self.prefs.color_theme {
                        ColorTheme::MaterialUI | ColorTheme::GayMode => p.accent,
                        _ => p.ink,
                    };
                    f.search_icon(area.left + 12.0, area.top + (h - 20.0) / 2.0, icon);
                }
                let text = rect(area.left + 40.0, area.top, (w - 51.0).max(1.0), h);
                let focused = self.panel == Panel::Search
                    && matches!(self.focus, None | Some(Action::Search));
                if self.query.is_empty() && self.composing.is_empty() {
                    let mut ink = p.ink;
                    if p.focus_outline.is_none() {
                        ink.a *= 0.74;
                    }
                    f.placeholder(label, text, ink, font);
                } else {
                    f.query(
                        &self.query,
                        &self.composing,
                        self.selection,
                        text,
                        p,
                        focused,
                        font,
                    );
                }
            } else if let Action::App(i) = a {
                let app = &self.apps[self.hits[i]];
                let selected = i == self.selected;
                let ink = if selected { p.selected_ink } else { p.ink };
                if hot || selected {
                    f.rounded(
                        area,
                        round,
                        if selected { p.select } else { p.hover },
                        p.focus_outline.map(|_| ink),
                    );
                }
                let icon_area = rect(area.left + 12.0, area.top + 9.0, 25.0, 25.0);
                if let Some(icon) = self.icons.get(&app.id) {
                    f.icon(&app.id, icon, icon_area);
                } else {
                    f.rounded(icon_area, rounding(25.0, 25.0, percent), p.hover, None);
                }
                f.text(
                    &app.name,
                    rect(area.left + 50.0, area.top, w - 100.0, h),
                    Font::Body,
                    ink,
                );
            } else if let Action::AppDetails(row) = a {
                let id = &self.apps[self.hits[row]].id;
                let expanded = self.details.as_ref() == Some(id);
                let angle = self
                    .details_rotation
                    .get(id)
                    .map_or(if expanded { 180.0 } else { 0.0 }, |turn| {
                        turn.value(now) * 180.0
                    });
                f.rounded(
                    area,
                    round,
                    if hot || expanded { p.hover } else { p.well },
                    if hot { p.focus_outline } else { None },
                );
                f.chevron(area, angle, p.ink);
            } else if let Action::AppCommand(command) = a {
                let delay = match command {
                    AppAction::RunAsAdmin => 0.0,
                    AppAction::OpenLocation => 0.05,
                    AppAction::Uninstall => 0.10,
                };
                let opacity = self
                    .details
                    .as_ref()
                    .and_then(|id| self.details_rotation.get(id))
                    .map_or(1.0, |turn| {
                        let t =
                            ((turn.progress(now) * DETAILS_SECONDS - delay) / 0.14).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    });
                f.with_opacity(opacity, |f| {
                    f.rounded(
                        area,
                        round,
                        if hot { p.hover } else { p.well },
                        if hot { p.focus_outline } else { None },
                    );
                    f.text_center(
                        label,
                        rect(area.left + 7.0, area.top, w - 14.0, h),
                        Font::Small,
                        p.ink,
                    );
                });
            } else if a == Action::WebSearch {
                f.rounded(
                    area,
                    round,
                    p.select,
                    p.focus_outline.map(|_| p.selected_ink),
                );
                f.text(
                    "\u{e774}",
                    rect(area.left + 15.0, area.top, 24.0, h),
                    Font::Symbol,
                    p.focus_outline.map_or(p.accent, |_| p.selected_ink),
                );
                f.text(
                    &self.web_label(),
                    rect(area.left + 50.0, area.top, w - 65.0, h),
                    Font::Body,
                    p.selected_ink,
                );
            } else if a == Action::ColorTheme {
                f.rounded(
                    area,
                    round,
                    if hot { p.hover } else { p.well },
                    if hot { p.focus_outline } else { None },
                );
                f.text(
                    label,
                    rect(area.left + 14.0, area.top, w * 0.48 - 14.0, h),
                    Font::Body,
                    p.ink,
                );
                f.text_right(
                    self.theme_label(self.prefs.color_theme),
                    rect(area.left + w * 0.48, area.top, w * 0.52 - 40.0, h),
                    Font::Body,
                    p.ink,
                );
                f.chevron(rect(area.right - 35.0, area.top, 19.0, h), 0.0, p.ink);
            } else if a == Action::Shortcut {
                let capturing = self.capture_shortcut;
                f.rounded(
                    area,
                    round,
                    if capturing {
                        p.select
                    } else if hot {
                        p.hover
                    } else {
                        p.well
                    },
                    if hot || capturing {
                        p.focus_outline
                    } else {
                        None
                    },
                );
                let ink = if capturing { p.selected_ink } else { p.ink };
                f.text(
                    label,
                    rect(area.left + 14.0, area.top, w * 0.48 - 14.0, h),
                    Font::Body,
                    ink,
                );
                let value = if capturing {
                    self.config.text(strings::SHORTCUT_PRESS)
                } else {
                    self.config.shortcut.as_str()
                };
                f.text_right(
                    value,
                    rect(area.left + w * 0.48, area.top, w * 0.52 - 20.0, h),
                    Font::Body,
                    if capturing { p.selected_ink } else { p.hint },
                );
            } else if let Some((min, max)) = a.limits() {
                let value = self.setting(a);
                let track = ui::slider_area(area, a);
                if hot || a != Action::Level {
                    f.rounded(
                        area,
                        round,
                        if hot { p.hover } else { p.well },
                        if hot { p.focus_outline } else { None },
                    );
                }
                if let Action::MixerLevel(id) = a {
                    let icon_area = rect(area.left + 10.0, area.top + (h - 20.0) * 0.5, 20.0, 20.0);
                    if let Some(app) = self.mixer_app(id) {
                        if let Some(icon_id) = Self::mixer_icon_id(app)
                            && let Some(icon) = self.icons.get(icon_id)
                        {
                            f.icon(icon_id, icon, icon_area);
                        } else if app.system {
                            f.text_center("\u{e767}", icon_area, Font::Symbol, p.hint);
                        } else {
                            f.rounded(icon_area, rounding(20.0, 20.0, percent), p.hover, None);
                        }
                    }
                    f.text(
                        label,
                        rect(
                            area.left + 38.0,
                            area.top,
                            (track.left - area.left - 44.0).max(1.0),
                            h,
                        ),
                        Font::Body,
                        p.ink,
                    );
                } else if a != Action::Level {
                    f.text(
                        label,
                        rect(area.left + 14.0, area.top, track.left - area.left - 20.0, h),
                        Font::Body,
                        p.ink,
                    );
                }
                ui::slider(
                    f,
                    track,
                    rounding(10.0, 10.0, percent),
                    (value - min) as f32 / (max - min) as f32,
                    p,
                );
                let label = match a {
                    Action::Width | Action::Input => value.to_string(),
                    Action::MeteorDuration => format!("{:.1} s", value as f32 / 1000.0),
                    _ => format!("{value}%"),
                };
                f.text_right(
                    &label,
                    rect(
                        track.right + 4.0,
                        area.top,
                        area.right
                            - track.right
                            - if matches!(a, Action::MixerLevel(_)) {
                                14.0
                            } else {
                                22.0
                            },
                        h,
                    ),
                    Font::Small,
                    p.hint,
                );
            } else if matches!(
                a,
                Action::Mode
                    | Action::Beam
                    | Action::ShowClock
                    | Action::Autostart
                    | Action::ShowTaskbar
                    | Action::Admin
            ) {
                let checked = match a {
                    Action::Mode => self.prefs.material == Material::Glass,
                    Action::Beam => self.prefs.shine,
                    Action::ShowClock => self.prefs.show_clock,
                    Action::Autostart => self.autostart,
                    Action::ShowTaskbar => self.config.show_taskbar,
                    _ => self.prefs.run_as_admin,
                };
                f.rounded(
                    area,
                    round,
                    if hot { p.hover } else { p.well },
                    if hot { p.focus_outline } else { None },
                );
                f.text(
                    label,
                    rect(area.left + 14.0, area.top, w - 74.0, h),
                    Font::Body,
                    p.ink,
                );
                let switch = rect(area.right - 52.0, area.top + (h - 17.0) / 2.0, 34.0, 17.0);
                f.rounded(
                    switch,
                    rounding(34.0, 17.0, percent),
                    if checked { p.select } else { p.hover },
                    Some(p.edge),
                );
                f.rounded(
                    rect(
                        switch.left + if checked { 18.0 } else { 3.0 },
                        switch.top + 2.0,
                        13.0,
                        13.0,
                    ),
                    rounding(13.0, 13.0, percent),
                    if checked {
                        p.focus_outline.map_or(p.accent, |_| p.selected_ink)
                    } else {
                        p.hint
                    },
                    None,
                );
            } else {
                let muted = match a {
                    Action::MixerMute(id) => self.mixer_app(id).is_some_and(|app| app.muted),
                    _ => self.muted,
                };
                let glyph = ui::icon(a, self.panel, muted);
                let label = if a == Action::Confirm
                    && let Panel::Confirm(action) = self.panel
                {
                    action.label(&self.config)
                } else {
                    glyph.unwrap_or(label)
                };
                let active = (a == Action::Appearance && self.panel == Panel::Settings)
                    || (matches!(a, Action::MixerMute(_)) && muted);
                if matches!(a, Action::Lock | Action::Restart | Action::Shutdown) {
                    f.with_opacity(self.power.value(now).powf(1.7), |f| {
                        ui::button(f, area, label, false, hot, percent, p, true)
                    });
                } else {
                    ui::button(f, area, label, active, hot, percent, p, glyph.is_some());
                }
            }
            if clipped {
                f.pop_clip();
            }
        }
        if self.panel == Panel::Settings
            && l.height > self.max_height
            && bounds.bottom > l.bar + 44.0
        {
            let track = bounds.bottom - l.bar - 21.0;
            let size = (track * (self.max_height - l.bar) / (l.height - l.bar)).max(20.0);
            let y = l.bar + 4.0 + (track - size) * self.scroll / (l.height - self.max_height);
            f.rounded(rect(l.width - 12.0, y, 3.0, size), 1.5, p.hint, None);
        }
        if self.tip
            && let Some(a) = self.hovering
            && let Some(r) = l.area(a)
        {
            let text =
                if a == Action::Power && matches!(self.panel, Panel::Power | Panel::Confirm(_)) {
                    self.config.text(strings::CLOSE)
                } else if let Action::MixerMute(id) = a
                    && self.mixer_app(id).is_some_and(|app| app.muted)
                {
                    self.config.text(strings::UNMUTE)
                } else {
                    a.label(&self.config)
                };
            let tip = rect(
                (r.left - 115.0).max(12.0),
                (l.bar - 21.0).max(9.0),
                115.0,
                19.0,
            );
            let mut fill = p.base;
            if p.focus_outline.is_none() {
                fill.a = 0.98;
            }
            f.rounded(tip, rounding(115.0, 19.0, percent), fill, Some(p.edge));
            f.text_center(text, tip, Font::Small, p.ink);
        }
        if let Some(frame) = meteor {
            let (rim, radius) = ui::border_rim(bounds, radius);
            f.border_meteors(rim, radius, frame);
        }
    }
    fn message(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match msg {
            TOGGLE | WM_HOTKEY => self.toggle(),
            WM_PAINT => {
                unsafe {
                    let _ = ValidateRect(Some(self.hwnd), None);
                }
                self.paint(None);
            }
            PREPARE => self.graphics_ready(),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCCALCSIZE => return Some(LRESULT(0)),
            WM_CLOSE => unsafe { PostQuitMessage(0) },
            WM_ACTIVATE => {
                if w.0 & 0xffff == WA_INACTIVE as usize {
                    self.dismiss(false);
                } else {
                    unsafe {
                        let _ = PostMessageW(Some(self.hwnd), FOCUS_EDIT, WPARAM(0), LPARAM(0));
                    }
                }
            }
            FOCUS_EDIT => unsafe {
                if self.visible && !self.closing && GetForegroundWindow() == self.hwnd {
                    let _ = SetFocus(Some(self.edit));
                }
            },
            access::INVOKE | access::SELECT | access::VALUE if self.visible && !self.closing => {
                let layout = self.layout(Instant::now());
                let action = self
                    .accessible_controls(&layout)
                    .nth((l.0 as usize).saturating_sub(1))
                    .map(|(action, _)| action);
                if l.0 > 0
                    && let Some(action) = action
                {
                    match msg {
                        access::INVOKE => self.activate(action),
                        access::VALUE => self.set_number(action, w.0 as u32),
                        _ => {
                            if let Action::App(row) = action {
                                self.selected = row;
                                self.focus = None;
                            } else {
                                self.focus = Some(action);
                            }
                            self.invalidate();
                            self.access_change(EVENT_OBJECT_FOCUS);
                        }
                    }
                }
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED | WM_SYSCOLORCHANGE => {
                self.appearance();
                if msg == WM_SYSCOLORCHANGE {
                    unsafe {
                        SendMessageW(self.edit, msg, Some(w), Some(l));
                    }
                }
                if self.visible {
                    if msg == WM_SETTINGCHANGE && w.0 == SPI_SETWORKAREA.0 as usize {
                        self.position(self.hwnd);
                        self.search();
                    }
                    self.invalidate();
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                if let Some(start) = &self.start_button {
                    start.refresh();
                }
                if self.visible {
                    self.position(self.hwnd);
                    self.search();
                }
            }
            shell::READY => self.read_worker(),
            EDIT_UPDATE => self.edit_changed(),
            WM_COMMAND if l.0 == self.edit.0 as isize && w.0 >> 16 == EN_CHANGE as usize => unsafe {
                let _ = PostMessageW(Some(self.hwnd), EDIT_UPDATE, WPARAM(0), LPARAM(0));
            },
            WM_LBUTTONDOWN | WM_MOUSEMOVE => self.mouse(
                msg,
                (l.0 as i16) as f32 / self.frame_dpi,
                ((l.0 >> 16) as i16) as f32 / self.frame_dpi,
            ),
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if let Some(action) = self.drag.take() {
                    self.flush();
                    if matches!(action, Action::MeteorSpeed | Action::MeteorDuration) {
                        self.play_meteors();
                        self.invalidate();
                    }
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
            }
            WM_MOUSEWHEEL
                if matches!(self.panel, Panel::Settings | Panel::Volume)
                    || self.details.is_some() =>
            {
                let delta = (w.0 >> 16) as i16 as f32;
                self.scroll_by(-delta / 3.0);
            }
            crate::start_button::CHANGED if self.start_button.is_some() => unsafe {
                SetTimer(Some(self.hwnd), START_REFRESH, 120, None);
            },
            WM_TIMER if w.0 == START_REFRESH => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), START_REFRESH);
                }
                if let Some(start) = &self.start_button {
                    start.refresh();
                }
            }
            WM_TIMER if w.0 == TIP => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), TIP);
                }
                self.tip = true;
                self.invalidate();
            }
            WM_TIMER if w.0 == CLOCK => self.refresh_clock(),
            WM_TIMER if w.0 == MIXER_REFRESH => self.refresh_mixer(),
            WM_TIMECHANGE if self.visible && self.prefs.show_clock => self.refresh_clock(),
            OUTSIDE if self.visible => {
                let pt = POINT {
                    x: w.0 as i32,
                    y: l.0 as i32,
                };
                let other = unsafe { WindowFromPoint(pt) };
                if other != self.hwnd && other != self.edit {
                    self.dismiss(true);
                }
            }
            TRAY if l.0 as u32 == WM_LBUTTONUP => self.toggle(),
            TRAY if l.0 as u32 == WM_RBUTTONUP => self.tray_menu(),
            _ if self.open_message != 0 && msg == self.open_message => {
                // PixelPerch asks this copy to show the launcher; WPARAM 1 toggles it.
                if w.0 != 0 || !self.visible || self.closing {
                    self.toggle();
                }
            }
            _ if msg == self.taskbar_created => {
                platform::tray(self.hwnd, NIM_ADD, None);
                if let Some(start) = &mut self.start_button {
                    start.reconnect();
                }
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_GETOBJECT && l.0 as i32 == OBJID_CLIENT.0 {
        return access::window_object(hwnd, w);
    }
    if msg == ACCESS_CHANGED {
        access::refresh(hwnd);
        let event = w.0 as u32;
        let child = if event == EVENT_OBJECT_FOCUS {
            accessible_snapshot(hwnd)
                .and_then(|data| data.focus)
                .unwrap_or(0)
        } else {
            0
        };
        unsafe {
            NotifyWinEvent(event, hwnd, OBJID_CLIENT.0, child);
        }
        return LRESULT(0);
    }
    let result = STATE.with(|s| {
        s.try_borrow_mut()
            .ok()
            .and_then(|mut s| s.as_mut().and_then(|s| s.message(msg, w, l)))
    });
    if msg == WM_PAINT {
        access::refresh(hwnd);
    }
    result.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, w, l) })
}
extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_MOUSEWHEEL
            && let Ok(parent) = GetParent(hwnd)
        {
            return SendMessageW(parent, msg, Some(w), Some(l));
        }
        let select_all = (msg == WM_CHAR && w.0 == 1)
            || (msg == WM_KEYDOWN
                && w.0 == b'A' as usize
                && GetKeyState(VK_CONTROL.0 as i32) < 0
                && GetKeyState(VK_MENU.0 as i32) >= 0);
        if select_all && !platform::ime_composing(hwnd) {
            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            let _ = PostMessageW(
                Some(GetParent(hwnd).unwrap_or_default()),
                EDIT_UPDATE,
                WPARAM(0),
                LPARAM(0),
            );
            return LRESULT(0);
        }
        // TranslateMessage already queued WM_CHAR for Space. Handle that message once.
        let space = w.0 == VK_SPACE.0 as usize;
        // Alt combinations arrive as WM_SYSKEYDOWN, which only a key capture needs.
        let system = msg == WM_SYSKEYDOWN && capturing();
        let shortcut = ((msg == WM_KEYDOWN || system) && !space) || (msg == WM_CHAR && space);
        if shortcut && !platform::ime_composing(hwnd) {
            let key = VIRTUAL_KEY(w.0 as u16);
            let dealt = STATE.with(|s| {
                s.try_borrow_mut()
                    .ok()
                    .and_then(|mut s| {
                        s.as_mut()
                            .map(|s| s.key(key, GetKeyState(VK_SHIFT.0 as i32) < 0))
                    })
                    .unwrap_or(false)
            });
            if dealt {
                return LRESULT(0);
            }
        }
        if msg == WM_CHAR && matches!(w.0, 9 | 13 | 27) && !platform::ime_composing(hwnd) {
            return LRESULT(0);
        }
        let result = DefSubclassProc(hwnd, msg, w, l);
        if matches!(msg, WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION) {
            STATE.with(|slot| {
                if let Ok(mut state) = slot.try_borrow_mut()
                    && let Some(state) = state.as_mut()
                {
                    state.composing = if msg == WM_IME_COMPOSITION {
                        platform::ime_text(hwnd)
                    } else {
                        Vec::new()
                    };
                    state.invalidate();
                }
            });
        }
        if matches!(
            msg,
            WM_CHAR | WM_KEYUP | WM_PASTE | WM_CUT | WM_UNDO | WM_IME_COMPOSITION
        ) {
            let _ = PostMessageW(
                Some(GetParent(hwnd).unwrap_or_default()),
                EDIT_UPDATE,
                WPARAM(0),
                LPARAM(0),
            );
        }
        result
    }
}
pub fn accessible_snapshot(hwnd: HWND) -> Option<Snapshot> {
    STATE.with(|s| {
        s.try_borrow().ok().and_then(|guard| {
            guard
                .as_ref()
                .filter(|s| s.hwnd == hwnd)
                .map(State::access_snapshot)
        })
    })
}
fn capturing() -> bool {
    STATE.with(|s| {
        s.try_borrow()
            .ok()
            .and_then(|guard| guard.as_ref().map(|state| state.capture_shortcut))
            .unwrap_or(false)
    })
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
fn wait_for_predecessor(pid: u32) -> Result<bool> {
    unsafe {
        let process = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(process) => Owned::new(process),
            Err(error) if error.code() == HRESULT::from_win32(ERROR_INVALID_PARAMETER.0) => {
                return Ok(true);
            }
            Err(error) => return Err(error),
        };
        match WaitForSingleObject(*process, 5000) {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(Error::from_thread()),
        }
    }
}

pub fn run() -> Result<()> {
    let from_startup = std::env::args_os().any(|arg| arg == crate::startup::ARGUMENT);
    // PixelPerch runs komet.exe --open, or --toggle when it owns the Start button.
    let open = std::env::args_os().any(|arg| arg == "--open" || arg == "--toggle");
    let toggle = std::env::args_os().any(|arg| arg == "--toggle");
    let mut args = std::env::args_os().skip(1);
    let predecessor = args
        .by_ref()
        .find(|arg| arg == "--after")
        .and_then(|_| args.next())
        .and_then(|arg| arg.to_str()?.parse::<u32>().ok())
        .filter(|&pid| pid != 0);
    if let Some(pid) = predecessor
        && !wait_for_predecessor(pid)?
    {
        return Ok(());
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let _apartment = Apartment;
    let root = data::root();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = if std::env::var_os("KOMET_DATA").is_some() || std::env::var_os("NEXO_DATA").is_some() {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut hash = DefaultHasher::new();
            root.hash(&mut hash);
            HSTRING::from(format!("Komet_profile_{:x}", hash.finish()))
        } else {
            // Share the lock with Nexo so an older copy cannot install another keyboard hook.
            HSTRING::from("Nexo_single_instance")
        };
        // Keep the named object alive for this instance. Opening it only needs SYNCHRONIZE.
        let _instance = Owned::new(CreateMutexExW(None, &name, 0, PROCESS_SYNCHRONIZE.0)?);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // The running launcher owns the hotkey, so ask it to show itself instead.
            if open {
                platform::broadcast(platform::OPEN_MESSAGE, if toggle { 1 } else { 0 });
            }
            return Ok(());
        }
        let prefs = Appearance::load(&root);
        if prefs.run_as_admin
            && predecessor.is_none()
            && !from_startup
            && !platform::elevated()
            && crate::startup::can_elevate()
            && platform::relaunch(HWND::default(), open, toggle)
        {
            return Ok(());
        }
        let config = Config::load(&root);
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("Komet.Native.Launcher");
        let wc = WNDCLASSW {
            hInstance: module,
            lpszClassName: class,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: platform::app_icon()?,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class,
            w!("Komet"),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            620,
            62,
            None,
            None,
            Some(module),
            None,
        )?;
        let edit = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            None,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            50,
            22,
            0,
            0,
            Some(hwnd),
            Some(HMENU(1 as _)),
            Some(module),
            None,
        )?;
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(256)), None);
        SetWindowSubclass(edit, Some(edit_proc), 1, 0).ok()?;
        let timer = CreateWaitableTimerExW(
            None,
            None,
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            0x0010_0002,
        )
        .or_else(|_| CreateWaitableTimerExW(None, None, 0, 0x0010_0002))?;
        let worker = Worker::start(hwnd, root);
        let mut state = State::new(hwnd, edit, module, config, prefs, worker, timer);
        state.open_when_ready = open;
        state.initialize();
        STATE.with(|s| s.replace(Some(state)));
        let mut message = MSG::default();
        'events: loop {
            let result = MsgWaitForMultipleObjectsEx(
                Some(&[timer]),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result == WAIT_FAILED {
                break;
            }
            if result == WAIT_OBJECT_0 {
                STATE.with(|s| {
                    if let Some(s) = s.borrow_mut().as_mut()
                        && let Some(due) = s.frame_due.take()
                    {
                        s.paint(Some(due));
                    }
                });
            }
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    break 'events;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if let Some(mut state) = STATE.with(|s| s.replace(None)) {
            state.flush();
            state.hide();
            state.start_button.take();
            state.keyboard_hook.take();
            let _ = UnregisterHotKey(Some(hwnd), 1);
            platform::tray(hwnd, NIM_DELETE, None);
            state.worker.finish();
        }
        let _ = DestroyWindow(hwnd);
        let _ = CloseHandle(timer);
    }
    Ok(())
}
