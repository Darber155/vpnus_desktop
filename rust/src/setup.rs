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
use windows_sys::Win32::UI::Shell::{CSIDL_PROGRAM_FILES, CSIDL_SYSTEM, SHGetFolderPathW};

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
    ensure!(
        args[0] == "--install" && args.len() == 2,
        "Запустите Install.cmd"
    );
    let sid = args[1].as_str();
    ensure!(
        sid.starts_with("S-1-") && sid[4..].chars().all(|c| c == '-' || c.is_ascii_digit()),
        "Неверный SID"
    );
    let source = std::env::current_exe()?;
    let gui = source.with_file_name("VpnUsRust.exe");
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
    atomic(&app, &fs::read(gui)?).context("Не удалось установить клиент")?;
    atomic(&target, &fs::read(source)?).context("Не удалось установить службу")?;
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: "VpnUs Rust".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: target,
        launch_arguments: vec![],
        dependencies: vec![
            ServiceDependency::Service("Tcpip".into()),
            ServiceDependency::Service("Nsi".into()),
        ],
        account_name: None,
        account_password: None,
    };
    let service = match old {
        Some(s) => {
            s.change_config(&info)?;
            s
        }
        None => manager.create_service(&info, access)?,
    };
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
    Ok(())
}
