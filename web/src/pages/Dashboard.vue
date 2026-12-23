<template>
  <div class="dash">
    <!-- HERO: tombol power + status -->
    <section class="hero" :class="{ on: status.running }">
      <div class="hero-glow" :class="{ on: status.running }"></div>
      <div class="hero-grid" aria-hidden="true"></div>
      <div class="hero-inner">
        <div class="chip" :class="status.running ? 'chip-on' : status.reconnecting ? 'chip-warn' : 'chip-off'">
          <span class="chip-dot"></span>
          {{ status.running ? 'TERSAMBUNG' : status.reconnecting ? 'MENYAMBUNG ULANG…' : 'TERPUTUS' }}
        </div>

        <div class="server-line">
          <template v-if="status.running">
            <span class="proto-badge" :class="protoClass(status.profile?.proto)">{{ protoLabel(status.profile?.proto) }}</span>
            <span class="server-name">{{ profileLabel }}</span>
            <span class="server-addr">{{ status.profile?.address }}:{{ status.profile?.port }}</span>
          </template>
          <template v-else-if="activeProfile">
            <span class="proto-badge" :class="protoClass(activeProfile.proto)">{{ protoLabel(activeProfile.proto) }}</span>
            <span class="server-name muted">{{ activeProfile.name }}</span>
            <span class="server-addr">{{ activeProfile.address }}:{{ activeProfile.port }}</span>
          </template>
          <template v-else>
            <span class="server-name muted">Belum ada koneksi aktif</span>
          </template>
        </div>

        <div class="power-wrap" :class="{ on: status.running }">
          <button
            class="power"
            :class="{ on: status.running, busy: busy }"
            :disabled="busy"
            @click="toggle"
            :title="status.running ? 'Putuskan' : 'Sambungkan'"
          >
            <span class="pulse" v-if="status.running"></span>
            <span class="pulse pulse-2" v-if="status.running"></span>
            <svg viewBox="0 0 24 24" width="46" height="46" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M18.36 6.64a9 9 0 1 1-12.73 0" />
              <line x1="12" y1="2" x2="12" y2="12" />
            </svg>
          </button>
        </div>

        <div class="hero-meta">
          <template v-if="status.running">
            <span>TUN {{ status.tun_name || 'neo0' }}</span>
            <span class="dot">·</span>
            <span>SOCKS5 :{{ status.socks_port }}</span>
            <span class="dot">·</span>
            <span>sejak {{ fmtTime(status.connected_at) }}</span>
            <template v-if="status.reconnect_count > 0">
              <span class="dot">·</span>
              <span>auto-reconnect {{ status.reconnect_count }}×</span>
            </template>
          </template>
          <template v-else-if="status.reconnecting">
            <span>Koneksi terputus — mencoba menyambung ulang otomatis…</span>
            <template v-if="status.last_error">
              <span class="dot">·</span>
              <span class="err-text">{{ status.last_error }}</span>
            </template>
          </template>
          <template v-else>
            <span>Klik tombol untuk menyambungkan trafik PC lewat akun server</span>
          </template>
        </div>
      </div>
    </section>

    <!-- INDIKATOR PROFIL KOSONG -->
    <section v-if="!status.running && !profiles.length" class="setup-hint">
      <div class="hint-icon">!</div>
      <div>
        <b>Belum ada akun tersimpan.</b> Tempel link <code>vless://</code> /
        <code>trojan://</code> / <code>vmess://</code> atau tambah akun manual di bawah.
      </div>
    </section>

    <!-- STATISTIK -->
    <section class="stats-grid">
      <div class="stat-card">
        <div class="stat-head">
          <span class="stat-label">UPLOAD</span>
          <span class="stat-arrow up">↑</span>
        </div>
        <div class="stat-value">{{ fmtBytes(speed.tx) }}<small>/s</small></div>
        <div class="stat-sub">Total {{ fmtBytes(stats.tx_bytes) }}</div>
        <div class="spark" ref="sparkTx"></div>
      </div>
      <div class="stat-card">
        <div class="stat-head">
          <span class="stat-label">DOWNLOAD</span>
          <span class="stat-arrow down">↓</span>
        </div>
        <div class="stat-value">{{ fmtBytes(speed.rx) }}<small>/s</small></div>
        <div class="stat-sub">Total {{ fmtBytes(stats.rx_bytes) }}</div>
        <div class="spark" ref="sparkRx"></div>
      </div>
      <div class="stat-card">
        <div class="stat-head">
          <span class="stat-label">TRAFIK TOTAL</span>
          <span class="stat-arrow">Σ</span>
        </div>
        <div class="stat-value">{{ fmtBytes(stats.tx_bytes + stats.rx_bytes) }}</div>
        <div class="stat-sub">{{ stats.tx_packets + stats.rx_packets }} paket</div>
        <div class="ratio-bar">
          <span class="r-up" :style="{ width: ratioUp + '%' }"></span>
        </div>
      </div>
      <div class="stat-card">
        <div class="stat-head">
          <span class="stat-label">DURASI</span>
          <span class="stat-arrow">◷</span>
        </div>
        <div class="stat-value">{{ durationText }}</div>
        <div class="stat-sub">{{ status.running ? 'sesi aktif' : 'tidak aktif' }}</div>
      </div>
    </section>

    <!-- DAFTAR PROFIL / AKUN -->
    <section class="panel">
      <div class="panel-head">
        <div>
          <h3>Akun Tersimpan</h3>
          <p>Pilih akun untuk dipakai menyambung, atau tambah dari link / manual.</p>
        </div>
        <el-button type="primary" size="small" @click="openProfileDialog()">+ Tambah Akun</el-button>
      </div>

      <div v-if="profiles.length" class="profile-list">
        <div
          v-for="p in profiles"
          :key="p.id"
          class="profile-item"
          :class="{ active: activeProfileId === p.id }"
          @click="selectProfile(p)"
        >
          <span class="proto-badge" :class="protoClass(p.proto)">{{ protoLabel(p.proto) }}</span>
          <div class="profile-info">
            <div class="profile-name">{{ p.name }}</div>
            <div class="profile-addr">{{ p.address }}:{{ p.port }}<template v-if="p.path"> · {{ p.path }}</template></div>
          </div>
          <div class="profile-actions" @click.stop>
            <el-button size="small" type="success" plain :disabled="busy || status.running" @click="connectProfile(p)">Pakai</el-button>
            <el-button size="small" plain @click="openProfileDialog(p)">Edit</el-button>
            <el-button size="small" type="danger" plain @click="removeProfile(p)">Hapus</el-button>
          </div>
        </div>
      </div>
      <div v-else class="empty-profiles">
        Belum ada akun tersimpan. Tempel link di bawah atau tambah manual.
      </div>

      <div class="link-import">
        <el-input v-model="link" placeholder="Tempel link: trojan://... / vless://... / vmess://..." />
        <el-button @click="importLink">Import</el-button>
      </div>
    </section>

    <!-- DIALOG PROFIL -->
    <el-dialog v-model="profileDialog" :title="editingId ? 'Edit Akun' : 'Tambah Akun'" width="560px" class="profile-dialog">
      <el-form label-width="120px">
        <el-form-item label="Nama Akun">
          <el-input v-model="editForm.name" placeholder="mis. SG-1 / Zoom-ID-6" />
        </el-form-item>
        <el-form-item label="Protokol">
          <el-select v-model="editForm.proto" class="proto-select">
            <el-option v-for="p in protos" :key="p" :label="p" :value="p" />
          </el-select>
        </el-form-item>
        <el-form-item label="Server"><el-input v-model="editForm.address" placeholder="IP / domain VPS" /></el-form-item>
        <el-form-item label="Port"><el-input-number v-model="editForm.port" :min="1" :max="65535" /></el-form-item>
        <el-form-item :label="editForm.proto.startsWith('trojan') ? 'Password' : 'UUID'">
          <el-input v-model="editForm.secret" show-password />
        </el-form-item>
        <el-form-item label="SNI">
          <el-input v-model="editForm.sni" placeholder="kosong = sama dengan address; bisa onering:real:bug" />
        </el-form-item>
        <el-form-item label="WS Host">
          <el-input v-model="editForm.ws_host" placeholder="kosong = default" />
        </el-form-item>
        <el-form-item :label="editForm.proto.endsWith('-grpc') ? 'ServiceName' : 'WS Path'">
          <el-input v-model="editForm.path" :placeholder="editForm.proto.endsWith('-grpc') ? 'id-6-vless-grpc' : '/vless-ws'" />
        </el-form-item>
        <el-form-item label="TLS">
          <el-switch v-model="editForm.tls" />
          <span class="inline-hint">matikan untuk security=none</span>
        </el-form-item>
        <el-form-item label="Allow Insecure">
          <el-switch v-model="editForm.allow_insecure" />
        </el-form-item>
        <el-form-item label="Proxy (opsional)">
          <el-input v-model="editForm.proxy" placeholder="ip:port" />
        </el-form-item>
        <el-form-item label="Mode Game">
          <el-switch v-model="editForm.game_mode" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="profileDialog = false">Batal</el-button>
        <el-button type="primary" :loading="savingProfile" @click="saveProfileDialog">Simpan</el-button>
      </template>
    </el-dialog>

    <!-- RUTE BYPASS -->
    <section v-if="status.running && status.routes?.length" class="panel">
      <div class="panel-head">
        <div>
          <h3>Rute Bypass</h3>
          <p>CIDR yang tidak lewat TUN (LAN, IP server, DNS).</p>
        </div>
      </div>
      <div class="route-chips">
        <span class="route-chip" v-for="r in status.routes" :key="r.cidr + r.dev">
          <b>{{ r.cidr }}</b>
          <small>{{ r.dev }}<template v-if="r.via"> via {{ r.via }}</template></small>
        </span>
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { ElMessage } from 'element-plus'
import api, { errMsg } from '../api/client'

