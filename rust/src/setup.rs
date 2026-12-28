use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use vpnus::{atomic, ipc::NAME, platform, silent};
use windows_service::{
    service::*,
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use windows_sys::Win32::UI::Shell::{
    CSIDL_COMMON_APPDATA, CSIDL_PROGRAM_FILES, CSIDL_SYSTEM, SHGetFolderPathW,
};

fn caller_sid() -> Result<String> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
            TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut h = null_mut();
        ensure!(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h) != 0,
            "Не найден пользователь установки"
        );
        let token = OwnedHandle::from_raw_handle(h);
        let mut buff = [0usize; 128];
        let mut len = 0;
        ensure!(
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buff.as_mut_ptr().cast(),
                std::mem::size_of_val(&buff) as u32,
                &mut len
            ) != 0,
            "Не удалось получить SID"
        );
        let mut sid = null_mut();
        ensure!(
            ConvertSidToStringSidW((*buff.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut sid) != 0,
            "Не удалось прочитать SID"
        );
        let mut n = 0;
        while *sid.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(sid, n));
        LocalFree(sid.cast());
        Ok(s)
    }
}

fn retire_legacy(manager: &ServiceManager) -> Result<()> {
    let rights = ServiceAccess::QUERY_STATUS
        | ServiceAccess::QUERY_CONFIG
        | ServiceAccess::STOP
        | ServiceAccess::CHANGE_CONFIG;
    let service = match manager.open_service("VpnUs", rights) {
        Ok(s) => s,
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let config = service.query_config()?;
    let path = config.executable_path.to_string_lossy();
    let path = path.trim().strip_suffix(" run").unwrap_or(path.trim());
    ensure!(
        Path::new(path.trim_matches('"'))
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("VpnUs.Service.exe")),
        "Служба VpnUs принадлежит другой программе"
    );
    // Keep the 1.x data and service registration available for a downgrade.
    if config.start_type == ServiceStartType::AutoStart {
        let status = silent(folder(CSIDL_SYSTEM)?.join("sc.exe"))
            .args(["config", "VpnUs", "start=", "demand"])
            .status()?;
        ensure!(
            status.success(),
            "Не удалось переключить VpnUs 1.x на ручной запуск"
        );
    }
    if let Err(err) = halt(&service) {
        if config.start_type == ServiceStartType::AutoStart {
            let _ = silent(folder(CSIDL_SYSTEM)?.join("sc.exe"))
                .args(["config", "VpnUs", "start=", "delayed-auto"])
                .status();
        }
        return Err(err);
    }
    Ok(())
}

