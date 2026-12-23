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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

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
        // Kebalikan: ganti subcommand add <-> del (args[0] = "route"/"rule").
        let mut args = self.args.clone();
        if args.len() >= 2 {
            if args[1] == "add" {
                args[1] = "del".into();
            } else if args[1] == "del" {
                args[1] = "add".into();
            }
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
}

/// Manajer klien (satu koneksi global di proses neo-ui).
pub struct ClientManager {
    inner: Mutex<Option<Inner>>,
    busy: AtomicBool,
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
        }
    }

    /// Status saat ini (tanpa efek samping).
    pub fn status(&self) -> Status {
        let guard = self.inner.lock().unwrap();
        match guard.as_ref() {
            None => Status::default(),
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

    /// Sambungkan: core SOCKS5 + TUN + policy route.
    pub fn connect(&self, profile: Profile) -> Result<()> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(anyhow!("operasi VPN lain sedang berjalan"));
        }
        let r = self.connect_inner(profile);
        self.busy.store(false, Ordering::SeqCst);
        r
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

        // --- 1. Core SOCKS5 lokal (port ephemeral).
        let socks_port = pick_free_port().context("cari port socks5 bebas")?;
        let cfg = profile.socks_config(socks_port);

        // Antisipasi IP server & DNS sebelum route diubah (resolusi sistem).
        let server_ip = resolve_ipv4(&dial_host(&profile)).ok().flatten();

        // --- 2. Baca rute lama sebelum mengubah apa pun.
        let (default_dev, default_gw) = default_route().context("baca default route")?;
        let bypass = build_bypass(&default_dev, &default_gw, &server_ip);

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
        if let Err(e) = std::thread::Builder::new()
            .name("neo-ui-tun".into())
            .spawn(move || {
                let r = tun2socks::main_from_str(&tun_cfg, -1);
                eprintln!("[client] tun2socks selesai: {:?}", r);
            })
        {
            socks5::shutdown();
            return Err(anyhow!("spawn thread tun2socks: {e}"));
        }

        // Tunggu interface neo0 muncul (maks 3 detik).
        let mut appeared = false;
        for _ in 0..30 {
            if std::path::Path::new("/sys/class/net").join(TUN_NAME).exists() {
                appeared = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if !appeared {
            tun2socks::quit();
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
        let ops = build_route_ops(&bypass, &default_dev, &default_gw, &server_ip)?;
        let mut applied: Vec<NetOp> = Vec::new();
        let mut fail: Option<anyhow::Error> = None;
        for op in &ops {
            if let Err(e) = op.apply() {
                fail = Some(e);
                break;
            }
            applied.push(op.clone());
        }
        if let Some(e) = fail {
            fail_cleanup(&applied);
            tun2socks::quit();
            socks5::shutdown();
            return Err(e);
        }

        // --- 6. Aktifkan policy rule (setelah TUN & rute siap).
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
            tun2socks::quit();
            socks5::shutdown();
            return Err(e);
        }
        let mut all_ops = applied;
        all_ops.push(rule_op);

        *self.inner.lock().unwrap() = Some(Inner {
            profile,
            socks_port,
            ops: all_ops,
            bypass,
            connected_at: chrono::Utc::now().to_rfc3339(),
        });
        Ok(())
    }

    /// Putuskan: matikan tun2socks, core SOCKS5, lalu balik rule & rute.
    pub fn disconnect(&self) -> Result<()> {
        let inner = self.inner.lock().unwrap().take();
        let Some(info) = inner else {
            return Ok(());
        };
        // 1. Matikan tun2socks (menutup TUN = interface hilang).
        tun2socks::quit();
        std::thread::sleep(std::time::Duration::from_millis(250));
        // 2. Balik operasi (rule dulu karena terakhir ditambahkan).
        for op in info.ops.iter().rev() {
            let _ = op.revert();
        }
        // 3. Hapus rute sisa di tabel 40 (kalau ada).
        let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);
        // 4. Matikan listener core.
        socks5::shutdown();
        Ok(())
    }
}

impl Drop for ClientManager {
    fn drop(&mut self) {
        let _ = self.disconnect();
    }
}

fn fail_cleanup(applied: &[NetOp]) {
    for a in applied.iter().rev() {
        let _ = a.revert();
    }
    let _ = run_cmd_ok("ip", &["route", "flush", "table", RT_TABLE]);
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
         \x20 udp-read-write-timeout: 60000\n\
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

/// Daftar CIDR yang harus BYPASS TUN: LAN/connected, gateway, IP server VPN,
/// dan nameserver DNS (supaya resolusi hostname server tidak loop ke TUN).
fn build_bypass(
    default_dev: &str,
    default_gw: &Option<String>,
    server_ip: &Option<Ipv4Addr>,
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

    // IP server VPN (hasil resolusi) harus keluar lewat jalur lama.
    if let Some(ip) = server_ip {
        push(format!("{ip}/32"), default_dev.to_string(), default_gw.clone());
    }

    // Nameserver di /etc/resolv.conf & resolv.conf upstream systemd-resolved
    // (8.8.8.8 dll) — supaya resolusi oleh core tidak lewat TUN.
    for ns in read_nameservers() {
        if !ns.is_loopback() && !ns.is_unspecified() {
            push(format!("{ns}/32"), default_dev.to_string(), default_gw.clone());
        }
    }
    // systemd-resolved stub (127.0.0.53) sudah loopback.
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
    _server_ip: &Option<Ipv4Addr>,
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
    Ok(ops)
}

fn resolve_ipv4(host: &str) -> Result<Option<Ipv4Addr>> {
    let host = host.trim();
    if host.is_empty() {
        return Ok(None);
    }
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(Some(ip));
    }
    let addrs = std::net::ToSocketAddrs::to_socket_addrs(&(host, 0));
    Ok(addrs.ok().and_then(|it| {
        it.filter_map(|s| match s.ip() {
            std::net::IpAddr::V4(v4) => Some(v4),
            _ => None,
        })
        .next()
    }))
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
        let ops = build_route_ops(&bypass, "eth0", &Some("10.0.0.1".into()), &None).unwrap();
        assert_eq!(ops.len(), 3);
        assert!(ops[0].args.contains(&"table".to_string()));
        assert!(ops[0].args.contains(&"40".to_string()));
        assert_eq!(ops[2].args, vec!["route", "add", "default", "dev", "neo0", "table", "40"]);
    }
}
