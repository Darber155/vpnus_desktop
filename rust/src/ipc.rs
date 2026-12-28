use crate::{
    Settings,
    engine::{Shared, dispatch},
    platform::wide,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::PathBuf,
    ptr::null_mut,
    thread,
    time::Duration,
};
use windows_service::{
    service::ServiceAccess,
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, SECURITY_ATTRIBUTES},
    Storage::FileSystem::*,
    System::Pipes::*,
};

pub const NAME: &str = "VpnUsRust";
const PIPE: &str = r"\\.\pipe\VpnUsRust-v2";
const LIMIT: usize = 16 * 1024 * 1024;
pub fn send(mut w: impl Write, data: &Value) -> Result<()> {
    let bytes = serde_json::to_vec(data)?;
    ensure!(bytes.len() <= LIMIT, "Слишком большой ответ");
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(&bytes)?;
    w.flush()?;
    Ok(())
}
pub fn read(mut r: impl Read) -> Result<Value> {
    let mut hdr = [0; 4];
    r.read_exact(&mut hdr)?;
    let len = u32::from_le_bytes(hdr) as usize;
    ensure!((1..=LIMIT).contains(&len), "Некорректный размер сообщения");
    let mut bytes = vec![0; len];
    r.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
fn pid(name: &str) -> Result<u32> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = manager.open_service(name, ServiceAccess::QUERY_STATUS)?;
    service
        .query_status()?
        .process_id
        .filter(|p| *p > 0)
        .context("Служба остановлена")
}
pub fn installed() -> bool {
    ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .and_then(|m| m.open_service(NAME, ServiceAccess::QUERY_STATUS))
        .is_ok()
}
fn call(path: &str, name: &str, request: &Value) -> Result<Value> {
    let server = pid(name)?;
    exchange(path, name, server, request)
}
fn exchange(path: &str, name: &str, server: u32, request: &Value) -> Result<Value> {
    let mut pipe = loop {
        match OpenOptions::new()
            .access_mode(if name == NAME { 0x12019b } else { 0xc0000000 })
            .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
            .open(path)
        {
            Ok(p) => break p,
            Err(e) if e.raw_os_error() == Some(231) => {
                if unsafe { WaitNamedPipeW(wide(path).as_ptr(), 2000) } == 0 {
                    bail!("Служба занята")
                }
            }
            Err(e) => return Err(e).context("Нет соединения со службой"),
        }
    };
    let mut actual = 0;
    ensure!(
        unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut actual) } != 0
            && actual == server,
        "Службу не удалось подтвердить"
    );
    send(&mut pipe, request)?;
    let r = read(&mut pipe)?;
    ensure!(
        r["ok"] == true,
        "{}",
        r["error"].as_str().unwrap_or("Служба вернула ошибку")
    );
    Ok(r["result"].clone())
}
pub fn request(req: &Value) -> Result<Value> {
    call(PIPE, NAME, req)
}
// Explicit, read-only migration. Discard legacy outbound objects and the old IPC token.
pub fn legacy() -> Result<Settings> {
    let path = PathBuf::from(std::env::var_os("ProgramData").context("ProgramData")?)
        .join(r"VpnUs\ipc.token");
    let token = fs::read_to_string(path).context("Нет доступа к профилю VpnUs 1.x")?;
    let r = call(
        r"\\.\pipe\vpnus-service",
        "VpnUs",
        &json!({"cmd":"getSettings","id":"rust-migration","args":{"token":token.trim()}}),
    )?;
    let mut s: Settings = serde_json::from_value(r["settings"].clone())
        .context("Неподдерживаемые настройки старой версии")?;
    s.tun_interface = "VpnUsRust".into();
    s.auto_connect = false;
    ensure!(
        !s.subscription_url.is_empty(),
        "В старом профиле нет ссылки на подписку"
    );
    s.validate()?;
    Ok(s)
}
fn create(sid: &str, path: &str) -> Result<File> {
    ensure!(
        sid.starts_with("S-1-") && sid[4..].chars().all(|c| c == '-' || c.is_ascii_digit()),
        "Неверный SID"
    );
    // Local, owner-only channel. 0x12019b grants read/write without FILE_CREATE_PIPE_INSTANCE.
    let acl = wide(&format!("D:P(A;;GA;;;SY)(A;;0x12019b;;;{sid})"));
    unsafe {
        let mut sd = null_mut();
        ensure!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                acl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut()
            ) != 0,
            "Не удалось создать ACL"
        );
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let pipe = CreateNamedPipeW(
            wide(path).as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_TYPE_BYTE | PIPE_WAIT,
            24,
            65536,
            65536,
            3000,
            &security,
        );
        LocalFree(sd);
        if pipe == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(File::from_raw_handle(pipe))
    }
}
pub fn listen(sid: String, engine: Shared) -> Result<()> {
    let mut current = create(&sid, PIPE)?;
    thread::spawn(move || {
        loop {
            let mut conn = current;
            if unsafe {
                ConnectNamedPipe(conn.as_raw_handle(), null_mut()) != 0
                    || GetLastError() == ERROR_PIPE_CONNECTED
            } {
                let backend = engine.clone();
                thread::spawn(move || {
                    let result = read(&mut conn).and_then(|req| dispatch(&backend, &req));
                    let reply = match result {
                        Ok(data) => json!({"ok":true,"result":data}),
                        Err(e) => json!({"ok":false,"error":e.to_string()}),
                    };
                    let _ = send(&mut conn, &reply);
                    unsafe {
                        FlushFileBuffers(conn.as_raw_handle());
                        DisconnectNamedPipe(conn.as_raw_handle());
                    }
                });
            }
            current = loop {
                if let Ok(c) = create(&sid, PIPE) {
                    break c;
                }
                thread::sleep(Duration::from_millis(100))
            };
        }
    });
    Ok(())
}

#[test]
#[ignore = "set VPNUS_TEST_SID to your account's SID"]
fn local_pipe_round_trip() {
    let path = format!(r"\\.\pipe\VpnUsRust-test-{}", std::process::id());
    let mut chan = create(&std::env::var("VPNUS_TEST_SID").unwrap(), &path).unwrap();
    let worker = thread::spawn(move || {
        assert!(unsafe {
            ConnectNamedPipe(chan.as_raw_handle(), null_mut()) != 0
                || GetLastError() == ERROR_PIPE_CONNECTED
        });
        assert_eq!(read(&mut chan).unwrap()["cmd"], "status");
        send(&mut chan, &json!({"ok":true,"result":{"state":"ready"}})).unwrap();
        unsafe {
            FlushFileBuffers(chan.as_raw_handle());
            DisconnectNamedPipe(chan.as_raw_handle());
        }
    });
    let v = exchange(&path, NAME, std::process::id(), &json!({"cmd":"status"})).unwrap();
    assert_eq!(v["state"], "ready");
    worker.join().unwrap();
}
