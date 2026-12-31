# neo-ui

<p align="center">
  <b>Klien VPN lokal untuk Linux — panel web ala s-ui, core Rust (neocore-rs), satu perintah.</b><br/>
  TUN + policy routing + auto-reconnect + status ON/OFF lintas reboot.
</p>

```
aplikasi PC ──▶ neo0 (TUN, tun2socks) ──▶ SOCKS5 127.0.0.1:<port>
             ──▶ core onering-rs ──▶ TLS / WS / gRPC ──▶ server VPN
```

Backend **Rust** (axum 0.8 + sqlx SQLite), frontend **Vue3 + Element Plus** (dark, responsif HP), core **neocore-rs / onering-rs**. Ala [s-ui](https://github.com/alireza0/s-ui): nyalakan VPN dari panel web, otomatis ON lagi setelah reboot/restart, auto-reconnect saat koneksi putus, dan installer **tanpa build** langsung dari GitHub Release.

## ✨ Fitur

| Fitur | Keterangan |
|---|---|
| **TUN lokal (`neo0`)** | Seluruh trafik PC lewat `tun2socks` → SOCKS5 core lokal → server VPN. Protokol: `vless`, `vmess`, `trojan` (WS & gRPC, SNI onering/bug-host). |
| **Manajemen akun** | Import link `vless://` / `trojan://` / `vmess://` atau tambah manual; simpan banyak profil, pilih, edit, hapus, sambung per akun. |
| **Halaman Koneksi ala YACD** | Koneksi aktif core: tipe, host, port, upload/download + rate, durasi. Filter + pagination + refresh 2 detik. |
| **Auto-reconnect (watchdog)** | Cek tiap 5 detik: tun2socks, core SOCKS5, default route, probe server, dan **probe jalur data lewat TUN**. Putus → worker restart otomatis oleh supervisor. |
| **Deteksi IP server dinamis** | Modem yang ganti IP/DNS (mis. DW5821e + XL tiap ±2 jam) tidak lagi butuh reconnect manual — IP baru di-bypass + di-pin ulang otomatis. |
| **Anti-bocor** | Guard IPv6 (`unreachable default` saat terhubung) + kill-switch (`unreachable default metric 1000` di tabel 40). |
| **Persisten lintas reboot** | Status VPN ON/OFF disimpan di SQLite; ON tetap ON setelah reboot, OFF tetap OFF. |
| **CLI ala s-ui** | `neo-ui start \| stop \| restart \| status` + systemd service otomatis saat boot. |
| **UI modern + mobile** | Tema gelap, animasi halus, statistik real-time + sparkline, tabbar bawah di HP, tabel Koneksi berubah jadi kartu. |
| **Auth admin** | Password argon2 + token HMAC 7 hari. |

## 🚀 Instalasi

### Tanpa build — langsung dari GitHub Release (disarankan)

Tidak perlu Rust/Node/gcc. Cukup `curl` atau `wget`. Arsitektur (x86_64 / aarch64) dideteksi otomatis.

```bash
curl -fsSL https://raw.githubusercontent.com/masjeho2/neo-ui/master/install.sh -o install.sh
sudo bash install.sh --release
```

Atau pilih versi tertentu:

```bash
sudo bash install.sh --release --version v0.1.1
```

Installer akan mengunduh `neo-ui-linux-amd64` / `neo-ui-linux-arm64` + `neo-ui-web-dist.tar.gz` + `SHA256SUMS` dari [Releases](https://github.com/masjeho2/neo-ui/releases), memverifikasi checksum, lalu memasang:

| Item | Lokasi |
|---|---|
| Binary | `/usr/local/bin/neo-ui` |
| Frontend | `/opt/neo-ui/web/dist` |
| Database | `/var/lib/neo-ui/neo-ui.db` |
| Config | `/etc/neo-ui/neo-ui.env` |
| Service | `/etc/systemd/system/neo-ui.service` (enabled + started) |

### Build dari source

```bash
git clone https://github.com/masjeho2/neo-ui.git
cd neo-ui
sudo ./install.sh
```

Butuh: Rust (cargo), Node.js 20+ (npm), `iproute2`, `gcc` + `make` + `build-essential` (untuk `tun2socks`).

### Opsi installer

```bash
sudo ./install.sh --release             # unduh dari GitHub, tanpa build (latest)
sudo ./install.sh --release --version v0.1.1
sudo ./install.sh                       # build frontend + backend lalu pasang
sudo ./install.sh --no-build            # pakai target/release/neo-ui yang sudah ada
sudo ./install.sh --binary /path/neo-ui # pasang binary jadi (tanpa build)
sudo ./install.sh --port 2095 --db /var/lib/neo-ui/neo-ui.db
sudo ./install.sh --uninstall           # hapus service + binary (DB & data tetap)
```

Prasyarat runtime: Linux + root, `/dev/net/tun`, `iproute2`, systemd.
Dependency `onering-rs` diambil dari [`masjeho2/neocore-rs`](https://github.com/masjeho2/neocore-rs) (rev terkunci di `Cargo.toml`); `vendor/rustls` (patch ekstensi SNI onering `0xFF00`) disertakan di repo sehingga build standalone.

> 🔑 Login awal: **admin / admin** — segera ganti di menu **Pengaturan**.

## 🖥️ Menjalankan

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

`start` berjalan di background (PID `/run/neo-ui.pid`, log `/var/log/neo-ui.log`). `stop` memutus VPN dengan bersih (rute & `neo0` dikembalikan), status ON/OFF tetap tersimpan.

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

## 🧠 Cara kerja

```
aplikasi PC ──▶ neo0 (TUN, tun2socks) ──▶ SOCKS5 127.0.0.1:<port>
             ──▶ core onering-rs ──▶ TLS/WS/gRPC ──▶ server VPN
```

- **Routing**: tabel policy `40` berisi rute bypass (LAN/connected, semua IP server `/32`, loopback) + `default dev neo0`, diaktifkan dengan `ip rule pref 200 lookup 40`. Ditambah kill-switch `unreachable default metric 1000` di tabel yang sama, dan guard IPv6 `ip -6 route add unreachable default`. Semua perubahan dibalik saat disconnect / SIGTERM / crash.
- **Proses**: **supervisor** menjalankan **worker** (HTTP server + TUN + core). Permintaan reconnect dari watchdog = worker exit kode `42` → supervisor menjalankan worker baru → state `vpn_desired` di DB dipulihkan dan VPN tersambung lagi. (tun2socks/lwIP tidak bisa di-restart di proses yang sama.)
- **Watchdog**: tiap 5 detik refresh pin DNS, cek TUN/SOCKS5/route, resolve ulang IP server (fallback DNS publik 1.1.1.1/8.8.8.8), probe TCP ke server (jalur bypass), dan probe jalur data lewat TUN (`1.1.1.1:443` / `8.8.8.8:443`). Gagal 3× berturut-turut → restart worker.
- **Data**: panel tidak menyimpan config server; akun/profil di SQLite lokal (`profiles`), status VPN di tabel `settings`.

## 📁 Struktur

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
web/                frontend Vue3 + Element Plus (build -> web/dist)
vendor/rustls/      rustls 0.23 + patch ekstensi SNI onering (0xFF00)
deploy/             unit systemd
install.sh          installer (build / --binary / --release / --uninstall)
.github/workflows/  CI: test + build amd64 & arm64 + release saat tag v*
```

Lihat [`PROGRESS.md`](PROGRESS.md) untuk detail progres dan keputusan teknis.

## ⚠️ Catatan

- Butuh root / `CAP_NET_ADMIN` dan `/dev/net/tun`.
- Hanya IPv4 yang dibawa TUN; trafik IPv6 diblokir (bukan dibocorkan) selama VPN aktif.
- Halaman/host dengan IP server yang di-bypass (LAN, IP server VPN) tetap lewat jalur normal.

## 📄 Lisensi

[MIT](LICENSE) © masjeho2
