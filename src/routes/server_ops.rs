//! Operasi per-server: baca/tulis config, inbound & user, stats, online IPs.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::config::{self, InboundInput};
use crate::core_client::CoreClient;
use crate::error::{bad, internal, ApiResult};
use crate::routes::servers::load_server;
use crate::state::AppState;

async fn client_for(
    st: &AppState,
    id: i64,
) -> Result<(CoreClient, crate::db::ServerRecord), crate::error::ApiError> {
    let srv = load_server(st, id).await?;
    Ok((CoreClient::from_server(st.http.clone(), &srv), srv))
}

/// GET /api/servers/:id/config -> config mentah + inbound terurai.
pub async fn get_config(State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<serde_json::Value> {
    let (client, srv) = client_for(&st, id).await?;
    let text = client.read_file(&srv.config_path).await.map_err(internal)?;
    let cfg = config::parse_config(&text).map_err(internal)?;
    Ok(Json(json!({
        "raw": text,
        "inbounds": config::list_inbounds(&cfg),
        "users": config::list_users(&cfg),
    })))
}

/// POST /api/servers/:id/config {content} -> tulis config mentah + restart.
pub async fn write_config(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    let content = body.get("content").and_then(|v| v.as_str()).ok_or_else(|| bad("'content' wajib"))?;
    // Validasi dulu agar config rusak tidak pernah ditulis ke server.
    let mut cfg = config::parse_config(content).map_err(internal)?;
    // Pastikan blok stats tetap ada & sinkron, agar traffic tidak mati.
    config::sync_stats_inbounds(&mut cfg);
    let out = serde_json::to_string_pretty(&cfg).map_err(|e| internal(e.into()))?;
    let (client, srv) = client_for(&st, id).await?;
    client.write_file(&srv.config_path, &out).await.map_err(internal)?;
    client.service_restart(&srv.service_name).await.map_err(internal)?;
    Ok(Json(json!({ "success": true })))
}

/// POST /api/servers/:id/inbounds {inbound} -> tambah inbound + restart.
pub async fn add_inbound(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<InboundInput>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| {
        config::add_inbound(cfg, &input)?;
        config::sync_stats_inbounds(cfg);
        Ok(())
    })
    .await
}

/// DELETE /api/servers/:id/inbounds/:tag
pub async fn delete_inbound(
    State(st): State<AppState>,
    Path((id, tag)): Path<(i64, String)>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| {
        config::remove_inbound(cfg, &tag)?;
        config::sync_stats_inbounds(cfg);
        Ok(())
    })
    .await
}

#[derive(Deserialize)]
pub struct UserInput {
    pub inbound_tag: String,
    pub name: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
}

/// POST /api/servers/:id/users {inbound_tag, name, uuid?, password?}
pub async fn add_user(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<UserInput>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| {
        config::add_user(
            cfg,
            &input.inbound_tag,
            &input.name,
            input.uuid.as_deref().filter(|s| !s.trim().is_empty()),
            input.password.as_deref().filter(|s| !s.trim().is_empty()),
        )
    })
    .await
}

/// DELETE /api/servers/:id/users/:name
pub async fn delete_user(
    State(st): State<AppState>,
    Path((id, name)): Path<(i64, String)>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| config::remove_user(cfg, &name)).await
}

/// GET /api/servers/:id/outbounds -> daftar outbound dari config.
pub async fn get_outbounds(State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<serde_json::Value> {
    let (client, srv) = client_for(&st, id).await?;
    let text = client.read_file(&srv.config_path).await.map_err(internal)?;
    let cfg = config::parse_config(&text).map_err(internal)?;
    Ok(Json(json!({
        "outbounds": config::list_outbounds(&cfg),
        "types": config::OUTBOUND_TYPES,
    })))
}

/// POST /api/servers/:id/outbounds {outbound} -> tambah + restart.
pub async fn add_outbound(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<config::OutboundInput>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| {
        config::add_outbound(cfg, &input)
    })
    .await
}

/// DELETE /api/servers/:id/outbounds/:tag
pub async fn delete_outbound(
    State(st): State<AppState>,
    Path((id, tag)): Path<(i64, String)>,
) -> ApiResult<serde_json::Value> {
    mutate_config(&st, id, |cfg| config::remove_outbound(cfg, &tag)).await
}

