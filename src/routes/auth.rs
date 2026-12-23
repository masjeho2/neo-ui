//! Login/logout admin & middleware auth.

use axum::extract::{Extension, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::auth;
use crate::error::{bad, internal, unauthorized, ApiError, ApiResult};
use crate::state::AppState;

/// Admin id yang diverifikasi middleware, disisipkan ke request extension.
#[derive(Clone, Copy)]
pub struct AdminId(pub i64);

#[derive(Deserialize)]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

pub async fn login(
    State(st): State<AppState>,
    Json(body): Json<LoginBody>,
) -> ApiResult<serde_json::Value> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT id, password_hash FROM admins WHERE username = ?")
            .bind(&body.username)
            .fetch_optional(&st.db)
            .await
            .map_err(|e| internal(e.into()))?;
    let Some((id, hash)) = row else {
        // Jalankan argon2 pada hash dummy agar response time sama dengan
        // user yang ada (cegah enumerasi username lewat timing).
        auth::verify_password(&body.password, auth::DUMMY_HASH);
        return Err(ApiError(axum::http::StatusCode::UNAUTHORIZED, "username/password salah".into()));
    };
    if !auth::verify_password(&body.password, &hash) {
        return Err(ApiError(axum::http::StatusCode::UNAUTHORIZED, "username/password salah".into()));
    }
    let token = auth::create_token(&st.secret, id).map_err(|e| internal(e))?;
    Ok(Json(json!({ "token": token, "username": body.username })))
}

/// Middleware: butuh `Authorization: Bearer <token>` yang valid.
pub async fn require_auth(State(st): State<AppState>, mut req: Request, next: Next) -> Result<Response, ApiError> {
    let header = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = header.strip_prefix("Bearer ").unwrap_or("");
    let Some(admin_id) = auth::verify_token(&st.secret, token) else {
        return Err(unauthorized());
    };
    req.extensions_mut().insert(AdminId(admin_id));
    Ok(next.run(req).await)
}

#[derive(Deserialize)]
pub struct ChangePasswordBody {
    pub current_password: String,
    pub new_password: String,
}

pub async fn change_password(
    State(st): State<AppState>,
    Extension(AdminId(admin_id)): Extension<AdminId>,
    Json(body): Json<ChangePasswordBody>,
) -> ApiResult<serde_json::Value> {
    if body.new_password.len() < 8 {
        return Err(bad("password baru minimal 8 karakter"));
    }
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM admins WHERE id = ?")
        .bind(admin_id)
        .fetch_one(&st.db)
        .await
        .map_err(|e| internal(e.into()))?;
    if !auth::verify_password(&body.current_password, &hash) {
        return Err(ApiError(axum::http::StatusCode::UNAUTHORIZED, "password lama salah".into()));
    }
    let new_hash = auth::hash_password(&body.new_password).map_err(|e| internal(e))?;
    sqlx::query("UPDATE admins SET password_hash = ? WHERE id = ?")
        .bind(&new_hash)
        .bind(admin_id)
        .execute(&st.db)
        .await
        .map_err(|e| internal(e.into()))?;
    Ok(Json(json!({ "success": true })))
}
