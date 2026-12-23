# PROGRESS — neo-ui

Panel manajemen VPN ala [s-ui](https://github.com/alireza0/s-ui), memakai
**neocore-rs** (`onering-server`) sebagai core, dikelola lewat agent API
**127.0.0.1:3030** (`X-API-Key`).

Cara kerja: panel membaca config JSON core (`/etc/sing-box/server.json` lewat
agent `GET /api/file`), menampilkan/mengubah inbound & user, menulis balik
(`POST /api/file`), lalu restart service (`POST /api/service`). Statistik
dibaca via `/api/exec` (grpcurl QueryStats → dijawab core langsung) dan online
IPs via `/api/monitoring/online-ips`.

## Stack

| Bagian | Teknologi |
|---|---|
| Backend | Rust — axum 0.8, sqlx 0.9 (SQLite), argon2, reqwest |
| Frontend | Vue3 + Vite + Element Plus + Pinia + Vue Router |
| Embed | `dist/` build frontend, disertakan di binary release |
| Database | `neo-ui.db` (SQLite) — server terdaftar & admin akun |

## Status

### Tahap 0 — Fondasi ✅
- [x] Inisialisasi repo Rust `neo-ui` di `/root/projek/vpn/neo-ui`.
- [x] Keputusan arsitektur: backend Rust (axum+SQLite), frontend Vue3,
      integrasi core via agent API 3030.
- [x] Cargo.toml + build pertama sukses.
- [x] Skema SQLite (admins, servers, settings).
- [x] CLI: `--listen`, `--db`, `--static`, `--seed-admin` (default
      admin/admin dengan peringatan keras).

### Tahap 1 — Agent client & API ✅
- [x] `core_client` (reqwest): ping, get/write config, service restart/status,
      exec stats, online-ips.
- [x] Auth: login admin (argon2 0.6) + session token HMAC-SHA256 (TTL 7 hari).
- [x] Routes: /api/auth/login, /api/auth/password, /api/dashboard/summary,
      /api/servers (CRUD + ping + restart), /api/servers/:id/config (baca),
      /api/servers/:id/inbounds (add/delete), /api/servers/:id/users
      (add/delete), /api/servers/:id/stats, /api/servers/:id/online.
- [x] API key server dimasking (`abcd********wxyz`) sebelum dikirim ke frontend.
- [x] `serde_json/preserve_order` agar urutan key config asli tidak berubah.

### Tahap 2 — Frontend ✅
- [x] Scaffold Vite + Vue3 + Element Plus + Pinia + vue-router + axios.
- [x] Login page + auth guard (redirect otomatis saat 401).
- [x] Layout (sidebar navigasi + header logout).
- [x] Dashboard: kartu per server dengan status online/inbound/user.
- [x] Servers: daftar, tambah/edit/hapus, tombol ping (status live).
- [x] Inbounds: tabel per server, form tambah (vless/vmess/trojan, ws/grpc),
      hapus, restart service.
- [x] Users: tambah user (UUID/password auto-generate), traffic up/down,
      online IPs, hapus.
- [x] Settings: ganti password admin.

### Tahap 3 — Integrasi & rilis ✅
- [x] Build frontend → `web/dist/`, dilayani server Rust (SPA fallback).
- [x] Smoke test E2E: mock agent di :39999, alur penuh
      (login → add server → ping → add inbound → add user → stats → online →
      restart) hijau; config.json di server berubah benar.
- [x] Build release binary: `target/release/neo-ui` (5.3 MB, LTO+strip).
      Login & frontend statis terverifikasi.
- [ ] Uji dengan server neocore-rs nyata.
- [ ] Dokumentasi install singkat.

## Catatan teknis
- SQLite `use_https` disimpan sebagai INTEGER (0/1); struct memakai `i64` +
  helper `https()` karena sqlx FromRow tidak mengonversi bool otomatis.
- argon2 0.6: `hash_password` satu argumen (salt internal), `PasswordHash`
  dari `argon2::password_hash::phc::PasswordHash`.
- sqlx 0.9 butuh feature `derive` untuk `#[derive(sqlx::FromRow)]`.
- Frontend build `web/dist` (~1 MB, Element Plus paling besar).

## Keputusan penting
- Core TIDAK diubah; panel 100% lewat agent API 3030 (opsi hot-reload di
  core dicatat sebagai peningkatan masa depan).
- Config disimpan di server core (panel tidak menyimpan config), panel hanya
  menyimpan daftar server + kredensial admin.
- UI berbahasa Indonesia.
