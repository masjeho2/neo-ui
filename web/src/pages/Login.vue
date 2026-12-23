<template>
  <div style="display: flex; align-items: center; justify-content: center; min-height: 100vh">
    <el-card style="width: 360px">
      <h2 style="margin-top: 0">neo-ui</h2>
      <el-form @submit.prevent="submit">
        <el-form-item>
          <el-input v-model="username" placeholder="Username" />
        </el-form-item>
        <el-form-item>
          <el-input v-model="password" type="password" placeholder="Password" show-password />
        </el-form-item>
        <el-button type="primary" native-type="submit" style="width: 100%" :loading="loading">
          Masuk
        </el-button>
      </el-form>
    </el-card>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import api, { errMsg } from '../api/client'

const username = ref('')
const password = ref('')
const loading = ref(false)
const router = useRouter()

async function submit() {
  loading.value = true
  try {
    const { data } = await api.post('/auth/login', {
      username: username.value,
      password: password.value,
    })
    localStorage.setItem('token', data.token)
    router.push('/')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    loading.value = false
  }
}
</script>
