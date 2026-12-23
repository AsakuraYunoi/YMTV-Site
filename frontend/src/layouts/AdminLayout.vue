<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, RouterView, useRoute, useRouter } from 'vue-router'
import { Highlight, HighlightItem } from '@animate-ui/vue/primitives/effects/highlight'
import { useAppStore } from '../stores/app'
import { useTheme } from '../composables/useTheme'
import AppLogo from '../components/AppLogo.vue'
import AvatarBadge from '../components/AvatarBadge.vue'

interface NavItem {
  to: string
  label: string
  icon: string
  end?: boolean
  badge?: () => number
}

interface NavGroup {
  label: string
  items: NavItem[]
}

const store = useAppStore()
const { resolvedTheme, setTheme } = useTheme()

async function toggleThemeWithWipe() {
  const next = resolvedTheme.value === 'dark' ? 'light' : 'dark'
  if (typeof document === 'undefined') {
    setTheme(next)
    return
  }
  const prefersReduced =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
  const doc = document as Document & {
    startViewTransition?: (cb: () => void | Promise<void>) => { ready: Promise<void> }
  }
  if (prefersReduced || !doc.startViewTransition) {
    setTheme(next)
    return
  }
  try {
    const transition = doc.startViewTransition(() => {
      setTheme(next)
    })
    await transition.ready
    document.documentElement.animate(
      {
        clipPath: ['inset(0 100% 0 0)', 'inset(0 0 0 0)']
      },
      {
        duration: 500,
        easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
        pseudoElement: '::view-transition-new(root)'
      }
    )
  } catch {
    setTheme(next)
  }
}
const route = useRoute()
const router = useRouter()
const mobileOpen = ref(false)
let lockedScrollY = 0
let scrollLocked = false

const pendingCopyCount = computed(
  () => store.activities.filter((activity) => activity.copyStatus === 'pending').length
)

const navGroups: NavGroup[] = [
  {
    label: '日常运营',
    items: [
      { to: '/admin', label: '概览', icon: 'chart-pie', end: true },
      { to: '/admin/activities', label: '活动管理', icon: 'calendar-alt', badge: () => pendingCopyCount.value },
      { to: '/admin/notes', label: '论坛主题', icon: 'comments' }
    ]
  },
  {
    label: '人员与资源',
    items: [
      { to: '/admin/members', label: '成员管理', icon: 'users' },
      { to: '/admin/equipment', label: '设备与公用器材', icon: 'camera' },
      { to: '/admin/storage-cards', label: '储存卡', icon: 'sd-card' }
    ]
  },
  {
    label: '站点设置',
    items: [
      { to: '/admin/carousels', label: '首页轮播', icon: 'images' },
      { to: '/admin/roles', label: '角色与权限', icon: 'user-shield' },
      { to: '/admin/settings', label: '后端设置', icon: 'sliders-h' }
    ]
  }
]

const pageMeta: Record<string, { title: string; group: string }> = {
  '/admin': { title: '运营概览', group: '日常运营' },
  '/admin/members': { title: '成员管理', group: '人员与资源' },
  '/admin/activities': { title: '活动管理', group: '日常运营' },
  '/admin/equipment': { title: '设备与公用器材', group: '人员与资源' },
  '/admin/storage-cards': { title: '储存卡管理', group: '人员与资源' },
  '/admin/notes': { title: '论坛主题管理', group: '日常运营' },
  '/admin/carousels': { title: '首页轮播管理', group: '站点设置' },
  '/admin/roles': { title: '角色与权限', group: '站点设置' },
  '/admin/settings': { title: '后端设置', group: '站点设置' }
}

const currentMeta = computed(() => pageMeta[route.path] ?? { title: '运营管理后台', group: '后台' })

function isActive(item: NavItem) {
  return item.end ? route.path === item.to : route.path.startsWith(item.to)
}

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
  if (restoreScroll) window.scrollTo(0, lockedScrollY)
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
  if (event.key === 'Escape' && mobileOpen.value) closeDrawer(true)
}

