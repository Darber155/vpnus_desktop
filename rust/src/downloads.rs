use crate::{Settings, atomic, config};
use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant},
};
fn client(secs: u64) -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .user_agent(concat!("VpnUsRust/", env!("CARGO_PKG_VERSION")))
        .no_proxy()
        .timeout(Duration::from_secs(secs))
        .build()?)
}
fn download(c: &Client, url: &str, max: u64) -> Result<Vec<u8>> {
    let mut data = vec![];
    c.get(url)
        .send()?
        .error_for_status()?
        .take(max + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= max, "Файл превышает лимит");
    Ok(data)
}
pub fn rules(s: &Settings, root: &Path, force: bool) -> Result<usize> {
    let c = client(12)?;
    let mut changed = 0;
    let files: Vec<_> = config::catalog(s)
        .into_iter()
        .filter(|(tag, _)| {
            let p = root.join(format!("{tag}.srs"));
            force
                || !config::cached(&p)
                || !fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|d| d.as_secs() < 604800)
        })
        .collect();
    for batch in files.chunks(5) {
        std::thread::scope(|scope| {
            let mut handles = vec![];
            for (tag, url) in batch {
                let c = &c;
                handles.push(scope.spawn(move || -> Result<bool> {
                    let path = root.join(format!("{tag}.srs"));
                    let data = download(c, url, 64 * 1024 * 1024)?;
                    ensure!(
                        data.starts_with(b"SRS") && data.len() > 12,
                        "Некорректный набор"
                    );
                    let changed = fs::read(&path).ok().as_ref() != Some(&data);
                    atomic(&path, &data)?;
                    Ok(changed)
                }));
            }
            for h in handles {
                if let Ok(Ok(true)) = h.join() {
                    changed += 1
                }
            }
        });
    }
    Ok(changed)
}
#[derive(Default)]
pub struct Progress {
    pub percent: AtomicU32,
    pub cancelled: AtomicBool,
}
impl Progress {
    pub fn check(&self) -> Result<()> {
        ensure!(!self.cancelled.load(Relaxed), "Загрузка отменена");
        Ok(())
    }
}
pub struct CoreArchive {
    version: String,
    bytes: Vec<u8>,
}
fn read_archive(mut body: impl Read, size: usize, progress: &Progress) -> Result<Vec<u8>> {
    ensure!(
        (1..=200 * 1024 * 1024).contains(&size),
        "Недопустимый размер архива"
    );
    let start = Instant::now();
    let mut bytes = Vec::with_capacity(size);
    let mut buf = vec![0; 65536];
    loop {
        progress.check()?;
        ensure!(
            start.elapsed() < Duration::from_secs(900),
            "Истекло время загрузки архива"
        );
        let count = body
            .read(&mut buf)
            .context("Не удалось дочитать архив sing-box")?;
        if count == 0 {
            break;
        }
        ensure!(
            bytes.len() + count <= size,
            "Размер архива превышает заявленный"
        );
        bytes.extend_from_slice(&buf[..count]);
        progress
            .percent
            .store((bytes.len() as u64 * 100 / size as u64) as u32, Relaxed);
    }
    ensure!(bytes.len() == size, "Архив загружен не полностью");
    Ok(bytes)
}
pub fn fetch_core(progress: &Progress) -> Result<CoreArchive> {
    let c = client(45)?;
    let r: Value = c
        .get("https://api.github.com/repos/SagerNet/sing-box/releases/latest")
        .send()?
        .error_for_status()?
        .json()?;
    let version = r["tag_name"]
        .as_str()
        .context("Нет версии")?
        .trim_start_matches('v');
    ensure!(
        version.chars().all(|c| c.is_ascii_digit() || c == '.') && !version.is_empty(),
        "Некорректная версия"
    );
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "amd64"
    };
    let file = format!("sing-box-{version}-windows-{arch}.zip");
    let asset = r["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == file))
        .context("Архив для Windows не найден")?;
    let digest = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("GitHub не предоставил контрольную сумму")?;
    let size = asset["size"].as_u64().context("Нет размера архива")?;
    progress.check()?;
    let response = c
        .get(format!(
            "https://github.com/SagerNet/sing-box/releases/download/v{version}/{file}"
        ))
        .send()?
        .error_for_status()?;
    let bytes = read_archive(response, size.try_into()?, progress)?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == digest,
        "Контрольная сумма ядра не совпадает"
    );
    Ok(CoreArchive {
        version: version.to_string(),
        bytes,
    })
}
pub fn install_core(root: &Path, archive: CoreArchive) -> Result<String> {
    let CoreArchive { version, bytes } = archive;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut found = false;
    let dest = root.join(format!("core-{version}"));
    fs::create_dir_all(&dest)?;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        let Some(name) = entry.name().rsplit('/').next().map(str::to_string) else {
            continue;
        };
        if !matches!(
            name.as_str(),
            "sing-box.exe" | "wintun.dll" | "libcronet.dll"
        ) {
            continue;
        }
        ensure!(
            entry.size() <= 300 * 1024 * 1024,
            "Недопустимый размер ядра"
        );
        let mut b = Vec::new();
        entry.take(300 * 1024 * 1024 + 1).read_to_end(&mut b)?;
        ensure!(
            b.starts_with(b"MZ") && b.len() <= 300 * 1024 * 1024,
            "Повреждённый бинарный файл"
        );
        if name == "sing-box.exe" {
            found = true
        }
        let path = dest.join(name);
        if fs::read(&path).ok().as_ref() != Some(&b) {
            atomic(&path, &b)?;
        }
    }
    ensure!(found, "В архиве отсутствует sing-box.exe");
    Ok(version)
}
#[test]
fn download_size_and_cancel() {
    let p = Progress::default();
    assert_eq!(read_archive(&b"abc"[..], 3, &p).unwrap(), b"abc");
    assert_eq!(p.percent.load(Relaxed), 100);
    assert!(read_archive(&b"abc"[..], 2, &p).is_err());
    assert!(read_archive(&b"abc"[..], 4, &p).is_err());
    p.cancelled.store(true, Relaxed);
    assert!(read_archive(&b"abc"[..], 3, &p).is_err());
}
const CURRENT: &str = env!("CARGO_PKG_VERSION");
fn numbers(s: &str) -> Option<[u32; 3]> {
    if !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    s.split('.')
        .map(|s| s.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}
fn release_asset(r: &Value, arch: &str) -> Result<Option<Value>> {
    ensure!(
        r["draft"] == false && r["prerelease"] == false,
        "Ожидался стабильный релиз"
    );
    let tag = r["tag_name"].as_str().context("Нет версии")?;
    let version = tag.strip_prefix('v').context("Неподдерживаемый тег")?;
    if numbers(version).context("Неизвестный формат версии")?
        <= numbers(CURRENT).context("Версия клиента")?
    {
        return Ok(None);
    }
    let file = format!("VpnUs-Setup-{version}-{arch}.exe");
    let asset = r["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|f| f["name"] == file))
        .context("Нет установщика для этой архитектуры")?;
    let hash = asset["digest"]
        .as_str()
        .and_then(|v| v.strip_prefix("sha256:"))
        .filter(|v| v.len() == 64 && v.bytes().all(|x| x.is_ascii_hexdigit()))
        .context("Нет SHA-256 установщика")?;
    Ok(Some(
        serde_json::json!({"available":version,"name":file,"hash":hash,"size":asset["size"],"current":CURRENT,"portable":crate::platform::portable_dir().is_some()}),
    ))
}
pub fn check_app() -> Result<Value> {
    let r: Value = client(20)?
        .get("https://api.github.com/repos/Darber155/vpnus_desktop/releases/latest")
        .send()?
        .error_for_status()?
        .json()?;
    Ok(release_asset(
        &r,
        if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        },
    )?
    .unwrap_or_else(|| serde_json::json!({"available":null,"current":CURRENT})))
}
pub fn update_app(version: &str) -> Result<()> {
    let latest = check_app()?;
    ensure!(
        latest["portable"] == false && latest["available"] == version,
        "Проверьте доступную версию заново"
    );
    let name = latest["name"].as_str().context("Не найден файл")?;
    let url =
        format!("https://github.com/Darber155/vpnus_desktop/releases/download/v{version}/{name}");
    let size = latest["size"].as_u64().context("Нет размера установщика")?;
    let hash = latest["hash"].as_str().context("Нет SHA-256")?;
    install_verified(
        name,
        &url,
        size,
        hash,
        "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS",
    )
}
pub fn install_filter() -> Result<()> {
    ensure!(!crate::app_filter::installed(), "ProxiFyre уже установлен");
    let (arch, size, hash) = if cfg!(target_arch = "aarch64") {
        (
            "arm64",
            2912364,
            "643503b9356bef7139151e144df90b55360b4ae206363bc74039fae74e0969df",
        )
    } else {
        (
            "x64",
            3010984,
            "95e27f766e74686f3787760a3e668534f399dba19e3db8e1375aaa8a3ba99c7b",
        )
    };
    let name = format!("ProxiFyre-2.13.1-win-{arch}-setup.exe");
    let url = format!("https://github.com/wiresock/proxifyre/releases/download/v2.13.1/{name}");
    // Let the user review and approve the driver in the vendor's installer.
    install_verified(&name, &url, size, hash, "/norestart")
}
fn install_verified(name: &str, url: &str, size: u64, hash: &str, args: &str) -> Result<()> {
    use crate::platform::wide;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    ensure!(
        (1..=64 * 1024 * 1024).contains(&size),
        "Недопустимый размер установщика"
    );
    let data = download(&client(90)?, url, size)?;
    ensure!(
        data.starts_with(b"MZ")
            && size == data.len() as u64
            && hash.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&data))),
        "Ошибка проверки установщика. Повторите загрузку."
    );
    let dir = crate::platform::user_root().join("updates");
    fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    atomic(&path, &data)?;
    let mut file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)?;
    let mut digest = Sha256::new();
    ensure!(
        std::io::copy(&mut file, &mut digest)? == size
            && hash.eq_ignore_ascii_case(&format!("{:x}", digest.finalize())),
        "Загруженный файл изменён"
    );
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("runas").as_ptr(),
            wide(&path.to_string_lossy()).as_ptr(),
            wide(args).as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(rc as usize > 32, "Установка отменена или недоступна");
    Ok(())
}
#[test]
fn stable_assets_only() {
    use serde_json::json;
    let mut r = json!({"tag_name":"v2.2.0","draft":false,"prerelease":false,"assets":[{"name":"VpnUs-Setup-2.2.0-x64.exe","digest":format!("sha256:{}","0".repeat(64))}]});
    assert_eq!(
        release_asset(&r, "x64").unwrap().unwrap()["available"],
        "2.2.0"
    );
    assert!(release_asset(&r, "arm64").is_err());
    r["prerelease"] = json!(true);
    assert!(release_asset(&r, "x64").is_err());
    r["prerelease"] = json!(false);
    r["tag_name"] = json!("v1.1.4");
    assert!(release_asset(&r, "x64").unwrap().is_none());
    assert!(numbers("2.0.0-beta.1").is_none());
    assert!(numbers("2.10.0") > numbers("2.9.9"));
}
