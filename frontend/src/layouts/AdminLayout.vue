<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, RouterView, useRoute, useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useTheme } from '../composables/useTheme'
import AppLogo from '../components/AppLogo.vue'
import AvatarBadge from '../components/AvatarBadge.vue'

const store = useAppStore()
const { isDark, toggleTheme } = useTheme()
const route = useRoute()
const router = useRouter()
const mobileOpen = ref(false)
let lockedScrollY = 0
let scrollLocked = false

const navItems = [
  { to: '/admin', label: '概览', icon: 'chart-pie', end: true },
  { to: '/admin/members', label: '成员管理', icon: 'users' },
  { to: '/admin/activities', label: '活动管理', icon: 'calendar-alt' },
  { to: '/admin/equipment', label: '设备与公用器材', icon: 'camera' },
  { to: '/admin/storage-cards', label: '储存卡', icon: 'sd-card' },
  { to: '/admin/notes', label: '论坛主题', icon: 'comments' },
  { to: '/admin/carousels', label: '首页轮播', icon: 'images' },
  { to: '/admin/roles', label: '角色与权限', icon: 'user-shield' }
]

const pageTitles: Record<string, string> = {
  '/admin': '运营概览',
  '/admin/members': '成员管理',
  '/admin/activities': '活动管理',
  '/admin/equipment': '设备与公用器材',
  '/admin/storage-cards': '储存卡管理',
  '/admin/notes': '论坛主题管理',
  '/admin/carousels': '首页轮播管理',
  '/admin/roles': '角色与权限'
}

const title = computed(() => pageTitles[route.path] ?? '运营管理后台')

function lockScroll() {
  if (typeof document === 'undefined' || scrollLocked) return
  lockedScrollY = window.scrollY
  scrollLocked = true
  document.body.style.position = 'fixed'
  document.body.style.top = `-${lockedScrollY}px`
  document.body.style.left = '0'
  document.body.style.right = '0'
  document.body.style.width = '100%'
}

function unlockScroll(restoreScroll = true) {
  if (typeof document === 'undefined' || !scrollLocked) return
  scrollLocked = false
  document.body.style.position = ''
  document.body.style.top = ''
  document.body.style.left = ''
  document.body.style.right = ''
  document.body.style.width = ''
  if (restoreScroll) {
    window.scrollTo(0, lockedScrollY)
  }
}

function openDrawer() {
  mobileOpen.value = true
}

function closeDrawer(restoreScroll = true) {
  if (!mobileOpen.value) return
  unlockScroll(restoreScroll)
  mobileOpen.value = false
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && mobileOpen.value) {
    closeDrawer(true)
  }
}

watch(mobileOpen, (open) => {
  if (open) lockScroll()
  else unlockScroll(true)
})

watch(
  () => route.fullPath,
  () => {
    closeDrawer(false)
    if (typeof window !== 'undefined') {
      window.scrollTo({ top: 0, left: 0, behavior: 'auto' })
    }
  }
)

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlockScroll(false)
})

async function handleLogout() {
  closeDrawer(false)
  await store.logout()
  await router.replace('/admin/login')
}
</script>

