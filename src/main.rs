//! neo-ui binary: argumen CLI, buat admin awal, jalankan server.

use std::path::PathBuf;

use neo_ui::{auth, build_router, db, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut listen = "0.0.0.0:2095".to_string();
    let mut db_path = "./neo-ui.db".to_string();
    let mut static_dir = "./web/dist".to_string();
    let mut seed: Option<(String, String)> = None;

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let next = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--listen" => {
                listen = next(i);
                i += 2;
            }
            "--db" => {
                db_path = next(i);
                i += 2;
            }
            "--static" => {
                static_dir = next(i);
                i += 2;
            }
            "--seed-admin" => {
                // --seed-admin <user>:<password>
                let v = next(i);
                if let Some((u, p)) = v.split_once(':') {
                    seed = Some((u.to_string(), p.to_string()));
                }
                i += 2;
            }
            "-h" | "--help" => {
                println!("neo-ui [--listen 0.0.0.0:2095] [--db ./neo-ui.db] [--static ./web/dist] [--seed-admin user:pass]");
                return Ok(());
            }
            _ => i += 1,
        }
    }

    let pool = db::init_db(&format!("sqlite:{db_path}")).await?;
    let secret = db::get_or_create_secret(&pool).await?;

    // Admin awal: dari --seed-admin, atau admin/admin kalau DB kosong (dengan
    // peringatan keras karena harus segera diganti).
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
        .fetch_one(&pool)
        .await?;
    if count == 0 {
        let (user, pass) = seed.unwrap_or_else(|| ("admin".into(), "admin".into()));
        let hash = auth::hash_password(&pass)?;
        sqlx::query("INSERT INTO admins (username, password_hash, created_at) VALUES (?, ?, ?)")
            .bind(&user)
            .bind(&hash)
            .bind(chrono::Utc::now().to_rfc3339())
            .execute(&pool)
            .await?;
        if user == "admin" && pass == "admin" {
            eprintln!("⚠  Admin awal dibuat: admin/admin — SEGERA ganti password di Settings!");
        } else {
            eprintln!("✓ Admin awal dibuat: {user}");
        }
    } else if seed.is_some() {
        eprintln!("(admin sudah ada, --seed-admin diabaikan)");
    }

    let state = AppState::new(pool, secret);
    let static_opt = if PathBuf::from(&static_dir).is_dir() {
        Some(static_dir.clone())
    } else {
        eprintln!("⚠  Direktori frontend '{static_dir}' tidak ada — API saja.");
        None
    };

    let app = build_router(state, static_opt);
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    eprintln!("✓ neo-ui listening di http://{listen}");
    axum::serve(listener, app).await?;
    Ok(())
}
