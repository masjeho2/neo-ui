<template>
  <div>
    <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px">
      <h2 style="margin: 0">Inbound</h2>
      <div>
        <el-select v-model="serverId" placeholder="Pilih server" style="width: 220px; margin-right: 8px">
          <el-option v-for="s in servers" :key="s.id" :label="s.name" :value="s.id" />
        </el-select>
        <el-button type="primary" :disabled="!serverId" @click="openAdd">Tambah Inbound</el-button>
        <el-button @click="restart" :disabled="!serverId" :loading="restarting">Restart Service</el-button>
      </div>
    </div>

    <el-table :data="inbounds" border v-loading="loading">
      <el-table-column prop="tag" label="Tag" />
      <el-table-column prop="kind" label="Protokol" width="100" />
      <el-table-column prop="listen" label="Listen" />
      <el-table-column prop="port" label="Port" width="80" />
      <el-table-column prop="transport" label="Transport" width="100" />
      <el-table-column label="Path / Service">
        <template #default="{ row }">{{ row.path || row.service_name || '-' }}</template>
      </el-table-column>
      <el-table-column prop="user_count" label="User" width="80" />
      <el-table-column label="Aksi" width="100">
        <template #default="{ row }">
          <el-button size="small" type="danger" @click="del(row)">Hapus</el-button>
        </template>
      </el-table-column>
    </el-table>

    <el-dialog v-model="dialog" title="Tambah Inbound" width="480px">
      <el-form label-width="110">
        <el-form-item label="Tag"><el-input v-model="form.tag" placeholder="mis. vless-in" /></el-form-item>
        <el-form-item label="Protokol">
          <el-select v-model="form.kind" style="width: 100%">
            <el-option label="vless" value="vless" />
            <el-option label="vmess" value="vmess" />
            <el-option label="trojan" value="trojan" />
          </el-select>
        </el-form-item>
        <el-form-item label="Listen"><el-input v-model="form.listen" placeholder="0.0.0.0" /></el-form-item>
        <el-form-item label="Port"><el-input-number v-model="form.port" :min="1" :max="65535" /></el-form-item>
        <el-form-item label="Transport">
          <el-radio-group v-model="form.transport">
            <el-radio value="ws">WebSocket</el-radio>
            <el-radio value="grpc">gRPC</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="form.transport === 'ws'" label="Path"><el-input v-model="form.path" placeholder="/vless-ws" /></el-form-item>
        <el-form-item v-if="form.transport === 'grpc'" label="Service Name"><el-input v-model="form.service_name" placeholder="opsional" /></el-form-item>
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
const inbounds = ref([])
const loading = ref(false)
const dialog = ref(false)
const saving = ref(false)
const restarting = ref(false)

const blank = {
  tag: '', kind: 'vless', listen: '0.0.0.0', port: 10001,
  transport: 'ws', path: '', service_name: '',
}
const form = reactive({ ...blank })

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
    inbounds.value = data.inbounds
  } catch (e) {
    ElMessage.error(errMsg(e))
    inbounds.value = []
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
    await api.post(`/servers/${serverId.value}/inbounds`, form)
    dialog.value = false
    ElMessage.success('Inbound ditambahkan, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}

async function del(row) {
  await ElMessageBox.confirm(`Hapus inbound ${row.tag}?`, 'Konfirmasi', { type: 'warning' })
  try {
    await api.delete(`/servers/${serverId.value}/inbounds/${row.tag}`)
    ElMessage.success('Terhapus, service di-restart')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

async function restart() {
  restarting.value = true
  try {
    await api.post(`/servers/${serverId.value}/restart`)
    ElMessage.success('Service di-restart')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    restarting.value = false
  }
}

onMounted(loadServers)
</script>
