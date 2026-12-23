<template>
  <div class="conns">
    <!-- Ringkasan -->
    <section class="summary">
      <div class="sum-card">
        <span class="sum-label">KONEKSI AKTIF</span>
        <span class="sum-value">{{ data.count }}</span>
      </div>
      <div class="sum-card">
        <span class="sum-label">TOTAL UPLOAD</span>
        <span class="sum-value up">{{ fmtBytes(data.total_up) }}</span>
      </div>
      <div class="sum-card">
        <span class="sum-label">TOTAL DOWNLOAD</span>
        <span class="sum-value down">{{ fmtBytes(data.total_down) }}</span>
      </div>
      <div class="sum-card">
        <span class="sum-label">STATUS</span>
        <span class="sum-value" :class="online ? 'dot-on' : 'dot-off'">{{ online ? 'Core aktif' : 'Core mati' }}</span>
      </div>
    </section>

    <!-- Filter -->
    <section class="panel">
      <div class="toolbar">
        <el-input v-model="filter" placeholder="Cari host / port / tipe..." clearable />
        <el-select v-model="protoFilter" class="proto-filter" placeholder="Semua tipe" clearable>
          <el-option label="Semua tipe" value="ALL" />
          <el-option label="HTTP" value="HTTP" />
          <el-option label="HTTPS" value="HTTPS" />
          <el-option label="TCP" value="TCP" />
          <el-option label="UDP" value="UDP" />
        </el-select>
        <div class="refresh">
          <span class="pulse-dot" :class="{ on: online }"></span>
          refresh {{ pollSec }}s · <b>{{ filtered.length }}</b> item
        </div>
      </div>

      <div class="table-wrap">
        <table class="conn-table">
          <thead>
            <tr>
              <th style="width: 34px">#</th>
              <th style="width: 82px">Tipe</th>
              <th>Host</th>
              <th style="width: 78px">Port</th>
              <th style="width: 120px">Upload</th>
              <th style="width: 120px">Download</th>
              <th style="width: 92px">Durasi</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(c, i) in paged" :key="c.id">
              <td class="id" data-label="#">{{ page * pageSize + i + 1 }}</td>
              <td :data-label="'Tipe'">
                <span class="proto-tag" :class="'t-' + c.proto.toLowerCase()">{{ c.proto }}</span>
              </td>
              <td class="host" :data-label="'Host'" :title="c.host">{{ c.host }}</td>
              <td class="mono" :data-label="'Port'">{{ c.port }}</td>
              <td :data-label="'Upload'">
                <div class="bytes up">{{ fmtBytes(c.up) }}</div>
                <div class="rate">{{ fmtRate(c.up_rate) }}</div>
              </td>
              <td :data-label="'Download'">
                <div class="bytes down">{{ fmtBytes(c.down) }}</div>
                <div class="rate">{{ fmtRate(c.down_rate) }}</div>
              </td>
              <td class="mono" :data-label="'Durasi'">{{ fmtDuration(c.duration_ms) }}</td>
            </tr>
            <tr v-if="!filtered.length" class="empty-row">
              <td colspan="7" class="empty">
                {{ online ? 'Belum ada koneksi aktif.' : 'Core klien belum berjalan — sambungkan VPN di Dashboard.' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="pager" v-if="filtered.length > pageSize">
        <span class="pager-info">Menampilkan {{ page * pageSize + 1 }}–{{ Math.min((page + 1) * pageSize, filtered.length) }} dari {{ filtered.length }}</span>
        <div class="pager-btns">
          <el-button size="small" :disabled="page === 0" @click="page--">Sebelumnya</el-button>
          <span class="pager-cur">{{ page + 1 }} / {{ pageCount }}</span>
          <el-button size="small" :disabled="page >= pageCount - 1" @click="page++">Berikutnya</el-button>
        </div>
      </div>
      <div class="trunc-note" v-if="data.truncated">
        Menampilkan 2.000 koneksi pertama (dari {{ data.count }} aktif) — gunakan filter untuk mempersempit.
      </div>
    </section>
  </div>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted, onUnmounted } from 'vue'
import api from '../api/client'

const filter = ref('')
const protoFilter = ref('ALL')
const online = ref(false)
const pollSec = 2
const data = reactive({ connections: [], total_up: 0, total_down: 0, count: 0, truncated: false })
const page = ref(0)
const pageSize = 100
let timer = null

const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize)))

const paged = computed(() => {
  const p = Math.min(page.value, pageCount.value - 1)
  return filtered.value.slice(p * pageSize, (p + 1) * pageSize)
})

