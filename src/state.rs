//! State aplikasi yang dishare ke semua handler.

use sqlx::SqlitePool;
use std::sync::Arc;

use crate::client::ClientManager;

/// Kunci settings DB (tabel `settings`).
pub const KEY_VPN_DESIRED: &str = "vpn_desired";
pub const KEY_VPN_PROFILE_ID: &str = "vpn_profile_id";
pub const KEY_VPN_AUTO_RECONNECT: &str = "vpn_auto_reconnect";

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub secret: String,
    /// Manajer koneksi VPN lokal (TUN + core klien).
    pub client: Arc<ClientManager>,
}

impl AppState {
    pub fn new(db: SqlitePool, secret: String) -> Self {
        Self {
            db,
            secret,
            client: Arc::new(ClientManager::new()),
        }
    }
}

/// Muat state VPN persisten dari DB lalu jalankan watchdog auto-reconnect.
/// Dipanggil sekali saat startup (main.rs). Jika setting `vpn_desired` = "1"
/// (VPN sedang ON saat neo-ui/PC dimatikan / reboot), watchdog langsung
/// menyambungkan ulang memakai profil terakhir (`vpn_profile_id`).
pub async fn restore_and_start_watchdog(state: &AppState) {
    let auto = crate::db::get_setting(&state.db, KEY_VPN_AUTO_RECONNECT)
        .await
        .map(|v| v == "1")
        .unwrap_or(true);
    state.client.set_auto_reconnect(auto);
    let desired = crate::db::get_setting(&state.db, KEY_VPN_DESIRED)
        .await
        .map(|v| v == "1")
        .unwrap_or(false);
    if desired {
        if let Some(target) = crate::routes::client::load_desired_target(&state.db).await {
            let (profile, pid) = target;
            state.client.mark_desired(profile, pid);
            eprintln!("[watchdog] desired ON dari DB — profil #{} akan disambungkan", pid.unwrap_or(-1));
        } else {
            eprintln!("[watchdog] desired ON tetapi profil target tidak ditemukan di DB");
            state.client.set_desired(false);
            let _ = crate::routes::client::persist_desired(&state.db, false, None).await;
        }
    } else {
        state.client.clear_desired();
    }
    crate::client::spawn_watchdog(state.client.clone());
}
