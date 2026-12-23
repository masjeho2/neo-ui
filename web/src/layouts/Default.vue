<template>
  <el-container style="min-height: 100vh">
    <el-aside width="200px" style="background: #1d2935">
      <div class="logo">neo-ui</div>
      <el-menu
        :default-active="$route.path"
        background-color="#1d2935"
        text-color="#cfd8dc"
        active-text-color="#409eff"
        router
      >
        <el-menu-item index="/">Dashboard</el-menu-item>
        <el-menu-item index="/client">VPN Lokal</el-menu-item>
        <el-menu-item index="/servers">Server</el-menu-item>
        <el-menu-item index="/inbounds">Inbound</el-menu-item>
        <el-menu-item index="/outbounds">Outbound</el-menu-item>
        <el-menu-item index="/users">User</el-menu-item>
        <el-menu-item index="/settings">Pengaturan</el-menu-item>
      </el-menu>
    </el-aside>
    <el-container>
      <el-header style="background: #fff; display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid #e6ebf0">
        <span style="font-weight: 600">Panel Manajemen VPN</span>
        <el-button text @click="logout">Keluar</el-button>
      </el-header>
      <el-main>
        <router-view />
      </el-main>
    </el-container>
  </el-container>
</template>

<script setup>
import { useRouter } from 'vue-router'
const router = useRouter()
function logout() {
  localStorage.removeItem('token')
  router.push('/login')
}
</script>

<style>
.logo {
  color: #fff;
  font-size: 20px;
  font-weight: 700;
  padding: 18px 20px;
  letter-spacing: 1px;
}
</style>
