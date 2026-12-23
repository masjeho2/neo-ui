//! Parsing & modifikasi config JSON gaya sing-box (format yang dibaca
//! `onering-server`).
//!
//! Panel tidak menyimpan config: setiap request baca dari core, ubah dengan
//! `serde_json::Value` (field yang tidak dikenal tetap utuh), lalu tulis balik.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Ringkasan inbound untuk tabel UI.
#[derive(Debug, Clone, Serialize)]
pub struct InboundInfo {
    pub index: usize,
    pub tag: String,
    pub kind: String,
    pub listen: String,
    pub port: u16,
    pub transport: String,
    pub path: Option<String>,
    pub service_name: Option<String>,
    pub user_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserInfo {
    pub inbound_tag: String,
    pub name: String,
    pub credential: String,
    pub credential_type: String,
}

/// Ringkasan outbound untuk tabel UI.
#[derive(Debug, Clone, Serialize)]
pub struct OutboundInfo {
    pub index: usize,
    pub tag: String,
    pub kind: String,
    pub server: Option<String>,
    pub server_port: Option<u64>,
}

/// Tipe outbound yang didukung UI.
pub const OUTBOUND_TYPES: &[&str] = &["direct", "block", "http", "socks", "dns", "shadowsocks", "vmess", "vless", "trojan", "hysteria2", "tuic", "wireguard", "urltest"];

pub fn list_outbounds(cfg: &Value) -> Vec<OutboundInfo> {
    let Some(arr) = cfg.get("outbounds").and_then(|x| x.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .enumerate()
        .map(|(index, ob)| OutboundInfo {
            index,
            tag: str_field(ob, "tag"),
            kind: str_field(ob, "type"),
            server: ob.get("server").and_then(|v| v.as_str()).map(str::to_string),
            server_port: ob.get("server_port").and_then(|v| v.as_u64()),
        })
        .collect()
}

/// Muat config, kembalikan array inbounds (error kalau bukan JSON/objek).
pub fn parse_config(text: &str) -> anyhow::Result<Value> {
    let v: Value = serde_json::from_str(text).context("config bukan JSON valid")?;
    if !v.is_object() {
        anyhow::bail!("config harus objek JSON");
    }
    if v.get("inbounds").and_then(|x| x.as_array()).is_none() {
        anyhow::bail!("config tidak punya array 'inbounds'");
    }
    Ok(v)
}

pub fn list_inbounds(cfg: &Value) -> Vec<InboundInfo> {
    let Some(arr) = cfg.get("inbounds").and_then(|x| x.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .enumerate()
        .map(|(index, inb)| {
            let transport_obj = inb.get("transport");
            let transport = transport_obj
                .and_then(|t| t.get("type"))
                .and_then(|t| t.as_str())
                .unwrap_or("tcp")
                .to_string();
            InboundInfo {
                index,
                tag: str_field(inb, "tag"),
                kind: str_field(inb, "type"),
                listen: str_field(inb, "listen"),
                port: inb.get("listen_port").and_then(|v| v.as_u64()).unwrap_or(0) as u16,
                transport,
                path: transport_obj
                    .and_then(|t| t.get("path"))
                    .and_then(|t| t.as_str())
                    .map(str::to_string),
                service_name: transport_obj
                    .and_then(|t| t.get("service_name"))
                    .and_then(|t| t.as_str())
                    .map(str::to_string),
                user_count: inb
                    .get("users")
                    .and_then(|u| u.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0),
            }
        })
        .collect()
}

pub fn list_users(cfg: &Value) -> Vec<UserInfo> {
    let mut out = Vec::new();
    let Some(arr) = cfg.get("inbounds").and_then(|x| x.as_array()) else {
        return out;
    };
    for inb in arr {
        let tag = str_field(inb, "tag");
        let kind = str_field(inb, "type");
        let Some(users) = inb.get("users").and_then(|u| u.as_array()) else {
            continue;
        };
        for u in users {
            let (cred, ctype) = if let Some(pw) = u.get("password").and_then(|v| v.as_str()) {
                (pw.to_string(), "password".to_string())
            } else {
                (
                    u.get("uuid").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    "uuid".to_string(),
                )
            };
            let name = u.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            // User tanpa name tidak bisa dihitung per-user oleh core; tetap
            // tampilkan dengan penanda agar admin tahu.
            let name = if name.is_empty() { format!("(tanpa-nama-{tag}-{kind})") } else { name };
            out.push(UserInfo {
                inbound_tag: tag.clone(),
                name,
                credential: cred,
                credential_type: ctype,
            });
        }
    }
    out
}

/// Body untuk membuat/mengubah inbound dari UI.
#[derive(Debug, Deserialize)]
pub struct InboundInput {
    pub tag: String,
    pub kind: String,
    pub listen: Option<String>,
    pub port: u16,
    pub transport: Option<String>,
    pub path: Option<String>,
    pub service_name: Option<String>,
    pub early_data: Option<bool>,
}

/// Tambah inbound baru ke config. Tag unik wajib.
pub fn add_inbound(cfg: &mut Value, input: &InboundInput) -> anyhow::Result<usize> {
    if input.tag.trim().is_empty() {
        anyhow::bail!("tag wajib diisi");
    }
    if input.tag.contains('/') {
        // Tag dipakai sebagai path param saat delete; '/' membuat route tidak
        // cocok sehingga inbound tidak bisa dihapus dari UI.
        anyhow::bail!("tag tidak boleh mengandung '/'");
    }
    if input.port == 0 {
        anyhow::bail!("port wajib 1..65535");
    }
    if !matches!(input.kind.as_str(), "vmess" | "vless" | "trojan") {
        anyhow::bail!("protokol harus vmess/vless/trojan");
    }
    let arr = cfg
        .get_mut("inbounds")
        .and_then(|x| x.as_array_mut())
        .context("'inbounds' bukan array")?;
    if arr
        .iter()
        .any(|i| i.get("tag").and_then(|t| t.as_str()) == Some(input.tag.as_str()))
    {
        anyhow::bail!("tag '{}' sudah dipakai", input.tag);
    }
    if arr.iter().any(|i| i.get("listen_port").and_then(|v| v.as_u64()) == Some(input.port as u64)) {
        anyhow::bail!("port {} sudah dipakai inbound lain", input.port);
    }
    let transport = input.transport.as_deref().unwrap_or("ws");
    let mut inb = json!({
        "type": input.kind,
        "tag": input.tag,
        "listen": input.listen.as_deref().unwrap_or("0.0.0.0"),
        "listen_port": input.port,
        "users": []
    });
    match transport {
        "grpc" => {
            let svc = input
                .service_name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("{}-grpc", input.tag));
            inb["transport"] = json!({"type": "grpc", "service_name": svc});
        }
        _ => {
            let path = input
                .path
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("/{}", input.tag));
            inb["transport"] = json!({"type": "ws", "path": path});
        }
    }
    arr.push(inb);
    Ok(arr.len() - 1)
}

/// Hapus inbound berdasarkan tag.
pub fn remove_inbound(cfg: &mut Value, tag: &str) -> anyhow::Result<()> {
    let arr = cfg
        .get_mut("inbounds")
        .and_then(|x| x.as_array_mut())
        .context("'inbounds' bukan array")?;
    let before = arr.len();
    arr.retain(|i| i.get("tag").and_then(|t| t.as_str()) != Some(tag));
    if arr.len() == before {
        anyhow::bail!("inbound '{tag}' tidak ditemukan");
    }
    Ok(())
}

/// Body untuk membuat/mengubah outbound dari UI.
#[derive(Debug, Deserialize)]
pub struct OutboundInput {
    pub tag: String,
    pub kind: String,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub server_port: Option<u16>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
}

/// Tambah outbound ke config. Tag unik wajib. Config core yang tidak
/// mendukung outbound tetap menyimpan field ini (JSON valid, tidak merusak).
pub fn add_outbound(cfg: &mut Value, input: &OutboundInput) -> anyhow::Result<()> {
    if input.tag.trim().is_empty() {
        anyhow::bail!("tag wajib diisi");
    }
    if input.tag.contains('/') {
        anyhow::bail!("tag tidak boleh mengandung '/'");
    }
    if !OUTBOUND_TYPES.contains(&input.kind.as_str()) {
        anyhow::bail!("tipe outbound tidak didukung: {}", input.kind);
    }
    // Pastikan array 'outbounds' ada.
    if !cfg.get("outbounds").map(|o| o.is_array()).unwrap_or(false) {
        cfg["outbounds"] = json!([]);
    }
    let arr = cfg.get_mut("outbounds").and_then(|x| x.as_array_mut()).unwrap();
    if arr
        .iter()
        .any(|i| i.get("tag").and_then(|t| t.as_str()) == Some(input.tag.as_str()))
    {
        anyhow::bail!("tag '{}' sudah dipakai", input.tag);
    }
    let mut ob = json!({"type": input.kind, "tag": input.tag});
    let remote = matches!(
        input.kind.as_str(),
        "http" | "socks" | "shadowsocks" | "vmess" | "vless" | "trojan" | "hysteria2" | "tuic"
    );
    if remote {
        let server = input.server.clone().filter(|s| !s.trim().is_empty());
        let port = input.server_port.filter(|p| *p > 0);
        if server.is_none() || port.is_none() {
            anyhow::bail!("outbound '{}' butuh server & server_port", input.kind);
        }
        ob["server"] = json!(server.unwrap());
        ob["server_port"] = json!(port.unwrap());
        match input.kind.as_str() {
            "shadowsocks" => {
                let method = input
                    .method
                    .clone()
                    .filter(|m| !m.trim().is_empty())
                    .unwrap_or_else(|| "2022-blake3-aes-128-gcm".into());
                ob["method"] = json!(method);
                let pw = input.password.clone().filter(|p| !p.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("shadowsocks butuh password"))?;
                ob["password"] = json!(pw);
            }
            "vmess" | "vless" => {
                let id = input.uuid.clone().filter(|u| !u.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("{} butuh uuid", input.kind))?;
                ob["uuid"] = json!(id);
            }
            "trojan" | "hysteria2" => {
                let pw = input.password.clone().filter(|p| !p.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("{} butuh password", input.kind))?;
                ob["password"] = json!(pw);
            }
            "tuic" => {
                let id = input.uuid.clone().filter(|u| !u.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("tuic butuh uuid"))?;
                ob["uuid"] = json!(id);
                if let Some(pw) = input.password.clone().filter(|p| !p.is_empty()) {
                    ob["password"] = json!(pw);
                }
            }
            _ => {}
        }
    }
    arr.push(ob);
    Ok(())
}

/// Hapus outbound berdasarkan tag.
pub fn remove_outbound(cfg: &mut Value, tag: &str) -> anyhow::Result<()> {
    let arr = cfg
        .get_mut("outbounds")
        .and_then(|x| x.as_array_mut())
        .context("'outbounds' bukan array")?;
    let before = arr.len();
    arr.retain(|i| i.get("tag").and_then(|t| t.as_str()) != Some(tag));
    if arr.len() == before {
        anyhow::bail!("outbound '{tag}' tidak ditemukan");
    }
    Ok(())
}

/// Tambah user ke inbound. UUID/password dibuat kalau tidak diberikan.
/// Nama user wajib unik per server (dipakai sebagai kunci counter stats).
pub fn add_user(
    cfg: &mut Value,
    inbound_tag: &str,
    name: &str,
    uuid: Option<&str>,
    password: Option<&str>,
) -> anyhow::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        anyhow::bail!("nama user wajib diisi");
    }
    // Nama dipakai di nama stat `user>>>NAME>>>traffic>>>uplink`; '>>>' akan
    // memecah parsing traffic di UI dan bot.
    if name.contains(">>>") {
        anyhow::bail!("nama user tidak boleh mengandung '>>>'");
    }
    // Nama duplikat di inbound mana pun akan menggabungkan counter stats.
    if list_users(cfg).iter().any(|u| u.name == name) {
        anyhow::bail!("nama user '{name}' sudah ada di server ini");
    }
    let arr = cfg
        .get_mut("inbounds")
        .and_then(|x| x.as_array_mut())
        .context("'inbounds' bukan array")?;
    let Some(inb) = arr
        .iter_mut()
        .find(|i| i.get("tag").and_then(|t| t.as_str()) == Some(inbound_tag))
    else {
        anyhow::bail!("inbound '{inbound_tag}' tidak ditemukan");
    };
    let kind = str_field(inb, "type");
    let entry = match kind.as_str() {
        "trojan" => {
            let pw = password.map(str::to_string).unwrap_or_else(random_token);
            json!({"name": name, "password": pw})
        }
        "vmess" | "vless" => {
            let id = uuid.map(str::to_string).unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            json!({"name": name, "uuid": id})
        }
        other => anyhow::bail!("protokol '{other}' belum didukung"),
    };
    if !inb.get("users").map(|u| u.is_array()).unwrap_or(false) {
        inb["users"] = json!([]);
    }
    inb["users"].as_array_mut().unwrap().push(entry);
    Ok(())
}

