//! CRUD server terdaftar + status/ping.

use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::core_client::CoreClient;
use crate::db::ServerRecord;
use crate::error::{bad, internal, not_found, ApiResult};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ServerInput {
    pub name: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: i64,
    pub api_key: String,
    // DB menyimpan 0/1 (INTEGER) dan frontend mengedit baris hasil list,
    // jadi terima i64 agar edit tidak 422.
    #[serde(default)]
    pub use_https: i64,
    #[serde(default = "default_config_path")]
    pub config_path: String,
    #[serde(default = "default_log_path")]
    pub log_path: String,
    #[serde(default = "default_service")]
    pub service_name: String,
}

fn default_port() -> i64 {
    3030
}
fn default_config_path() -> String {
    "/etc/sing-box/server.json".into()
}
fn default_log_path() -> String {
    "/var/log/sing-box/access.log".into()
}
fn default_service() -> String {
    "sing-box".into()
}

impl ServerInput {
    fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("nama server wajib".into());
        }
        if self.host.trim().is_empty() {
            return Err("host wajib".into());
        }
        if !(1..=65535).contains(&self.port) {
            return Err("port agent 1..65535".into());
        }
        // API key dikirim sebagai HTTP header X-API-Key; reqwest menolak
        // header non-ASCII, jadi validasi di sini (bukan saat pemanggilan).
        if !self.api_key.is_ascii() {
            return Err("API key hanya boleh karakter ASCII".into());
        }
        // Key kosong hanya sah untuk UPDATE (artinya "jangan ubah");
        // create memeriksa kehadirannya sendiri. Key ber '*' ditolak agar
        // tidak tertukar dengan nilai mask dari list.
        if !self.api_key.is_empty() && self.api_key.len() < 8 {
            return Err("API key minimal 8 karakter".into());
        }
        if self.api_key.contains('*') {
            return Err("API key tidak boleh mengandung '*'".into());
        }
        Ok(())
    }
}

pub async fn list_servers(State(st): State<AppState>) -> ApiResult<Vec<ServerRecord>> {
    let rows: Vec<ServerRecord> = sqlx::query_as::<_, ServerRecord>(
        "SELECT id, name, host, port, api_key, use_https, config_path, log_path, service_name, created_at
         FROM servers ORDER BY id",
    )
    .fetch_all(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    // Jangan pernah kirim API key ke frontend.
    let masked: Vec<ServerRecord> = rows.into_iter().map(|mut r| {
        r.api_key = mask_key(&r.api_key);
        r
    }).collect();
    Ok(Json(masked))
}

pub async fn create_server(
    State(st): State<AppState>,
    Json(body): Json<ServerInput>,
) -> ApiResult<serde_json::Value> {
    body.validate().map_err(bad)?;
    if body.api_key.is_empty() {
        return Err(bad("API key wajib diisi untuk server baru"));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO servers (name, host, port, api_key, use_https, config_path, log_path, service_name, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&body.name)
    .bind(&body.host)
    .bind(body.port)
    .bind(&body.api_key)
    .bind(body.use_https)
    .bind(&body.config_path)
    .bind(&body.log_path)
    .bind(&body.service_name)
    .bind(now())
    .fetch_one(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    Ok(Json(json!({ "success": true, "id": id })))
}

pub async fn update_server(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ServerInput>,
) -> ApiResult<serde_json::Value> {
    body.validate().map_err(bad)?;
    // API key kosong = "jangan ubah" (sudah divalidasi ASCII & tanpa '*').
    let existing: Option<String> = sqlx::query_scalar("SELECT api_key FROM servers WHERE id = ?")
        .bind(id)
        .fetch_optional(&st.db)
        .await
        .map_err(|e| internal(e.into()))?;
    let Some(old_key) = existing else {
        return Err(not_found("server tidak ditemukan"));
    };
    let key = if body.api_key.is_empty() {
        old_key
    } else {
        body.api_key
    };
    sqlx::query(
        "UPDATE servers SET name=?, host=?, port=?, api_key=?, use_https=?, config_path=?, log_path=?, service_name=? WHERE id=?",
    )
    .bind(&body.name)
    .bind(&body.host)
    .bind(body.port)
    .bind(key)
    .bind(body.use_https)
    .bind(&body.config_path)
    .bind(&body.log_path)
    .bind(&body.service_name)
    .bind(id)
    .execute(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    Ok(Json(json!({ "success": true })))
}

pub async fn delete_server(
    State(st): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let r = sqlx::query("DELETE FROM servers WHERE id = ?")
        .bind(id)
        .execute(&st.db)
        .await
        .map_err(|e| internal(e.into()))?;
    if r.rows_affected() == 0 {
        return Err(not_found("server tidak ditemukan"));
    }
    Ok(Json(json!({ "success": true })))
}

pub async fn ping_server(
    State(st): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let srv = load_server(&st, id).await?;
    let client = CoreClient::from_server(st.http.clone(), &srv);
    match client.ping().await {
        Ok(true) => Ok(Json(json!({ "online": true }))),
        Ok(false) => Ok(Json(json!({ "online": false, "error": "agent menolak ping" }))),
        Err(e) => Ok(Json(json!({ "online": false, "error": format!("{e:#}") }))),
    }
}

pub async fn load_server(st: &AppState, id: i64) -> Result<ServerRecord, crate::error::ApiError> {
    sqlx::query_as(
        "SELECT id, name, host, port, api_key, use_https, config_path, log_path, service_name, created_at
         FROM servers WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .map_err(|e| internal(e.into()))?
    .ok_or_else(|| not_found("server tidak ditemukan"))
}

fn mask_key(k: &str) -> String {
    // Char-boundary safe: slicing byte di k.len()-4 bisa panic untuk
    // non-ASCII dan menggulingkan seluruh endpoint list/dashboard.
    let chars: Vec<char> = k.chars().collect();
    if chars.len() <= 8 {
        return "********".into();
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars.iter().rev().take(4).rev().collect();
    format!("{head}********{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_key_unicode_safe() {
        assert_eq!(mask_key("0123456789abcdef"), "0123********cdef");
        assert_eq!(mask_key("short"), "********");
        // non-ASCII: tidak panic, hasil punya panjang wajar
        let m = mask_key("aééééééééé");
        assert!(m.contains('*'));
        assert!(!m.is_empty());
    }
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
