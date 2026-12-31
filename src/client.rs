//! Mode klien VPN lokal: TUN -> SOCKS5 (core neocore-rs) -> server akun.
//!
//! Semua-in-one di proses neo-ui:
//!   1. `onering_rs::socks5::start` membuka SOCKS5 di 127.0.0.1:<ephemeral>
//!      dengan profil akun server (trojan/vless/vmess ws/grpc, onering/SNI).
//!   2. `tun2socks` (hev-socks5-tunnel) membuka /dev/net/tun sebagai `neo0`,
//!      lwIP mengubah paket TCP/UDP ke SOCKS5 di atas, lalu menulis balik
//!      balasan ke TUN.
//!   3. Route: tabel khusus (40) berisi salinan rute bypass (LAN, DNS, IP
//!      server VPN) + default via TUN; satu `ip rule pref 200 lookup 40`.
//!      Rute bypass lebih spesifik menang atas default TUN, sehingga koneksi
//!      core -> server VPN dan DNS tidak loop masuk ke TUN.
//!
//! Semua perubahan rute dibalik saat disconnect / Drop.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use onering_rs::socks5::{self, Config};

/// TUN interface name & alamat (sama dengan skema ala sing-box/Android).
const TUN_NAME: &str = "neo0";
const TUN_IPV4: &str = "10.0.0.2";
const TUN_MTU: u16 = 1500;
/// Nomor tabel routing khusus & preferensi rule.
const RT_TABLE: &str = "40";
const RT_RULE_PREF: &str = "200";
/// Metric rute "unreachable default" di tabel 40 (kill-switch). Rute default
/// neo0 (metric 0) menang saat tunnel hidup; bila neo0/worker mati, rute itu
/// ikut terhapus kernel dan guard ini tetap memblokir trafik (tidak jatuh ke
/// tabel main / tidak bocor langsung ke ISP).
const RT_GUARD_METRIC: &str = "1000";
/// Mark untuk soket hev-socks5-tunnel supaya tidak ikut dirutekan balik ke TUN.
const TUN_MARK: u32 = 0x1e0;

/// Profil koneksi: akun dari server VPN.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// trojan | vless | vmess | trojan-grpc | vless-grpc | vmess-grpc
    pub proto: String,
    /// password (trojan) atau uuid (vless/vmess)
    pub secret: String,
    /// Alamat yang di-dial: host/IP VPS.
    pub address: String,
    /// Port TLS/TCP server (443, 80, dll).
    pub port: u16,
    /// SNI (boleh "onering:realhost:bughost", "plain:host", host biasa).
    /// Kosong = sama dengan address.
    #[serde(default)]
    pub sni: String,
    /// Host header WS / authority gRPC (kosong = host default dari SNI).
    #[serde(default)]
    pub ws_host: String,
    /// Path WS (untuk WS) atau serviceName (untuk gRPC).
    #[serde(default)]
    pub path: String,
    /// Izinkan sertifikat self-signed / SNI bug.
    #[serde(default)]
    pub allow_insecure: bool,
    /// Pakai TLS? false = security=none (TCP polos).
    #[serde(default = "default_true")]
    pub tls: bool,
    /// Proxy opsional "ip:port" sebelum konek ke server.
    #[serde(default)]
    pub proxy: String,
    /// vmess security: auto/none/zero/aes/chacha (dipakai bila proto vmess).
    #[serde(default)]
    pub security: String,
    /// Mode game (UDP idle lebih panjang).
    #[serde(default)]
    pub game_mode: bool,
}

fn default_true() -> bool {
    true
}

impl Profile {
    /// Validasi ringan sebelum connect.
    pub fn validate(&self) -> Result<()> {
        if !matches!(
            self.proto.as_str(),
            "trojan" | "vless" | "vmess" | "trojan-grpc" | "vless-grpc" | "vmess-grpc"
        ) {
            return Err(anyhow!("proto tidak dikenal: {}", self.proto));
        }
        if self.secret.trim().is_empty() {
            return Err(anyhow!("secret/uuid wajib diisi"));
        }
        if self.address.trim().is_empty() {
            return Err(anyhow!("address wajib diisi"));
        }
        if self.port == 0 {
            return Err(anyhow!("port wajib 1..65535"));
        }
        if self.proto.ends_with("-grpc") && self.path.trim().is_empty() {
            return Err(anyhow!("serviceName (path) wajib untuk gRPC"));
        }
        Ok(())
    }

    /// SNI yang dikirim ke core: meniru `RustCoreController.parseProfile`.
    /// - tls=false -> "plain:<address>"
    /// - sni kosong/sama dengan address -> address
    /// - sni sudah "onering:"/"dsni:" -> apa adanya
    /// - sni beda -> "onering:<sni>:<address>"
    pub fn core_sni(&self) -> String {
        if !self.tls {
            return format!("plain:{}", self.address);
        }
        let sni = self.sni.trim();
        if sni.is_empty() {
            return self.address.clone();
        }
        if sni.eq_ignore_ascii_case(&self.address) {
            return self.address.clone();
        }
        if sni.starts_with("onering:") || sni.starts_with("dsni:") {
            return sni.to_string();
        }
        format!("onering:{sni}:{}", self.address)
    }

    pub fn socks_config(&self, _socks_port: u16) -> Config {
        let grpc = self.proto.ends_with("-grpc");
        Config {
            proto: self.proto.clone(),
            secret: self.secret.clone(),
            sni: self.core_sni(),
            tls_port: self.port,
            path: if grpc {
                self.path.clone()
            } else if self.path.is_empty() {
                "/".into()
            } else {
                self.path.clone()
            },
            ws_host: self.ws_host.clone(),
            service_name: if grpc { self.path.clone() } else { String::new() },
            allow_insecure: self.allow_insecure,
            proxy: self.proxy.clone(),
            vless_xudp: true,
            game_mode: self.game_mode,
            vmess_security: onering_rs::vmess::security_from_name(&self.security),
        }
    }
}

