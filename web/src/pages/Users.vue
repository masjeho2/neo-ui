<template>
  <div>
    <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px">
      <h2 style="margin: 0">User</h2>
      <div>
        <el-select v-model="serverId" placeholder="Pilih server" style="width: 220px; margin-right: 8px">
          <el-option v-for="s in servers" :key="s.id" :label="s.name" :value="s.id" />
        </el-select>
        <el-button type="primary" :disabled="!serverId" @click="openAdd">Tambah User</el-button>
        <el-button @click="loadStats" :disabled="!serverId" :loading="loadingStats">Refresh Traffic</el-button>
      </div>
    </div>

    <el-table :data="users" border v-loading="loading">
      <el-table-column prop="name" label="Nama" />
      <el-table-column prop="inbound_tag" label="Inbound" width="140" />
      <el-table-column prop="credential_type" label="Tipe" width="100" />
      <el-table-column prop="credential" label="Kredensial">
        <template #default="{ row }">
          <span style="font-family: monospace; font-size: 12px">{{ row.credential }}</span>
        </template>
      </el-table-column>
      <el-table-column label="Up" width="110">
        <template #default="{ row }">{{ fmtBytes(traffic[row.name]?.up) }}</template>
      </el-table-column>
      <el-table-column label="Down" width="110">
        <template #default="{ row }">{{ fmtBytes(traffic[row.name]?.down) }}</template>
      </el-table-column>
      <el-table-column label="Online IPs">
        <template #default="{ row }">
          <el-tag v-for="ip in online[row.name] || []" :key="ip" size="small" style="margin-right: 4px">{{ ip }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column label="Aksi" width="100">
        <template #default="{ row }">
          <el-button size="small" type="danger" @click="del(row)">Hapus</el-button>
        </template>
      </el-table-column>
    </el-table>

    <el-dialog v-model="dialog" title="Tambah User" width="480px">
      <el-form label-width="110">
        <el-form-item label="Inbound">
          <el-select v-model="form.inbound_tag" style="width: 100%">
            <el-option v-for="i in inbounds" :key="i.tag" :label="`${i.tag} (${i.kind})`" :value="i.tag" />
          </el-select>
        </el-form-item>
        <el-form-item label="Nama"><el-input v-model="form.name" placeholder="mis. budi" /></el-form-item>
        <el-form-item v-if="form.kind !== 'trojan'" label="UUID">
          <el-input v-model="form.uuid" placeholder="kosongkan untuk generate otomatis" />
        </el-form-item>
        <el-form-item v-if="form.kind === 'trojan'" label="Password">
          <el-input v-model="form.password" placeholder="kosongkan untuk generate otomatis" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">Batal</el-button>
        <el-button type="primary" @click="save" :loading="saving">Simpan &amp; Restart</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, watch, reactive } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import api, { errMsg } from '../api/client'

const servers = ref([])
const serverId = ref(null)
const users = ref([])
const inbounds = ref([])
const traffic = ref({})
const online = ref({})
const loading = ref(false)
const loadingStats = ref(false)
const dialog = ref(false)
const saving = ref(false)

const form = reactive({
  inbound_tag: '', name: '', uuid: '', password: '', kind: 'vless',
})

function fmtBytes(n) {
  if (n === undefined || n === null) return '-'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let v = n
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(1)} ${units[i]}`
}

async function loadServers() {
  try {
    const { data } = await api.get('/servers')
    servers.value = data
    if (data.length && !serverId.value) serverId.value = data[0].id
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function load() {
  if (!serverId.value) return
  loading.value = true
  try {
    const { data } = await api.get(`/servers/${serverId.value}/config`)
    users.value = data.users
    inbounds.value = data.inbounds
  } catch (e) {
    ElMessage.error(errMsg(e))
    users.value = []
  } finally {
    loading.value = false
  }
}

async function loadStats() {
  if (!serverId.value) return
  loadingStats.value = true
  try {
    const [st, on] = await Promise.all([
      api.get(`/servers/${serverId.value}/stats`),
      api.get(`/servers/${serverId.value}/online`),
    ])
    const t = {}
    for (const u of st.data.users) t[u.name] = u
    traffic.value = t
    online.value = on.data
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    loadingStats.value = false
  }
}

watch(serverId, () => { load(); loadStats() })

function openAdd() {
  form.inbound_tag = inbounds.value[0]?.tag || ''
  form.name = ''
  form.uuid = ''
  form.password = ''
  form.kind = inbounds.value.find((i) => i.tag === form.inbound_tag)?.kind || 'vless'
  dialog.value = true
}

watch(() => form.inbound_tag, (tag) => {
  form.kind = inbounds.value.find((i) => i.tag === tag)?.kind || 'vless'
})

async function save() {
  saving.value = true
  try {
    await api.post(`/servers/${serverId.value}/users`, {
      inbound_tag: form.inbound_tag,
      name: form.name,
      uuid: form.uuid || null,
      password: form.password || null,
    })
    dialog.value = false
    ElMessage.success('User ditambahkan, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}

async function del(row) {
  await ElMessageBox.confirm(`Hapus user ${row.name}?`, 'Konfirmasi', { type: 'warning' })
  try {
    await api.delete(`/servers/${serverId.value}/users/${row.name}`)
    ElMessage.success('Terhapus, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

onMounted(() => { loadServers() })
</script>
