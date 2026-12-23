<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import CopyStatusBadge from '../../components/CopyStatusBadge.vue'
import {
  formatDate,
  formatShortDate,
  GEAR_STATUS_META,
  getActivityCardLabel,
  getActivityParticipantCount,
  isRegisteredAccount
} from '../../lib/constants'

usePageMeta(
  '运营概览',
  '育明电视台 YMTV 后台概览，支持拖拽编辑小组件布局，常用入口按最近点击频率自动排序。'
)

const store = useAppStore()
const toast = useToast()

// ============================================================================
// Apple 风格小组件磁吸/拖拽布局配置（localStorage 持久化）
// ============================================================================
const LAYOUT_STORAGE_KEY = 'ymtv-admin-overview-layout-v1'
const USAGE_STORAGE_KEY = 'ymtv-admin-quicklink-usage-v1'

type KpiId =
  | 'members'
  | 'activities'
  | 'pending_copy'
  | 'equipment'
  | 'storage_cards'
  | 'notes'
  | 'station_gear'
  | 'carousels'

type PanelId =
  | 'recent_activities'
  | 'latest_notes'
  | 'pending_copy_list'
  | 'storage_cards'
  | 'station_gear'
  | 'latest_members'

type WidgetKind = 'kpi' | 'panel'

interface LayoutConfig {
  kpis: [KpiId | null, KpiId | null, KpiId | null, KpiId | null]
  panels: [PanelId | null, PanelId | null]
}

interface QuickLinkUsage {
  count: number
  lastAt: number
}

interface DragPayload {
  kind: WidgetKind
  id: KpiId | PanelId
  sourceSlot: number | null // null 表示来自底部小组件库
}

const DEFAULT_LAYOUT: LayoutConfig = {
  kpis: ['members', 'activities', 'pending_copy', 'equipment'],
  panels: ['recent_activities', 'latest_notes']
}

const ALL_KPI_IDS: { id: KpiId; label: string; to: string; description: string; icon: string }[] = [
  { id: 'members', label: '在册台员', to: '/admin/members', description: '已注册台员账号', icon: 'users' },
  { id: 'activities', label: '拍摄活动', to: '/admin/activities', description: '全部活动记录', icon: 'calendar-alt' },
  { id: 'pending_copy', label: '待拷卡', to: '/admin/activities', description: '等待拷卡归档', icon: 'clock' },
  { id: 'equipment', label: '设备型号', to: '/admin/equipment', description: '目录收录型号数', icon: 'camera' },
  { id: 'storage_cards', label: '储存卡总数', to: '/admin/storage-cards', description: '已登记 SD/TF 卡', icon: 'sd-card' },
  { id: 'notes', label: '论坛主题', to: '/admin/notes', description: '全部帖子与公告', icon: 'comments' },
  { id: 'station_gear', label: '公用器材', to: '/admin/equipment', description: '台内可借器材数', icon: 'video' },
  { id: 'carousels', label: '首页轮播', to: '/admin/carousels', description: '已上架轮播数量', icon: 'images' }
]

const ALL_PANEL_IDS: { id: PanelId; label: string; description: string; icon: string }[] = [
  { id: 'recent_activities', label: '近期活动', description: '最新创建的拍摄活动与拷卡状态', icon: 'calendar-alt' },
  { id: 'latest_notes', label: '最新论坛帖子', description: '台员发布的最新作品与讨论', icon: 'comments' },
  { id: 'pending_copy_list', label: '待拷卡清单', description: '仍待拷卡或拷卡中的活动', icon: 'clock' },
  { id: 'storage_cards', label: '储存卡概览', description: '最近登记的储存卡与关联活动', icon: 'sd-card' },
  { id: 'station_gear', label: '公用器材状态', description: '台内公用器材借还情况', icon: 'camera' },
  { id: 'latest_members', label: '最新成员', description: '最近加入或注册的台员账号', icon: 'users' }
]

const BASE_QUICK_LINKS = [
  { to: '/admin/activities', label: '排活动与拷卡', description: '新建拍摄活动、标记拷卡完成', icon: 'calendar-alt' },
  { to: '/admin/members', label: '管理台员账号', description: '改资料、审核申请、同步账号', icon: 'users' },
  { to: '/admin/equipment', label: '维护器材目录', description: '增删品牌、分类和型号', icon: 'camera' },
  { to: '/admin/storage-cards', label: '登记储存卡', description: '记录卡号并关联到活动', icon: 'sd-card' },
  { to: '/admin/carousels', label: '编辑首页轮播', description: '更换封面图与展示顺序', icon: 'images' },
  { to: '/admin/notes', label: '交流论坛管理', description: '发公告、维护板块与标签', icon: 'comments' },
  { to: '/admin/settings', label: '后端设置', description: '存储、备份与 YunoPass 接入', icon: 'sliders-h' }
]

function loadLayout(): LayoutConfig {
  try {
    const raw = localStorage.getItem(LAYOUT_STORAGE_KEY)
    if (!raw) return { kpis: [...DEFAULT_LAYOUT.kpis], panels: [...DEFAULT_LAYOUT.panels] }
    const parsed = JSON.parse(raw) as Partial<LayoutConfig>
    const validKpis = new Set<string>(ALL_KPI_IDS.map((k) => k.id))
    const validPanels = new Set<string>(ALL_PANEL_IDS.map((p) => p.id))
    const kpis =
      Array.isArray(parsed.kpis) &&
      parsed.kpis.length === 4 &&
      parsed.kpis.every((id) => id === null || validKpis.has(id))
        ? (parsed.kpis as LayoutConfig['kpis'])
        : ([...DEFAULT_LAYOUT.kpis] as LayoutConfig['kpis'])
    const panels =
      Array.isArray(parsed.panels) &&
      parsed.panels.length === 2 &&
      parsed.panels.every((id) => id === null || validPanels.has(id))
        ? (parsed.panels as LayoutConfig['panels'])
        : ([...DEFAULT_LAYOUT.panels] as LayoutConfig['panels'])
    return { kpis, panels }
  } catch {
    return { kpis: [...DEFAULT_LAYOUT.kpis], panels: [...DEFAULT_LAYOUT.panels] }
  }
}

