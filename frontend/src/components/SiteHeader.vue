<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { useTheme } from '../composables/useTheme'
import AppLogo from './AppLogo.vue'
import AvatarBadge from './AvatarBadge.vue'

const store = useAppStore()
const { isDark, toggleTheme } = useTheme()
const route = useRoute()
const router = useRouter()
const menuOpen = ref(false)
const mobileNavOpen = ref(false)
const menuRef = ref<HTMLElement | null>(null)

const primaryLinks = [
  { to: '/', label: '首页', exact: true },
  { to: '/share', label: '交流论坛' },
  { to: '/activities', label: '活动进程' },
  { to: '/gear', label: '器材借用' },
  { to: '/about', label: '关于 YMTV' }
]

const boardQuickLinks = [
  { to: '/share?board=成片展映', label: '成片展映' },
  { to: '/share?board=活动筹备', label: '活动筹备' },
  { to: '/share?board=技术交流', label: '技术交流' },
  { to: '/share?board=器材讨论', label: '器材讨论' }
]

let lockedScrollY = 0
let lockedPath = ''
let scrollLocked = false

function currentUrlPath() {
  return `${window.location.pathname}${window.location.search}`
}

function lockScroll() {
  if (scrollLocked) return
  lockedScrollY = window.scrollY
  lockedPath = currentUrlPath()
  scrollLocked = true
  document.body.style.position = 'fixed'
  document.body.style.top = `-${lockedScrollY}px`
  document.body.style.left = '0'
  document.body.style.right = '0'
  document.body.style.overflow = 'hidden'
}

function unlockScroll(restoreScroll = true) {
  if (!scrollLocked) return
  scrollLocked = false
  const samePage = currentUrlPath() === lockedPath
  document.body.style.position = ''
  document.body.style.top = ''
  document.body.style.left = ''
  document.body.style.right = ''
  document.body.style.overflow = ''
  const html = document.documentElement
  const prevBehavior = html.style.scrollBehavior
  html.style.scrollBehavior = 'auto'
  if (restoreScroll && samePage) {
    html.scrollTop = lockedScrollY
    window.scrollTo(0, lockedScrollY)
  } else {
    html.scrollTop = 0
    document.body.scrollTop = 0
    window.scrollTo(0, 0)
  }
  html.style.scrollBehavior = prevBehavior
}

function toggleMobileNav() {
  menuOpen.value = false
  mobileNavOpen.value = !mobileNavOpen.value
}

function closeMobileNav() {
  mobileNavOpen.value = false
}

function closeMobileNavForNavigate() {
  unlockScroll(false)
  mobileNavOpen.value = false
}

function onDocClick(event: MouseEvent) {
  if (!menuRef.value) return
  if (!menuRef.value.contains(event.target as Node)) {
    menuOpen.value = false
  }
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    menuOpen.value = false
    mobileNavOpen.value = false
  }
}

watch(mobileNavOpen, (open) => {
  if (open) lockScroll()
  else unlockScroll()
})

watch(
  () => route.fullPath,
  () => {
    menuOpen.value = false
    if (mobileNavOpen.value) {
      unlockScroll(false)
      mobileNavOpen.value = false
    }
  }
)

onMounted(() => {
  document.addEventListener('click', onDocClick)
  window.addEventListener('keydown', onKeyDown)
})

onBeforeUnmount(() => {
  unlockScroll()
  document.removeEventListener('click', onDocClick)
  window.removeEventListener('keydown', onKeyDown)
})

async function handleLogout() {
  menuOpen.value = false
  mobileNavOpen.value = false
  await store.logout()
  if (route.meta.requiresAuth || route.meta.requiresAdmin) {
    await router.replace('/')
  }
}
</script>

