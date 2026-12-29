use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use vpnus::{
    config,
    monitor::{Api, Stats},
    subscription, *,
};
fn example() -> Db {
    let nodes = subscription::parse("trojan://demo@127.0.0.1:1#Test").unwrap();
    let mut db = Db {
        nodes,
        ..Db::default()
    };
    db.settings.url_test_url = "http://127.0.0.1:1/".into();
    db.settings.selected_apps = vec![App {
        name: "Note".into(),
        path: r"C:\Tools\Note.exe".into(),
    }];
    db
}
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "vpnus-test-{}-{:?}-{}",
            std::process::id(),
            thread::current().id(),
            now()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const MODES: [Mode; 5] = [
    Mode::Global,
    Mode::BypassRu,
    Mode::BypassBlocked,
    Mode::Selective,
    Mode::PerApp,
];
#[test]
fn no_dangling_rules() {
    let temp = Sandbox::new();
    let mut d = example();
    for mode in MODES {
        for split in [
            Split::OnlySelected,
            Split::AllExceptSelected,
            Split::AllThroughVpn,
        ] {
            d.settings.mode = mode;
            d.settings.app_split = split;
            d.settings.block_ads = true;
            let c = config::build(&d, &temp.0, "secret", false).unwrap();
            assert_eq!(c["route"]["rule_set"], json!([]));
            assert!(!c.to_string().contains("geosite-ads"));
            let filtered = mode == Mode::PerApp && split == Split::OnlySelected;
            assert_eq!(
                c["inbounds"][0]["type"],
                if filtered { "socks" } else { "tun" }
            );
            if mode == Mode::PerApp {
                assert_eq!(c["route"]["final"], "proxy");
            }
        }
    }
}
#[test]
fn games_have_one_owner() {
    let tmp = Sandbox::new();
    let mut d = example();
    let s = &mut d.settings;
    s.selective_rule_sets = vec!["category-games".into()];
    s.mode = Mode::Selective;
    fs::write(tmp.0.join("geosite-category-games.srs"), b"SRSxxxxx").unwrap();
    for bypass in [true, false] {
        d.settings.bypass_games = bypass;
        let c = config::build(&d, &tmp.0, "", false).unwrap();
        let matches = c["route"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["rule_set"].to_string().contains(config::GAMES))
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["outbound"], "proxy");
        assert!(!c.to_string().contains("27015"));
    }
}
#[test]
fn both_ports_and_log_are_part_of_the_diff() {
    let tmp = Sandbox::new();
    let mut d = example();
    let c = |db: &Db| config::build(db, &tmp.0, "key", false).unwrap();
    let a = c(&d);
    d.settings.clash_api_port = 9100;
    assert_ne!(a, c(&d));
    assert_eq!(
        c(&d)["experimental"]["clash_api"]["external_controller"],
        "127.0.0.1:9100"
    );
    let b = c(&d);
    d.settings.local_proxy_port = 2150;
    assert_ne!(b, c(&d));
    assert_eq!(c(&d)["inbounds"][1]["listen_port"], 2150);
    d.settings.log_level = "debug".into();
    assert_eq!(c(&d)["log"]["level"], "debug");
    d.settings.local_proxy_port = 9100;
    assert!(d.settings.validate().is_err());
}
#[test]
fn loss_tracks_attempts_only() {
    let mut s = Stats::default();
    assert!(s.snapshot()["loss"].is_null());
    s.record(0, Some(48));
    for _ in 0..10 {
        assert_eq!(s.snapshot()["loss"], 0);
    }
    s.record(0, None);
    assert_eq!(s.snapshot()["loss"], 50);
    s.reset_target();
    s.record(0, None);
    assert!(s.snapshot()["loss"].is_null());
}
#[test]
fn traffic_deltas_exclude_direct() {
    let mut s = Stats::default();
    let v = json!({"connections":[{"id":"a","download":400,"upload":121,"chains":["n-12","proxy"]},{"id":"b","download":9000,"chains":["direct"]}]});
    s.update(&v, 1.0);
    s.update(&v, 1.0);
    assert_eq!(s.snapshot()["download"], 400);
    assert_eq!(s.snapshot()["rx"], 0);
}
#[test]
fn subscription_formats() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let id = "00000000-0000-4000-8000-000000000001";
    let vm = STANDARD.encode(
        json!({"add":"example.org","port":443,"id":id,"net":"ws","tls":"tls","path":"/ws"})
            .to_string(),
    );
    let ss = STANDARD.encode("aes-128-gcm:pass@example.org:443");
    let text = format!(
        "vless://{id}@example.org:443?security=tls&type=grpc&serviceName=m\nvmess://{vm}\nss://{ss}\nanytls://pass@[::1]:443\nhy2://p@example.org:443\ntuic://{id}:pw@example.org:443\ntrojan://demo@127.0.0.1:1#Test\ntrojan://demo@127.0.0.1:1#Test\nvless://bad@localhost:443"
    );
    let n = subscription::parse(&STANDARD.encode(text)).unwrap();
    assert_eq!(n.len(), 7);
    assert_eq!(n[0].outbound["transport"]["type"], "grpc");
    assert_eq!(n[3].server, "::1");
    assert_eq!(n[4].protocol, "hysteria2");
    assert_eq!(n[1].outbound["tls"]["enabled"], true);
    assert!(subscription::parse("bad").is_err());
}
#[test]
fn cookie_redirect_without_location() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let t = thread::spawn(move || {
        for i in 0..2 {
            let (mut conn, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = conn.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
            if i == 0 {
                conn.write_all(b"HTTP/1.1 307 Temporary Redirect\r\nSet-Cookie: id=a; Path=/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            } else {
                assert!(req.contains("cookie: id=a"));
                conn.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nyes",
                )
                .unwrap();
            }
        }
    });
    assert_eq!(
        subscription::fetch(&format!("http://{addr}/test")).unwrap(),
        "yes"
    );
    t.join().unwrap();
}
fn port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
#[test]
#[ignore = "set VPNUS_SINGBOX and VPNUS_RULESETS to local test fixtures"]
fn real_core() {
    let core = std::env::var("VPNUS_SINGBOX").unwrap();
    let root = Sandbox::new();
    let mut d = example();
    let fixtures = PathBuf::from(std::env::var("VPNUS_RULESETS").unwrap());
    for mode in MODES {
        for ads in [false, true] {
            d.settings.mode = mode;
            d.settings.block_ads = ads;
            verify(&core, &root.0, &d);
        }
    }
    fs::copy(
        fixtures.join("geosite-category-games.srs"),
        root.0.join("geosite-ads.srs"),
    )
    .unwrap();
    fs::copy(
        fixtures.join("geosite-category-games.srs"),
        root.0.join("geosite-category-games.srs"),
    )
    .unwrap();
    d.settings.selective_rule_sets = vec!["category-games".into()];
    for mode in MODES {
        d.settings.mode = mode;
        verify(&core, &root.0, &d);
    }
}
fn verify(core: &str, root: &std::path::Path, original: &Db) {
    let mut d = original.clone();
    d.settings.clash_api_port = port();
    d.settings.local_proxy_port = port();
    let file = root.join("example.json");
    for proxy in [false, true] {
        let mut c = config::build(&d, root, "test-secret", false).unwrap();
        // Keep every real route and DNS rule during startup. Replace only the
        // privileged TUN listener so the host routing table is never modified.
        if proxy && c["inbounds"][0]["type"] == "tun" {
            c["inbounds"][0] =
                json!({"type":"mixed","tag":"tun-in","listen":"127.0.0.1","listen_port":port()});
        }
        fs::write(&file, c.to_string()).unwrap();
        let mut cmd = silent(core);
        cmd.current_dir(root)
            .env("ENABLE_DEPRECATED_TUN_STACK", "true")
            .arg(if proxy { "run" } else { "check" })
            .arg("-c")
            .arg(&file)
            .arg("-D")
            .arg(root);
        if !proxy {
            let o = cmd.output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            continue;
        }
        assert!(
            c["inbounds"]
                .as_array()
                .unwrap()
                .iter()
                .all(|i| (i["type"] == "mixed" || i["type"] == "socks")
                    && i["listen"] == "127.0.0.1")
        );
        let mut child = cmd.stderr(std::process::Stdio::piped()).spawn().unwrap();
        let _job = platform::protect(&child).unwrap();
        let api = Api::new(d.settings.clash_api_port, "test-secret").unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut ready = false;
        while child.try_wait().unwrap().is_none() && Instant::now() < deadline {
            if api.ready() {
                ready = true;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
        let o = child.wait_with_output().unwrap();
        assert!(
            ready,
            "{:?} {} {}",
            d.settings.mode,
            d.settings.block_ads,
            String::from_utf8_lossy(&o.stderr)
        );
    }
}
use serde_json::json;
#[test]
#[ignore = "uses an isolated local sing-box on loopback only"]
fn live_settings_rollback() {
    let tmp = Sandbox::new();
    let root = &tmp.0;
    let core = std::env::var("VPNUS_SINGBOX").unwrap();
    let dir = root.join("core-1.14.2");
    fs::create_dir(&dir).unwrap();
    fs::copy(core, dir.join("sing-box.exe")).unwrap();
    fs::write(root.join("core.version"), b"1.14.2").unwrap();
    let mut db = example();
    db.settings.mode = Mode::Global;
    db.settings.bypass_games = false;
    db.settings.clash_api_port = port();
    db.settings.local_proxy_port = port();
    db.save(root).unwrap();
    let mut e = engine::Engine::open(root.clone(), false, true).unwrap();
    let state = e.execute(&json!({"cmd":"connect"})).unwrap();
    assert_eq!(state["status"]["running"], true);
    let is_open = |p: u16| std::net::TcpStream::connect(("127.0.0.1", p)).is_ok();
    let mut next = db.settings.clone();
    next.clash_api_port = port();
    next.local_proxy_port = port();
    next.log_level = "info".into();
    e.execute(&json!({"cmd":"save","settings":next})).unwrap();
    assert!(is_open(next.local_proxy_port));
    assert!(is_open(next.clash_api_port));
    assert!(!is_open(db.settings.local_proxy_port));
    assert!(!is_open(db.settings.clash_api_port));
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut invalid = next.clone();
    invalid.clash_api_port = occupied.local_addr().unwrap().port();
    assert!(
        e.execute(&json!({"cmd":"save","settings":invalid}))
            .is_err()
    );
    assert_eq!(Db::load(root).unwrap().settings, next);
    assert!(is_open(next.local_proxy_port));
    assert!(is_open(next.clash_api_port));
    let state = e.execute(&json!({"cmd":"disconnect"})).unwrap();
    assert_eq!(state["status"]["running"], false);
    assert!(!is_open(next.clash_api_port));
    assert!(!is_open(next.local_proxy_port));
    assert!(!root.join("current.json").exists());
}
#[test]
fn ipc_framing_is_bounded() {
    let mut buf = vec![];
    let v = json!({"cmd":"status","text":"Тест"});
    ipc::send(&mut buf, &v).unwrap();
    assert_eq!(ipc::read(&buf[..]).unwrap(), v);
    assert!(ipc::read(&buf[..5]).is_err());
    assert!(ipc::read(&[255u8; 4][..]).is_err());
}
#[test]
fn bad_subscription_keeps_good_profile() {
    let tmp = Sandbox::new();
    let d = example();
    d.save(&tmp.0).unwrap();
    let mut engine = engine::Engine::open(tmp.0.clone(), false, true).unwrap();
    assert!(
        engine
            .execute(&json!({"cmd":"refresh","body":"# unsupported"}))
            .is_err()
    );
    assert_eq!(Db::load(&tmp.0).unwrap().view(), d.view());
    assert!(
        !engine
            .execute(&json!({"cmd":"state"}))
            .unwrap()
            .to_string()
            .contains("demo")
    );
}
#[test]
#[ignore = "uses the GitHub release API, downloads the official core into a temporary directory"]
fn official_download_and_local_start() {
    let dir = Sandbox::new();
    let app = engine::shared(dir.0.clone(), false, true).unwrap();
    let state = engine::dispatch(&app, &json!({"cmd":"core"})).unwrap();
    let version = state["status"]["version"].as_str().unwrap();
    assert_eq!(state["status"]["core"], true);
    assert!(
        engine::dispatch(&app, &json!({"cmd":"coreProgress"}))
            .unwrap()
            .is_null()
    );
    let path = dir.0.join(format!("core-{version}/sing-box.exe"));
    assert!(path.is_file());
    println!("Downloaded and verified sing-box {version}");
    let mut db = example();
    db.settings.mode = Mode::Global;
    db.settings.block_ads = true;
    db.settings.bypass_games = false;
    let changed = downloads::rules(&db.settings, &dir.0, false).unwrap();
    assert_eq!(changed, 1, "Could not load ad rules");
    verify(path.to_str().unwrap(), &dir.0, &db);
}
#[test]
#[ignore = "uses the local core and a loopback-only HTTP fixture"]
fn proxy_transfers_bytes() {
    let tmp = Sandbox::new();
    let root = &tmp.0;
    let core = std::env::var("VPNUS_SINGBOX").unwrap();
    let dir = root.join("core-1.14.2");
    fs::create_dir(&dir).unwrap();
    fs::copy(core, dir.join("sing-box.exe")).unwrap();
    fs::write(root.join("core.version"), b"1.14.2").unwrap();
    let mut db = example();
    db.settings.clash_api_port = port();
    db.settings.local_proxy_port = port();
    db.settings.selected_node = db.nodes[0].tag.clone();
    db.nodes[0].outbound = json!({"type":"direct","tag":db.nodes[0].tag});
    db.save(root).unwrap();
    let mut e = engine::Engine::open(root.clone(), false, true).unwrap();
    e.execute(&json!({"cmd":"connect"})).unwrap();
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = target.local_addr().unwrap();
    let response = thread::spawn(move || {
        let (mut client, _) = target.accept().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut buf = [0; 4096];
        let len = client.read(&mut buf).unwrap();
        assert!(String::from_utf8_lossy(&buf[..len]).contains("/vpnus-test"));
        client
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nvpnus-ok")
            .unwrap();
    });
    let client = reqwest::blocking::Client::builder()
        .proxy(
            reqwest::Proxy::all(format!("http://127.0.0.1:{}", db.settings.local_proxy_port))
                .unwrap(),
        )
        .timeout(Duration::from_secs(6))
        .build()
        .unwrap();
    let body = client
        .get(format!("http://{address}/vpnus-test"))
        .send()
        .unwrap()
        .text()
        .unwrap();
    assert_eq!(body, "vpnus-ok");
    response.join().unwrap();
    e.execute(&json!({"cmd":"disconnect"})).unwrap();
}
#[test]
#[ignore = "requires VPNUS_SINGBOX, uses loopback only"]
fn selected_socks_udp() {
    use std::net::{Ipv4Addr, TcpStream, UdpSocket};
    let root = Sandbox::new();
    let mut db = example();
    db.settings.mode = Mode::PerApp;
    db.settings.local_proxy_port = 0;
    db.settings.clash_api_port = port();
    db.nodes[0].outbound = json!({"type":"direct","tag":db.nodes[0].tag});
    let mut config = config::build(&db, &root.0, "fixture", false).unwrap();
    let filter = app_filter::rules(&db.settings, "fixture").unwrap();
    let credentials = &filter["proxies"][0];
    let local = port();
    assert_eq!(config["inbounds"].as_array().unwrap().len(), 1);
    assert_eq!(config["inbounds"][0]["type"], "socks");
    assert_eq!(config["inbounds"][0]["listen"], "127.0.0.1");
    config["inbounds"][0]["listen_port"] = json!(local);
    let file = root.0.join("socks.json");
    fs::write(&file, config.to_string()).unwrap();
    let mut child = silent(std::env::var("VPNUS_SINGBOX").unwrap())
        .args(["run", "-c"])
        .arg(file)
        .current_dir(&root.0)
        .spawn()
        .unwrap();
    let _job = platform::protect(&child).unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut control = loop {
        if let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, local)) {
            break stream;
        }
        assert!(Instant::now() < deadline && child.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(70));
    };
    let timeout = Some(Duration::from_secs(3));
    control.set_read_timeout(timeout).unwrap();
    control.write_all(&[5, 2, 0, 2]).unwrap();
    let mut reply = [0; 2];
    control.read_exact(&mut reply).unwrap();
    assert_eq!(reply, [5, 2]);
    let mut auth = vec![1];
    for key in ["username", "password"] {
        let text = credentials[key].as_str().unwrap().as_bytes();
        auth.push(text.len() as u8);
        auth.extend_from_slice(text);
    }
    control.write_all(&auth).unwrap();
    control.read_exact(&mut reply).unwrap();
    assert_eq!(reply, [1, 0]);
    control.write_all(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
    let mut relay = [0; 10];
    control.read_exact(&mut relay).unwrap();
    assert_eq!(&relay[..4], &[5, 0, 0, 1]);
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
    client.set_read_timeout(timeout).unwrap();
    echo.set_read_timeout(timeout).unwrap();
    let mut datagram = vec![0, 0, 0, 1, 127, 0, 0, 1];
    datagram.extend_from_slice(&echo.local_addr().unwrap().port().to_be_bytes());
    datagram.extend_from_slice(b"vpnus-local-test");
    client
        .send_to(
            &datagram,
            (
                Ipv4Addr::LOCALHOST,
                u16::from_be_bytes([relay[8], relay[9]]),
            ),
        )
        .unwrap();
    let mut packet = [0; 512];
    let (n, from) = echo.recv_from(&mut packet).unwrap();
    assert_eq!(&packet[..n], b"vpnus-local-test");
    echo.send_to(&packet[..n], from).unwrap();
    let n = client.recv(&mut packet).unwrap();
    assert_eq!(&packet[..n], &datagram);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn legacy_profile_round_trips_without_reusing_old_outbounds() {
    let settings: Settings = serde_json::from_value(json!({
       "mode":"perApp","appSplit":"onlySelected","tunStack":"mixed","selectedNode":"auto",
       "subscriptionUrl":"https://demo.invalid/list","subscriptionUpdatedAt":"2026-03-05",
       "selectedApps":[{"name":"App","path":r"C:\Apps\Example (1)\App.exe"}]
    }))
    .unwrap();
    settings.validate().unwrap();
    let mut d = example();
    d.settings = settings;
    let tmp = Sandbox::new();
    let c = config::build(&d, &tmp.0, "key", false).unwrap();
    assert_eq!(c["inbounds"][0]["type"], "socks");
    let filter = app_filter::rules(&d.settings, "key").unwrap();
    assert_eq!(
        filter["proxies"][0]["appNames"],
        json!([r"C*:\Apps\Example (1)\App.exe"])
    );
    assert!(!d.view().to_string().contains("password"));
    d.settings.app_split = Split::AllExceptSelected;
    let c = config::build(&d, &tmp.0, "key", false).unwrap();
    let routes = c["route"]["rules"].as_array().unwrap();
    let rule = routes
        .iter()
        .find(|r| r.get("process_path_regex").is_some())
        .unwrap();
    assert_eq!(
        rule["process_path_regex"],
        json!([r"(?i)^C:\\Apps\\Example \(1\)\\App\.exe$"])
    );
    assert_eq!(rule["outbound"], "direct");
    assert_eq!(c["route"]["final"], "proxy");
    assert!(!d.view().to_string().contains("password"));
}
#[test]
fn partial_rule_cache_is_safe() {
    let tmp = Sandbox::new();
    let mut d = example();
    d.settings.mode = Mode::PerApp;
    d.settings.block_ads = true;
    let ads = tmp.0.join("geosite-ads.srs");
    fs::write(&ads, b"<!doctype html>").unwrap();
    assert!(
        !config::build(&d, &tmp.0, "test", false)
            .unwrap()
            .to_string()
            .contains("geosite-ads")
    );
    fs::write(&ads, b"SRS\x01\x78\xda").unwrap();
    let c = config::build(&d, &tmp.0, "test", false).unwrap();
    for group in ["dns", "route"] {
        assert!(
            c[group]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["action"] == "reject" && r["rule_set"] == json!(["geosite-ads"]))
        );
    }
}