function persistLayout(next: LayoutConfig) {
  try {
    localStorage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(next))
  } catch {
    // ignore storage quota errors
  }
}

function loadUsage(): Record<string, QuickLinkUsage> {
  try {
    const raw = localStorage.getItem(USAGE_STORAGE_KEY)
    if (!raw) return {}
    const parsed = JSON.parse(raw) as Record<string, QuickLinkUsage>
    return parsed && typeof parsed === 'object' ? parsed : {}
  } catch {
    return {}
  }
}

const layout = ref<LayoutConfig>(loadLayout())
const usageMap = ref<Record<string, QuickLinkUsage>>(loadUsage())

// 编辑模式与拖拽状态
const isEditing = ref(false)
const galleryQuery = ref('')
const activeDrag = ref<DragPayload | null>(null)
const dragOverSlot = ref<string | null>(null)

function enterEditMode() {
  isEditing.value = true
  galleryQuery.value = ''
}

function exitEditMode() {
  isEditing.value = false
  activeDrag.value = null
  dragOverSlot.value = null
  persistLayout(layout.value)
  toast.success('小组件布局已保存')
}

function resetLayout() {
  layout.value = {
    kpis: [...DEFAULT_LAYOUT.kpis],
    panels: [...DEFAULT_LAYOUT.panels]
  }
  persistLayout(layout.value)
  toast.success('已恢复默认小组件布局')
}

function removeKpi(slotIdx: number) {
  const next = [...layout.value.kpis] as LayoutConfig['kpis']
  next[slotIdx] = null
  layout.value = { ...layout.value, kpis: next }
  persistLayout(layout.value)
}

function removePanel(slotIdx: number) {
  const next = [...layout.value.panels] as LayoutConfig['panels']
  next[slotIdx] = null
  layout.value = { ...layout.value, panels: next }
  persistLayout(layout.value)
}

function toggleWidgetQuick(kind: WidgetKind, id: KpiId | PanelId) {
  if (kind === 'kpi') {
    const next = [...layout.value.kpis] as LayoutConfig['kpis']
    const existingIdx = next.indexOf(id as KpiId)
    if (existingIdx >= 0) {
      next[existingIdx] = null
      layout.value = { ...layout.value, kpis: next }
      persistLayout(layout.value)
      return
    }
    const emptyIdx = next.findIndex((item) => item === null)
    const targetIdx = emptyIdx >= 0 ? emptyIdx : 3
    next[targetIdx] = id as KpiId
    layout.value = { ...layout.value, kpis: next }
    persistLayout(layout.value)
  } else {
    const next = [...layout.value.panels] as LayoutConfig['panels']
    const existingIdx = next.indexOf(id as PanelId)
    if (existingIdx >= 0) {
      next[existingIdx] = null
      layout.value = { ...layout.value, panels: next }
      persistLayout(layout.value)
      return
    }
    const emptyIdx = next.findIndex((item) => item === null)
    const targetIdx = emptyIdx >= 0 ? emptyIdx : 1
    next[targetIdx] = id as PanelId
    layout.value = { ...layout.value, panels: next }
    persistLayout(layout.value)
  }
}

function onDragStart(event: DragEvent, payload: DragPayload) {
  activeDrag.value = payload
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = payload.sourceSlot === null ? 'copy' : 'move'
    event.dataTransfer.setData('text/plain', JSON.stringify(payload))
  }
}

function onDragEnd() {
  activeDrag.value = null
  dragOverSlot.value = null
}

function canDropOn(kind: WidgetKind) {
  return activeDrag.value?.kind === kind
}

function onDragOver(event: DragEvent, kind: WidgetKind, slotIdx: number) {
  if (!canDropOn(kind)) return
  event.preventDefault()
  dragOverSlot.value = `${kind}:${slotIdx}`
  if (event.dataTransfer) {
    event.dataTransfer.dropEffect = activeDrag.value?.sourceSlot === null ? 'copy' : 'move'
  }
}

function onDragLeave(kind: WidgetKind, slotIdx: number) {
  if (dragOverSlot.value === `${kind}:${slotIdx}`) {
    dragOverSlot.value = null
  }
}

function onDropSlot(event: DragEvent, kind: WidgetKind, targetIdx: number) {
  event.preventDefault()
  dragOverSlot.value = null
  const drag = activeDrag.value
  activeDrag.value = null
  if (!drag || drag.kind !== kind) return

  if (kind === 'kpi') {
    const next = [...layout.value.kpis] as LayoutConfig['kpis']
    if (drag.sourceSlot !== null) {
      if (drag.sourceSlot === targetIdx) return
      const temp = next[targetIdx]
      next[targetIdx] = next[drag.sourceSlot]
      next[drag.sourceSlot] = temp
    } else {
      const existingIdx = next.indexOf(drag.id as KpiId)
      if (existingIdx >= 0 && existingIdx !== targetIdx) {
        const temp = next[targetIdx]
        next[targetIdx] = drag.id as KpiId
        next[existingIdx] = temp
      } else {
        next[targetIdx] = drag.id as KpiId
      }
    }
    layout.value = { ...layout.value, kpis: next }
    persistLayout(layout.value)
  } else {
    const next = [...layout.value.panels] as LayoutConfig['panels']
    if (drag.sourceSlot !== null) {
      if (drag.sourceSlot === targetIdx) return
      const temp = next[targetIdx]
      next[targetIdx] = next[drag.sourceSlot]
      next[drag.sourceSlot] = temp
    } else {
      const existingIdx = next.indexOf(drag.id as PanelId)
      if (existingIdx >= 0 && existingIdx !== targetIdx) {
        const temp = next[targetIdx]
        next[targetIdx] = drag.id as PanelId
        next[existingIdx] = temp
      } else {
        next[targetIdx] = drag.id as PanelId
      }
    }
    layout.value = { ...layout.value, panels: next }
    persistLayout(layout.value)
  }
}

