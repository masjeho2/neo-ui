#!/usr/bin/env bash
# =================================================================
# Installer neo-ui — panel + klien VPN lokal (TUN + neocore-rs)
# Repo: https://github.com/masjeho2/neo-ui
#
# Pemakaian (dari repo yang sudah di-clone):
#   sudo ./install.sh              build + pasang systemd service + start
#   sudo ./install.sh --no-build   pakai target/release/neo-ui yang sudah ada
#   sudo ./install.sh --binary /path/neo-ui   pasang binary jadi (tanpa build)
#   sudo ./install.sh --release    unduh binary + frontend jadi dari GitHub
#                                  (tanpa build; arsitektur dideteksi otomatis)
#   sudo ./install.sh --uninstall  hapus service + binary (DB & data tetap)
#
# Opsi lain: --port 2095, --db /path/neo-ui.db, --dir /opt/neo-ui
#            --version v0.1.1   (khusus --release; default: latest)
#            --repo owner/name  (khusus --release; default: masjeho2/neo-ui)
#
# Yang dilakukan:
#   1. cek root, /dev/net/tun, iproute2 (ip), curl/wget
#   2. ambil binary: build (npm + cargo release), --no-build, --binary,
#      atau --release (unduh binary + frontend jadi dari GitHub, tanpa build)
#   3. pasang binary -> /usr/local/bin/neo-ui, frontend -> /opt/neo-ui/web/dist
#   4. buat /etc/neo-ui/neo-ui.env + DB /var/lib/neo-ui/neo-ui.db
#   5. pasang & enable systemd unit neo-ui.service (auto start saat boot)
#   6. start service, tampilkan URL panel + login awal admin/admin
# =================================================================
set -euo pipefail

NC='\e[0m'; GB='\e[32;1m'; YB='\e[33;1m'; RB='\e[31;1m'; CB='\e[36;1m'

log()  { echo -e "${GB}[ INFO ]${NC} $*"; }
warn() { echo -e "${YB}[ WARN ]${NC} $*"; }
err()  { echo -e "${RB}[ ERR  ]${NC} $*" >&2; }
hdr()  { echo -e "\n${CB}==> $*${NC}"; }

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DST=/usr/local/bin/neo-ui
OPT_DIR=/opt/neo-ui
CONF_DIR=/etc/neo-ui
DATA_DIR=/var/lib/neo-ui
UNIT=/etc/systemd/system/neo-ui.service
PORT=2095
BIN_SRC=""
NO_BUILD=0
UNINSTALL=0
FROM_RELEASE=0
REL_VERSION="latest"
REL_REPO="masjeho2/neo-ui"
DB_PATH="$DATA_DIR/neo-ui.db"

while [ $# -gt 0 ]; do
    case "$1" in
        --no-build)  NO_BUILD=1 ;;
        --binary)    BIN_SRC="${2:?path binary}"; shift ;;
        --release)   FROM_RELEASE=1 ;;
        --version)   REL_VERSION="${2:?versi/tag}"; shift ;;
        --repo)      REL_REPO="${2:?owner/repo}"; shift ;;
        --port)      PORT="${2:?port}"; shift ;;
        --db)        DB_PATH="${2:?path db}"; shift ;;
        --dir)       OPT_DIR="${2:?dir}"; shift ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help)   sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) err "opsi tidak dikenal: $1"; exit 2 ;;
    esac
    shift
done

[ "$(id -u)" -eq 0 ] || { err "jalankan sebagai root: sudo $0"; exit 1; }

if [ "$UNINSTALL" -eq 1 ]; then
    hdr "Uninstall neo-ui"
    systemctl stop neo-ui 2>/dev/null || true
    systemctl disable neo-ui 2>/dev/null || true
    rm -f "$UNIT" "$BIN_DST"
    systemctl daemon-reload
    log "service & binary dihapus."
    log "DB tetap di ${DB_PATH}, config di ${CONF_DIR}/neo-ui.env, frontend di ${OPT_DIR}."
    log "Hapus manual bila tidak dipakai: rm -rf ${DATA_DIR} ${CONF_DIR} ${OPT_DIR}"
    exit 0
fi

hdr "Cek prasyarat"
[ -e /dev/net/tun ] || warn "/dev/net/tun tidak ada — mode TUN butuh modul tun (modprobe tun)"
command -v ip >/dev/null || { err "perintah 'ip' (iproute2) tidak ada — apt-get install -y iproute2"; exit 1; }
command -v systemctl >/dev/null || { err "systemd tidak tersedia"; exit 1; }
log "root OK, ip OK, systemd OK"