const protos = ['vless', 'vmess', 'trojan', 'vless-grpc', 'vmess-grpc', 'trojan-grpc']

const link = ref('')
const busy = ref(false)
const profiles = ref([])
const activeProfileId = ref(null)
const profileDialog = ref(false)
const editingId = ref(null)
const savingProfile = ref(false)
const editForm = reactive({
  name: '', proto: 'vless', secret: '', address: '', port: 443, sni: '', ws_host: '', path: '/vless-ws',
  allow_insecure: true, tls: true, proxy: '', security: 'auto', game_mode: false,
})

const status = reactive({ running: false, desired: false, reconnecting: false, auto_reconnect: true, last_error: null, reconnect_count: 0, profile: null, tun_name: null, socks_port: null, stats: null, routes: [], connected_at: null })
const stats = computed(() => ({
  tx_packets: status.stats?.tx_packets ?? 0,
  rx_packets: status.stats?.rx_packets ?? 0,
  tx_bytes: status.stats?.tx_bytes ?? 0,
  rx_bytes: status.stats?.rx_bytes ?? 0,
}))


// ---- kecepatan & grafik ----
const speed = reactive({ tx: 0, rx: 0 })
const samplesTx = ref([])
const samplesRx = ref([])
const MAX_SAMPLES = 30
let prev = { t: 0, tx: 0, rx: 0 }
let tickTimer = null