/// Hapus user berdasarkan nama.
pub fn remove_user(cfg: &mut Value, name: &str) -> anyhow::Result<()> {
    let arr = cfg
        .get_mut("inbounds")
        .and_then(|x| x.as_array_mut())
        .context("'inbounds' bukan array")?;
    let mut found = false;
    for inb in arr.iter_mut() {
        if let Some(users) = inb.get_mut("users").and_then(|u| u.as_array_mut()) {
            let before = users.len();
            users.retain(|u| u.get("name").and_then(|n| n.as_str()) != Some(name));
            if users.len() != before {
                found = true;
            }
        }
    }
    if !found {
        anyhow::bail!("user '{name}' tidak ditemukan");
    }
    Ok(())
}

/// Tag semua inbound, untuk validasi `v2ray_api.stats.inbounds` saat inbound
/// ditambah/dihapus. Blok experimental.v2ray_api.stats dibuat kalau belum ada,
/// supaya config baru tetap mencatat traffic.
pub fn sync_stats_inbounds(cfg: &mut Value) {
    let tags: Vec<Value> = list_inbounds(cfg).iter().map(|i| json!(i.tag)).collect();
    if !cfg.get("experimental").map(|e| e.is_object()).unwrap_or(false) {
        cfg["experimental"] = json!({});
    }
    let exp = cfg.get_mut("experimental").unwrap();
    if !exp.get("v2ray_api").map(|v| v.is_object()).unwrap_or(false) {
        exp["v2ray_api"] = json!({});
    }
    let api = exp.get_mut("v2ray_api").unwrap();
    if api.get("listen").and_then(|l| l.as_str()).unwrap_or("").is_empty() {
        api["listen"] = json!("127.0.0.1:8080");
    }
    if !api.get("stats").map(|s| s.is_object()).unwrap_or(false) {
        api["stats"] = json!({});
    }
    let stats = api.get_mut("stats").unwrap();
    stats["enabled"] = json!(true);
    stats["inbounds"] = json!(tags);
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn random_token() -> String {
    use rand::RngCore;
    let mut b = [0u8; 16];
    rand::rng().fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Value {
        parse_config(
            r#"{"inbounds":[
                {"type":"vless","tag":"vless-in","listen":"0.0.0.0","listen_port":10002,
                 "users":[{"name":"budi","uuid":"11111111-1111-1111-1111-111111111111"}],
                 "transport":{"type":"ws","path":"/vless-ws"}},
                {"type":"trojan","tag":"trojan-in","listen_port":10003,"users":[],
                 "transport":{"type":"grpc","service_name":"trojan-grpc"}}
            ],"experimental":{"v2ray_api":{"listen":"127.0.0.1:8080","stats":{"enabled":true,"inbounds":[]}}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn lists_inbounds_and_users() {
        let c = cfg();
        let inb = list_inbounds(&c);
        assert_eq!(inb.len(), 2);
        assert_eq!(inb[0].transport, "ws");
        assert_eq!(inb[1].service_name.as_deref(), Some("trojan-grpc"));
        assert_eq!(inb[0].user_count, 1);
        let users = list_users(&c);
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].name, "budi");
        assert_eq!(users[0].credential_type, "uuid");
    }

    #[test]
    fn add_inbound_and_user() {
        let mut c = cfg();
        let input = InboundInput {
            tag: "vmess-in".into(),
            kind: "vmess".into(),
            listen: None,
            port: 10001,
            transport: Some("ws".into()),
            path: Some("/vmess".into()),
            service_name: None,
            early_data: None,
        };
        add_inbound(&mut c, &input).unwrap();
        assert!(add_inbound(&mut c, &input).is_err(), "tag duplikat harus ditolak");
        add_user(&mut c, "vmess-in", "siti", None, None).unwrap();
        assert!(add_user(&mut c, "vmess-in", "siti", None, None).is_err());
        let u = list_users(&c);
        assert_eq!(u.len(), 2);
        sync_stats_inbounds(&mut c);
        assert_eq!(c["experimental"]["v2ray_api"]["stats"]["inbounds"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn remove_inbound_and_user() {
        let mut c = cfg();
        remove_user(&mut c, "budi").unwrap();
        assert!(list_users(&c).is_empty());
        remove_inbound(&mut c, "trojan-in").unwrap();
        assert_eq!(list_inbounds(&c).len(), 1);
        assert!(remove_inbound(&mut c, "nope").is_err());
    }

    #[test]
    fn unknown_fields_preserved() {
        let mut c = cfg();
        c["log"] = json!({"output": "/var/log/x.log"});
        let text = c.to_string();
        assert!(text.contains("/var/log/x.log"));
        assert!(text.contains("experimental"));
    }

    #[test]
    fn stats_block_created_when_missing() {
        let mut c = parse_config(r#"{"inbounds":[{"type":"vless","tag":"a","listen_port":1,"users":[]}]}"#).unwrap();
        sync_stats_inbounds(&mut c);
        let s = &c["experimental"]["v2ray_api"]["stats"];
        assert_eq!(s["enabled"], json!(true));
        assert_eq!(s["inbounds"], json!(["a"]));
        assert_eq!(c["experimental"]["v2ray_api"]["listen"], json!("127.0.0.1:8080"));
    }

    #[test]
    fn tag_with_slash_rejected() {
        let mut c = cfg();
        let input = InboundInput {
            tag: "a/b".into(),
            kind: "vless".into(),
            listen: None,
            port: 12345,
            transport: Some("ws".into()),
            path: None,
            service_name: None,
            early_data: None,
        };
        assert!(add_inbound(&mut c, &input).is_err());
    }

    #[test]
    fn user_with_separator_rejected() {
        let mut c = cfg();
        assert!(add_user(&mut c, "vless-in", "a>>>b", None, None).is_err());
        assert!(add_user(&mut c, "vless-in", "siti", None, None).is_ok());
    }

    #[test]
    fn outbound_add_remove() {
        let mut c = cfg();
        // direct tanpa server
        let direct = OutboundInput {
            tag: "direct".into(),
            kind: "direct".into(),
            server: None, server_port: None,
            password: None, uuid: None, method: None,
        };
        add_outbound(&mut c, &direct).unwrap();
        // proxy butuh server+port+password
        let bad = OutboundInput {
            tag: "hys2".into(),
            kind: "hysteria2".into(),
            server: None, server_port: None,
            password: None, uuid: None, method: None,
        };
        assert!(add_outbound(&mut c, &bad).is_err());
        let hys = OutboundInput {
            tag: "hys2".into(),
            kind: "hysteria2".into(),
            server: Some("sg.example.com".into()),
            server_port: Some(443),
            password: Some("pw123".into()),
            uuid: None, method: None,
        };
        add_outbound(&mut c, &hys).unwrap();
        let obs = list_outbounds(&c);
        assert_eq!(obs.len(), 2);
        assert_eq!(obs[1].tag, "hys2");
        assert_eq!(obs[1].server.as_deref(), Some("sg.example.com"));
        assert_eq!(obs[1].server_port, Some(443));
        // duplikat tag
        let dup = OutboundInput {
            tag: "direct".into(),
            kind: "block".into(),
            server: None, server_port: None,
            password: None, uuid: None, method: None,
        };
        assert!(add_outbound(&mut c, &dup).is_err());
        // tipe tak dikenal
        let weird = OutboundInput {
            tag: "x".into(),
            kind: "smtp".into(),
            server: None, server_port: None,
            password: None, uuid: None, method: None,
        };
        assert!(add_outbound(&mut c, &weird).is_err());
        // hapus
        remove_outbound(&mut c, "hys2").unwrap();
        assert_eq!(list_outbounds(&c).len(), 1);
        assert!(remove_outbound(&mut c, "nope").is_err());
    }

    #[test]
    fn outbound_tag_slash_rejected() {
        let mut c = cfg();
        let input = OutboundInput {
            tag: "a/b".into(),
            kind: "direct".into(),
            server: None, server_port: None,
            password: None, uuid: None, method: None,
        };
        assert!(add_outbound(&mut c, &input).is_err());
    }
}
