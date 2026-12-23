//! State aplikasi yang dishare ke semua handler.

use sqlx::SqlitePool;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub secret: String,
}

impl AppState {
    pub fn new(db: SqlitePool, secret: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client");
        Self { db, http, secret }
    }
}

pub use crate::db::ServerRecord;