const sparkTx = ref(null)
const sparkRx = ref(null)

function pushSample() {
  const s = stats.value
  const now = Date.now()
  if (prev.t && now > prev.t) {
    const dt = (now - prev.t) / 1000
    const dtx = Math.max(0, s.tx_bytes - prev.tx)
    const drx = Math.max(0, s.rx_bytes - prev.rx)
    // hanya hitung bila tidak reset (disconnect -> stats 0)
    if (s.tx_bytes >= prev.tx && s.rx_bytes >= prev.rx) {
      speed.tx = dtx / dt
      speed.rx = drx / dt
    } else {
      speed.tx = 0
      speed.rx = 0
    }
  }
  prev = { t: now, tx: s.tx_bytes, rx: s.rx_bytes }
  samplesTx.value.push(speed.tx)
  samplesRx.value.push(speed.rx)
  if (samplesTx.value.length > MAX_SAMPLES) samplesTx.value.shift()
  if (samplesRx.value.length > MAX_SAMPLES) samplesRx.value.shift()
  drawSpark()
}

function drawSpark() {
  drawOne(sparkTx.value, samplesTx.value, '#00d9ff')
  drawOne(sparkRx.value, samplesRx.value, '#00e676')
}

function drawOne(el, data, color) {
  if (!el) return
  const w = el.clientWidth || 200
  const h = el.clientHeight || 42
  const max = Math.max(...data, 1)
  const n = Math.max(data.length, 2)
  const pts = data.map((v, i) => {
    const x = (i / (n - 1)) * w
    const y = h - 3 - (v / max) * (h - 8)
    return `${x.toFixed(1)},${y.toFixed(1)}`
  })
  const line = pts.length ? `<polyline points="${pts.join(' ')}" fill="none" stroke="${color}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" opacity="0.95"/>` : ''
  const area = pts.length
    ? `<polygon points="0,${h} ${pts.join(' ')} ${w},${h}" fill="${color}" opacity="0.10"/>`
    : ''
  el.innerHTML = `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">${area}${line}</svg>`
}

