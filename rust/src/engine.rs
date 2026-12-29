use crate::{
    Db, Settings, app_filter, atomic, config, downloads,
    monitor::{Api, Monitor, offline},
    now, platform, silent, subscription,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read},
    net::TcpListener,
    os::windows::io::OwnedHandle,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{Arc, Mutex, Weak, atomic::Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};

type Messages = Arc<Mutex<VecDeque<Value>>>;
fn log(messages: &Messages, level: &str, message: &str) {
    let mut m = messages.lock().unwrap();
    if m.len() >= 400 {
        m.pop_front();
    }
    let line = message.chars().take(1200).collect::<String>();
    m.push_back(json!({"time":now(),"level":level,"text":line}));
}
fn read_lines(stream: impl Read + Send + 'static, m: Messages) {
    thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let clean =
                if line.contains("://") || line.contains("password") || line.contains("uuid") {
                    "Сетевое событие · адрес скрыт"
                } else {
                    line.as_str()
                };
            log(
                &m,
                if clean.contains("FATAL") || clean.contains("ERROR") {
                    "error"
                } else {
                    "core"
                },
                clean,
            );
        }
    });
}
struct Tunnel {
    filter: Option<app_filter::Filter>,
    child: Child,
    _job: OwnedHandle,
    monitor: Monitor,
    started: Instant,
}
impl Drop for Tunnel {
    fn drop(&mut self) {
        drop(self.filter.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub struct Engine {
    root: PathBuf,
    db: Db,
    service: bool,
    proxy_only: bool,
    active: Option<Tunnel>,
    messages: Messages,
    version: String,
    download: Weak<downloads::Progress>,
    last_error: String,
    retry: Option<Instant>,
    failures: u32,
    next_sync: u64,
    next_rules: u64,
    revision: u64,
}
impl Engine {
    pub fn open(root: PathBuf, service: bool, proxy_only: bool) -> Result<Self> {
        fs::create_dir_all(root.join("rules"))?;
        let db = Db::load(&root)?;
        let version = fs::read_to_string(root.join("core.version")).unwrap_or_default();
        let version = if version.chars().all(|c| c.is_ascii_digit() || c == '.') {
            version
        } else {
            String::new()
        };
        let retry = db
            .settings
            .auto_connect
            .then(|| Instant::now() + Duration::from_secs(if service { 10 } else { 2 }));
        let e = Self {
            root,
            db,
            service,
            proxy_only,
            active: None,
            messages: Default::default(),
            version,
            download: Weak::new(),
            last_error: String::new(),
            retry,
            failures: 0,
            next_sync: now() + 30,
            next_rules: now() + 60,
            revision: now(),
        };
        e.info("VpnUs запущен");
        Ok(e)
    }
    fn info(&self, s: &str) {
        log(&self.messages, "info", s)
    }
    fn rules(&self) -> PathBuf {
        self.root.join("rules")
    }
    fn core(&self) -> PathBuf {
        if !self.version.is_empty() {
            return self
                .root
                .join(format!("core-{}/sing-box.exe", self.version));
        }
        let path = std::env::current_exe()
            .unwrap()
            .with_file_name("core")
            .join("sing-box.exe");
        if path.exists() || self.service || platform::admin() || platform::portable_dir().is_some()
        {
            return path;
        }
        let old = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(r"VpnUs\core\sing-box.exe");
        if old.is_file() {
            return old;
        }
        path
    }
    fn ready(&self) -> bool {
        self.core().is_file()
    }
    fn status(&self) -> Value {
        let stat = self.active.as_ref().map(|t| t.monitor.snapshot());
        json!({"running":self.active.is_some(),"stats":stat,"version":self.version,"core":self.ready(),"service":self.service,
       "appFilter":self.active.as_ref().is_some_and(|t|t.filter.is_some()),
       "filterInstalled":app_filter::installed(),
       "noTun":self.proxy_only||app_filter::enabled(&self.db.settings,self.proxy_only),
       "proxyOnly":self.proxy_only,"canTun":self.service||platform::admin(),"error":self.last_error,"retry":self.retry.is_some(),
       "missing":config::missing(&self.db.settings,&self.rules()),"revision":self.revision})
    }
    fn config(&self, db: &Db, secret: &str) -> Result<Value> {
        config::build(db, &self.rules(), secret, self.proxy_only)
    }
    fn make_command(&self, action: &str, file: &Path) -> std::process::Command {
        let mut cmd = silent(self.core());
        cmd.current_dir(&self.root)
            .arg(action)
            .arg("-c")
            .arg(file)
            .arg("-D")
            .arg(&self.root)
            .env("ENABLE_DEPRECATED_TUN_STACK", "true")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null());
        cmd
    }
    fn check(&self, db: &Db) -> Result<()> {
        ensure!(self.ready(), "Сначала загрузите sing-box в настройках");
        let file = self.root.join("check.json");
        atomic(&file, &serde_json::to_vec(&self.config(db, "validation")?)?)?;
        let r = self.make_command("check", &file).output();
        let _ = fs::remove_file(file);
        let r = r.context("Не удалось запустить sing-box")?;
        if !r.status.success() {
            let error = String::from_utf8_lossy(&r.stderr);
            let msg = error
                .split("FATAL")
                .last()
                .unwrap_or("")
                .trim()
                .chars()
                .take(350)
                .collect::<String>();
            bail!("Ядро отклонило конфигурацию. {msg}");
        }
        Ok(())
    }
    fn stop(&mut self) {
        self.retry = None;
        if self.active.take().is_some() {
            self.info("Соединение завершено");
        }
        let _ = fs::remove_file(self.root.join("current.json"));
    }
    fn start(&mut self) -> Result<()> {
        if self.active.is_some() {
            return Ok(());
        }
        ensure!(
            !self.db.nodes.is_empty(),
            "Добавьте подписку в разделе «Серверы»"
        );
        ensure!(
            self.proxy_only || self.service || platform::admin(),
            "Для TUN установите службу VpnUs Rust из комплекта или запустите клиент от администратора"
        );
        if !self.proxy_only {
            ensure!(
                !platform::processes()
                    .iter()
                    .any(|(n, _)| n.eq_ignore_ascii_case("sing-box.exe")),
                "Обнаружен работающий sing-box. Отключите другой VPN перед запуском второго туннеля."
            );
        }
        ensure!(self.ready(), "Загрузите ядро sing-box в настройках");
        let s = &self.db.settings;
        for port in [s.clash_api_port, s.local_proxy_port] {
            if port != 0 {
                TcpListener::bind(("127.0.0.1", port))
                    .with_context(|| format!("Порт {port} занят. Измените его в настройках."))?;
            }
        }
        let missing = if self.proxy_only {
            vec![]
        } else {
            config::missing(s, &self.rules())
        };
        if !missing.is_empty() {
            let _ = downloads::rules(s, &self.rules(), false);
            self.next_rules = now() + 300;
        }
        let missing = if self.proxy_only {
            vec![]
        } else {
            config::missing(s, &self.rules())
        };
        if !missing.is_empty() {
            log(
                &self.messages,
                "warn",
                &format!("Недоступны правила: {}", missing.join(", ")),
            );
        }
        if matches!(s.mode, crate::Mode::Selective | crate::Mode::BypassBlocked)
            && missing
                .iter()
                .any(|t| t != config::ADS && !(t == config::GAMES && config::games_direct(s)))
        {
            bail!("Нужные списки маршрутизации ещё не загружены. Обновите правила в настройках.");
        }
        self.check(&self.db)?;
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|_| anyhow::anyhow!("Ошибка генерации ключа API"))?;
        let secret = key.iter().map(|v| format!("{v:02x}")).collect::<String>();
        let api = Api::new(s.clash_api_port, &secret)?;
        let file = self.root.join("current.json");
        atomic(
            &file,
            &serde_json::to_vec_pretty(&self.config(&self.db, &secret)?)?,
        )?;
        let mut child = self
            .make_command("run", &file)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Запуск sing-box")?;
        let job = match platform::protect(&child) {
            Ok(j) => j,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        read_lines(child.stdout.take().unwrap(), self.messages.clone());
        read_lines(child.stderr.take().unwrap(), self.messages.clone());
        let deadline = Instant::now() + Duration::from_secs(16);
        while !api.ready() {
            if let Some(code) = child.try_wait()? {
                bail!("Ядро завершило работу ({code}). Проверьте журнал.")
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                bail!("Clash API не ответил на новом порту. Проверьте журнал.")
            }
            thread::sleep(Duration::from_millis(150));
        }
        let mut tunnel = Tunnel {
            filter: None,
            child,
            _job: job,
            monitor: Monitor::start(api, s.selected_node.clone(), s.url_test_url.clone()),
            started: Instant::now(),
        };
        if app_filter::enabled(s, self.proxy_only) && !s.selected_apps.is_empty() {
            tunnel.filter = Some(app_filter::Filter::start(&self.root, s, &secret)?);
            self.info("Подключён фильтр приложений. TUN отключён");
        }
        self.active = Some(tunnel);
        self.retry = None;
        self.last_error.clear();
        self.info("Ядро готово. Подключено");
        Ok(())
    }
    fn apply(&mut self, mut next: Db) -> Result<()> {
        next.settings.validate()?;
        if !next
            .nodes
            .iter()
            .any(|n| n.tag == next.settings.selected_node)
        {
            next.settings.selected_node = "auto".into()
        }
        let restart = if self.active.is_some() {
            let before = self.config(&self.db, "check")?;
            let changed_lists =
                config::catalog(&self.db.settings) != config::catalog(&next.settings);
            if !self.proxy_only
                && changed_lists
                && !config::missing(&next.settings, &self.rules()).is_empty()
            {
                let _ = downloads::rules(&next.settings, &self.rules(), false);
                self.next_rules = now() + 300;
            }
            before != self.config(&next, "check")?
                || (app_filter::enabled(&next.settings, self.proxy_only)
                    && app_filter::paths(&self.db.settings)? != app_filter::paths(&next.settings)?)
        } else {
            false
        };
        if restart {
            self.check(&next)?;
            self.stop();
        }
        let old = std::mem::replace(&mut self.db, next);
        let result = (|| -> Result<()> {
            if restart {
                self.start()?;
            }
            self.db.save(&self.root)?;
            Ok(())
        })();
        if let Err(e) = result {
            self.db = old;
            if restart {
                self.stop();
                if let Err(err) = self.start() {
                    self.schedule_retry(format!("Не удалось вернуть прошлый профиль: {err}"))
                }
            }
            return Err(e);
        }
        self.revision += 1;
        self.last_error.clear();
        self.info("Профиль сохранён");
        Ok(())
    }
    fn refresh(&mut self, settings: Settings, raw: Option<&str>) -> Result<()> {
        settings.validate()?;
        let body = if let Some(source) = raw {
            source.to_string()
        } else {
            subscription::fetch(&settings.subscription_url)?
        };
        let nodes = subscription::parse(&body)?;
        let count = nodes.len();
        self.apply(Db {
            settings,
            nodes,
            updated: now(),
        })?;
        self.info(&format!("Получено серверов: {count}"));
        Ok(())
    }
    fn reload_rules(&mut self, force: bool) -> Result<()> {
        let count = downloads::rules(&self.db.settings, &self.rules(), force)?;
        if count > 0 && self.active.is_some() {
            self.check(&self.db)?;
            self.stop();
            self.start()?;
        }
        let missing = config::missing(&self.db.settings, &self.rules());
        self.info(&format!("Обновлено списков: {count}"));
        ensure!(
            missing.is_empty(),
            "Не удалось скачать: {}",
            missing.join(", ")
        );
        Ok(())
    }
    fn update_core(&mut self, archive: downloads::CoreArchive) -> Result<()> {
        let v = downloads::install_core(&self.root, archive)?;
        if self.version == v && self.ready() {
            return Ok(());
        }
        let old = std::mem::replace(&mut self.version, v);
        let running = self.active.is_some();
        let result = (|| -> Result<()> {
            if !self.db.nodes.is_empty() {
                self.check(&self.db)?;
            }
            if running {
                self.stop();
                self.start()?;
            }
            atomic(&self.root.join("core.version"), self.version.as_bytes())?;
            Ok(())
        })();
        if let Err(e) = result {
            self.version = old;
            if running {
                self.stop();
                self.start()?;
            }
            return Err(e);
        }
        self.info(&format!("Установлен sing-box {}", self.version));
        self.revision += 1;
        Ok(())
    }
    pub fn execute(&mut self, req: &Value) -> Result<Value> {
        let s = &self.db.settings;
        match req["cmd"].as_str().unwrap_or_default() {
            "state" => return Ok(json!({"profile":self.db.view(),"status":self.status()})),
            "status" => return Ok(self.status()),
            "logs" => return Ok(json!(*self.messages.lock().unwrap())),
            "clear" => self.messages.lock().unwrap().clear(),
            "connect" => {
                self.failures = 0;
                self.retry = None;
                self.start()?;
            }
            "disconnect" => {
                self.stop();
                self.last_error.clear();
                self.failures = 0;
            }
            "restart" => {
                self.check(&self.db)?;
                self.stop();
                self.start()?;
            }
            "save" => {
                let mut db = self.db.clone();
                db.settings = serde_json::from_value(req["settings"].clone())
                    .context("Неверные значения настроек")?;
                self.apply(db)?;
            }
            "legacy" if self.service => {
                let dir = PathBuf::from(std::env::var_os("ProgramData").context("ProgramData")?)
                    .join("VpnUs");
                let s = crate::migration::settings(&dir)?;
                ensure!(
                    !s.subscription_url.is_empty(),
                    "В старом профиле нет подписки"
                );
                self.refresh(s, None)?;
            }
            "refresh" => {
                let mut settings = if req["settings"].is_object() {
                    serde_json::from_value(req["settings"].clone())?
                } else {
                    s.clone()
                };
                if let Some(url) = req["url"].as_str() {
                    settings.subscription_url = url.trim().into();
                }
                let body = req["body"].as_str();
                if body.is_some() {
                    settings.subscription_url.clear();
                }
                self.refresh(settings, body)?;
            }
            "select" => {
                let tag = req["tag"].as_str().context("Не выбран сервер")?;
                ensure!(
                    tag == "auto" || self.db.nodes.iter().any(|n| n.tag == tag),
                    "Сервер не найден"
                );
                let prev = s.selected_node.clone();
                if let Some(t) = &self.active {
                    t.monitor.change(tag)?
                }
                self.db.settings.selected_node = tag.into();
                if let Err(e) = self.db.save(&self.root) {
                    if let Some(t) = &self.active {
                        let _ = t.monitor.change(&prev);
                    }
                    self.db.settings.selected_node = prev;
                    return Err(e);
                }
                self.revision += 1;
                self.info("Сервер изменён");
            }
            "validate" => {
                self.check(&self.db)?;
                self.info("Проверка конфигурации пройдена");
            }
            "rules" => self.reload_rules(true)?,
            "coreProgress" => {
                return Ok(self
                    .download
                    .upgrade()
                    .map_or(Value::Null, |p| json!(p.percent.load(Relaxed))));
            }
            "cancelCore" => {
                if let Some(p) = self.download.upgrade() {
                    p.cancelled.store(true, Relaxed);
                }
                return Ok(Value::Null);
            }
            "preview" => {
                let mut c = self.config(&self.db, "••••")?;
                for input in c["inbounds"].as_array_mut().unwrap() {
                    if input["tag"] == "app-in" {
                        input["users"][0]["password"] = json!("••••");
                    }
                }
                for item in c["outbounds"].as_array_mut().unwrap() {
                    for key in ["password", "uuid", "plugin_opts"] {
                        if item.get(key).is_some() {
                            item[key] = json!("••••")
                        }
                    }
                    if item["obfs"].get("password").is_some() {
                        item["obfs"]["password"] = json!("••••");
                    }
                }
                return Ok(c);
            }
            _ => bail!("Неизвестная команда"),
        }
        Ok(json!({"profile":self.db.view(),"status":self.status()}))
    }
    fn schedule_retry(&mut self, reason: String) {
        self.last_error = reason;
        log(&self.messages, "error", &self.last_error);
        if self.failures < 6 {
            self.retry =
                Some(Instant::now() + Duration::from_secs((3u64 << self.failures).min(60)));
            self.failures += 1;
        } else {
            self.retry = None;
        }
    }
    pub fn tick(&mut self) {
        if let Some(t) = &mut self.active
            && (t.child.try_wait().ok().flatten().is_some()
                || t.filter.as_ref().is_some_and(|f| !f.running()))
        {
            if t.started.elapsed().as_secs() > 60 {
                self.failures = 0
            }
            self.stop();
            self.schedule_retry("Остановилось сетевое ядро или фильтр приложений".into());
        }
        if self.retry.is_some_and(|t| Instant::now() >= t) {
            self.retry = None;
            if let Err(e) = self.start() {
                self.schedule_retry(e.to_string())
            }
        }
        let s = &self.db.settings;
        if now() >= self.next_sync {
            self.next_sync = now() + 300;
            if s.subscription_auto_update
                && !s.subscription_url.is_empty()
                && now().saturating_sub(self.db.updated)
                    >= 3600 * s.subscription_update_hours as u64
                && let Err(e) = self.refresh(s.clone(), None)
            {
                log(&self.messages, "warn", &e.to_string());
            }
        }
        if !self.proxy_only && now() >= self.next_rules && self.active.is_some() {
            self.next_rules = now() + 1800;
            if let Err(e) = self.reload_rules(false) {
                log(&self.messages, "warn", &e.to_string())
            }
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}
pub type Shared = Arc<Mutex<Engine>>;
pub fn dispatch(engine: &Shared, req: &Value) -> Result<Value> {
    if req["cmd"] == "core" {
        // Keep the tunnel responsive while GitHub is transferring the archive.
        let progress = Arc::new(downloads::Progress::default());
        {
            let mut e = engine.lock().unwrap();
            ensure!(e.download.upgrade().is_none(), "Ядро уже загружается");
            e.download = Arc::downgrade(&progress);
        }
        let archive = downloads::fetch_core(&progress);
        let mut e = engine.lock().unwrap();
        if let Err(err) = progress.check().and(archive).and_then(|a| e.update_core(a)) {
            log(&e.messages, "error", &err.to_string());
            return Err(err);
        }
        return e.execute(&json!({"cmd":"state"}));
    }
    if req["cmd"] == "ping" {
        let (api, node, url) = {
            let e = engine.lock().unwrap();
            let tag = req["tag"].as_str().unwrap_or("");
            let node =
                e.db.nodes
                    .iter()
                    .find(|n| n.tag == tag)
                    .context("Сервер не найден")?
                    .clone();
            (
                e.active.as_ref().map(|t| t.monitor.api.clone()),
                node,
                e.db.settings.url_test_url.clone(),
            )
        };
        return Ok(json!(if let Some(a) = api {
            a.delay(&node.tag, &url)
        } else {
            offline(&node)
        }));
    }
    let mut e = engine.lock().unwrap();
    let r = e.execute(req);
    if let Err(err) = &r {
        log(&e.messages, "error", &err.to_string());
    }
    r
}
pub fn shared(root: PathBuf, service: bool, proxy: bool) -> Result<Shared> {
    Ok(Arc::new(Mutex::new(Engine::open(root, service, proxy)?)))
}