# --- Ambil binary ---
# Hentikan service lama dulu (binary bisa sedang dieksekusi saat install).
if systemctl is-active --quiet neo-ui 2>/dev/null; then
    hdr "Hentikan service neo-ui lama"
    systemctl stop neo-ui
fi

# Frontend hasil --release (diunduh dari GitHub) disimpan di sini.
REL_STAGE_DIR=""

fetch_file() {
    # fetch_file <url> <dest>
    if command -v curl >/dev/null; then
        curl -fsSL --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null; then
        wget -q -O "$2" "$1"
    else
        err "butuh curl atau wget untuk mengunduh dari GitHub"
        return 1
    fi
}

install_from_release() {
    hdr "Unduh dari GitHub release (${REL_REPO} @ ${REL_VERSION})"
    command -v curl >/dev/null || command -v wget >/dev/null || { err "butuh curl atau wget"; exit 1; }

    local arch asset base_url tmp
    case "$(uname -m)" in
        x86_64|amd64)  asset="neo-ui-linux-amd64" ;;
        aarch64|arm64) asset="neo-ui-linux-arm64" ;;
        *) err "arsitektur $(uname -m) belum didukung release (amd64/arm64)"; exit 1 ;;
    esac

    if [ "$REL_VERSION" = "latest" ]; then
        base_url="https://github.com/${REL_REPO}/releases/latest/download"
    else
        base_url="https://github.com/${REL_REPO}/releases/download/${REL_VERSION}"
    fi
    tmp="$(mktemp -d)"

    fetch_file "${base_url}/${asset}" "$tmp/${asset}" || { err "gagal unduh ${base_url}/${asset} — pastikan release/tag ada"; rm -rf "$tmp"; exit 1; }
    fetch_file "${base_url}/neo-ui-web-dist.tar.gz" "$tmp/web.tar.gz" || true
    fetch_file "${base_url}/SHA256SUMS" "$tmp/SHA256SUMS" || true

    if [ -s "$tmp/SHA256SUMS" ]; then
        hdr "Verifikasi SHA256"
        ( cd "$tmp" && grep " ${asset}$" SHA256SUMS > sums.bin || true )
        if [ -s "$tmp/sums.bin" ] && command -v sha256sum >/dev/null; then
            ( cd "$tmp" && sha256sum -c sums.bin ) || { err "SHA256 ${asset} tidak cocok"; rm -rf "$tmp"; exit 1; }
        else
            warn "checksum ${asset} tidak ada di SHA256SUMS — dilewati"
        fi
    else
        warn "SHA256SUMS tidak tersedia — verifikasi checksum dilewati"
    fi

    chmod +x "$tmp/${asset}"
    BIN_SRC="$tmp/${asset}"
    log "binary: $asset ($(du -h "$BIN_SRC" | cut -f1))"

    if [ -s "$tmp/web.tar.gz" ]; then
        mkdir -p "$tmp/webstage"
        tar -C "$tmp/webstage" -xzf "$tmp/web.tar.gz"
        if [ -f "$tmp/webstage/web/dist/index.html" ]; then
            REL_STAGE_DIR="$tmp/webstage/web/dist"
        else
            warn "arsip web tidak berisi web/dist — frontend tidak diperbarui"
        fi
    else
        warn "neo-ui-web-dist.tar.gz tidak tersedia di release — panel hanya API sampai dist dipasang"
    fi
    REL_TMP_DIR="$tmp"
}

if [ "$FROM_RELEASE" -eq 1 ]; then
    install_from_release
elif [ -z "$BIN_SRC" ]; then
    if [ "$NO_BUILD" -eq 0 ]; then
        hdr "Build frontend"
        if [ -f "$REPO_DIR/web/package.json" ]; then
            command -v npm >/dev/null || { err "npm tidak ada — install Node.js 20+ atau pakai --binary/--release"; exit 1; }
            ( cd "$REPO_DIR/web" && npm install --no-audit --no-fund && npm run build )
        fi
        hdr "Build backend (cargo release)"
        command -v cargo >/dev/null || { err "cargo tidak ada — install Rust (https://rustup.rs) atau pakai --binary/--release"; exit 1; }
        ( cd "$REPO_DIR" && cargo build --release )
    fi
    BIN_SRC="$REPO_DIR/target/release/neo-ui"
