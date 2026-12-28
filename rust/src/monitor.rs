use crate::Node;
use anyhow::{Result, ensure};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, TcpStream, ToSocketAddrs},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Clone)]
pub struct Api {
    client: Client,
    endpoint: String,
    secret: String,
}
impl Api {
    pub fn new(port: u16, secret: &str) -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(6))
                .build()?,
            endpoint: format!("http://127.0.0.1:{port}"),
            secret: secret.into(),
        })
    }
    fn get(&self, route: &str) -> RequestBuilder {
        self.client
            .get(format!("{}/{}", self.endpoint, route))
            .bearer_auth(&self.secret)
    }
    pub fn ready(&self) -> bool {
        self.get("version")
            .timeout(Duration::from_millis(450))
            .send()
            .is_ok_and(|r| r.status().is_success())
    }
    pub fn select(&self, tag: &str) -> Result<()> {
        let response = self
            .client
            .put(format!("{}/proxies/proxy", self.endpoint))
            .bearer_auth(&self.secret)
            .json(&json!({"name":tag}))
            .send()?;
        ensure!(
            response.status().is_success(),
            "Ядро не приняло смену сервера"
        );
        Ok(())
    }
    pub fn delay(&self, tag: &str, url: &str) -> Option<u64> {
        let reply: Value = self
            .get(&format!("proxies/{tag}/delay"))
            .query(&[("url", url), ("timeout", "4200")])
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .ok()?;
        reply["delay"].as_u64().map(|n| n.max(1))
    }
    fn connections(&self) -> Option<Value> {
        self.get("connections")
            .timeout(Duration::from_secs(2))
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .ok()
    }
}

#[derive(Default)]
pub struct Stats {
    last: HashMap<String, (u64, u64)>,
    down: u64,
    up: u64,
    count: usize,
    rx: u64,
    tx: u64,
    history: VecDeque<Option<u64>>,
    samples: VecDeque<(u64, u64)>,
    generation: u64,
}
impl Stats {
    pub fn update(&mut self, conns: &Value, elapsed: f64) {
        let mut next = HashMap::new();
        let (mut d, mut u) = (0u64, 0u64);
        for c in conns["connections"].as_array().into_iter().flatten() {
            if !c["chains"].as_array().is_some_and(|chains| {
                chains.iter().any(|tag| {
                    tag.as_str()
                        .is_some_and(|s| s == "proxy" || s == "auto" || s.starts_with("n-"))
                })
            }) {
                continue;
            }
            let Some(id) = c["id"].as_str() else { continue };
            let (down, up) = (
                c["download"].as_u64().unwrap_or(0),
                c["upload"].as_u64().unwrap_or(0),
            );
            let before = self.last.get(id).copied().unwrap_or_default();
            d += down.saturating_sub(before.0);
            u += up.saturating_sub(before.1);
            next.insert(id.to_string(), (down, up));
        }
        self.count = next.len();
        self.last = next;
        self.down += d;
        self.up += u;
        self.rx = (d as f64 / elapsed.max(0.1)) as u64;
        self.tx = (u as f64 / elapsed.max(0.1)) as u64;
        self.samples.push_back((self.rx, self.tx));
        if self.samples.len() > 90 {
            self.samples.pop_front();
        }
    }
    // Only completed probes enter the denominator. A timer tick is not a probe.
    pub fn record(&mut self, generation: u64, delay: Option<u64>) {
        if self.generation != generation {
            return;
        }
        self.history.push_back(delay);
        if self.history.len() > 30 {
            self.history.pop_front();
        }
    }
    pub fn reset_target(&mut self) {
        self.generation += 1;
        self.history.clear();
    }
    pub fn snapshot(&self) -> Value {
        let n = self.history.len();
        let ok = self.history.iter().flatten().count();
        let loss = (n != 0).then(|| ((n - ok) as f64 * 100.0 / n as f64).round() as u64);
        let avg = (ok != 0).then(|| self.history.iter().flatten().sum::<u64>() / ok as u64);
        json!({"download":self.down,"upload":self.up,"rx":self.rx,"tx":self.tx,"active":self.count,"traffic":self.samples,"delays":self.history,"loss":loss,"avg":avg,"ping":self.history.back()})
    }
}

pub struct Monitor {
    pub api: Api,
    stop: Arc<AtomicBool>,
    data: Arc<Mutex<(Stats, String)>>,
    started: Instant,
}
impl Monitor {
    pub fn start(api: Api, tag: String, url: String) -> Self {
        let data = Arc::new(Mutex::new((Stats::default(), tag)));
        let stop = Arc::new(AtomicBool::new(false));
        let instance = Self {
            api: api.clone(),
            stop: stop.clone(),
            data: data.clone(),
            started: Instant::now(),
        };
        let read = data.clone();
        let closing = stop.clone();
        let client = api.clone();
        thread::spawn(move || {
            let mut last = Instant::now();
            while !closing.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(980));
                if closing.load(Ordering::Acquire) {
                    break;
                }
                if let Some(v) = client.connections() {
                    read.lock()
                        .unwrap()
                        .0
                        .update(&v, last.elapsed().as_secs_f64());
                    last = Instant::now();
                }
            }
        });
        thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                let (generation, tag) = {
                    let d = data.lock().unwrap();
                    (d.0.generation, d.1.clone())
                };
                let delay = api.delay(&tag, &url);
                if stop.load(Ordering::Acquire) {
                    break;
                }
                data.lock().unwrap().0.record(generation, delay);
                for _ in 0..50 {
                    thread::sleep(Duration::from_millis(100));
                    if stop.load(Ordering::Acquire)
                        || data.lock().unwrap().0.generation != generation
                    {
                        break;
                    }
                }
            }
        });
        instance
    }
    pub fn change(&self, tag: &str) -> Result<()> {
        self.api.select(tag)?;
        let mut d = self.data.lock().unwrap();
        d.0.reset_target();
        d.1 = tag.into();
        Ok(())
    }
    pub fn snapshot(&self) -> Value {
        let mut v = self.data.lock().unwrap().0.snapshot();
        v["seconds"] = json!(self.started.elapsed().as_secs());
        v
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
pub fn offline(node: &Node) -> Option<u64> {
    let timeout = Duration::from_secs(3);
    let start = Instant::now();
    let mut addresses = (node.server.as_str(), node.server_port)
        .to_socket_addrs()
        .ok()?;
    if matches!(node.protocol.as_str(), "hysteria2" | "tuic") {
        let ip = addresses.find_map(|a| match a.ip() {
            IpAddr::V4(v) => Some(v),
            _ => None,
        })?;
        use windows_sys::Win32::{
            Foundation::INVALID_HANDLE_VALUE, NetworkManagement::IpHelper::*,
        };
        unsafe {
            let handle = IcmpCreateFile();
            if handle == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut reply = [0u64; 64];
            let buf = b"VpnUs";
            let count = IcmpSendEcho(
                handle,
                u32::from_ne_bytes(ip.octets()),
                buf.as_ptr().cast(),
                buf.len() as u16,
                std::ptr::null(),
                reply.as_mut_ptr().cast(),
                512,
                3000,
            );
            IcmpCloseHandle(handle);
            if count == 0 {
                return None;
            }
            let info = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
            return (info.Status == 0).then_some((info.RoundTripTime as u64).max(1));
        }
    }
    for a in addresses.take(4) {
        if TcpStream::connect_timeout(&a, timeout.checked_sub(start.elapsed())?).is_ok() {
            return Some((start.elapsed().as_millis() as u64).max(1));
        }
    }
    None
}