const filteredGalleryKpis = computed(() => {
  const q = galleryQuery.value.trim().toLowerCase()
  return ALL_KPI_IDS.filter(
    (item) => !q || item.label.toLowerCase().includes(q) || item.description.toLowerCase().includes(q)
  )
})

const filteredGalleryPanels = computed(() => {
  const q = galleryQuery.value.trim().toLowerCase()
  return ALL_PANEL_IDS.filter(
    (item) => !q || item.label.toLowerCase().includes(q) || item.description.toLowerCase().includes(q)
  )
})

function recordQuickLinkClick(to: string) {
  const prev = usageMap.value[to] ?? { count: 0, lastAt: 0 }
  const next = {
    ...usageMap.value,
    [to]: { count: prev.count + 1, lastAt: Date.now() }
  }
  usageMap.value = next
  try {
    localStorage.setItem(USAGE_STORAGE_KEY, JSON.stringify(next))
  } catch {
    // ignore storage errors
  }
}

const sortedQuickLinks = computed(() =>
  [...BASE_QUICK_LINKS]
    .map((link, index) => ({
      ...link,
      index,
      count: usageMap.value[link.to]?.count ?? 0,
      lastAt: usageMap.value[link.to]?.lastAt ?? 0
    }))
    .sort((a, b) => {
      if (b.count !== a.count) return b.count - a.count
      if (b.lastAt !== a.lastAt) return b.lastAt - a.lastAt
      return a.index - b.index
    })
)

// ============================================================================
// 数据聚合
// ============================================================================
const equipmentCount = computed(() =>
  store.equipmentBrands.reduce(
    (total, brand) =>
      total + brand.categories.reduce((sum, category) => sum + category.models.length, 0),
    0
  )
)

const registeredMemberCount = computed(
  () => store.members.filter((member) => isRegisteredAccount(member)).length
)

const pendingCount = computed(
  () => store.activities.filter((activity) => activity.copyStatus === 'pending').length
)

const onlineCarouselCount = computed(
  () => store.carousel.filter((slide) => slide.online).length
)

const availableGearCount = computed(
  () => store.stationGear.filter((gear) => gear.status === 'available').length
)

function resolveKpi(id: KpiId) {
  switch (id) {
    case 'members':
      return { id, label: '在册台员', value: registeredMemberCount.value, sub: '已注册台员账号', to: '/admin/members', dot: '' }
    case 'activities':
      return { id, label: '拍摄活动', value: store.activities.length, sub: '全部活动记录', to: '/admin/activities', dot: '' }
    case 'pending_copy':
      return {
        id,
        label: '待拷卡',
        value: pendingCount.value,
        sub: pendingCount.value > 0 ? '有素材等待拷卡归档' : '全部素材已归档',
        to: '/admin/activities',
        dot: pendingCount.value > 0 ? '#d97706' : 'var(--vue-emerald)'
      }
    case 'equipment':
      return { id, label: '设备型号', value: equipmentCount.value, sub: `共 ${store.equipmentBrands.length} 个品牌`, to: '/admin/equipment', dot: '' }
    case 'storage_cards':
      return { id, label: '储存卡总数', value: store.storageCards.length, sub: '已登记 SD / TF 卡', to: '/admin/storage-cards', dot: '' }
    case 'notes':
      return { id, label: '论坛主题', value: store.totalNoteCount, sub: `${store.forumBoards.length} 个讨论板块`, to: '/admin/notes', dot: '' }
    case 'station_gear':
      return { id, label: '公用器材', value: store.stationGear.length, sub: `当前可借 ${availableGearCount.value} 件`, to: '/admin/equipment', dot: availableGearCount.value > 0 ? 'var(--vue-emerald)' : '' }
    case 'carousels':
      return { id, label: '首页轮播', value: onlineCarouselCount.value, sub: `共 ${store.carousel.length} 张素材`, to: '/admin/carousels', dot: '' }
  }
}

const activities = computed(() =>
  [...store.activities]
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
    .slice(0, 5)
)

const pendingActivities = computed(() =>
  [...store.activities]
    .filter((activity) => activity.copyStatus !== 'done')
    .sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime())
    .slice(0, 5)
)

const notes = computed(() =>
  [...store.notes]
    .sort((a, b) => new Date(b.publishedAt).getTime() - new Date(a.publishedAt).getTime())
    .slice(0, 4)
)

const recentCards = computed(() =>
  [...store.storageCards]
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
    .slice(0, 5)
)

const recentGear = computed(() => store.stationGear.slice(0, 5))

const latestMembers = computed(() =>
  [...store.members]
    .filter((member) => isRegisteredAccount(member))
    .slice(0, 5)
)

function linkedActivityName(cardId: string) {
  return store.activities.find((activity) => activity.storageCardIds.includes(cardId))?.name ?? '未关联'
}
</script>

