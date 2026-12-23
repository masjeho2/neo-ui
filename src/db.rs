//! Database SQLite (sqlx): admins, servers, settings (session secret).

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

/// Buat pool SQLite di `path`, buat tabel kalau belum ada.
pub async fn init_db(path: &str) -> anyhow::Result<SqlitePool> {
    let opts = SqliteConnectOptions::from_str(path)?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS admins (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL,
            password_hash TEXT NOT NULL,
            created_at TEXT NOT NULL
        )"#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS servers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            host TEXT NOT NULL,
            port INTEGER NOT NULL DEFAULT 3030,
            api_key TEXT NOT NULL,
            use_https INTEGER NOT NULL DEFAULT 0,
            config_path TEXT NOT NULL DEFAULT '/etc/sing-box/server.json',
            log_path TEXT NOT NULL DEFAULT '/var/log/sing-box/access.log',
            service_name TEXT NOT NULL DEFAULT 'sing-box',
            created_at TEXT NOT NULL
        )"#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )"#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS profiles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            proto TEXT NOT NULL,
            secret TEXT NOT NULL,
            address TEXT NOT NULL,
            port INTEGER NOT NULL,
            sni TEXT NOT NULL DEFAULT '',
            ws_host TEXT NOT NULL DEFAULT '',
            path TEXT NOT NULL DEFAULT '',
            allow_insecure INTEGER NOT NULL DEFAULT 0,
            tls INTEGER NOT NULL DEFAULT 1,
            proxy TEXT NOT NULL DEFAULT '',
            security TEXT NOT NULL DEFAULT 'auto',
            game_mode INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )"#,
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}

/// Satu server terdaftar (baris tabel `servers`).
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize)]
pub struct ServerRecord {
    pub id: i64,
    pub name: String,
    pub host: String,
    pub port: i64,
    pub api_key: String,
    pub use_https: i64,
    pub config_path: String,
    pub log_path: String,
    pub service_name: String,
    pub created_at: String,
}

impl ServerRecord {
    pub fn https(&self) -> bool {
        self.use_https != 0
    }
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

/// Secret untuk HMAC session token. Dibuat sekali lalu disimpan di DB agar
/// token tetap valid setelah restart.
pub async fn get_or_create_secret(pool: &SqlitePool) -> anyhow::Result<String> {
    if let Some(s) = get_setting(pool, "session_secret").await {
        if !s.is_empty() {
            return Ok(s);
        }
    }
    let secret = uuid::Uuid::new_v4().to_string() + &uuid::Uuid::new_v4().to_string();
    set_setting(pool, "session_secret", &secret).await?;
    Ok(secret)
}
