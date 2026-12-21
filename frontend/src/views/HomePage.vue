<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useAppStore } from '../stores/app'
import AvatarBadge from '../components/AvatarBadge.vue'
import ActivityCard from '../components/ActivityCard.vue'
import CopyStatusBadge from '../components/CopyStatusBadge.vue'
import MemberCopyStatusMenu from '../components/MemberCopyStatusMenu.vue'
import NoteCard from '../components/NoteCard.vue'
import AppModal from '../components/AppModal.vue'
import {
  COPY_STATUS_LIST,
  COPY_STATUS_META,
  CREW_KEYS,
  CREW_META,
  formatShortDate,
  getActivityCardLabel,
  getActivityParticipantCount,
  getActivityParticipantIds,
  getMemberPositions,
  isRegisteredAccount,
  relativeTime
} from '../lib/constants'
import type { Activity, CopyStatus, CrewKey, Member, StationGear } from '../types'

usePageMeta(
  '首页',
  '育明电视台 YMTV：大连育明高级中学的校园影像论坛、拍摄活动与公用器材平台。'
)

const store = useAppStore()
const toast = useToast()
const activeIndex = ref(0)
const isPlaying = ref(true)
const memberModalOpen = ref(false)
const activityModalOpen = ref(false)
const equipmentModalOpen = ref(false)
const equipmentBrandFilter = ref('全部')

// 公用器材卡片 0.3s 悬浮下拉借用菜单状态（Teleport 顶层定位 + 视口边缘自动翻转）
const gearCardRefs = ref<Record<string, HTMLElement | null>>({})
const gearPopoverRef = ref<HTMLElement | null>(null)
const openGearId = ref<string | null>(null)
const popoverPlacement = ref<'bottom' | 'top'>('bottom')
const popoverStyle = ref<Record<string, string>>({})
const borrowPurpose = ref('')
const borrowActivityId = ref('')
const borrowDueDate = ref('')
const borrowError = ref('')
const borrowBusy = ref(false)
const gearFormFocused = ref(false)
let hoverOpenTimer: number | undefined
let hoverCloseTimer: number | undefined

// 活动进程卡片 0.3s 悬浮 / 点击下拉详情与机位认领面板（Teleport 顶层定位 + 视口自动翻转）
const activityCardRefs = ref<Record<string, HTMLElement | null>>({})
const activityPopoverRef = ref<HTMLElement | null>(null)
const openActivityId = ref<string | null>(null)
const activityPopoverPlacement = ref<'bottom' | 'top'>('bottom')
const activityPopoverStyle = ref<Record<string, string>>({})
const activitySignupBusy = ref<CrewKey | ''>('')
const activityStatusBusy = ref(false)
let actHoverOpenTimer: number | undefined
let actHoverCloseTimer: number | undefined

const openActivity = computed<Activity | null>(() =>
  openActivityId.value ? store.activities.find((a) => a.id === openActivityId.value) ?? null : null
)

function setActivityCardRef(activityId: string, el: unknown) {
  activityCardRefs.value[activityId] = el instanceof HTMLElement ? el : null
}

function updateActivityPopoverPosition(activityId: string) {
  const anchor = activityCardRefs.value[activityId]
  if (!anchor) return
  const rect = anchor.getBoundingClientRect()
  const margin = 16
  const panelWidth = Math.min(Math.max(rect.width, 340), window.innerWidth - margin * 2)
  const estimatedHeight = 360
  const spaceBelow = window.innerHeight - rect.bottom - margin
  const spaceAbove = rect.top - 56

  const flipTop = spaceBelow < estimatedHeight && spaceAbove >= estimatedHeight
  activityPopoverPlacement.value = flipTop ? 'top' : 'bottom'

  const left = Math.max(margin, Math.min(rect.left, window.innerWidth - panelWidth - margin))
  if (flipTop) {
    activityPopoverStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(window.innerHeight - rect.top)}px`,
      width: `${Math.round(panelWidth)}px`
    }
  } else {
    const clampedTop = Math.max(56, Math.min(rect.bottom, window.innerHeight - estimatedHeight - margin))
    activityPopoverStyle.value = {
      left: `${Math.round(left)}px`,
      top: `${Math.round(clampedTop)}px`,
      width: `${Math.round(panelWidth)}px`
    }
  }
}

function openActivityDropdown(activity: Activity) {
  closeGearDropdown()
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  openActivityId.value = activity.id
  updateActivityPopoverPosition(activity.id)
}

function closeActivityDropdown() {
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  openActivityId.value = null
}

function cancelActivityClose() {
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
}

function isDesktopHoverPointer() {
  return (
    typeof window !== 'undefined' &&
    window.innerWidth >= 768 &&
    window.matchMedia('(hover: hover) and (pointer: fine)').matches
  )
}

function onActivityMouseEnter(activity: Activity) {
  if (!isDesktopHoverPointer()) return
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  if (openActivityId.value === activity.id) {
    updateActivityPopoverPosition(activity.id)
    return
  }
  actHoverOpenTimer = window.setTimeout(() => {
    openActivityDropdown(activity)
  }, 300)
}

const openMemberCopyMenuCount = ref(0)

function onMemberCopyMenuOpenChange(isOpen: boolean) {
  openMemberCopyMenuCount.value = Math.max(0, openMemberCopyMenuCount.value + (isOpen ? 1 : -1))
  if (isOpen) cancelActivityClose()
}

function onActivityMouseLeave(activityId: string) {
  if (!isDesktopHoverPointer()) return
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  if (openActivityId.value !== activityId) return
  if (activitySignupBusy.value || activityStatusBusy.value || openMemberCopyMenuCount.value > 0) return
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  actHoverCloseTimer = window.setTimeout(() => {
    if (
      openActivityId.value === activityId &&
      !activitySignupBusy.value &&
      !activityStatusBusy.value &&
      openMemberCopyMenuCount.value === 0
    ) {
      closeActivityDropdown()
    }
  }, 240)
}

function toggleActivityDropdown(activity: Activity) {
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  if (openActivityId.value === activity.id) {
    closeActivityDropdown()
  } else {
    openActivityDropdown(activity)
  }
}

function canEditActivityCopyStatus(activity: Activity) {
  if (!store.currentUser) return false
  if (store.hasPermission('activity.manage_all')) return true
  if (!store.hasPermission('activity.copy_own')) return false
  const uid = store.currentUser.id
  return activity.createdBy === uid || getActivityParticipantIds(activity).includes(uid)
}

async function quickToggleActivitySignup(activity: Activity, role: CrewKey) {
  if (!store.currentUser || activitySignupBusy.value) return
  activitySignupBusy.value = role
  try {
    const res = await store.toggleActivitySignup(activity.id, role)
    toast.success(res.signedUp ? `已认领「${activity.name}」${CREW_META[role].label}机位` : `已取消认领${CREW_META[role].label}机位`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '操作失败')
  } finally {
    activitySignupBusy.value = ''
  }
}

const memberCopyStatusBusy = ref<string>('')

function getMemberCopyStatus(activity: Activity, memberId: string, role?: CrewKey): CopyStatus {
  const status = role
    ? activity.crewCopyStatuses?.[`${role}:${memberId}`] ?? activity.memberCopyStatuses?.[memberId]
    : activity.memberCopyStatuses?.[memberId]
  if (status === 'copying' || status === 'done' || status === 'pending') return status
  return 'pending'
}

function canEditMemberCopyStatus(memberId: string) {
  return Boolean(store.currentUser && store.currentUser.id === memberId)
}

async function quickSelectMemberCopyStatus(
  activity: Activity,
  memberId: string,
  next: CopyStatus,
  role?: CrewKey
) {
  const busyKey = `${activity.id}:${role ?? 'member'}:${memberId}`
  if (memberCopyStatusBusy.value === busyKey) return
  if (!canEditMemberCopyStatus(memberId)) return
  if (getMemberCopyStatus(activity, memberId, role) === next) return
  memberCopyStatusBusy.value = busyKey
  try {
    await store.updateActivityMemberCopyStatus(activity.id, memberId, next, role)
    const roleLabel = role ? `${CREW_META[role].label}机位` : '我的'
    toast.success(`${roleLabel}拷卡状态已更新为「${COPY_STATUS_META[next].label}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '拷卡状态更新失败')
  } finally {
    memberCopyStatusBusy.value = ''
  }
}