<template>
  <div v-if="!store.isAdmin" class="flex min-h-screen items-center justify-center bg-canvas px-4 py-12">
    <div class="w-full max-w-sm rounded-card border border-line bg-surface p-7 text-center shadow-card">
      <AppLogo :size="40" class="mx-auto" />
      <h1 class="mt-4 text-base font-semibold text-ink">无权限访问管理后台</h1>
      <p class="mt-2 text-[13px] leading-6 text-muted">
        当前账号（{{ store.currentUser?.name ?? '未登录' }}）没有管理员权限。
      </p>
      <div class="mt-6 flex flex-col gap-2">
        <RouterLink to="/" class="btn-primary justify-center">返回前台</RouterLink>
        <button type="button" class="btn-secondary justify-center" @click="handleLogout">切换账号</button>
      </div>
    </div>
  </div>

  <div v-else class="min-h-screen w-full overflow-x-clip bg-canvas text-ink">
    <aside class="fixed inset-y-0 left-0 z-40 hidden w-[228px] border-r border-line bg-surface lg:block">
      <div class="flex h-full flex-col">
        <div class="flex h-14 shrink-0 items-center gap-2.5 border-b border-line px-4">
          <RouterLink to="/admin" class="flex items-center gap-2.5">
            <AppLogo :size="26" />
            <span class="text-[14px] font-semibold text-ink">YMTV 后台</span>
          </RouterLink>
        </div>

        <nav class="flex-1 space-y-0.5 overflow-y-auto px-2.5 py-3" aria-label="后台导航">
          <RouterLink
            v-for="item in navItems"
            :key="item.to"
            :to="item.to"
            class="flex items-center gap-2.5 rounded-button px-3 py-2 text-[13px] font-medium text-muted transition-colors hover:bg-canvas hover:text-ink"
            :active-class="item.end ? '' : '!bg-mist !font-semibold !text-ink'"
            :exact-active-class="item.end ? '!bg-mist !font-semibold !text-ink' : ''"
          >
            <FontAwesomeIcon :icon="item.icon" class="h-3.5 w-3.5 shrink-0 opacity-70" aria-hidden="true" />
            {{ item.label }}
          </RouterLink>
        </nav>

        <div class="border-t border-line p-3">
          <div class="flex items-center gap-2.5 rounded-button px-2 py-1.5">
            <AvatarBadge :member="store.currentUser" :size="30" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-medium text-ink">{{ store.currentUser?.name }}</p>
              <p class="text-[11px] text-faint">超级管理员</p>
            </div>
            <button
              type="button"
              aria-label="退出登录"
              class="inline-flex h-7 w-7 items-center justify-center rounded-button text-faint hover:bg-mist hover:text-danger"
              @click="handleLogout"
            >
              <FontAwesomeIcon icon="sign-out-alt" class="h-3 w-3" />
            </button>
          </div>
        </div>
      </div>
    </aside>

    <!-- 移动端抽屉遮罩（淡入淡出） -->
    <Transition name="admin-backdrop">
      <div
        v-if="mobileOpen"
        class="fixed inset-0 z-[60] bg-black/40 backdrop-blur-[2px] lg:hidden"
        aria-hidden="true"
        @click="closeDrawer(true)"
      />
    </Transition>

    <!-- 移动端侧边栏抽屉（左侧平滑滑入） -->
    <Transition name="admin-drawer">
      <aside
        v-if="mobileOpen"
        role="dialog"
        aria-modal="true"
        aria-label="后台导航菜单"
        class="fixed inset-y-0 left-0 z-[65] flex w-[264px] max-w-[82vw] flex-col border-r border-line bg-surface shadow-lift lg:hidden"
        style="padding-bottom: max(12px, env(safe-area-inset-bottom));"
      >
        <div class="flex h-14 shrink-0 items-center justify-between border-b border-line px-4">
          <RouterLink to="/admin" class="flex items-center gap-2.5" @click="closeDrawer(false)">
            <AppLogo :size="26" />
            <span class="text-[14px] font-semibold text-ink">YMTV 后台</span>
          </RouterLink>
          <button
            type="button"
            aria-label="关闭侧边栏"
            class="inline-flex h-9 w-9 items-center justify-center rounded-full text-faint transition-colors hover:bg-canvas hover:text-ink"
            @click="closeDrawer(true)"
          >
            <FontAwesomeIcon icon="times" class="h-4 w-4" />
          </button>
        </div>

        <nav class="flex-1 space-y-1 overflow-y-auto px-3 py-3" aria-label="后台移动端导航">
          <RouterLink
            v-for="item in navItems"
            :key="item.to"
            :to="item.to"
            class="flex items-center gap-3 rounded-[var(--radius-md)] px-3 py-2.5 text-[14px] font-medium text-muted transition-colors hover:bg-canvas hover:text-ink"
            :active-class="item.end ? '' : '!bg-mist !font-semibold !text-ink'"
            :exact-active-class="item.end ? '!bg-mist !font-semibold !text-ink' : ''"
            @click="closeDrawer(false)"
          >
            <FontAwesomeIcon :icon="item.icon" class="h-4 w-4 shrink-0 opacity-75" aria-hidden="true" />
            {{ item.label }}
          </RouterLink>
        </nav>

        <div class="shrink-0 space-y-2.5 border-t border-line p-3">
          <div class="flex items-center gap-2.5 px-1">
            <AvatarBadge :member="store.currentUser" :size="32" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-semibold text-ink">{{ store.currentUser?.name }}</p>
              <p class="text-[11px] text-faint">超级管理员</p>
            </div>
          </div>
          <button type="button" class="btn-secondary w-full justify-center" @click="handleLogout">
            退出登录
          </button>
        </div>
      </aside>
    </Transition>

    <div class="min-w-0 lg:pl-[228px]">
      <header class="glass-bar sticky top-0 z-30">
        <div class="flex h-14 items-center justify-between gap-3 px-4 sm:px-6 lg:px-8">
          <div class="flex min-w-0 items-center gap-3">
            <button
              type="button"
              class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-button border border-line bg-surface text-muted transition-colors hover:border-ink/30 hover:text-ink lg:hidden"
              aria-label="打开后台菜单"
              :aria-expanded="mobileOpen"
              @click="openDrawer"
            >
              <FontAwesomeIcon icon="bars" class="h-4 w-4" />
            </button>
            <h1 class="truncate text-[15px] font-semibold text-ink">{{ title }}</h1>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <button
              type="button"
              class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-button border border-line bg-surface text-muted transition-colors hover:border-ink/30 hover:text-ink"
              :aria-label="isDark ? '切换到浅色模式' : '切换到深色模式'"
              :title="isDark ? '切换到浅色模式' : '切换到深色模式'"
              @click="toggleTheme"
            >
              <FontAwesomeIcon :icon="isDark ? 'sun' : 'moon'" class="h-3.5 w-3.5" aria-hidden="true" />
            </button>
            <RouterLink to="/" class="btn-secondary min-h-[36px] shrink-0 whitespace-nowrap px-3 text-[12px]">
              返回前台
              <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>
      </header>
      <main class="min-h-[calc(100vh-56px)] min-w-0 px-4 py-5 sm:px-6 sm:py-6 lg:px-8">
        <RouterView />
      </main>
    </div>
  </div>
</template>

<style scoped>
.admin-backdrop-enter-active,
.admin-backdrop-leave-active {
  transition: opacity 260ms cubic-bezier(0.22, 1, 0.36, 1);
}
.admin-backdrop-enter-from,
.admin-backdrop-leave-to {
  opacity: 0;
}

.admin-drawer-enter-active {
  transition: transform 320ms cubic-bezier(0.22, 1, 0.36, 1);
  will-change: transform;
}
.admin-drawer-leave-active {
  transition: transform 240ms cubic-bezier(0.4, 0, 1, 1);
  will-change: transform;
}
.admin-drawer-enter-from,
.admin-drawer-leave-to {
  transform: translateX(-100%);
}

@media (prefers-reduced-motion: reduce) {
  .admin-backdrop-enter-active,
  .admin-backdrop-leave-active,
  .admin-drawer-enter-active,
  .admin-drawer-leave-active {
    transition-duration: 0.01ms !important;
  }
}
</style>