const activeProfile = computed(() => profiles.value.find((p) => p.id === activeProfileId.value) || null)

const ratioUp = computed(() => {
  const t = stats.value.tx_bytes + stats.value.rx_bytes
  if (!t) return 50
  return Math.round((stats.value.tx_bytes / t) * 100)
})

const profileLabel = computed(() => {
  const p = status.profile
  if (!p) return ''
  return p.ws_host || p.path || p.proto
})

const durationText = computed(() => {
  if (!status.running || !status.connected_at) return '00:00:00'
  const start = new Date(status.connected_at).getTime()
  const s = Math.max(0, Math.floor((Date.now() - start) / 1000))
  const h = String(Math.floor(s / 3600)).padStart(2, '0')
  const m = String(Math.floor((s % 3600) / 60)).padStart(2, '0')
  const sec = String(s % 60).padStart(2, '0')
  return `${h}:${m}:${sec}`
})

function fmtBytes(n) {
  n = Number(n) || 0
  if (n < 1024) return n + ' B'
  if (n < 1048576) return (n / 1024).toFixed(1) + ' KB'
  if (n < 1073741824) return (n / 1048576).toFixed(1) + ' MB'
  return (n / 1073741824).toFixed(2) + ' GB'
}

function fmtTime(iso) {
  if (!iso) return '-'
  try {
    return new Date(iso).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  } catch (_) {
    return '-'
  }
}

function protoLabel(p) {
  if (!p) return ''
  return p.replace('-grpc', ' gRPC').toUpperCase()
}
function protoClass(p) {
  if (!p) return ''
  if (p.startsWith('vless')) return 'p-vless'
  if (p.startsWith('vmess')) return 'p-vmess'
  if (p.startsWith('trojan')) return 'p-trojan'
  return ''
}

