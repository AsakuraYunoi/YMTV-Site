import { createRouter, createWebHistory } from 'vue-router'
import { useAppStore } from '../stores/app'
import SiteLayout from '../layouts/SiteLayout.vue'
import HomePage from '../views/HomePage.vue'
import {
  initRouteScrollTracking,
  markActiveRoute,
  prepareRouteScroll,
  recordCurrentScroll
} from '../lib/routeScroll'

initRouteScrollTracking()

const router = createRouter({
  history: createWebHistory(),
  scrollBehavior(to, from, savedPosition) {
    if (to.path.startsWith('/admin')) {
      return savedPosition ?? { top: 0 }
    }
    prepareRouteScroll(to, from, savedPosition)
    return false
  },
  routes: [
    {
      path: '/',
      component: SiteLayout,
      children: [
        {
          path: '',
          name: 'home',
          component: HomePage,
          meta: { title: '首页' }
        },
        {
          path: 'about',
          name: 'about',
          component: () => import('../views/AboutPage.vue'),
          meta: { title: '电视台介绍' }
        },
        {
          path: 'share',
          name: 'share',
          component: () => import('../views/SharePage.vue'),
          meta: { title: '交流分享' }
        },
        {
          path: 'share/new',
          name: 'publish-note',
          component: () => import('../views/PublishNotePage.vue'),
          meta: { title: '发布笔记', requiresAuth: true }
        },
        {
          path: 'share/:noteId',
          name: 'note-detail',
          component: () => import('../views/NoteDetailPage.vue'),
          meta: { title: '笔记详情' }
        },
        {
          path: 'activities',
          name: 'activities',
          component: () => import('../views/ActivitiesPage.vue'),
          meta: { title: '活动进程' }
        },
        {
          path: 'activities/:activityId',
          name: 'activity-detail',
          component: () => import('../views/ActivityDetailPage.vue'),
          meta: { title: '活动详情' }
        },
        {
          path: 'gear',
          name: 'gear-borrow',
          component: () => import('../views/GearBorrowPage.vue'),
          meta: { title: '器材借用' }
        },
        {
          path: 'members/:memberId',
          name: 'member-profile',
          component: () => import('../views/MemberProfilePage.vue'),
          meta: { title: '台员主页' }
        },
        {
          path: 'profile',
          name: 'profile',
          component: () => import('../views/ProfilePage.vue'),
          meta: { title: '个人主页', requiresAuth: true }
        },
        {
          path: 'notifications',
          name: 'notifications',
          component: () => import('../views/NotificationsPage.vue'),
          meta: { title: '消息通知', requiresAuth: true }
        },
        {
          path: 'login',
          name: 'login',
          component: () => import('../views/LoginPage.vue'),
          meta: { title: '注册 / 登录' }
        },
        {
          path: 'register',
          name: 'register',
          component: () => import('../views/RegisterPage.vue'),
          meta: { title: '首次注册' }
        },
        {
          path: ':pathMatch(.*)*',
          name: 'not-found',
          component: () => import('../views/NotFoundPage.vue'),
          meta: { title: '页面未找到' }
        }
      ]
    },
    {
      path: '/admin/login',
      name: 'admin-login',
      component: () => import('../views/AdminLoginPage.vue'),
      meta: { title: '运营管理后台登录' }
    },
    {
      path: '/admin',
      component: () => import('../layouts/AdminLayout.vue'),
      meta: { requiresAdmin: true },
      children: [
        {
          path: '',
          name: 'admin-overview',
          component: () => import('../views/admin/AdminOverviewPage.vue'),
          meta: { title: '运营概览', requiresAdmin: true }
        },
        {
          path: 'members',
          name: 'admin-members',
          component: () => import('../views/admin/AdminMembersPage.vue'),
          meta: { title: '成员管理', requiresAdmin: true }
        },
        {
          path: 'activities',
          name: 'admin-activities',
          component: () => import('../views/admin/AdminActivitiesPage.vue'),
          meta: { title: '活动管理', requiresAdmin: true }
        },
        {
          path: 'equipment',
          name: 'admin-equipment',
          component: () => import('../views/admin/AdminEquipmentPage.vue'),
          meta: { title: '设备管理', requiresAdmin: true }
        },
        {
          path: 'storage-cards',
          name: 'admin-storage-cards',
          component: () => import('../views/admin/AdminStorageCardsPage.vue'),
          meta: { title: '储存卡管理', requiresAdmin: true }
        },
        {
          path: 'notes',
          name: 'admin-notes',
          component: () => import('../views/admin/AdminNotesPage.vue'),
          meta: { title: '交流分享管理', requiresAdmin: true }
        },
        {
          path: 'carousels',
          name: 'admin-carousels',
          component: () => import('../views/admin/AdminCarouselsPage.vue'),
          meta: { title: '首页轮播图', requiresAdmin: true }
        },
        {
          path: 'roles',
          name: 'admin-roles',
          component: () => import('../views/admin/AdminRolesPage.vue'),
          meta: { title: '角色与权限', requiresAdmin: true }
        },
        {
          path: 'settings',
          name: 'admin-settings',
          component: () => import('../views/admin/AdminBackendSettingsPage.vue'),
          meta: { title: '后端设置', requiresAdmin: true }
        },
        {
          path: ':pathMatch(.*)*',
          name: 'admin-not-found',
          component: () => import('../views/NotFoundPage.vue'),
          meta: { title: '页面未找到', requiresAdmin: true }
        }
      ]
    }
  ]
})

router.beforeEach((to, from) => {
  if (from.matched.length > 0 && !from.path.startsWith('/admin')) {
    recordCurrentScroll(from.fullPath)
  }
  const store = useAppStore()
  if (to.meta.requiresAuth && !store.currentUserId) {
    return {
      path: '/login',
      query: { redirect: to.fullPath }
    }
  }
  if (to.name === 'publish-note' && store.currentUser && !store.hasPermission('note.create')) {
    return { path: '/share' }
  }
  if (to.meta.requiresAdmin) {
    if (!store.currentUserId) {
      return {
        path: '/admin/login',
        query: { redirect: to.fullPath }
      }
    }
    if (!store.isAdmin) {
      return { path: '/' }
    }
  }
  return true
})

router.afterEach((to) => {
  markActiveRoute(to.fullPath)
  const title = typeof to.meta.title === 'string' ? to.meta.title : '育明电视台 YMTV'
  if (title) document.title = `${title} | 育明电视台 YMTV`
})

export default router
