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
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:2095".into(),
            db_path: "./neo-ui.db".into(),
            static_dir: "./web/dist".into(),
            seed: None,
            pidfile: DEFAULT_PIDFILE.into(),
            logfile: DEFAULT_LOGFILE.into(),
            daemon: false,
            cmd: None,
        }
    }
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
            "--listen" => {
                o.listen = next(i);
                i += 2;
            }
            "--db" => {
                o.db_path = next(i);
                i += 2;
            }
            "--static" => {
                o.static_dir = next(i);
                i += 2;
            }
            "--pidfile" => {
                o.pidfile = next(i);
                i += 2;
            }
            "--logfile" => {
                o.logfile = next(i);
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
         -d, --daemon          detach ke background (hanya untuk start)\n"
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
fn find_pid_by_proc() -> Option<u32> {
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
    find_pid_by_proc()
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
    // Args untuk proses anak: hapus subcommand + -d, tambah --daemon-internal
    // supaya anak menjalankan server di foreground (sudah ter-detach).
    let mut child_args: Vec<String> = Vec::new();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut skipped_cmd = false;
    for a in argv {
        if !skipped_cmd && matches!(a.as_str(), "start" | "stop" | "restart" | "status") {
            skipped_cmd = true;
            continue;
        }
        if a == "-d" || a == "--daemon" {
            continue;
        }
        child_args.push(a);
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


/// Argumen yang diteruskan ke proses worker/supervisor (tanpa subcommand, -d).
fn forward_args() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut argv = std::env::args().skip(1).peekable();
    while let Some(a) = argv.next() {
        if matches!(a.as_str(), "start" | "stop" | "restart" | "status") {
            continue;
        }
        if a == "-d" || a == "--daemon" {
            continue;
        }
        // Lewati nilai opsi agar tidak salah kenali sebagai subcommand.
        let takes_val = matches!(
            a.as_str(),
            "--listen" | "--db" | "--static" | "--seed-admin" | "--pidfile" | "--logfile"
        );
        out.push(a);
        if takes_val {
            if let Some(v) = argv.next() {
                out.push(v);
            }
        }
    }
    out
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
    let args = forward_args();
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
            eprintln!("⚠  Direktori frontend '{}' tidak ada — API saja.", opts.static_dir);
            None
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

fn main() -> anyhow::Result<()> {
    let opts = parse_args();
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
