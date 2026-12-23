<template>
  <div>
    <h2>Pengaturan</h2>
    <el-card style="max-width: 480px">
      <h4>Ganti Password Admin</h4>
      <el-form label-width="150">
        <el-form-item label="Password Lama">
          <el-input v-model="cur" type="password" show-password />
        </el-form-item>
        <el-form-item label="Password Baru">
          <el-input v-model="next" type="password" show-password placeholder="minimal 8 karakter" />
        </el-form-item>
        <el-button type="primary" @click="save" :loading="saving">Simpan</el-button>
      </el-form>
    </el-card>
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
