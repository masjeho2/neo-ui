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

## Audit 2026-12-23 (post-build)

Review menyeluruh menemukan 20 temuan; semua yang penting diperbaiki:

- [x] `mask_key` panic pada API key non-ASCII (char-boundary safe + test).
- [x] Edit server 422: `ServerInput.use_https` bool -> i64 (DB integer).
- [x] API key non-ASCII ditolak saat create (reqwest menolak header non-ASCII).
- [x] api_key kosong = "jangan ubah" saat edit; '*' ditolak eksplisit.
- [x] `sync_stats_inbounds` membuat blok experimental.v2ray_api.stats bila
      belum ada (config baru tidak lagi kehilangan traffic stats).
- [x] Tag inbound dengan '/' ditolak (delete via path param tidak bisa).
- [x] Nama user dengan '>>>' ditolak (memecah parsing traffic).
- [x] get_stats memakai splitn(4) sehingga nama user lama dengan '>>>'
      tetap tampil.
- [x] mutate_config pakai lock per-server (concurrent add tidak saling timpa;
      diverifikasi 5 request paralel).
- [x] stats listen tidak lagi hardcoded: dibaca dari
      experimental.v2ray_api.listen di config core.
- [x] write_config menjalankan sync_stats_inbounds.
- [x] Login timing oracle: verify dummy hash saat username tidak ada.
- [x] Frontend Servers.vue: api_key dikosongkan saat edit, use_https 0/1.

Tes: 10 unit test + E2E regression (unicode key, edit server, tag '/',
user '>>>', alur normal, 5 add paralel) semua hijau.

## Sisa temuan audit (belum diperbaiki, prioritas rendah)

- Token tidak bisa dicabut per-sesi (revoke); TTL 7 hari tetap valid setelah
  ganti password.
- Tidak ada rate limiting di /api/auth/login.
- Port > 65535 / listen_port string di config lama ditampilkan 0 di UI.
- Outbound belum dikelola panel (hanya inbound/user).

## Outbound management (2026-12-23)

- [x] `config.rs`: list/add/remove outbound. Tipe didukung: direct, block,
      dns, shadowsocks, vmess, vless, trojan, hysteria2, tuic, wireguard,
      urltest. Outbound remote butuh server+server_port (+uuid/password
      per tipe).
- [x] Routes: GET/POST /api/servers/:id/outbounds,
      DELETE /api/servers/:id/outbounds/:tag.
- [x] Frontend Outbounds.vue: tabel, form adaptif per tipe (SS method
      dropdown, dsb).
- [x] UPDATE: core neocore-rs kini MEMPROSES outbounds (direct/block/http/
      socks + routing rules) — lihat PROGRESS.md neocore-rs. Panel tidak
      perlu diubah: cukup tulis config, core yang menjalankan.
- [x] 3 unit test + E2E (direct/hysteria2/shadowsocks, validasi server
      wajib, tag duplikat, tipe tak dikenal, tag '/', delete).

## Mode klien VPN lokal: TUN + route (2026-12-23)

Arah proyek: neo-ui kini juga berjalan sebagai **klien VPN untuk PC lokal**
(semua-in-one) — inbound **TUN** membawa trafik PC, **outbound** memakai akun
dari server VPN (VLESS/VMess/Trojan WS/gRPC), dikelola lewat UI ala s-ui.
Kemampuan mengelola server remote (agent 3030) tetap ada dan opsional.

### Yang ditambahkan
- [x] `Cargo.toml`: dependency `onering-rs` (path ke `neocore-rs`, core klien
      SOCKS5 -> trojan/vless/vmess WS/gRPC) + `tun2socks` (hev-socks5-tunnel,
      sumber C dibundel crate, membuka /dev/net/tun). Patch rustls vendor
      (ekstensi 0xFF00 SNI onering) di root package.
- [x] `src/client.rs`: `ClientManager` — connect/disconnect, profil akun,
      pemetaan SNI ala Android (`onering:real:bug`, `plain:host`), YAML hev,
      statistik TUN (`tx/rx packets/bytes`).
- [x] Routing: tabel policy `40` berisi salinan rute bypass (LAN/connected,
      IP server VPN /32, nameserver /32, loopback) + `default dev neo0`,
      diaktifkan via `ip rule pref 200 lookup 40`. Rute bypass lebih spesifik
      menang atas default TUN; koneksi core->server dan DNS tidak loop.
      Semua perubahan dibalik saat disconnect / Drop.