<template>
  <div class="space-y-6" :class="{ 'pb-[360px] sm:pb-[390px]': isEditing }">
    <AdminPageHeader
      eyebrow="OVERVIEW"
      :title="`${store.currentUser?.name ?? '管理员'}，欢迎回来`"
      :description="
        isEditing
          ? '拖拽下方小组件库卡片到虚线卡槽，或拖动现有小组件互相交换位置。'
          : '上方 4 个快捷指标与下方 2 个详情面板均可拖拽编辑，常用入口按最近点击频率自动排序。'
      "
    >
      <template #actions>
        <template v-if="isEditing">
          <button type="button" class="btn-secondary" @click="resetLayout">
            <FontAwesomeIcon icon="undo" class="h-3 w-3" aria-hidden="true" />
            恢复默认
          </button>
          <button type="button" class="btn-primary" @click="exitEditMode">
            <FontAwesomeIcon icon="check" class="h-3 w-3" aria-hidden="true" />
            完成
          </button>
        </template>
        <template v-else>
          <button type="button" class="btn-secondary" @click="enterEditMode">
            <FontAwesomeIcon icon="th-large" class="h-3 w-3" aria-hidden="true" />
            编辑小组件
          </button>
          <RouterLink to="/admin/activities" class="btn-primary" @click="recordQuickLinkClick('/admin/activities')">
            <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
            管理活动
          </RouterLink>
        </template>
      </template>
    </AdminPageHeader>

    <!-- 上方 4 个可磁吸拖拽快捷指标卡 -->
    <div
      class="grid grid-cols-2 lg:grid-cols-4"
      :class="isEditing ? 'gap-3.5' : 'admin-card gap-0 overflow-hidden'"
    >
      <template v-for="(kpiId, idx) in layout.kpis" :key="`kpi-slot-${idx}`">
        <!-- 编辑模式卡槽 -->
        <div
          v-if="isEditing"
          class="relative min-h-[124px] rounded-[16px] border border-dashed transition-all duration-200"
          :class="[
            dragOverSlot === `kpi:${idx}`
              ? 'scale-[1.02] border-[#40B883] bg-[#40B883]/10 ring-2 ring-[#40B883]/40'
              : kpiId
                ? 'border-line bg-surface shadow-[0_6px_20px_rgba(0,0,0,0.06)] dark:shadow-[0_6px_20px_rgba(0,0,0,0.3)]'
                : 'border-ink/20 bg-canvas/60'
          ]"
          :draggable="Boolean(kpiId)"
          @dragstart="kpiId && onDragStart($event, { kind: 'kpi', id: kpiId, sourceSlot: idx })"
          @dragend="onDragEnd"
          @dragover="onDragOver($event, 'kpi', idx)"
          @dragleave="onDragLeave('kpi', idx)"
          @drop="onDropSlot($event, 'kpi', idx)"
        >
          <template v-if="kpiId">
            <button
              type="button"
              :aria-label="`移除${resolveKpi(kpiId).label}`"
              class="absolute -left-2 -top-2 z-10 inline-flex h-6 w-6 items-center justify-center rounded-full border border-line bg-surface text-ink shadow-md transition-transform hover:scale-110 hover:bg-red-500 hover:text-white active:scale-95"
              @click.stop="removeKpi(idx)"
            >
              <FontAwesomeIcon icon="minus" class="h-2.5 w-2.5" />
            </button>
            <div class="flex h-full cursor-grab flex-col justify-between p-4 active:cursor-grabbing sm:p-5">
              <div class="flex items-center justify-between text-[12px] text-faint">
                <span class="inline-flex items-center gap-1.5">
                  {{ resolveKpi(kpiId).label }}
                  <span
                    v-if="resolveKpi(kpiId).dot"
                    class="h-1.5 w-1.5 rounded-full"
                    :style="`background-color: ${resolveKpi(kpiId).dot};`"
                  />
                </span>
                <FontAwesomeIcon icon="grip-vertical" class="h-3 w-3 opacity-45" />
              </div>
              <p class="mt-2.5 text-[30px] font-medium tabular-nums tracking-tight text-ink">
                {{ resolveKpi(kpiId).value }}
              </p>
              <p class="mt-1 text-[12px] text-faint">{{ resolveKpi(kpiId).sub }}</p>
            </div>
          </template>
          <div v-else class="flex h-full flex-col items-center justify-center gap-1.5 p-4 text-center text-faint">
            <FontAwesomeIcon icon="plus" class="h-4 w-4 opacity-50" />
            <span class="text-[11px]">拖入指标卡到槽位 {{ idx + 1 }}</span>
          </div>
        </div>

        <!-- 浏览模式卡片 -->
        <RouterLink
          v-else-if="kpiId"
          :to="resolveKpi(kpiId).to"
          class="group p-4 transition-colors hover:bg-canvas/50 sm:p-5 lg:border-b-0 lg:border-r lg:last:border-r-0"
          :class="[
            idx < 2 ? 'border-b border-line' : '',
            idx % 2 === 0 ? 'border-r border-line' : ''
          ]"
          @click="recordQuickLinkClick(resolveKpi(kpiId).to)"
        >
          <div class="flex items-center justify-between text-[12px] text-faint">
            <span class="inline-flex items-center gap-1.5">
              {{ resolveKpi(kpiId).label }}
              <span
                v-if="resolveKpi(kpiId).dot"
                class="h-1.5 w-1.5 rounded-full"
                :style="`background-color: ${resolveKpi(kpiId).dot};`"
              />
            </span>
            <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 opacity-0 transition-all duration-200 group-hover:translate-x-0.5 group-hover:opacity-70" />
          </div>
          <p class="mt-2.5 text-[30px] font-medium tabular-nums tracking-tight text-ink">
            {{ resolveKpi(kpiId).value }}
          </p>
          <p class="mt-1 text-[12px] text-faint">{{ resolveKpi(kpiId).sub }}</p>
        </RouterLink>
        <div
          v-else
          class="flex min-h-[120px] items-center justify-center p-4 text-[12px] text-faint lg:border-b-0 lg:border-r lg:last:border-r-0"
          :class="[
            idx < 2 ? 'border-b border-line' : '',
            idx % 2 === 0 ? 'border-r border-line' : ''
          ]"
        >
          空指标位
        </div>
      </template>
    </div>

    <!-- 主工作区：2 个可磁吸拖拽详情面板 + 右侧按频率排序常用入口 -->
    <div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1.55fr)_minmax(280px,0.45fr)]">
      <div class="min-w-0 space-y-6">
        <template v-for="(panelId, slotIdx) in layout.panels" :key="`panel-slot-${slotIdx}`">
          <div
            class="relative transition-all duration-200"
            :class="[
              isEditing
                ? 'rounded-[18px] border border-dashed p-1.5'
                : '',
              isEditing && dragOverSlot === `panel:${slotIdx}`
                ? 'scale-[1.01] border-[#40B883] bg-[#40B883]/10 ring-2 ring-[#40B883]/35'
                : isEditing && panelId
                  ? 'border-line bg-surface/60 shadow-[0_8px_24px_rgba(0,0,0,0.05)]'
                  : isEditing
                    ? 'border-ink/20 bg-canvas/50'
                    : ''
            ]"
            :draggable="isEditing && Boolean(panelId)"
            @dragstart="isEditing && panelId && onDragStart($event, { kind: 'panel', id: panelId, sourceSlot: slotIdx })"
            @dragend="onDragEnd"
            @dragover="isEditing && onDragOver($event, 'panel', slotIdx)"
            @dragleave="isEditing && onDragLeave('panel', slotIdx)"
            @drop="isEditing && onDropSlot($event, 'panel', slotIdx)"
          >
            <button
              v-if="isEditing && panelId"
              type="button"
              :aria-label="`移除详情面板 ${slotIdx + 1}`"
              class="absolute -left-2 -top-2 z-10 inline-flex h-6 w-6 items-center justify-center rounded-full border border-line bg-surface text-ink shadow-md transition-transform hover:scale-110 hover:bg-red-500 hover:text-white active:scale-95"
              @click.stop="removePanel(slotIdx)"
            >
              <FontAwesomeIcon icon="minus" class="h-2.5 w-2.5" />
            </button>
            <div
              v-if="isEditing && panelId"
              class="pointer-events-none absolute right-3 top-3 z-10 inline-flex items-center gap-1 rounded-full border border-line bg-surface/90 px-2 py-0.5 text-[10px] font-medium text-faint shadow-sm backdrop-blur-sm"
            >
              <FontAwesomeIcon icon="grip-vertical" class="h-2.5 w-2.5" />
              拖动交换
            </div>

            <div v-if="!panelId" class="flex min-h-[140px] flex-col items-center justify-center gap-2 rounded-[14px] p-6 text-center text-faint">
              <FontAwesomeIcon icon="plus" class="h-5 w-5 opacity-45" />
              <p class="text-[12px]">{{ isEditing ? `从下方小组件库拖入详情面板到槽位 ${slotIdx + 1}` : '空详情面板（点击右上角「编辑小组件」添加）' }}</p>
            </div>

            <!-- 面板：近期活动 -->
            <section v-else-if="panelId === 'recent_activities'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">近期活动</h3>
                  <p class="mt-0.5 text-[12px] text-faint">点击活动名称查看前台详情</p>
                </div>
                <RouterLink
                  to="/admin/activities"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/activities')"
                >
                  全部活动
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="activities.length === 0" class="px-5 py-12 text-center">
                <p class="text-[13px] text-faint">暂时还没有活动</p>
              </div>
              <template v-else>
                <div class="divide-y divide-line md:hidden">
                  <RouterLink
                    v-for="activity in activities"
                    :key="activity.id"
                    :to="`/activities/${activity.id}`"
                    class="block px-5 py-3.5 transition-colors hover:bg-canvas/50"
                  >
                    <div class="flex items-start justify-between gap-2">
                      <span class="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">{{ activity.name }}</span>
                      <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
                    </div>
                    <p class="mt-1.5 text-[12px] text-faint">
                      {{ formatDate(activity.date) }} · {{ activity.location || '未填地点' }} · {{ getActivityParticipantCount(activity) }} 人 · {{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张卡
                    </p>
                  </RouterLink>
                </div>
                <div class="hidden overflow-x-auto md:block">
                  <table class="admin-table min-w-[600px]">
                    <thead>
                      <tr>
                        <th>活动名称</th>
                        <th>日期</th>
                        <th>参与人数</th>
                        <th>卡片</th>
                        <th>拷卡状态</th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr v-for="activity in activities" :key="activity.id">
                        <td>
                          <RouterLink :to="`/activities/${activity.id}`" class="font-medium text-ink hover:underline">
                            {{ activity.name }}
                          </RouterLink>
                          <p class="mt-0.5 text-[11px] text-faint">{{ activity.location || '未填地点' }}</p>
                        </td>
                        <td class="whitespace-nowrap font-mono text-[12px] text-faint">{{ formatDate(activity.date) }}</td>
                        <td class="font-mono text-[12px] tabular-nums text-muted">{{ getActivityParticipantCount(activity) }} 人</td>
                        <td class="font-mono text-[12px] tabular-nums text-muted">{{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张</td>
                        <td><CopyStatusBadge :status="activity.copyStatus" compact /></td>
                      </tr>
                    </tbody>
                  </table>
                </div>
              </template>
            </section>

            <!-- 面板：最新论坛帖子 -->
            <section v-else-if="panelId === 'latest_notes'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">最新论坛帖子</h3>
                  <p class="mt-0.5 text-[12px] text-faint">台员发布的最新作品与讨论</p>
                </div>
                <RouterLink
                  to="/admin/notes"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/notes')"
                >
                  管理帖子
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="notes.length === 0" class="px-5 py-12 text-center">
                <p class="text-[13px] text-faint">暂时还没有帖子</p>
              </div>
              <div v-else class="divide-y divide-line">
                <RouterLink
                  v-for="note in notes"
                  :key="note.id"
                  :to="`/share/${note.id}`"
                  class="group flex items-center gap-3.5 px-5 py-3.5 transition-colors hover:bg-canvas/50 sm:gap-4"
                >
                  <img
                    v-if="note.mediaType !== 'text' && note.poster"
                    :src="note.poster"
                    alt=""
                    class="h-11 w-16 shrink-0 rounded-[8px] object-cover ring-1 ring-line"
                    loading="lazy"
                  />
                  <span
                    v-else
                    class="inline-flex h-11 w-16 shrink-0 items-center justify-center rounded-[8px] bg-canvas text-faint"
                  >
                    <FontAwesomeIcon icon="feather-alt" class="h-3.5 w-3.5" aria-hidden="true" />
                  </span>
                  <div class="min-w-0 flex-1">
                    <p class="line-clamp-1 text-[13px] font-medium text-ink group-hover:underline">{{ note.title }}</p>
                    <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-faint">
                      <span>{{ store.members.find((member) => member.id === note.authorId)?.name ?? '已离台成员' }}</span>
                      <span aria-hidden="true">·</span>
                      <span>{{ note.category }}</span>
                      <span aria-hidden="true">·</span>
                      <span class="font-mono">{{ formatShortDate(note.publishedAt.slice(0, 10)) }}</span>
                    </div>
                  </div>
                  <div class="hidden shrink-0 items-center gap-3 font-mono text-[11px] tabular-nums text-faint sm:flex">
                    <span>{{ note.likeCount }} 赞</span>
                    <span>{{ note.commentCount }} 评</span>
                  </div>
                </RouterLink>
              </div>
            </section>

            <!-- 面板：待拷卡清单 -->
            <section v-else-if="panelId === 'pending_copy_list'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">待拷卡清单</h3>
                  <p class="mt-0.5 text-[12px] text-faint">当前仍待拷卡或正在拷卡的拍摄任务</p>
                </div>
                <RouterLink
                  to="/admin/activities"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/activities')"
                >
                  去处理
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="pendingActivities.length === 0" class="px-5 py-12 text-center">
                <p class="inline-flex items-center gap-2 text-[13px] font-medium" style="color: var(--vue-emerald);">
                  <FontAwesomeIcon icon="check-circle" class="h-4 w-4" />
                  所有活动素材均已完成拷卡归档
                </p>
              </div>
              <div v-else class="divide-y divide-line">
                <RouterLink
                  v-for="activity in pendingActivities"
                  :key="activity.id"
                  :to="`/activities/${activity.id}`"
                  class="flex items-center justify-between gap-4 px-5 py-3.5 transition-colors hover:bg-canvas/50"
                >
                  <div class="min-w-0 flex-1">
                    <p class="truncate text-[13px] font-medium text-ink">{{ activity.name }}</p>
                    <p class="mt-0.5 font-mono text-[11px] text-faint">{{ formatDate(activity.date) }} · {{ activity.location || '未填地点' }}</p>
                  </div>
                  <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
                </RouterLink>
              </div>
            </section>

            <!-- 面板：储存卡概览 -->
            <section v-else-if="panelId === 'storage_cards'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">储存卡概览</h3>
                  <p class="mt-0.5 text-[12px] text-faint">最近登记的储存卡及其活动关联</p>
                </div>
                <RouterLink
                  to="/admin/storage-cards"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/storage-cards')"
                >
                  全部卡片
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="recentCards.length === 0" class="px-5 py-12 text-center">
                <p class="text-[13px] text-faint">暂时还没有登记储存卡</p>
              </div>
              <div v-else class="divide-y divide-line">
                <div v-for="card in recentCards" :key="card.id" class="flex items-center justify-between gap-3 px-5 py-3.5">
                  <div class="flex min-w-0 items-center gap-3">
                    <img v-if="card.frontImage" :src="card.frontImage" alt="" class="h-9 w-12 shrink-0 rounded-[6px] object-cover ring-1 ring-line" />
                    <span v-else class="flex h-9 w-12 shrink-0 items-center justify-center rounded-[6px] bg-canvas text-faint">
                      <FontAwesomeIcon icon="sd-card" class="h-3.5 w-3.5" />
                    </span>
                    <div class="min-w-0">
                      <p class="truncate text-[13px] font-medium text-ink">{{ card.label }}</p>
                      <p class="mt-0.5 text-[11px] text-faint">{{ card.type }} · {{ card.capacity }} · {{ store.members.find((m) => m.id === card.ownerId)?.name ?? '未绑定' }}</p>
                    </div>
                  </div>
                  <span class="shrink-0 rounded-full bg-canvas px-2.5 py-0.5 text-[11px] text-muted">{{ linkedActivityName(card.id) }}</span>
                </div>
              </div>
            </section>

            <!-- 面板：公用器材状态 -->
            <section v-else-if="panelId === 'station_gear'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">公用器材状态</h3>
                  <p class="mt-0.5 text-[12px] text-faint">台内公用器材资产借还情况</p>
                </div>
                <RouterLink
                  to="/admin/equipment"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/equipment')"
                >
                  管理器材
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="recentGear.length === 0" class="px-5 py-12 text-center">
                <p class="text-[13px] text-faint">暂未登记公用器材</p>
              </div>
              <div v-else class="divide-y divide-line">
                <div v-for="gear in recentGear" :key="gear.id" class="flex items-center justify-between gap-3 px-5 py-3.5">
                  <div class="min-w-0">
                    <p class="truncate text-[13px] font-medium text-ink">{{ gear.name }}</p>
                    <p class="mt-0.5 font-mono text-[11px] text-faint">{{ gear.category }} · {{ gear.assetCode || '无编号' }}</p>
                  </div>
                  <span class="shrink-0 rounded-full border px-2.5 py-0.5 text-[11px] font-medium" :class="GEAR_STATUS_META[gear.status]?.className">
                    {{ GEAR_STATUS_META[gear.status]?.label }}
                  </span>
                </div>
              </div>
            </section>

            <!-- 面板：最新成员 -->
            <section v-else-if="panelId === 'latest_members'" class="admin-card overflow-hidden" :class="{ 'pointer-events-none select-none opacity-95': isEditing }">
              <div class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
                <div class="min-w-0">
                  <h3 class="text-[15px] font-medium text-ink">最新成员</h3>
                  <p class="mt-0.5 text-[12px] text-faint">在册台员账号快照</p>
                </div>
                <RouterLink
                  to="/admin/members"
                  class="btn-secondary !min-h-[32px] !rounded-full !px-3 !text-[12px]"
                  @click="recordQuickLinkClick('/admin/members')"
                >
                  全部成员
                  <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
                </RouterLink>
              </div>
              <div v-if="latestMembers.length === 0" class="px-5 py-12 text-center">
                <p class="text-[13px] text-faint">暂时还没有已注册成员</p>
              </div>
              <div v-else class="divide-y divide-line">
                <div v-for="member in latestMembers" :key="member.id" class="flex items-center justify-between gap-3 px-5 py-3.5">
                  <div class="flex min-w-0 items-center gap-3">
                    <AvatarBadge :member="member" :size="32" />
                    <div class="min-w-0">
                      <p class="truncate text-[13px] font-medium text-ink">{{ member.name }}</p>
                      <p class="mt-0.5 text-[11px] text-faint">{{ member.direction || '未填岗位' }} · {{ member.cohort }} 届</p>
                    </div>
                  </div>
                  <span class="shrink-0 font-mono text-[11px] text-faint">{{ member.studentId }}</span>
                </div>
              </div>
            </section>
          </div>
        </template>
      </div>

      <!-- 右侧：按最近点击频率排序的常用入口 -->
      <section class="admin-card overflow-hidden">
        <div class="border-b border-line px-5 py-4">
          <h3 class="text-[15px] font-medium text-ink">常用入口</h3>
          <p class="mt-0.5 text-[12px] text-faint">按最近点击频率自动排序</p>
        </div>
        <div class="divide-y divide-line">
          <RouterLink
            v-for="link in sortedQuickLinks"
            :key="link.to"
            :to="link.to"
            class="group flex items-center gap-3 px-5 py-3.5 transition-colors hover:bg-canvas/55"
            @click="recordQuickLinkClick(link.to)"
          >
            <span class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] bg-canvas text-ink transition-transform duration-200 group-hover:scale-105">
              <FontAwesomeIcon :icon="link.icon" class="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <span class="min-w-0 flex-1">
              <span class="block truncate text-[13px] font-medium text-ink">
                {{ link.label }}
              </span>
              <span class="mt-0.5 block truncate text-[11px] text-faint">{{ link.description }}</span>
            </span>
            <FontAwesomeIcon
              icon="chevron-right"
              class="h-2.5 w-2.5 shrink-0 text-faint transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-ink"
              aria-hidden="true"
            />
          </RouterLink>
        </div>
      </section>
    </div>

    <!-- 底部悬浮磨砂小组件库托盘（固定高度、无侧栏、栏内滑动） -->
    <Transition name="widget-tray">
      <aside
        v-if="isEditing"
        class="fixed inset-x-2.5 bottom-2.5 z-40 mx-auto max-w-5xl overflow-hidden rounded-[22px] border border-line/80 bg-surface/95 shadow-[0_24px_60px_rgba(0,0,0,0.18)] backdrop-blur-2xl dark:border-white/15 dark:bg-[#1a1a1d]/95 sm:inset-x-6 sm:bottom-5"
        style="padding-bottom: env(safe-area-inset-bottom);"
      >
        <div class="flex h-[320px] flex-col sm:h-[360px]">
          <!-- 顶部精简栏：标题 + 搜索 + 完成 -->
          <div class="flex shrink-0 items-center justify-between gap-2.5 border-b border-line/70 px-3.5 py-2.5 sm:px-5 sm:py-3">
            <div class="flex min-w-0 flex-1 items-center gap-2.5 sm:gap-3">
              <span class="hidden shrink-0 items-center gap-1.5 text-[13px] font-medium text-ink sm:inline-flex">
                <FontAwesomeIcon icon="th-large" class="h-3.5 w-3.5 text-faint" />
                小组件库
              </span>
              <div class="relative min-w-0 flex-1 sm:max-w-[240px]">
                <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                <input
                  v-model="galleryQuery"
                  type="search"
                  placeholder="搜索小组件"
                  class="w-full rounded-full border border-line bg-canvas/80 py-1.5 pl-8 pr-3 text-[12px] text-ink outline-none transition-colors focus:border-ink/30"
                />
              </div>
            </div>
            <button
              type="button"
              class="btn-primary !min-h-[32px] shrink-0 !rounded-full !px-4 !text-[12px]"
              @click="exitEditMode"
            >
              完成
            </button>
          </div>

          <!-- 可滑动组件区域（支持移动端触控纵向滑动） -->
          <div
            class="widget-tray-scroll min-h-0 flex-1 touch-pan-y space-y-5 overflow-y-auto overscroll-contain px-3.5 py-3.5 pb-5 sm:px-5 sm:py-4 sm:pb-6"
            style="-webkit-overflow-scrolling: touch;"
          >
            <div v-if="filteredGalleryKpis.length > 0">
              <div class="mb-2.5 flex items-center justify-between gap-2">
                <p class="text-[11px] font-medium text-faint">快捷指标</p>
                <span class="text-[10px] text-faint">拖拽至上方 4 个槽位，或点击切换</span>
              </div>
              <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-4">
                <div
                  v-for="item in filteredGalleryKpis"
                  :key="item.id"
                  draggable="true"
                  class="group relative flex cursor-grab select-none flex-col justify-between rounded-[14px] border p-3 transition-all duration-150 hover:shadow-md active:cursor-grabbing"
                  :class="
                    layout.kpis.includes(item.id)
                      ? 'border-[#40B883]/45 bg-[#40B883]/[0.05]'
                      : 'border-line bg-surface hover:border-ink/25'
                  "
                  @dragstart="onDragStart($event, { kind: 'kpi', id: item.id, sourceSlot: null })"
                  @dragend="onDragEnd"
                >
                  <div class="flex items-start justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-1.5">
                      <FontAwesomeIcon :icon="item.icon" class="h-3 w-3 shrink-0 text-faint" />
                      <span class="truncate text-[12px] font-medium text-ink">{{ item.label }}</span>
                    </div>
                    <button
                      type="button"
                      :aria-label="layout.kpis.includes(item.id) ? `移除${item.label}` : `添加${item.label}`"
                      :title="layout.kpis.includes(item.id) ? '点击从概览移除' : '点击添加到概览'"
                      class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full transition-all hover:scale-110 active:scale-95 sm:h-5 sm:w-5"
                      :class="
                        layout.kpis.includes(item.id)
                          ? 'bg-[#40B883] text-white'
                          : 'bg-canvas text-muted hover:bg-ink hover:text-ink-inverse'
                      "
                      @click.stop="toggleWidgetQuick('kpi', item.id)"
                    >
                      <FontAwesomeIcon :icon="layout.kpis.includes(item.id) ? 'check' : 'plus'" class="h-2.5 w-2.5" />
                    </button>
                  </div>
                  <div class="mt-2.5 flex items-baseline justify-between gap-2">
                    <p class="text-[22px] font-medium tabular-nums leading-none text-ink">
                      {{ resolveKpi(item.id).value }}
                    </p>
                    <span
                      class="truncate text-[10px]"
                      :style="layout.kpis.includes(item.id) ? 'color: var(--vue-emerald);' : ''"
                      :class="layout.kpis.includes(item.id) ? 'font-medium' : 'text-faint'"
                    >
                      {{ layout.kpis.includes(item.id) ? '已添加' : '可添加' }}
                    </span>
                  </div>
                  <p class="mt-1.5 truncate text-[10px] text-faint">{{ item.description }}</p>
                </div>
              </div>
            </div>

            <div v-if="filteredGalleryPanels.length > 0">
              <div class="mb-2.5 flex items-center justify-between gap-2">
                <p class="text-[11px] font-medium text-faint">详情面板</p>
                <span class="text-[10px] text-faint">拖拽至下方 2 个槽位，或点击切换</span>
              </div>
              <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                <div
                  v-for="item in filteredGalleryPanels"
                  :key="item.id"
                  draggable="true"
                  class="group relative flex cursor-grab select-none flex-col justify-between rounded-[14px] border p-3 transition-all duration-150 hover:shadow-md active:cursor-grabbing"
                  :class="
                    layout.panels.includes(item.id)
                      ? 'border-[#40B883]/45 bg-[#40B883]/[0.05]'
                      : 'border-line bg-surface hover:border-ink/25'
                  "
                  @dragstart="onDragStart($event, { kind: 'panel', id: item.id, sourceSlot: null })"
                  @dragend="onDragEnd"
                >
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-2">
                      <span class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-[7px] bg-canvas text-ink">
                        <FontAwesomeIcon :icon="item.icon" class="h-3 w-3" />
                      </span>
                      <span class="truncate text-[12px] font-medium text-ink">{{ item.label }}</span>
                    </div>
                    <button
                      type="button"
                      :aria-label="layout.panels.includes(item.id) ? `移除${item.label}` : `添加${item.label}`"
                      :title="layout.panels.includes(item.id) ? '点击从概览移除' : '点击添加到概览'"
                      class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full transition-all hover:scale-110 active:scale-95 sm:h-5 sm:w-5"
                      :class="
                        layout.panels.includes(item.id)
                          ? 'bg-[#40B883] text-white'
                          : 'bg-canvas text-muted hover:bg-ink hover:text-ink-inverse'
                      "
                      @click.stop="toggleWidgetQuick('panel', item.id)"
                    >
                      <FontAwesomeIcon :icon="layout.panels.includes(item.id) ? 'check' : 'plus'" class="h-2.5 w-2.5" />
                    </button>
                  </div>
                  <p class="mt-2 line-clamp-1 text-[10px] text-faint">{{ item.description }}</p>
                </div>
              </div>
            </div>

            <p
              v-if="filteredGalleryKpis.length === 0 && filteredGalleryPanels.length === 0"
              class="py-8 text-center text-[12px] text-faint"
            >
              没有匹配的小组件
            </p>
          </div>
        </div>
      </aside>
    </Transition>
  </div>
</template>

<style scoped>
.widget-tray-enter-active,
.widget-tray-leave-active {
  transition:
    opacity 0.24s cubic-bezier(0.22, 1, 0.36, 1),
    transform 0.28s cubic-bezier(0.22, 1, 0.36, 1);
}
.widget-tray-enter-from,
.widget-tray-leave-to {
  opacity: 0;
  transform: translateY(20px) scale(0.985);
}
.widget-tray-scroll {
  scrollbar-width: thin;
  scrollbar-color: rgba(128, 128, 128, 0.35) transparent;
}
.widget-tray-scroll::-webkit-scrollbar {
  width: 6px;
}
.widget-tray-scroll::-webkit-scrollbar-track {
  background: transparent;
}
.widget-tray-scroll::-webkit-scrollbar-thumb {
  border-radius: 9999px;
  background-color: rgba(128, 128, 128, 0.35);
}
.widget-tray-scroll::-webkit-scrollbar-thumb:hover {
  background-color: rgba(128, 128, 128, 0.55);
}
</style>
