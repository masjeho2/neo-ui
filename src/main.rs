//! neo-ui binary: argumen CLI, buat admin awal, jalankan server.
//!
//! Subcommand ala s-ui:
//!   neo-ui start   [-d/--daemon]   jalankan di background (PID file)
//!   neo-ui stop                    hentikan proses (VPN diputus bersih,
//!                                  status desired OFF disimpan? — TIDAK:
//!                                  state "diinginkan" dibiarkan, sama seperti
//!                                  s-ui yang tidak mematikan klien saat
//!                                  service di-restart biasa)
//!   neo-ui restart                 stop lalu start
//!   neo-ui status                  status proses + VPN
//!   neo-ui [opsi]                  (tanpa subcommand) jalankan di foreground
//!
//! Bila unit systemd `neo-ui.service` terpasang dan systemd aktif,
//! `start`/`stop`/`restart`/`status` diteruskan ke `systemctl` sehingga tidak
//! ada dua instance yang bentrok memperebutkan port yang sama. Mode daemon
//! mandiri tetap dipakai bila systemd tidak ada, bila opsi instance diberikan
//! (mis. `--listen`/`--db`), atau bila `--no-systemd`/`NEO_UI_NO_SYSTEMD=1`.
//!
//! Tanpa subcommand perilakunya sama seperti sebelumnya (foreground server).
//! Opsi: --listen, --db, --static, --seed-admin, --pidfile, --logfile.
//!
//! Catatan: `neo-ui start` selalu menjalankan di background (daemon) — sama
//! seperti s-ui yang berjalan sebagai service. Untuk foreground/debug pakai
//! tanpa subcommand.

use std::path::{Path, PathBuf};
use std::time::Duration;

use neo_ui::{auth, build_router, db, state::AppState};

const DEFAULT_PIDFILE: &str = "/run/neo-ui.pid";
const DEFAULT_LOGFILE: &str = "/var/log/neo-ui.log";
/// Unit systemd yang dipasang install.sh.
const SERVICE_NAME: &str = "neo-ui.service";
/// Lokasi instalasi hasil install.sh — dipakai sebagai fallback saat
/// dijalankan di luar direktori repo.
const DEFAULT_DB: &str = "/var/lib/neo-ui/neo-ui.db";
const DEFAULT_STATIC: &str = "/opt/neo-ui/web/dist";
const ENV_FILE: &str = "/etc/neo-ui/neo-ui.env";

#[derive(Clone, Debug)]
struct Opts {
    listen: String,
    db_path: String,
    static_dir: String,
    seed: Option<(String, String)>,
    pidfile: String,
    logfile: String,
    daemon: bool,
    cmd: Option<String>,
    no_systemd: bool,
    listen_explicit: bool,
    db_explicit: bool,
    static_explicit: bool,
    pidfile_explicit: bool,
    logfile_explicit: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:2095".into(),
            db_path: String::new(),
            static_dir: String::new(),
            seed: None,
            pidfile: DEFAULT_PIDFILE.into(),
            logfile: DEFAULT_LOGFILE.into(),
            daemon: false,
            cmd: None,
            no_systemd: false,
            listen_explicit: false,
            db_explicit: false,
            static_explicit: false,
            pidfile_explicit: false,
            logfile_explicit: false,
        }
    }
}

