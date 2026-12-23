//! State aplikasi yang dishare ke semua handler.

use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::client::ClientManager;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub secret: String,
    /// Kunci per-server agar read-modify-write config tidak saling menimpa.
    pub locks: Arc<Mutex<HashMap<i64, Arc<Mutex<()>>>>>,
    /// Manajer koneksi VPN lokal (TUN + core klien).
    pub client: Arc<ClientManager>,
}

impl AppState {
    pub fn new(db: SqlitePool, secret: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client");
        Self {
            db,
            http,
            secret,
            locks: Arc::new(Mutex::new(HashMap::new())),
            client: Arc::new(ClientManager::new()),
        }
    }

    /// Dapatkan (dan buat bila perlu) lock untuk server `id`.
    pub async fn server_lock(&self, id: i64) -> Arc<Mutex<()>> {
        let mut map = self.locks.lock().await;
        map.entry(id).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
    }
}

pub use crate::db::ServerRecord;
