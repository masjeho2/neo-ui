# neo-ui

Panel + **klien VPN lokal** untuk PC (Linux) — backend **Rust** (axum + sqlx
SQLite), frontend **Vue3 + Element Plus**, core **neocore-rs**
(`onering-rs`). Ala [s-ui](https://github.com/alireza0/s-ui): nyalakan VPN
dari panel web, otomatis ON lagi setelah reboot/restart, dan auto-reconnect
saat koneksi putus.

## Fitur

- **Mode klien VPN lokal (TUN)**: interface `neo0` (tun2socks) membawa
  seluruh trafik PC lewat SOCKS5 core lokal → server VPN
  (`vless` / `vmess` / `trojan` WS & gRPC, SNI onering/bug-host).
  Rute bypass otomatis (LAN, IP server, loopback). Butuh root + `/dev/net/tun`.
- **Manajemen akun/profil**: simpan banyak akun (import link
  `vless://` / `trojan://` / `vmess://` atau manual), pilih, edit, hapus,
  sambungkan per akun.
- **Halaman Koneksi ala YACD**: daftar koneksi aktif core (tipe, host, port,
  upload/download + rate, durasi), filter & pagination, refresh 2 detik.
- **Auto-reconnect (watchdog)**: cek tiap 5 detik (tun2socks hidup, SOCKS5
  merespons, default route tidak berubah, server bisa dijangkau). Jika putus,
  worker di-restart otomatis oleh supervisor lalu menyambung ulang.
- **Status ON/OFF persisten lintas reboot**: tersimpan di DB; VPN yang sedang
  ON otomatis ON lagi saat neo-ui/boot mulai, yang OFF tetap OFF.
- **CLI ala s-ui**: `neo-ui start | stop | restart | status` + systemd
  service yang otomatis jalan saat boot.
- **UI modern dark + responsif HP**: animasi halus, tabbar bawah di HP,
  tabel Koneksi berubah jadi kartu di layar kecil.
- Auth admin: argon2 password + token HMAC 7 hari.

## Instalasi

### Cepat (dari repo yang di-clone)

```bash
git clone https://github.com/masjeho2/neo-ui.git
cd neo-ui
sudo ./install.sh
```

Script `install.sh` akan: cek prasyarat (`/dev/net/tun`, `ip`, systemd),
build frontend (`npm`) + backend (`cargo build --release`), pasang binary ke
`/usr/local/bin/neo-ui`, frontend ke `/opt/neo-ui/web/dist`, DB ke
`/var/lib/neo-ui/neo-ui.db`, config ke `/etc/neo-ui/neo-ui.env`, lalu
pasang + enable + start `neo-ui.service`.

Opsi installer:

```bash
sudo ./install.sh --no-build          # pakai binary target/release yang sudah ada
sudo ./install.sh --binary /path/neo-ui  # pasang binary jadi (tanpa build)
sudo ./install.sh --port 2095 --db /var/lib/neo-ui/neo-ui.db
sudo ./install.sh --uninstall         # hapus service + binary (DB tetap)
```

Prasyarat build: Rust (cargo), Node.js 20+ (npm), `iproute2`, `gcc` & `musl`/
build-essential untuk tun2socks. Dependency `onering-rs` diambil langsung
dari GitHub (`masjeho2/neocore-rs`, rev terkunci di `Cargo.toml`), dan
`vendor/rustls` (patch ekstensi SNI onering 0xFF00) disertakan di repo ini
sehingga build standalone.

Login awal: **admin / admin** — segera ganti di menu Pengaturan.

## Jalankan

### Systemd (disarankan, otomatis saat boot)

```bash
sudo systemctl start neo-ui     # start
sudo systemctl stop neo-ui      # stop (VPN diputus bersih)
sudo systemctl restart neo-ui   # restart
sudo systemctl status neo-ui
journalctl -u neo-ui -f
```

### CLI ala s-ui (tanpa systemd)

```bash
neo-ui start   [--listen 0.0.0.0:2095 --db neo-ui.db --static web/dist]
neo-ui status
neo-ui stop
neo-ui restart
```

`start` berjalan di background (PID `/run/neo-ui.pid`, log
`/var/log/neo-ui.log`). `stop` memutus VPN dengan bersih (rute & `neo0`
dikembalikan), status ON/OFF tetap tersimpan.

### Foreground (debug)

```bash
neo-ui --listen 0.0.0.0:2095 --static web/dist --db ./neo-ui.db
```

### Build manual

```bash
cd web && npm install && npm run build
cargo build --release
# -> target/release/neo-ui
```

## Cara kerja

```
aplikasi PC ──▶ neo0 (TUN, tun2socks) ──▶ SOCKS5 127.0.0.1:<port>
             ──▶ core onering-rs ──▶ TLS/WS/gRPC ──▶ server VPN
```

- Routing: tabel policy `40` berisi rute bypass (LAN, IP server /32,
  loopback) + `default dev neo0`, diaktifkan dengan `ip rule pref 200 lookup 40`.
  Semua perubahan dibalik saat disconnect / SIGTERM / crash.
- Proses: **supervisor** menjalankan **worker** (HTTP server + TUN + core).
  Permintaan reconnect dari watchdog = worker exit kode 42 → supervisor
  menjalankan worker baru → state `vpn_desired` di DB dipulihkan dan VPN
  tersambung lagi. (tun2socks/lwIP tidak bisa di-restart di proses yang sama.)
- Panel tidak menyimpan config server; semua akun/profil disimpan di SQLite
  lokal (`profiles`), status VPN di tabel `settings`.

## Struktur

```
src/
  main.rs           CLI (start/stop/restart/status) + supervisor + worker
  lib.rs            router axum + static SPA
  state.rs          AppState + pemulihan state VPN & watchdog
  client.rs         ClientManager: TUN, routing, core, watchdog
  db.rs             SQLite (admins, profiles, settings)
  auth.rs           argon2 + token HMAC
  error.rs          ApiError
  routes/
    auth.rs         login, ganti password, middleware
    client.rs       status, connect/disconnect, parse-link, auto-reconnect, connections
    profiles.rs     CRUD profil + connect per profil
  client.rs (core)  dns.rs, udp.rs, udp_grpc.rs, tls_dial.rs, ... ada di neocore-rs
web/                frontend Vue3 + Element Plus (build -> web/dist)
vendor/rustls/      rustls 0.23 + patch ekstensi SNI onering (0xFF00)
deploy/             contoh unit systemd
install.sh          installer
```

Lihat `PROGRESS.md` untuk detail progres dan keputusan teknis.

## Lisensi

Belum ditentukan.
