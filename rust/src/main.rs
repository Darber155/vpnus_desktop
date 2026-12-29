#![windows_subsystem = "windows"]
use anyhow::Result;
use iced::{
    Alignment::Center,
    Color, Element, Font,
    Length::Fill,
    Point, Size, Subscription, Task, Theme, keyboard, mouse,
    widget::{
        self, Column, Row, button, canvas, container, mouse_area, pick_list, row, scrollable,
        space, stack, svg, text, text_editor, text_input,
    },
    window,
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    fs,
    ptr::null_mut,
    time::{Duration, Instant},
};
use vpnus::{
    ipc,
    platform::{self, wide as win_wide},
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
mod chrome;
mod demo;
mod icons;
mod native;
mod plots;
mod screens;
use chrome::*;
use icons::icon;
type E<'a> = Element<'a, M>;
type Work = Task<M>;
type Key = &'static str;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PAGES: [(&str, &str); 5] = [
    ("home", "Главная"),
    ("servers", "Серверы"),
    ("apps", "Приложения"),
    ("settings", "Настройки"),
    ("logs", "Журнал"),
];
const MODES: [(&str, &str); 5] = [
    ("perApp", "По приложениям"),
    ("bypassBlocked", "Только заблокированные сайты"),
    ("selective", "Выбранные ресурсы"),
    ("bypassRu", "Всё, кроме России"),
    ("global", "Весь трафик"),
];
const SPLITS: [(&str, &str); 3] = [
    ("onlySelected", "Только выбранные"),
    ("allExceptSelected", "Кроме выбранных"),
    ("allThroughVpn", "Все приложения"),
];
fn val(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").into()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn yes(v: &Value, key: &str) -> bool {
    v[key] == true
}
fn lookup(choices: &[(Key, Key)], v: &Value) -> Key {
    choices.iter().find(|p| v == p.0).unwrap_or(&choices[0]).1
}
#[derive(Clone, Debug)]
enum M {
    Boot,
    CheckRelease,
    Tick,
    Frame(Instant),
    Event(window::Event),
    Resize(window::Direction),
    Drag,
    Max,
    Min,
    Hide,
    Show,
    Exit,
    Page(usize),
    Tab(usize),
    Chart(usize),
    Filter(String),
    AppFilter(usize),
    ByPing(bool),
    More,
    Toggle,
    TrayToggle,
    Act(Key),
    Dismiss,
    Accept,
    Input(Key, String),
    Set(Key, Value),
    Edit(text_editor::Action),
    Add(Vec<Value>),
    App(String),
    Resource(Key),
    Select(String),
    Ping(String),
    Pong(u64, String, Option<u64>),
    Done(Key, Result<Value, String>),
    Hover(bool),
    Capture,
    Shot(window::Screenshot),
}
#[derive(Clone)]
enum Modal {
    Subscription,
    Ask(Key, String, String, String),
    Preview(String),
    Info(String, String),
}
struct Ui {
    session: native::Session,
    id: window::Id,
    _tray: Option<tray_icon::TrayIcon>,
    size: Size,
    visible: bool,
    minimized: bool,
    page: usize,
    tab: usize,
    chart: usize,
    app_filter: usize,
    by_ping: bool,
    limit: usize,
    query: String,
    profile: Value,
    st: Value,
    draft: Value,
    dirty: bool,
    login: bool,
    apps: Vec<Value>,
    logs: Vec<Value>,
    delays: HashMap<String, Option<u64>>,
    queue: VecDeque<String>,
    inflight: usize,
    epoch: u64,
    busy: Option<Key>,
    polling: bool,
    connected: bool,
    core_progress: Option<u64>,
    next_version: String,
    toast: Option<(String, bool, Instant)>,
    modal: Option<Modal>,
    url: String,
    body: text_editor::Content,
    form_error: String,
    clock: Instant,
    page_time: Instant,
    modal_time: Instant,
    last_page: usize,
    chart_time: Instant,
    conn_time: Instant,
    hover_time: Instant,
    hover: bool,
    previous: f32,
    old_hover: f32,
    last_sample: Instant,
    #[cfg(feature = "ui-test")]
    test_step: usize,
    capturing: bool,
}
fn main() {
    if std::env::args().any(|a| a == "--check-service") {
        let ok = ipc::request(&json!({"cmd":"state"}))
            .is_ok_and(|r| r["status"]["service"] == true && r["profile"]["settings"].is_object());
        std::process::exit(if ok { 0 } else { 1 });
    }
    let test = std::env::args().any(|a| a == "--self-test");
    if let Err(e) = launch(test) {
        if test {
            eprintln!("{e:#}");
            std::process::exit(2)
        }
        unsafe {
            MessageBoxW(
                null_mut(),
                win_wide(&format!("{e:#}")).as_ptr(),
                win_wide("VpnUs").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn launch(test: bool) -> Result<()> {
    let Some(session) = native::session(test)? else {
        return Ok(());
    };
    let slot = RefCell::new(Some(session));
    iced::daemon(
        move || Ui::open(slot.borrow_mut().take().expect("session")),
        Ui::update,
        Ui::view,
    )
    .title(|_: &Ui, _| native::TITLE.to_owned())
    .theme(|_: &Ui, _| {
        Theme::custom(
            "VpnUs",
            iced::theme::Palette {
                background: BG,
                text: WHITE,
                primary: MINT,
                success: MINT,
                danger: RED,
                warning: iced::color!(0xeac077),
            },
        )
    })
    .default_font(Font::with_name("Segoe UI"))
    .subscription(Ui::subscriptions)
    .antialiasing(true)
    .run()
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn key_event(e: iced::Event, _: iced::event::Status, _: window::Id) -> Option<M> {
    match e {
        iced::Event::Window(window::Event::RedrawRequested(_)) => None,
        iced::Event::Window(w) => Some(M::Event(w)),
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat: false,
            ..
        }) => match key.as_ref() {
            keyboard::Key::Named(keyboard::key::Named::Escape) => Some(M::Dismiss),
            keyboard::Key::Character(k) if modifiers.control() => match k.to_lowercase().as_str() {
                "1" | "2" | "3" | "4" | "5" => Some(M::Page((k.as_bytes()[0] - b'1') as usize)),
                "c" | "с" if modifiers.shift() => Some(M::Toggle),
                "r" | "к" if modifiers.shift() => Some(M::Act("refresh")),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}
impl Ui {
    fn open(session: native::Session) -> (Self, Work) {
        let test = session.test;
        let (width, height) = fs::read(session.root.join("window.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<(f32, f32)>(&b).ok())
            .unwrap_or((1080., 732.));
        let size = Size::new(width.clamp(780., 3840.), height.clamp(570., 2160.));
        let visible = !session.tray_start;
        let (id, open) = window::open(window::Settings {
            size,
            visible,
            position: if test {
                window::Position::Specific(Point::new(-12000., -12000.))
            } else {
                window::Position::Centered
            },
            min_size: Some(Size::new(780., 570.)),
            decorations: false,
            exit_on_close_request: false,
            icon: native::icon(),
            platform_specific: window::settings::PlatformSpecific {
                undecorated_shadow: true,
                ..Default::default()
            },
            ..Default::default()
        });
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let tray = if test { None } else { native::tray(tx).ok() };
        let now = Instant::now();
        let old = now - Duration::from_secs(3);
        let this = Self {
            session,
            id,
            _tray: tray,
            size,
            visible,
            minimized: false,
            page: 0,
            tab: 0,
            chart: 0,
            app_filter: 0,
            by_ping: false,
            limit: 80,
            query: String::new(),
            profile: Value::Null,
            st: Value::Null,
            draft: Value::Null,
            dirty: false,
            login: false,
            apps: vec![],
            logs: vec![],
            delays: HashMap::new(),
            queue: VecDeque::new(),
            inflight: 0,
            epoch: 0,
            busy: None,
            polling: false,
            connected: false,
            core_progress: None,
            next_version: String::new(),
            toast: None,
            modal: None,
            url: String::new(),
            body: text_editor::Content::new(),
            form_error: String::new(),
            clock: now,
            page_time: old,
            modal_time: old,
            last_page: 0,
            chart_time: old,
            conn_time: old,
            hover_time: old,
            hover: false,
            previous: 0.,
            old_hover: 0.,
            last_sample: old,
            #[cfg(feature = "ui-test")]
            test_step: 0,
            capturing: false,
        };
        (this, Task::batch([open.map(|_| M::Boot), Task::stream(rx)]))
    }
    fn subscriptions(&self) -> Subscription<M> {
        let mut subs = vec![iced::event::listen_with(key_event)];
        if !self.session.test {
            subs.push(iced::time::every(Duration::from_secs(6 * 3600)).map(|_| M::CheckRelease));
        }
        if self.session.test {
            subs.push(iced::time::every(Duration::from_millis(240)).map(|_| M::Capture));
        } else if self.visible && !self.minimized {
            subs.push(iced::time::every(Duration::from_millis(1000)).map(|_| M::Tick));
            if self.animating() {
                subs.push(iced::time::every(Duration::from_millis(16)).map(M::Frame));
            }
        }
        Subscription::batch(subs)
    }
    fn animating(&self) -> bool {
        self.since(self.page_time) < 0.24
            || (self.modal.is_some() && self.since(self.modal_time) < 0.23)
            || (self.page == 0
                && (self.since(self.conn_time) < 0.7
                    || self.since(self.chart_time) < 0.45
                    || self.since(self.hover_time) < 0.22
                    || (self.running() && self.since(self.last_sample) < 0.32)
                    || matches!(self.busy, Some("connect" | "disconnect" | "restart"))))
    }
    fn since(&self, t: Instant) -> f32 {
        self.clock.saturating_duration_since(t).as_secs_f32()
    }
    fn ease(&self, t: Instant, d: f32) -> f32 {
        let p = (self.since(t) / d).min(1.);
        p * p * (3. - 2. * p)
    }
    fn running(&self) -> bool {
        yes(&self.st, "running")
    }
    fn power(&self) -> f32 {
        self.previous
            + (self.running() as u8 as f32 - self.previous) * self.ease(self.conn_time, 0.52)
    }
    fn hovered(&self) -> f32 {
        self.old_hover
            + (self.hover as u8 as f32 - self.old_hover) * self.ease(self.hover_time, 0.18)
    }
    fn current(&self) -> Option<&Value> {
        list(&self.profile["nodes"])
            .iter()
            .find(|n| n["tag"] == self.profile["settings"]["selectedNode"])
    }
    fn save_size(&self) {
        if !self.session.test && self.size.width >= 780. && self.size.height >= 570. {
            let _ = vpnus::atomic(
                &self.session.root.join("window.json"),
                json!([self.size.width, self.size.height])
                    .to_string()
                    .as_bytes(),
            );
        }
    }
    fn rpc(&self, cmd: Key, mut args: Value) -> Work {
        let backend = self.session.local.clone();
        let test = self.session.test;
        args["cmd"] = json!(if cmd == "trayState" { "state" } else { cmd });
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    native::handle(backend, &args, test).map_err(|e| format!("{e:#}"))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            move |r| M::Done(cmd, r),
        )
    }
    fn change(&mut self, cmd: Key, args: Value) -> Work {
        if self.busy.is_some() {
            return Task::none();
        }
        if cmd == "core" {
            self.core_progress = None;
        }
        self.busy = Some(cmd);
        self.toast = None;
        self.form_error.clear();
        self.rpc(cmd, args)
    }
    fn note(&mut self, msg: impl Into<String>, error: bool) {
        self.toast = Some((
            msg.into(),
            error,
            Instant::now() + Duration::from_secs(if error { 7 } else { 3 }),
        ));
    }
    fn ask(&mut self, action: Key, title: impl Into<String>, body: impl Into<String>, yes: &str) {
        self.modal_time = self.clock;
        self.modal = Some(Modal::Ask(
            action,
            title.into(),
            body.into(),
            yes.to_owned(),
        ));
    }
    fn set_status(&mut self, status: Value) {
        let running = yes(&status, "running");
        if self.running() != running {
            self.previous = self.power();
            self.conn_time = self.clock;
            self.reset_pings();
        }
        if status["stats"]["traffic"] != self.st["stats"]["traffic"] {
            self.last_sample = self.clock;
        }
        self.st = status;
        self.connected = true;
    }
    fn reset_pings(&mut self) {
        self.epoch += 1;
        self.queue.clear();
        self.inflight = 0;
        self.delays.clear()
    }
    fn sync(&mut self, v: Value) {
        if self.profile["nodes"] != v["profile"]["nodes"]
            || self.profile["updated"] != v["profile"]["updated"]
            || self.profile["settings"]["selectedNode"] != v["profile"]["settings"]["selectedNode"]
        {
            self.reset_pings();
        }
        self.profile = v["profile"].clone();
        if !self.dirty {
            self.draft = self.profile["settings"].clone();
        } else {
            for field in ["subscriptionUrl", "selectedNode"] {
                self.draft[field] = self.profile["settings"][field].clone();
            }
        }
        self.set_status(v["status"].clone());
    }
    fn navigate(&mut self, p: usize) -> Work {
        self.last_page = self.page;
        self.page = p;
        self.query.clear();
        self.limit = 80;
        self.modal = None;
        self.page_time = self.clock;
        self.toast = None;
        let mut tasks = vec![widget::operation::snap_to(
            "page",
            scrollable::RelativeOffset::START,
        )];
        if p == 2
            && self.draft["mode"] == "perApp"
            && !yes(&self.st, "proxyOnly")
            && self.busy.is_none()
        {
            tasks.push(self.rpc("apps", json!({})))
        }
        if p == 4 {
            tasks.push(self.rpc("logs", json!({})))
        }
        Task::batch(tasks)
    }
    fn next_pings(&mut self) -> Work {
        let mut tasks = vec![];
        while self.inflight < 6 {
            let Some(tag) = self.queue.pop_front() else {
                break;
            };
            let backend = self.session.local.clone();
            let epoch = self.epoch;
            self.inflight += 1;
            tasks.push(Task::perform(
                async move {
                    let req = json!({"cmd":"ping","tag":tag});
                    let n = tokio::task::spawn_blocking(move || {
                        native::handle(backend, &req, false)
                            .ok()
                            .and_then(|v| v.as_u64())
                    })
                    .await
                    .ok()
                    .flatten();
                    M::Pong(epoch, tag, n)
                },
                |v| v,
            ))
        }
        Task::batch(tasks)
    }
    fn update(&mut self, m: M) -> Work {
        self.clock = Instant::now();
        match m {
            M::Boot => {
                let mut jobs = vec![self.rpc("state", json!({}))];
                self.polling = true;
                if !self.session.test {
                    jobs.push(self.rpc("autostart", json!({})));
                    jobs.push(self.rpc("backgroundUpdate", json!({})));
                    if self._tray.is_none() {
                        jobs.push(Task::done(M::Show))
                    }
                }
                return Task::batch(jobs);
            }
            M::CheckRelease if self.busy.is_none() && self.modal.is_none() => {
                return self.rpc("backgroundUpdate", json!({}));
            }
            M::Tick => {
                if self.toast.as_ref().is_some_and(|t| t.2 < self.clock) {
                    self.toast = None
                }
                if self.busy == Some("core") {
                    return self.rpc("coreProgress", json!({}));
                }
                if self.busy.is_none() && !self.polling {
                    self.polling = true;
                    return self.rpc(
                        if self.profile.is_null() {
                            "state"
                        } else {
                            "status"
                        },
                        json!({}),
                    );
                }
            }
            M::Event(e) => match e {
                window::Event::Resized(sz) | window::Event::Opened { size: sz, .. } => {
                    self.minimized = sz.width == 0. || sz.height == 0.;
                    if !self.minimized {
                        self.size = sz;
                    }
                }
                window::Event::Focused => {
                    if !self.session.test {
                        self.visible = true;
                        self.minimized = false;
                    }
                }
                window::Event::CloseRequested => return self.update(M::Hide),
                window::Event::FileDropped(p)
                    if self.modal.is_none() && !self.dirty_elsewhere() =>
                {
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || platform::dropped(vec![p]))
                                .await
                                .unwrap_or_default()
                        },
                        M::Add,
                    );
                }
                _ => {}
            },
            M::Frame(t) => {
                self.clock = self.clock.max(t);
            }
            M::Hover(h) => {
                self.old_hover = self.hovered();
                self.hover = h;
                self.hover_time = self.clock;
            }
            M::Drag => return window::drag(self.id),
            M::Resize(dir) => return window::drag_resize(self.id, dir),
            M::Max => return window::toggle_maximize(self.id),
            M::Min => {
                self.minimized = true;
                return window::minimize(self.id, true);
            }
            M::Hide => {
                self.save_size();
                if self._tray.is_none() {
                    return self.update(M::Exit);
                }
                self.visible = false;
                return window::set_mode(self.id, window::Mode::Hidden);
            }
            M::Show => {
                self.visible = true;
                self.minimized = false;
                return Task::batch([
                    window::set_mode(self.id, window::Mode::Windowed),
                    window::minimize(self.id, false),
                    window::gain_focus(self.id),
                    Task::done(M::Tick),
                ]);
            }
            M::Exit => {
                self.save_size();
                native::shutdown(&self.session.local);
                return iced::exit();
            }
            M::Page(p) if self.busy.is_none() && self.modal.is_none() && p != self.page => {
                if self.dirty {
                    self.ask(
                        ["go0", "go1", "go2", "go3", "go4"][p],
                        "Несохранённые изменения",
                        "Перейти в другой раздел и отменить изменения?",
                        "Перейти",
                    )
                } else {
                    return self.navigate(p);
                }
            }
            M::Tab(tab) => {
                self.tab = tab;
                self.last_page = self.page;
                self.page_time = self.clock;
                return widget::operation::snap_to("page", scrollable::RelativeOffset::START);
            }
            M::Chart(c) => {
                self.chart = c;
                self.chart_time = self.clock;
            }
            M::Filter(value) => {
                self.query = value;
                self.limit = 80
            }
            M::ByPing(v) => self.by_ping = v,
            M::AppFilter(n) => {
                self.app_filter = n;
                self.limit = 80
            }
            M::More => self.limit += 100,
            M::Select(tag) => return self.change("select", json!({"tag":tag})),
            M::Ping(tag) => {
                if !self.queue.contains(&tag) {
                    self.queue.push_front(tag)
                }
                return self.next_pings();
            }
            M::Pong(epoch, tag, n) if epoch == self.epoch => {
                self.inflight = self.inflight.saturating_sub(1);
                self.delays.insert(tag, n);
                return self.next_pings();
            }
            M::TrayToggle if self.modal.is_some() || self.dirty => return self.update(M::Show),
            M::TrayToggle => return self.change("trayState", json!({})),
            M::Toggle if self.modal.is_none() && self.busy.is_none() => {
                if !self.connected {
                    return self.rpc("state", json!({}));
                }
                if self.running() || yes(&self.st, "retry") {
                    return self.change("disconnect", json!({}));
                }
                if self.dirty {
                    self.note("Сначала примените настройки", true)
                } else if list(&self.profile["nodes"]).is_empty() {
                    return self.update(M::Act("subscribe"));
                } else if !yes(&self.st, "canTun") && !yes(&self.st, "proxyOnly") {
                    return self.update(M::Act("help"));
                } else if !yes(&self.st, "core") {
                    return self.update(M::Act("core"));
                } else if self.needs_filter() {
                    return self.update(M::Act("filterDownload"));
                } else {
                    return self.change("connect", json!({}));
                }
            }
            M::Act(a) => return self.action(a),
            M::Dismiss if self.busy.is_none() => {
                self.modal = None;
                self.toast = None;
                self.form_error.clear();
                self.body = text_editor::Content::new();
                self.url.clear();
            }
            M::Accept if self.busy.is_none() => {
                if let Some(Modal::Ask(cmd, ..)) = self.modal.take() {
                    if let Some(p) = cmd.strip_prefix("go") {
                        self.discard();
                        return self.navigate(p.parse().unwrap_or_default());
                    }
                    if cmd == "releases" {
                        return self.rpc(cmd, json!({}));
                    }
                    if cmd == "installUpdate" {
                        return self.change(cmd, json!({"version":self.next_version}));
                    }
                    return self.change(cmd, json!({}));
                }
            }
            M::Set(k, v) if self.busy.is_none() => {
                if k == "login" {
                    return self.rpc("autostart", json!({"enabled":v}));
                }
                self.draft[k] = v;
                self.dirty = true;
                if k == "mode" {
                    self.query.clear();
                    self.app_filter = 0;
                    if self.draft[k] == "perApp" && self.apps.is_empty() {
                        return self.rpc("apps", json!({}));
                    }
                }
            }
            M::Input("url", v) if self.busy.is_none() => self.url = v,
            M::Input(k, v) if self.busy.is_none() => return self.update(M::Set(k, json!(v))),
            M::Edit(a) if self.busy.is_none() => self.body.perform(a),
            M::Resource(k) if self.busy.is_none() => {
                if let Some(arr) = self.draft["selectiveRuleSets"].as_array_mut() {
                    if arr.iter().any(|a| a == k) {
                        arr.retain(|a| a != k)
                    } else {
                        arr.push(json!(k))
                    }
                    self.dirty = true
                }
            }
            M::App(path) if self.busy.is_none() => {
                if let Some(a) = self.draft["selectedApps"].as_array_mut() {
                    if a.iter()
                        .any(|v| val(v, "path").to_lowercase() == path.to_lowercase())
                    {
                        a.retain(|v| val(v, "path").to_lowercase() != path.to_lowercase())
                    } else if let Some(v) = self.apps.iter().find(|v| v["path"] == path) {
                        a.push(json!({"name":v["name"],"path":path}));
                    }
                    self.dirty = true;
                }
            }
            M::Add(files)
                if self.busy.is_none()
                    && self.modal.is_none()
                    && !yes(&self.st, "proxyOnly")
                    && !files.is_empty()
                    && !self.dirty_elsewhere()
                    && !self.profile.is_null() =>
            {
                self.draft["mode"] = json!("perApp");
                if self.draft["appSplit"] == "allThroughVpn" {
                    self.draft["appSplit"] = json!("onlySelected")
                }
                for v in files {
                    if let Some(sel) = self.draft["selectedApps"].as_array_mut()
                        && !sel.iter().any(|a| {
                            val(a, "path").to_lowercase() == val(&v, "path").to_lowercase()
                        })
                    {
                        sel.push(v);
                    }
                }
                self.dirty = true;
                self.app_filter = 2;
                return self.navigate(2);
            }
            M::Done(cmd, result) => return self.reply(cmd, result),
            M::Shot(shot) => return self.test_shot(shot),
            M::Capture if !self.capturing && !self.profile.is_null() => {
                self.capturing = true;
                return window::screenshot(self.id).map(M::Shot);
            }
            _ => {}
        }
        Task::none()
    }
    fn needs_filter(&self) -> bool {
        !yes(&self.st, "proxyOnly")
            && self.draft["mode"] == "perApp"
            && self.draft["appSplit"] == "onlySelected"
            && !list(&self.draft["selectedApps"]).is_empty()
            && !yes(&self.st, "filterInstalled")
    }
    fn dirty_elsewhere(&self) -> bool {
        self.dirty && self.page != 2
    }
    fn discard(&mut self) {
        self.draft = self.profile["settings"].clone();
        self.dirty = false;
    }
    fn action(&mut self, cmd: Key) -> Work {
        if self.busy.is_some() && cmd != "cancelCore" {
            return Task::none();
        }
        if self.dirty
            && matches!(
                cmd,
                "core"
                    | "rules"
                    | "subscribe"
                    | "legacy"
                    | "refresh"
                    | "preview"
                    | "validate"
                    | "restart"
                    | "updates"
            )
        {
            self.note("Сначала примените или отмените изменения", true);
            return Task::none();
        }
        if self.modal.is_some() && cmd != "import" {
            return Task::none();
        }
        match cmd {
        "save"=>{
            if self.running() && self.needs_filter() {
                return self.action("filterDownload");
            }
            let mut s=self.draft.clone();
            for key in ["clashApiPort","localProxyPort","tunMtu","subscriptionUpdateHours"]{
                if let Some(entry)=s[key].as_str(){
                    let Ok(n)=entry.trim().parse::<u32>() else{self.note("Проверьте числовые параметры",true);return Task::none()};
                    s[key]=json!(n);
                }
            }
            return self.change("save",json!({"settings":s}))
        }
        "discard"=>self.discard(),
        "subscribe"=>{
            self.url=val(&self.profile["settings"],"subscriptionUrl");
            self.body=text_editor::Content::new();self.form_error.clear();self.modal_time=self.clock;self.modal=Some(Modal::Subscription);
        }
        "import"=>{
            let raw=self.body.text();
            if !raw.trim().is_empty(){return self.change("refresh",json!({"body":raw.trim()}))}
            if !self.url.trim().is_empty(){return self.change("refresh",json!({"url":self.url.trim()}))}
            self.form_error="Введите ссылку или список серверов".into();
        }
        "refresh" if val(&self.profile["settings"],"subscriptionUrl").is_empty()=>return self.action("subscribe"),
        "allPing"=>{
            if self.inflight>0 {self.reset_pings()}else{
                self.reset_pings();
                self.queue=list(&self.profile["nodes"]).iter().map(|n|val(n,"tag")).collect();
                return self.next_pings()
            }
        }
        "offline"=>{
            if let Some(node)=self.current().or_else(||list(&self.profile["nodes"]).first()){return self.update(M::Ping(val(node,"tag")))}
        }
        "legacy"=>self.ask(cmd,"Импорт из VpnUs 1.x","Перенести настройки и заново загрузить подписку? Текущий профиль будет заменён.","Импортировать"),
        "clear"=>self.ask(cmd,"Очистить журнал","Удалить записи текущего сеанса?","Очистить"),
        "core"=>self.ask(cmd,"Установка sing-box","Скачать официальный архив с GitHub и проверить контрольную сумму? Активный туннель перезапустится.","Загрузить"),
        "help"=>{self.modal_time=self.clock;self.modal=Some(Modal::Info("Подключение в Windows".into(),"Установите VpnUs-Setup для Windows, чтобы включить системный VPN через службу. В портативной версии для TUN нужны права администратора.\n\nДля локального HTTP/SOCKS5-прокси запустите Proxy.cmd и укажите в приложении адрес 127.0.0.1 и порт из настроек сети.".into()))},
        "route" if yes(&self.st,"proxyOnly")=>{self.tab=1;return self.navigate(3)}
        "route"=>return self.navigate(2),
        "restart" if !self.running()=>return self.update(M::Toggle),
        "filterDownload"=>self.ask("installFilter","Режим без TUN","Загрузить с GitHub проверенный по SHA-256 установщик ProxiFyre 2.13.1? Он установит сетевой драйвер Windows Packet Filter. Сеть может ненадолго отключиться. После установки повторите подключение или сохранение.","Загрузить и открыть"),
        "pick"|"cancelCore"|"logs"|"folder"|"releases"|"state"=>return self.rpc(cmd,json!({})),
        _=>return self.change(cmd,json!({}))
    }
        Task::none()
    }
    fn reply(&mut self, cmd: Key, result: Result<Value, String>) -> Work {
        // A delayed background reply must never change a pending confirmation,
        // interrupt edits or bring the window to the front during a game.
        if cmd == "backgroundUpdate" {
            if self.busy.is_none()
                && self.modal.is_none()
                && let Ok(v) = result
            {
                self.next_version = val(&v, "available");
            }
            return Task::none();
        }
        if matches!(cmd, "status" | "state") {
            self.polling = false;
        }
        if self.busy == Some(cmd) {
            self.busy = None
        }
        let v = match result {
            Ok(v) => v,
            Err(err) => {
                if matches!(cmd, "state" | "status" | "trayState") {
                    self.connected = false;
                }
                if matches!(self.modal, Some(Modal::Subscription)) {
                    self.form_error = err
                } else {
                    self.note(err, true)
                }
                if !self.visible && matches!(cmd, "trayState" | "connect" | "disconnect") {
                    return self.update(M::Show);
                }
                return Task::none();
            }
        };
        match cmd {
            "status" => {
                if self.busy.is_some() {
                    return Task::none();
                }
                if !self.connected || v["revision"] != self.st["revision"] {
                    self.polling = true;
                    return self.rpc("state", json!({}));
                }
                self.set_status(v);
                if self.page == 4 {
                    return self.rpc("logs", json!({}));
                }
            }
            "trayState" => {
                self.sync(v);
                let work = self.update(M::Toggle);
                if self.modal.is_some() {
                    return Task::batch([work, self.update(M::Show)]);
                }
                return work;
            }
            "state" => {
                let boot = self.profile.is_null();
                self.sync(v);
                if boot
                    && !self.session.test
                    && list(&self.profile["nodes"]).is_empty()
                    && self.profile["updated"] == 0
                    && !val(&self.profile["settings"], "subscriptionUrl").is_empty()
                {
                    return self.change("refresh", json!({}));
                }
            }
            "apps" => self.apps = list(&v).to_vec(),
            "logs" => self.logs = list(&v).iter().rev().cloned().collect(),
            "autostart" => self.login = v == true,
            "pick" if v.is_object() => return self.update(M::Add(vec![v])),
            "export" => self.note("Журнал сохранён", false),
            "preview" => {
                self.modal_time = self.clock;
                self.modal = Some(Modal::Preview(
                    serde_json::to_string_pretty(&v).unwrap_or_default(),
                ))
            }
            "coreProgress" => {
                if self.busy == Some("core") {
                    self.core_progress = v.as_u64()
                }
            }
            "updates" => {
                self.next_version = val(&v, "available");
                if self.next_version.is_empty() {
                    self.note("Установлена последняя стабильная версия", false)
                } else if yes(&v, "portable") {
                    self.ask(
                        "releases",
                        format!("Доступна версия {}", self.next_version),
                        "Распакуйте новый архив в папку клиента. Сохраните каталог data.",
                        "Открыть релизы",
                    )
                } else {
                    self.ask("installUpdate",format!("Доступна версия {}",self.next_version),"Во время установки VPN отключится. После подтверждения Windows приложение перезапустится.","Скачать и установить")
                }
            }
            "installUpdate" => return self.update(M::Exit),
            "installFilter" => {
                self.note("Завершите установку ProxiFyre и повторите действие", false)
            }
            _ if v["profile"].is_object() => {
                let first_import = cmd == "refresh"
                    && self.profile["updated"] == 0
                    && !val(&self.profile["settings"], "subscriptionUrl").is_empty();
                if cmd == "save" {
                    self.dirty = false;
                }
                self.sync(v);
                self.core_progress = None;
                self.form_error.clear();
                if matches!(cmd, "refresh" | "legacy") {
                    self.modal = None;
                    self.body = text_editor::Content::new();
                    self.url.clear();
                }
                if first_import && !yes(&self.st, "core") {
                    return self.change("core", json!({}));
                }
                if cmd == "select" {
                    return self.navigate(0);
                }
                if cmd == "clear" {
                    self.logs.clear()
                }
                if let Some(msg) = match cmd {
                    "save" => Some("Настройки сохранены"),
                    "validate" => Some("Конфигурация проверена"),
                    "legacy" => Some("Профиль перенесён"),
                    "refresh" => Some("Список серверов обновлён"),
                    "core" => Some("Ядро установлено"),
                    "rules" => Some("Правила обновлены"),
                    _ => None,
                } {
                    self.note(msg, false)
                }
            }
            _ => {}
        }
        Task::none()
    }
}