async function quickUpdateActivityStatus(activity: Activity, status: CopyStatus) {
  if (activityStatusBusy.value || activity.copyStatus === status) return
  activityStatusBusy.value = true
  try {
    await store.updateActivity(activity.id, { copyStatus: status })
    toast.success(`拷卡进度已更新为「${COPY_STATUS_META[status].label}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '状态更新失败')
  } finally {
    activityStatusBusy.value = false
  }
}

const openGear = computed<StationGear | null>(() =>
  openGearId.value ? store.stationGear.find((g) => g.id === openGearId.value) ?? null : null
)

function setGearCardRef(gearId: string, el: unknown) {
  gearCardRefs.value[gearId] = el instanceof HTMLElement ? el : null
}

function getDefaultDueDate() {
  const next = new Date(Date.now() + 3 * 86400000)
  return `${next.getFullYear()}-${String(next.getMonth() + 1).padStart(2, '0')}-${String(next.getDate()).padStart(2, '0')}`
}

function getActiveLoan(gearId: string) {
  return store.gearLoans.find((loan) => loan.gearId === gearId && loan.status === 'borrowed')
}

function updateGearPopoverPosition(gearId: string) {
  const anchor = gearCardRefs.value[gearId]
  if (!anchor) return
  const rect = anchor.getBoundingClientRect()
  const margin = 16
  const panelWidth = Math.min(360, window.innerWidth - margin * 2)
  const estimatedHeight = 396
  const spaceBelow = window.innerHeight - rect.bottom - margin
  const spaceAbove = rect.top - 56 // 避开顶部 48px 导航栏

  const flipTop = spaceBelow < estimatedHeight && spaceAbove >= estimatedHeight
  popoverPlacement.value = flipTop ? 'top' : 'bottom'

  const idx = store.stationGear.slice(0, 4).findIndex((g) => g.id === gearId)
  let left = idx % 2 === 1 ? rect.right - panelWidth : rect.left
  left = Math.max(margin, Math.min(left, window.innerWidth - panelWidth - margin))

  if (flipTop) {
    popoverStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(window.innerHeight - rect.top)}px`,
      width: `${Math.round(panelWidth)}px`
    }
  } else {
    const clampedTop = Math.max(56, Math.min(rect.bottom, window.innerHeight - estimatedHeight - margin))
    popoverStyle.value = {
      left: `${Math.round(left)}px`,
      top: `${Math.round(clampedTop)}px`,
      width: `${Math.round(panelWidth)}px`
    }
  }
}

function openGearDropdown(gear: StationGear) {
  closeActivityDropdown()
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (openGearId.value !== gear.id) {
    openGearId.value = gear.id
    borrowPurpose.value = ''
    borrowActivityId.value = ''
    borrowDueDate.value = getDefaultDueDate()
    borrowError.value = ''
    gearFormFocused.value = false
  }
  updateGearPopoverPosition(gear.id)
}

function closeGearDropdown() {
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  openGearId.value = null
  borrowError.value = ''
  gearFormFocused.value = false
}

function cancelGearClose() {
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
}

function onGearMouseEnter(gear: StationGear) {
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (openGearId.value === gear.id) {
    updateGearPopoverPosition(gear.id)
    return
  }
  hoverOpenTimer = window.setTimeout(() => {
    openGearDropdown(gear)
  }, 300)
}

function onGearMouseLeave(gearId: string) {
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (openGearId.value !== gearId) return
  if (gearFormFocused.value || borrowPurpose.value.trim() || borrowBusy.value) return
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  hoverCloseTimer = window.setTimeout(() => {
    if (openGearId.value === gearId && !gearFormFocused.value && !borrowPurpose.value.trim() && !borrowBusy.value) {
      closeGearDropdown()
    }
  }, 240)
}

function toggleGearDropdown(gear: StationGear) {
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  if (openGearId.value === gear.id) {
    closeGearDropdown()
  } else {
    openGearDropdown(gear)
  }
}

function onGearPanelFocusOut(event: FocusEvent) {
  const currentTarget = event.currentTarget as HTMLElement | null
  const related = event.relatedTarget as Node | null
  if (currentTarget && related && currentTarget.contains(related)) return
  gearFormFocused.value = false
}

async function submitQuickBorrow(gear: StationGear) {
  if (!borrowPurpose.value.trim()) {
    borrowError.value = '请填写借用用途或拍摄任务说明。'
    return
  }
  if (!borrowDueDate.value) {
    borrowError.value = '请选择预计归还日期。'
    return
  }
  borrowBusy.value = true
  borrowError.value = ''
  try {
    await store.createGearLoan({
      gearId: gear.id,
      activityId: borrowActivityId.value || null,
      purpose: borrowPurpose.value.trim(),
      dueDate: borrowDueDate.value
    })
    toast.success(`已登记借出「${gear.name}」`)
    closeGearDropdown()
  } catch (caught) {
    borrowError.value = caught instanceof Error ? caught.message : '借用登记失败，请稍后重试。'
  } finally {
    borrowBusy.value = false
  }
}

async function submitQuickReturn(loanId: string, gearName: string) {
  borrowBusy.value = true
  borrowError.value = ''
  try {
    await store.returnGearLoan(loanId)
    toast.success(`已归还入库「${gearName}」`)
    closeGearDropdown()
  } catch (caught) {
    borrowError.value = caught instanceof Error ? caught.message : '归还登记失败，请稍后重试。'
  } finally {
    borrowBusy.value = false
  }
}

function onDocPointerDown(event: MouseEvent) {
  const target = event.target as Node
  if (openGearId.value) {
    const insidePopover = gearPopoverRef.value?.contains(target)
    const insideCard = gearCardRefs.value[openGearId.value]?.contains(target)
    if (!insidePopover && !insideCard) closeGearDropdown()
  }
  if (openActivityId.value) {
    const insidePopover = activityPopoverRef.value?.contains(target)
    const insideCard = activityCardRefs.value[openActivityId.value]?.contains(target)
    const insideMemberMenu = target instanceof Element && Boolean(target.closest('[data-member-copy-menu]'))
    if (!insidePopover && !insideCard && !insideMemberMenu) closeActivityDropdown()
  }
}

function onWindowKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    if (openGearId.value) closeGearDropdown()
    if (openActivityId.value) closeActivityDropdown()
  }
}

