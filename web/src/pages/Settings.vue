<template>
  <div class="settings">
    <div class="panel">
      <h3>Auto-Reconnect &amp; Status Lintas Reboot</h3>
      <p class="desc">
        Saat aktif, panel memantau tunnel (TUN, core, rute, koneksi ke server) dan
        menyambung ulang otomatis bila koneksi putus atau jaringan berpindah.
        Status VPN terakhir (ON/OFF) disimpan di database: bila VPN sedang ON
        saat neo-ui/PC dimatikan, ia akan otomatis ON lagi saat neo-ui start
        (desired ON). Bila OFF, tetap OFF.
      </p>
      <el-form label-width="180" style="max-width: 520px">
        <el-form-item label="Auto-Reconnect">
          <el-switch v-model="autoReconnect" @change="saveAutoReconnect" :loading="loadingAuto" />
          <span class="inline-hint">watchdog tiap 5 detik</span>
        </el-form-item>
        <el-form-item label="Status VPN tersimpan">
          <span class="state-text">{{ status.desired ? 'ON (akan tersambung otomatis saat start)' : 'OFF (tidak tersambung saat start)' }}</span>
        </el-form-item>
      </el-form>
    </div>

    <div class="panel">
      <h3>Ganti Password Admin</h3>
      <p class="desc">Setelah password diganti Anda akan keluar dan harus login ulang.</p>
      <el-form label-width="150" style="max-width: 460px">
        <el-form-item label="Password Lama">
          <el-input v-model="cur" type="password" show-password />
        </el-form-item>
        <el-form-item label="Password Baru">
          <el-input v-model="next" type="password" show-password placeholder="minimal 8 karakter" />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="save" :loading="saving">Simpan</el-button>
        </el-form-item>
      </el-form>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import api, { errMsg } from '../api/client'

const cur = ref('')
const next = ref('')
const saving = ref(false)
const autoReconnect = ref(true)
const loadingAuto = ref(false)
const status = reactive({ desired: false, running: false })
const router = useRouter()

async function loadStatus() {
  try {
    const { data } = await api.get('/client/status')
    autoReconnect.value = data.auto_reconnect !== false
    status.desired = !!data.desired
    status.running = !!data.running
  } catch (e) {
    // diam
  }
}

async function saveAutoReconnect(val) {
  loadingAuto.value = true
  try {
    await api.post('/client/auto-reconnect', { enabled: !!val })
    ElMessage.success(val ? 'Auto-reconnect aktif' : 'Auto-reconnect nonaktif')
  } catch (e) {
    ElMessage.error(errMsg(e))
    autoReconnect.value = !val
  } finally {
    loadingAuto.value = false
  }
}

onMounted(loadStatus)

async function save() {
  saving.value = true
  try {
    await api.post('/auth/password', {
      current_password: cur.value,
      new_password: next.value,
    })
    ElMessage.success('Password diganti, silakan login ulang')
    localStorage.removeItem('token')
    router.push('/login')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}
</script>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.panel {
  position: relative;
  overflow: hidden;
  border-radius: 16px;
  padding: 18px 20px;
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.74), rgba(15, 20, 29, 0.68));
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-card);
  max-width: 640px;
  transition: border-color 0.2s ease;
}

.panel::after {
  content: '';
  position: absolute;
  inset: 0 0 auto;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(0, 217, 255, 0.3), transparent);
  opacity: 0.45;
  pointer-events: none;
}

.panel:hover {
  border-color: rgba(255, 255, 255, 0.12);
}

.inline-hint {
  margin-left: 10px;
  font-size: 11px;
  color: #5b6673;
}

.state-text {
  font-size: 12.5px;
  color: #cfd8e3;
}

h3 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.desc {
  margin: 5px 0 18px;
  font-size: 11.5px;
  color: #5b6673;
  line-height: 1.55;
}

@media (max-width: 640px) {
  .settings {
    gap: 12px;
  }

  .panel {
    padding: 14px 12px;
    border-radius: 14px;
    max-width: 100%;
  }

  .desc {
    margin-bottom: 14px;
    font-size: 11.5px;
  }

  .inline-hint {
    display: block;
    margin: 6px 0 0;
  }

  .state-text {
    display: block;
    line-height: 1.5;
  }
}
</style>
