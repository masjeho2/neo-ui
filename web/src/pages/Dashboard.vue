<template>
  <div>
    <h2>Dashboard</h2>
    <el-row :gutter="16">
      <el-col :span="8" v-for="s in servers" :key="s.id">
        <el-card style="margin-bottom: 16px">
          <div style="display: flex; justify-content: space-between; align-items: center">
            <b>{{ s.name }}</b>
            <el-tag :type="s.online ? 'success' : 'danger'">{{ s.online ? 'Online' : 'Offline' }}</el-tag>
          </div>
          <div style="color: #909399; font-size: 13px; margin: 8px 0">{{ s.host }}</div>
          <div>Inbound: {{ s.inbounds }} &nbsp; User: {{ s.users }}</div>
        </el-card>
      </el-col>
    </el-row>
    <el-empty v-if="!servers.length" description="Belum ada server. Tambahkan di menu Server." />
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import api, { errMsg } from '../api/client'
import { ElMessage } from 'element-plus'

const servers = ref([])
onMounted(async () => {
  try {
    const { data } = await api.get('/dashboard/summary')
    servers.value = data.servers
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
})
</script>
