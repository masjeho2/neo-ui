<template>
  <div class="shell">
    <aside class="side">
      <div class="brand">
        <div class="brand-mark">N</div>
        <div>
          <div class="brand-name">neo-ui</div>
          <div class="brand-sub">local vpn client</div>
        </div>
      </div>

      <nav class="nav">
        <router-link to="/" class="nav-item" exact-active-class="active">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 13h8V3H3zM13 21h8v-10h-8zM3 21h8v-6H3zM13 8h8V3h-8z" />
          </svg>
          <span>Dashboard</span>
        </router-link>
        <router-link to="/connections" class="nav-item" active-class="active">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="10" />
            <line x1="2" y1="12" x2="22" y2="12" />
            <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
          </svg>
          <span>Koneksi</span>
        </router-link>
        <router-link to="/settings" class="nav-item" active-class="active">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
          </svg>
          <span>Pengaturan</span>
        </router-link>
      </nav>

      <div class="side-foot">
        <div class="conn-dot" :class="{ on: connected }"></div>
        <div class="side-status">
          <span>{{ connected ? 'Tersambung' : 'Terputus' }}</span>
          <small>{{ connected ? status.tun_name || 'neo0' : 'VPN lokal' }}</small>
        </div>
      </div>
    </aside>

    <div class="main">
      <header class="topbar">
        <div class="topbar-title">{{ $route.path === '/settings' ? 'Pengaturan' : $route.path === '/connections' ? 'Koneksi' : 'Dashboard' }}</div>
        <button class="logout" @click="logout">
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
            <polyline points="16 17 21 12 16 7" />
            <line x1="21" y1="12" x2="9" y2="12" />
          </svg>
          Keluar
        </button>
      </header>

      <main class="content">
        <router-view />
      </main>
    </div>

    <div class="client-bus" ref="busEl"></div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { useRouter } from 'vue-router'
import api from '../api/client'

const router = useRouter()
const connected = ref(false)
const status = ref({})
let timer = null

async function poll() {
  try {
    const { data } = await api.get('/client/status')
    status.value = data
    connected.value = !!data.running
  } catch (e) {
    // abaikan saat polling
  }
}

function logout() {
  localStorage.removeItem('token')
  router.push('/login')
}

onMounted(() => {
  poll()
  timer = setInterval(poll, 4000)
})
onUnmounted(() => clearInterval(timer))
</script>

<style scoped>
.shell {
  display: flex;
  min-height: 100vh;
}

.side {
  width: 232px;
  flex: 0 0 232px;
  display: flex;
  flex-direction: column;
  padding: 22px 14px 18px;
  background: rgba(10, 14, 20, 0.72);
  border-right: 1px solid rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px);
  position: sticky;
  top: 0;
  height: 100vh;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px 26px;
}

.brand-mark {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: linear-gradient(135deg, #6c63ff, #00d9ff);
  display: grid;
  place-items: center;
  font-weight: 800;
  font-size: 16px;
  color: #0a0e14;
  box-shadow: 0 6px 20px rgba(108, 99, 255, 0.35);
}

.brand-name {
  font-weight: 700;
  font-size: 17px;
  letter-spacing: 0.3px;
}

.brand-sub {
  font-size: 10px;
  color: #56606b;
  text-transform: uppercase;
  letter-spacing: 1.2px;
  margin-top: 1px;
}

.nav {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 11px;
  color: #9aa6b2;
  text-decoration: none;
  font-size: 13.5px;
  font-weight: 500;
  transition: background 0.15s, color 0.15s;
}

.nav-item:hover {
  background: rgba(255, 255, 255, 0.04);
  color: #fff;
}

.nav-item.active {
  background: linear-gradient(90deg, rgba(108, 99, 255, 0.22), rgba(0, 217, 255, 0.08));
  color: #fff;
  box-shadow: inset 2px 0 0 #00d9ff;
}

.side-foot {
  margin-top: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid rgba(255, 255, 255, 0.05);
}

.conn-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #56606b;
  flex: 0 0 8px;
}

.conn-dot.on {
  background: #00e676;
  box-shadow: 0 0 10px rgba(0, 230, 118, 0.8);
}

.side-status {
  display: flex;
  flex-direction: column;
  font-size: 12px;
  color: #cfd8e3;
}

.side-status small {
  color: #56606b;
  font-size: 10.5px;
  margin-top: 1px;
}

.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.topbar {
  height: 60px;
  padding: 0 28px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  backdrop-filter: blur(10px);
  position: sticky;
  top: 0;
  z-index: 5;
  background: rgba(10, 14, 20, 0.55);
}

.topbar-title {
  font-size: 16px;
  font-weight: 600;
  letter-spacing: 0.2px;
}

.logout {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.08);
  color: #9aa6b2;
  padding: 7px 13px;
  border-radius: 10px;
  font-size: 12.5px;
  cursor: pointer;
  transition: all 0.15s;
}

.logout:hover {
  color: #fff;
  border-color: rgba(255, 255, 255, 0.18);
  background: rgba(255, 255, 255, 0.07);
}

.content {
  padding: 26px 28px 40px;
  max-width: 1180px;
  width: 100%;
}

@media (max-width: 860px) {
  .side {
    width: 70px;
    flex-basis: 70px;
    padding: 18px 8px;
  }
  .brand > div:last-child,
  .nav-item span,
  .side-status {
    display: none;
  }
  .brand {
    justify-content: center;
    padding: 4px 0 18px;
  }
  .nav-item {
    justify-content: center;
  }
  .side-foot {
    justify-content: center;
  }
  .content {
    padding: 18px 14px 30px;
  }
  .topbar {
    padding: 0 16px;
  }
}
</style>
