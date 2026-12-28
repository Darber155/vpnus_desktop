#![windows_subsystem = "windows"]
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::PathBuf,
    ptr::{null, null_mut},
    thread,
    time::Duration,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, ResizeDirection::*, WindowBuilder},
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
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

const TITLE: &str = "VpnUs · Rust";
enum Msg {
    Native(Value),
    Reply(Value),
    Show,
    Toggle,
    Exit,
    Drop(Vec<PathBuf>),
}
fn handle(local: Option<Shared>, req: &Value, test: bool) -> Result<Value> {
    let cmd = req["cmd"].as_str().unwrap_or("");
    let run = |r: &Value| {
        if let Some(engine) = &local {
            engine::dispatch(engine, r)
        } else {
            ipc::request(r)
        }
    };
    if test && !matches!(cmd, "state" | "status" | "logs" | "smoke") {
        bail!("Недоступно в тесте")
    }
    match cmd {
        "apps" => Ok(platform::apps()),
        "updates" => vpnus::downloads::check_app(),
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
            unsafe {
                windows_sys::Win32::UI::Shell::ShellExecuteW(
                    null_mut(),
                    wide("open").as_ptr(),
                    wide("https://github.com/Darber155/vpnus_desktop/releases").as_ptr(),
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
                wide(&format!("{e:#}")).as_ptr(),
                wide("VpnUs").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
fn launch(test: bool) -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    let proxy_only = args.iter().any(|s| s == "--proxy");
    let tray_start = args.iter().any(|s| s == "--tray");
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
                return Ok(());
            }
            Some(OwnedHandle::from_raw_handle(handle))
        }
    };
    let root = if test {
        std::env::temp_dir().join(format!("vpnus-render-{}", std::process::id()))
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
        let weak = std::sync::Arc::downgrade(&e);
        thread::spawn(move || {
            while let Some(e) = weak.upgrade() {
                thread::sleep(Duration::from_secs(1));
                if let Ok(mut app) = e.try_lock() {
                    app.tick()
                }
            }
        });
        Some(e)
    };
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let tx = events.create_proxy();
    let response = tx.clone();
    let icon = Icon::from_resource(1, None).ok();
    let bounds = events
        .primary_monitor()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(LogicalSize::new(1920., 1080.));
    let saved = root.join("window.json");
    let (width, height) = std::fs::read(&saved)
        .ok()
        .and_then(|b| serde_json::from_slice::<(f64, f64)>(&b).ok())
        .unwrap_or((1080., 732.));
    let width = width.clamp(780., (bounds.width - 28.).max(780.));
    let height = height.clamp(570., (bounds.height - 72.).max(570.));
    let window = WindowBuilder::new()
        .with_title(TITLE)
        .with_visible(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .with_inner_size(LogicalSize::new(width, height))
        .with_min_inner_size(LogicalSize::new(780., 570.))
        .build(&events)?;
    let tray = if !test {
        let menu = Menu::new();
        let open = MenuItem::new("Открыть VpnUs", true, None);
        let toggle = MenuItem::new("Подключить / отключить", true, None);
        let exit = MenuItem::new("Выйти", true, None);
        menu.append_items(&[&open, &toggle, &exit])?;
        let (a, b) = (open.id().clone(), toggle.id().clone());
        let control = tx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let _ = control.send_event(if e.id == a {
                Msg::Show
            } else if e.id == b {
                Msg::Toggle
            } else {
                Msg::Exit
            });
        }));
        let control = tx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if matches!(
                e,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = control.send_event(Msg::Show);
            }
        }));
        let tray_icon = tray_icon::Icon::from_resource(1, Some((32, 32)))
            .or_else(|_| tray_icon::Icon::from_rgba([87, 225, 182, 255].repeat(256), 16, 16))?;
        Some(
            TrayIconBuilder::new()
                .with_tooltip("VpnUs")
                .with_menu_on_left_click(false)
                .with_icon(tray_icon)
                .with_menu(Box::new(menu))
                .build()?,
        )
    } else {
        None
    };
    let html = include_str!("../ui/index.html")
        .replace("/*CSS*/", include_str!("../ui/style.css"))
        .replace("/*JS*/", include_str!("../ui/app.js"))
        .replace("/*ENV*/", if test { "window.__smoke=true;" } else { "" });
    let mut ctx = WebContext::new(Some(root.join("WebView")));
    let dropped = tx.clone();
    let first = std::cell::Cell::new(true);
    let web = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_html(html)
        .with_background_color((16, 18, 22, 255))
        .with_browser_accelerator_keys(false)
        .with_devtools(false)
        .with_navigation_handler(move |s| {
            first.replace(false)
                && (s.starts_with("data:text/html") || s == "about:blank" || s.is_empty())
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_drag_drop_handler(move |event| {
            if let wry::DragDropEvent::Drop { paths, .. } = event {
                let _ = dropped.send_event(Msg::Drop(paths));
            }
            true
        })
        .with_ipc_handler(move |r| {
            if r.body().len() < 12 * 1024 * 1024
                && let Ok(v) = serde_json::from_str::<Value>(r.body())
            {
                let _ = tx.send_event(Msg::Native(v));
            }
        })
        .build(&window)
        .context("Не удалось запустить WebView2")?;
    if !test && !tray_start {
        window.set_visible(true);
        window.set_focus();
    }
    if test {
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(22));
            std::process::exit(4);
        });
    }
    let local_engine = local.clone();
    events.run(move |event, _, flow| {
        let _hold = (&instance, &tray, &ctx);
        *flow = ControlFlow::Wait;
        let show = || {
            window.set_visible(true);
            window.set_minimized(false);
            window.set_focus();
        };
        let save_size = || {
            let size = window.inner_size().to_logical::<f64>(window.scale_factor());
            if !test && !window.is_maximized() && size.width >= 779. && size.height >= 569. {
                let _ = vpnus::atomic(
                    &saved,
                    json!([size.width, size.height]).to_string().as_bytes(),
                );
            }
        };
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_size();
                window.set_visible(false)
            }
            Event::UserEvent(Msg::Show) => show(),
            Event::UserEvent(Msg::Toggle) => {
                let _ = web.evaluate_script("window.toggleVpn()");
            }
            Event::UserEvent(Msg::Exit) => {
                save_size();
                if let Some(e) = &local_engine
                    && let Ok(mut app) = e.try_lock()
                {
                    let _ = app.execute(&json!({"cmd":"disconnect"}));
                }
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(Msg::Drop(paths)) => {
                let items = platform::dropped(paths);
                let _ = web.evaluate_script(&format!("window.receiveFiles({})", json!(items)));
            }
            Event::UserEvent(Msg::Reply(value)) => {
                let _ = web.evaluate_script(&format!("window.reply({value})"));
            }
            Event::UserEvent(Msg::Native(req)) => match req["cmd"].as_str().unwrap_or("") {
                "smoke" if test => std::process::exit(if req["ok"] == true { 0 } else { 3 }),
                "drag" => {
                    let _ = window.drag_window();
                }
                "resize" => {
                    let _ = window.drag_resize_window(match req["edge"].as_str() {
                        Some("n") => North,
                        Some("ne") => NorthEast,
                        Some("nw") => NorthWest,
                        Some("e") => East,
                        Some("s") => South,
                        Some("w") => West,
                        Some("sw") => SouthWest,
                        _ => SouthEast,
                    });
                }
                "minimize" => window.set_minimized(true),
                "maximize" => window.set_maximized(!window.is_maximized()),
                "hide" => {
                    save_size();
                    window.set_visible(false)
                }
                _ => {
                    let out = response.clone();
                    let backend = local.clone();
                    thread::spawn(move || {
                        let result = handle(backend, &req, test);
                        if req["cmd"] == "installUpdate" && result.is_ok() {
                            let _ = out.send_event(Msg::Exit);
                            return;
                        }
                        let r = match result {
                            Ok(v) => json!({"id":req["id"],"result":v}),
                            Err(e) => json!({"id":req["id"],"error":format!("{e:#}")}),
                        };
                        let _ = out.send_event(Msg::Reply(r));
                    });
                }
            },
            _ => {}
        }
    });
}
