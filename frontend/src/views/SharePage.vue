<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

defineOptions({ name: 'SharePage' })
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useAppStore } from '../stores/app'
import NoteCard from '../components/NoteCard.vue'
import AvatarBadge from '../components/AvatarBadge.vue'
import EmptyState from '../components/EmptyState.vue'
import {
  NOTE_SORT_OPTIONS,
  formatFullTime,
  relativeTime
} from '../lib/constants'
import type { NoteSort, NoteSummary } from '../types'

usePageMeta(
  '交流论坛',
  '育明电视台 YMTV 校园影像交流论坛：成片展映、活动筹备、技术交流与器材讨论。'
)

const store = useAppStore()
const toast = useToast()
const route = useRoute()
const router = useRouter()

const likingIds = ref<Set<string>>(new Set())
const animatingLikeIds = ref<Set<string>>(new Set())

async function handleListLike(note: NoteSummary, event?: Event) {
  if (event?.currentTarget instanceof HTMLElement) {
    event.currentTarget.blur()
  }
  if (!store.currentUser) {
    await router.push(`/login?redirect=${encodeURIComponent(route.fullPath)}`)
    return
  }
  if (likingIds.value.has(note.id)) return
  likingIds.value.add(note.id)

  const prevLiked = note.likedByCurrentUser
  const prevCount = note.likeCount
  const nextLiked = !prevLiked
  note.likedByCurrentUser = nextLiked
  note.likeCount = Math.max(0, prevCount + (nextLiked ? 1 : -1))
  animatingLikeIds.value.delete(note.id)
  if (nextLiked) {
    requestAnimationFrame(() => {
      animatingLikeIds.value.add(note.id)
      window.setTimeout(() => {
        animatingLikeIds.value.delete(note.id)
      }, 460)
    })
  }

  try {
    const res = await store.toggleLike(note.id)
    note.likedByCurrentUser = res.liked
    note.likeCount = Math.max(0, prevCount + (res.liked === prevLiked ? 0 : res.liked ? 1 : -1))
  } catch (caught) {
    note.likedByCurrentUser = prevLiked
    note.likeCount = prevCount
    toast.error(caught instanceof Error ? caught.message : '点赞失败，已恢复原状态')
  } finally {
    likingIds.value.delete(note.id)
  }
}

const activeBoard = computed(() =>
  typeof route.query.board === 'string' && route.query.board ? route.query.board : '全部'
)
const activeCategory = computed(() =>
  typeof route.query.category === 'string' && route.query.category ? route.query.category : '全部'
)
const activeSort = computed<NoteSort>(() => {
  const s = route.query.sort
  if (s === 'newest' || s === 'most_liked' || s === 'most_commented' || s === 'latest_reply') {
    return s
  }
  return 'newest'
})
const currentPage = computed(() => {
  const parsed = Number(route.query.page ?? 1)
  return Number.isFinite(parsed) && parsed >= 1 ? Math.floor(parsed) : 1
})

const searchInput = ref(typeof route.query.q === 'string' ? route.query.q : '')
const viewMode = ref<'list' | 'grid'>('list')
const showTags = ref(false)
const pageSize = 15
const items = ref<NoteSummary[]>([])
const total = ref(0)
const loading = ref(false)
const hasLoadedOnce = ref(false)
const lastQuerySignature = ref('')
const loadError = ref('')
let searchDebounceTimer: number | undefined

const activeQuery = computed(() => (typeof route.query.q === 'string' ? route.query.q.trim() : ''))
const hasActiveFilters = computed(
  () => activeBoard.value !== '全部' || activeCategory.value !== '全部' || Boolean(activeQuery.value)
)

const totalPages = computed(() => Math.max(1, Math.ceil(total.value / pageSize)))