const filtered = computed(() => {
  const q = filter.value.trim().toLowerCase()
  return data.connections.filter((c) => {
    if (protoFilter.value && protoFilter.value !== 'ALL' && c.proto !== protoFilter.value) return false
    if (!q) return true
    return (
      c.host.toLowerCase().includes(q) ||
      String(c.port).includes(q) ||
      c.proto.toLowerCase().includes(q)
    )
  })
})

function fmtBytes(n) {
  n = Number(n) || 0
  if (n < 1024) return n + ' B'
  if (n < 1048576) return (n / 1024).toFixed(1) + ' KB'
  if (n < 1073741824) return (n / 1048576).toFixed(1) + ' MB'
  return (n / 1073741824).toFixed(2) + ' GB'
}

function fmtRate(n) {
  return fmtBytes(n) + '/s'
}

function fmtDuration(ms) {
  const s = Math.floor((Number(ms) || 0) / 1000)
  const m = Math.floor(s / 60)
  const h = Math.floor(m / 60)
  if (h) return `${h}j ${m % 60}m`
  if (m) return `${m}m ${s % 60}s`
  return `${s}s`
}

async function load() {
  try {
    const { data: d } = await api.get('/client/connections')
    data.connections = d.connections || []
    data.total_up = d.total_up || 0
    data.total_down = d.total_down || 0
    data.count = d.count || 0
    data.truncated = !!d.truncated
    online.value = true
  } catch (e) {
    online.value = false
  }
}

watch([filter, protoFilter], () => { page.value = 0 })

onMounted(() => {
  load()
  timer = setInterval(load, pollSec * 1000)
})
onUnmounted(() => clearInterval(timer))
</script>

<style scoped>
.conns {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.summary {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}

.sum-card {
  position: relative;
  overflow: hidden;
  border-radius: 16px;
  padding: 15px 16px;
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.74), rgba(15, 20, 29, 0.68));
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
  transition: transform 0.2s ease, border-color 0.2s ease;
}

.sum-card::after {
  content: '';
  position: absolute;
  inset: 0 0 auto;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(0, 217, 255, 0.3), transparent);
  opacity: 0.45;
  pointer-events: none;
}

.sum-card:hover {
  transform: translateY(-2px);
  border-color: rgba(255, 255, 255, 0.13);
}

.sum-label {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 1.2px;
  color: #5b6673;
}

.sum-value {
  font-size: 20px;
  font-weight: 700;
  color: #fff;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sum-value.up { color: #00d9ff; }
.sum-value.down { color: #00e676; }
.sum-value.dot-on { color: #00e676; }
.sum-value.dot-off { color: #ff5252; }

.panel {
  border-radius: 16px;
  padding: 16px 18px;
  background: linear-gradient(180deg, rgba(22, 29, 42, 0.74), rgba(15, 20, 29, 0.68));
  border: 1px solid rgba(255, 255, 255, 0.07);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-card);
}

.toolbar {
  display: flex;
  gap: 10px;
  align-items: center;
  margin-bottom: 14px;
  flex-wrap: wrap;
}

.proto-filter {
  width: 150px;
  max-width: 100%;
}

.toolbar > :first-child {
  flex: 1;
  min-width: 180px;
}

.refresh {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11.5px;
  color: #56606b;
  white-space: nowrap;
}

.refresh b {
  color: #9aa6b2;
}

.pulse-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #ff5252;
}

.pulse-dot.on {
  background: #00e676;
  box-shadow: 0 0 8px rgba(0, 230, 118, 0.8);
  animation: dotpulse 1.6s ease-in-out infinite;
}

@keyframes dotpulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.35; }
}

.table-wrap {
  overflow-x: auto;
}

.conn-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12.5px;
}

.conn-table th {
  text-align: left;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 1px;
  text-transform: uppercase;
  color: #56606b;
  padding: 9px 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.07);
  white-space: nowrap;
}

.conn-table td {
  padding: 9px 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.04);
  color: #cfd8e3;
  vertical-align: middle;
}

.conn-table tbody tr:hover td {
  background: rgba(255, 255, 255, 0.025);
}

.conn-table tbody tr {
  transition: background 0.15s ease;
}

.conn-table tr:last-child td {
  border-bottom: none;
}

.id {
  color: #56606b;
  font-family: monospace;
  font-size: 11px;
}

.mono {
  font-family: monospace;
  font-size: 11.5px;
  color: #9aa6b2;
}

