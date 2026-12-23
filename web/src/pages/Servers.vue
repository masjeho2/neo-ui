<template>
  <div>
    <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px">
      <h2 style="margin: 0">Server</h2>
      <el-button type="primary" @click="openAdd">Tambah Server</el-button>
    </div>
    <el-table :data="servers" border>
      <el-table-column prop="name" label="Nama" />
      <el-table-column prop="host" label="Host" />
      <el-table-column prop="port" label="Port Agent" width="100" />
      <el-table-column prop="api_key" label="API Key" />
      <el-table-column prop="service_name" label="Service" width="120" />
      <el-table-column label="Aksi" width="220">
        <template #default="{ row }">
          <el-button size="small" @click="ping(row)" :loading="row._pinging">Ping</el-button>
          <el-button size="small" @click="openEdit(row)">Edit</el-button>
          <el-button size="small" type="danger" @click="del(row)">Hapus</el-button>
        </template>
      </el-table-column>
    </el-table>

    <el-dialog v-model="dialog" :title="form.id ? 'Edit Server' : 'Tambah Server'" width="480px">
      <el-form label-width="110">
        <el-form-item label="Nama"><el-input v-model="form.name" /></el-form-item>
        <el-form-item label="Host"><el-input v-model="form.host" placeholder="IP / domain VPS" /></el-form-item>
        <el-form-item label="Port Agent"><el-input-number v-model="form.port" :min="1" :max="65535" /></el-form-item>
        <el-form-item label="API Key"><el-input v-model="form.api_key" placeholder="dari /root/api/.server.key" /></el-form-item>
        <el-form-item label="HTTPS"><el-switch v-model="form.use_https" :active-value="1" :inactive-value="0" /></el-form-item>
        <el-form-item label="Config Path"><el-input v-model="form.config_path" /></el-form-item>
        <el-form-item label="Log Path"><el-input v-model="form.log_path" /></el-form-item>
        <el-form-item label="Service"><el-input v-model="form.service_name" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">Batal</el-button>
        <el-button type="primary" @click="save" :loading="saving">Simpan</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, reactive } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import api, { errMsg } from '../api/client'

const servers = ref([])
const dialog = ref(false)
const saving = ref(false)

const blank = {
  id: null, name: '', host: '', port: 3030, api_key: '',
  use_https: 0, config_path: '/etc/sing-box/server.json',
  log_path: '/var/log/sing-box/access.log', service_name: 'sing-box',
}
const form = reactive({ ...blank })

async function load() {
  try {
    const { data } = await api.get('/servers')
    // tampilkan sebagai boolean untuk el-switch
    servers.value = data.map((s) => ({ ...s, _https: !!s.use_https }))
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

function openAdd() {
  Object.assign(form, blank)
  form.use_https = 0
  dialog.value = true
}

function openEdit(row) {
  Object.assign(form, row)
  form.use_https = row.use_https ? 1 : 0
  // api_key kosong = jangan ubah (backend mempertahankan yang lama)
  form.api_key = ''
  dialog.value = true
}

async function save() {
  saving.value = true
  try {
    if (form.id) {
      await api.post(`/servers/${form.id}`, form)
    } else {
      await api.post('/servers', form)
    }
    dialog.value = false
    ElMessage.success('Tersimpan')
    load()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}

async function del(row) {
  await ElMessageBox.confirm(`Hapus server ${row.name}?`, 'Konfirmasi', { type: 'warning' })
  await api.delete(`/servers/${row.id}`)
  ElMessage.success('Terhapus')
  load()
}

async function ping(row) {
  row._pinging = true
  try {
    const { data } = await api.post(`/servers/${row.id}/ping`)
    if (data.online) ElMessage.success(`${row.name} online`)
    else ElMessage.error(`Offline: ${data.error}`)
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    row._pinging = false
  }
}

onMounted(load)
</script>
