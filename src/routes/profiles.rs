//! Manajemen profil akun klien (disimpan di SQLite).
//!
//! Satu profil = satu akun server VPN (proto, address, port, secret, sni, ...).
//! Frontend bisa menyimpan banyak akun lalu memilih salah satu untuk dipakai.

use axum::extract::{Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::Profile;
use crate::error::{bad, internal, not_found, ApiResult};
use crate::state::AppState;

/// Baris profil untuk API (id + nama + isi profil).
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ProfileRow {
    pub id: i64,
    pub name: String,
    pub proto: String,
    pub secret: String,
    pub address: String,
    pub port: i64,
    pub sni: String,
    pub ws_host: String,
    pub path: String,
    pub allow_insecure: i64,
    pub tls: i64,
    pub proxy: String,
    pub security: String,
    pub game_mode: i64,
    pub created_at: String,
    pub updated_at: String,
}

impl ProfileRow {
    /// Ubah baris DB menjadi Profile core.
    pub fn to_profile(&self) -> Profile {
        Profile {
            proto: self.proto.clone(),
            secret: self.secret.clone(),
            address: self.address.clone(),
            port: self.port as u16,
            sni: self.sni.clone(),
            ws_host: self.ws_host.clone(),
            path: self.path.clone(),
            allow_insecure: self.allow_insecure != 0,
            tls: self.tls != 0,
            proxy: self.proxy.clone(),
            security: self.security.clone(),
            game_mode: self.game_mode != 0,
        }
    }
}

/// Body untuk membuat/mengubah profil.
#[derive(Debug, Deserialize)]
pub struct ProfileInput {
    pub name: String,
    #[serde(flatten)]
    pub profile: Profile,
}

fn validate(input: &ProfileInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("nama profil wajib diisi".into());
    }
    if input.name.len() > 120 {
        return Err("nama profil terlalu panjang (maks 120)".into());
    }
    input.profile.validate().map_err(|e| format!("{e:#}"))
}

