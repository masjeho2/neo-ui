//! Client HTTP ke agent API neocore-rs (127.0.0.1:3030).
//!
//! Kontrak agent (lihat `src/server/api.rs` di neocore-rs):
//! - GET  /api/ping                     -> {"success":true,"message":"pong"}
//! - GET  /api/file?path=...            -> isi file (text) / 404
//! - POST /api/file {path, content}     -> {"success":true,...}
//! - POST /api/service {service, action}-> restart|status
//! - POST /api/exec {command}           -> {"success":true,"stdout":"..."}
//! - POST /api/monitoring/online-ips {logPath, type} -> {user: [ip]}
//! Semua endpoint wajib header `X-API-Key`.

use anyhow::Context;
use serde::Deserialize;
use serde_json::Value;

use crate::db;

#[derive(Clone)]
pub struct CoreClient {
    pub http: reqwest::Client,
    pub base: String,
    pub api_key: String,
}

impl CoreClient {
    pub fn new(
        http: reqwest::Client,
        host: &str,
        port: u16,
        use_https: bool,
        api_key: &str,
    ) -> Self {
        let scheme = if use_https { "https" } else { "http" };
        let host_trim = host.trim().trim_start_matches("http://").trim_start_matches("https://");
        Self {
            http,
            base: format!("{scheme}://{host_trim}:{port}"),
            api_key: api_key.to_string(),
        }
    }

    pub fn from_server(http: reqwest::Client, s: &db::ServerRecord) -> Self {
        Self::new(http, &s.host, s.port as u16, s.https(), &s.api_key)
    }

    async fn get(&self, path: &str) -> anyhow::Result<reqwest::Response> {
        self.http
            .get(format!("{}{}", self.base, path))
            .header("X-API-Key", &self.api_key)
            .send()
            .await
            .with_context(|| format!("koneksi ke agent gagal: {}", self.base))
    }

    async fn post_json(&self, path: &str, body: &Value) -> anyhow::Result<reqwest::Response> {
        self.http
            .post(format!("{}{}", self.base, path))
            .header("X-API-Key", &self.api_key)
            .json(body)
            .send()
            .await
            .with_context(|| format!("koneksi ke agent gagal: {}", self.base))
    }

    /// GET /api/ping -> apakah core hidup.
    pub async fn ping(&self) -> anyhow::Result<bool> {
        let resp = self.get("/api/ping").await?;
        let j: Value = resp.json().await?;
        Ok(j.get("success").and_then(|v| v.as_bool()).unwrap_or(false))
    }

    /// GET /api/file ?path= -> isi file. Err kalau 404 (file tidak ada).
    pub async fn read_file(&self, path: &str) -> anyhow::Result<String> {
        let resp = self.get(&format!("/api/file?path={}", urlencode(path))).await?;
        if resp.status().as_u16() == 404 {
            anyhow::bail!("file tidak ditemukan: {path}");
        }
        if !resp.status().is_success() {
            anyhow::bail!("gagal baca file {path}: HTTP {}", resp.status());
        }
        resp.text().await.map_err(Into::into)
    }

    /// POST /api/file {path, content}.
    pub async fn write_file(&self, path: &str, content: &str) -> anyhow::Result<()> {
        let body = serde_json::json!({"path": path, "content": content});
        let resp = self.post_json("/api/file", &body).await?;
        if !resp.status().is_success() {
            anyhow::bail!("gagal tulis file {path}: HTTP {}", resp.status());
        }
        Ok(())
    }

    /// POST /api/service {service, action: restart|status}.
    pub async fn service_restart(&self, service: &str) -> anyhow::Result<()> {
        let body = serde_json::json!({"service": service, "action": "restart"});
        let resp = self.post_json("/api/service", &body).await?;
        if !resp.status().is_success() {
            anyhow::bail!("gagal restart {service}: HTTP {}", resp.status());
        }
        Ok(())
    }

    pub async fn service_status(&self, service: &str) -> anyhow::Result<String> {
        let body = serde_json::json!({"service": service, "action": "status"});
        let resp = self.post_json("/api/service", &body).await?;
        let j: Value = resp.json().await?;
        Ok(j.get("status").and_then(|v| v.as_str()).unwrap_or("inactive").to_string())
    }

    /// POST /api/exec — query stats V2Ray (dijawab langsung oleh core).
    /// `pattern` mis. "user>>>" (semua user) atau "inbound>>>".
    /// `stats_listen` alamat v2ray_api di server (bukan default agent),
    /// karena core bisa dijalankan dengan --stats berbeda.
    pub async fn query_stats(&self, pattern: &str, stats_listen: &str) -> anyhow::Result<Vec<StatEntry>> {
        let listen = if stats_listen.trim().is_empty() {
            "127.0.0.1:8080"
        } else {
            stats_listen
        };
        let cmd = format!(
            "grpcurl -plaintext -d '{{\"pattern\":\"{pattern}\",\"reset\":false}}' \
             {listen} v2ray.core.app.stats.command.StatsService/QueryStats"
        );
        let body = serde_json::json!({"command": cmd});
        let resp = self.post_json("/api/exec", &body).await?;
        if !resp.status().is_success() {
            anyhow::bail!("query stats gagal: HTTP {}", resp.status());
        }
        let j: Value = resp.json().await?;
        let stdout = j
            .get("stdout")
            .and_then(|v| v.as_str())
            .context("respons exec tidak punya stdout")?;
        let parsed: Value = serde_json::from_str(stdout).context("stdout stats bukan JSON")?;
        let stat = parsed.get("stat").and_then(|v| v.as_array());
        let mut out = Vec::new();
        if let Some(arr) = stat {
            for s in arr {
                if let (Some(name), Some(value)) = (
                    s.get("name").and_then(|v| v.as_str()),
                    s.get("value").and_then(|v| v.as_str()),
                ) {
                    out.push(StatEntry {
                        name: name.to_string(),
                        value: value.parse::<u64>().unwrap_or(0),
                    });
                }
            }
        }
        Ok(out)
    }

    /// POST /api/monitoring/online-ips {logPath, type: "singbox"}.
    pub async fn online_ips(&self, log_path: &str) -> anyhow::Result<serde_json::Map<String, Value>> {
        let body = serde_json::json!({"logPath": log_path, "type": "singbox"});
        let resp = self.post_json("/api/monitoring/online-ips", &body).await?;
        let j: Value = resp.json().await?;
        Ok(j.as_object().cloned().unwrap_or_default())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatEntry {
    pub name: String,
    pub value: u64,
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