watch(mobileOpen, (open) => {
  if (open) lockScroll()
  else unlockScroll(true)
})

watch(
  () => route.fullPath,
  () => {
    closeDrawer(false)
    if (typeof window !== 'undefined') window.scrollTo({ top: 0, left: 0, behavior: 'auto' })
  }
)

onMounted(() => window.addEventListener('keydown', onKeydown))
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
  <div v-if="!store.isAdmin" class="admin-shell admin-dot-bg flex min-h-screen items-center justify-center px-4 py-12">
    <div class="admin-card w-full max-w-sm p-8 text-center">
      <AppLogo :size="36" class="mx-auto" />
      <h1 class="mt-4 text-base font-medium tracking-tight text-ink">无权限访问管理后台</h1>
      <p class="mt-2 text-[13px] leading-6 text-faint">
        当前账号（{{ store.currentUser?.name ?? '未登录' }}）没有管理员权限。
      </p>
      <div class="mt-6 flex flex-col gap-2">
        <RouterLink to="/" class="btn-primary justify-center">返回前台</RouterLink>
        <button type="button" class="btn-secondary justify-center" @click="handleLogout">切换账号</button>
      </div>
    </div>
  </div>

  <div v-else class="admin-shell min-h-screen w-full overflow-x-clip text-ink">
    <!-- 桌面端侧栏：Animate UI 极简留白 + 翡翠绿微点指示 -->
    <aside class="fixed inset-y-0 left-0 z-40 hidden w-[232px] border-r border-line bg-surface lg:block">
      <div class="flex h-full flex-col">
        <div class="flex h-16 shrink-0 items-center px-5">
          <RouterLink to="/admin" class="flex items-center gap-2.5 transition-opacity hover:opacity-80">
            <AppLogo :size="24" />
            <span class="text-[15px] font-medium tracking-tight text-ink">YMTV</span>
            <span
              class="inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-medium"
              style="background-color: var(--vue-emerald-soft); color: var(--vue-emerald);"
            >
              Console
            </span>
          </RouterLink>
        </div>

        <nav class="flex-1 space-y-6 overflow-y-auto px-3 py-3" aria-label="后台导航">
          <Highlight
            mode="parent"
            :hover="true"
            :controlled-items="true"
            class="rounded-[10px] bg-canvas"
            container-class-name="space-y-6"
            :model-value="route.path"
            :transition="{ type: 'spring', stiffness: 420, damping: 34 }"
          >
            <div v-for="group in navGroups" :key="group.label" class="space-y-0.5">
              <p class="px-3 pb-1.5 text-[11px] font-normal text-faint/80">
                {{ group.label }}
              </p>
              <HighlightItem
                v-for="item in group.items"
                :key="item.to"
                :value="item.to"
                as="div"
              >
                <RouterLink
                  :to="item.to"
                  class="group relative z-10 flex items-center justify-between gap-2.5 rounded-[10px] px-3 py-2 text-[13px] transition-colors duration-200"
                  :class="
                    isActive(item)
                      ? 'font-medium text-ink'
                      : 'font-normal text-faint hover:text-ink'
                  "
                >
                  <span class="flex min-w-0 items-center gap-2.5">
                    <FontAwesomeIcon
                      :icon="item.icon"
                      class="h-3.5 w-3.5 shrink-0 transition-opacity"
                      :class="isActive(item) ? 'opacity-100' : 'opacity-55 group-hover:opacity-90'"
                      aria-hidden="true"
                    />
                    <span class="truncate">{{ item.label }}</span>
                  </span>
                  <span
                    v-if="item.badge && item.badge() > 0"
                    class="inline-flex min-w-[18px] items-center justify-center rounded-full bg-amber-500/15 px-1.5 py-0.5 font-mono text-[10px] font-medium tabular-nums text-amber-700 dark:text-amber-300"
                    title="有待拷卡活动"
                  >
                    {{ item.badge() }}
                  </span>
                  <span
                    v-else-if="isActive(item)"
                    class="h-1.5 w-1.5 shrink-0 rounded-full"
                    style="background-color: var(--vue-emerald);"
                    aria-hidden="true"
                  />
                </RouterLink>
              </HighlightItem>
            </div>
          </Highlight>
        </nav>

        <div class="border-t border-line p-3">
          <div class="flex items-center gap-2.5 rounded-[10px] px-2 py-2">
            <AvatarBadge :member="store.currentUser" :size="28" />
            <div class="min-w-0 flex-1 leading-tight">
              <p class="truncate text-[13px] font-medium text-ink">{{ store.currentUser?.name }}</p>
              <p class="mt-0.5 text-[11px] text-faint">管理员</p>
            </div>
            <button
              type="button"
              aria-label="退出登录"
              title="退出登录"
              class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-canvas hover:text-danger"
              @click="handleLogout"
            >
              <FontAwesomeIcon icon="sign-out-alt" class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>
    </aside>

    <!-- 移动端抽屉遮罩 -->
    <Transition name="admin-backdrop">
      <div
        v-if="mobileOpen"
        class="fixed inset-0 z-[60] bg-black/40 backdrop-blur-[2px] lg:hidden"
        aria-hidden="true"
        @click="closeDrawer(true)"
      />
    </Transition>

    <!-- 移动端侧边栏抽屉 -->
    <Transition name="admin-drawer">
      <aside
        v-if="mobileOpen"
        role="dialog"
        aria-modal="true"
        aria-label="后台导航菜单"
        class="fixed inset-y-0 left-0 z-[65] flex w-[264px] max-w-[82vw] flex-col border-r border-line bg-surface lg:hidden"
        style="padding-bottom: max(12px, env(safe-area-inset-bottom));"
      >
        <div class="flex h-16 shrink-0 items-center justify-between px-4">
          <RouterLink to="/admin" class="flex items-center gap-2.5" @click="closeDrawer(false)">
            <AppLogo :size="24" />
            <span class="text-[15px] font-medium text-ink">YMTV</span>
          </RouterLink>
          <button
            type="button"
            aria-label="关闭侧边栏"
            class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] bg-canvas text-faint transition-colors hover:text-ink"
            @click="closeDrawer(true)"
          >
            <FontAwesomeIcon icon="times" class="h-3.5 w-3.5" />
          </button>
        </div>

        <nav class="flex-1 space-y-5 overflow-y-auto px-3 py-2" aria-label="后台移动端导航">
          <div v-for="group in navGroups" :key="group.label" class="space-y-0.5">
            <p class="px-3 pb-1.5 text-[11px] text-faint/80">{{ group.label }}</p>
            <RouterLink
              v-for="item in group.items"
              :key="item.to"
              :to="item.to"
              class="flex min-h-[42px] items-center justify-between gap-2.5 rounded-[10px] px-3 py-2.5 text-[14px] transition-colors active:scale-[0.98]"
              :class="
                isActive(item)
                  ? 'bg-canvas font-medium text-ink'
                  : 'text-faint hover:bg-canvas/60 hover:text-ink'
              "
              @click="closeDrawer(false)"
            >
              <span class="flex min-w-0 items-center gap-2.5">
                <FontAwesomeIcon :icon="item.icon" class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span class="truncate">{{ item.label }}</span>
              </span>
              <span
                v-if="item.badge && item.badge() > 0"
                class="inline-flex min-w-[18px] items-center justify-center rounded-full bg-amber-500/15 px-1.5 py-0.5 font-mono text-[10px] font-medium tabular-nums text-amber-700 dark:text-amber-300"
              >
                {{ item.badge() }}
              </span>
              <span
                v-else-if="isActive(item)"
                class="h-1.5 w-1.5 shrink-0 rounded-full"
                style="background-color: var(--vue-emerald);"
              />
            </RouterLink>
          </div>
        </nav>

        <div class="shrink-0 space-y-2.5 border-t border-line p-3">
          <div class="flex items-center gap-2.5 px-1">
            <AvatarBadge :member="store.currentUser" :size="28" />
            <div class="min-w-0 flex-1 leading-tight">
              <p class="truncate text-[13px] font-medium text-ink">{{ store.currentUser?.name }}</p>
              <p class="text-[11px] text-faint">管理员</p>
            </div>
          </div>
          <button type="button" class="btn-secondary w-full justify-center" @click="handleLogout">
            退出登录
          </button>
        </div>
      </aside>
    </Transition>

    <div class="min-w-0 lg:pl-[232px]">
      <!-- 磨砂玻璃顶栏（Animate UI 经典 64px 半透明栏） -->
      <header class="glass-bar sticky top-0 z-30" style="padding-top: env(safe-area-inset-top);">
        <div class="flex h-14 items-center justify-between gap-2.5 px-3.5 sm:h-16 sm:gap-3 sm:px-6 lg:px-10">
          <div class="flex min-w-0 items-center gap-3">
            <button
              type="button"
              class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] bg-canvas text-faint transition-colors hover:text-ink lg:hidden"
              aria-label="打开后台菜单"
              :aria-expanded="mobileOpen"
              @click="openDrawer"
            >
              <FontAwesomeIcon icon="bars" class="h-3.5 w-3.5" />
            </button>
            <div class="flex min-w-0 items-center gap-2 text-[13px]">
              <span class="hidden text-faint sm:inline">{{ currentMeta.group }}</span>
              <span class="hidden text-line sm:inline">/</span>
              <h1 class="truncate font-medium text-ink">{{ currentMeta.title }}</h1>
            </div>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <button
              type="button"
              class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] border border-line/70 bg-canvas text-faint transition-all duration-200 hover:border-ink/20 hover:text-ink active:scale-[0.94]"
              :aria-label="resolvedTheme === 'dark' ? '切换到浅色模式' : '切换到深色模式'"
              :title="resolvedTheme === 'dark' ? '切换到浅色模式' : '切换到深色模式'"
              @click="toggleThemeWithWipe"
            >
              <FontAwesomeIcon :icon="resolvedTheme === 'dark' ? 'sun' : 'moon'" class="h-3.5 w-3.5" aria-hidden="true" />
            </button>
            <RouterLink to="/" class="btn-secondary !min-h-[36px] shrink-0 whitespace-nowrap !px-3.5 !text-[13px]">
              返回前台
              <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>
      </header>

      <!-- 点阵画布工作区 -->
      <main class="admin-dot-bg min-h-[calc(100vh-64px)]">
        <div class="mx-auto max-w-[1160px] min-w-0 px-3.5 py-5 pb-[max(24px,env(safe-area-inset-bottom))] sm:px-6 sm:py-8 lg:px-10">
          <RouterView v-slot="{ Component, route: currentRoute }">
            <Transition name="admin-route" mode="out-in">
              <component :is="Component" :key="currentRoute.path" />
            </Transition>
          </RouterView>
        </div>
      </main>
    </div>
  </div>
</template>

<style scoped>
.admin-backdrop-enter-active,
.admin-backdrop-leave-active {
  transition: opacity 240ms cubic-bezier(0.22, 1, 0.36, 1);
}
.admin-backdrop-enter-from,
.admin-backdrop-leave-to {
  opacity: 0;
}

.admin-drawer-enter-active {
  transition: transform 300ms cubic-bezier(0.22, 1, 0.36, 1);
  will-change: transform;
}
.admin-drawer-leave-active {
  transition: transform 220ms cubic-bezier(0.4, 0, 1, 1);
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
