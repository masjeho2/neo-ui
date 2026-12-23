//! API mode klien VPN lokal: status, connect, disconnect, impor profil.

use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use std::sync::Arc;

use crate::client::{self, ClientManager, Profile};
use crate::error::{bad, internal, ApiResult};
use crate::state::AppState;

/// GET /api/client/status -> status koneksi + statistik TUN.
pub async fn status(State(st): State<AppState>) -> ApiResult<Value> {
    Ok(Json(client::status_json(&st.client)))
}

/// Ambil target reconnect (profil tersimpan) dari DB.
pub(crate) async fn load_desired_target(db: &sqlx::SqlitePool) -> Option<(Profile, Option<i64>)> {
    let pid: Option<String> = crate::db::get_setting(db, crate::state::KEY_VPN_PROFILE_ID).await;
    let pid: i64 = pid.as_deref().and_then(|s| s.trim().parse().ok())?;
    let row: Option<crate::routes::profiles::ProfileRow> = sqlx::query_as(
        "SELECT id, name, proto, secret, address, port, sni, ws_host, path,
                allow_insecure, tls, proxy, security, game_mode, created_at, updated_at
         FROM profiles WHERE id = ?",
    )
    .bind(pid)
    .fetch_optional(db)
    .await
    .ok()?;
    let row = row?;
    let p = row.to_profile();
    Some((p, Some(row.id)))
}

/// Simpan status VPN "diinginkan" (ON/OFF) + profil target ke settings DB.
/// Inilah yang membuat VPN otomatis ON lagi setelah reboot / neo-ui start.
pub(crate) async fn persist_desired(
    db: &sqlx::SqlitePool,
    on: bool,
    profile_id: Option<i64>,
) -> anyhow::Result<()> {
    crate::db::set_setting(db, crate::state::KEY_VPN_DESIRED, if on { "1" } else { "0" }).await?;
    if on {
        if let Some(id) = profile_id {
            crate::db::set_setting(db, crate::state::KEY_VPN_PROFILE_ID, &id.to_string()).await?;
        }
    }
    Ok(())
}


/// GET /api/client/connections -> daftar koneksi aktif core (ala YACD).
pub async fn connections(State(_st): State<AppState>) -> ApiResult<Value> {
    Ok(Json(onering_rs::socks5::connections_json()))
}

/// POST /api/client/connect {profile} -> sambungkan TUN + core.
pub async fn connect(
    State(st): State<AppState>,
    Json(body): Json<Value>,
) -> ApiResult<Value> {
    let prof: Profile = body
        .get("profile")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| bad(format!("profil tidak valid: {e}")))?
        .ok_or_else(|| bad("'profile' wajib"))?;
    let profile_id = body.get("profile_id").and_then(|v| v.as_i64());
    let mgr: Arc<ClientManager> = st.client.clone();
    // Operasi blocking (spawn tun2socks) di thread blocking agar worker axum
    // tidak tertahan.
    let prof2 = prof.clone();
    let mgr2 = mgr.clone();
    let res = tokio::task::spawn_blocking(move || {
        if !mgr2.try_acquire() {
            return Err(anyhow::anyhow!("operasi VPN lain sedang berjalan"));
        }
        let r = mgr2.connect_locked(prof2.clone());
        if r.is_ok() {
            mgr2.set_desired(true);
            mgr2.mark_desired(prof2, profile_id);
        }
        mgr2.release_busy();
        r
    })
    .await
    .map_err(|e| internal(e.into()))?;
    if let Err(e) = res {
        return Err(bad(format!("{e:#}")));
    }
    let _ = persist_desired(&st.db, true, profile_id).await;
    Ok(Json(json!({ "success": true, "status": client::status_json(&st.client) })))
}

