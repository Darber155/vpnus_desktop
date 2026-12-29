use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::PathBuf,
    ptr::{null, null_mut},
    thread,
    time::Duration,
};
use tray_icon::{
    TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use vpnus::{
    engine::{self, Shared},
    ipc,
    platform::{self, wide},
};
use windows_sys::Win32::{
    Foundation::*, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*,
};
pub const TITLE: &str = "VpnUs · Rust";
pub fn handle(local: Option<Shared>, req: &Value, test: bool) -> Result<Value> {
    let cmd = req["cmd"].as_str().unwrap_or("");
    let run = |r: &Value| {
        if let Some(engine) = &local {
            engine::dispatch(engine, r)
        } else {
            ipc::request(r)
        }
    };
    if test && !matches!(cmd, "state" | "status" | "logs" | "smoke" | "ping") {
        bail!("Недоступно в тесте")
    }
    match cmd {
        "apps" => Ok(platform::apps()),
        "updates" | "backgroundUpdate" => vpnus::downloads::check_app(),
        "installFilter" => {
            vpnus::downloads::install_filter()?;
            Ok(Value::Null)
        }
        "installUpdate" => {
            vpnus::downloads::update_app(req["version"].as_str().context("Нет версии")?)?;
            Ok(Value::Null)
        }
        "pick" => Ok(platform::pick()),
        "autostart" => Ok(json!(platform::autostart(req["enabled"].as_bool())?)),
        "legacy" => {
            let s = if let Some(dir) = platform::portable_dir() {
                vpnus::migration::settings(&dir)?
            } else if local.is_none() {
                return run(&json!({"cmd":"legacy"}));
            } else {
                ipc::legacy()?
            };
            run(&json!({"cmd":"refresh","settings":s}))
        }
        "export" => {
            let lines = run(&json!({"cmd":"logs"}))?;
            let path = platform::user_root().join(format!("journal-{}.txt", vpnus::now()));
            let mut out = String::new();
            for line in lines.as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "[{}] {} {}\r\n",
                    line["time"],
                    line["level"].as_str().unwrap_or(""),
                    line["text"].as_str().unwrap_or("")
                ));
            }
            std::fs::write(&path, out)?;
            vpnus::silent("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn()?;
            Ok(json!(path))
        }
        "releases" => {
            let url = "https://github.com/Darber155/vpnus_desktop/releases";
            unsafe {
                windows_sys::Win32::UI::Shell::ShellExecuteW(
                    null_mut(),
                    wide("open").as_ptr(),
                    wide(url).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            Ok(Value::Null)
        }
        "folder" => {
            vpnus::silent("explorer.exe")
                .arg(platform::user_root())
                .spawn()?;
            Ok(Value::Null)
        }
        _ => run(req),
    }
}
pub struct Session {
    pub local: Option<Shared>,
    pub root: PathBuf,
    pub tray_start: bool,
    pub test: bool,
    _instance: Option<OwnedHandle>,
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.test {
            for sub in ["standalone", "proxy"] {
                let profile = self.root.join(sub);
                let _ = std::fs::remove_dir(profile.join("rules"));
                let _ = std::fs::remove_dir(profile);
            }
            let _ = std::fs::remove_dir(&self.root);
        }
    }
}
pub fn session(test: bool) -> Result<Option<Session>> {
    let args = std::env::args().collect::<Vec<_>>();
    let proxy_only = args.iter().any(|s| s == "--proxy");
    let tray_start = !test && args.iter().any(|s| s == "--tray");
    let instance = if test {
        None
    } else {
        unsafe {
            let handle = CreateMutexW(null(), 0, wide(r"Local\VpnUsRust.Main").as_ptr());
            ensure!(!handle.is_null(), "Ошибка запуска");
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let wnd = FindWindowW(null(), wide(TITLE).as_ptr());
                if !wnd.is_null() {
                    ShowWindow(wnd, SW_RESTORE);
                    SetForegroundWindow(wnd);
                }
                CloseHandle(handle);
                return Ok(None);
            }
            Some(OwnedHandle::from_raw_handle(handle))
        }
    };
    let root = if test {
        let nonce = getrandom::u64().map_err(|e| anyhow::anyhow!("{e}"))?;
        let path = std::env::temp_dir().join(format!("vpnus-render-{nonce:016x}"));
        std::fs::create_dir(&path)?;
        path
    } else {
        platform::user_root()
    };
    std::fs::create_dir_all(&root)?;
    let portable = platform::portable_dir().filter(|_| !test);
    let local = if !test && !proxy_only && portable.is_none() && ipc::installed() {
        None
    } else {
        let profile = root.join(if proxy_only { "proxy" } else { "standalone" });
        if let Some(dir) = portable
            && !proxy_only
        {
            let _ = vpnus::migration::import(&dir, &profile);
        }
        let e = engine::shared(profile, false, proxy_only)?;
        if !test {
            let weak = std::sync::Arc::downgrade(&e);
            thread::spawn(move || {
                while let Some(e) = weak.upgrade() {
                    thread::sleep(Duration::from_secs(1));
                    if let Ok(mut app) = e.try_lock() {
                        app.tick()
                    }
                }
            });
        }
        Some(e)
    };
    Ok(Some(Session {
        local,
        root,
        tray_start,
        test,
        _instance: instance,
    }))
}
pub fn tray(
    sender: iced::futures::channel::mpsc::UnboundedSender<crate::M>,
) -> Result<tray_icon::TrayIcon> {
    use crate::M;
    let menu = Menu::new();
    let open = MenuItem::new("Открыть VpnUs", true, None);
    let toggle = MenuItem::new("Подключить / отключить", true, None);
    let exit = MenuItem::new("Выйти", true, None);
    menu.append_items(&[&open, &toggle, &exit])?;
    let (a, b) = (open.id().clone(), toggle.id().clone());
    let control = sender.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = control.unbounded_send(if e.id == a {
            M::Show
        } else if e.id == b {
            M::TrayToggle
        } else {
            M::Exit
        });
    }));
    let control = sender.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if matches!(
            e,
            TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            }
        ) {
            let _ = control.unbounded_send(M::Show);
        }
    }));
    let tray_icon = match tray_icon::Icon::from_resource(1, Some((32, 32))) {
        Ok(image) => image,
        Err(_) => {
            let (data, w, h) = icon_pixels().context("Не удалось прочитать значок")?;
            tray_icon::Icon::from_rgba(data, w, h)?
        }
    };
    Ok(TrayIconBuilder::new()
        .with_tooltip("VpnUs")
        .with_menu_on_left_click(false)
        .with_menu(Box::new(menu))
        .with_icon(tray_icon)
        .build()?)
}
fn icon_pixels() -> Option<(Vec<u8>, u32, u32)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!("../window.png")))
        .read_info()
        .ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let meta = reader.next_frame(&mut data).ok()?;
    data.truncate(meta.buffer_size());
    Some((data, meta.width, meta.height))
}
pub fn icon() -> Option<iced::window::Icon> {
    let (pixels, width, height) = icon_pixels()?;
    iced::window::icon::from_rgba(pixels, width, height).ok()
}
pub fn shutdown(local: &Option<Shared>) {
    if let Some(e) = local
        && let Ok(mut a) = e.try_lock()
    {
        let _ = a.execute(&json!({"cmd":"disconnect"}));
    }
}