fn folder(id: u32) -> Result<PathBuf> {
    let mut buf = [0u16; 260];
    ensure!(
        unsafe { SHGetFolderPathW(null_mut(), id as i32, null_mut(), 0, buf.as_mut_ptr()) } == 0,
        "Не обнаружена системная папка"
    );
    Ok(PathBuf::from(String::from_utf16(
        &buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())],
    )?))
}
fn check_location(path: &Path) -> Result<()> {
    if path.try_exists()? {
        ensure!(
            fs::symlink_metadata(path)?.file_attributes() & 0x400 == 0,
            "Установка через символьную ссылку запрещена"
        )
    }
    Ok(())
}
fn halt(service: &Service) -> Result<()> {
    let state = service.query_status()?.current_state;
    if state != ServiceState::Stopped && state != ServiceState::StopPending {
        service.stop()?;
    }
    let until = Instant::now() + Duration::from_secs(20);
    while service.query_status()?.current_state != ServiceState::Stopped {
        ensure!(
            Instant::now() < until,
            "Остановка службы заняла слишком много времени"
        );
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}
pub fn install(args: &[String]) -> Result<()> {
    ensure!(
        platform::admin(),
        "Установка службы требует прав администратора"
    );
    let root = folder(CSIDL_PROGRAM_FILES)?.join("VpnUs Rust");
    let state = root.join("state");
    let target = root.join("VpnUsRustService.exe");
    let app = root.join("VpnUsRust.exe");
    for path in [&root, &state, &target, &app] {
        check_location(path)?;
    }
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )?;
    let access = ServiceAccess::QUERY_STATUS
        | ServiceAccess::QUERY_CONFIG
        | ServiceAccess::START
        | ServiceAccess::STOP
        | ServiceAccess::DELETE
        | ServiceAccess::CHANGE_CONFIG;
    let old = match manager.open_service(NAME, access) {
        Ok(svc) => {
            let cfg = svc.query_config()?;
            let path = cfg.executable_path.to_string_lossy();
            ensure!(
                Path::new(path.trim_matches('"')) == target,
                "Обнаружена служба с другим путём. Установка отменена."
            );
            Some(svc)
        }
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => None,
        Err(e) => return Err(e.into()),
    };
    if platform::processes()
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("VpnUsRust.exe"))
    {
        bail!("Закройте VpnUs Rust через значок в трее и повторите операцию.")
    }
    if args[0] == "--uninstall" {
        if let Some(s) = old {
            halt(&s)?;
            s.delete()?;
        }
        for file in [app, target] {
            if file.is_file() {
                fs::remove_file(file)?;
            }
        }
        // Explicitly preserve settings, server credentials, cached rules and the downloaded core.
        return Ok(());
    }
    let upgrade = args[0] == "--upgrade";
    ensure!(
        (args[0] == "--install" && args.len() == 2) || (upgrade && args.len() == 1),
        "Запустите Install.cmd"
    );
    let identity = if upgrade {
        caller_sid()?
    } else {
        args[1].clone()
    };
    let sid = identity.as_str();
    ensure!(
        sid.starts_with("S-1-") && sid[4..].chars().all(|c| c == '-' || c.is_ascii_digit()),
        "Неверный SID"
    );
    let source = std::env::current_exe()?;
    let gui = source.with_file_name(if upgrade {
        "VpnUs.exe"
    } else {
        "VpnUsRust.exe"
    });
    ensure!(
        gui.is_file() && source != target,
        "Распакуйте архив полностью и запустите Install.cmd"
    );
    if state.join("owner.sid").exists() {
        ensure!(
            fs::read_to_string(state.join("owner.sid"))?.trim() == sid,
            "Профиль принадлежит другому пользователю Windows."
        );
    }
    fs::create_dir_all(&state)?;
    let acl = silent(folder(CSIDL_SYSTEM)?.join("icacls.exe"))
        .arg(&state)
        .args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
        ])
        .status()?;
    ensure!(acl.success(), "Не удалось защитить данные службы");
    atomic(&state.join("owner.sid"), sid.as_bytes())?;
    if let Some(s) = &old {
        halt(s)?;
    }
    if upgrade {
        let legacy = folder(CSIDL_COMMON_APPDATA)?.join("VpnUs");
        if !state.join("profile.json").try_exists()? && legacy.join("settings.json").is_file() {
            let allow = fs::read_to_string(legacy.join("ipc.allow")).unwrap_or_default();
            let authorized = allow
                .lines()
                .any(|v| v.trim().trim_start_matches('\u{feff}') == sid);
            if authorized {
                let _ = vpnus::migration::import(&legacy, &state);
            }
        }
    }
    if !upgrade || app.is_file() {
        atomic(&app, &fs::read(gui)?).context("Не удалось установить клиент")?;
    }
    atomic(&target, &fs::read(source)?).context("Не удалось установить службу")?;
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: "VpnUs Rust".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: target.clone(),
        launch_arguments: vec![],
        dependencies: vec![
            ServiceDependency::Service("Tcpip".into()),
            ServiceDependency::Service("Nsi".into()),
        ],
        account_name: None,
        account_password: None,
    };
    let fresh = old.is_none();
    let service = match old {
        Some(s) => {
            s.change_config(&info)?;
            s
        }
        None => manager.create_service(&info, access)?,
    };
    let result = (|| -> Result<()> {
        service.set_description("VpnUs Rust — управление туннелем sing-box")?;
        service.set_delayed_auto_start(true)?;
        service.start::<&str>(&[])?;
        let until = Instant::now() + Duration::from_secs(15);
        while service.query_status()?.current_state != ServiceState::Running {
            ensure!(
                Instant::now() < until,
                "Не удалось дождаться запуска службы"
            );
            thread::sleep(Duration::from_millis(250));
        }
        if upgrade {
            retire_legacy(&manager)?;
        }
        Ok(())
    })();
    if result.is_err() && fresh {
        let _ = halt(&service);
        let _ = service.delete();
    }
    result
}
