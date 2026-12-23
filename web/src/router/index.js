import { createRouter, createWebHistory } from 'vue-router'

const routes = [
  { path: '/login', component: () => import('../pages/Login.vue') },
  {
    path: '/',
    component: () => import('../layouts/Default.vue'),
    children: [
      { path: '', component: () => import('../pages/Dashboard.vue') },
      { path: 'connections', component: () => import('../pages/Connections.vue') },
      { path: 'settings', component: () => import('../pages/Settings.vue') },
    ],
  },
  // route lama (server/inbound/outbound/user/vpn lokal) dialihkan ke dashboard
  { path: '/:pathMatch(.*)*', redirect: '/' },
]

const router = createRouter({ history: createWebHistory(), routes })

router.beforeEach((to) => {
  const hasToken = !!localStorage.getItem('token')
  if (to.path !== '/login' && !hasToken) return '/login'
  if (to.path === '/login' && hasToken) return '/'
})

export default router