<template>
  <header
    class="glass-bar sticky top-0 z-50 pt-[env(safe-area-inset-top)] transition-colors duration-200"
    :class="mobileNavOpen ? '!border-b-transparent !bg-surface' : ''"
  >
    <div class="page-shell flex h-12 items-center justify-between gap-4">
      <RouterLink to="/" class="flex h-10 shrink-0 items-center gap-2 transition-opacity hover:opacity-75" aria-label="育明电视台首页">
        <AppLogo :size="24" :framed="false" />
        <span class="text-[14px] font-semibold tracking-[-0.02em] text-ink">YMTV</span>
      </RouterLink>

      <nav class="hidden items-center gap-4 md:flex" aria-label="全局导航">
        <RouterLink
          v-for="link in primaryLinks"
          :key="link.to"
          :to="link.to"
          class="nav-link"
          :exact-active-class="link.exact ? 'nav-link-active' : undefined"
          :active-class="link.exact ? undefined : 'nav-link-active'"
        >
          {{ link.label }}
        </RouterLink>
      </nav>

      <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
        <RouterLink
          to="/share/new"
          class="inline-flex h-8 items-center gap-1 rounded-full bg-pujiang px-4 text-[12px] font-medium text-white transition-colors hover:bg-pujiang-light active:scale-[0.98]"
        >
          发帖
        </RouterLink>

        <button
          type="button"
          class="icon-slot-40 md:icon-slot-32 rounded-full bg-transparent text-ink/80 transition-colors [@media(hover:hover)]:hover:bg-canvas [@media(hover:hover)]:hover:text-ink"
          :aria-label="isDark ? '切换到浅色模式' : '切换到深色模式'"
          :title="isDark ? '切换到浅色模式' : '切换到深色模式'"
          @click="(e) => { toggleTheme(); (e.currentTarget as HTMLButtonElement | null)?.blur() }"
        >
          <FontAwesomeIcon :icon="isDark ? 'sun' : 'moon'" class="h-4 w-4" aria-hidden="true" />
        </button>

        <RouterLink
          v-if="store.currentUser"
          to="/notifications"
          aria-label="消息通知"
          class="icon-slot-40 md:icon-slot-32 relative rounded-full text-ink/80 transition-colors hover:bg-canvas hover:text-ink"
        >
          <FontAwesomeIcon icon="bell" class="h-4 w-4" aria-hidden="true" />
          <span
            v-if="store.unreadCount > 0"
            class="absolute right-1 top-1 flex h-4 min-w-[16px] items-center justify-center rounded-full bg-danger px-1 text-[10px] font-semibold leading-none text-white"
          >
            {{ store.unreadCount > 99 ? '99+' : store.unreadCount }}
          </span>
        </RouterLink>

        <div v-if="store.currentUser" ref="menuRef" class="relative">
          <button
            type="button"
            class="flex h-10 items-center gap-2 rounded-full px-2 transition-colors hover:bg-canvas md:h-8"
            :aria-expanded="menuOpen"
            aria-label="账号菜单"
            @click="menuOpen = !menuOpen"
          >
            <AvatarBadge :member="store.currentUser" :size="24" />
            <span class="hidden max-w-[84px] truncate text-[12px] text-ink/85 sm:inline">
              {{ store.currentUser.name }}
            </span>
          </button>

          <Transition name="modal">
            <div
              v-if="menuOpen"
              class="glass-popover modal-panel absolute right-0 mt-2 w-56 overflow-hidden p-2 shadow-lift"
            >
              <div class="border-b border-line/60 px-2 py-2">
                <p class="truncate text-[13px] font-semibold text-ink">{{ store.currentUser.name }}</p>
                <p class="mt-1 truncate text-[11px] text-faint">
                  {{ store.currentUser.cohort }} 届 · {{ store.currentUser.direction }}
                </p>
              </div>
              <div class="py-1 text-[13px]">
                <RouterLink to="/profile" class="flex h-8 items-center rounded-[var(--radius-inner-in-lg-p2)] px-2 text-ink hover:bg-canvas">
                  个人主页
                </RouterLink>
                <RouterLink to="/profile?tab=bookmarks" class="flex h-8 items-center rounded-[var(--radius-inner-in-lg-p2)] px-2 text-ink hover:bg-canvas">
                  我的收藏
                </RouterLink>
                <RouterLink :to="`/members/${store.currentUser.id}`" class="flex h-8 items-center rounded-[var(--radius-inner-in-lg-p2)] px-2 text-ink hover:bg-canvas">
                  公开名片
                </RouterLink>
                <RouterLink
                  v-if="store.isAdmin"
                  to="/admin"
                  class="flex h-8 items-center rounded-[var(--radius-inner-in-lg-p2)] px-2 font-medium text-apple-link hover:bg-canvas"
                >
                  运营管理后台
                </RouterLink>
              </div>
              <div class="border-t border-line/60 pt-1">
                <button
                  type="button"
                  class="flex h-8 w-full items-center rounded-[var(--radius-inner-in-lg-p2)] px-2 text-left text-[13px] text-danger hover:bg-canvas"
                  @click="handleLogout"
                >
                  退出登录
                </button>
              </div>
            </div>
          </Transition>
        </div>

        <RouterLink v-else to="/login" class="inline-flex h-10 items-center px-2 text-[13px] text-ink/85 transition-colors hover:text-apple-link md:h-8 md:text-[12px]">
          登录
        </RouterLink>

        <!-- Apple 风格两横线变形关闭按钮 -->
        <button
          type="button"
          class="icon-slot-40 relative rounded-full text-ink transition-colors hover:bg-canvas md:hidden"
          :aria-expanded="mobileNavOpen"
          :aria-label="mobileNavOpen ? '关闭导航菜单' : '展开导航菜单'"
          @click="toggleMobileNav"
        >
          <span class="relative block h-3.5 w-4" aria-hidden="true">
            <span
              class="absolute left-0 top-1/2 block h-[1.5px] w-4 rounded-full bg-current transition-transform duration-300 ease-apple"
              :class="mobileNavOpen ? '-translate-y-1/2 rotate-45' : '-translate-y-[4.5px]'"
            />
            <span
              class="absolute left-0 top-1/2 block h-[1.5px] w-4 rounded-full bg-current transition-transform duration-300 ease-apple"
              :class="mobileNavOpen ? '-translate-y-1/2 -rotate-45' : 'translate-y-[3px]'"
            />
          </span>
        </button>
      </div>
    </div>

    <!-- Apple 官网风格全宽下拉幕布菜单 + 下方页面模糊遮罩 -->
    <Teleport to="body">
      <Transition name="apple-curtain">
        <div
          v-if="mobileNavOpen"
          class="fixed inset-x-0 bottom-0 top-[calc(48px+env(safe-area-inset-top))] z-40 md:hidden"
          role="dialog"
          aria-modal="true"
          aria-label="移动端全局导航"
        >
          <!-- 下方页面柔和模糊遮罩（点击空白处关闭） -->
          <div
            class="curtain-backdrop absolute inset-0 bg-black/25 backdrop-blur-md"
            aria-hidden="true"
            @click="closeMobileNav"
          />

          <!-- Apple 风格白色多列导航幕布（无分割线、主次字号层次） -->
          <nav
            class="curtain-sheet relative max-h-[78dvh] overflow-y-auto overscroll-contain bg-surface px-6 pb-8 pt-6 shadow-lift"
            aria-label="移动端导航"
          >
            <div class="grid grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)] items-start gap-6">
              <!-- 主导航列：大号粗体 -->
              <div>
                <p class="mb-3 text-[11px] font-normal tracking-[0.02em] text-faint">探索 YMTV</p>
                <ul class="space-y-1">
                  <li
                    v-for="(link, idx) in primaryLinks"
                    :key="link.to"
                    class="curtain-item"
                    :style="{ '--item-delay': `${idx * 26}ms` }"
                  >
                    <RouterLink
                      :to="link.to"
                      class="block py-1.5 text-[22px] font-semibold leading-[1.3] tracking-[-0.025em] text-ink transition-colors hover:text-apple-link"
                      :exact-active-class="link.exact ? '!text-apple-link' : undefined"
                      :active-class="link.exact ? undefined : '!text-apple-link'"
                      @click="closeMobileNavForNavigate"
                    >
                      {{ link.label }}
                    </RouterLink>
                  </li>
                </ul>
              </div>

              <!-- 副列：快速链接 + 论坛板块 -->
              <div class="space-y-6 pt-0.5">
                <div class="curtain-item" style="--item-delay: 80ms">
                  <p class="mb-2.5 text-[11px] font-normal tracking-[0.02em] text-faint">快速链接</p>
                  <ul class="space-y-2 text-[13px] font-medium text-ink/85">
                    <li>
                      <RouterLink to="/share/new" class="block py-0.5 transition-colors hover:text-apple-link" @click="closeMobileNavForNavigate">
                        发布图文 / 实况 / 视频
                      </RouterLink>
                    </li>
                    <li>
                      <RouterLink to="/share/new?mode=text" class="block py-0.5 transition-colors hover:text-apple-link" @click="closeMobileNavForNavigate">
                        发纯文字帖
                      </RouterLink>
                    </li>
                    <li v-if="store.currentUser">
                      <RouterLink to="/profile" class="block py-0.5 transition-colors hover:text-apple-link" @click="closeMobileNavForNavigate">
                        个人主页
                      </RouterLink>
                    </li>
                    <li v-if="store.isAdmin">
                      <RouterLink to="/admin" class="block py-0.5 text-apple-link hover:underline" @click="closeMobileNavForNavigate">
                        运营管理后台
                      </RouterLink>
                    </li>
                    <template v-if="!store.currentUser">
                      <li>
                        <RouterLink to="/login" class="block py-0.5 transition-colors hover:text-apple-link" @click="closeMobileNavForNavigate">
                          登录账号
                        </RouterLink>
                      </li>
                      <li>
                        <RouterLink to="/register" class="block py-0.5 text-apple-link hover:underline" @click="closeMobileNavForNavigate">
                          注册新台员
                        </RouterLink>
                      </li>
                    </template>
                  </ul>
                </div>

                <div class="curtain-item" style="--item-delay: 130ms">
                  <p class="mb-2.5 text-[11px] font-normal tracking-[0.02em] text-faint">论坛板块</p>
                  <ul class="space-y-2 text-[13px] font-medium text-ink/85">
                    <li v-for="item in boardQuickLinks" :key="item.to">
                      <RouterLink
                        :to="item.to"
                        class="block py-0.5 transition-colors hover:text-apple-link"
                        @click="closeMobileNavForNavigate"
                      >
                        {{ item.label }}
                      </RouterLink>
                    </li>
                  </ul>
                </div>
              </div>
            </div>
            <div class="curtain-item mt-6 flex items-center justify-between border-t border-line/60 pt-4" style="--item-delay: 160ms">
              <span class="text-[12px] text-faint">外观模式</span>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-2 rounded-full border border-line bg-canvas px-3 text-[12px] font-medium text-ink transition-colors hover:border-ink/30"
                @click="toggleTheme"
              >
                <FontAwesomeIcon :icon="isDark ? 'sun' : 'moon'" class="h-3.5 w-3.5 text-apple-link" aria-hidden="true" />
                {{ isDark ? '深色模式' : '浅色模式' }}
              </button>
            </div>
          </nav>
        </div>
      </Transition>
    </Teleport>
  </header>