// 器材借出公告：当前在借的台内器材，置顶在论坛主题列表上方
const activeLoanNotices = computed(() =>
  store.gearLoans
    .filter((loan) => loan.status === 'borrowed')
    .sort((a, b) => new Date(b.borrowedAt).getTime() - new Date(a.borrowedAt).getTime())
    .map((loan) => {
      const gear = store.stationGear.find((item) => item.id === loan.gearId)
      const borrower = store.members.find((member) => member.id === loan.borrowerId)
      const activity = loan.activityId
        ? store.activities.find((item) => item.id === loan.activityId)
        : undefined
      const overdue = loan.dueDate < new Date().toISOString().slice(0, 10)
      return { loan, gear, borrower, activity, overdue }
    })
)
const loanNoticesExpanded = ref(false)
const visibleLoanNotices = computed(() =>
  loanNoticesExpanded.value ? activeLoanNotices.value : activeLoanNotices.value.slice(0, 3)
)

function updateQuery(patch: Record<string, string | number | undefined>) {
  const next: Record<string, string> = {}
  const merged = {
    board: activeBoard.value === '全部' ? undefined : activeBoard.value,
    category: activeCategory.value === '全部' ? undefined : activeCategory.value,
    sort: activeSort.value === 'latest_reply' ? undefined : activeSort.value,
    q: typeof route.query.q === 'string' && route.query.q.trim() ? route.query.q.trim() : undefined,
    page: currentPage.value > 1 ? String(currentPage.value) : undefined,
    ...patch
  }
  Object.entries(merged).forEach(([key, value]) => {
    if (value !== undefined && value !== '' && value !== '全部') {
      next[key] = String(value)
    }
  })
  if (next.page === '1') delete next.page
  void router.replace({ path: '/share', query: next })
}

function submitSearch() {
  if (searchDebounceTimer) window.clearTimeout(searchDebounceTimer)
  updateQuery({ q: searchInput.value.trim() || undefined, page: 1 })
}

function clearSearchInput() {
  searchInput.value = ''
  submitSearch()
}

function clearFilters() {
  if (searchDebounceTimer) window.clearTimeout(searchDebounceTimer)
  searchInput.value = ''
  void router.replace({ path: '/share', query: {} })
}

watch(searchInput, (val) => {
  const trimmed = val.trim()
  if (trimmed === activeQuery.value) return
  if (searchDebounceTimer) window.clearTimeout(searchDebounceTimer)
  searchDebounceTimer = window.setTimeout(() => {
    updateQuery({ q: trimmed || undefined, page: 1 })
  }, 320)
})

onBeforeUnmount(() => {
  if (searchDebounceTimer) window.clearTimeout(searchDebounceTimer)
})

async function loadPage(options?: { silent?: boolean }) {
  const silent = Boolean(options?.silent && hasLoadedOnce.value)
  if (!silent) {
    loading.value = true
  }
  loadError.value = ''
  try {
    const res = await store.fetchNotes({
      board: activeBoard.value,
      category: activeCategory.value,
      q: typeof route.query.q === 'string' ? route.query.q : undefined,
      sort: activeSort.value,
      page: currentPage.value,
      pageSize
    })
    items.value = res.items
    total.value = res.total
    hasLoadedOnce.value = true
  } catch (caught) {
    if (!silent) {
      loadError.value = caught instanceof Error ? caught.message : '加载帖子失败，请稍后重试。'
    }
  } finally {
    if (!silent) {
      loading.value = false
    }
  }
}

function getMember(id: string) {
  return store.members.find((m) => m.id === id)
}

function getActivityName(activityId?: string | null) {
  if (!activityId) return ''
  return store.activities.find((a) => a.id === activityId)?.name ?? ''
}

watch(
  () => [route.path, route.query.board, route.query.category, route.query.sort, route.query.q, route.query.page],
  () => {
    if (route.path !== '/share') return
    if (typeof route.query.q === 'string') {
      searchInput.value = route.query.q
    } else if (!route.query.q) {
      searchInput.value = ''
    }
    if (activeCategory.value !== '全部') {
      showTags.value = true
    }
    const sig = JSON.stringify([
      activeBoard.value,
      activeCategory.value,
      activeSort.value,
      activeQuery.value,
      currentPage.value
    ])
    const isSameQueryReturn = hasLoadedOnce.value && sig === lastQuerySignature.value
    lastQuerySignature.value = sig
    void loadPage({ silent: isSameQueryReturn })
  },
  { immediate: true }
)
</script>

