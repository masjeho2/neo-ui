<template>
  <div class="settings">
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
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import api, { errMsg } from '../api/client'

const cur = ref('')
const next = ref('')
const saving = ref(false)
const router = useRouter()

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
.panel {
  border-radius: 16px;
  padding: 18px 20px;
  background: rgba(18, 24, 33, 0.72);
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  max-width: 640px;
}

h3 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.desc {
  margin: 5px 0 18px;
  font-size: 11.5px;
  color: #56606b;
}
</style>
