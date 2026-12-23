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
        <router-link
          v-for="item in navItems"
          :key="item.to"
          :to="item.to"
          class="nav-item"
          :exact-active-class="item.to === '/' ? 'active' : ''"
          :active-class="item.to === '/' ? '' : 'active'"
        >
          <span class="nav-ico" v-html="item.icon"></span>
          <span>{{ item.label }}</span>
        </router-link>
      </nav>

      <div class="side-foot">
        <div class="conn-dot" :class="stateClass"></div>
        <div class="side-status">
          <span>{{ stateText }}</span>
          <small>{{ stateSub }}</small>
        </div>
      </div>
    </aside>

    <div class="main">
      <header class="topbar">
        <div class="top-left">
          <div class="top-brand">N</div>
          <div class="topbar-title">{{ title }}</div>
        </div>
        <div class="top-right">
          <div class="top-pill" :class="stateClass">
            <span class="conn-dot" :class="stateClass"></span>
            <span>{{ stateText }}</span>
          </div>
          <button class="logout" @click="logout" aria-label="Keluar">
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
              <polyline points="16 17 21 12 16 7" />
              <line x1="21" y1="12" x2="9" y2="12" />
            </svg>
            <span class="logout-label">Keluar</span>
          </button>
        </div>
      </header>

      <main class="content">
        <router-view v-slot="{ Component }">
          <transition name="fade" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </main>
    </div>

    <!-- navigasi bawah khusus HP -->
    <nav class="tabbar">
      <router-link
        v-for="item in navItems"
        :key="'tab-' + item.to"
        :to="item.to"
        class="tab-item"
        :exact-active-class="item.to === '/' ? 'active' : ''"
        :active-class="item.to === '/' ? '' : 'active'"
      >
        <span class="tab-ico" v-html="item.icon"></span>
        <span class="tab-label">{{ item.label }}</span>
      </router-link>
    </nav>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import api from '../api/client'

const router = useRouter()
const route = useRoute()

const navItems = [
  {
    to: '/',
    label: 'Dashboard',
    icon: '<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13h8V3H3zM13 21h8v-10h-8zM3 21h8v-6H3zM13 8h8V3h-8z" /></svg>',
  },
  {
    to: '/connections',
    label: 'Koneksi',
    icon: '<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><line x1="2" y1="12" x2="22" y2="12" /><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" /></svg>',
  },
  {
    to: '/settings',
    label: 'Pengaturan',
    icon: '<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>',
  },
]

const connected = ref(false)
const status = ref({})
let timer = null

const stateText = computed(() => {
  if (connected.value) return 'Tersambung'
  if (status.value.reconnecting) return 'Menyambung ulang…'
  return 'Terputus'
})

const stateSub = computed(() => {
  if (connected.value) return status.value.tun_name || 'neo0'
  if (status.value.reconnecting) return 'auto-reconnect'
  return 'VPN lokal'
})

const stateClass = computed(() => {
  if (connected.value) return 'on'
  if (status.value.reconnecting) return 'warn'
  return 'off'
})

const title = computed(() => {
  if (route.path === '/settings') return 'Pengaturan'
  if (route.path === '/connections') return 'Koneksi'
  return 'Dashboard'
})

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

/* ---------- SIDEBAR ---------- */
.side {
  width: 236px;
  flex: 0 0 236px;
  display: flex;
  flex-direction: column;
  padding: 22px 14px 18px;
  background: rgba(9, 13, 19, 0.72);
  border-right: 1px solid rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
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
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: linear-gradient(135deg, #6c63ff, #00d9ff);
  display: grid;
  place-items: center;
  font-weight: 800;
  font-size: 17px;
  color: #0a0e14;
  box-shadow: 0 6px 22px rgba(108, 99, 255, 0.4);
  animation: mark-glow 4s ease-in-out infinite;
}

@keyframes mark-glow {
  0%, 100% { box-shadow: 0 6px 22px rgba(108, 99, 255, 0.35); }
  50% { box-shadow: 0 6px 28px rgba(0, 217, 255, 0.5); }
}

.brand-name {
  font-weight: 700;
  font-size: 17px;
  letter-spacing: 0.3px;
}

.brand-sub {
  font-size: 10px;
  color: #5b6673;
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
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 11px;
  color: #9aa6b2;
  text-decoration: none;
  font-size: 13.5px;
  font-weight: 500;
  transition: background 0.18s ease, color 0.18s ease, transform 0.18s ease;
}

.nav-ico {
  display: inline-flex;
  transition: transform 0.18s ease;
}

.nav-item:hover {
  background: rgba(255, 255, 255, 0.045);
  color: #fff;
}

.nav-item:hover .nav-ico {
  transform: translateX(2px);
}

.nav-item.active {
  background: linear-gradient(90deg, rgba(108, 99, 255, 0.24), rgba(0, 217, 255, 0.07));
  color: #fff;
  box-shadow: inset 2px 0 0 #00d9ff;
}

.nav-item.active .nav-ico {
  color: #00d9ff;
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
  background: #5b6673;
  flex: 0 0 8px;
  transition: background 0.25s ease, box-shadow 0.25s ease;
}

.conn-dot.on {
  background: #00e676;
  box-shadow: 0 0 10px rgba(0, 230, 118, 0.8);
  animation: breathe 2.2s ease-in-out infinite;
}

.conn-dot.warn {
  background: #ffd740;
  box-shadow: 0 0 10px rgba(255, 215, 64, 0.8);
  animation: breathe 1.1s ease-in-out infinite;
}

.conn-dot.off {
  background: #ff5252;
  box-shadow: 0 0 8px rgba(255, 82, 82, 0.55);
}

@keyframes breathe {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}

.side-status {
  display: flex;
  flex-direction: column;
  font-size: 12px;
  color: #cfd8e3;
}

.side-status small {
  color: #5b6673;
  font-size: 10.5px;
  margin-top: 1px;
}

/* ---------- MAIN ---------- */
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
  gap: 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  backdrop-filter: blur(14px);
  -webkit-backdrop-filter: blur(14px);
  position: sticky;
  top: 0;
  z-index: 20;
  background: rgba(8, 11, 17, 0.62);
}

