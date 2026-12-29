pub mod app_filter;
pub mod config;
pub mod downloads;
pub mod engine;
pub mod ipc;
pub mod migration;
pub mod monitor;
pub mod platform;
pub mod subscription;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn silent(path: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(path);
    c.creation_flags(0x08000000);
    c
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let temp = path.with_extension("new");
    let mut f = fs::File::create(&temp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(temp, path).context("Не удалось сохранить файл")?;
    Ok(())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    PerApp,
    BypassBlocked,
    Selective,
    BypassRu,
    #[default]
    Global,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Split {
    #[default]
    OnlySelected,
    AllExceptSelected,
    AllThroughVpn,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct App {
    pub path: String,
    pub name: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub subscription_url: String,
    pub subscription_update_hours: u32,
    pub subscription_auto_update: bool,
    pub mode: Mode,
    pub app_split: Split,
    pub selected_node: String,
    pub selected_apps: Vec<App>,
    pub bypass_games: bool,
    pub block_ads: bool,
    pub selective_rule_sets: Vec<String>,
    pub dns_direct: String,
    pub dns_proxy: String,
    pub dns_strategy: String,
    pub tun_stack: String,
    pub tun_interface: String,
    pub tun_mtu: u32,
    pub clash_api_port: u16,
    pub local_proxy_port: u16,
    pub log_level: String,
    pub url_test_url: String,
    pub url_test_interval: String,
    pub custom_direct_domains: Vec<String>,
    pub custom_proxy_domains: Vec<String>,
    pub custom_direct_cidrs: Vec<String>,
    pub custom_proxy_cidrs: Vec<String>,
    pub auto_connect: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            subscription_url: String::new(),
            subscription_update_hours: 24,
            subscription_auto_update: true,
            mode: Mode::BypassRu,
            app_split: Split::OnlySelected,
            selected_node: "auto".into(),
            selected_apps: vec![],
            bypass_games: true,
            block_ads: false,
            selective_rule_sets: vec![
                "youtube".into(),
                "telegram".into(),
                "discord".into(),
                "openai".into(),
            ],
            dns_direct: "77.88.8.8".into(),
            dns_proxy: "1.1.1.1".into(),
            dns_strategy: "ipv4_only".into(),
            tun_stack: "mixed".into(),
            tun_interface: "VpnUsRust".into(),
            tun_mtu: 1500,
            clash_api_port: 9090,
            local_proxy_port: 2081,
            log_level: "warn".into(),
            url_test_url: "https://cp.cloudflare.com/generate_204".into(),
            url_test_interval: "3m".into(),
            custom_direct_domains: vec![],
            custom_proxy_domains: vec![],
            custom_direct_cidrs: vec![],
            custom_proxy_cidrs: vec![],
            auto_connect: false,
        }
    }
}
pub const RESOURCES: &[&str] = &[
    "youtube",
    "google",
    "instagram",
    "facebook",
    "twitter",
    "tiktok",
    "telegram",
    "discord",
    "openai",
    "netflix",
    "spotify",
    "twitch",
    "reddit",
    "github",
    "microsoft",
    "apple",
    "steam",
    "category-games",
];
impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.clash_api_port >= 1024
                && (self.local_proxy_port == 0 || self.local_proxy_port >= 1024)
                && self.local_proxy_port != self.clash_api_port,
            "Укажите разные порты от 1024 до 65535. Ноль отключает локальный прокси."
        );
        ensure!(
            (1280..=9000).contains(&self.tun_mtu),
            "Допустимый MTU для IPv6 — от 1280 до 9000"
        );
        ensure!(
            matches!(self.tun_stack.as_str(), "system" | "mixed" | "gvisor")
                && !self.tun_interface.is_empty()
                && self.tun_interface.len() <= 64,
            "Проверьте параметры TUN"
        );
        ensure!(
            matches!(
                self.log_level.as_str(),
                "trace" | "debug" | "info" | "warn" | "error" | "fatal"
            ),
            "Неизвестный уровень журнала"
        );
        ensure!(
            matches!(
                self.dns_strategy.as_str(),
                "prefer_ipv4" | "prefer_ipv6" | "ipv4_only" | "ipv6_only"
            ),
            "Неизвестный режим DNS"
        );
        for dns in [&self.dns_direct, &self.dns_proxy] {
            ensure!(
                dns.parse::<std::net::IpAddr>().is_ok(),
                "Укажите IP-адрес DNS"
            );
        }
        ensure!(
            (1..=720).contains(&self.subscription_update_hours),
            "Интервал подписки от 1 до 720 ч"
        );
        ensure!(
            self.selective_rule_sets
                .iter()
                .all(|s| RESOURCES.contains(&s.as_str())),
            "Неизвестный набор правил"
        );
        ensure!(
            self.selected_apps
                .iter()
                .all(|app| app.path.to_lowercase().ends_with(".exe")
                    && Path::new(&app.path).is_absolute()),
            "Выберите полный путь к .exe"
        );
        ensure!(
            self.url_test_interval.len() <= 12
                && self.url_test_interval.ends_with(['s', 'm', 'h'])
                && self.url_test_interval[..self.url_test_interval.len() - 1]
                    .parse::<u32>()
                    .is_ok_and(|v| v > 0),
            "Проверьте интервал теста"
        );
        for url in std::iter::once(&self.url_test_url)
            .chain((!self.subscription_url.is_empty()).then_some(&self.subscription_url))
        {
            ensure!(
                url::Url::parse(url)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some()),
                "Укажите корректный URL подписки или проверки"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Db {
    pub settings: Settings,
    pub nodes: Vec<Node>,
    pub updated: u64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub name: String,
    pub tag: String,
    #[serde(rename = "type")]
    pub protocol: String,
    pub server: String,
    pub server_port: u16,
    pub outbound: Value,
}
impl Node {
    pub fn summary(&self) -> Value {
        json!({"tag":self.tag,"name":self.name,"type":self.protocol,"server":self.server,"serverPort":self.server_port})
    }
}
impl Db {
    pub fn load(root: &Path) -> Result<Self> {
        let p = root.join("profile.json");
        if !p.try_exists()? {
            return Ok(Self::default());
        }
        let db: Db = serde_json::from_slice(&fs::read(p)?)
            .context("Профиль повреждён. Исходный файл сохранён.")?;
        db.settings.validate()?;
        Ok(db)
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        atomic(
            &root.join("profile.json"),
            &serde_json::to_vec_pretty(&self)?,
        )
    }
    pub fn view(&self) -> Value {
        json!({"settings":self.settings,"nodes":self.nodes.iter().map(Node::summary).collect::<Vec<_>>(),"updated":self.updated})
    }
}