/// POST /api/client/disconnect -> putuskan VPN lokal, pulihkan rute.
pub async fn disconnect(State(st): State<AppState>) -> ApiResult<Value> {
    let mgr: Arc<ClientManager> = st.client.clone();
    let mgr2 = mgr.clone();
    let res = tokio::task::spawn_blocking(move || {
        if !mgr2.try_acquire() {
            return Err(anyhow::anyhow!("operasi VPN lain sedang berjalan"));
        }
        mgr2.clear_desired();
        let r = mgr2.disconnect_locked();
        mgr2.release_busy();
        r
    })
    .await
    .map_err(|e| internal(e.into()))?;
    res.map_err(|e| bad(format!("{e:#}")))?;
    let _ = persist_desired(&st.db, false, None).await;
    Ok(Json(json!({ "success": true, "status": client::status_json(&st.client) })))
}

/// GET/POST /api/client/auto-reconnect {enabled} -> setelan watchdog.
pub async fn set_auto_reconnect(
    State(st): State<AppState>,
    Json(body): Json<Value>,
) -> ApiResult<Value> {
    let on = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| bad("'enabled' (bool) wajib"))?;
    st.client.set_auto_reconnect(on);
    let _ = crate::db::set_setting(&st.db, "vpn_auto_reconnect", if on { "1" } else { "0" }).await;
    Ok(Json(json!({ "success": true, "enabled": on, "status": client::status_json(&st.client) })))
}

/// Body POST /api/client/parse-link {link}.
#[derive(Deserialize)]
pub struct LinkInput {
    pub link: String,
}

/// POST /api/client/parse-link -> profil dari share link
/// vless:// / trojan:// / vmess://.
pub async fn parse_link(Json(input): Json<LinkInput>) -> ApiResult<Value> {
    let prof = parse_share_link(input.link.trim()).map_err(bad)?;
    Ok(Json(json!({ "profile": prof })))
}

/// Parse share link menjadi Profile.
pub fn parse_share_link(link: &str) -> Result<Profile, String> {
    if let Some(body) = link.strip_prefix("vmess://") {
        return parse_vmess_link(body);
    }
    let (scheme, rest) = link
        .split_once("://")
        .ok_or_else(|| "link harus diawali vless://, trojan://, atau vmess://".to_string())?;
    let proto = match scheme.to_lowercase().as_str() {
        "vless" => "vless",
        "trojan" => "trojan",
        _ => return Err(format!("skema '{scheme}' tidak didukung")),
    };
    // userinfo@host:port?query#frag
    let no_frag = rest.split('#').next().unwrap_or(rest);
    let (main, query) = no_frag.split_once('?').unwrap_or((no_frag, ""));
    let (userinfo, hostport) = main
        .rsplit_once('@')
        .ok_or_else(|| "link tanpa userinfo@host:port".to_string())?;
    let secret = pct_decode(userinfo);
    let (host, port) = split_host_port(hostport)?;
    let params = parse_query(query);
    let get = |k: &str| params.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());

    let network = get("type").unwrap_or_default();
    let grpc = network == "grpc";
    let security = get("security").unwrap_or_default();
    let tls = security != "none";
    let mut full_proto = proto.to_string();
    if grpc {
        full_proto.push_str("-grpc");
    }
    let path = if grpc {
        get("serviceName").unwrap_or_default()
    } else {
        get("path").unwrap_or_else(|| "/".into())
    };
    Ok(Profile {
        proto: full_proto,
        secret,
        address: host,
        port,
        sni: get("sni").or_else(|| get("peer")).unwrap_or_default(),
        ws_host: get("host").unwrap_or_default(),
        path,
        allow_insecure: get("allowInsecure").map(|v| v == "1" || v == "true").unwrap_or(false),
        tls,
        proxy: String::new(),
        security: get("scy").unwrap_or_else(|| "auto".into()),
        game_mode: false,
    })
}