- [x] Routes API: `GET /api/client/status`, `POST /api/client/connect`,
      `POST /api/client/disconnect`, `POST /api/client/profile/from-server`
      (bangun profil dari akun user di config server terdaftar),
      `POST /api/client/parse-link` (vless://, trojan://, vmess://).
- [x] Frontend `Client.vue` (menu "VPN Lokal"): status/statistik TUN, rute
      bypass, form profil (dari server / tempel link / manual), simpan profil
      di browser, tombol Sambungkan/Putuskan.
- [x] 13 unit test baru (core_sni, validate, socks_config, tun_yaml,
      parse_route_line, NetOp revert, route ops, parser share link).
      Total 23 test lulus.

### Terverifikasi E2E (2026-12-23)
- [x] Connect akun trojan nyata
      (`trojan://...@support.zoom.us:443?type=ws&sni=...&allowInsecure=1`)
      lewat `POST /api/client/parse-link` + `/api/client/connect`:
      TUN `neo0` (10.0.0.2/32) muncul, rule `pref 200 lookup 40`, tabel 40
      berisi bypass + `default dev neo0`.
- [x] `curl https://ifconfig.me` lewat tunnel: IP keluar berubah dari
      `140.213.114.248` (ISP lokal) menjadi `31.58.103.5` (server VPN).
      Statistik TUN bergerak (tx 1056 paket/2.0 MB, rx 1007 paket/899 KB).
- [x] `ip route get 93.184.216.34` -> `dev neo0 table 40`; rute bypass
      (server IP /32, DNS, LAN, 127/8) tetap lewat jalur lama.
- [x] Disconnect: rule 200 hilang, tabel 40 bersih, `neo0` hilang, IP publik
      kembali `140.213.114.248`.
- [x] 23 unit test lulus; release binary `target/release/neo-ui` 10.6 MB
      (core klien + tun2socks ikut).

### Batas / catatan
- Butuh root / CAP_NET_ADMIN dan `/dev/net/tun`.
- IPv6 belum didukung core klien (sama seperti aplikasi Android NeoVPN).
- `from-server` memakai `host` server terdaftar sebagai address dan
  `listen_port` inbound sebagai port — kalau server di belakang NAT/port
  publik berbeda, edit manual di form.
- Core server uji TIDAK boleh berjalan di mesin yang sama dengan mode klien
  (koneksinya ke 127.0.0.1:port akan masuk TUN -> loop); di pemakaian nyata
  server VPN ada di VPS terpisah dan IP-nya otomatis di-bypass.
- `ip route add default dev neo0 table 40` mengikat nama `neo0`; kalau
  interface lain dengan nama itu sudah ada, connect gagal (aman, rute dibalik).



## Redesign UI (2026-12-23)

- [x] Halaman Server / Inbound / Outbound / User / Client lama dihapus.
      Menu sekarang: **Dashboard** + **Pengaturan** (route lama redirect ke `/`).
- [x] Tema gelap modern (glass cards, aksen ungu-cyan `#6c63ff`/`#00d9ff`,
      hijau `#00e676` saat tersambung), sidebar minimalis + indikator status.
- [x] Dashboard baru:
      - Hero tombol power bulat dengan pulse ring + chip status
        (TERSAMBUNG / TERPUTUS), badge protokol, address server, TUN & SOCKS port.
      - Statistik real-time: Upload/Download per detik + grafik sparkline 30 titik,
        Trafik Total (byte + paket + bar rasio up/down), Durasi sesi.
      - Form ambil profil dari server + import link + form profil manual
        (collapsible), daftar rute bypass.
      - Polling status 1s untuk kecepatan, timer durasi jalan tiap detik.
- [x] Login & Pengaturan disesuaikan tema gelap.
- [x] Verifikasi screenshot headless Chrome: login, dashboard terputus,
      dashboard tersambung (trafik nyata via trojan, sparkline bergerak).


## Manajemen profil / akun (2026-12-23)

- [x] Tabel `profiles` di SQLite (nama, proto, secret, address, port, sni,
      ws_host, path, allow_insecure, tls, proxy, security, game_mode).
- [x] API: GET/POST `/api/profiles`, POST/DELETE `/api/profiles/:id`,
      POST `/api/profiles/:id/connect`.
- [x] UI Dashboard: daftar "Akun Tersimpan" — klik untuk pilih, tombol
      Pakai (langsung connect), Edit, Hapus; tombol "+ Tambah Akun"
      (dialog manual) dan Import link (vless/trojan/vmess) yang langsung
      membuka dialog prefilled.
- [x] Pilihan akun terakhir dipulihkan dari localStorage; akun aktif
      ditampilkan di hero saat terputus.
- [x] 25 unit test lulus; E2E connect via profil tersimpan (IP keluar
      31.58.103.5) dan disconnect bersih.


## Halaman Koneksi ala YACD (2026-12-23)

- [x] Backend: `GET /api/client/connections` -> `onering_rs::socks5::connections_json()`
      (registry koneksi aktif di core, lihat PROGRESS.md neocore-rs).
- [x] Frontend `Connections.vue` + menu sidebar "Koneksi":
      - 4 kartu ringkasan: Koneksi Aktif, Total Upload, Total Download, Status.
      - Tabel: #, Tipe (badge HTTPS/HTTP/TCP/UDP), Host, Port, Upload
        (bytes + rate), Download (bytes + rate), Durasi.
      - Filter pencarian host/port/tipe + dropdown tipe; refresh 2 detik.
- [x] E2E: 48 koneksi aktif tampil saat trafik nyata lewat tunnel trojan
      (UDP DNS, HTTPS 443, TCP 27017, dst.) dengan bytes & rate bergerak.
- [x] 25 unit test neo-ui lulus; screenshot halaman Koneksi OK.


## Skala halaman Koneksi (2026-12-23)

- [x] Core: counter byte naik/turun kini AtomicU64 per koneksi (tanpa lock di
      jalur data), registry pakai HashMap, snapshot UI dibangun di luar lock
      dan dibatasi 2000 entri pertama (flag `truncated`); batas keras 16384
      entri (entri tertua dibuang).
- [x] UI Connections: pagination 100 baris/halaman + info truncated.
- [x] Test skala 2000 koneksi lulus (total 45 test core); API 20 koneksi
      merespons 0.7 ms (3 KB JSON).
