<template>
  <div class="login-wrap">
    <div class="login-glow"></div>
    <div class="login-card">
      <div class="logo">
        <div class="logo-mark">N</div>
        <div>
          <h1>neo-ui</h1>
          <p>local vpn client</p>
        </div>
      </div>
      <form @submit.prevent="submit">
        <label>Username</label>
        <el-input v-model="username" placeholder="admin" autocomplete="username" size="large" />
        <label style="margin-top: 14px">Password</label>
        <el-input v-model="password" type="password" placeholder="••••••••" show-password autocomplete="current-password" size="large" />
        <el-button type="primary" native-type="submit" class="submit" :loading="loading">
          Masuk
        </el-button>
      </form>
    </div>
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

<style scoped>
.login-wrap {
  min-height: 100vh;
  display: grid;
  place-items: center;
  padding: 20px;
  position: relative;
  overflow: hidden;
}

.login-glow {
  position: absolute;
  width: 520px;
  height: 520px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(108, 99, 255, 0.22), rgba(0, 217, 255, 0.08) 45%, transparent 68%);
  filter: blur(30px);
  animation: login-float 9s ease-in-out infinite alternate;
  pointer-events: none;
}

@keyframes login-float {
  from { transform: translate3d(-30px, -20px, 0) scale(1); }
  to { transform: translate3d(30px, 20px, 0) scale(1.08); }
}

.login-card {
  position: relative;
  width: 100%;
  max-width: 380px;
  padding: 30px 28px 26px;
  border-radius: 22px;
  background: rgba(19, 26, 37, 0.78);
  border: 1px solid rgba(255, 255, 255, 0.09);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
  box-shadow: 0 24px 70px rgba(0, 0, 0, 0.5), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  animation: card-in 0.45s cubic-bezier(0.22, 1, 0.36, 1);
}

@keyframes card-in {
  from { opacity: 0; transform: translateY(14px) scale(0.98); }
  to { opacity: 1; transform: translateY(0) scale(1); }
}

@media (max-width: 420px) {
  .login-wrap {
    padding: 14px;
    align-items: start;
    padding-top: 12vh;
  }

  .login-card {
    padding: 24px 18px 20px;
    border-radius: 18px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .login-glow,
  .login-card {
    animation: none !important;
  }
}

.logo {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 26px;
}

.logo-mark {
  width: 42px;
  height: 42px;
  border-radius: 12px;
  background: linear-gradient(135deg, #6c63ff, #00d9ff);
  display: grid;
  place-items: center;
  font-weight: 800;
  font-size: 20px;
  color: #0a0e14;
  box-shadow: 0 8px 24px rgba(108, 99, 255, 0.4);
}

.logo h1 {
  margin: 0;
  font-size: 20px;
  letter-spacing: 0.3px;
}

.logo p {
  margin: 1px 0 0;
  font-size: 10px;
  letter-spacing: 1.4px;
  text-transform: uppercase;
  color: #56606b;
}

label {
  display: block;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.6px;
  text-transform: uppercase;
  color: #9aa6b2;
  margin-bottom: 6px;
}

.submit {
  width: 100%;
  margin-top: 22px;
  height: 40px;
  border-radius: 11px;
  font-weight: 600;
}
</style>