.top-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.top-brand {
  display: none;
  width: 30px;
  height: 30px;
  border-radius: 9px;
  background: linear-gradient(135deg, #6c63ff, #00d9ff);
  place-items: center;
  font-weight: 800;
  font-size: 14px;
  color: #0a0e14;
  flex: 0 0 30px;
  box-shadow: 0 4px 14px rgba(108, 99, 255, 0.35);
}

.topbar-title {
  font-size: 16px;
  font-weight: 600;
  letter-spacing: 0.2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.top-right {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

.top-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 6px 11px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 600;
  color: #9aa6b2;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.07);
  transition: color 0.25s ease, border-color 0.25s ease, background 0.25s ease;
}

.top-pill.on {
  color: #00e676;
  border-color: rgba(0, 230, 118, 0.25);
  background: rgba(0, 230, 118, 0.08);
}

.top-pill.warn {
  color: #ffd740;
  border-color: rgba(255, 215, 64, 0.25);
  background: rgba(255, 215, 64, 0.08);
}

.top-pill.off {
  color: #ff8a80;
  border-color: rgba(255, 82, 82, 0.22);
  background: rgba(255, 82, 82, 0.07);
}

.top-pill .conn-dot {
  width: 6px;
  height: 6px;
  flex-basis: 6px;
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
  transition: all 0.16s ease;
}

.logout:hover {
  color: #fff;
  border-color: rgba(255, 255, 255, 0.18);
  background: rgba(255, 255, 255, 0.07);
}

.logout:active {
  transform: scale(0.96);
}

.content {
  padding: 26px 28px 40px;
  max-width: 1180px;
  width: 100%;
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.16s ease, transform 0.16s ease;
}

.fade-enter-from {
  opacity: 0;
  transform: translateY(5px);
}

.fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

/* ---------- TABBAR HP (default tersembunyi) ---------- */
.tabbar {
  display: none;
}

/* ---------- RESPONSIVE ---------- */
@media (max-width: 860px) {
  .side {
    display: none;
  }

  .top-brand {
    display: grid;
  }

  .topbar {
    height: 54px;
    padding: 0 12px;
  }

  .topbar-title {
    font-size: 15px;
  }

  .top-pill {
    padding: 5px 9px;
    font-size: 11px;
  }

  .logout {
    padding: 7px 9px;
  }

  .logout-label {
    display: none;
  }

  .content {
    padding: 14px 12px calc(84px + env(safe-area-inset-bottom, 0px));
  }

  .tabbar {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 30;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    padding: 6px 8px calc(6px + env(safe-area-inset-bottom, 0px));
    background: rgba(10, 14, 20, 0.86);
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    backdrop-filter: blur(18px);
    -webkit-backdrop-filter: blur(18px);
  }

  .tab-item {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 6px 4px;
    border-radius: 12px;
    text-decoration: none;
    color: #7c8794;
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.2px;
    transition: color 0.18s ease, background 0.18s ease;
  }

  .tab-item:active {
    background: rgba(255, 255, 255, 0.05);
  }

  .tab-item.active {
    color: #00d9ff;
    background: rgba(0, 217, 255, 0.07);
  }

  .tab-item.active::before {
    content: '';
    position: absolute;
    top: 1px;
    left: 50%;
    transform: translateX(-50%);
    width: 18px;
    height: 2px;
    border-radius: 999px;
    background: #00d9ff;
    box-shadow: 0 0 10px rgba(0, 217, 255, 0.8);
  }

  .tab-ico {
    display: inline-flex;
    transition: transform 0.18s ease;
  }

  .tab-item.active .tab-ico {
    transform: translateY(-1px);
  }
}

@media (max-width: 400px) {
  .top-pill span:last-child {
    display: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .brand-mark,
  .conn-dot,
  .fade-enter-active,
  .fade-leave-active {
    animation: none !important;
    transition: none !important;
  }
}
</style>