fn parse_vmess_link(body: &str) -> Result<Profile, String> {
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(body.trim())
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body.trim()))
        .map_err(|e| format!("vmess base64 tidak valid: {e}"))?;
    let v: Value = serde_json::from_slice(&raw).map_err(|e| format!("vmess json tidak valid: {e}"))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let port = v
        .get("port")
        .and_then(|p| p.as_str().and_then(|s| s.parse::<u16>().ok()).or_else(|| p.as_u64().map(|n| n as u16)))
        .ok_or_else(|| "vmess: port tidak ada".to_string())?;
    let net = s("net");
    let grpc = net == "grpc";
    let tls = s("tls") == "tls";
    let proto = if grpc { "vmess-grpc" } else { "vmess" };
    let path = if grpc { s("path") } else { let p = s("path"); if p.is_empty() { "/".into() } else { p } };
    Ok(Profile {
        proto: proto.into(),
        secret: s("id"),
        address: s("add"),
        port,
        sni: s("sni"),
        ws_host: s("host"),
        path,
        allow_insecure: s("allowInsecure") == "1" || s("allowInsecure") == "true",
        tls,
        proxy: String::new(),
        security: if s("scy").is_empty() { "auto".into() } else { s("scy") },
        game_mode: false,
    })
}

fn split_host_port(s: &str) -> Result<(String, u16), String> {
    let s = s.trim_end_matches('/');
    // IPv6 bracket [::1]:443
    if let Some(rest) = s.strip_prefix('[') {
        let (host, after) = rest.split_once(']').ok_or("IPv6 tidak valid")?;
        let port = after
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(443);
        return Ok((host.to_string(), port));
    }
    match s.rsplit_once(':') {
        Some((h, p)) => Ok((h.to_string(), p.parse::<u16>().map_err(|_| "port tidak valid")?)),
        None => Ok((s.to_string(), 443)),
    }
}

fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|s| !s.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (pct_decode(k), pct_decode(v))
        })
        .collect()
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_vless_ws_link() {
        let p = parse_share_link(
            "vless://11111111-1111-1111-1111-111111111111@vpn.example.com:443?encryption=none&security=tls&sni=cdn.example.com&type=ws&host=cdn.example.com&path=%2Fws#SG",
        )
        .unwrap();
        assert_eq!(p.proto, "vless");
        assert_eq!(p.address, "vpn.example.com");
        assert_eq!(p.port, 443);
        assert_eq!(p.secret, "11111111-1111-1111-1111-111111111111");
        assert_eq!(p.path, "/ws");
        assert_eq!(p.sni, "cdn.example.com");
        assert_eq!(p.ws_host, "cdn.example.com");
        assert!(p.tls);
    }

    #[test]
    fn parse_trojan_grpc_link() {
        let p = parse_share_link(
            "trojan://pass123@host.example.com:8443?security=tls&type=grpc&serviceName=id-6-trojan-grpc&sni=host.example.com#X",
        )
        .unwrap();
        assert_eq!(p.proto, "trojan-grpc");
        assert_eq!(p.secret, "pass123");
        assert_eq!(p.path, "id-6-trojan-grpc");
        assert_eq!(p.port, 8443);
    }

    #[test]
    fn parse_vmess_link() {
        use base64::Engine;
        let json = r#"{"v":"2","ps":"SG","add":"vm.example.com","port":"443","id":"22222222-2222-2222-2222-222222222222","aid":"0","scy":"auto","net":"ws","type":"none","host":"vm.example.com","path":"/vm","tls":"tls","sni":"vm.example.com"}"#;
        let link = format!("vmess://{}", base64::engine::general_purpose::STANDARD.encode(json));
        let p = parse_share_link(&link).unwrap();
        assert_eq!(p.proto, "vmess");
        assert_eq!(p.address, "vm.example.com");
        assert_eq!(p.port, 443);
        assert_eq!(p.path, "/vm");
        assert!(p.tls);
    }

    #[test]
    fn reject_unknown_scheme() {
        assert!(parse_share_link("ss://abc@h:1").is_err());
    }
}