/// POST /api/servers/:id/restart -> restart service core.
pub async fn restart_service(State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<serde_json::Value> {
    let (client, srv) = client_for(&st, id).await?;
    client.service_restart(&srv.service_name).await.map_err(internal)?;
    Ok(Json(json!({ "success": true })))
}

/// GET /api/servers/:id/stats -> traffic per user + per inbound.
pub async fn get_stats(State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<serde_json::Value> {
    let (client, srv) = client_for(&st, id).await?;
    // Alamat stats API dibaca dari config core (bisa beda dari default).
    let stats_listen = client
        .read_file(&srv.config_path)
        .await
        .ok()
        .and_then(|t| config::parse_config(&t).ok())
        .and_then(|cfg| {
            cfg.get("experimental")?
                .get("v2ray_api")?
                .get("listen")?
                .as_str()
                .map(str::to_string)
        })
        .unwrap_or_default();
    let entries = client
        .query_stats("", &stats_listen)
        .await
        .map_err(internal)?;
    let mut users: HashMap<String, (u64, u64)> = HashMap::new();
    let mut inbounds: HashMap<String, (u64, u64)> = HashMap::new();
    for e in entries {
        // user>>>NAME>>>traffic>>>uplink|downlink — splitn(4) karena nama
        // user lama bisa mengandung '>>>'.
        let mut it = e.name.splitn(4, ">>>");
        let res = it.next().unwrap_or("");
        let tag = it.next().unwrap_or("");
        let _mid = it.next().unwrap_or("");
        let dir = it.next().unwrap_or("");
        if tag.is_empty() || dir.is_empty() {
            continue;
        }
        match res {
            "user" => {
                let slot = users.entry(tag.to_string()).or_insert((0, 0));
                if dir == "uplink" {
                    slot.0 = e.value
                } else if dir == "downlink" {
                    slot.1 = e.value
                }
            }
            "inbound" => {
                let slot = inbounds.entry(tag.to_string()).or_insert((0, 0));
                if dir == "uplink" {
                    slot.0 = e.value
                } else if dir == "downlink" {
                    slot.1 = e.value
                }
            }
            _ => {}
        }
    }
    let fmt = |m: HashMap<String, (u64, u64)>| -> Vec<serde_json::Value> {
        m.into_iter()
            .map(|(k, (up, down))| json!({ "name": k, "up": up, "down": down, "total": up + down }))
            .collect()
    };
    Ok(Json(json!({ "users": fmt(users), "inbounds": fmt(inbounds) })))
}

/// GET /api/servers/:id/online -> {user: [ip]}.
pub async fn get_online(State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<serde_json::Value> {
    let (client, srv) = client_for(&st, id).await?;
    let map = client.online_ips(&srv.log_path).await.map_err(internal)?;
    Ok(Json(serde_json::Value::Object(map)))
}

/// GET /api/dashboard/summary -> ringkasan semua server (paralel).
pub async fn dashboard_summary(State(st): State<AppState>) -> ApiResult<serde_json::Value> {
    let rows: Vec<crate::db::ServerRecord> = sqlx::query_as(
        "SELECT id, name, host, port, api_key, use_https, config_path, log_path, service_name, created_at
         FROM servers ORDER BY id",
    )
    .fetch_all(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;

    let mut tasks = Vec::new();
    for srv in rows {
        let http = st.http.clone();
        tasks.push(tokio::spawn(async move {
            let client = CoreClient::from_server(http, &srv);
            let online = client.ping().await.unwrap_or(false);
            if !online {
                return json!({
                    "id": srv.id, "name": srv.name, "host": srv.host,
                    "online": false, "inbounds": 0, "users": 0, "total_traffic": 0,
                });
            }
            let (inbounds, users, traffic) = match client.read_file(&srv.config_path).await {
                Ok(text) => match config::parse_config(&text) {
                    Ok(cfg) => (config::list_inbounds(&cfg).len(), config::list_users(&cfg).len(), 0u64),
                    Err(_) => (0, 0, 0),
                },
                Err(_) => (0, 0, 0),
            };
            json!({
                "id": srv.id, "name": srv.name, "host": srv.host,
                "online": true, "inbounds": inbounds, "users": users, "total_traffic": traffic,
            })
        }));
    }
    let mut out = Vec::new();
    for t in tasks {
        if let Ok(v) = t.await {
            out.push(v);
        }
    }
    Ok(Json(json!({ "servers": out })))
}

/// Baca config, jalankan `f`, tulis balik + restart service.
async fn mutate_config<F>(st: &AppState, id: i64, f: F) -> ApiResult<serde_json::Value>
where
    F: FnOnce(&mut serde_json::Value) -> anyhow::Result<()>,
{
    // Satu read-modify-write per server: request bersamaan tidak saling
    // menimpa perubahan.
    let lock = st.server_lock(id).await;
    let _guard = lock.lock().await;
    let (client, srv) = client_for(st, id).await?;
    let text = client.read_file(&srv.config_path).await.map_err(internal)?;
    let mut cfg = config::parse_config(&text).map_err(internal)?;
    f(&mut cfg).map_err(|e| bad(format!("{e:#}")))?;
    let out = serde_json::to_string_pretty(&cfg).map_err(|e| internal(e.into()))?;
    client.write_file(&srv.config_path, &out).await.map_err(internal)?;
    client.service_restart(&srv.service_name).await.map_err(internal)?;
    Ok(Json(json!({ "success": true })))
}