/// GET /api/profiles -> semua profil (tanpa secret? tetap dikirim karena admin
/// sudah login dan perlu edit; secret dimask? — dikirim apa adanya agar form
/// edit bisa langsung dipakai, sama seperti config server).
pub async fn list_profiles(State(st): State<AppState>) -> ApiResult<Vec<ProfileRow>> {
    let rows: Vec<ProfileRow> = sqlx::query_as(
        "SELECT id, name, proto, secret, address, port, sni, ws_host, path,
                allow_insecure, tls, proxy, security, game_mode, created_at, updated_at
         FROM profiles ORDER BY id",
    )
    .fetch_all(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    Ok(Json(rows))
}

/// POST /api/profiles {name, ...profile fields} -> buat profil baru.
pub async fn create_profile(
    State(st): State<AppState>,
    Json(input): Json<ProfileInput>,
) -> ApiResult<Value> {
    validate(&input).map_err(bad)?;
    let p = &input.profile;
    let now = chrono::Utc::now().to_rfc3339();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO profiles (name, proto, secret, address, port, sni, ws_host, path,
            allow_insecure, tls, proxy, security, game_mode, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(input.name.trim())
    .bind(&p.proto)
    .bind(&p.secret)
    .bind(&p.address)
    .bind(p.port as i64)
    .bind(&p.sni)
    .bind(&p.ws_host)
    .bind(&p.path)
    .bind(if p.allow_insecure { 1 } else { 0 })
    .bind(if p.tls { 1 } else { 0 })
    .bind(&p.proxy)
    .bind(&p.security)
    .bind(if p.game_mode { 1 } else { 0 })
    .bind(&now)
    .bind(&now)
    .fetch_one(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    Ok(Json(json!({ "success": true, "id": id })))
}

/// POST /api/profiles/:id -> ubah profil.
pub async fn update_profile(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<ProfileInput>,
) -> ApiResult<Value> {
    validate(&input).map_err(bad)?;
    let p = &input.profile;
    let now = chrono::Utc::now().to_rfc3339();
    let r = sqlx::query(
        "UPDATE profiles SET name=?, proto=?, secret=?, address=?, port=?, sni=?, ws_host=?,
            path=?, allow_insecure=?, tls=?, proxy=?, security=?, game_mode=?, updated_at=?
         WHERE id=?",
    )
    .bind(input.name.trim())
    .bind(&p.proto)
    .bind(&p.secret)
    .bind(&p.address)
    .bind(p.port as i64)
    .bind(&p.sni)
    .bind(&p.ws_host)
    .bind(&p.path)
    .bind(if p.allow_insecure { 1 } else { 0 })
    .bind(if p.tls { 1 } else { 0 })
    .bind(&p.proxy)
    .bind(&p.security)
    .bind(if p.game_mode { 1 } else { 0 })
    .bind(&now)
    .bind(id)
    .execute(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    if r.rows_affected() == 0 {
        return Err(not_found("profil tidak ditemukan"));
    }
    Ok(Json(json!({ "success": true })))
}

/// DELETE /api/profiles/:id -> hapus profil.
pub async fn delete_profile(
    State(st): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    let r = sqlx::query("DELETE FROM profiles WHERE id = ?")
        .bind(id)
        .execute(&st.db)
        .await
        .map_err(|e| internal(e.into()))?;
    if r.rows_affected() == 0 {
        return Err(not_found("profil tidak ditemukan"));
    }
    Ok(Json(json!({ "success": true })))
}

/// POST /api/profiles/:id/connect -> sambungkan pakai profil tersimpan.
pub async fn connect_profile(
    State(st): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT id, name, proto, secret, address, port, sni, ws_host, path,
                allow_insecure, tls, proxy, security, game_mode, created_at, updated_at
         FROM profiles WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .map_err(|e| internal(e.into()))?;
    let Some(row) = row else {
        return Err(not_found("profil tidak ditemukan"));
    };
    let prof = row.to_profile();
    let mgr = st.client.clone();
    let prof2 = prof.clone();
    let mgr2 = mgr.clone();
    let res = tokio::task::spawn_blocking(move || {
        if !mgr2.try_acquire() {
            return Err(anyhow::anyhow!("operasi VPN lain sedang berjalan"));
        }
        let r = mgr2.connect_locked(prof2.clone());
        if r.is_ok() {
            mgr2.set_desired(true);
            mgr2.mark_desired(prof2, Some(id));
        }
        mgr2.release_busy();
        r
    })
    .await
    .map_err(|e| internal(e.into()))?;
    if let Err(e) = res {
        return Err(bad(format!("{e:#}")));
    }
    let _ = crate::routes::client::persist_desired(&st.db, true, Some(id)).await;
    Ok(Json(json!({
        "success": true,
        "status": crate::client::status_json(&st.client),
        "profile": row,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> ProfileRow {
        ProfileRow {
            id: 1,
            name: "SG".into(),
            proto: "trojan".into(),
            secret: "pw".into(),
            address: "host".into(),
            port: 443,
            sni: "".into(),
            ws_host: "".into(),
            path: "/ws".into(),
            allow_insecure: 1,
            tls: 1,
            proxy: "".into(),
            security: "auto".into(),
            game_mode: 0,
            created_at: "".into(),
            updated_at: "".into(),
        }
    }

    #[test]
    fn row_to_profile_maps_bools_and_port() {
        let p = row().to_profile();
        assert_eq!(p.proto, "trojan");
        assert_eq!(p.port, 443);
        assert!(p.allow_insecure);
        assert!(p.tls);
        assert!(!p.game_mode);
    }

    #[test]
    fn validate_requires_name_and_fields() {
        let mut input = ProfileInput {
            name: " ".into(),
            profile: row().to_profile(),
        };
        assert!(validate(&input).is_err());
        input.name = "SG".into();
        assert!(validate(&input).is_ok());
        input.profile.secret.clear();
        assert!(validate(&input).is_err());
    }
}