fi
[ -x "$BIN_SRC" ] || { err "binary tidak ditemukan/executable: $BIN_SRC"; exit 1; }
log "binary: $BIN_SRC ($(du -h "$BIN_SRC" | cut -f1))"

# --- Pasang file ---
hdr "Pasang binary, frontend, data"
install -d -m 0755 "$(dirname "$BIN_DST")"
install -m 0755 "$BIN_SRC" "$BIN_DST"

STATIC_DIR="$OPT_DIR/web/dist"
if [ "$FROM_RELEASE" -eq 1 ] && [ "$UNINSTALL" -eq 0 ]; then
    if [ -n "$REL_STAGE_DIR" ] && [ -f "$REL_STAGE_DIR/index.html" ]; then
        install -d -m 0755 "$OPT_DIR/web"
        rm -rf "$OPT_DIR/web/dist"
        cp -a "$REL_STAGE_DIR" "$OPT_DIR/web/dist"
        log "frontend -> $STATIC_DIR"
    elif [ ! -f "$STATIC_DIR/index.html" ]; then
        warn "frontend belum terpasang di $STATIC_DIR — panel hanya API sampai dist disalin"
    fi
elif [ -f "$REPO_DIR/web/dist/index.html" ]; then
    install -d -m 0755 "$OPT_DIR/web"
    rm -rf "$OPT_DIR/web/dist"
    cp -a "$REPO_DIR/web/dist" "$OPT_DIR/web/dist"
    log "frontend -> $STATIC_DIR"
elif [ ! -f "$STATIC_DIR/index.html" ]; then
    warn "frontend belum terpasang di $STATIC_DIR — panel hanya API sampai dist disalin"
fi
if [ -n "${REL_TMP_DIR:-}" ]; then rm -rf "$REL_TMP_DIR"; fi

install -d -m 0700 "$DATA_DIR" "$CONF_DIR"
if [ ! -f "$DB_PATH" ]; then
    log "DB baru akan dibuat di $DB_PATH (admin awal: admin/admin)"
else
    log "DB sudah ada: $DB_PATH (dipertahankan)"
fi

# --- Env file ---
LISTEN="0.0.0.0:${PORT}"
cat > "$CONF_DIR/neo-ui.env" <<ENV
# Konfigurasi neo-ui (dibaca neo-ui.service; boleh edit lalu systemctl restart neo-ui)
NEO_UI_LISTEN=${LISTEN}
NEO_UI_DB=${DB_PATH}
NEO_UI_STATIC=${STATIC_DIR}
NEO_UI_PIDFILE=/run/neo-ui.pid
ENV
chmod 0600 "$CONF_DIR/neo-ui.env"

# --- Systemd unit ---
hdr "Pasang systemd unit"
cat > "$UNIT" <<UNIT
[Unit]
Description=neo-ui local VPN client panel (TUN + neocore-rs)
Documentation=https://github.com/masjeho2/neo-ui
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
EnvironmentFile=-${CONF_DIR}/neo-ui.env
ExecStart=${BIN_DST} --listen \${NEO_UI_LISTEN} --db \${NEO_UI_DB} --static \${NEO_UI_STATIC} --pidfile \${NEO_UI_PIDFILE}
# SIGTERM memicu disconnect bersih (rute + neo0 dikembalikan), state VPN
# tersimpan di DB sehingga saat boot berikutnya VPN otomatis ON jika terakhir ON.
KillSignal=SIGTERM
TimeoutStopSec=20
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable neo-ui >/dev/null
systemctl restart neo-ui
sleep 2

hdr "Selesai"
if systemctl is-active --quiet neo-ui; then
    log "neo-ui aktif dan otomatis jalan saat boot (systemctl enable neo-ui)."
    IP=$(hostname -I 2>/dev/null | awk '{print $1}')
    echo
    echo -e "  Panel   : ${CB}http://${IP:-127.0.0.1}:${PORT}${NC}"
    echo -e "  Login   : ${YB}admin / admin${NC} (segera ganti di menu Pengaturan)"
    echo -e "  Config  : ${CONF_DIR}/neo-ui.env"
    echo -e "  DB      : ${DB_PATH}"
    echo -e "  Log     : journalctl -u neo-ui -f"
    echo -e "  CLI     : neo-ui status | stop | start | restart"
    echo
    warn "Ganti password admin di menu Pengaturan setelah login pertama."
else
    err "service gagal start — cek: journalctl -u neo-ui -n 50 --no-pager"
    exit 1
fi