.host {
  font-family: monospace;
  font-size: 11.5px;
  color: #fff;
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.proto-tag {
  display: inline-block;
  min-width: 52px;
  text-align: center;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.5px;
  padding: 3px 7px;
  border-radius: 6px;
}

.t-https { background: rgba(0, 230, 118, 0.14); color: #00e676; }
.t-http { background: rgba(255, 215, 64, 0.14); color: #ffd740; }
.t-tcp { background: rgba(108, 99, 255, 0.18); color: #a9a3ff; }
.t-udp { background: rgba(0, 217, 255, 0.14); color: #00d9ff; }

.bytes {
  font-family: monospace;
  font-size: 11.5px;
}

.bytes.up { color: #00d9ff; }
.bytes.down { color: #00e676; }

.rate {
  font-size: 10px;
  color: #56606b;
  font-family: monospace;
  margin-top: 1px;
}

.empty {
  text-align: center;
  padding: 40px 10px !important;
  color: #56606b;
  font-size: 12.5px;
}

.pager {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  flex-wrap: wrap;
}

.pager-info {
  font-size: 11.5px;
  color: #56606b;
}

.pager-btns {
  display: flex;
  align-items: center;
  gap: 8px;
}

.pager-cur {
  font-size: 11.5px;
  color: #9aa6b2;
  font-family: monospace;
  min-width: 52px;
  text-align: center;
}

.trunc-note {
  margin-top: 10px;
  font-size: 11px;
  color: #ffd740;
  opacity: 0.85;
}

@media (max-width: 1000px) {
  .summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .conns {
    gap: 10px;
  }

  .summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .sum-card {
    padding: 11px 12px;
    border-radius: 14px;
    gap: 4px;
  }

  .sum-label {
    font-size: 9px;
    letter-spacing: 0.9px;
  }

  .sum-value {
    font-size: 15px;
  }

  .panel {
    padding: 12px 10px;
    border-radius: 14px;
  }

  .toolbar {
    gap: 8px;
    margin-bottom: 10px;
  }

  .toolbar > :first-child {
    flex: 1 1 100%;
    min-width: 0;
  }

  .proto-filter {
    flex: 1;
    width: auto;
  }

  .refresh {
    margin-left: auto;
    font-size: 10.5px;
  }

  /* tabel jadi kartu */
  .table-wrap {
    overflow-x: visible;
  }

  .conn-table thead {
    display: none;
  }

  .conn-table,
  .conn-table tbody {
    display: block;
    width: 100%;
  }

  .conn-table tbody {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .conn-table tbody tr {
    display: grid;
    grid-template-columns: auto 1fr auto;
    grid-template-areas:
      'id proto dur'
      'host host host'
      'up down port';
    gap: 6px 10px;
    padding: 10px 11px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.06);
    background: rgba(255, 255, 255, 0.025);
  }

  .conn-table tbody tr:hover td {
    background: transparent;
  }

  .conn-table td {
    display: block;
    padding: 0 !important;
    border: none !important;
    min-width: 0;
  }

  .conn-table td[data-label='#'] {
    grid-area: id;
    align-self: center;
  }

  .conn-table td[data-label='Tipe'] {
    grid-area: proto;
    align-self: center;
  }

  .conn-table td[data-label='Host'] {
    grid-area: host;
    max-width: 100%;
    width: 100%;
    padding: 2px 0 4px !important;
    border-bottom: 1px dashed rgba(255, 255, 255, 0.07) !important;
  }

  .conn-table td[data-label='Port'] {
    grid-area: port;
    align-self: end;
    text-align: right;
  }

  .conn-table td[data-label='Upload'] {
    grid-area: up;
  }

  .conn-table td[data-label='Download'] {
    grid-area: down;
  }

  .conn-table td[data-label='Durasi'] {
    grid-area: dur;
    align-self: center;
    text-align: right;
  }

  .conn-table td[data-label='Upload']::before,
  .conn-table td[data-label='Download']::before,
  .conn-table td[data-label='Port']::before {
    content: attr(data-label);
    display: block;
    font-size: 8.5px;
    font-weight: 700;
    letter-spacing: 0.8px;
    text-transform: uppercase;
    color: #5b6673;
    margin-bottom: 2px;
    font-family: inherit;
  }

  .conn-table td[data-label='Port']::before {
    text-align: right;
  }

  .empty-row {
    display: block;
  }

  .empty-row td {
    display: block;
    width: 100%;
  }

  .pager {
    justify-content: center;
  }

  .pager-info {
    width: 100%;
    text-align: center;
  }
}

@media (prefers-reduced-motion: reduce) {
  .pulse-dot.on {
    animation: none !important;
  }
}
</style>