/// Baca satu nilai dari file env gaya systemd (`KEY=value`, abaikan komentar).
fn env_file_value(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(ENV_FILE).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim() == key {
            let v = v.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Ambil nilai dari environment, lalu (opsional) dari file env.
fn env_only(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn env_or_file(env_key: &str, file_key: &str) -> Option<String> {
    env_only(env_key).or_else(|| env_file_value(file_key))
}

/// Apakah cwd adalah root repo neo-ui (punya Cargo.toml + folder web/)?
/// Hanya di sini path relatif `./neo-ui.db` dan `./web/dist` diutamakan,
/// supaya file nyasar seperti `/root/neo-ui.db` tidak menimpa DB instalasi.
fn in_repo_root(cwd: &Path) -> bool {
    cwd.join("Cargo.toml").is_file() && cwd.join("web").is_dir()
}

/// Isi path default yang belum diberikan lewat CLI.
///
/// Urutan resolusi (penting agar `neo-ui start` bekerja dari direktori mana
/// pun, bukan hanya dari root repo):
///   DB      : --db → env NEO_UI_DB → (di root repo) `./neo-ui.db` →
///             NEO_UI_DB di /etc/neo-ui/neo-ui.env → /var/lib/neo-ui/neo-ui.db
///             → `./neo-ui.db`
///   static  : --static → env NEO_UI_STATIC → (di root repo) `./web/dist` →
///             NEO_UI_STATIC di /etc/neo-ui/neo-ui.env → /opt/neo-ui/web/dist
///             → `./web/dist`
/// Path hasil resolusi juga diteruskan ke proses anak (supervisor → worker)
/// sebagai argumen eksplisit supaya keduanya memakai path yang sama.
fn resolve_defaults(mut o: Opts) -> Opts {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let repo = in_repo_root(&cwd);

    if !o.listen_explicit {
        if let Some(v) = env_or_file("NEO_UI_LISTEN", "NEO_UI_LISTEN") {
            o.listen = v;
        } else {
            o.listen = "0.0.0.0:2095".into();
        }
    }

    if !o.db_explicit {
        if let Some(v) = env_only("NEO_UI_DB") {
            o.db_path = v;
        } else if repo {
            o.db_path = "./neo-ui.db".into();
        } else if let Some(v) = env_file_value("NEO_UI_DB") {
            o.db_path = v;
        } else if Path::new(DEFAULT_DB).is_file()
            || Path::new(DEFAULT_DB)
                .parent()
                .map(|p| p.is_dir())
                .unwrap_or(false)
        {
            o.db_path = DEFAULT_DB.into();
        } else {
            o.db_path = "./neo-ui.db".into();
        }
    }

    if !o.static_explicit {
        if let Some(v) = env_only("NEO_UI_STATIC") {
            o.static_dir = v;
        } else if repo && cwd.join("web/dist").is_dir() {
            o.static_dir = "./web/dist".into();
        } else if let Some(v) = env_file_value("NEO_UI_STATIC") {
            o.static_dir = v;
        } else if Path::new(DEFAULT_STATIC).is_dir() {
            o.static_dir = DEFAULT_STATIC.into();
        } else {
            o.static_dir = "./web/dist".into();
        }
    }

    if o.pidfile == DEFAULT_PIDFILE {
        if let Some(v) = env_or_file("NEO_UI_PIDFILE", "NEO_UI_PIDFILE") {
            o.pidfile = v;
        }
    }
    if o.logfile == DEFAULT_LOGFILE {
        if let Some(v) = env_or_file("NEO_UI_LOGFILE", "NEO_UI_LOGFILE") {
            o.logfile = v;
        }
    }
    o
}

fn parse_args() -> Opts {
    let mut o = Opts::default();
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let next = |i: usize| -> String {
            args.get(i + 1).cloned().unwrap_or_default()
        };
        match a {
            "start" | "stop" | "restart" | "status" if o.cmd.is_none() => {
                o.cmd = Some(a.to_string());
                i += 1;
            }
            "-d" | "--daemon" => {
                o.daemon = true;
                i += 1;
            }
            "--no-systemd" => {
                o.no_systemd = true;
                i += 1;
            }
            "--listen" => {
                o.listen = next(i);
                o.listen_explicit = true;
                i += 2;
            }
            "--db" => {
                o.db_path = next(i);
                o.db_explicit = true;
                i += 2;
            }
            "--static" => {
                o.static_dir = next(i);
                o.static_explicit = true;
                i += 2;
            }
            "--pidfile" => {
                o.pidfile = next(i);
                o.pidfile_explicit = true;
                i += 2;
            }
            "--logfile" => {
                o.logfile = next(i);
                o.logfile_explicit = true;
                i += 2;
            }
            "--seed-admin" => {
                let v = next(i);
                if let Some((u, p)) = v.split_once(':') {
                    o.seed = Some((u.to_string(), p.to_string()));
                }
                i += 2;
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            _ => i += 1,
        }
    }
    o
}

fn print_help() {
    println!(
        "neo-ui — local VPN client panel (TUN + neocore-rs)\n\n\
         Penggunaan:\n  \
         neo-ui [start|stop|restart|status] [opsi]\n\n\
         Subcommand:\n  \
         start      jalankan server (tambah -d untuk background/daemon)\n  \
         stop       hentikan server & putuskan VPN dengan bersih\n  \
         restart    stop lalu start\n  \
         status     status proses + status VPN\n\n\
         Opsi:\n  \
         --listen <addr>       alamat HTTP (default 0.0.0.0:2095)\n  \
         --db <path>           database SQLite (default ./neo-ui.db)\n  \
         --static <dir>        direktori frontend build (default ./web/dist)\n  \
         --seed-admin u:p      admin awal bila DB kosong\n  \
         --pidfile <path>      PID file daemon (default {DEFAULT_PIDFILE})\n  \
         --logfile <path>      log daemon (default {DEFAULT_LOGFILE})\n  \
         -d, --daemon          detach ke background (hanya untuk start)\n  \
         --no-systemd          paksa mode daemon mandiri, jangan pakai systemctl\n"
    );
}

fn read_pid(pidfile: &str) -> Option<u32> {
    std::fs::read_to_string(pidfile)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
}

fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Cari PID neo-ui (supervisor) yang mungkin berjalan tanpa pidfile.
/// Dicek lewat symlink /proc/<pid>/exe (bukan cmdline) agar shell yang
/// kebetulan menyebut "neo-ui" di argumennya tidak ikut cocok; proses worker
/// (env NEO_UI_WORKER=1) dilewati karena dikelola supervisor.
/// Bila `listen` diberikan, hanya proses yang alamat listen-nya sama yang
/// dianggap milik instance ini (supaya instance di port lain tidak terblokir).
fn find_pid_by_proc(listen: Option<&str>) -> Option<u32> {
    let me = std::process::id();
    let entries = std::fs::read_dir("/proc").ok()?;
    let mut found: Option<u32> = None;
    for ent in entries.flatten() {
        let Ok(pid) = ent.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == me {
            continue;
        }
        let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
            continue;
        };
        if exe.file_name().and_then(|s| s.to_str()) != Some("neo-ui") {
            continue;
        }
        // Lewati worker (dijalankan supervisor dengan env NEO_UI_WORKER=1).
        if let Ok(env) = std::fs::read(format!("/proc/{pid}/environ")) {
            let env = String::from_utf8_lossy(&env);
            if env.split('\0').any(|kv| kv == "NEO_UI_WORKER=1") {
                continue;
            }
        }
        if let Some(want_listen) = listen {
            let cmdline = std::fs::read(format!("/proc/{pid}/cmdline"))
                .map(|b| String::from_utf8_lossy(&b).replace('\0', " "))
                .unwrap_or_default();
            // Proses daemon lama tanpa --listen di cmdline memakai default
            // 0.0.0.0:2095.
            let proc_listen = cmdline
                .split_whitespace()
                .collect::<Vec<_>>()
                .windows(2)
                .find(|w| w[0] == "--listen")
                .map(|w| w[1].to_string())
                .unwrap_or_else(|| "0.0.0.0:2095".to_string());
            if proc_listen != want_listen {
                continue;
            }
        }
        found = Some(pid);
        break;
    }
    found
}

fn running_pid(opts: &Opts) -> Option<u32> {
    if let Some(pid) = read_pid(&opts.pidfile) {
        if pid_alive(pid) {
            return Some(pid);
        }
    }
    find_pid_by_proc(Some(&opts.listen))
}

/// Path executable saat ini (untuk spawn diri sendiri).
fn self_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("neo-ui"))
}

