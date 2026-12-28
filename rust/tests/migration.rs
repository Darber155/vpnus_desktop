use std::{fs, path::PathBuf};
use vpnus::{Db, Mode, migration};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "vpnus-import-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("settings.json"),r#"{"subscriptionUrl":"https://demo.invalid/list","autoConnect":true,"mode":"perApp","appSplit":"onlySelected","tunMtu":9000,"selectedApps":[{"name":"Demo","path":"C:\\Programs\\Demo.exe"}]}"#).unwrap();
        fs::write(
            path.join("nodes.json"),
            r#"[{"outbound":{"type":"direct"}}]"#,
        )
        .unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn import_once_with_untrusted_core() {
    let dir = Fixture::new();
    let target = dir.0.join("state");
    let core = dir.0.join("core");
    fs::create_dir(&core).unwrap();
    fs::write(core.join("sing-box.exe"), b"MZdemo").unwrap();
    assert!(migration::import(&dir.0, &target).unwrap());
    assert!(!target.join("core.version").exists());
    let db = Db::load(&target).unwrap();
    assert!(!db.settings.auto_connect);
    assert_eq!(db.settings.mode, Mode::PerApp);
    assert_eq!(db.settings.selected_apps.len(), 1);
    assert_eq!(db.settings.subscription_url, "https://demo.invalid/list");
    assert!(db.nodes.is_empty());
    assert_eq!(db.settings.tun_mtu, 9000);
    fs::write(dir.0.join("settings.json"), "{}").unwrap();
    assert!(!migration::import(&dir.0, &target).unwrap());
    assert_eq!(db.settings, Db::load(&target).unwrap().settings);
}
#[test]
#[ignore = "uses official sing-box 1.14.2 fixture"]
fn import_verified_core() {
    let dir = Fixture::new();
    let target = dir.0.join("state");
    let core = dir.0.join("core");
    fs::create_dir(&core).unwrap();
    let exe = PathBuf::from(std::env::var_os("VPNUS_SINGBOX").unwrap());
    fs::copy(&exe, core.join("sing-box.exe")).unwrap();
    let dll = exe.with_file_name("libcronet.dll");
    if dll.is_file() {
        fs::copy(dll, core.join("libcronet.dll")).unwrap();
    }
    assert!(migration::import(&dir.0, &target).unwrap());
    assert_eq!(
        fs::read_to_string(target.join("core.version")).unwrap(),
        "1.14.2"
    );
    assert!(target.join("core-1.14.2/sing-box.exe").is_file());
}
