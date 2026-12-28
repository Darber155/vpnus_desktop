use crate::{Db, Mode, Settings, Split};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};

pub const GAMES: &str = "geosite-category-games";
pub const ADS: &str = "geosite-ads";
pub fn games_direct(s: &Settings) -> bool {
    s.bypass_games
        && !(s.mode == Mode::Selective
            && s.selective_rule_sets.iter().any(|r| r == "category-games"))
}
pub fn catalog(s: &Settings) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let mut site = |tag: &str, name: &str| {
        files.insert(tag.into(),format!("https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-{name}.srs"));
    };
    if games_direct(s) {
        site(GAMES, "category-games")
    }
    if s.block_ads {
        site(ADS, "category-ads-all")
    }
    if s.mode == Mode::Selective {
        for name in &s.selective_rule_sets {
            if crate::RESOURCES.contains(&name.as_str()) {
                site(&format!("geosite-{name}"), name);
            }
        }
    }
    if s.mode == Mode::BypassRu {
        site("geosite-ru", "category-ru");
        files.insert(
            "geoip-ru".into(),
            "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-ru.srs".into(),
        );
    }
    if s.mode == Mode::BypassBlocked
        || (s.mode == Mode::PerApp && s.app_split == Split::OnlySelected)
    {
        const BASE: &str = "https://github.com/1andrevich/Re-filter-lists/releases/latest/download";
        files.insert(
            "refilter-domains".into(),
            format!("{BASE}/ruleset-domain-refilter_domains.srs"),
        );
        if s.mode == Mode::BypassBlocked {
            files.insert(
                "refilter-ips".into(),
                format!("{BASE}/ruleset-ip-refilter_ipsum.srs"),
            );
        }
    }
    files
}
pub fn cached(path: &Path) -> bool {
    let mut head = [0; 5];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head.starts_with(b"SRS")
}
pub fn missing(s: &Settings, root: &Path) -> Vec<String> {
    catalog(s)
        .into_keys()
        .filter(|tag| !cached(&root.join(format!("{tag}.srs"))))
        .collect()
}
fn re(s: &str) -> String {
    let mut pat = String::from("(?i)^");
    for c in s.chars() {
        if r"\.+*?()[]{}^$|".contains(c) {
            pat.push('\\')
        }
        pat.push(c)
    }
    pat.push('$');
    pat
}
pub fn build(db: &Db, root: &Path, secret: &str, proxy_only: bool) -> Result<Value> {
    let s = &db.settings;
    s.validate()?;
    ensure!(
        !db.nodes.is_empty(),
        "Добавьте подписку в разделе «Серверы»"
    );
    let tags: Vec<_> = db.nodes.iter().map(|n| n.tag.as_str()).collect();
    ensure!(
        s.selected_node == "auto" || tags.contains(&s.selected_node.as_str()),
        "Сервер отсутствует в подписке"
    );
    let mut out = vec![
        json!({"tag":"proxy","type":"selector","outbounds":std::iter::once("auto").chain(tags.iter().copied()).collect::<Vec<_>>(),"default":s.selected_node,"interrupt_exist_connections":true}),
        json!({"tag":"auto","type":"urltest","outbounds":tags,"url":s.url_test_url,"interval":s.url_test_interval,"tolerance":50,"idle_timeout":"30m","interrupt_exist_connections":true}),
    ];
    out.extend(db.nodes.iter().map(|n| n.outbound.clone()));
    out.push(json!({"type":"direct","tag":"direct"}));
    let mut inputs = vec![];
    let mut rules = vec![
        json!({"action":"sniff"}),
        json!({"port":53,"action":"hijack-dns"}),
    ];
    if !proxy_only {
        inputs.push(json!({"type":"tun","tag":"tun-in","interface_name":s.tun_interface,"address":["172.19.0.1/30","fdfe:dcba:9876::1/126"],"mtu":s.tun_mtu,"auto_route":true,"strict_route":false,"stack":s.tun_stack,
      "route_exclude_address":["10.0.0.0/8","172.16.0.0/12","192.168.0.0/16","169.254.0.0/16","127.0.0.0/8","::1/128","fc00::/7","fe80::/10"]}));
    }
    if s.local_proxy_port > 0 {
        inputs.push(json!({"type":"mixed","tag":"local-in","listen":"127.0.0.1","listen_port":s.local_proxy_port}));
        if !proxy_only {
            rules.push(json!({"inbound":["local-in"],"action":"route","outbound":"proxy"}));
        }
    }
    ensure!(
        !inputs.is_empty(),
        "Для локального режима укажите порт прокси"
    );
    rules.push(json!({"ip_is_private":true,"action":"route","outbound":"direct"}));
    rules.push(json!({"process_name":["VpnUsRust.exe","VpnUsRustService.exe","sing-box.exe","VpnUs.exe","VpnUs.Service.exe","TiWorker.exe","TrustedInstaller.exe","MoUsoCoreWorker.exe","UsoClient.exe","wusa.exe","SetupHost.exe","WaaSMedic.exe","WindowsUpdateBox.exe"],"action":"route","outbound":"direct"}));
    let mut used = BTreeSet::new();
    let mut sets = vec![];
    for tag in catalog(s).into_keys() {
        let path = root.join(format!("{tag}.srs"));
        if cached(&path) {
            sets.push(json!({"type":"local","tag":tag,"format":"binary","path":path}));
            used.insert(tag);
        }
    }
    let mut dns = vec![];
    if !s.custom_direct_domains.is_empty() {
        rules.push(
            json!({"domain_suffix":s.custom_direct_domains,"action":"route","outbound":"direct"}),
        );
        dns.push(json!({"domain_suffix":s.custom_direct_domains,"server":"dns-direct"}));
    }
    if !s.custom_direct_cidrs.is_empty() {
        rules.push(json!({"ip_cidr":s.custom_direct_cidrs,"action":"route","outbound":"direct"}))
    }
    if used.contains(ADS) {
        rules.push(json!({"rule_set":[ADS],"action":"reject"}));
        dns.push(json!({"rule_set":[ADS],"action":"reject"}));
    }
    if games_direct(s) {
        if used.contains(GAMES) {
            rules.push(json!({"rule_set":[GAMES],"action":"route","outbound":"direct"}));
            dns.push(json!({"rule_set":[GAMES],"server":"dns-direct"}));
        }
        rules.push(json!({"port":[27015,27036,3074,3544,4500],"port_range":["27000:27100","3478:3480","9295:9304","5000:5500"],"action":"route","outbound":"direct"}));
    }
    if !s.custom_proxy_domains.is_empty() {
        rules.push(
            json!({"domain_suffix":s.custom_proxy_domains,"action":"route","outbound":"proxy"}),
        );
        dns.push(json!({"domain_suffix":s.custom_proxy_domains,"server":"dns-proxy"}));
    }
    if !s.custom_proxy_cidrs.is_empty() {
        rules.push(json!({"ip_cidr":s.custom_proxy_cidrs,"action":"route","outbound":"proxy"}))
    }
    let mut final_route = "proxy";
    match s.mode {
        Mode::PerApp => {
            if s.app_split != Split::AllThroughVpn {
                let target = if s.app_split == Split::OnlySelected {
                    final_route = "direct";
                    "proxy"
                } else {
                    "direct"
                };
                let paths: Vec<_> = s
                    .selected_apps
                    .iter()
                    .map(|a| re(&a.path.replace('/', "\\")))
                    .collect();
                if !paths.is_empty() {
                    rules.push(
                        json!({"process_path_regex":paths,"action":"route","outbound":target}),
                    );
                    dns.push(json!({"process_path_regex":paths,"server":format!("dns-{target}")}));
                }
                if target == "proxy" && used.contains("refilter-domains") {
                    dns.push(json!({"rule_set":["refilter-domains"],"server":"dns-proxy"}));
                }
            }
        }
        Mode::Global => {}
        mode => {
            let target = if mode == Mode::BypassRu {
                "direct"
            } else {
                final_route = "direct";
                "proxy"
            };
            let list: Vec<_> = match mode {
                Mode::BypassRu => vec!["geosite-ru".to_owned(), "geoip-ru".to_owned()],
                Mode::BypassBlocked => {
                    vec!["refilter-domains".to_owned(), "refilter-ips".to_owned()]
                }
                _ => s
                    .selective_rule_sets
                    .iter()
                    .map(|n| format!("geosite-{n}"))
                    .collect(),
            }
            .into_iter()
            .filter(|t| used.contains(t))
            .collect();
            if !list.is_empty() {
                rules.push(json!({"rule_set":list,"action":"route","outbound":target}));
                let domains: Vec<_> = list
                    .iter()
                    .filter(|s| !matches!(s.as_str(), "refilter-ips" | "geoip-ru"))
                    .collect();
                if !domains.is_empty() {
                    dns.push(json!({"rule_set":domains,"server":format!("dns-{target}")}));
                }
            }
        }
    }
    if proxy_only {
        // An explicit HTTP/SOCKS proxy cannot identify the originating Windows process.
        // Forward all requests accepted on its single local listener.
        final_route = "proxy";
        rules = vec![json!({"inbound":["local-in"],"action":"route","outbound":"proxy"})];
        dns.clear();
        sets.clear();
    }
    Ok(json!({
       "log":{"level":s.log_level,"timestamp":true},
       "inbounds":inputs,"outbounds":out,
       "route":{"auto_detect_interface":true,"find_process":true,"default_domain_resolver":"dns-direct","rules":rules,"rule_set":sets,"final":final_route},
       "dns":{"servers":[{"type":"udp","tag":"dns-direct","server":s.dns_direct},{"type":"udp","tag":"dns-proxy","server":s.dns_proxy,"detour":"proxy"}],"rules":dns,"final":format!("dns-{final_route}"),"strategy":s.dns_strategy},
       "experimental":{"clash_api":{"external_controller":format!("127.0.0.1:{}",s.clash_api_port),"secret":secret,"default_mode":"rule"}}
    }))
}
