use serde_json::json;
use vpnus::{App, Db, Mode, Settings, Split, app_filter, config, subscription};

fn profile() -> Db {
    Db {
        nodes: subscription::parse("trojan://demo@127.0.0.1:1#Test").unwrap(),
        settings: Settings {
            mode: Mode::PerApp,
            app_split: Split::OnlySelected,
            selected_apps: vec![App {
                name: "Steam".into(),
                path: r"C:\Игры\Steam.exe".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn no_default_routes_or_dns_takeover() {
    for local in [0, 2081, 2082] {
        let mut d = profile();
        d.settings.local_proxy_port = local;
        d.settings.clash_api_port = 2083;
        d.settings.custom_proxy_domains = vec!["example.org".into()];
        d.settings.custom_proxy_cidrs = vec!["0.0.0.0/0".into()];
        let c = config::build(&d, &std::env::temp_dir(), "secret", false).unwrap();
        assert_eq!(c["route"]["find_process"], false);
        assert_eq!(c["route"]["auto_detect_interface"], false);
        assert_eq!(c["route"]["final"], "proxy");
        for key in [
            "auto_route",
            "tun-in",
            "hijack-dns",
            "process_path_regex",
            "process_name",
            "refilter-domains",
        ] {
            assert!(!c.to_string().contains(key), "{key}");
        }
        let listeners = c["inbounds"].as_array().unwrap();
        assert!(
            listeners
                .iter()
                .all(|l| l["listen"] == "127.0.0.1" && l["type"] != "tun")
        );
        let socket = &listeners[0];
        let port = socket["listen_port"].as_u64().unwrap() as u16;
        assert_ne!(port, local);
        assert_ne!(port, d.settings.clash_api_port);
        let filter = app_filter::rules(&d.settings, "secret").unwrap();
        assert_eq!(filter["dns"]["mode"], "Direct");
        let p = &filter["proxies"][0];
        assert_eq!(p["appNames"], json!([r"C*:\Игры\Steam.exe"]));
        assert_eq!(p["includeChildren"], false);
        assert_eq!(p["supportedProtocols"], json!(["TCP", "UDP"]));
        assert_eq!(p["supportedAddressFamilies"], json!(["IPv4", "IPv6"]));
        assert_eq!(p["socks5ProxyEndpoint"], format!("127.0.0.1:{port}"));
        assert_eq!(p["password"], socket["users"][0]["password"]);
        assert_eq!(p["username"], socket["users"][0]["username"]);
        assert_ne!(p["password"], "secret");
        assert_ne!(
            p["password"],
            app_filter::rules(&d.settings, "other").unwrap()["proxies"][0]["password"]
        );
    }
}

#[test]
fn no_wildcards_or_implicit_catchall() {
    let mut d = profile();
    for invalid in [
        r"C:\Games\*.exe",
        r"C:\A?.exe",
        r"C:\Games\..\other.exe",
        r"C:\foo.exe:bar.exe",
        "",
        r"\\host\share\file.exe",
    ] {
        d.settings.selected_apps[0].path = invalid.into();
        assert!(app_filter::rules(&d.settings, "key").is_err());
    }
    d.settings.selected_apps.clear();
    assert!(app_filter::rules(&d.settings, "key").is_err());
    let c = config::build(&d, &std::env::temp_dir(), "key", false).unwrap();
    assert!(
        c["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["type"] != "tun")
    );
}
#[test]
fn explicit_proxy_stays_independent() {
    let d = profile();
    let c = config::build(&d, &std::env::temp_dir(), "key", true).unwrap();
    assert!(!app_filter::enabled(&d.settings, true));
    assert_eq!(c["inbounds"].as_array().unwrap().len(), 1);
    assert_eq!(c["inbounds"][0]["type"], "mixed");
    assert_eq!(c["route"]["final"], "proxy");
}

#[test]
#[ignore = "only on disposable hosted Windows upgrade fixtures"]
fn installed_filter() {
    use std::{env, thread, time::Duration};
    use vpnus::ipc::request;
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(
        env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    assert_eq!(env::var("VPNUS_TEST_FILTER").as_deref(), Ok("1"));
    let initial = request(&json!({"cmd":"state"})).unwrap();
    assert_eq!(initial["status"]["running"], false);
    assert_eq!(initial["profile"]["nodes"][0]["name"], "Upgrade");
    assert_eq!(initial["profile"]["nodes"][0]["server"], "127.0.0.1");
    let mut s = initial["profile"]["settings"].clone();
    s["mode"] = json!("perApp");
    s["appSplit"] = json!("onlySelected");
    s["selectedApps"] = json!([{"name":"Fixture","path":env::current_exe().unwrap()}]);
    s["urlTestUrl"] = json!("http://127.0.0.1:1/");
    request(&json!({"cmd":"save","settings":s})).unwrap();
    let preview = request(&json!({"cmd":"preview"})).unwrap();
    assert!(
        preview["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["type"] != "tun")
    );
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = request(&json!({"cmd":"disconnect"}));
        }
    }
    let _stop = Cleanup;
    request(&json!({"cmd":"connect"})).unwrap();
    thread::sleep(Duration::from_secs(2));
    let active = request(&json!({"cmd":"status"})).unwrap();
    assert_eq!(active["appFilter"], true, "{active}");
    assert_eq!(active["noTun"], true);
    s["selectedApps"] = json!([]);
    let empty = request(&json!({"cmd":"save","settings":s})).unwrap();
    assert_eq!(empty["status"]["appFilter"], false);
    assert_eq!(empty["status"]["running"], true);
    assert_eq!(empty["status"]["noTun"], true);
}
