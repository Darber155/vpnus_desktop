//! Windows "only selected" mode. No TUN, default route or system DNS changes.
//! The official, demand-start ProxiFyre installation owns its driver and firewall rules.
use crate::{Mode, Settings, Split, platform};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::windows::{
        fs::MetadataExt,
        io::{FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use windows_service::{
    service::{Service, ServiceAccess, ServiceStartType, ServiceState},
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use windows_sys::Win32::{
    System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE},
    UI::Shell::{CSIDL_PROGRAM_FILES, SHGetFolderPathW},
};

const NAME: &str = "ProxiFyreService";
const INSTALL: &str = "Установите ProxiFyre 2.13.1 и Windows Packet Filter. Режим «Только выбранные» работает без TUN.";
const OWNER: &str = "VpnUs-OnlySelected-v1";

pub fn enabled(s: &Settings, proxy_only: bool) -> bool {
    !proxy_only && s.mode == Mode::PerApp && s.app_split == Split::OnlySelected
}

pub fn installed() -> bool {
    ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .and_then(|m| m.open_service(NAME, ServiceAccess::QUERY_STATUS))
        .is_ok()
}

// A literal path is a substring in ProxiFyre. A wildcard forces whole-path
// matching. The drive segment of a Win32 path is exactly two characters, so
// the star between its letter and colon can only match the empty string.
fn pattern(raw: &str) -> Result<String> {
    let normalized = raw.replace('/', r"\");
    let path = normalized.strip_prefix(r"\\?\").unwrap_or(&normalized);
    let bytes = path.as_bytes();
    ensure!(
        bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && &bytes[1..3] == br":\"
            && !path[3..].contains(['*', '?', ':', '\0'])
            && path[3..]
                .split('\\')
                .all(|part| !matches!(part, "" | "." | ".."))
            && path.to_ascii_lowercase().ends_with(".exe"),
        "Для режима без TUN укажите полный путь к .exe на локальном диске без масок"
    );
    Ok(format!("{}*{}", &path[..1], &path[1..]))
}

pub fn paths(s: &Settings) -> Result<Vec<String>> {
    s.selected_apps
        .iter()
        .map(|app| pattern(&app.path))
        .collect()
}

fn port(s: &Settings) -> u16 {
    (2082..=2084)
        .find(|p| *p != s.clash_api_port && *p != s.local_proxy_port)
        .unwrap()
}

fn password(secret: &str) -> String {
    format!("{:x}", Sha256::digest(format!("vpnus-app-socks/{secret}")))
}
pub fn inbound(s: &Settings, secret: &str) -> Value {
    json!({"type":"socks","tag":"app-in","listen":"127.0.0.1","listen_port":port(s),
           "users":[{"username":OWNER,"password":password(secret)}]})
}

pub fn rules(s: &Settings, secret: &str) -> Result<Value> {
    let names = paths(s)?;
    ensure!(!names.is_empty(), "Выберите хотя бы одно приложение");
    Ok(json!({
        "logLevel":"Error","bypassLan":true,"dns":{"mode":"Direct"},
        "proxies":[{
            "id":OWNER,"appNames":names,"includeChildren":false,
            "socks5ProxyEndpoint":format!("127.0.0.1:{}",port(s)),
            "username":OWNER,"password":password(secret),
            "supportedProtocols":["TCP","UDP"],"supportedAddressFamilies":["IPv4","IPv6"]
        }],
        "excludes":[r"**\sing-box.exe",r"**\ProxiFyre.exe",r"**\VpnUsRustService.exe",r"**\VpnUs.exe",r"**\VpnUsRust.exe"]
    }))
}

fn installation() -> Result<(Service, PathBuf)> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = manager
        .open_service(
            NAME,
            ServiceAccess::QUERY_STATUS
                | ServiceAccess::QUERY_CONFIG
                | ServiceAccess::START
                | ServiceAccess::STOP,
        )
        .context(INSTALL)?;
    let cfg = service.query_config()?;
    let mut buf = [0u16; 260];
    ensure!(
        unsafe {
            SHGetFolderPathW(
                null_mut(),
                CSIDL_PROGRAM_FILES as i32,
                null_mut(),
                0,
                buf.as_mut_ptr(),
            )
        } == 0,
        "Не найдена папка Program Files"
    );
    let dir = PathBuf::from(String::from_utf16(
        &buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())],
    )?)
    .join("ProxiFyre");
    let exe = dir.join("ProxiFyre.exe");
    ensure!(
        Path::new(cfg.executable_path.to_string_lossy().trim_matches('"')) == exe
            && cfg.start_type == ServiceStartType::OnDemand
            && fs::symlink_metadata(&dir)?.file_attributes() & 0x400 == 0
            && fs::symlink_metadata(&exe)?.file_attributes() & 0x400 == 0,
        "Нужна стандартная установка ProxiFyre с ручным запуском службы"
    );
    Ok((service, dir.join("app-config.json")))
}

fn wait(service: &Service, target: ServiceState) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(12);
    loop {
        let status = service.query_status()?;
        if status.current_state == target {
            return Ok(());
        }
        if status.current_state == ServiceState::Stopped || Instant::now() >= until {
            bail!(
                "ProxiFyre не перешёл в состояние {target:?}. Проверьте драйвер Windows Packet Filter и журнал ProxiFyre."
            );
        }
        thread::sleep(Duration::from_millis(100));
    }
}