fn cmd_status(opts: &Opts) -> i32 {
    match running_pid(opts) {
        Some(pid) => {
            println!("neo-ui berjalan (pid {pid}), listen {}", opts.listen);
            // Tanya API status kalau bisa (tanpa token -> hanya info proses).
            0
        }
        None => {
            println!("neo-ui tidak berjalan");
            3
        }
    }
}

fn cmd_stop(opts: &Opts) -> i32 {
    let Some(pid) = running_pid(opts) else {
        println!("neo-ui tidak berjalan");
        let _ = std::fs::remove_file(&opts.pidfile);
        return 0;
    };
    // Kirim SIGTERM; server menangkapnya, memutus VPN dengan bersih (rute &
    // interface dikembalikan), lalu keluar. State desired di DB tetap.
    unsafe {
        libc::kill(pid as i32, libc::SIGTERM);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while pid_alive(pid) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    if pid_alive(pid) {
        // Paksa setelah 10 detik.
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_file(&opts.pidfile);
    println!("neo-ui dihentikan (pid {pid})");
    0
}

fn cmd_start(opts: &Opts) -> i32 {
    if let Some(pid) = running_pid(opts) {
        println!("neo-ui sudah berjalan (pid {pid})");
        return 0;
    }
    // Args untuk proses anak: hapus subcommand + -d, tambah path hasil
    // resolusi secara eksplisit supaya worker memakai DB/frontend yang sama
    // walau cwd atau env berubah.
    let mut child_args: Vec<String> = Vec::new();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut skipped_cmd = false;
    for a in argv {
        if !skipped_cmd && matches!(a.as_str(), "start" | "stop" | "restart" | "status") {
            skipped_cmd = true;
            continue;
        }
        if a == "-d" || a == "--daemon" || a == "--no-systemd" {
            continue;
        }
        child_args.push(a);
    }
    let has_flag = |args: &[String], flag: &str| {
        args.iter().any(|a| a == flag || a.starts_with(&format!("{flag}=")))
    };
    if !has_flag(&child_args, "--listen") {
        child_args.push("--listen".into());
        child_args.push(opts.listen.clone());
    }
    if !has_flag(&child_args, "--db") {
        child_args.push("--db".into());
        child_args.push(opts.db_path.clone());
    }
    if !has_flag(&child_args, "--static") {
        child_args.push("--static".into());
        child_args.push(opts.static_dir.clone());
    }
    if !has_flag(&child_args, "--pidfile") {
        child_args.push("--pidfile".into());
        child_args.push(opts.pidfile.clone());
    }
    if !has_flag(&child_args, "--logfile") {
        child_args.push("--logfile".into());
        child_args.push(opts.logfile.clone());
    }

    let exe = self_exe();
    let log_path = Path::new(&opts.logfile);
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let log = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("gagal buka logfile {}: {e}", opts.logfile);
            return 1;
        }
    };
    let err_log = match log.try_clone() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("gagal clone logfile {}: {e}", opts.logfile);
            return 1;
        }
    };
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&child_args)
        .env("NEO_UI_DAEMON", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log))
        .stderr(std::process::Stdio::from(err_log));
    if let Some(parent) = Path::new(&opts.pidfile).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match cmd.spawn() {
        Ok(child) => {
            let pid = child.id();
            let _ = std::fs::write(&opts.pidfile, format!("{pid}\n"));
            println!("neo-ui dimulai (pid {pid}), log: {}", opts.logfile);
            // Beri waktu child start; cek masih hidup.
            std::thread::sleep(Duration::from_millis(400));
            if !pid_alive(pid) {
                eprintln!("neo-ui langsung berhenti — cek log {}", opts.logfile);
                return 1;
            }
            0
        }
        Err(e) => {
            eprintln!("gagal menjalankan {}: {e}", exe.display());
            1
        }
    }
}


