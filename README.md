# neo-ui

Panel manajemen VPN ala [s-ui](https://github.com/alireza0/s-ui) — backend
**Rust**, frontend **Vue3**, dibuat untuk mengelola core **neocore-rs**
(`onering-server`) lewat agent API `127.0.0.1:3030`.

## Fitur

- Multi-server: daftarkan VPS mana pun yang menjalankan core neocore-rs.
- **Mode klien VPN lokal (TUN)**: jalankan neo-ui di PC sendiri — inbound
  TUN (`neo0`) membawa trafik PC lewat TUN, outbound memakai akun dari server
  VPN (vless/vmess/trojan WS/gRPC), rute bypass otomatis (LAN, IP server, DNS),
  dikelola lewat halaman "VPN Lokal". Butuh root & `/dev/net/tun`.
- Inbound management: vless / vmess / trojan di atas WebSocket atau gRPC.
- User management: tambah/hapus user per inbound, UUID/password auto-generate.
- Statistik traffic per-user dan per-inbound (V2Ray stats API).
- Online IPs per-user (dari access log core).
- Restart service core dari panel.
- Auth: argon2 password + token HMAC 7 hari; API key server tidak pernah
  dikirim ke frontend (dimasked).

## Build

```bash
# frontend
cd web && npm install && npm run build

# backend (release, binary tunggal ~5 MB)
cargo build --release
# -> target/release/neo-ui
```

## Jalankan

```bash
./target/release/neo-ui --listen 0.0.0.0:2095 --static web/dist --db ./neo-ui.db
```

Login awal: `admin` / `admin` (segera ganti di menu Pengaturan).

## Cara kerja

Panel TIDAK menyimpan config. Setiap operasi:

1. Baca config core dari server (`GET /api/file?path=...` via agent :3030).
2. Ubah JSON inbound/user di memori (`serde_json`, urutan key dipertahankan).
3. Tulis balik (`POST /api/file`) lalu restart service (`POST /api/service`).

Lihat `PROGRESS.md` untuk detail progres dan keputusan teknis.

## Struktur

```
src/
  main.rs         CLI + startup
  lib.rs          router axum
  db.rs           SQLite (admins, servers, settings)
  auth.rs         argon2 + token HMAC
  core_client.rs  client ke agent neocore :3030
  config.rs       parser/editor config sing-box
  routes/         auth, servers, server_ops
web/              frontend Vue3 + Element Plus (build -> web/dist)
```