</template>

<style scoped>
.apple-curtain-enter-active,
.apple-curtain-leave-active {
  transition: opacity 280ms cubic-bezier(0.32, 0.72, 0, 1);
}

.apple-curtain-enter-active .curtain-sheet,
.apple-curtain-leave-active .curtain-sheet {
  transition:
    transform 320ms cubic-bezier(0.32, 0.72, 0, 1),
    opacity 240ms cubic-bezier(0.32, 0.72, 0, 1);
}

.apple-curtain-enter-active .curtain-item {
  transition:
    transform 320ms cubic-bezier(0.32, 0.72, 0, 1) var(--item-delay, 0ms),
    opacity 260ms cubic-bezier(0.32, 0.72, 0, 1) var(--item-delay, 0ms);
}

.apple-curtain-enter-from,
.apple-curtain-leave-to {
  opacity: 0;
}

.apple-curtain-enter-from .curtain-sheet,
.apple-curtain-leave-to .curtain-sheet {
  opacity: 0;
  transform: translateY(-16px);
}

.apple-curtain-enter-from .curtain-item {
  opacity: 0;
  transform: translateY(-8px);
}

@media (prefers-reduced-transparency: reduce) {
  .curtain-backdrop {
    background-color: rgba(0, 0, 0, 0.58) !important;
    -webkit-backdrop-filter: none !important;
    backdrop-filter: none !important;
  }
}

@media (prefers-reduced-motion: reduce) {
  .apple-curtain-enter-active,
  .apple-curtain-leave-active,
  .apple-curtain-enter-active .curtain-sheet,
  .apple-curtain-leave-active .curtain-sheet,
  .apple-curtain-enter-active .curtain-item {
    transition-duration: 0.01ms !important;
    transition-delay: 0ms !important;
  }
}
</style>
