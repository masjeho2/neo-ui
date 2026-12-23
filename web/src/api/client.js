import axios from 'axios'
import { ElMessage } from 'element-plus'
import router from '../router'

const api = axios.create({ baseURL: '/api', timeout: 20000 })

api.interceptors.request.use((cfg) => {
  const token = localStorage.getItem('token')
  if (token) cfg.headers.Authorization = `Bearer ${token}`
  return cfg
})

api.interceptors.response.use(
  (resp) => resp,
  (err) => {
    const status = err.response?.status
    if (status === 401 && router.currentRoute.value.path !== '/login') {
      localStorage.removeItem('token')
      ElMessage.error('Sesi berakhir, silakan login ulang')
      router.push('/login')
    }
    return Promise.reject(err)
  }
)

export function errMsg(e) {
  return e.response?.data?.error || e.message || 'Terjadi kesalahan'
}

export default api
