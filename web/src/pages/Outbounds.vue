<template>
  <div>
    <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px">
      <h2 style="margin: 0">Outbound</h2>
      <div>
        <el-select v-model="serverId" placeholder="Pilih server" style="width: 220px; margin-right: 8px">
          <el-option v-for="s in servers" :key="s.id" :label="s.name" :value="s.id" />
        </el-select>
        <el-button type="primary" :disabled="!serverId" @click="openAdd">Tambah Outbound</el-button>
      </div>
    </div>

    <el-alert v-if="serverId" type="info" :closable="false" style="margin-bottom: 12px"
      title="Didukung core: direct, block, http & socks (TCP). Tipe lain tersimpan di config dan berlaku saat core mendukungnya. UDP lewat proxy belum didukung (fallback direct)." />

    <el-table :data="outbounds" border v-loading="loading">
      <el-table-column prop="tag" label="Tag" />
      <el-table-column prop="kind" label="Tipe" width="130" />
      <el-table-column label="Server">
        <template #default="{ row }">{{ row.server || '-' }}</template>
      </el-table-column>
      <el-table-column prop="server_port" label="Port" width="90">
        <template #default="{ row }">{{ row.server_port || '-' }}</template>
      </el-table-column>
      <el-table-column label="Aksi" width="100">
        <template #default="{ row }">
          <el-button size="small" type="danger" @click="del(row)">Hapus</el-button>
        </template>
      </el-table-column>
    </el-table>

    <el-dialog v-model="dialog" title="Tambah Outbound" width="480px">
      <el-form label-width="120">
        <el-form-item label="Tipe">
          <el-select v-model="form.kind" style="width: 100%">
            <el-option v-for="t in types" :key="t" :label="t" :value="t" />
          </el-select>
        </el-form-item>
        <el-form-item label="Tag"><el-input v-model="form.tag" placeholder="mis. direct / sg-hys" /></el-form-item>
        <template v-if="remote">
          <el-form-item label="Server"><el-input v-model="form.server" placeholder="host / IP" /></el-form-item>
          <el-form-item label="Server Port"><el-input-number v-model="form.server_port" :min="1" :max="65535" /></el-form-item>
        </template>
        <el-form-item v-if="needsUuid" label="UUID"><el-input v-model="form.uuid" placeholder="UUID user" /></el-form-item>
        <el-form-item v-if="needsPassword" label="Password"><el-input v-model="form.password" show-password /></el-form-item>
        <el-form-item v-if="form.kind === 'shadowsocks'" label="Method">
          <el-select v-model="form.method" style="width: 100%" allow-create filterable>
            <el-option v-for="m in ssMethods" :key="m" :label="m" :value="m" />
          </el-select>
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
import { ref, onMounted, watch, reactive, computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import api, { errMsg } from '../api/client'

const servers = ref([])
const serverId = ref(null)
const outbounds = ref([])
const types = ref([])
const loading = ref(false)
const dialog = ref(false)
const saving = ref(false)

const ssMethods = [
  '2022-blake3-aes-128-gcm', '2022-blake3-aes-256-gcm', '2022-blake3-chacha20-poly1305',
  'aes-128-gcm', 'aes-256-gcm', 'chacha20-ietf-poly1305',
]

const blank = {
  tag: '', kind: 'direct', server: '', server_port: 443,
  password: '', uuid: '', method: '2022-blake3-aes-128-gcm',
}
const form = reactive({ ...blank })

const remote = computed(() =>
  ['http', 'socks', 'shadowsocks', 'vmess', 'vless', 'trojan', 'hysteria2', 'tuic'].includes(form.kind)
)
const needsPassword = computed(() =>
  ['shadowsocks', 'trojan', 'hysteria2', 'tuic'].includes(form.kind)
)
const needsUuid = computed(() => ['vmess', 'vless', 'tuic'].includes(form.kind))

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
    const { data } = await api.get(`/servers/${serverId.value}/outbounds`)
    outbounds.value = data.outbounds
    types.value = data.types
  } catch (e) {
    ElMessage.error(errMsg(e))
    outbounds.value = []
  } finally {
    loading.value = false
  }
}

watch(serverId, load)

function openAdd() {
  Object.assign(form, blank)
  dialog.value = true
}

async function save() {
  saving.value = true
  try {
    await api.post(`/servers/${serverId.value}/outbounds`, {
      tag: form.tag,
      kind: form.kind,
      server: form.server || null,
      server_port: form.server_port || null,
      password: form.password || null,
      uuid: form.uuid || null,
      method: form.method || null,
    })
    dialog.value = false
    ElMessage.success('Outbound ditambahkan, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}

async function del(row) {
  await ElMessageBox.confirm(`Hapus outbound ${row.tag}?`, 'Konfirmasi', { type: 'warning' })
  try {
    await api.delete(`/servers/${serverId.value}/outbounds/${row.tag}`)
    ElMessage.success('Terhapus, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

onMounted(loadServers)
</script>