<template>
  <div>
    <!-- Apple Newsroom 风格顶栏 -->
    <section class="bg-page-base pb-8 pt-10 sm:pt-14">
      <div class="page-shell">
        <div class="flex flex-col justify-between gap-6 sm:flex-row sm:items-end">
          <div>
            <h1 class="text-[34px] font-semibold tracking-[-0.03em] text-ink sm:text-[44px]">交流论坛</h1>
            <p class="mt-2 text-[17px] text-faint">
              {{ activeBoard === '全部' ? '成片展映、活动筹备、剪辑调色与台员自由讨论。' : store.getBoardDescription(activeBoard) }}
            </p>
          </div>
          <div class="flex shrink-0 flex-wrap items-center gap-2.5">
            <RouterLink to="/share/new" class="btn-primary">图文 / 实况 / 视频</RouterLink>
            <RouterLink to="/share/new?mode=text" class="btn-outline-blue">只发文字</RouterLink>
          </div>
        </div>

        <!-- Apple 横向胶囊板块栏 -->
        <div class="scrollbar-hide mt-8 flex items-center gap-2 overflow-x-auto pb-1">
          <button
            type="button"
            class="min-h-[38px] shrink-0 rounded-full px-4 py-2 text-[13px] font-medium transition-all duration-200 sm:min-h-[34px]"
            :class="activeBoard === '全部' ? 'bg-ink text-ink-inverse' : 'bg-canvas text-ink/85 hover:bg-mist'"
            @click="updateQuery({ board: undefined, page: 1 })"
          >
            全部板块
          </button>
          <button
            v-for="board in store.forumBoardNames"
            :key="board"
            type="button"
            class="min-h-[38px] shrink-0 rounded-full px-4 py-2 text-[13px] font-medium transition-all duration-200 sm:min-h-[34px]"
            :class="activeBoard === board ? 'bg-ink text-ink-inverse' : 'bg-canvas text-ink/85 hover:bg-mist'"
            @click="updateQuery({ board, page: 1 })"
          >
            {{ board }}
          </button>
        </div>
      </div>
    </section>

    <!-- Apple 浅灰内容画布 -->
    <section class="min-h-[55vh] bg-canvas py-8 sm:py-10">
      <div class="page-shell">
        <!-- 工具栏：搜索 + 分段排序 + 标签与视图（外圆角 16px / 内边距 8px -> 内圆角 8px） -->
        <div class="flex flex-col gap-3 rounded-[var(--radius-lg)] border border-line/70 bg-surface p-2 sm:flex-row sm:items-center sm:justify-between">
          <form class="relative flex min-w-0 flex-1 gap-2 sm:max-w-sm" @submit.prevent="submitSearch">
            <div class="relative min-w-0 flex-1">
              <span class="icon-slot-16 pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-faint">
                <FontAwesomeIcon icon="search" class="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <input
                v-model="searchInput"
                type="search"
                placeholder="搜索标题、正文或作者"
                aria-label="搜索论坛主题"
                class="h-10 w-full rounded-[var(--radius-inner-in-lg-p2)] bg-canvas pl-9 pr-9 text-[16px] text-ink placeholder:text-faint focus:bg-surface focus:outline-none focus:ring-2 focus:ring-pujiang/30 sm:h-8 sm:text-[13px]"
              />
              <button
                v-if="searchInput"
                type="button"
                aria-label="清空搜索词"
                class="icon-slot-24 absolute right-2 top-1/2 -translate-y-1/2 rounded-full text-faint transition-colors hover:bg-mist hover:text-ink"
                @click="clearSearchInput"
              >
                <FontAwesomeIcon icon="times" class="h-3 w-3" />
              </button>
            </div>
            <button type="submit" class="h-10 rounded-[var(--radius-inner-in-lg-p2)] bg-canvas px-4 text-[13px] font-medium text-ink transition-colors hover:bg-mist sm:h-8">
              搜索
            </button>
          </form>

          <div class="flex flex-wrap items-center gap-2">
            <!-- 分段控件：外圆角 12px / 内边距 4px -> 内圆角 8px -->
            <div class="flex items-center rounded-[var(--radius-md)] bg-canvas p-1">
              <button
                v-for="opt in NOTE_SORT_OPTIONS"
                :key="opt.id"
                type="button"
                class="h-8 rounded-[var(--radius-inner-in-md-p1)] px-3 text-[12px] font-medium transition-colors"
                :class="activeSort === opt.id ? 'bg-surface text-ink shadow-soft' : 'text-faint hover:text-ink'"
                @click="updateQuery({ sort: opt.id, page: 1 })"
              >
                {{ opt.label }}
              </button>
            </div>

            <button
              type="button"
              class="h-8 rounded-[var(--radius-inner-in-lg-p2)] px-3 text-[12px] font-medium transition-colors"
              :class="activeCategory !== '全部' ? 'bg-pujiang/10 text-apple-link' : 'bg-canvas text-ink/85 hover:bg-mist'"
              @click="showTags = !showTags"
            >
              {{ activeCategory === '全部' ? '标签' : `# ${activeCategory}` }}
            </button>

            <div class="flex items-center rounded-[var(--radius-md)] bg-canvas p-1" aria-label="切换视图">
              <button
                type="button"
                class="icon-slot-32 rounded-[var(--radius-inner-in-md-p1)] transition-colors"
                :class="viewMode === 'list' ? 'bg-surface text-ink shadow-soft' : 'text-faint hover:text-ink'"
                aria-label="列表视图"
                @click="viewMode = 'list'"
              >
                <FontAwesomeIcon icon="list" class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="icon-slot-32 rounded-[var(--radius-inner-in-md-p1)] transition-colors"
                :class="viewMode === 'grid' ? 'bg-surface text-ink shadow-soft' : 'text-faint hover:text-ink'"
                aria-label="卡片视图"
                @click="viewMode = 'grid'"
              >
                <FontAwesomeIcon icon="th-large" class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>

        <div v-if="showTags" class="mt-3 flex flex-wrap items-center gap-1.5 rounded-[16px] bg-surface p-4 shadow-soft">
          <button
            type="button"
            class="tag-control"
            :class="activeCategory === '全部' ? 'tag-control-active' : ''"
            @click="updateQuery({ category: undefined, page: 1 })"
          >
            全部标签
          </button>
          <button
            v-for="item in store.forumCategories"
            :key="item"
            type="button"
            class="tag-control"
            :class="activeCategory === item ? 'tag-control-active' : ''"
            @click="updateQuery({ category: item, page: 1 })"
          >
            {{ item }}
          </button>
        </div>

        <!-- 错误态 + 重试入口（行内图标对齐首行文字重心） -->
        <div
          v-if="loadError"
          role="alert"
          class="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-lg)] border border-danger/25 bg-surface px-4 py-3 text-[13px]"
        >
          <div class="inline-icon-row text-danger">
            <span class="inline-icon-box">
              <FontAwesomeIcon icon="exclamation-circle" class="h-4 w-4" aria-hidden="true" />
            </span>
            <span class="leading-6">{{ loadError }}</span>
          </div>
          <button type="button" class="btn-secondary min-h-[32px] px-4 text-[12px]" @click="loadPage()">
            重新加载
          </button>
        </div>

        <!-- 置顶公告：器材借出动态（位于所有主题上方） -->
        <section
          v-if="activeLoanNotices.length > 0"
          class="mt-5 overflow-hidden rounded-[var(--radius-lg)] border border-amber-300/70 bg-surface dark:border-amber-700/60"
          aria-label="器材借出置顶公告"
        >
          <div class="flex items-center justify-between gap-3 border-b border-line/70 bg-amber-50 px-4 py-2.5 dark:bg-amber-950/40">
            <div class="flex items-center gap-2 text-[13px] font-semibold text-amber-900 dark:text-amber-300">
              <FontAwesomeIcon icon="thumbtack" class="h-3 w-3" aria-hidden="true" />
              置顶 · 器材借出公告
              <span class="rounded-full bg-amber-200/70 px-2 py-0.5 text-[11px] font-medium tabular-nums dark:bg-amber-900/60">
                {{ activeLoanNotices.length }} 件在借
              </span>
            </div>
            <RouterLink to="/gear" class="apple-link shrink-0 text-[12px]">器材借用</RouterLink>
          </div>
          <ul class="divide-y divide-line/60">
            <li
              v-for="item in visibleLoanNotices"
              :key="item.loan.id"
              class="flex items-start gap-3 px-4 py-3"
            >
              <AvatarBadge :member="item.borrower" :size="32" class="shrink-0" />
              <div class="min-w-0 flex-1">
                <p class="text-[14px] leading-6 text-ink">
                  <span class="font-semibold">{{ item.borrower?.name ?? '已离台成员' }}</span>
                  借出了
                  <span class="font-semibold text-apple-link">{{ item.gear?.name ?? '台内器材' }}</span>
                  <span v-if="item.gear?.assetCode" class="ml-1 font-mono text-[11px] text-faint">{{ item.gear.assetCode }}</span>
                </p>
                <p class="mt-0.5 text-[12px] leading-5 text-faint">
                  用途：{{ item.loan.purpose }}
                  <template v-if="item.activity"> · 关联活动：{{ item.activity.name }}</template>
                </p>
                <p class="mt-0.5 flex flex-wrap items-center gap-x-2 text-[12px] tabular-nums text-faint">
                  <time :datetime="item.loan.borrowedAt">借出于 {{ formatFullTime(item.loan.borrowedAt) }}</time>
                  <span aria-hidden="true">·</span>
                  <span :class="item.overdue ? 'font-medium text-danger' : ''">
                    {{ item.overdue ? '已逾期' : '预计归还' }} {{ item.loan.dueDate }}
                  </span>
                </p>
              </div>
            </li>
          </ul>
          <button
            v-if="activeLoanNotices.length > 3"
            type="button"
            class="w-full border-t border-line/60 py-2 text-[12px] font-medium text-apple-link hover:bg-canvas"
            @click="loanNoticesExpanded = !loanNoticesExpanded"
          >
            {{ loanNoticesExpanded ? '收起' : `查看全部 ${activeLoanNotices.length} 条借出记录` }}
          </button>
        </section>

        <!-- 当前生效筛选条件（可见标签块，防止筛空后误以为没数据） -->
        <div class="mt-5 flex flex-wrap items-center justify-between gap-2 px-1 text-[13px] text-faint">
          <div class="flex flex-wrap items-center gap-2">
            <span>共 {{ total }} 篇主题</span>
            <template v-if="hasActiveFilters">
              <button
                v-if="activeBoard !== '全部'"
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full bg-surface px-3 py-1 text-[12px] text-ink shadow-soft transition-colors hover:bg-mist"
                @click="updateQuery({ board: undefined, page: 1 })"
              >
                <span>板块：{{ activeBoard }}</span>
                <FontAwesomeIcon icon="times" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
              </button>
              <button
                v-if="activeCategory !== '全部'"
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full bg-surface px-3 py-1 text-[12px] text-ink shadow-soft transition-colors hover:bg-mist"
                @click="updateQuery({ category: undefined, page: 1 })"
              >
                <span>标签：{{ activeCategory }}</span>
                <FontAwesomeIcon icon="times" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
              </button>
              <button
                v-if="activeQuery"
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full bg-surface px-3 py-1 text-[12px] text-ink shadow-soft transition-colors hover:bg-mist"
                @click="clearSearchInput"
              >
                <span>关键词：{{ activeQuery }}</span>
                <FontAwesomeIcon icon="times" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
              </button>
            </template>
          </div>
          <button
            v-if="hasActiveFilters"
            type="button"
            class="apple-link text-[13px]"
            @click="clearFilters"
          >
            重置全部
          </button>
        </div>

        <!-- 骨架屏（按真实列表/卡片几何尺寸占位，减少落位跳动） -->
        <div v-if="loading && items.length === 0 && viewMode === 'list'" class="mt-4 space-y-3" aria-busy="true" aria-label="正在加载主题列表">
          <div v-for="n in 4" :key="n" class="flex items-start justify-between gap-5 rounded-[18px] bg-surface p-5 shadow-soft sm:p-6">
            <div class="min-w-0 flex-1 space-y-3">
              <div class="flex gap-2">
                <div class="skeleton-shimmer h-5 w-16 rounded-full" />
                <div class="skeleton-shimmer h-5 w-12 rounded-full" />
              </div>
              <div class="skeleton-shimmer h-6 w-3/4 rounded-md" />
              <div class="skeleton-shimmer h-4 w-full rounded-md" />
              <div class="flex gap-3 pt-1">
                <div class="skeleton-shimmer h-4 w-20 rounded-full" />
                <div class="skeleton-shimmer h-4 w-16 rounded-full" />
              </div>
            </div>
            <div class="skeleton-shimmer hidden h-[88px] w-[132px] shrink-0 rounded-[12px] sm:block" />
          </div>
        </div>

        <div v-else-if="loading && items.length === 0" class="mt-4 grid gap-5 sm:grid-cols-2 lg:grid-cols-3" aria-busy="true" aria-label="正在加载主题卡片">
          <div v-for="n in 6" :key="n" class="overflow-hidden rounded-[18px] bg-surface shadow-soft">
            <div class="skeleton-shimmer aspect-[16/10] w-full" />
            <div class="space-y-3 p-5">
              <div class="skeleton-shimmer h-4 w-24 rounded-full" />
              <div class="skeleton-shimmer h-5 w-5/6 rounded-md" />
              <div class="skeleton-shimmer h-4 w-2/3 rounded-md" />
            </div>
          </div>
        </div>

        <EmptyState
          v-else-if="!loadError && items.length === 0"
          class="mt-4"
          icon="feather-alt"
          :title="!hasActiveFilters ? '论坛里还没有主题' : '没有符合条件的主题'"
          :description="!hasActiveFilters ? '发布一篇纯文字讨论，或上传校园摄影与短片作品，和大家一起交流。' : '试试移除上方部分筛选条件，或更换关键词重新搜索。'"
          action-label="发布主题"
          action-to="/share/new"
        />

        <!-- 列表视图（外圆角 24px / 内边距 16px -> 缩略图内圆角 8px） -->
        <div v-else-if="viewMode === 'list'" class="mt-4 space-y-3">
          <article
            v-for="note in items"
            :key="note.id"
            class="group flex items-start justify-between gap-4 rounded-[var(--radius-xl)] border border-line/70 bg-surface p-4 transition-colors duration-200 hover:border-ink/25"
          >
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2 text-[12px]">
                <span class="rounded-full bg-canvas px-2 py-0.5 text-[11px] font-medium text-ink/85">{{ note.board }}</span>
                <span class="text-faint">{{ note.category }}</span>
                <RouterLink
                  v-if="note.activityId && getActivityName(note.activityId)"
                  :to="`/activities/${note.activityId}`"
                  class="rounded-full bg-pujiang/10 px-2 py-0.5 text-[11px] font-medium text-apple-link hover:bg-pujiang hover:text-white"
                >
                  {{ getActivityName(note.activityId) }}
                </RouterLink>
              </div>

              <RouterLink :to="`/share/${note.id}`" class="mt-2 block">
                <h2 class="text-[18px] font-semibold leading-snug tracking-[-0.015em] text-ink transition-colors group-hover:text-apple-link">
                  {{ note.title }}
                </h2>
                <p v-if="note.excerpt" class="mt-2 line-clamp-2 text-[14px] leading-6 text-faint">
                  {{ note.excerpt }}
                </p>
              </RouterLink>

              <div class="mt-4 flex flex-wrap items-center gap-x-4 gap-y-1 text-[12px] text-faint">
                <RouterLink
                  v-if="getMember(note.authorId)"
                  :to="`/members/${note.authorId}`"
                  class="inline-flex items-center gap-2 font-medium text-ink/85 hover:text-apple-link"
                >
                  <AvatarBadge :member="getMember(note.authorId)" :size="24" />
                  <span>{{ getMember(note.authorId)?.name }}</span>
                </RouterLink>
                <span v-else>已离台成员</span>
                <time :datetime="note.publishedAt" :title="`发布于 ${formatFullTime(note.publishedAt)}`">发布于 {{ formatFullTime(note.publishedAt) }}</time>
                <span v-if="note.commentCount > 0 && note.lastReplyAt">最后回复 {{ relativeTime(note.lastReplyAt) }}</span>
                <span class="tabular-nums">{{ note.commentCount }} 回复</span>
                <button
                  type="button"
                  :aria-label="note.likedByCurrentUser ? '取消点赞' : '点赞'"
                  :aria-pressed="note.likedByCurrentUser"
                  class="inline-flex touch-manipulation items-center gap-1 rounded-full px-1.5 py-0.5 tabular-nums [@media(hover:hover)]:hover:text-[#FF2D55]"
                  :class="note.likedByCurrentUser ? 'font-medium text-[#FF2D55]' : 'text-faint'"
                  @click.stop.prevent="handleListLike(note, $event)"
                >
                  <span
                    class="like-heart-wrap"
                    :class="animatingLikeIds.has(note.id) ? 'like-heart-burst' : ''"
                  >
                    <FontAwesomeIcon
                      icon="heart"
                      class="h-3 w-3"
                      :class="[
                        note.likedByCurrentUser ? 'text-[#FF2D55]' : '',
                        animatingLikeIds.has(note.id) ? 'like-pop' : ''
                      ]"
                    />
                  </span>
                  <span>{{ note.likeCount }} 赞</span>
                </button>
                <span class="tabular-nums">{{ note.viewCount }} 浏览</span>
              </div>
            </div>

            <RouterLink
              v-if="note.mediaType !== 'text' && note.poster"
              :to="`/share/${note.id}`"
              class="relative hidden shrink-0 overflow-hidden rounded-[var(--radius-inner-in-xl-p4)] bg-canvas sm:block"
            >
              <img
                :src="note.poster"
                :alt="note.title"
                loading="lazy"
                class="h-[88px] w-[132px] object-cover transition-transform duration-500 ease-apple group-hover:scale-[1.03]"
              />
              <span
                v-if="note.mediaType === 'video'"
                class="icon-slot-24 absolute bottom-2 right-2 rounded-full bg-black/85 text-white"
              >
                <FontAwesomeIcon icon="play" class="h-2.5 w-2.5" />
              </span>
              <span
                v-else-if="note.mediaType === 'live'"
                class="absolute left-1.5 top-1.5 inline-flex h-5 items-center rounded-full bg-black/70 px-1.5 text-[10px] font-medium text-white"
              >
                实况
              </span>
              <span
                v-else-if="note.mediaType === 'image' && note.mediaUrls && note.mediaUrls.length > 1"
                class="absolute bottom-1.5 right-1.5 inline-flex h-5 items-center gap-1 rounded-full bg-black/75 px-1.5 text-[10px] font-medium tabular-nums text-white"
              >
                {{ note.mediaUrls.length }} 图
              </span>
            </RouterLink>
          </article>
        </div>

        <!-- 卡片视图 -->
        <div v-else class="mt-4 grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
          <NoteCard
            v-for="note in items"
            :key="note.id"
            :note="note"
            :author="getMember(note.authorId)"
          />
        </div>

        <div v-if="totalPages > 1" class="mt-10 flex items-center justify-center gap-3">
          <button
            type="button"
            class="btn-secondary px-4 py-2 text-[13px]"
            :disabled="currentPage <= 1"
            @click="updateQuery({ page: currentPage - 1 })"
          >
            上一页
          </button>
          <span class="px-3 text-[13px] tabular-nums text-faint">
            {{ currentPage }} / {{ totalPages }}
          </span>
          <button
            type="button"
            class="btn-secondary px-4 py-2 text-[13px]"
            :disabled="currentPage >= totalPages"
            @click="updateQuery({ page: currentPage + 1 })"
          >
            下一页
          </button>
        </div>
      </div>
    </section>
  </div>
</template>