static SUPERVISOR_STOP: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

extern "C" fn supervisor_signal(_sig: libc::c_int) {
    SUPERVISOR_STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Supervisor: menjalankan worker (server + tun2socks) sebagai child process dan
/// me-restart-nya bila worker keluar dengan kode 42 (permintaan reconnect dari
/// watchdog — tun2socks/lwIP tidak bisa di-restart di dalam proses yang sama)
/// atau crash. SIGTERM/SIGINT diteruskan ke worker agar VPN diputus bersih.
fn run_supervisor(opts: Opts) -> anyhow::Result<()> {
    unsafe {
        libc::signal(libc::SIGTERM, supervisor_signal as *const () as usize);
        libc::signal(libc::SIGINT, supervisor_signal as *const () as usize);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    if let Some(parent) = Path::new(&opts.pidfile).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&opts.pidfile, format!("{}\n", std::process::id()));

    let exe = self_exe();
    // Args worker = argumen proses ini tanpa subcommand; semua path sudah
    // diresolusi di main() dan diteruskan lewat cmd_start/supervisor. Ambil
    // dari `opts` agar tidak ada argumen ganda saat worker meneruskannya.
    let mut args = vec![
        "--listen".to_string(),
        opts.listen.clone(),
        "--db".to_string(),
        opts.db_path.clone(),
        "--static".to_string(),
        opts.static_dir.clone(),
        "--pidfile".to_string(),
        opts.pidfile.clone(),
        "--logfile".to_string(),
        opts.logfile.clone(),
    ];
    if let Some((u, p)) = &opts.seed {
        args.push("--seed-admin".into());
        args.push(format!("{u}:{p}"));
    }
    let mut backoff = Duration::from_millis(800);
    let result = loop {
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(&args).env("NEO_UI_WORKER", "1");
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[supervisor] gagal spawn worker {}: {e}", exe.display());
                break Err(anyhow::anyhow!("spawn worker: {e}"));
            }
        };
        let started = std::time::Instant::now();
        let mut stop_sent = false;
        let status = loop {
            if SUPERVISOR_STOP.load(std::sync::atomic::Ordering::SeqCst) && !stop_sent {
                stop_sent = true;
                let pid = child.id() as i32;
                unsafe {
                    libc::kill(pid, libc::SIGTERM);
                }
                eprintln!("[supervisor] sinyal berhenti — diteruskan ke worker (pid {pid})");
            }
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => {
                    eprintln!("[supervisor] wait worker: {e}");
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        };
        if SUPERVISOR_STOP.load(std::sync::atomic::Ordering::SeqCst) {
            break Ok(());
        }
        let code = status.code().unwrap_or(-1);
        let ran = started.elapsed();
        if ran > Duration::from_secs(30) {
            backoff = Duration::from_millis(800);
        }
        if code == 42 {
            eprintln!("[supervisor] worker minta restart (reconnect) — mulai ulang");
        } else {
            eprintln!("[supervisor] worker berhenti (kode {code}, uptime {:?}) — mulai ulang", ran);
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(Duration::from_secs(5));
    };
    let _ = std::fs::remove_file(&opts.pidfile);
    result
}

fn run_server(opts: Opts) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let is_worker = std::env::var("NEO_UI_WORKER").is_ok();
    rt.block_on(async move {
        let pool = db::init_db(&format!("sqlite:{}", opts.db_path)).await?;
        let secret = db::get_or_create_secret(&pool).await?;

        // Admin awal: dari --seed-admin, atau admin/admin kalau DB kosong.
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
            .fetch_one(&pool)
            .await?;
        if count == 0 {
            let (user, pass) = opts.seed.clone().unwrap_or_else(|| ("admin".into(), "admin".into()));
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
        } else if opts.seed.is_some() {
            eprintln!("(admin sudah ada, --seed-admin diabaikan)");
        }

        let state = AppState::new(pool, secret);
        // Pulihkan state VPN persisten (ON/OFF lintas reboot) + watchdog.
        neo_ui::state::restore_and_start_watchdog(&state).await;

        let static_opt = if PathBuf::from(&opts.static_dir).is_dir() {
            Some(opts.static_dir.clone())
        } else {
            eprintln!("⚠  Direktori frontend '{}' tidak ada — API saja.", opts.static_dir);            None
        };

        let app = build_router(state.clone(), static_opt);
        let listener = tokio::net::TcpListener::bind(&opts.listen).await?;
        eprintln!("✓ neo-ui listening di http://{}", opts.listen);

        // Graceful shutdown: SIGTERM / SIGINT -> putuskan VPN dengan bersih
        // (kembalikan rute & neo0), watchdog berhenti, state desired tetap di DB.
        let shutdown_state = state.clone();
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let mut sigterm =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("signal sigterm");
                tokio::select! {
                    _ = sigterm.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
                eprintln!("[main] sinyal berhenti diterima — memutus VPN dengan bersih...");
                let state2 = shutdown_state.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    state2.client.shutdown();
                })
                .await;
                eprintln!("[main] selesai, keluar.");
            })
            .await?;
        // Pastikan disconnect juga terjadi bila server berhenti bukan karena sinyal.
        let s2 = state.clone();
        let _ = tokio::task::spawn_blocking(move || s2.client.shutdown()).await;
        Ok::<(), anyhow::Error>(())
    })?;
    let _ = is_worker;
    Ok(())
}

