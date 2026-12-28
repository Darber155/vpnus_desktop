use crate::Node;
use anyhow::{Context, Result, bail, ensure};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use percent_encoding::percent_decode_str;
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    time::Duration,
};

pub fn fetch(source: &str) -> Result<String> {
    let client = Client::builder()
        .user_agent("v2rayNG/1.8.5")
        .no_proxy()
        .cookie_store(true)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(25))
        .build()?;
    let mut url = url::Url::parse(source.trim()).context("Неверная ссылка подписки")?;
    for _ in 0..8 {
        ensure!(
            matches!(url.scheme(), "http" | "https"),
            "Поддерживаются только HTTP и HTTPS"
        );
        let r = client
            .get(url.clone())
            .send()
            .map_err(|e| e.without_url())
            .context("Подписка недоступна")?;
        if r.status().is_redirection() {
            if let Some(loc) = r.headers().get("location") {
                let next = url.join(loc.to_str()?)?;
                ensure!(
                    url.scheme() != "https" || next.scheme() == "https",
                    "Перенаправление с HTTPS на HTTP отклонено"
                );
                url = next;
            }
            continue;
        }
        ensure!(
            r.status().is_success(),
            "Подписка вернула HTTP {}",
            r.status().as_u16()
        );
        let mut body = String::new();
        r.take(8_388_609).read_to_string(&mut body)?;
        ensure!(body.len() <= 8_388_608, "Слишком большая подписка");
        return Ok(body);
    }
    bail!("Слишком много перенаправлений")
}
fn un64(s: &str) -> Option<String> {
    let s = s.split_whitespace().collect::<String>();
    [STANDARD, URL_SAFE, STANDARD_NO_PAD, URL_SAFE_NO_PAD]
        .iter()
        .find_map(|e| String::from_utf8(e.decode(&s).ok()?).ok())
}
fn dec(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn csv(s: &str) -> Value {
    json!(
        s.split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
    )
}
fn link(line: &str) -> Option<Node> {
    let (scheme, rest) = line.split_once("://")?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let mut name = dec(fragment);
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut q: HashMap<String, String> = query
        .split('&')
        .filter_map(|s| s.split_once('='))
        .map(|(k, v)| (dec(k), dec(v)))
        .collect();
    let kind = scheme.to_lowercase();
    let kind = match kind.as_str() {
        "ss" => "shadowsocks",
        "hy2" => "hysteria2",
        k => k,
    };
    let (server, port, cred) = if kind == "vmess" {
        let obj: Value = serde_json::from_str(&un64(address)?).ok()?;
        q.clear();
        for (k, v) in obj.as_object()? {
            if let Some(s) = v.as_str() {
                q.insert(k.clone(), s.into());
            } else if v.is_number() {
                q.insert(k.clone(), v.to_string());
            }
        }
        if let Some(n) = q.get("ps").filter(|s| !s.is_empty()) {
            name = dec(n)
        }
        q.remove("type");
        (
            q.get("add")?.clone(),
            q.get("port")?.parse::<u16>().ok()?,
            q.get("id")?.clone(),
        )
    } else {
        let mut body = address.trim_end_matches('/').to_owned();
        if kind == "shadowsocks" && !body.contains('@') {
            body = un64(address)?;
        }
        let (a, hp) = body.rsplit_once('@')?;
        let (host, port) = hp.rsplit_once(':')?;
        let a = dec(a);
        let a = if kind == "shadowsocks" && !a.contains(':') {
            un64(&a)?
        } else {
            a
        };
        (
            host.trim_matches(['[', ']']).to_string(),
            port.parse::<u16>().ok()?,
            a,
        )
    };
    if port == 0 || server.is_empty() || cred.is_empty() || server.contains(['\\', '/', ' ', '@']) {
        return None;
    }
    let get = |keys: &str| {
        keys.split('|')
            .find_map(|k| q.get(k).filter(|s| !s.is_empty()))
            .map(String::as_str)
            .unwrap_or("")
    };
    let mut out = json!({"type":kind,"server":server,"server_port":port});
    match kind {
        "vless" | "vmess" => {
            if !uuid(&cred) {
                return None;
            }
            out["uuid"] = json!(cred);
            if kind == "vmess" {
                out["alter_id"] = json!(get("aid").parse::<u32>().unwrap_or(0));
                out["security"] = json!(match get("scy|security") {
                    "" => "auto",
                    s => s,
                });
            } else {
                if !get("flow").is_empty() {
                    out["flow"] = json!(get("flow"));
                }
                if !get("packetEncoding|packet_encoding").is_empty() {
                    out["packet_encoding"] = json!(get("packetEncoding|packet_encoding"));
                }
            }
        }
        "shadowsocks" => {
            let (method, pw) = cred.split_once(':')?;
            if method.is_empty() || pw.is_empty() {
                return None;
            }
            out["method"] = json!(method);
            out["password"] = json!(pw);
            if !get("plugin").is_empty() {
                let mut parts = get("plugin").splitn(2, ';');
                let p = parts.next()?;
                if !matches!(p, "obfs-local" | "v2ray-plugin") {
                    return None;
                }
                out["plugin"] = json!(p);
                if let Some(opts) = parts.next() {
                    out["plugin_opts"] = json!(opts)
                }
            }
        }
        "tuic" => {
            let (id, pass) = cred.split_once(':').unwrap_or((&cred, ""));
            if !uuid(id) {
                return None;
            }
            out["uuid"] = json!(id);
            out["password"] = json!(pass);
            out["congestion_control"] = json!(match get("congestion_control") {
                "" => "cubic",
                s => s,
            });
            out["udp_relay_mode"] = json!(match get("udp_relay_mode") {
                "" => "native",
                s => s,
            });
        }
        "hysteria2" | "anytls" | "trojan" => {
            out["password"] = json!(cred);
            if kind == "hysteria2" && !get("obfs").is_empty() {
                out["obfs"] = json!({"type":get("obfs"),"password":get("obfs-password")})
            }
        }
        _ => return None,
    }
    if matches!(kind, "vless" | "vmess" | "trojan") {
        let host = get("host");
        let raw = get("path");
        let path = if raw.is_empty() { "/" } else { raw };
        let mut t = match get("type|net") {
            "" | "tcp" | "raw" => Value::Null,
            "ws" => {
                let mut t = json!({"type":"ws","path":path});
                if !host.is_empty() {
                    t["headers"] = json!({"Host":host});
                }
                t
            }
            "grpc" => json!({"type":"grpc","service_name":get("serviceName|service_name|path")}),
            "http" | "h2" => json!({"type":"http","path":path,"host":csv(host)}),
            "httpupgrade" => json!({"type":"httpupgrade","path":path,"host":host}),
            "quic" => json!({"type":"quic"}),
            _ => return None,
        };
        if host.is_empty()
            && let Some(o) = t.as_object_mut()
        {
            o.remove("host");
        }
        if !t.is_null() {
            out["transport"] = t;
        }
    }
    let sec = if kind == "vmess" {
        get("tls")
    } else {
        get("security")
    };
    if matches!(kind, "hysteria2" | "tuic" | "anytls" | "trojan")
        || matches!(sec, "tls" | "xtls" | "reality")
    {
        let mut tls = json!({"enabled":true,"server_name":match get("sni|peer|host"){""=>server.as_str(),s=>s}});
        if !get("alpn").is_empty() {
            tls["alpn"] = csv(get("alpn"))
        } else if kind == "tuic" {
            tls["alpn"] = json!(["h3"])
        }
        if matches!(get("allowInsecure|insecure|allow_insecure"), "1" | "true") {
            tls["insecure"] = json!(true);
        }
        let reality = sec == "reality" || !get("pbk").is_empty();
        if reality || !get("fp").is_empty() {
            tls["utls"] = json!({"enabled":true,"fingerprint":match get("fp"){""=>"chrome",v=>v}});
        }
        if reality {
            if get("pbk").is_empty() {
                return None;
            }
            tls["reality"] = json!({"enabled":true,"public_key":get("pbk"),"short_id":get("sid")});
        }
        out["tls"] = tls;
    }
    name = name.trim().to_owned();
    if name.is_empty() {
        name = format!("{server}:{port}")
    }
    Some(Node {
        name,
        server,
        protocol: kind.into(),
        server_port: port,
        tag: String::new(),
        outbound: out,
    })
}
pub fn parse(body: &str) -> Result<Vec<Node>> {
    let body = body.trim().trim_start_matches('\u{feff}');
    let content = if body.contains("://") {
        body.into()
    } else {
        un64(body).unwrap_or_default()
    };
    let mut nodes = Vec::new();
    let mut seen = HashSet::new();
    let mut tags = HashSet::new();
    for mut n in content
        .lines()
        .map(str::trim)
        .filter(|l| l.len() < 65536)
        .filter_map(link)
    {
        let identity = format!("{}|{}|{}|{}", n.protocol, n.server, n.server_port, n.name);
        let hash = format!("{:x}", Sha1::digest(identity.as_bytes()));
        if !seen.insert(identity) {
            continue;
        }
        let prefix = format!("n-{}", &hash[..8]);
        n.tag = prefix.clone();
        let mut i = 2;
        while !tags.insert(n.tag.clone()) {
            n.tag = format!("{prefix}-{i}");
            i += 1;
        }
        n.outbound["tag"] = json!(n.tag);
        nodes.push(n);
        ensure!(nodes.len() <= 4096, "В подписке больше 4096 серверов");
    }
    ensure!(
        !nodes.is_empty(),
        "В подписке нет поддерживаемых серверов. Проверьте ссылку или формат."
    );
    Ok(nodes)
}