async function loadProfiles() {
  try {
    const { data } = await api.get('/profiles')
    profiles.value = data
    if (!activeProfileId.value && data.length) activeProfileId.value = data[0].id
    // pulihkan pilihan terakhir dari localStorage
    const saved = Number(localStorage.getItem('neo_active_profile') || 0)
    if (saved && data.some((p) => p.id === saved)) activeProfileId.value = saved
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

function selectProfile(p) {
  activeProfileId.value = p.id
  localStorage.setItem('neo_active_profile', String(p.id))
}

function openProfileDialog(p) {
  if (p) {
    editingId.value = p.id
    Object.assign(editForm, {
      name: p.name, proto: p.proto, secret: p.secret, address: p.address, port: p.port,
      sni: p.sni || '', ws_host: p.ws_host || '', path: p.path || '',
      allow_insecure: !!p.allow_insecure, tls: !!p.tls, proxy: p.proxy || '',
      security: p.security || 'auto', game_mode: !!p.game_mode,
    })
  } else {
    editingId.value = null
    Object.assign(editForm, {
      name: '', proto: 'vless', secret: '', address: '', port: 443, sni: '', ws_host: '', path: '/vless-ws',
      allow_insecure: true, tls: true, proxy: '', security: 'auto', game_mode: false,
    })
  }
  profileDialog.value = true
}

async function saveProfileDialog() {
  savingProfile.value = true
  try {
    const body = { ...editForm }
    if (editingId.value) {
      await api.post(`/profiles/${editingId.value}`, body)
      ElMessage.success('Akun diperbarui')
    } else {
      const { data } = await api.post('/profiles', body)
      ElMessage.success('Akun disimpan')
      if (data.id) activeProfileId.value = data.id
    }
    profileDialog.value = false
    await loadProfiles()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    savingProfile.value = false
  }
}

async function removeProfile(p) {
  try {
    await api.delete(`/profiles/${p.id}`)
    ElMessage.success('Akun dihapus')
    if (activeProfileId.value === p.id) activeProfileId.value = null
    await loadProfiles()
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function connectProfile(p) {
  busy.value = true
  try {
    selectProfile(p)
    const { data } = await api.post(`/profiles/${p.id}/connect`)
    if (data.status) Object.assign(status, data.status)
    ElMessage.success(`Tersambung ke ${p.name}`)
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

async function loadStatus() {
  try {
    const { data } = await api.get('/client/status')
    Object.assign(status, data)
    if (!data.running) {
      prev = { t: 0, tx: 0, rx: 0 }
      speed.tx = 0
      speed.rx = 0
    }
  } catch (e) {
    // diam
  }
}

async function importLink() {
  try {
    const { data } = await api.post('/client/parse-link', { link: link.value })
    const pr = data.profile
    editingId.value = null
    Object.assign(editForm, {
      name: pr.address || pr.proto,
      proto: pr.proto, secret: pr.secret, address: pr.address, port: pr.port,
      sni: pr.sni || '', ws_host: pr.ws_host || '', path: pr.path || '',
      allow_insecure: !!pr.allow_insecure, tls: pr.tls !== false, proxy: pr.proxy || '',
      security: pr.security || 'auto', game_mode: !!pr.game_mode,
    })
    profileDialog.value = true
    link.value = ''
    ElMessage.success('Link dibaca — simpan sebagai akun')
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function connect() {
  const p = profiles.value.find((x) => x.id === activeProfileId.value)
  if (!p) {
    ElMessage.warning('Pilih akun dulu (atau tambah akun baru)')
    return
  }
  busy.value = true
  try {
    const { data } = await api.post(`/profiles/${p.id}/connect`)
    if (data.status) Object.assign(status, data.status)
    ElMessage.success(`Tersambung ke ${p.name}`)
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

async function disconnect() {
  busy.value = true
  try {
    const { data } = await api.post('/client/disconnect')
    if (data.status) Object.assign(status, data.status)
    else Object.assign(status, { running: false, profile: null, stats: null, routes: [] })
    ElMessage.success('VPN lokal diputus')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

function toggle() {
  if (status.running) disconnect()
  else connect()
}
let clockTimer = null
onMounted(async () => {
  await Promise.all([loadStatus(), loadProfiles()])
  await nextTick()
  drawSpark()
  // poll status tiap 1s untuk kecepatan real-time; UI lain 4s dari layout
  tickTimer = setInterval(async () => {
    await loadStatus()
    pushSample()
  }, 1000)
  clockTimer = setInterval(() => { /* trigger re-render durasi */ durationText.value }, 1000)
})
onUnmounted(() => {
  if (tickTimer) clearInterval(tickTimer)
  if (clockTimer) clearInterval(clockTimer)
})
watch(() => status.stats, () => { drawSpark() })
</script>

<style scoped>
.dash {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

/* ---------- HERO ---------- */
.hero {
  position: relative;
  overflow: hidden;
  border-radius: 22px;
  border: 1px solid rgba(255, 255, 255, 0.07);
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.78), rgba(14, 19, 28, 0.72));
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  box-shadow: var(--shadow-card);
  transition: border-color 0.4s ease, box-shadow 0.4s ease;
}

.hero.on {
  border-color: rgba(0, 230, 118, 0.18);
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.32), 0 0 60px rgba(0, 230, 118, 0.06);
}

.hero-glow {
  position: absolute;
  inset: -40% -10% auto;
  height: 340px;
  background: radial-gradient(closest-side, rgba(255, 82, 82, 0.14), transparent 70%);
  filter: blur(10px);
  transition: background 0.5s ease;
  pointer-events: none;
}

.hero-glow.on {
  background: radial-gradient(closest-side, rgba(0, 230, 118, 0.22), transparent 70%);
  animation: glow-breathe 4.5s ease-in-out infinite;
}

@keyframes glow-breathe {
  0%, 100% { opacity: 0.75; transform: scale(1); }
  50% { opacity: 1; transform: scale(1.06); }
}

.hero-grid {
  position: absolute;
  inset: 0;
  pointer-events: none;
  background-image:
    linear-gradient(rgba(255, 255, 255, 0.035) 1px, transparent 1px),
    linear-gradient(90deg, rgba(255, 255, 255, 0.035) 1px, transparent 1px);
  background-size: 34px 34px;
  mask-image: radial-gradient(ellipse at 50% 35%, rgba(0, 0, 0, 0.85), transparent 72%);
  -webkit-mask-image: radial-gradient(ellipse at 50% 35%, rgba(0, 0, 0, 0.85), transparent 72%);
}

.hero-inner {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 26px 20px 22px;
  text-align: center;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 12px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 1.4px;
}

.chip-off {
  background: rgba(255, 82, 82, 0.12);
  color: #ff5252;
  border: 1px solid rgba(255, 82, 82, 0.25);
}

.chip-on {
  background: rgba(0, 230, 118, 0.12);
  color: #00e676;
  border: 1px solid rgba(0, 230, 118, 0.25);
}

.chip-warn {
  background: rgba(255, 215, 64, 0.12);
  color: #ffd740;
  border: 1px solid rgba(255, 215, 64, 0.25);
}

.err-text {
  color: #ff8a80;
  max-width: 380px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.chip-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  box-shadow: 0 0 8px currentColor;
}

.chip-on .chip-dot {
  animation: breathe 1.8s ease-in-out infinite;
}

.chip-warn .chip-dot {
  animation: breathe 0.9s ease-in-out infinite;
}

.server-line {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  min-height: 22px;
  font-size: 13px;
  color: #cfd8e3;
  max-width: 100%;
}

.server-name {
  font-weight: 600;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.server-name.muted {
  color: #5b6673;
  font-weight: 500;
}

.server-addr {
  color: #5b6673;
  font-family: monospace;
  font-size: 11.5px;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.proto-badge {
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.6px;
  padding: 3px 7px;
  border-radius: 6px;
  color: #0a0e14;
  flex-shrink: 0;
}

.p-vless { background: #00bcd4; }
.p-vmess { background: #7c4dff; color: #fff; }
.p-trojan { background: #ff6e40; }

.power-wrap {
  position: relative;
  margin: 18px 0 14px;
  display: grid;
  place-items: center;
  padding: 10px;
}

.power-wrap::before {
  content: '';
  position: absolute;
  inset: -8px;
  border-radius: 50%;
  background: conic-gradient(from 0deg, rgba(108, 99, 255, 0.0), rgba(108, 99, 255, 0.35), rgba(0, 217, 255, 0.0) 55%, rgba(108, 99, 255, 0.35));
  opacity: 0;
  transition: opacity 0.4s ease;
  animation: spin 7s linear infinite;
}

.power-wrap.on::before {
  opacity: 0.55;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.power {
  position: relative;
  z-index: 1;
  width: 138px;
  height: 138px;
  border-radius: 50%;
  border: none;
  cursor: pointer;
  display: grid;
  place-items: center;
  color: #fff;
  background: radial-gradient(circle at 30% 25%, #2a3342, #141a23 70%);
  box-shadow:
    inset 0 0 0 1px rgba(255, 255, 255, 0.08),
    0 10px 34px rgba(0, 0, 0, 0.45);
  transition: transform 0.18s ease, box-shadow 0.35s ease, background 0.35s ease, color 0.35s ease;
}

.power:hover:not(:disabled) {
  transform: translateY(-3px) scale(1.02);
}

.power:active:not(:disabled) {
  transform: scale(0.96);
}

.power:disabled {
  opacity: 0.7;
  cursor: wait;
}

.power svg {
  filter: drop-shadow(0 0 8px rgba(255, 255, 255, 0.12));
  transition: filter 0.35s ease;
}

.power.on {
  background: radial-gradient(circle at 30% 25%, #1d4d3c, #0f2a22 70%);
  box-shadow:
    inset 0 0 0 1px rgba(0, 230, 118, 0.35),
    0 0 0 8px rgba(0, 230, 118, 0.06),
    0 0 44px rgba(0, 230, 118, 0.32);
  color: #00e676;
}

.power.on svg {
  filter: drop-shadow(0 0 12px rgba(0, 230, 118, 0.65));
}

.power.busy svg {
  animation: breathe 0.9s ease-in-out infinite;
}

.power .pulse {
  position: absolute;
  inset: -14px;
  border-radius: 50%;
  border: 1px solid rgba(0, 230, 118, 0.35);
  animation: pulse 2.4s ease-out infinite;
  pointer-events: none;
}

.power .pulse-2 {
  animation-delay: 1.2s;
}

@keyframes pulse {
  0% { transform: scale(0.92); opacity: 0.8; }
  100% { transform: scale(1.18); opacity: 0; }
}

@keyframes breathe {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}

.hero-meta {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px;
  font-size: 11.5px;
  color: #5b6673;
  max-width: 100%;
}

.hero-meta .dot {
  opacity: 0.5;
}

.setup-hint {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  border-radius: 14px;
  background: rgba(255, 215, 64, 0.07);
  border: 1px solid rgba(255, 215, 64, 0.18);
  color: #cfd8e3;
  font-size: 12.5px;
}

.setup-hint code {
  color: #ffd740;
  font-size: 11.5px;
}

.hint-icon {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: rgba(255, 215, 64, 0.16);
  color: #ffd740;
  display: grid;
  place-items: center;
  font-weight: 700;
  font-size: 13px;
  flex: 0 0 24px;
}

/* ---------- STATS ---------- */
.stats-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}

.stat-card {
  position: relative;
  overflow: hidden;
  border-radius: 16px;
  padding: 15px 16px 12px;
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.74), rgba(15, 20, 29, 0.68));
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  min-width: 0;
  transition: transform 0.2s ease, border-color 0.2s ease, box-shadow 0.2s ease;
}

.stat-card::after {
  content: '';
  position: absolute;
  inset: 0 0 auto;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(0, 217, 255, 0.35), transparent);
  opacity: 0.5;
  pointer-events: none;
}

.stat-card:hover {
  transform: translateY(-2px);
  border-color: rgba(255, 255, 255, 0.13);
  box-shadow: 0 14px 38px rgba(0, 0, 0, 0.34), inset 0 1px 0 rgba(255, 255, 255, 0.06);
}

.stat-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}

.stat-label {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 1.2px;
  color: #56606b;
}

.stat-arrow {
  font-size: 12px;
  color: #56606b;
}

.stat-arrow.up { color: #00d9ff; }
.stat-arrow.down { color: #00e676; }

.stat-value {
  font-size: 21px;
  font-weight: 700;
  letter-spacing: -0.3px;
  color: #fff;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stat-value small {
  font-size: 11px;
  font-weight: 500;
  color: #56606b;
  margin-left: 2px;
}

.stat-sub {
  margin-top: 3px;
  font-size: 11px;
  color: #9aa6b2;
}

.spark {
  height: 42px;
  margin-top: 10px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.025);
  overflow: hidden;
}

.spark svg {
  display: block;
}

.ratio-bar {
  height: 6px;
  margin-top: 15px;
  border-radius: 999px;
  background: rgba(0, 230, 118, 0.20);
  overflow: hidden;
}

.ratio-bar .r-up {
  display: block;
  height: 100%;
  background: #00d9ff;
  border-radius: 999px;
  transition: width 0.5s;
}

/* ---------- PANELS ---------- */
.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}

.panel {
  border-radius: 16px;
  padding: 16px 18px;
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.74), rgba(15, 20, 29, 0.68));
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-card);
}

.panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 12px;
}

.panel-head.clickable {
  cursor: pointer;
  margin-bottom: 0;
}

.panel-head h3 {
  margin: 0;
  font-size: 13.5px;
  font-weight: 600;
}

.panel-head p {
  margin: 4px 0 0;
  font-size: 11.5px;
  color: #56606b;
  line-height: 1.45;
}

.caret {
  font-size: 16px;
  color: #56606b;
  transition: transform 0.2s;
  line-height: 1;
}

.caret.open {
  transform: rotate(180deg);
}

.row-form {
  display: flex;
  gap: 8px;
  margin-bottom: 10px;
  flex-wrap: wrap;
}

.row-form > * {
  flex: 1 1 120px;
  min-width: 0;
}

.profile-body {
  margin-top: 14px;
  padding-top: 6px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
}

.inline-hint {
  margin-left: 10px;
  font-size: 11px;
  color: #56606b;
}

.route-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.route-chip {
  display: inline-flex;
  flex-direction: column;
  padding: 5px 9px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid rgba(255, 255, 255, 0.05);
  font-size: 11px;
  color: #cfd8e3;
}

.route-chip b {
  font-family: monospace;
  font-weight: 600;
  font-size: 11px;
}

.route-chip small {
  font-size: 9.5px;
  color: #56606b;
  margin-top: 1px;
}

.profile-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 12px;
}

.profile-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px solid rgba(255, 255, 255, 0.06);
  background: rgba(255, 255, 255, 0.025);
  cursor: pointer;
  transition: border-color 0.18s ease, background 0.18s ease, transform 0.18s ease, box-shadow 0.18s ease;
}

.profile-item:hover {
  background: rgba(255, 255, 255, 0.045);
  border-color: rgba(255, 255, 255, 0.12);
  transform: translateY(-1px);
}

.profile-item.active {
  border-color: rgba(0, 217, 255, 0.45);
  background: rgba(0, 217, 255, 0.06);
  box-shadow: 0 0 0 1px rgba(0, 217, 255, 0.15) inset, 0 6px 20px rgba(0, 217, 255, 0.08);
}

.profile-info {
  flex: 1;
  min-width: 0;
}

.profile-name {
  font-size: 13px;
  font-weight: 600;
  color: #fff;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.profile-addr {
  font-size: 11px;
  color: #56606b;
  font-family: monospace;
  margin-top: 2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.profile-actions {
  display: flex;
  gap: 6px;
  flex-shrink: 0;
}

.empty-profiles {
  padding: 18px;
  text-align: center;
  font-size: 12px;
  color: #56606b;
  border: 1px dashed rgba(255, 255, 255, 0.08);
  border-radius: 12px;
  margin-bottom: 12px;
}

.link-import {
  display: flex;
  gap: 8px;
}

.link-import > :first-child {
  flex: 1;
}

.proto-select {
  width: 220px;
  max-width: 100%;
}

@media (max-width: 1060px) {
  .stats-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 760px) {
  .stats-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .grid-2 {
    grid-template-columns: 1fr;
  }

  .hero-inner {
    padding: 20px 14px 18px;
  }

  .hero {
    border-radius: 18px;
  }

  .power-wrap {
    margin: 14px 0 12px;
    padding: 8px;
  }

  .power {
    width: 118px;
    height: 118px;
  }

  .power svg {
    width: 38px;
    height: 38px;
  }

  .server-line {
    font-size: 12.5px;
    gap: 6px;
  }

  .err-text {
    max-width: 100%;
  }

  .stat-card {
    padding: 12px 12px 10px;
    border-radius: 14px;
  }

  .stat-value {
    font-size: 17px;
  }

  .stat-label {
    font-size: 9px;
    letter-spacing: 0.9px;
  }

  .stat-sub {
    font-size: 10px;
  }

  .spark {
    height: 34px;
    margin-top: 8px;
  }

  .panel {
    padding: 14px 12px;
    border-radius: 14px;
  }

  .panel-head {
    flex-wrap: wrap;
    align-items: center;
  }

  .panel-head h3 {
    font-size: 14px;
  }

  .profile-item {
    flex-wrap: wrap;
    gap: 8px 10px;
    padding: 10px;
  }

  .profile-info {
    flex: 1 1 calc(100% - 90px);
  }

  .profile-actions {
    width: 100%;
    justify-content: flex-end;
    padding-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.05);
  }

  .link-import {
    flex-direction: column;
  }

  .link-import > :first-child {
    flex: none;
    width: 100%;
  }

  .link-import .el-button {
    width: 100%;
  }

  .profile-dialog :deep(.el-form-item__content) .el-select,
  .proto-select {
    width: 100% !important;
  }

  .setup-hint {
    font-size: 12px;
    padding: 10px 12px;
  }

  .route-chip b {
    font-size: 10.5px;
  }
}

@media (max-width: 420px) {
  .stat-value {
    font-size: 15px;
  }

  .chip {
    font-size: 9.5px;
    letter-spacing: 1px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .hero-glow.on,
  .power-wrap::before,
  .power .pulse,
  .chip-dot,
  .power.busy svg {
    animation: none !important;
  }
}
</style>