/// Apakah subcommand harus diteruskan ke systemd, bukan dijalankan manual?
///
/// True bila:
///   - tidak diminta `--no-systemd` / `NEO_UI_NO_SYSTEMD=1`,
///   - tidak ada opsi instance yang diberikan (mis. `--listen`/`--db`) karena
///     opsi itu hanya berlaku untuk mode daemon mandiri,
///   - systemd aktif (`/run/systemd/system` ada) dan unit `neo-ui.service`
///     terpasang (`systemctl cat` berhasil).
fn systemd_unit_available(opts: &Opts) -> bool {
    if opts.no_systemd {
        return false;
    }
    if matches!(std::env::var("NEO_UI_NO_SYSTEMD").as_deref(), Ok("1") | Ok("true")) {
        return false;
    }
    if opts.listen_explicit
        || opts.db_explicit
        || opts.static_explicit
        || opts.pidfile_explicit
        || opts.logfile_explicit
        || opts.seed.is_some()
    {
        return false;
    }
    if !Path::new("/run/systemd/system").is_dir() {
        return false;
    }
    std::process::Command::new("systemctl")
        .args(["cat", SERVICE_NAME])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Teruskan subcommand ke `systemctl <cmd> neo-ui.service` (stdio diwariskan
/// agar output/warna systemctl tampil apa adanya).
fn cmd_systemctl(cmd: &str) -> i32 {
    match std::process::Command::new("systemctl").args([cmd, SERVICE_NAME]).status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            eprintln!("gagal menjalankan systemctl {cmd} {SERVICE_NAME}: {e}");
            1
        }
    }
}

fn main() -> anyhow::Result<()> {
    let opts = resolve_defaults(parse_args());
    // Subcommand operasional: utamakan systemd bila unit terpasang supaya
    // `neo-ui start|stop|restart|status` selalu mengendalikan instance yang
    // sama dengan `systemctl` (tidak ada daemon manual bentrok di port 2095).
    if let Some(cmd) = opts.cmd.as_deref() {
        if systemd_unit_available(&opts) {
            std::process::exit(cmd_systemctl(cmd));
        }
    }
    match opts.cmd.as_deref() {
        Some("status") => {
            std::process::exit(cmd_status(&opts));
        }
        Some("stop") => {
            std::process::exit(cmd_stop(&opts));
        }
        Some("start") => {
            std::process::exit(cmd_start(&opts));
        }
        Some("restart") => {
            cmd_stop(&opts);
            std::process::exit(cmd_start(&opts));
        }
        _ => {}
    }
    // Mode internal: proses worker (server + tun2socks) yang dijalankan
    // supervisor. Tanpa env ini, proses adalah supervisor.
    if std::env::var("NEO_UI_WORKER").is_ok() {
        run_server(opts)?;
        Ok(())
    } else {
        run_supervisor(opts)
    }
}
