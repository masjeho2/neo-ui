import { createRouter, createWebHistory } from 'vue-router'

const routes = [
  { path: '/login', component: () => import('../pages/Login.vue') },
  {
    path: '/',
    component: () => import('../layouts/Default.vue'),
    children: [
      { path: '', component: () => import('../pages/Dashboard.vue') },
      { path: 'client', component: () => import('../pages/Client.vue') },
      { path: 'servers', component: () => import('../pages/Servers.vue') },
      { path: 'inbounds', component: () => import('../pages/Inbounds.vue') },
      { path: 'outbounds', component: () => import('../pages/Outbounds.vue') },
      { path: 'users', component: () => import('../pages/Users.vue') },
      { path: 'settings', component: () => import('../pages/Settings.vue') },
    ],
  },
]

const router = createRouter({ history: createWebHistory(), routes })

router.beforeEach((to) => {
  const hasToken = !!localStorage.getItem('token')
  if (to.path !== '/login' && !hasToken) return '/login'
  if (to.path === '/login' && hasToken) return '/'
})

export default router
