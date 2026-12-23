//! neo-ui — panel manajemen VPN di atas neocore-rs.

pub mod auth;
pub mod client;
pub mod config;
pub mod core_client;
pub mod db;
pub mod error;
pub mod routes;
pub mod state;

use std::sync::Arc;

use axum::routing::{delete, get, post};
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
        .route("/api/dashboard/summary", get(routes::server_ops::dashboard_summary))
        .route(
            "/api/servers",
            get(routes::servers::list_servers).post(routes::servers::create_server),
        )
        .route(
            "/api/servers/{id}",
            post(routes::servers::update_server).delete(routes::servers::delete_server),
        )
        .route("/api/servers/{id}/ping", post(routes::servers::ping_server))
        .route("/api/servers/{id}/restart", post(routes::server_ops::restart_service))
        .route(
            "/api/servers/{id}/outbounds",
            get(routes::server_ops::get_outbounds).post(routes::server_ops::add_outbound),
        )
        .route(
            "/api/servers/{id}/outbounds/{tag}",
            delete(routes::server_ops::delete_outbound),
        )
        .route(
            "/api/servers/{id}/config",
            get(routes::server_ops::get_config).post(routes::server_ops::write_config),
        )
        .route("/api/servers/{id}/inbounds", post(routes::server_ops::add_inbound))
        .route(
            "/api/servers/{id}/inbounds/{tag}",
            delete(routes::server_ops::delete_inbound),
        )
        .route("/api/servers/{id}/users", post(routes::server_ops::add_user))
        .route(
            "/api/servers/{id}/users/{name}",
            delete(routes::server_ops::delete_user),
        )
        .route("/api/servers/{id}/stats", get(routes::server_ops::get_stats))
        .route("/api/servers/{id}/online", get(routes::server_ops::get_online))
        .route("/api/client/status", get(routes::client::status))
        .route("/api/client/connections", get(routes::client::connections))
        .route("/api/client/connect", post(routes::client::connect))
        .route("/api/client/disconnect", post(routes::client::disconnect))
        .route("/api/client/profile/from-server", post(routes::client::profile_from_server))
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
