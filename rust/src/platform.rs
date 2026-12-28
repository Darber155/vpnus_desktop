use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    process::Child,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, JobObjects::*, Threading::*},
    UI::{Controls::Dialogs::*, Shell::IsUserAnAdmin},
};
use winreg::{RegKey, enums::*};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(data: &[u16]) -> String {
    String::from_utf16_lossy(&data[..data.iter().position(|v| *v == 0).unwrap_or(data.len())])
}
pub fn admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
pub fn protect(child: &Child) -> Result<OwnedHandle> {
    // The kernel closes the tunnel even when the supervisor itself crashes.
    unsafe {
        let job = CreateJobObjectW(null(), null());
        ensure!(!job.is_null(), "Не удалось создать задание Windows");
        let handle = OwnedHandle::from_raw_handle(job);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        ensure!(
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&limits) as u32
            ) != 0
                && AssignProcessToJobObject(job, child.as_raw_handle()) != 0,
            "Не удалось связать ядро со службой"
        );
        Ok(handle)
    }
}
pub fn processes() -> Vec<(String, u32)> {
    let mut result = vec![];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return result;
        }
        let _guard = OwnedHandle::from_raw_handle(snap);
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            result.push((string(&e.szExeFile), e.th32ProcessID));
            ok = Process32NextW(snap, &mut e);
        }
    }
    result
}
fn shortcut(path: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        Win32::{
            System::Com::*,
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{Interface, PCWSTR},
    };
    let file: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let storage: IPersistFile = shell.cast().ok()?;
        storage.Load(PCWSTR(file.as_ptr()), STGM_READ).ok()?;
        let mut target = [0u16; 2048];
        shell.GetPath(&mut target, null_mut(), 0).ok()?;
        Some(PathBuf::from(string(&target)))
    }
}
fn start_menu(dir: &Path, depth: u8, add: &mut impl FnMut(String, String, bool)) {
    if depth == 0 {
        return;
    }
    let Ok(files) = dir.read_dir() else { return };
    for file in files.flatten() {
        let path = file.path();
        let Ok(kind) = file.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            start_menu(&path, depth - 1, add);
        } else if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
            && let Some(target) = shortcut(&path)
        {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let exe = target.to_string_lossy();
            if !exe.to_lowercase().contains("unins") {
                add(exe.into(), name.into(), false);
            }
        }
    }
}
pub fn dropped(paths: Vec<PathBuf>) -> Vec<Value> {
    use windows::Win32::System::Com::*;
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    let items = paths
        .into_iter()
        .filter_map(|path| {
            let path = if path.extension()?.eq_ignore_ascii_case("lnk") {
                shortcut(&path)?
            } else {
                path
            };
            if !path.extension()?.eq_ignore_ascii_case("exe")
                || path.to_string_lossy().starts_with(r"\\")
                || !path.is_file()
            {
                return None;
            }
            Some(json!({"name":path.file_stem()?.to_string_lossy(),"path":path}))
        })
        .collect();
    if com {
        unsafe {
            CoUninitialize();
        }
    }
    items
}
pub fn apps() -> Value {
    let mut found = BTreeMap::new();
    let mut add = |path: String, name: String, running: bool| {
        let key = path.to_lowercase();
        if key.ends_with(".exe")
            && !key.starts_with(r"c:\windows\")
            && !key.starts_with(r"\\")
            && Path::new(&path).is_absolute()
            && Path::new(&path).is_file()
        {
            found.insert(key, json!({"name":name,"path":path,"running":running}));
        }
    };
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            for (key, value, title) in [
                (
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                    "DisplayIcon",
                    "DisplayName",
                ),
                (
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths",
                    "",
                    "",
                ),
            ] {
                let Ok(parent) = RegKey::predef(hive).open_subkey_with_flags(key, KEY_READ | view)
                else {
                    continue;
                };
                for id in parent.enum_keys().flatten() {
                    let Ok(k) = parent.open_subkey(&id) else {
                        continue;
                    };
                    let Ok(icon) = k.get_value::<String, _>(value) else {
                        continue;
                    };
                    let path = icon
                        .split(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"')
                        .to_owned();
                    let name = if title.is_empty() {
                        id.trim_end_matches(".exe").to_owned()
                    } else {
                        k.get_value(title).unwrap_or(id)
                    };
                    if !path.to_lowercase().contains("unins") {
                        add(path, name, false);
                    }
                }
            }
        }
    }
    use windows::Win32::System::Com::*;
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok() {
        for var in ["ProgramData", "APPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                start_menu(
                    &PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"),
                    8,
                    &mut add,
                );
            }
        }
        unsafe {
            CoUninitialize();
        }
    }
    for (name, pid) in processes() {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            let _guard = OwnedHandle::from_raw_handle(h);
            let mut buf = [0u16; 2048];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                add(string(&buf), name.trim_end_matches(".exe").into(), true);
            }
        }
    }
    Value::Array(found.into_values().collect())
}
pub fn pick() -> Value {
    let filter = wide("Приложения Windows\0*.exe\0\0");
    let mut path = [0u16; 4096];
    let mut of = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
        hwndOwner: null_mut(),
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut of) } == 0 {
        return Value::Null;
    }
    let path = string(&path);
    let name = Path::new(&path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    json!({"name":name,"path":path})
}
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("portable.flag")
        .is_file()
        .then(|| dir.join("data"))
}
pub fn user_root() -> PathBuf {
    if let Some(dir) = portable_dir() {
        return dir.join("rust-ui");
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("VpnUsRust")
}
pub fn autostart(enabled: Option<bool>) -> Result<bool> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?
        .0;
    let name = if portable_dir().is_none()
        && std::env::current_exe()?
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("VpnUs.exe"))
    {
        "VpnUs"
    } else {
        "VpnUsRust"
    };
    let proxy = if std::env::args().any(|a| a == "--proxy") {
        " --proxy"
    } else {
        ""
    };
    let value = format!("\"{}\" --tray{proxy}", std::env::current_exe()?.display());
    match enabled {
        Some(true) => key.set_value(name, &value)?,
        Some(false) if key.get_raw_value(name).is_ok() => key.delete_value(name)?,
        _ => {}
    }
    Ok(key.get_value::<String, _>(name).is_ok_and(|s| s == value))
}