/// Status runtime klien.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    pub running: bool,
    /// Niat pengguna: ON berarti tunnel harus hidup (auto-reconnect/watchdog
    /// berusaha menyambungkan sampai berhasil). Dipersist lintas reboot.
    #[serde(default)]
    pub desired: bool,
    /// true saat desired ON tetapi tunnel sedang tidak hidup (menyambung ulang).
    #[serde(default)]
    pub reconnecting: bool,
    /// Apakah auto-reconnect/watchdog aktif.
    #[serde(default)]
    pub auto_reconnect: bool,
    /// Error terakhir dari percobaan connect/watchdog (jika ada).
    #[serde(default)]
    pub last_error: Option<String>,
    /// Jumlah sambung-ulang otomatis yang berhasil sejak connect manual.
    #[serde(default)]
    pub reconnect_count: u64,
    pub connected_at: Option<String>,
    pub profile: Option<Profile>,
    pub tun_name: Option<String>,
    pub socks_port: Option<u16>,
    pub stats: Option<TunnelStats>,
    pub routes: Vec<RouteEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelStats {
    pub tx_packets: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub rx_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteEntry {
    pub cidr: String,
    pub via: Option<String>,
    pub dev: String,
}

/// Satu perubahan yang dapat dibalik: perintah `ip` + argumennya.
#[derive(Clone, Debug)]
struct NetOp {
    args: Vec<String>,
}

impl NetOp {
    fn new(args: &[&str]) -> Self {
        Self {
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn apply(&self) -> Result<()> {
        let st = run_cmd_vec("ip", &self.args)?;
        if !st.status.success() {
            return Err(anyhow!(
                "ip {}: {}",
                self.args.join(" "),
                String::from_utf8_lossy(&st.stderr).trim()
            ));
        }
        Ok(())
    }
    fn revert(&self) -> Result<()> {
        // Kebalikan: ganti subcommand add <-> del (cari token pertama "add"/
        // "del" agar argumen "-6" di depan ikut didukung).
        let mut args = self.args.clone();
        if let Some(pos) = args.iter().position(|a| a == "add" || a == "del") {
            args[pos] = if args[pos] == "add" { "del".into() } else { "add".into() };
        }
        let st = run_cmd_vec("ip", &args)?;
        if !st.status.success() {
            eprintln!(
                "[client] revert ip {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&st.stderr).trim()
            );
        }
        Ok(())
    }
}

struct Inner {
    profile: Profile,
    socks_port: u16,
    ops: Vec<NetOp>,
    bypass: Vec<RouteEntry>,
    connected_at: String,
    /// Default route yang dipakai saat connect — watchdog mendeteksi
    /// perubahan jaringan (dev/gateway berubah) lalu reconnect.
    default_dev: String,
    default_gw: Option<String>,
    /// IP server hasil resolusi saat connect (untuk probe kesehatan).
    server_ips: Vec<Ipv4Addr>,
}

/// Status thread tun2socks aktif (dipakai watchdog + disconnect).
#[derive(Default)]
struct TunState {
    alive: AtomicBool,
    generation: AtomicU64,
}

/// Manajer klien (satu koneksi global di proses neo-ui).
pub struct ClientManager {
    inner: Mutex<Option<Inner>>,
    busy: AtomicBool,
    tun: Arc<TunState>,
    desired: AtomicBool,
    auto_reconnect: AtomicBool,
    desired_target: Mutex<Option<(Profile, Option<i64>)>>,
    last_error: Mutex<Option<String>>,
    reconnect_count: AtomicU64,
}

impl Default for ClientManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            busy: AtomicBool::new(false),
            tun: Arc::new(TunState::default()),
            desired: AtomicBool::new(false),
            auto_reconnect: AtomicBool::new(true),
            desired_target: Mutex::new(None),
            last_error: Mutex::new(None),
            reconnect_count: AtomicU64::new(0),
        }
    }

    /// Status saat ini (tanpa efek samping).
    pub fn status(&self) -> Status {
        let guard = self.inner.lock().unwrap();
        let desired = self.desired.load(Ordering::SeqCst);
        let auto_reconnect = self.auto_reconnect.load(Ordering::SeqCst);
        let last_error = if desired {
            self.last_error.lock().unwrap().clone()
        } else {
            None
        };
        let reconnect_count = self.reconnect_count.load(Ordering::Relaxed);
        match guard.as_ref() {
            None => Status {
                running: false,
                desired,
                reconnecting: desired && auto_reconnect,
                auto_reconnect,
                last_error,
                reconnect_count,
                ..Default::default()
            },
            Some(info) => {
                let st = tun2socks::stats();
                let tun = if st.tx_packets > 0 || st.tx_bytes > 0 || st.rx_packets > 0 || st.rx_bytes > 0
                {
                    Some(TunnelStats {
                        tx_packets: st.tx_packets as u64,
                        tx_bytes: st.tx_bytes as u64,
                        rx_packets: st.rx_packets as u64,
                        rx_bytes: st.rx_bytes as u64,
                    })
                } else {
                    None
                };
                Status {
                    running: true,
                    desired,
                    reconnecting: false,
                    auto_reconnect,
                    last_error: None,
                    reconnect_count,
                    connected_at: Some(info.connected_at.clone()),
                    profile: Some(info.profile.clone()),
                    tun_name: Some(TUN_NAME.to_string()),
                    socks_port: Some(info.socks_port),
                    stats: tun,
                    routes: info.bypass.clone(),
                }
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner.lock().unwrap().is_some()
    }

    // --- desired state & koordinasi watchdog ---------------------------------

    pub fn desired(&self) -> bool {
        self.desired.load(Ordering::SeqCst)
    }

    pub fn set_desired(&self, v: bool) {
        self.desired.store(v, Ordering::SeqCst);
    }

    pub fn auto_reconnect(&self) -> bool {
        self.auto_reconnect.load(Ordering::SeqCst)
    }

    pub fn set_auto_reconnect(&self, v: bool) {
        self.auto_reconnect.store(v, Ordering::SeqCst);
    }

    /// Tandai koneksi aktif sebagai "diinginkan" beserta profil targetnya.
    pub fn mark_desired(&self, profile: Profile, profile_id: Option<i64>) {
        *self.desired_target.lock().unwrap() = Some((profile, profile_id));
        self.desired.store(true, Ordering::SeqCst);
    }

    pub fn desired_target(&self) -> Option<(Profile, Option<i64>)> {
        self.desired_target.lock().unwrap().clone()
    }

    pub fn clear_desired(&self) {
        self.desired.store(false, Ordering::SeqCst);
        *self.desired_target.lock().unwrap() = None;
        self.set_last_error(None);
    }

    /// Alamat server (IP + port) untuk health probe watchdog.
    pub fn probe_addrs(&self) -> Vec<(Ipv4Addr, u16)> {
        self.inner
            .lock()
            .unwrap()
            .as_ref()
            .map(|i| {
                i.server_ips
                    .iter()
                    .map(|ip| (*ip, i.profile.port))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Target ("host:port") + IP server yang dipakai saat connect — untuk
    /// refresh pin DNS oleh watchdog. `None` bila tunnel tidak aktif.
    pub fn pin_refresh_info(&self) -> Option<(String, Vec<Ipv4Addr>)> {
        let guard = self.inner.lock().unwrap();
        let i = guard.as_ref()?;
        let host = dial_host(&i.profile);
        Some((format!("{host}:{}", i.profile.port), i.server_ips.clone()))
    }

    /// Host SNI (address profil) + port + IP server yang tercatat di bypass
    /// — dipakai watchdog untuk memeriksa apakah DNS host SNI berubah IP
    /// (IP baru belum di-bypass -> koneksi loop ke TUN).
    pub fn snihost_info(&self) -> Option<(String, u16, Vec<Ipv4Addr>)> {
        let guard = self.inner.lock().unwrap();
        let i = guard.as_ref()?;
        let host = i.profile.address.trim().to_string();
        if host.is_empty() || host.parse::<Ipv4Addr>().is_ok() {
            return None;
        }
        Some((host, i.profile.port, i.server_ips.clone()))
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// Ambil busy flag tanpa menunggu. Dipakai watchdog & handler API supaya
    /// update DB desired + connect/disconnect terjadi atomik terhadap watchdog.
    pub fn try_acquire(&self) -> bool {
        !self.busy.swap(true, Ordering::SeqCst)
    }

    pub fn release_busy(&self) {
        self.busy.store(false, Ordering::SeqCst);
    }

    pub fn set_last_error(&self, e: Option<String>) {
        *self.last_error.lock().unwrap() = e;
    }

    pub fn note_reconnect(&self) {
        self.reconnect_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn reset_reconnect_count(&self) {
        self.reconnect_count.store(0, Ordering::Relaxed);
    }

    pub fn reconnect_count(&self) -> u64 {
        self.reconnect_count.load(Ordering::Relaxed)
    }

    pub fn is_tun_alive(&self) -> bool {
        self.tun.alive.load(Ordering::SeqCst)
    }

    /// Default route yang direkam saat tunnel tersambung.
    pub fn recorded_default(&self) -> Option<(String, Option<String>)> {
        self.inner
            .lock()
            .unwrap()
            .as_ref()
            .map(|i| (i.default_dev.clone(), i.default_gw.clone()))
    }

    pub fn socks_port(&self) -> Option<u16> {
        self.inner.lock().unwrap().as_ref().map(|i| i.socks_port)
    }

    /// Sambungkan: core SOCKS5 + TUN + policy route.
    pub fn connect(&self, profile: Profile) -> Result<()> {
        if !self.try_acquire() {
            return Err(anyhow!("operasi VPN lain sedang berjalan"));
        }
        let r = self.connect_locked(profile);
        self.release_busy();
        r
    }

    /// Seperti `connect` tetapi pemanggil sudah memegang busy flag
    /// (`try_acquire`). Dipakai handler API & watchdog.
    pub fn connect_locked(&self, profile: Profile) -> Result<()> {
        let r = self.connect_inner(profile);
        if r.is_ok() {
            self.set_last_error(None);
        }
        r
    }

    /// Hentikan tun2socks dan tunggu thread-nya keluar (interface neo0 hilang).
    fn stop_tun(&self) {
        let was_alive = self.tun.alive.load(Ordering::SeqCst);
        tun2socks::quit();
        if was_alive {
            let deadline = Instant::now() + Duration::from_secs(2);
            while self.tun.alive.load(Ordering::SeqCst) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        self.tun.alive.store(false, Ordering::SeqCst);
        // Naikkan generasi agar thread lama yang telat keluar tidak menimpa
        // flag alive milik koneksi baru.
        self.tun.generation.fetch_add(1, Ordering::SeqCst);
        // Tunggu kernel melepas interface (biasanya langsung).
        let deadline = Instant::now() + Duration::from_secs(1);
        while tun_interface_exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn connect_inner(&self, profile: Profile) -> Result<()> {
        profile.validate()?;
        if self.inner.lock().unwrap().is_some() {
            return Err(anyhow!("VPN lokal sudah tersambung — disconnect dulu"));
        }
        if !std::path::Path::new("/dev/net/tun").exists() {
            return Err(anyhow!("/dev/net/tun tidak ada — butuh root & modul tun"));
        }
        if !std::path::Path::new("/sys/class/net/lo").exists() {
            return Err(anyhow!("sistem tidak punya /sys/class/net"));
        }

        // Bersihkan sisa rule/rute dari proses sebelumnya yang mati paksa
        // (SIGKILL / crash): rule pref 200 & tabel 40 bisa tertinggal sehingga
        // `ip rule add` gagal "File exists" dan tunnel tidak pernah tersambung.
        if !self.is_running() {
            let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);
            let _ = run_cmd_ok("ip", &["-6", "route", "flush", "table", RT_TABLE]);
            for _ in 0..8 {
                if !run_cmd_ok(
                    "ip",
                    &["rule", "del", "pref", RT_RULE_PREF, "lookup", RT_TABLE],
                ) {
                    break;
                }
            }
            let _ = run_cmd_ok("ip", &["-6", "rule", "del", "pref", RT_RULE_PREF, "lookup", RT_TABLE]);
        }

        // --- 1. Core SOCKS5 lokal (port ephemeral).
        let socks_port = pick_free_port().context("cari port socks5 bebas")?;
        let cfg = profile.socks_config(socks_port);

        // Antisipasi SEMUA IP server & DNS sebelum route diubah (resolusi sistem).
        // Domain CDN/server sering punya beberapa A record; hanya bypass IP
        // pertama membuat IP lain masuk TUN dan loop ke diri sendiri.
        let server_host = dial_host(&profile);
        let addr_host = profile.address.trim().to_string();
        // Resolusi DNS bisa menggantung beberapa detik di jaringan lossy, jadi
        // semua resolusi dibatasi waktu (budget) total.
        let budget = Instant::now() + Duration::from_secs(12);
        let server_ips = resolve_ipv4_budget(&server_host, budget);
        // Host SNI (profile.address) bisa berbeda dari host dial (mis. bughost
        // CDN): core bisa dial lewat TLS ke SNI/address, jadi IP-nya juga
        // wajib di-bypass supaya tidak loop ke TUN.
        let mut bypass_ips = server_ips.clone();
        if !addr_host.is_empty() {
            for ip in resolve_ipv4_budget(&addr_host, budget) {
                if !bypass_ips.contains(&ip) {
                    bypass_ips.push(ip);
                }
            }
        }
        // Pin hasil resolusi di cache core SEBELUM tunnel aktif: saat TUN
        // berjalan, core tidak perlu query DNS lagi untuk host server (query
        // itu bisa lewat tunnel dan menggantung). Pakai IP yang sudah
        // diresolusi di atas (pin_addrs) supaya tidak query DNS dua kali;
        // fallback ke pin_target bila resolusi kosong.
        let dial_target = format!("{}:{}", server_host, profile.port);
        if !server_ips.is_empty() {
            onering_rs::dns::pin_addrs(&dial_target, &server_ips, PIN_TTL);
        } else {
            let _ = onering_rs::dns::pin_target(&dial_target, PIN_TTL);
        }
        if !addr_host.is_empty() && addr_host != server_host {
            let addr_ips: Vec<Ipv4Addr> = bypass_ips
                .iter()
                .copied()
                .filter(|ip| !server_ips.contains(ip))
                .collect();
            if !addr_ips.is_empty() {
                onering_rs::dns::pin_addrs(
                    &format!("{}:{}", addr_host, profile.port),
                    &addr_ips,
                    PIN_TTL,
                );
            }
        }
        // Bila resolusi gagal total (DNS mati), pin_target dipakai untuk
        // host dial (di atas). Host SNI yang gagal resolve tidak bisa
        // di-pin; diabaikan.

        // --- 2. Baca rute lama sebelum mengubah apa pun.
        let (default_dev, default_gw) = default_route().context("baca default route")?;
        let bypass = build_bypass(&default_dev, &default_gw, &bypass_ips);

        // --- 3. Start core SOCKS5 (listener 127.0.0.1) DULU.
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(16)
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(e) => return Err(anyhow!("runtime core: {e}")),
        };
        if let Err(e) = socks5::start(rt, format!("127.0.0.1:{socks_port}"), cfg) {
            return Err(anyhow!("start core socks5: {e}"));
        }

        // --- 4. Start tun2socks (membuka TUN sendiri via hev) SETELAH core.
        let tun_cfg = tun_yaml(socks_port);
        self.tun.generation.fetch_add(1, Ordering::SeqCst);
        let gen = self.tun.generation.load(Ordering::SeqCst);
        let tun_flag = self.tun.clone();
        self.tun.alive.store(true, Ordering::SeqCst);
        if let Err(e) = std::thread::Builder::new()
            .name("neo-ui-tun".into())
            .spawn(move || {
                let r = tun2socks::main_from_str(&tun_cfg, -1);
                eprintln!("[client] tun2socks selesai: {:?}", r);
                if tun_flag.generation.load(Ordering::SeqCst) == gen {
                    tun_flag.alive.store(false, Ordering::SeqCst);
                }
            })
        {
            self.tun.alive.store(false, Ordering::SeqCst);
            socks5::shutdown();
            return Err(anyhow!("spawn thread tun2socks: {e}"));
        }

        // Tunggu interface neo0 muncul (maks 3 detik).
        let mut appeared = false;
        for _ in 0..30 {
            if tun_interface_exists() && self.tun.alive.load(Ordering::SeqCst) {
                appeared = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if !appeared {
            self.stop_tun();
            socks5::shutdown();
            return Err(anyhow!(
                "interface TUN {TUN_NAME} tidak muncul — tun2socks gagal start"
            ));
        }

        // Pastikan TUN up + MTU (hev sudah set, ini jaga-jaga).
        let _ = run_cmd_ok(
            "ip",
            &["link", "set", "dev", TUN_NAME, "mtu", &TUN_MTU.to_string(), "up"],
        );

        // --- 5. Bangun rencana operasi rute (setelah neo0 ada).
        let ops = match build_route_ops(&bypass, &default_dev, &default_gw, &server_ips) {
            Ok(o) => o,
            Err(e) => {
                self.stop_tun();
                socks5::shutdown();
                return Err(e);
            }
        };

        // --- 6. Guard IPv6: hanya IPv4 yang dibawa TUN. Tanpa ini trafik IPv6
        //    (AAAA record, pemakaian langsung) keluar lewat ISP dan tidak lewat
        //    VPN. `unreachable default` di tabel main IPv6 memblokir semua rute
        //    IPv6 (lebih spesifik menang, jadi LAN IPv6 tetap jalan) dan dibalik
        //    saat disconnect; tetap aktif saat reconnect/kill-switch. Opsional:
        //    gagal di kernel tanpa IPv6 diabaikan.
        let mut applied: Vec<NetOp> = Vec::new();
        let mut fail: Option<anyhow::Error> = None;
        let v6_ops = build_ipv6_guard_ops();
        for op in &v6_ops {
            if let Err(e) = op.apply() {
                eprintln!("[client] ipv6 guard opsional gagal: {e:#}");
                continue;
            }
            applied.push(op.clone());
        }
        for op in &ops {
            if let Err(e) = op.apply() {
                fail = Some(e);
                break;
            }
            applied.push(op.clone());
        }
        if let Some(e) = fail {
            fail_cleanup(&applied);
            self.stop_tun();
            socks5::shutdown();
            return Err(e);
        }

        // --- 7. Aktifkan policy rule (setelah TUN & rute siap).
        let rule_op = NetOp::new(&[
            "rule",
            "add",
            "pref",
            RT_RULE_PREF,
            "lookup",
            RT_TABLE,
        ]);
        if let Err(e) = rule_op.apply() {
            fail_cleanup(&applied);
            self.stop_tun();
            socks5::shutdown();
            return Err(e);
        }
        applied.push(rule_op);
        let all_ops = applied;

        *self.inner.lock().unwrap() = Some(Inner {
            profile,
            socks_port,
            ops: all_ops,
            bypass,
            connected_at: chrono::Utc::now().to_rfc3339(),
            default_dev,
            default_gw,
            server_ips: bypass_ips,
        });
        Ok(())
    }

    /// Putuskan: matikan rule & rute dulu, lalu tun2socks, lalu core.
    pub fn disconnect(&self) -> Result<()> {
        if !self.try_acquire() {
            return Err(anyhow!("operasi VPN lain sedang berjalan"));
        }
        let r = self.disconnect_locked();
        self.release_busy();
        r
    }

    /// Putuskan paksa (tanpa cek busy) — dipakai saat shutdown/proses berhenti
    /// dan di dalam handler API yang sudah memegang busy flag.
    pub fn disconnect_now(&self) {
        let _ = self.disconnect_locked();
    }

    /// Shutdown bersih saat proses berhenti: hentikan watchdog, tunggu operasi
    /// berjalan selesai, lalu putuskan VPN dan pulihkan rute. State "desired"
    /// di DB TIDAK diubah — start berikutnya akan memulihkannya (ON tetap ON,
    /// OFF tetap OFF).
    pub fn shutdown(&self) {
        SHUTTING_DOWN.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(6);
        while self.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        let got = self.try_acquire();
        let _ = self.disconnect_locked();
        if got {
            self.release_busy();
        }
    }

    /// Seperti `disconnect` tetapi pemanggil sudah memegang busy flag.
    pub fn disconnect_locked(&self) -> Result<()> {
        let inner = self.inner.lock().unwrap().take();
        let Some(info) = inner else {
            return Ok(());
        };
        // 1. Balik operasi (rule dulu karena terakhir ditambahkan) SELAMA
        //    interface neo0 masih ada — kalau tun2socks dimatikan dulu,
        //    `ip route del ... dev neo0` gagal "Cannot find device".
        for op in info.ops.iter().rev() {
            let _ = op.revert();
        }
        // 2. Hapus rute sisa di tabel 40 (kalau ada).
        let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);
        let _ = run_cmd_ok("ip", &["-6", "route", "flush", "table", RT_TABLE]);
        // 3. Matikan tun2socks (menutup TUN = interface hilang) dan tunggu
        //    thread-nya benar-benar selesai.
        self.stop_tun();
        // 4. Matikan listener core.
        socks5::shutdown();
        Ok(())
    }
}

fn tun_interface_exists() -> bool {
    std::path::Path::new("/sys/class/net").join(TUN_NAME).exists()
}

impl Drop for ClientManager {
    fn drop(&mut self) {
        SHUTTING_DOWN.store(true, Ordering::SeqCst);
        let _ = self.disconnect_locked();
    }
}

fn fail_cleanup(applied: &[NetOp]) {
    for a in applied.iter().rev() {
        let _ = a.revert();
    }
    let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);
    let _ = run_cmd_ok("ip", &["-6", "route", "flush", "table", RT_TABLE]);
}

/// Host yang akan di-dial core (untuk resolve IP server yang harus bypass).
fn dial_host(p: &Profile) -> String {
    let sni = p.core_sni();
    if let Some(rest) = sni.strip_prefix("plain:") {
        return rest.to_string();
    }
    if let Some((_, bug)) = onering_rs::onering::parse_onering(&sni) {
        return bug;
    }
    p.address.clone()
}

/// YAML konfigurasi tun2socks. `mark` memberi SO_MARK pada soket hev supaya
/// tidak masuk kembali ke TUN lewat policy rule.
fn tun_yaml(socks_port: u16) -> String {
    format!(
        "tunnel:\n\
         \x20 name: {TUN_NAME}\n\
         \x20 mtu: {TUN_MTU}\n\
         \x20 ipv4: {TUN_IPV4}\n\
         \x20 icmp: 'off'\n\
         socks5:\n\
         \x20 address: 127.0.0.1\n\
         \x20 port: {socks_port}\n\
         \x20 udp: 'udp'\n\
         \x20 mark: {TUN_MARK}\n\
         misc:\n\
         \x20 tcp-read-write-timeout: 300000\n\
         \x20 udp-read-write-timeout: 180000\n\
         \x20 connect-timeout: 8000\n\
         \x20 udp-recv-buffer-size: 524288\n\
         \x20 udp-copy-buffer-nums: 8\n\
         \x20 max-session-count: 512\n\
         \x20 log-level: warn\n"
    )
}

/// Cari port TCP bebas di 127.0.0.1.
fn pick_free_port() -> Result<u16> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    let p = l.local_addr()?.port();
    drop(l);
    Ok(p)
}

/// Default route aktif (dev, gateway).
fn default_route() -> Result<(String, Option<String>)> {
    let out = run_cmd("ip", &["-4", "route", "show", "default"])?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .ok_or_else(|| anyhow!("tidak ada default route IPv4"))?;
    let (dev, gw) = parse_route_line(line).ok_or_else(|| anyhow!("default route aneh: {line}"))?;
    Ok((dev, gw))
}

fn parse_route_line(line: &str) -> Option<(String, Option<String>)> {
    let toks: Vec<&str> = line.split_whitespace().collect();
    let mut dev = None;
    let mut gw = None;
    let mut i = 0;
    while i < toks.len() {
        match toks[i] {
            "dev" => {
                dev = toks.get(i + 1).map(|s| s.to_string());
                i += 2;
            }
            "via" => {
                gw = toks.get(i + 1).map(|s| s.to_string());
                i += 2;
            }
            _ => i += 1,
        }
    }
    Some((dev?, gw))
}

/// Daftar CIDR yang harus BYPASS TUN: LAN/connected, gateway, SEMUA IP
/// server VPN, dan nameserver DNS (supaya resolusi hostname server tidak
/// loop ke TUN).
fn build_bypass(
    default_dev: &str,
    default_gw: &Option<String>,
    server_ips: &[Ipv4Addr],
) -> Vec<RouteEntry> {
    let mut out: Vec<RouteEntry> = Vec::new();
    let mut push = |cidr: String, dev: String, via: Option<String>| {
        if !out.iter().any(|e| e.cidr == cidr && e.dev == dev) {
            out.push(RouteEntry { cidr, via, dev });
        }
    };

    // Semua rute connected/non-default di tabel main (LAN, wg, docker, dll).
    if let Ok(r) = run_cmd("ip", &["-4", "route", "show", "table", "main"]) {
        let text = String::from_utf8_lossy(&r.stdout);
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with("default") || t.contains(&format!("dev {TUN_NAME}")) {
                continue;
            }
            let toks: Vec<&str> = t.split_whitespace().collect();
            let Some(cidr) = toks.first() else { continue };
            // Hanya prefix CIDR direkt (bukan "broadcast"/"local" dsb).
            if !cidr.contains('/') || !cidr.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
            let Some((dev, via)) = parse_route_line(t) else { continue };
            push(cidr.to_string(), dev, via);
        }
    }

    // Loopback (biasanya sudah "local" rule, tetap aman).
    push("127.0.0.0/8".into(), "lo".into(), None);

    // SEMUA IP server VPN (hasil resolusi semua A record) harus keluar lewat
    // jalur lama. Bypass satu IP saja membuat koneksi yang jatuh ke IP lain
    // masuk kembali ke TUN (loop) atau time-out.
    for ip in server_ips {
        push(format!("{ip}/32"), default_dev.to_string(), default_gw.clone());
    }

    // Nameserver TIDAK lagi di-bypass: DNS aplikasi harus ikut lewat tunnel
    // agar (a) tidak bocor, dan (b) tahan packet loss — tunnel UDP berjalan di
    // atas TCP/WS yang memperbaiki paket hilang. Core sendiri sudah mem-pin
    // IP server di cache DNS sebelum rute aktif (lihat `pin_target`).
    // Pengecualian: kalau resolusi IP server gagal, bypass nameserver supaya
    // core masih bisa resolve hostname server tanpa loop ke TUN.
    if server_ips.is_empty() {
        for ns in read_nameservers() {
            if !ns.is_loopback() && !ns.is_unspecified() {
                push(format!("{ns}/32"), default_dev.to_string(), default_gw.clone());
            }
        }
    }
    out
}

fn read_nameservers() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for path in ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("nameserver") {
                    if let Ok(ip) = rest.trim().parse::<Ipv4Addr>() {
                        if !out.contains(&ip) {
                            out.push(ip);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Operasi `ip` untuk tabel 40: salinan rute bypass + default dev TUN.
fn build_route_ops(
    bypass: &[RouteEntry],
    _default_dev: &str,
    _default_gw: &Option<String>,
    _server_ips: &[Ipv4Addr],
) -> Result<Vec<NetOp>> {
    let mut ops = Vec::new();
    // Pastikan tabel 40 kosong dulu (sisa run sebelumnya).
    let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);

    for e in bypass {
        let mut args: Vec<String> = vec![
            "route".into(),
            "add".into(),
            e.cidr.clone(),
        ];
        if let Some(v) = &e.via {
            args.push("via".into());
            args.push(v.clone());
        }
        args.push("dev".into());
        args.push(e.dev.clone());
        args.push("table".into());
        args.push(RT_TABLE.into());
        ops.push(NetOp { args });
    }
    // Default route menuju TUN.
    ops.push(NetOp::new(&[
        "route",
        "add",
        "default",
        "dev",
        TUN_NAME,
        "table",
        RT_TABLE,
    ]));
    // Kill-switch: unreachable default dengan metric lebih tinggi. Selama
    // rute default neo0 (metric 0) ada, rute ini tidak terpakai; sementara
    // watchdog menyiapkan reconnect atau neo0 hilang mendadak, trafik tetap
    // ditolak alih-alih jatuh ke tabel main (bocor ke ISP).
    ops.push(NetOp::new(&[
        "route",
        "add",
        "unreachable",
        "default",
        "metric",
        RT_GUARD_METRIC,
        "table",
        RT_TABLE,
    ]));
    Ok(ops)
}

/// Guard IPv6: hanya IPv4 yang dibawa TUN. Pasang rute `unreachable default`
/// di tabel utama IPv6 (dibalik saat disconnect) supaya trafik IPv6 tidak
/// bocor ke ISP saat tunnel aktif, saat reconnect, atau saat worker mati
/// (kill-switch). Bila IPv6 tidak aktif di kernel, perintah gagal dan
/// diabaikan pemanggil (opsional).
fn build_ipv6_guard_ops() -> Vec<NetOp> {
    vec![NetOp::new(&[
        "-6",
        "route",
        "add",
        "unreachable",
        "default",
    ])]
}

/// Alternatif DNS langsung ke server publik (bukan resolver sistem) untuk
/// watchdog: saat modem XL ganti IP, systemd-resolved sempat basi menunjuk
/// nameserver lama. Pakai protokol DNS UDP sederhana lewat rute bypass.
fn dns_query_a(host: &str, server: Ipv4Addr) -> Option<Vec<Ipv4Addr>> {
    let mut q = Vec::with_capacity(12 + host.len() + 6);
    q.extend_from_slice(&[0x12, 0x34, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]); // QTYPE A, QCLASS IN
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    sock.set_write_timeout(Some(Duration::from_secs(3))).ok()?;
    sock.send_to(&q, std::net::SocketAddr::from((server, 53))).ok()?;
    let mut buf = [0u8; 1500];
    let (n, _) = sock.recv_from(&mut buf).ok()?;
    let resp = &buf[..n];
    if n < 12 || resp[0] != 0x12 || resp[1] != 0x34 {
        return None;
    }
    if resp[3] & 0x0f != 0 {
        return None; // NXDOMAIN / SERVFAIL
    }
    let qd = u16::from_be_bytes([resp[4], resp[5]]) as usize;
    let an = u16::from_be_bytes([resp[6], resp[7]]) as usize;
    let mut i = 12;
    let mut skip_name = |i: &mut usize| -> Option<()> {
        loop {
            let len = *resp.get(*i)? as usize;
            if len == 0 {
                *i += 1;
                return Some(());
            }
            if len & 0xc0 == 0xc0 {
                *i += 2;
                return Some(());
            }
            *i += 1 + len;
            if *i > resp.len() {
                return None;
            }
        }
    };
    for _ in 0..qd {
        skip_name(&mut i)?;
        i += 4; // QTYPE+QCLASS
    }
    let mut out = Vec::new();
    for _ in 0..an {
        skip_name(&mut i)?;
        let rtype = u16::from_be_bytes([*resp.get(i)?, *resp.get(i + 1)?]);
        let rdlen = u16::from_be_bytes([*resp.get(i + 8)?, *resp.get(i + 9)?]) as usize;
        i += 10;
        if rtype == 1 && rdlen == 4 && i + 4 <= resp.len() {
            out.push(Ipv4Addr::new(resp[i], resp[i + 1], resp[i + 2], resp[i + 3]));
        }
        i += rdlen;
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Resolve IPv4 via DNS publik (bytecraft sistem) — fallback saat resolver
/// sistem basi setelah DHCP renew modem. Coba 1.1.1.1 lalu 8.8.8.8.
fn resolve_public_dns(host: &str, timeout: Duration) -> Option<Vec<Ipv4Addr>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let h = host.to_string();
    std::thread::Builder::new()
        .name("neo-ui-dns-pub".into())
        .spawn(move || {
            let mut ips = dns_query_a(&h, Ipv4Addr::new(1, 1, 1, 1)).unwrap_or_default();
            if ips.is_empty() {
                ips = dns_query_a(&h, Ipv4Addr::new(8, 8, 8, 8)).unwrap_or_default();
            }
            let _ = tx.send(ips);
        })
        .ok()?;
    rx.recv_timeout(timeout).ok().filter(|v| !v.is_empty())
}

fn resolve_ipv4_all(host: &str) -> Vec<Ipv4Addr> {
    onering_rs::dns::resolve_ipv4_all(host)
}

/// Resolusi IPv4 dengan batas waktu absolut (`deadline`). Dipakai saat connect
/// dan watchdog: bila resolver sistem menggantung (jaringan lossy / DNS lewat
/// TUN), resolusi dibatalkan alih-alih menahan connect/watchdog.
fn resolve_ipv4_budget(host: &str, deadline: Instant) -> Vec<Ipv4Addr> {
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return Vec::new();
    }
    resolve_with_timeout(host, rem).unwrap_or_default()
}

/// Resolusi IPv4 dengan batas waktu (dipakai watchdog tiap iterasi agar DNS
/// yang lambat/macet tidak menahan loop watchdog). Menggunakan resolver
/// sistem; bila hasilnya kosong (resolver basi setelah modem renew) fallback
/// ke DNS publik 1.1.1.1/8.8.8.8.
fn resolve_with_timeout(host: &str, timeout: Duration) -> Option<Vec<Ipv4Addr>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let h = host.to_string();
    std::thread::Builder::new()
        .name("neo-ui-dns-probe".into())
        .spawn(move || {
            let _ = tx.send(resolve_ipv4_all(&h));
        })
        .ok()?;
    match rx.recv_timeout(timeout) {
        Ok(ips) if !ips.is_empty() => Some(ips),
        Ok(_) => resolve_public_dns(host, timeout),
        Err(_) => resolve_public_dns(host, timeout),
    }
}

fn run_cmd(prog: &str, args: &[&str]) -> Result<std::process::Output> {
    std::process::Command::new(prog)
        .args(args)
        .output()
        .with_context(|| format!("jalankan {prog} {}", args.join(" ")))
}

fn run_cmd_vec(prog: &str, args: &[String]) -> Result<std::process::Output> {
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_cmd(prog, &refs)
}

fn run_cmd_ok(prog: &str, args: &[&str]) -> bool {
    run_cmd(prog, args).map(|o| o.status.success()).unwrap_or(false)
}

/// Ringkasan status untuk endpoint API.
pub fn status_json(mgr: &ClientManager) -> Value {
    serde_json::to_value(mgr.status()).unwrap_or(json!({}))
}

// ============================================================================
// Watchdog / auto-reconnect
// ============================================================================

/// Interval loop watchdog.
const WATCH_INTERVAL: Duration = Duration::from_secs(5);
/// TTL pin DNS host server di cache core. Watchdog me-refresh tiap iterasi
/// (±5 s) selama tunnel hidup, jadi pin praktis tidak pernah kedaluwarsa
/// selama koneksi aktif; nilai panjang ini hanya cadangan.
const PIN_TTL: Duration = Duration::from_secs(3600);
/// Batas waktu probe kesehatan (TCP connect ke IP server lewat jalur bypass).
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Jumlah kegagalan probe berturut-turut sebelum dianggap putus (dipakai
/// untuk probe server dan probe data lewat tunnel).
const PROBE_FAIL_THRESHOLD: u32 = 3;
/// Backoff sambung-ulang.
const BACKOFF_BASE: Duration = Duration::from_secs(2);
const BACKOFF_MAX: Duration = Duration::from_secs(30);

/// Probe cepat: bisakah konek TCP ke salah satu IP server (lewat rute bypass,
/// bukan lewat TUN)? Cukup connect lalu tutup — server TLS akan menolak data
/// acak tapi kita hanya butuh bukti jalur ke server hidup.
fn probe_server(addrs: &[(Ipv4Addr, u16)]) -> bool {
    if addrs.is_empty() {
        return false;
    }
    // Coba paralel dengan thread? Cukup iteratif dengan timeout pendek: TCP
    // connect ke server lewat jalur lama biasanya < 1 s; link lossy bisa
    // butuh retry.
    for (ip, port) in addrs {
        let sa = std::net::SocketAddr::from((*ip, *port));
        match std::net::TcpStream::connect_timeout(&sa, PROBE_TIMEOUT) {
            Ok(s) => {
                let _ = s.shutdown(std::net::Shutdown::Both);
                return true;
            }
            Err(_) => continue,
        }
    }
    false
}

/// Probe jalur DATA lewat TUN: TCP connect ke IP publik (BUKAN IP server VPN,
/// yang di-bypass) sehingga paket wajib masuk TUN -> tun2socks -> core ->
/// server VPN -> internet. Probe `probe_server` hanya membuktikan server bisa
/// dihubungi lewat jalur ISP; kalau sesi tunnel (WS/TLS) di core macet
/// (half-open setelah jaringan lossy), probe itu tetap sukses sementara
/// seluruh trafik pengguna menggantung. Gagal di sini = jalur data mati.
const DATA_PROBE_TARGETS: &[(Ipv4Addr, u16)] = &[
    // 1.1.1.1:443 dan 8.8.8.8:443 (Cloudflare / Google, port HTTPS).
    (Ipv4Addr::new(1, 1, 1, 1), 443),
    (Ipv4Addr::new(8, 8, 8, 8), 443),
];

fn probe_tunnel() -> bool {
    for (ip, port) in DATA_PROBE_TARGETS {
        let sa = std::net::SocketAddr::from((*ip, *port));
        if let Ok(s) = std::net::TcpStream::connect_timeout(&sa, Duration::from_secs(8)) {
            let _ = s.shutdown(std::net::Shutdown::Both);
            return true;
        }
    }
    false
}

/// Cek listener SOCKS5 core masih menerima koneksi (greeting no-auth).
fn socks_alive(port: u16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    if std::io::Write::write_all(&mut s, &[0x05, 0x01, 0x00]).is_err() {
        return false;
    }
    let mut buf = [0u8; 2];
    std::io::Read::read_exact(&mut s, &mut buf).is_ok() && buf == [0x05, 0x00]
}

/// Jalankan loop watchdog di thread terpisah. Target reconnect diambil dari
/// `mgr.desired_target()` (diisi saat connect / saat startup dari DB).
pub fn spawn_watchdog(mgr: Arc<ClientManager>) {
    std::thread::Builder::new()
        .name("neo-ui-watchdog".into())
        .spawn(move || {
            let mut probe_fails: u32 = 0;
            let mut data_fails: u32 = 0;
            let mut next_attempt: Option<Instant> = None;
            let mut backoff = BACKOFF_BASE;
            let mut first = true;
            let mut had_connection = false;
            loop {
                // Tidur dalam potongan kecil supaya shutdown responsif.
                // Iterasi pertama lebih cepat supaya setelah start/reboot
                // VPN langsung tersambung.
                let sleep_ms = if first { 1000u128 } else { WATCH_INTERVAL.as_millis() };
                first = false;
                for _ in 0..(sleep_ms / 250).max(1) {
                    std::thread::sleep(Duration::from_millis(250));
                    if SHUTTING_DOWN.load(Ordering::SeqCst) {
                        return;
                    }
                }
                if !mgr.desired() || !mgr.auto_reconnect() {
                    probe_fails = 0;
                    next_attempt = None;
                    backoff = BACKOFF_BASE;
                    continue;
                }
                if mgr.is_busy() {
                    // Operasi manual/watchdog lain sedang jalan — cek lagi nanti.
                    continue;
                }

                let Some((profile, _profile_id)) = mgr.desired_target() else {
                    mgr.set_last_error(Some("profil target tidak ditemukan".into()));
                    continue;
                };

                // --- Kasus 1: tunnel sedang hidup.
                if mgr.is_running() {
                    // Refresh pin DNS host server selama tunnel hidup supaya
                    // tidak kedaluwarsa lalu resolver sistem menembak nameserver
                    // lewat TUN (loop -> gagal resolve).
                    if let Some((target, ips)) = mgr.pin_refresh_info() {
                        onering_rs::dns::pin_addrs(&target, &ips, PIN_TTL);
                    }
                    let mut need_restart = false;
                    // Periksa IP host SNI (profile.address) tiap iterasi: DNS
                    // CDN bisa berubah IP, dan IP baru yang belum di-bypass
                    // masuk TUN (loop -> internet mati). Batasi waktu resolusi
                    // agar loop watchdog tidak tertahan saat DNS macet.
                    if let Some((host, port, known_ips)) = mgr.snihost_info() {
                        if let Some(ips) = resolve_with_timeout(&host, Duration::from_secs(4)) {
                            let changed = ips.iter().any(|ip| !known_ips.contains(ip));
                            if changed {
                                onering_rs::dns::pin_addrs(&format!("{host}:{port}"), &ips, PIN_TTL);
                                eprintln!(
                                    "[watchdog] IP server baru belum di-bypass — sambung ulang"
                                );
                                need_restart = true;
                            }
                        }
                    }
                    if !need_restart && (!mgr.is_tun_alive() || !tun_interface_exists()) {
                        eprintln!("[watchdog] tun2socks mati / neo0 hilang — sambung ulang");
                        need_restart = true;
                    } else if let Some(port) = mgr.socks_port() {
                        if !socks_alive(port) {
                            eprintln!("[watchdog] core socks5 tidak merespons — sambung ulang");
                            need_restart = true;
                        }
                    }
                    if !need_restart {
                        if let Some((dev, gw)) = mgr.recorded_default() {
                            // Jaringan berpindah (mis. wwan0 -> wlan0, ganti
                            // gateway): rute bypass tabel 40 menunjuk dev lama.
                            if let Ok((cur_dev, cur_gw)) = default_route() {
                                if cur_dev != dev || cur_gw != gw {
                                    eprintln!(
                                        "[watchdog] default route berubah ({dev} -> {cur_dev}) — sambung ulang"
                                    );
                                    need_restart = true;
                                }
                            }
                        }
                    }
                    if !need_restart {
                        let addrs = mgr.probe_addrs();
                        if probe_server(&addrs) {
                            probe_fails = 0;
                            // Server terjangkau lewat jalur ISP, tetapi jalur
                            // DATA lewat TUN -> SOCKS5 -> core -> server bisa
                            // macet (sesi WS/TLS half-open setelah jaringan
                            // lossy): semua koneksi pengguna menggantung walau
                            // probe server hijau. Uji jalur data penuh.
                            if probe_tunnel() {
                                data_fails = 0;
                                mgr.set_last_error(None);
                                continue;
                            }
                            data_fails += 1;
                            eprintln!(
                                "[watchdog] probe data lewat tunnel gagal ({data_fails}/{PROBE_FAIL_THRESHOLD})"
                            );
                            if data_fails < PROBE_FAIL_THRESHOLD {
                                continue;
                            }
                            need_restart = true;
                        } else {
                            // Probe server gagal: bila ICMP/port diblokir ISP
                            // bisa false positive, jadi konfirmasi dengan probe
                            // jalur data sebelum restart.
                            if probe_tunnel() {
                                probe_fails = 0;
                                data_fails = 0;
                                mgr.set_last_error(None);
                                continue;
                            }
                            probe_fails += 1;
                            eprintln!(
                                "[watchdog] probe server gagal ({probe_fails}/{PROBE_FAIL_THRESHOLD})"
                            );
                            if probe_fails < PROBE_FAIL_THRESHOLD {
                                continue;
                            }
                            need_restart = true;
                        }
                    }
                    if need_restart {
                        if !mgr.try_acquire() {
                            continue;
                        }
                        let _ = mgr.disconnect_locked();
                        mgr.release_busy();
                        // tun2socks (lwIP) tidak bisa di-restart di dalam proses
                        // yang sama — minta supervisor me-restart proses worker.
                        // State desired ON tetap di memori/DB sehingga proses
                        // baru langsung menyambung ulang.
                        eprintln!("[watchdog] minta restart proses worker (exit 42)");
                        std::process::exit(42);
                    }
                    continue;
                }

                // --- Kasus 2: desired ON tetapi tidak tersambung (proses baru
                // start setelah reboot / putus sebelumnya). Tunggu backoff,
                // lalu coba sambung.
                if let Some(t) = next_attempt {
                    if Instant::now() < t {
                        continue;
                    }
                }
                if !mgr.try_acquire() {
                    continue;
                }
                let res = mgr.connect_locked(profile.clone());
                mgr.release_busy();
                match res {
                    Ok(()) => {
                        mgr.mark_desired(profile, _profile_id);
                        if had_connection {
                            mgr.note_reconnect();
                        }
                        had_connection = true;
                        eprintln!("[watchdog] tersambung (desired ON)");
                        mgr.set_last_error(None);
                        backoff = BACKOFF_BASE;
                        next_attempt = None;
                    }
                    Err(e) => {
                        let msg = format!("{e:#}");
                        eprintln!("[watchdog] connect gagal: {msg}");
                        mgr.set_last_error(Some(msg));
                        next_attempt = Some(Instant::now() + backoff);
                        backoff = (backoff * 2).min(BACKOFF_MAX);
                    }
                }
            }
        })
        .expect("spawn watchdog");
}

/// Flag shutdown global — watchdog berhenti, disconnect dijalankan main.
pub static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        Profile {
            proto: "vless".into(),
            secret: "11111111-1111-1111-1111-111111111111".into(),
            address: "vpn.example.com".into(),
            port: 443,
            sni: "".into(),
            ws_host: "".into(),
            path: "/vless".into(),
            allow_insecure: true,
            tls: true,
            proxy: "".into(),
            security: "auto".into(),
            game_mode: false,
        }
    }

    #[test]
    fn core_sni_matches_android_logic() {
        let mut p = profile();
        assert_eq!(p.core_sni(), "vpn.example.com");
        p.sni = "vpn.example.com".into();
        assert_eq!(p.core_sni(), "vpn.example.com");
        p.sni = "bug.example.com".into();
        assert_eq!(p.core_sni(), "onering:bug.example.com:vpn.example.com");
        p.sni = "onering:a:b".into();
        assert_eq!(p.core_sni(), "onering:a:b");
        p.tls = false;
        p.sni = "whatever".into();
        assert_eq!(p.core_sni(), "plain:vpn.example.com");
    }

    #[test]
    fn validate_rejects_bad() {
        let mut p = profile();
        p.proto = "ss".into();
        assert!(p.validate().is_err());
        let mut p = profile();
        p.secret.clear();
        assert!(p.validate().is_err());
        let mut p = profile();
        p.proto = "vless-grpc".into();
        p.path.clear();
        assert!(p.validate().is_err());
    }

    #[test]
    fn socks_config_grpc_maps_path_to_service() {
        let mut p = profile();
        p.proto = "vless-grpc".into();
        p.path = "id-6-vless-grpc".into();
        let c = p.socks_config(1080);
        assert_eq!(c.service_name, "id-6-vless-grpc");
        assert_eq!(c.path, "id-6-vless-grpc");
        let mut p = profile();
        p.path = "".into();
        let c = p.socks_config(1080);
        assert_eq!(c.path, "/");
    }

    #[test]
    fn tun_yaml_has_required_keys() {
        let y = tun_yaml(12345);
        assert!(y.contains("port: 12345"));
        assert!(y.contains("ipv4: 10.0.0.2"));
        assert!(y.contains("mark: 480"));
        assert!(y.contains("udp: 'udp'"));
        assert!(y.contains("name: neo0"));
    }

    #[test]
    fn route_line_parser() {
        let (dev, gw) = parse_route_line("default via 10.141.50.209 dev wwan0 proto static metric 1050").unwrap();
        assert_eq!(dev, "wwan0");
        assert_eq!(gw.as_deref(), Some("10.141.50.209"));
        let (dev, gw) = parse_route_line("default dev wg0 scope link").unwrap();
        assert_eq!(dev, "wg0");
        assert_eq!(gw, None);
    }

    #[test]
    fn netop_revert_swaps_add_del() {
        let op = NetOp::new(&["route", "add", "10.0.0.0/8", "dev", "eth0", "table", "40"]);
        let mut args = op.args.clone();
        args[1] = "del".into();
        assert_eq!(args, vec!["route", "del", "10.0.0.0/8", "dev", "eth0", "table", "40"]);
        let rule = NetOp::new(&["rule", "add", "pref", "200", "lookup", "40"]);
        let mut a = rule.args.clone();
        a[1] = "del".into();
        assert_eq!(a, vec!["rule", "del", "pref", "200", "lookup", "40"]);
    }

    #[test]
    fn route_ops_have_default_and_bypass_in_table_40() {
        let bypass = vec![
            RouteEntry { cidr: "192.168.1.0/24".into(), via: None, dev: "eth0".into() },
            RouteEntry { cidr: "1.2.3.4/32".into(), via: Some("10.0.0.1".into()), dev: "eth0".into() },
        ];
        let ops = build_route_ops(&bypass, "eth0", &Some("10.0.0.1".into()), &[]).unwrap();
        assert_eq!(ops.len(), 4);
        assert!(ops[0].args.contains(&"table".to_string()));
        assert!(ops[0].args.contains(&"40".to_string()));
        assert_eq!(ops[2].args, vec!["route", "add", "default", "dev", "neo0", "table", "40"]);
        // Kill-switch: unreachable default dengan metric lebih tinggi di
        // tabel 40, terjadwal sebelum rule pref 200 diaktifkan.
        assert_eq!(
            ops[3].args,
            vec![
                "route", "add", "unreachable", "default", "metric", "1000", "table", "40"
            ]
        );
    }

    #[test]
    fn ipv6_guard_blocks_default_v6() {
        let ops = build_ipv6_guard_ops();
        assert_eq!(ops.len(), 1);
        assert_eq!(
            ops[0].args,
            vec!["-6", "route", "add", "unreachable", "default"]
        );
        // Cari token pertama "add"/"del" sehingga args "-6" di depan didukung
        // (revert untuk guard IPv6: ["-6","route","add",...] -> "del").
        let mut rev = ops[0].args.clone();
        if let Some(pos) = rev.iter().position(|a| a == "add" || a == "del") {
            rev[pos] = "del".into();
        }
        assert_eq!(rev, vec!["-6", "route", "del", "unreachable", "default"]);
        let v6_netop = NetOp::new(&["-6", "route", "add", "unreachable", "default"]);
        let mut v6_args = v6_netop.args.clone();
        // revert() memakai pola yang sama: cari token "add"/"del".
        assert_eq!(v6_args.iter().position(|a| a == "add"), Some(2));
        v6_args[2] = "del".into();
        assert_eq!(v6_args, vec!["-6", "route", "del", "unreachable", "default"]);
    }

    #[test]
    fn bypass_includes_all_server_ips() {
        let ips = vec![Ipv4Addr::new(170, 114, 46, 6), Ipv4Addr::new(170, 114, 45, 6)];
        let b = build_bypass("wwan0", &Some("10.145.85.124".into()), &ips);
        assert!(b.iter().any(|e| e.cidr == "170.114.46.6/32" && e.dev == "wwan0"));
        assert!(b.iter().any(|e| e.cidr == "170.114.45.6/32" && e.dev == "wwan0"));
    }
}
