<template>
  <div>
    <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px">
      <h2 style="margin: 0">VPN Lokal</h2>
      <div>
        <el-button v-if="!status.running" type="success" :loading="busy" :disabled="!profile.secret" @click="connect">
          Sambungkan
        </el-button>
        <el-button v-else type="danger" :loading="busy" @click="disconnect">Putuskan</el-button>
      </div>
    </div>

    <el-alert
      v-if="status.running"
      type="success"
      :closable="false"
      style="margin-bottom: 12px"
      :title="`Tersambung sejak ${status.connected_at || '-'} — TUN ${status.tun_name || 'neo0'} (SOCKS5 :${status.socks_port || '-'})`"
    />
    <el-alert
      v-else
      type="info"
      :closable="false"
      style="margin-bottom: 12px"
      title="Semua trafik PC diarahkan lewat TUN ke akun server VPN. Butuh root (CAP_NET_ADMIN) dan /dev/net/tun."
    />

    <el-card style="margin-bottom: 12px">
      <template #header>
        <span>Profil Akun</span>
        <span style="float: right; color: #909399; font-size: 12px">bisa disimpan di browser</span>
      </template>

      <el-form label-width="130px" size="default">
        <el-form-item label="Dari Server">
          <div style="display: flex; gap: 8px; width: 100%">
            <el-select v-model="fromServer.server_id" placeholder="Server" style="width: 180px" @change="loadInbounds">
              <el-option v-for="s in servers" :key="s.id" :label="s.name" :value="s.id" />
            </el-select>
            <el-select v-model="fromServer.inbound_tag" placeholder="Inbound" style="width: 180px" :disabled="!fromServer.server_id" @change="loadUsers">
              <el-option v-for="i in serverInbounds" :key="i.tag" :label="`${i.tag} (${i.kind})`" :value="i.tag" />
            </el-select>
            <el-select v-model="fromServer.user_name" placeholder="User" style="width: 160px" :disabled="!fromServer.inbound_tag">
              <el-option v-for="u in serverUsers" :key="u.name" :label="u.name" :value="u.name" />
            </el-select>
            <el-button :disabled="!fromServer.user_name" @click="fillFromServer">Ambil Profil</el-button>
          </div>
        </el-form-item>

        <el-form-item label="Atau tempel link">
          <div style="display: flex; gap: 8px; width: 100%">
            <el-input v-model="link" placeholder="vless://... / trojan://... / vmess://..." />
            <el-button @click="fillFromLink">Import</el-button>
          </div>
        </el-form-item>

        <el-divider style="margin: 8px 0" />

        <el-form-item label="Protokol">
          <el-select v-model="profile.proto" style="width: 200px">
            <el-option v-for="p in protos" :key="p" :label="p" :value="p" />
          </el-select>
        </el-form-item>
        <el-form-item label="Server (address)"><el-input v-model="profile.address" placeholder="IP / domain VPS" /></el-form-item>
        <el-form-item label="Port"><el-input-number v-model="profile.port" :min="1" :max="65535" /></el-form-item>
        <el-form-item :label="profile.proto.startsWith('trojan') ? 'Password' : 'UUID'">
          <el-input v-model="profile.secret" show-password />
        </el-form-item>
        <el-form-item label="SNI">
          <el-input v-model="profile.sni" placeholder="kosong = sama dengan address; bisa onering:real:bug" />
        </el-form-item>
        <el-form-item label="WS Host">
          <el-input v-model="profile.ws_host" placeholder="kosong = default" />
        </el-form-item>
        <el-form-item :label="profile.proto.endsWith('-grpc') ? 'ServiceName' : 'WS Path'">
          <el-input v-model="profile.path" :placeholder="profile.proto.endsWith('-grpc') ? 'id-6-vless-grpc' : '/vless-ws'" />
        </el-form-item>
        <el-form-item label="TLS">
          <el-switch v-model="profile.tls" />
        </el-form-item>
        <el-form-item label="Allow Insecure">
          <el-switch v-model="profile.allow_insecure" />
        </el-form-item>
        <el-form-item label="Proxy (opsional)">
          <el-input v-model="profile.proxy" placeholder="ip:port" />
        </el-form-item>
        <el-form-item label="Mode Game">
          <el-switch v-model="profile.game_mode" />
        </el-form-item>
        <el-form-item>
          <el-button @click="saveProfile">Simpan Profil</el-button>
          <el-button v-if="status.running" type="primary" @click="connect" :loading="busy">Sambung Ulang</el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card v-if="status.running">
      <template #header>Statistik TUN</template>
      <el-descriptions :column="4" border>
        <el-descriptions-item label="TX paket">{{ status.stats?.tx_packets ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="TX byte">{{ human(status.stats?.tx_bytes ?? 0) }}</el-descriptions-item>
        <el-descriptions-item label="RX paket">{{ status.stats?.rx_packets ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="RX byte">{{ human(status.stats?.rx_bytes ?? 0) }}</el-descriptions-item>
      </el-descriptions>
      <div style="margin-top: 12px; font-size: 12px; color: #909399">Rute bypass aktif:</div>
      <el-table :data="status.routes" size="small" border style="margin-top: 6px">
        <el-table-column prop="cidr" label="CIDR" />
        <el-table-column prop="via" label="Via" />
        <el-table-column prop="dev" label="Dev" />
      </el-table>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import api, { errMsg } from '../api/client'

const protos = ['vless', 'vmess', 'trojan', 'vless-grpc', 'vmess-grpc', 'trojan-grpc']
const STORAGE_KEY = 'neo_client_profile'

const servers = ref([])
const serverInbounds = ref([])
const serverUsers = ref([])
const fromServer = reactive({ server_id: null, inbound_tag: '', user_name: '' })
const link = ref('')
const busy = ref(false)
const status = reactive({ running: false, stats: null, routes: [], connected_at: null, tun_name: null, socks_port: null })

const blank = {
  proto: 'vless', secret: '', address: '', port: 443, sni: '', ws_host: '', path: '/vless-ws',
  allow_insecure: true, tls: true, proxy: '', security: 'auto', game_mode: false,
}
const profile = reactive({ ...blank })

function human(n) {
  if (n < 1024) return n + ' B'
  if (n < 1048576) return (n / 1024).toFixed(1) + ' KB'
  if (n < 1073741824) return (n / 1048576).toFixed(1) + ' MB'
  return (n / 1073741824).toFixed(2) + ' GB'
}

function saveProfile() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(profile))
  ElMessage.success('Profil disimpan di browser')
}

async function loadStatus() {
  try {
    const { data } = await api.get('/client/status')
    Object.assign(status, data)
  } catch (e) {
    // diam saat awal
  }
}

async function loadServers() {
  try {
    const { data } = await api.get('/servers')
    servers.value = data
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function loadInbounds() {
  fromServer.inbound_tag = ''
  fromServer.user_name = ''
  serverInbounds.value = []
  try {
    const { data } = await api.get(`/servers/${fromServer.server_id}/config`)
    serverInbounds.value = data.inbounds
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function loadUsers() {
  fromServer.user_name = ''
  serverUsers.value = []
  try {
    const { data } = await api.get(`/servers/${fromServer.server_id}/config`)
    serverUsers.value = data.users.filter((u) => u.inbound_tag === fromServer.inbound_tag)
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function fillFromServer() {
  try {
    const { data } = await api.post('/client/profile/from-server', { ...fromServer })
    Object.assign(profile, data.profile)
    ElMessage.success('Profil diambil dari server')
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function fillFromLink() {
  try {
    const { data } = await api.post('/client/parse-link', { link: link.value })
    Object.assign(profile, data.profile)
    ElMessage.success('Link di-import')
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function connect() {
  busy.value = true
  try {
    const { data } = await api.post('/client/connect', { profile: { ...profile } })
    Object.assign(status, data.status || {})
    ElMessage.success('VPN lokal tersambung')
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
    Object.assign(status, data.status || {})
    ElMessage.success('VPN lokal diputus')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

let timer = null
onMounted(async () => {
  const saved = localStorage.getItem(STORAGE_KEY)
  if (saved) {
    try { Object.assign(profile, JSON.parse(saved)) } catch (_) {}
  }
  await Promise.all([loadStatus(), loadServers()])
  timer = setInterval(loadStatus, 3000)
})
onUnmounted(() => { if (timer) clearInterval(timer) })
</script>