function onViewportChange() {
  if (openGearId.value) {
    const anchor = gearCardRefs.value[openGearId.value]
    if (anchor) {
      const rect = anchor.getBoundingClientRect()
      if (rect.bottom < 48 || rect.top > window.innerHeight) closeGearDropdown()
      else updateGearPopoverPosition(openGearId.value)
    }
  }
  if (openActivityId.value && openMemberCopyMenuCount.value === 0) {
    const anchor = activityCardRefs.value[openActivityId.value]
    if (anchor) {
      const rect = anchor.getBoundingClientRect()
      if (rect.bottom < 48 || rect.top > window.innerHeight) closeActivityDropdown()
      else updateActivityPopoverPosition(openActivityId.value)
    }
  }
}
let timer: number | undefined
let touchStartX = 0
let touchStartY = 0

function onHeroTouchStart(event: TouchEvent) {
  const touch = event.touches[0]
  if (!touch) return
  touchStartX = touch.clientX
  touchStartY = touch.clientY
}

function onHeroTouchEnd(event: TouchEvent) {
  const touch = event.changedTouches[0]
  if (!touch || slides.value.length <= 1) return
  const dx = touch.clientX - touchStartX
  const dy = touch.clientY - touchStartY
  if (Math.abs(dx) >= 42 && Math.abs(dx) > Math.abs(dy)) {
    stepSlide(dx < 0 ? 1 : -1)
  }
}

const slides = computed(() =>
  [...store.carousel].filter((slide) => slide.online).sort((a, b) => a.order - b.order)
)
const latestNotes = computed(() =>
  [...store.notes]
    .sort((a, b) => new Date(b.publishedAt).getTime() - new Date(a.publishedAt).getTime())
    .slice(0, 6)
)
const allActivities = computed(() =>
  [...store.activities].sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
)
const latestActivities = computed(() => allActivities.value.slice(0, 3))
const pendingCount = computed(
  () => store.activities.filter((activity) => activity.copyStatus === 'pending').length
)
const availableGear = computed(() =>
  store.stationGear.filter((gear) => gear.status === 'available')
)
const equipmentCount = computed(() =>
  store.equipmentBrands.reduce(
    (total, brand) =>
      total +
      brand.categories.reduce((categoryTotal, category) => categoryTotal + category.models.length, 0),
    0
  )
)
const registeredMembers = computed(() =>
  store.members
    .filter((member) => isRegisteredAccount(member))
    .sort((a, b) => {
      if (a.id === store.currentUser?.id) return -1
      if (b.id === store.currentUser?.id) return 1
      return a.cohort - b.cohort || a.name.localeCompare(b.name, 'zh-CN')
    })
)
const memberGroups = computed(() => {
  const groups = new Map<number, Member[]>()
  registeredMembers.value.forEach((member) => {
    const list = groups.get(member.cohort) ?? []
    list.push(member)
    groups.set(member.cohort, list)
  })
  return Array.from(groups.entries())
})
const registeredDevices = computed(() => {
  const devices: Array<{
    id: string
    member: Member
    brand: string
    category: string
    model: string
  }> = []
  store.members
    .filter((member) => isRegisteredAccount(member))
    .forEach((member) => {
      member.equipmentModelIds.forEach((modelId) => {
        store.equipmentBrands.forEach((brand) => {
          brand.categories.forEach((category) => {
            const model = category.models.find((item) => item.id === modelId)
            if (model) {
              devices.push({
                id: `${member.id}-${model.id}`,
                member,
                brand: brand.name,
                category: category.name,
                model: model.name
              })
            }
          })
        })
      })
    })
  return devices.sort(
    (a, b) =>
      a.brand.localeCompare(b.brand, 'zh-CN') ||
      a.model.localeCompare(b.model, 'zh-CN') ||
      a.member.name.localeCompare(b.member.name, 'zh-CN')
  )
})
const registeredBrands = computed(() =>
  store.equipmentBrands
    .map((brand) => brand.name)
    .filter((brandName) => registeredDevices.value.some((device) => device.brand === brandName))
)
const filteredDevices = computed(() =>
  equipmentBrandFilter.value === '全部'
    ? registeredDevices.value
    : registeredDevices.value.filter((device) => device.brand === equipmentBrandFilter.value)
)
const memberCount = computed(() => registeredMembers.value.length)
const brandCount = computed(() => store.equipmentBrands.length)

function getMember(id: string) {
  return store.members.find((m) => m.id === id)
}

function stepSlide(delta: number) {
  if (slides.value.length <= 1) return
  activeIndex.value = (activeIndex.value + delta + slides.value.length) % slides.value.length
  if (isPlaying.value) startTimer()
}

function togglePlayback() {
  isPlaying.value = !isPlaying.value
  if (isPlaying.value) startTimer()
  else if (timer) window.clearInterval(timer)
}

function startTimer() {
  if (timer) window.clearInterval(timer)
  if (slides.value.length > 1 && isPlaying.value) {
    timer = window.setInterval(() => {
      activeIndex.value = (activeIndex.value + 1) % slides.value.length
    }, 5500)
  }
}

function openEquipment() {
  equipmentBrandFilter.value = '全部'
  equipmentModalOpen.value = true
}

onMounted(() => {
  startTimer()
  document.addEventListener('mousedown', onDocPointerDown)
  window.addEventListener('keydown', onWindowKeyDown)
  window.addEventListener('scroll', onViewportChange, { passive: true })
  window.addEventListener('resize', onViewportChange, { passive: true })
})
onBeforeUnmount(() => {
  if (timer) window.clearInterval(timer)
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  if (actHoverOpenTimer) window.clearTimeout(actHoverOpenTimer)
  if (actHoverCloseTimer) window.clearTimeout(actHoverCloseTimer)
  document.removeEventListener('mousedown', onDocPointerDown)
  window.removeEventListener('keydown', onWindowKeyDown)
  window.removeEventListener('scroll', onViewportChange)
  window.removeEventListener('resize', onViewportChange)
})
watch(
  () => slides.value.length,
  () => {
    if (activeIndex.value > slides.value.length - 1) activeIndex.value = 0
    startTimer()
  }
)
</script>