// Retain a protected copy for recognizing a stale file after a crash. Never
// overwrite a user's existing ProxiFyre configuration or take over their service.
fn owned(file: &Path, copy: &Path) -> bool {
    fs::read(copy).is_ok_and(|bytes| !bytes.is_empty() && fs::read(file).is_ok_and(|b| b == bytes))
}
fn remove_owned(file: &Path, copy: &Path) {
    if owned(file, copy) {
        let _ = fs::remove_file(file);
    }
    if !file.exists() {
        let _ = fs::remove_file(copy);
    }
}

pub struct Filter {
    file: PathBuf,
    copy: PathBuf,
    pid: Option<u32>,
    job: Option<OwnedHandle>,
}

impl Filter {
    pub fn start(root: &Path, s: &Settings, secret: &str) -> Result<Self> {
        let (service, file) = installation()?;
        ensure!(
            service.query_status()?.current_state == ServiceState::Stopped,
            "ProxiFyre уже работает. Остановите его перед подключением."
        );
        let copy = root.join("app-filter.json");
        if file.try_exists()? {
            ensure!(
                owned(&file, &copy),
                "В ProxiFyre уже есть отдельная конфигурация. VpnUs не будет её заменять."
            );
            fs::remove_file(&file)?;
        }
        let bytes = serde_json::to_vec_pretty(&rules(s, secret)?)?;
        crate::atomic(&copy, &bytes)?;
        // Create the link from the protected service state. This preserves the
        // SYSTEM/admin ACL and fails atomically if a config appeared in the meantime.
        let stage = root.join("app-filter-stage.json");
        crate::atomic(&stage, &bytes)?;
        let link = fs::hard_link(&stage, &file);
        let _ = fs::remove_file(stage);
        link.context("Не удалось создать защищённые правила ProxiFyre. Установите службу VpnUs на системный диск.")?;
        if let Err(e) = service.start::<&str>(&[]) {
            remove_owned(&file, &copy);
            return Err(e).context("Не удалось запустить ProxiFyre");
        }
        let mut filter = Self {
            file,
            copy,
            pid: None,
            job: None,
        };
        wait(&service, ServiceState::Running)?;
        let pid = service
            .query_status()?
            .process_id
            .context("Нет процесса ProxiFyre")?;
        filter.pid = Some(pid);
        let h = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
        ensure!(!h.is_null(), "Нет доступа к процессу ProxiFyre");
        let handle = unsafe { OwnedHandle::from_raw_handle(h) };
        ensure!(filter.running(), "Служба ProxiFyre завершилась при запуске");
        filter.job = Some(platform::protect(&handle)?);
        Ok(filter)
    }
    pub fn running(&self) -> bool {
        installation()
            .and_then(|(service, _)| Ok(service.query_status()?))
            .is_ok_and(|st| st.current_state == ServiceState::Running && st.process_id == self.pid)
    }
}
impl Drop for Filter {
    fn drop(&mut self) {
        if let Ok((service, _)) = installation()
            && let Ok(st) = service.query_status()
            && st.current_state != ServiceState::Stopped
            && (self.pid.is_none() || st.process_id == self.pid)
        {
            if st.current_state != ServiceState::StopPending {
                let _ = service.stop();
            }
            let _ = wait(&service, ServiceState::Stopped);
        }
        drop(self.job.take());
        remove_owned(&self.file, &self.copy);
    }
}
