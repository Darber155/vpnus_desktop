//! One-way import of settings only. Never run arbitrary legacy binaries or
//! forward raw outbound objects from an older profile to a privileged core.
use crate::{Db, Settings, atomic};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

fn limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut buffer)?;
    ensure!(buffer.len() as u64 <= max, "Файл слишком большой");
    Ok(buffer)
}

pub fn settings(legacy: &Path) -> Result<Settings> {
    let bytes = limited(&legacy.join("settings.json"), 4 * 1024 * 1024)?;
    let mut s: Settings =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
            .context("Не удалось прочитать профиль 1.x")?;
    s.tun_interface = "VpnUsRust".into();
    // Require a deliberate connection after replacing a system tunnel.
    s.auto_connect = false;
    s.selected_apps
        .retain(|a| Path::new(&a.path).is_absolute() && a.path.to_lowercase().ends_with(".exe"));
    s.validate()?;
    Ok(s)
}

// SHA-256 of the files inside the two official sing-box 1.14.2 archives.
// Unknown versions are downloaded afresh and validated by downloads::fetch_core.
#[cfg(target_arch = "aarch64")]
const HASHES: [&str; 2] = [
    "C3C2A8AD804E3189B314B12FA3AC111388CAD9DB165A2DC698E5DF8BE242DFF4",
    "A75A1B99A7E31802CF67EE14763E5CB9DB6A24AAF7062F86C49F2FC1C030FCF0",
];
#[cfg(not(target_arch = "aarch64"))]
const HASHES: [&str; 2] = [
    "7BBEF1DEA9189EE12799AE834EA4B4658355DA25C47A21AD8804904C0CCD9410",
    "3217C6260FBCA5F16072E0B79735742F40109A63BB0FF88FD6B96DD6B54A2928",
];

fn verified_core(legacy: &Path, state: &Path) -> Result<()> {
    let dest = state.join("core-1.14.2");
    for (name, hash) in ["sing-box.exe", "libcronet.dll"].into_iter().zip(HASHES) {
        let path = legacy.join("core").join(name);
        if name == "libcronet.dll" && !path.is_file() {
            continue;
        }
        let data = limited(&path, 150 * 1024 * 1024)?;
        ensure!(
            format!("{:X}", Sha256::digest(&data)) == hash,
            "Неизвестная версия ядра"
        );
        fs::create_dir_all(&dest)?;
        atomic(&dest.join(name), &data)?;
    }
    atomic(&state.join("core.version"), b"1.14.2")
}
pub fn import(legacy: &Path, state: &Path) -> Result<bool> {
    if state.join("profile.json").try_exists()? || !legacy.join("settings.json").try_exists()? {
        return Ok(false);
    }
    let db = Db {
        settings: settings(legacy)?,
        ..Db::default()
    };
    fs::create_dir_all(state)?;
    if !state.join("core.version").try_exists()? {
        let _ = verified_core(legacy, state);
    }
    db.save(state)?;
    Ok(true)
}