<template>
  <div class="bg-page-base">
    <!-- Apple 顶部公告细条 -->
    <div class="bg-canvas py-2.5 text-center text-[12px] text-ink/85">
      <div class="page-shell">
        大连育明高级中学 · 育明电视台 YMTV 校园影像与台员社区。
        <RouterLink :to="store.currentUser ? '/share/new' : '/register'" class="apple-link ml-1">
          {{ store.currentUser ? '立即发帖分享' : '注册加入台员' }}
          <FontAwesomeIcon icon="chevron-right" class="h-2 w-2" aria-hidden="true" />
        </RouterLink>
      </div>
    </div>

    <!-- Section 1: Apple 全宽深色主视觉展映轮播（外框严格匹配原图 40:19 比例，零裁切且无多余黑边） -->
    <section
      class="group relative aspect-[40/19] max-h-[720px] w-full overflow-hidden bg-black"
      @touchstart.passive="onHeroTouchStart"
      @touchend.passive="onHeroTouchEnd"
    >
      <div
        v-if="slides.length > 0"
        class="flex h-full transition-transform duration-700 ease-apple"
        :style="{ transform: `translateX(-${activeIndex * 100}%)` }"
      >
        <div
          v-for="(slide, index) in slides"
          :key="slide.id"
          class="relative h-full min-w-full overflow-hidden bg-black"
          :aria-hidden="index !== activeIndex"
        >
          <img
            :src="slide.image"
            :alt="slide.title"
            :loading="index === 0 ? 'eager' : 'lazy'"
            decoding="async"
            class="h-full w-full object-contain"
          />
          <div class="pointer-events-none absolute inset-0 bg-black/35 sm:bg-black/40" />

          <div class="absolute inset-0 flex flex-col items-center justify-start px-4 pb-10 pt-2.5 text-center sm:px-6 sm:pb-14 sm:pt-6 lg:pb-16 lg:pt-12">
            <div class="max-w-3xl">
              <h1 class="text-[17px] font-semibold leading-[1.15] tracking-[-0.02em] text-white sm:text-[32px] md:text-[38px] lg:text-[48px]">
                {{ slide.title }}
              </h1>
              <p
                v-if="slide.summary"
                class="mx-auto mt-0.5 line-clamp-1 max-w-xl text-[11px] font-normal leading-snug text-white/85 sm:mt-2 sm:line-clamp-2 sm:text-[15px] lg:mt-3 lg:text-[19px]"
              >
                {{ slide.summary }}
              </p>
            </div>
          </div>
        </div>
      </div>

      <!-- 轮播控制栏 -->
      <template v-if="slides.length > 1">
        <button
          type="button"
          aria-label="上一张"
          class="glass-control icon-slot-40 absolute left-4 top-1/2 hidden -translate-y-1/2 rounded-full text-white opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100 sm:left-6 sm:inline-flex"
          @click="stepSlide(-1)"
        >
          <FontAwesomeIcon icon="chevron-left" class="h-4 w-4" />
        </button>
        <button
          type="button"
          aria-label="下一张"
          class="glass-control icon-slot-40 absolute right-4 top-1/2 hidden -translate-y-1/2 rounded-full text-white opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100 sm:right-6 sm:inline-flex"
          @click="stepSlide(1)"
        >
          <FontAwesomeIcon icon="chevron-right" class="h-4 w-4" />
        </button>

        <div class="absolute bottom-1.5 left-1/2 z-10 flex -translate-x-1/2 items-center gap-1.5 sm:bottom-3 sm:gap-2 lg:bottom-5">
          <div class="glass-control flex items-center rounded-full px-1.5 py-0.5 sm:px-2 sm:py-1" role="tablist" aria-label="轮播切换">
            <button
              v-for="(slide, index) in slides"
              :key="slide.id"
              type="button"
              role="tab"
              :aria-selected="activeIndex === index"
              :aria-label="`切换到第 ${index + 1} 张`"
              class="inline-flex h-5 min-w-[18px] items-center justify-center px-0.5 sm:h-8 sm:min-w-[24px] sm:px-1"
              @click="activeIndex = index"
            >
              <span
                class="block h-1.5 rounded-full transition-all duration-300 sm:h-2"
                :class="activeIndex === index ? 'w-4 bg-white sm:w-6' : 'w-1.5 bg-white/55 hover:bg-white/85 sm:w-2'"
              />
            </button>
          </div>
          <button
            type="button"
            :aria-label="isPlaying ? '暂停自动轮播' : '继续自动轮播'"
            class="glass-control inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-white transition-colors sm:h-10 sm:w-10"
            @click="togglePlayback"
          >
            <FontAwesomeIcon :icon="isPlaying ? 'pause' : 'play'" class="h-2.5 w-2.5 sm:h-3 sm:w-3" />
          </button>
        </div>
      </template>
    </section>

    <!-- Section 2: 全宽浅灰品牌宣言 + 交互指标 -->
    <section v-reveal class="mt-3 bg-canvas py-8 text-center md:mt-4 md:py-16">
      <div class="page-shell">
        <h2 class="text-[24px] font-semibold tracking-[-0.03em] text-ink sm:text-[32px] md:text-[44px]">
          育明电视台
        </h2>
        <p class="mx-auto mt-1.5 max-w-xl text-[14px] leading-relaxed text-faint sm:mt-2 sm:text-[18px] md:text-[20px]">
          用镜头记录校园，留存一起成长的青春时刻。
        </p>

        <div class="mx-auto mt-5 grid max-w-3xl grid-cols-3 gap-2 sm:mt-8 sm:gap-6">
          <button
            type="button"
            class="group flex min-h-[108px] flex-col items-center justify-center rounded-[var(--radius-lg)] border border-line/70 bg-surface px-2 py-3 text-center transition-colors duration-200 hover:border-ink/30 md:min-h-0 md:p-6"
            @click="memberModalOpen = true"
          >
            <p class="text-[24px] font-semibold leading-none tabular-nums tracking-[-0.03em] text-ink sm:text-[32px] md:text-[40px]">{{ memberCount }}</p>
            <p class="mt-1.5 whitespace-nowrap text-[12px] font-medium text-ink md:mt-2 md:text-[15px]">在册台员</p>
            <span class="apple-link mt-1.5 whitespace-nowrap text-[11px] md:mt-2 md:text-[13px]">
              查看名单
              <FontAwesomeIcon icon="chevron-right" class="h-2 w-2 md:h-2.5 md:w-2.5" />
            </span>
          </button>

          <button
            type="button"
            class="group flex min-h-[108px] flex-col items-center justify-center rounded-[var(--radius-lg)] border border-line/70 bg-surface px-2 py-3 text-center transition-colors duration-200 hover:border-ink/30 md:min-h-0 md:p-6"
            @click="activityModalOpen = true"
          >
            <p class="text-[24px] font-semibold leading-none tabular-nums tracking-[-0.03em] text-ink sm:text-[32px] md:text-[40px]">{{ store.activities.length }}</p>
            <p class="mt-1.5 whitespace-nowrap text-[12px] font-medium text-ink md:mt-2 md:text-[15px]">拍摄活动</p>
            <span class="apple-link mt-1.5 whitespace-nowrap text-[11px] md:mt-2 md:text-[13px]">
              {{ pendingCount > 0 ? `${pendingCount} 场待拷卡` : '查看全部' }}
              <FontAwesomeIcon icon="chevron-right" class="h-2 w-2 md:h-2.5 md:w-2.5" />
            </span>
          </button>

          <button
            type="button"
            class="group flex min-h-[108px] flex-col items-center justify-center rounded-[var(--radius-lg)] border border-line/70 bg-surface px-2 py-3 text-center transition-colors duration-200 hover:border-ink/30 md:min-h-0 md:p-6"
            @click="openEquipment"
          >
            <p class="text-[24px] font-semibold leading-none tabular-nums tracking-[-0.03em] text-ink sm:text-[32px] md:text-[40px]">{{ equipmentCount }}</p>
            <p class="mt-1.5 whitespace-nowrap text-[12px] font-medium text-ink md:mt-2 md:text-[15px]">收录器材型号</p>
            <span class="apple-link mt-1.5 whitespace-nowrap text-[11px] md:mt-2 md:text-[13px]">
              查看台员设备
              <FontAwesomeIcon icon="chevron-right" class="h-2 w-2 md:h-2.5 md:w-2.5" />
            </span>
          </button>
        </div>
      </div>
    </section>

    <!-- Section 3: 2×2 实景虚化连续曲率圆角网格（手机端比例贴合主视觉横幅，桌面端保持双列大方块） -->
    <section class="bg-page-base mt-3 grid gap-3 px-3 pb-3 md:mt-4 md:grid-cols-2 md:gap-4 md:px-4 md:pb-4">
      <!-- Tile 1: 交流论坛（校园操场与教学楼） -->
      <div v-reveal v-squircle="24" class="relative flex min-h-[192px] flex-col justify-between overflow-hidden bg-black px-4 py-5 text-center text-white md:min-h-[448px] md:px-8 md:py-12">
        <img
          src="/api/site-resource/images/tiles/tile-forum.webp"
          alt=""
          aria-hidden="true"
          loading="lazy"
          class="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover blur-[8px]"
        />
        <div class="pointer-events-none absolute inset-0 bg-black/55" aria-hidden="true" />

        <div class="relative z-10">
          <h2 class="text-[22px] font-semibold leading-tight tracking-[-0.025em] text-white md:text-[36px]">交流论坛</h2>
          <p class="mt-1 text-[13px] text-white/85 md:mt-2 md:text-[16px]">成片展映、脚本文案、剪辑调色与自由讨论。</p>
          <div class="mt-3 flex items-center justify-center gap-2.5 text-[12px] md:mt-6 md:gap-3 md:text-[14px]">
            <RouterLink to="/share" class="btn-primary !min-h-[32px] px-3.5 text-[12px] md:!min-h-[40px] md:px-4 md:text-[14px]">进入论坛</RouterLink>
            <RouterLink to="/share/new?mode=text" class="inline-flex h-8 items-center gap-1 rounded-full border border-white/60 bg-black/35 px-3.5 font-medium text-white transition-colors hover:bg-white hover:text-[#1D1D1F] md:h-10 md:px-4">
              发纯文字帖
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
            </RouterLink>
          </div>
        </div>

        <div class="relative z-10 mx-auto mt-4 w-full max-w-md space-y-1.5 text-left md:mt-8 md:space-y-2">
          <template v-if="store.currentUser">
            <RouterLink
              v-for="note in latestNotes.slice(0, 3)"
              :key="note.id"
              v-squircle="14"
              :to="`/share/${note.id}`"
              class="flex items-center justify-between gap-3 bg-surface px-3.5 py-2 text-ink transition-colors hover:bg-canvas md:px-4 md:py-3"
            >
              <div class="min-w-0">
                <p class="truncate text-[13px] font-semibold text-ink md:text-[14px]">{{ note.title }}</p>
                <p class="mt-0.5 text-[11px] text-faint md:mt-1 md:text-[12px]">
                  {{ note.board }} · {{ getMember(note.authorId)?.name ?? '台员' }} · {{ relativeTime(note.lastReplyAt || note.publishedAt) }}
                </p>
              </div>
              <span class="shrink-0 text-[11px] tabular-nums text-faint md:text-[12px]">{{ note.commentCount }} 评</span>
            </RouterLink>
            <p v-if="latestNotes.length === 0" v-squircle="14" class="bg-surface py-3 text-center text-[12px] text-faint md:py-6 md:text-[13px]">
              论坛虚位以待，点击上方发布第一篇主题。
            </p>
          </template>
          <div v-else v-squircle="14" class="flex items-center justify-between gap-3 bg-surface px-4 py-3 text-ink md:py-4">
            <div class="min-w-0">
              <p class="text-[13px] font-semibold text-ink md:text-[14px]">仅台内成员登录后可查看论坛</p>
              <p class="mt-0.5 text-[11px] text-faint md:text-[12px]">请使用学籍号登录以浏览主题与讨论</p>
            </div>
            <RouterLink to="/login?redirect=/share" class="btn-primary !min-h-[32px] shrink-0 px-3.5 text-[12px]">
              去登录
            </RouterLink>
          </div>
        </div>
      </div>

      <!-- Tile 2: 活动进程（609 录播室） -->
      <div v-reveal="80" v-squircle="24" class="relative flex min-h-[192px] flex-col justify-between overflow-hidden bg-black px-4 py-5 text-center text-white md:min-h-[448px] md:px-8 md:py-12">
        <img
          src="/api/site-resource/images/tiles/tile-activities.webp"
          alt=""
          aria-hidden="true"
          loading="lazy"
          class="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover blur-[8px]"
        />
        <div class="pointer-events-none absolute inset-0 bg-black/50" aria-hidden="true" />

        <div class="relative z-10">
          <h2 class="text-[22px] font-semibold leading-tight tracking-[-0.025em] text-white md:text-[36px]">活动进程</h2>
          <p class="mt-1 text-[13px] text-white/85 md:mt-2 md:text-[16px]">拍摄机位分工、自主认领与储存卡归档。</p>
          <div class="mt-3 flex items-center justify-center gap-2.5 text-[12px] md:mt-6 md:gap-3 md:text-[14px]">
            <RouterLink to="/activities" class="inline-flex h-8 items-center gap-1 rounded-full border border-white/60 bg-black/35 px-3.5 font-medium text-white transition-colors hover:bg-white hover:text-[#1D1D1F] md:h-10 md:px-4">
              查看全部活动
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
            </RouterLink>
          </div>
        </div>

        <div class="relative z-10 mx-auto mt-4 w-full max-w-md space-y-1.5 text-left md:mt-8 md:space-y-2">
          <button
            v-for="activity in latestActivities"
            :key="activity.id"
            :ref="(el) => setActivityCardRef(activity.id, el)"
            v-squircle="14"
            type="button"
            class="flex w-full items-center justify-between gap-3 bg-surface px-3.5 py-2 text-left transition-colors md:px-4 md:py-3"
            :class="
              openActivityId === activity.id
                ? 'ring-2 ring-inset ring-pujiang'
                : 'hover:bg-canvas'
            "
            :aria-expanded="openActivityId === activity.id"
            aria-haspopup="dialog"
            @mouseenter="onActivityMouseEnter(activity)"
            @mouseleave="onActivityMouseLeave(activity.id)"
            @click="toggleActivityDropdown(activity)"
          >
            <div class="min-w-0">
              <p class="truncate text-[13px] font-semibold text-ink md:text-[14px]">{{ activity.name }}</p>
              <p class="mt-0.5 text-[11px] tabular-nums text-faint md:mt-1 md:text-[12px]">
                {{ formatShortDate(activity.date) }} · {{ activity.location || '地点待补充' }} · {{ getActivityParticipantCount(activity) }} 人
              </p>
            </div>
            <div class="flex shrink-0 items-center gap-2">
              <CopyStatusBadge :status="activity.copyStatus" compact />
              <span
                class="icon-slot-16 text-faint transition-transform duration-200"
                :class="openActivityId === activity.id ? 'rotate-180 text-apple-link' : ''"
              >
                <FontAwesomeIcon icon="chevron-down" class="h-2.5 w-2.5" aria-hidden="true" />
              </span>
            </div>
          </button>
          <p v-if="latestActivities.length === 0" v-squircle="14" class="bg-surface py-3 text-center text-[12px] text-faint md:py-6 md:text-[13px]">
            暂无拍摄活动，点击上方前往活动进程创建。
          </p>
        </div>
      </div>

      <!-- 顶层 Teleport 活动进程下拉面板（展示机位分工、一键认领、拷卡进度切换与详情直达） -->
      <Teleport to="body">
        <Transition name="modal">
          <div
            v-if="openActivity"
            ref="activityPopoverRef"
            class="modal-panel fixed z-[90]"
            :class="activityPopoverPlacement === 'top' ? 'pb-2' : 'pt-2'"
            :style="activityPopoverStyle"
            @mouseenter="cancelActivityClose"
            @mouseleave="onActivityMouseLeave(openActivity.id)"
          >
            <div
              role="dialog"
              :aria-label="`活动详情：${openActivity.name}`"
              class="rounded-[var(--radius-xl)] border border-line bg-surface p-4 text-left text-ink shadow-lift sm:p-5"
            >
              <div class="mb-3 flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <div class="flex flex-wrap items-center gap-2">
                    <h3 class="truncate text-[17px] font-semibold leading-snug tracking-[-0.02em] text-ink">
                      {{ openActivity.name }}
                    </h3>
                    <CopyStatusBadge :status="openActivity.copyStatus" compact />
                  </div>
                  <p class="mt-1 text-[12px] tabular-nums text-faint">
                    {{ formatShortDate(openActivity.date) }} · {{ openActivity.location || '地点待补充' }} · {{ getActivityParticipantCount(openActivity) }} 人参与 · {{ getActivityCardLabel(openActivity.historyCardCount, openActivity.storageCardIds.length) }} 张卡
                  </p>
                </div>
                <button
                  type="button"
                  aria-label="关闭活动下拉框"
                  class="icon-slot-32 rounded-full bg-canvas text-faint transition-colors hover:bg-mist hover:text-ink"
                  @click="closeActivityDropdown"
                >
                  <FontAwesomeIcon icon="times" class="h-3.5 w-3.5" />
                </button>
              </div>

              <!-- 机位分工与一键认领 -->
              <div class="space-y-2">
                <div
                  v-for="roleKey in CREW_KEYS"
                  :key="roleKey"
                  class="flex items-start justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas px-3 py-2.5"
                >
                  <div class="min-w-0 flex-1">
                    <p class="text-[12px] font-semibold text-ink">
                      {{ CREW_META[roleKey].label }}
                      <span class="ml-1 font-normal tabular-nums text-faint">({{ openActivity.crew[roleKey].length }})</span>
                    </p>
                    <div
                      v-if="openActivity.crew[roleKey].length > 0"
                      class="mt-1.5 flex flex-wrap items-center gap-1.5"
                    >
                      <span
                        v-for="memberId in openActivity.crew[roleKey]"
                        :key="memberId"
                        class="inline-flex items-center gap-1.5 rounded-full bg-surface py-0.5 pl-2 pr-1 text-[12px] text-ink ring-1 ring-inset ring-line/80"
                      >
                        <span class="truncate">{{ getMember(memberId)?.name ?? '台员' }}</span>
                        <MemberCopyStatusMenu
                          :status="getMemberCopyStatus(openActivity, memberId, roleKey)"
                          :editable="canEditMemberCopyStatus(memberId)"
                          :disabled="memberCopyStatusBusy === `${openActivity.id}:${roleKey}:${memberId}`"
                          size="xs"
                          @select="(next) => openActivity && quickSelectMemberCopyStatus(openActivity, memberId, next, roleKey)"
                          @open-change="onMemberCopyMenuOpenChange"
                        />
                      </span>
                    </div>
                    <p v-else class="mt-0.5 text-[12px] text-muted">暂未分配成员</p>
                  </div>
                  <button
                    v-if="store.currentUser"
                    type="button"
                    class="mt-0.5 h-7 shrink-0 rounded-full px-3 text-[11px] font-medium transition-colors disabled:opacity-50"
                    :class="
                      openActivity.crew[roleKey].includes(store.currentUser.id)
                        ? 'bg-pujiang text-white hover:bg-pujiang-light'
                        : 'border border-line bg-surface text-ink hover:border-pujiang hover:text-apple-link'
                    "
                    :disabled="activitySignupBusy === roleKey"
                    @click="quickToggleActivitySignup(openActivity, roleKey)"
                  >
                    {{ openActivity.crew[roleKey].includes(store.currentUser.id) ? '已认领' : '认领机位' }}
                  </button>
                </div>
              </div>

              <!-- 拷卡进度快速切换（管理员 / 参与成员可见） -->
              <div v-if="canEditActivityCopyStatus(openActivity)" class="mt-3">
                <p class="mb-1.5 text-[11px] font-medium text-faint">快速更新拷卡进度</p>
                <div class="grid grid-cols-3 gap-1 rounded-[var(--radius-md)] bg-canvas p-1">
                  <button
                    v-for="status in COPY_STATUS_LIST"
                    :key="status"
                    type="button"
                    class="h-8 rounded-[var(--radius-inner-in-md-p1)] text-[12px] font-medium transition-colors disabled:opacity-50"
                    :class="
                      openActivity.copyStatus === status
                        ? 'bg-surface text-ink shadow-soft'
                        : 'text-faint hover:text-ink'
                    "
                    :disabled="activityStatusBusy"
                    @click="quickUpdateActivityStatus(openActivity, status)"
                  >
                    {{ COPY_STATUS_META[status].label }}
                  </button>
                </div>
              </div>

              <div class="mt-4 flex items-center justify-end gap-2 border-t border-line/80 pt-3">
                <button type="button" class="btn-secondary" @click="closeActivityDropdown">关闭</button>
                <RouterLink
                  :to="`/activities/${openActivity.id}`"
                  class="btn-primary"
                  @click="closeActivityDropdown"
                >
                  查看活动详情
                  <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
                </RouterLink>
              </div>
            </div>
          </div>
        </Transition>
      </Teleport>

      <!-- Tile 3: 台内公用器材（校园月夜 · 四张设备卡片支持悬浮 0.3s / 点击下拉登记借用） -->
      <div
        v-reveal
        v-squircle="24"
        class="relative flex min-h-[192px] flex-col justify-between overflow-hidden bg-black px-4 py-5 text-center text-white md:min-h-[448px] md:px-8 md:py-12"
      >
        <img
          src="/api/site-resource/images/tiles/tile-gear.webp"
          alt=""
          aria-hidden="true"
          loading="lazy"
          class="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover blur-[8px]"
        />
        <div class="pointer-events-none absolute inset-0 bg-black/45" aria-hidden="true" />

        <div class="relative z-10">
          <h2 class="text-[22px] font-semibold leading-tight tracking-[-0.025em] text-white md:text-[36px]">公用器材库</h2>
          <p class="mt-1 text-[12px] text-white/85 md:mt-2 md:text-[16px]">摄像机、稳定器、无线麦与无人机，点选即可快速借用。</p>
          <div class="mt-3 flex items-center justify-center gap-3 text-[12px] md:mt-6 md:gap-4 md:text-[15px]">
            <RouterLink to="/gear" class="btn-primary !min-h-[32px] px-3.5 text-[12px] md:!min-h-[40px] md:px-4 md:text-[14px]">前往借用</RouterLink>
            <span class="text-[12px] text-white/85 md:text-[13px]">当前在库可借 {{ availableGear.length }} 件</span>
          </div>
        </div>

        <div class="relative z-10 mx-auto mt-3.5 grid w-full max-w-md grid-cols-2 gap-2 text-left md:mt-8 md:gap-3">
          <button
            v-for="gear in store.stationGear.slice(0, 4)"
            :key="gear.id"
            :ref="(el) => setGearCardRef(gear.id, el)"
            v-squircle="14"
            type="button"
            class="block w-full bg-surface px-2.5 py-2 text-left transition-colors md:p-4"
            :class="
              openGearId === gear.id
                ? 'ring-2 ring-inset ring-pujiang'
                : 'hover:bg-canvas'
            "
            :aria-expanded="openGearId === gear.id"
            aria-haspopup="dialog"
            @mouseenter="onGearMouseEnter(gear)"
            @mouseleave="onGearMouseLeave(gear.id)"
            @click="toggleGearDropdown(gear)"
          >
            <div class="hidden items-center justify-between gap-2 md:flex">
              <p class="truncate text-[12px] text-faint">{{ gear.category }}</p>
              <span class="icon-slot-16 text-faint transition-transform duration-200" :class="openGearId === gear.id ? 'rotate-180 text-apple-link' : ''">
                <FontAwesomeIcon icon="chevron-down" class="h-2.5 w-2.5" aria-hidden="true" />
              </span>
            </div>
            <div class="flex items-center justify-between gap-1.5 md:mt-1 md:block">
              <p class="truncate text-[12px] font-semibold text-ink md:text-[14px]">{{ gear.name }}</p>
              <span class="icon-slot-16 shrink-0 text-faint transition-transform duration-200 md:hidden" :class="openGearId === gear.id ? 'rotate-180 text-apple-link' : ''">
                <FontAwesomeIcon icon="chevron-down" class="h-2 w-2" aria-hidden="true" />
              </span>
            </div>
            <p class="mt-0.5 truncate text-[10px] font-medium md:mt-2 md:text-[12px]" :class="gear.status === 'available' ? 'status-ok' : 'status-warn'">
              {{ gear.status === 'available' ? '● 在库可借' : gear.status === 'borrowed' ? '● 已借出' : '● 维护中' }}
            </p>
          </button>
        </div>
      </div>

      <!-- 顶层 Teleport 对应设备登记借用下拉面板（绝不被页脚遮挡，靠近视口底部自动向上翻转） -->
      <Teleport to="body">
        <Transition name="modal">
          <div
            v-if="openGear"
            ref="gearPopoverRef"
            class="modal-panel fixed z-[90]"
            :class="popoverPlacement === 'top' ? 'pb-2' : 'pt-2'"
            :style="popoverStyle"
            @mouseenter="cancelGearClose"
            @mouseleave="onGearMouseLeave(openGear.id)"
            @focusin="gearFormFocused = true"
            @focusout="onGearPanelFocusOut"
          >
            <div
              role="dialog"
              :aria-label="`登记借用：${openGear.name}`"
              class="overflow-hidden rounded-[var(--radius-xl)] border border-line bg-surface p-4 text-left text-ink shadow-lift sm:p-5"
            >
              <div class="mb-3 flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <h3 class="text-[18px] font-semibold leading-snug tracking-[-0.02em] text-ink">
                    {{ openGear.status === 'available' ? '登记借用台内器材' : openGear.status === 'borrowed' ? '当前借出状态' : '器材维护中' }}
                  </h3>
                  <p class="mt-1 truncate text-[13px] text-faint">
                    {{ openGear.status === 'available' ? `正在借用：${openGear.name}` : openGear.name }}
                  </p>
                </div>
                <button
                  type="button"
                  aria-label="关闭借用下拉框"
                  class="icon-slot-32 rounded-full bg-canvas text-faint transition-colors hover:bg-mist hover:text-ink"
                  @click="closeGearDropdown"
                >
                  <FontAwesomeIcon icon="times" class="h-3.5 w-3.5" />
                </button>
              </div>

              <!-- 可借状态：对应设备的完整登记借用表单 -->
              <template v-if="openGear.status === 'available'">
                <form v-if="store.currentUser" class="min-w-0 space-y-3" @submit.prevent="submitQuickBorrow(openGear)">
                  <label class="block min-w-0">
                    <span class="mb-1.5 block text-[12px] font-medium text-ink">借用用途</span>
                    <input
                      v-model="borrowPurpose"
                      type="text"
                      maxlength="80"
                      placeholder="例如：校运动会开幕式机位拍摄"
                      class="field-input"
                    />
                  </label>
                  <label class="block min-w-0">
                    <span class="mb-1.5 block text-[12px] font-medium text-ink">关联拍摄活动（选填）</span>
                    <select v-model="borrowActivityId" class="field-input">
                      <option value="">不关联活动</option>
                      <option v-for="act in store.activities" :key="act.id" :value="act.id">
                        {{ act.name }}（{{ act.date }}）
                      </option>
                    </select>
                  </label>
                  <label class="block min-w-0">
                    <span class="mb-1.5 block text-[12px] font-medium text-ink">预计归还日期</span>
                    <input v-model="borrowDueDate" type="date" class="field-input" />
                  </label>
                  <p v-if="borrowError" class="text-[12px] text-danger">{{ borrowError }}</p>
                  <div class="flex justify-end gap-2 border-t border-line/80 pt-3">
                    <button type="button" class="btn-secondary" @click="closeGearDropdown">取消</button>
                    <button type="submit" class="btn-primary" :disabled="borrowBusy">
                      {{ borrowBusy ? '提交中…' : '确认借出' }}
                    </button>
                  </div>
                </form>
                <div v-else class="space-y-4">
                  <p class="text-[13px] leading-6 text-muted">
                    请先登录台员账号，即可直接在此登记借用「{{ openGear.name }}」。
                  </p>
                  <div class="flex justify-end gap-2 border-t border-line/80 pt-3">
                    <button type="button" class="btn-secondary" @click="closeGearDropdown">取消</button>
                    <RouterLink to="/login?redirect=/" class="btn-primary" @click="closeGearDropdown">
                      前往登录
                    </RouterLink>
                  </div>
                </div>
              </template>

              <!-- 已借出状态：展示当前借用信息 + 归还入口 -->
              <template v-else-if="openGear.status === 'borrowed'">
                <div class="space-y-3 text-[13px]">
                  <div v-if="getActiveLoan(openGear.id)" class="space-y-2 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas p-3">
                    <p class="text-ink">
                      <span class="text-faint">借用人：</span>
                      <span class="font-medium">{{ getMember(getActiveLoan(openGear.id)!.borrowerId)?.name ?? '台员' }}</span>
                    </p>
                    <p class="text-ink">
                      <span class="text-faint">用途：</span>{{ getActiveLoan(openGear.id)!.purpose }}
                    </p>
                    <p class="tabular-nums text-ink">
                      <span class="text-faint">预计归还：</span>{{ formatShortDate(getActiveLoan(openGear.id)!.dueDate) }}
                    </p>
                  </div>
                  <p v-else class="text-faint">该设备当前已借出。</p>
                  <p v-if="borrowError" class="text-[12px] text-danger">{{ borrowError }}</p>
                  <div class="flex justify-end gap-2 border-t border-line/80 pt-3">
                    <RouterLink to="/gear" class="btn-secondary" @click="closeGearDropdown">查看全部记录</RouterLink>
                    <button
                      v-if="getActiveLoan(openGear.id) && (getActiveLoan(openGear.id)!.borrowerId === store.currentUser?.id || store.isAdmin)"
                      type="button"
                      class="btn-primary"
                      :disabled="borrowBusy"
                      @click="submitQuickReturn(getActiveLoan(openGear.id)!.id, openGear.name)"
                    >
                      {{ borrowBusy ? '处理中…' : '确认归还' }}
                    </button>
                  </div>
                </div>
              </template>

              <!-- 维护中状态 -->
              <template v-else>
                <div class="space-y-4">
                  <p class="text-[13px] leading-6 text-muted">
                    {{ openGear.notes || '该器材正在检修维护中，暂不可登记借用。' }}
                  </p>
                  <div class="flex justify-end gap-2 border-t border-line/80 pt-3">
                    <button type="button" class="btn-secondary" @click="closeGearDropdown">关闭</button>
                    <RouterLink to="/gear" class="btn-primary" @click="closeGearDropdown">查看器材库</RouterLink>
                  </div>
                </div>
              </template>
            </div>
          </div>
        </Transition>
      </Teleport>

      <!-- Tile 4: 关于 YMTV（盛夏云海） -->
      <div v-reveal="80" v-squircle="24" class="relative flex min-h-[192px] flex-col justify-between overflow-hidden bg-black px-4 py-5 text-center text-white md:min-h-[448px] md:px-8 md:py-12">
        <img
          src="/api/site-resource/images/tiles/tile-about.webp"
          alt=""
          aria-hidden="true"
          loading="lazy"
          class="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover blur-[8px]"
        />
        <div class="pointer-events-none absolute inset-0 bg-black/60" aria-hidden="true" />

        <div class="relative z-10">
          <h2 class="text-[22px] font-semibold leading-tight tracking-[-0.025em] text-white md:text-[36px]">关于 YMTV</h2>
          <p class="mt-1 text-[13px] text-white/90 md:mt-2 md:text-[16px]">大连育明高级中学的校园媒体实践平台。</p>
          <div class="mt-3 flex items-center justify-center gap-2.5 text-[12px] md:mt-6 md:gap-3 md:text-[14px]">
            <RouterLink to="/about" class="inline-flex h-8 items-center gap-1 rounded-full border border-white/60 bg-black/35 px-3.5 font-medium text-white transition-colors hover:bg-white hover:text-[#1D1D1F] md:h-10 md:px-4">
              认识我们
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
            </RouterLink>
            <RouterLink v-if="!store.currentUser" to="/register" class="inline-flex h-8 items-center gap-1 rounded-full border border-white/60 bg-black/35 px-3.5 font-medium text-white transition-colors hover:bg-white hover:text-[#1D1D1F] md:h-10 md:px-4">
              注册加入
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
            </RouterLink>
          </div>
        </div>

        <div class="relative z-10 mx-auto mt-4 flex max-w-md flex-wrap justify-center gap-1.5 md:mt-8 md:gap-2">
          <span
            v-for="role in ['摄影摄像', '剪辑调色', '航拍飞手', '文案写手', '平面设计']"
            :key="role"
            class="inline-flex h-6 items-center rounded-full border border-white/25 bg-black/50 px-2.5 text-[11px] text-white md:h-8 md:px-4 md:text-[13px]"
          >
            {{ role }}
          </span>
        </div>
      </div>
    </section>

    <!-- Section 4: 近期论坛动态（仅登录可见） -->
    <section v-if="store.currentUser && latestNotes.length > 0" v-reveal class="page-shell py-16">
      <div class="flex items-end justify-between gap-4">
        <h2 class="text-[28px] font-semibold tracking-[-0.025em] text-ink sm:text-[32px]">最新主题</h2>
        <RouterLink to="/share" class="apple-link text-[15px]">
          查看全部
          <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
        </RouterLink>
      </div>
      <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <NoteCard
          v-for="note in latestNotes"
          :key="note.id"
          :note="note"
          :author="getMember(note.authorId)"
        />
      </div>
    </section>

    <!-- 在册台员弹窗 -->
    <AppModal
      :open="memberModalOpen"
      title="在册台员"
      :description="`共 ${memberCount} 位已注册成员，点击成员可访问其公开主页。`"
      width-class="max-w-2xl"
      @close="memberModalOpen = false"
    >
      <div v-if="registeredMembers.length > 0" class="max-h-[60vh] space-y-6 overflow-y-auto pr-1">
        <section v-for="[cohort, cohortMembers] in memberGroups" :key="cohort">
          <div class="mb-2 flex items-center justify-between text-[13px]">
            <h3 class="font-semibold text-ink">{{ cohort }} 届</h3>
            <span class="text-faint">{{ cohortMembers.length }} 人</span>
          </div>
          <div class="grid gap-3 sm:grid-cols-2">
            <RouterLink
              v-for="member in cohortMembers"
              :key="member.id"
              :to="`/members/${member.id}`"
              class="flex items-center gap-3 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas p-3 transition-colors hover:bg-mist"
              @click="memberModalOpen = false"
            >
              <AvatarBadge :member="member" :size="32" />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="truncate text-[14px] font-semibold text-ink">{{ member.name }}</span>
                  <span v-if="member.role === 'super_admin'" class="rounded-full bg-pujiang/10 px-2 py-0.5 text-[10px] font-medium text-apple-link">管理员</span>
                </div>
                <p class="mt-1 truncate text-[12px] text-faint">
                  {{ getMemberPositions(member.direction).join(' · ') }}
                </p>
              </div>
            </RouterLink>
          </div>
        </section>
      </div>
      <div v-else class="py-10 text-center text-[14px] text-faint">还没有已注册成员</div>
    </AppModal>

    <!-- 拍摄活动弹窗 -->
    <AppModal
      :open="activityModalOpen"
      title="全部拍摄活动"
      :description="`共 ${allActivities.length} 场活动记录，按创建时间倒序排列。`"
      width-class="max-w-2xl"
      @close="activityModalOpen = false"
    >
      <div class="max-h-[60vh] space-y-3 overflow-y-auto pr-1">
        <ActivityCard v-for="activity in allActivities" :key="activity.id" :activity="activity" compact />
        <p v-if="allActivities.length === 0" class="py-10 text-center text-[14px] text-faint">暂无活动记录</p>
      </div>
      <div class="mt-5 flex justify-end">
        <RouterLink to="/activities" class="btn-primary" @click="activityModalOpen = false">打开活动进程</RouterLink>
      </div>
    </AppModal>

    <!-- 成员设备弹窗 -->
    <AppModal
      :open="equipmentModalOpen"
      title="成员已登记设备"
      :description="registeredDevices.length > 0 ? `共 ${registeredDevices.length} 台设备。` : '目前还没有成员登记个人设备。'"
      width-class="max-w-2xl"
      @close="equipmentModalOpen = false"
    >
      <div class="flex flex-wrap items-center gap-2 pb-4">
        <button
          v-for="brand in ['全部', ...registeredBrands]"
          :key="brand"
          type="button"
          class="tag-control"
          :class="equipmentBrandFilter === brand ? 'tag-control-active' : ''"
          @click="equipmentBrandFilter = brand"
        >
          {{ brand }}
        </button>
        <span class="ml-auto text-[12px] text-faint">{{ filteredDevices.length }} 台</span>
      </div>
      <div class="max-h-[52vh] overflow-y-auto pr-1">
        <div v-if="filteredDevices.length > 0" class="grid gap-3 sm:grid-cols-2">
          <RouterLink
            v-for="device in filteredDevices"
            :key="device.id"
            :to="`/members/${device.member.id}`"
            class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas p-3 transition-colors hover:bg-mist"
            @click="equipmentModalOpen = false"
          >
            <div class="min-w-0">
              <p class="text-[11px] text-faint">{{ device.brand }} · {{ device.category }}</p>
              <p class="mt-1 truncate text-[14px] font-semibold text-ink">{{ device.model }}</p>
              <p class="mt-1 text-[12px] text-muted">{{ device.member.name }} · {{ device.member.cohort }} 届</p>
            </div>
            <AvatarBadge :member="device.member" :size="32" />
          </RouterLink>
        </div>
        <p v-else class="py-10 text-center text-[14px] text-faint">暂无登记设备</p>
      </div>
      <div class="mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-line/60 pt-4">
        <p class="text-[12px] text-faint">目录共收录 {{ equipmentCount }} 款型号（{{ brandCount }} 个品牌）</p>
        <div class="flex gap-2">
          <RouterLink to="/gear" class="btn-secondary" @click="equipmentModalOpen = false">台内公用器材</RouterLink>
          <RouterLink to="/profile?tab=equipment" class="btn-primary" @click="equipmentModalOpen = false">登记我的设备</RouterLink>
        </div>
      </div>
    </AppModal>
  </div>
</template>
