//! neo-ui — panel manajemen VPN di atas neocore-rs.

pub mod auth;
pub mod client;
pub mod db;
pub mod error;
pub mod routes;
pub mod state;

use std::sync::Arc;

use axum::routing::{get, post};
use axum::{middleware, Router};

use state::AppState;

/// Bangun router lengkap. `static_dir` = direktori hasil build frontend
/// (dilewati kalau kosong).
pub fn build_router(state: AppState, static_dir: Option<String>) -> Router {
    let st = Arc::new(state);

    // Route publik (tanpa auth).
    let public = Router::new().route("/api/auth/login", post(routes::auth::login));

    // Route terproteksi.
    let protected = Router::new()
        .route("/api/auth/password", post(routes::auth::change_password))
        .route("/api/client/status", get(routes::client::status))
        .route("/api/client/connections", get(routes::client::connections))
        .route("/api/client/connect", post(routes::client::connect))
        .route("/api/client/disconnect", post(routes::client::disconnect))
        .route(
            "/api/client/auto-reconnect",
            post(routes::client::set_auto_reconnect),
        )
        .route("/api/client/parse-link", post(routes::client::parse_link))
        .route("/api/profiles", get(routes::profiles::list_profiles).post(routes::profiles::create_profile))
        .route(
            "/api/profiles/{id}",
            post(routes::profiles::update_profile).delete(routes::profiles::delete_profile),
        )
        .route("/api/profiles/{id}/connect", post(routes::profiles::connect_profile))
        .layer(middleware::from_fn_with_state(
            (*st).clone(),
            routes::auth::require_auth,
        ));

    let mut app = Router::new()
        .merge(public)
        .merge(protected)
        .with_state((*st).clone());

    // Frontend statis: aset dari direktori build, SPA fallback ke index.html.
    if let Some(dir) = static_dir {
        use tower_http::services::{ServeDir, ServeFile};
        let index = format!("{dir}/index.html");
        let spa = ServeDir::new(&dir).fallback(ServeFile::new(index));
        app = app.fallback_service(spa);
    }

    app
}
