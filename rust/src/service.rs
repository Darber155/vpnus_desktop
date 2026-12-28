#![windows_subsystem = "windows"]
use std::{ffi::OsString, sync::mpsc, time::Duration};
use vpnus::{engine, ipc};
use windows_service::{
    define_windows_service,
    service::*,
    service_control_handler::{self, ServiceControlHandlerResult as Handler},
    service_dispatcher,
};
define_windows_service!(ffi_main, service_main);
mod setup;
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !args.is_empty() {
        if let Err(e) = setup::install(&args) {
            if args[0] == "--upgrade" {
                eprintln!("{e:#}");
                std::process::exit(1)
            }
            use vpnus::platform::wide;
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    wide(&format!("{e:#}")).as_ptr(),
                    wide("VpnUs Rust").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
        return;
    }
    if service_dispatcher::start(ipc::NAME, ffi_main).is_err() {
        std::process::exit(1)
    }
}
fn service_main(_: Vec<OsString>) {
    if run().is_err() {
        std::process::exit(1)
    }
}
fn run() -> anyhow::Result<()> {
    let root = std::env::current_exe()?.with_file_name("state");
    let (tx, rx) = mpsc::channel();
    let handle = service_control_handler::register(ipc::NAME, move |event| match event {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = tx.send(());
            Handler::NoError
        }
        ServiceControl::Interrogate => Handler::NoError,
        _ => Handler::NotImplemented,
    })?;
    let report = |state: ServiceState| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::from_secs(8),
            process_id: None,
        })
    };
    let owner = std::fs::read_to_string(root.join("owner.sid"))?;
    let engine = engine::shared(root, true, false)?;
    ipc::listen(owner.trim().into(), engine.clone())?;
    report(ServiceState::Running)?;
    let weak = std::sync::Arc::downgrade(&engine);
    std::thread::spawn(move || {
        while let Some(e) = weak.upgrade() {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(mut live) = e.try_lock() {
                live.tick();
            }
        }
    });
    let _ = rx.recv();
    report(ServiceState::StopPending)?;
    if let Ok(mut e) = engine.try_lock() {
        let _ = e.execute(&serde_json::json!({"cmd":"disconnect"}));
    }
    report(ServiceState::Stopped)?;
    Ok(())
}
