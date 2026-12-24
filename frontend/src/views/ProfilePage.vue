<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useLightbox } from '../composables/useLightbox'
import { useAppStore } from '../stores/app'
import { COHORTS, formatShortDate, getMemberPositions } from '../lib/constants'
import { compressImageFile } from '../lib/media'
import type { CardType, NoteSummary } from '../types'
import AppModal from '../components/AppModal.vue'
import AvatarBadge from '../components/AvatarBadge.vue'
import CopyStatusBadge from '../components/CopyStatusBadge.vue'
import EmptyState from '../components/EmptyState.vue'
import ImageCropperModal from '../components/ImageCropperModal.vue'
import NoteCard from '../components/NoteCard.vue'
import WheelColumn from '../components/WheelColumn.vue'

type ProfileTab = 'home' | 'works' | 'bookmarks' | 'equipment' | 'cards' | 'settings'

const tabs: Array<{ id: ProfileTab; label: string; icon: string; colorClass: string }> = [
  { id: 'home', label: '主页', icon: 'compass', colorClass: 'text-[#00A1D6]' },
  { id: 'works', label: '投稿', icon: 'layer-group', colorClass: 'text-[#0071EC]' },
  { id: 'bookmarks', label: '收藏', icon: 'bookmark', colorClass: 'text-[#F59E0B]' },
  { id: 'equipment', label: '设备', icon: 'camera', colorClass: 'text-[#10B981]' },
  { id: 'cards', label: '储存卡', icon: 'sd-card', colorClass: 'text-[#6366F1]' },
  { id: 'settings', label: '设置', icon: 'edit', colorClass: 'text-[#64748B]' }
]

const BANNER_PRESETS = [
  { label: '校园操场', src: '/api/site-resource/images/tiles/tile-forum.webp' },
  { label: '609 录播室', src: '/api/site-resource/images/tiles/tile-activities.webp' },
  { label: '校园月夜', src: '/api/site-resource/images/tiles/tile-gear.webp' },
  { label: '盛夏云海', src: '/api/site-resource/images/tiles/tile-about.webp' }
]
const BANNER_STORAGE_KEY = 'ymtv_profile_banner_idx'

const store = useAppStore()
const toast = useToast()
const { openLightbox } = useLightbox()
const route = useRoute()
const router = useRouter()
const currentUser = computed(() => store.currentUser)

// 头像 / 空间头图裁剪弹窗状态
const cropperOpen = ref(false)
const cropperFile = ref<File | null>(null)
const cropperMode = ref<'avatar' | 'banner'>('avatar')

function closeCropper() {
  cropperOpen.value = false
  cropperFile.value = null
}

async function handleCropConfirm(croppedFile: File) {
  const mode = cropperMode.value
  closeCropper()
  if (mode === 'avatar') {
    avatarBusy.value = true
    avatarError.value = ''
    try {
      await store.uploadProfileMedia('avatar', croppedFile)
      toast.success('头像已裁剪并同步至 YunoPass')
    } catch (caught) {
      avatarError.value = caught instanceof Error ? caught.message : '头像上传失败。'
      toast.error(avatarError.value)
    } finally {
      avatarBusy.value = false
    }
  } else {
    bannerBusy.value = true
    bannerError.value = ''
    try {
      await store.uploadProfileMedia('banner', croppedFile)
      bannerModalOpen.value = false
      toast.success('空间头图已裁剪并同步至 YunoPass')
    } catch (caught) {
      bannerError.value = caught instanceof Error ? caught.message : '空间头图上传失败，请稍后重试。'
      toast.error(bannerError.value)
    } finally {
      bannerBusy.value = false
    }
  }
}

usePageMeta(
  '个人主页',
  () =>
    currentUser.value
      ? `${currentUser.value.name} 的育明电视台个人空间，查看作品、收藏、拍摄设备与储存卡。`
      : '登录育明电视台 YMTV 后管理个人作品、拍摄设备与储存卡。'
)

const requestedTab = route.query.tab
const activeTab = ref<ProfileTab>(
  tabs.some((tab) => tab.id === requestedTab) ? (requestedTab as ProfileTab) : 'home'
)
watch(
  () => route.query.tab,
  (value) => {
    activeTab.value = tabs.some((tab) => tab.id === value) ? (value as ProfileTab) : 'home'
  }
)

function switchTab(tab: ProfileTab) {
  activeTab.value = tab
  void router.replace({ path: '/profile', query: tab === 'home' ? {} : { tab } })
}

const bannerInput = ref<HTMLInputElement | null>(null)
const bannerModalOpen = ref(false)
const bannerBusy = ref(false)
const bannerError = ref('')

const initialBannerIdx = Number(
  typeof window !== 'undefined' ? window.localStorage.getItem(BANNER_STORAGE_KEY) ?? 0 : 0
)
const bannerIdx = ref(
  Number.isFinite(initialBannerIdx) && initialBannerIdx >= 0 && initialBannerIdx < BANNER_PRESETS.length
    ? initialBannerIdx
    : 0
)
const currentBanner = computed(() => {
  const saved = currentUser.value?.banner?.trim()
  if (saved) {
    const preset = BANNER_PRESETS.find((item) => item.src === saved)
    if (preset) return { label: preset.label, src: preset.src, isCustom: false }
    return { label: '自定义图片', src: saved, isCustom: true }
  }
  const fallback = BANNER_PRESETS[bannerIdx.value] ?? BANNER_PRESETS[0]
  return { label: fallback.label, src: fallback.src, isCustom: false }
})

function openBannerModal() {
  bannerError.value = ''
  bannerModalOpen.value = true
}

async function selectBannerPreset(presetIndex: number) {
  const preset = BANNER_PRESETS[presetIndex]
  if (!preset || bannerBusy.value) return
  bannerBusy.value = true
  bannerError.value = ''
  try {
    await store.updateProfile({ banner: preset.src })
    bannerIdx.value = presetIndex
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(BANNER_STORAGE_KEY, String(presetIndex))
    }
    toast.success(`已切换空间头图：${preset.label}`)
  } catch (caught) {
    bannerError.value = caught instanceof Error ? caught.message : '空间头图切换失败。'
    toast.error(bannerError.value)
  } finally {
    bannerBusy.value = false
  }
}

function handleBannerUpload(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const file = inputEl.files?.[0]
  inputEl.value = ''
  if (!file) return
  if (!file.type.startsWith('image/')) {
    bannerError.value = '请选择 JPG、PNG 或 WebP 格式的图片文件。'
    toast.error(bannerError.value)
    return
  }
  bannerError.value = ''
  cropperMode.value = 'banner'
  cropperFile.value = file
  cropperOpen.value = true
}

const spaceSearch = ref('')
const homeViewMode = ref<'self' | 'visitor'>('self')

const avatarInput = ref<HTMLInputElement | null>(null)
const cardImageInput = ref<HTMLInputElement | null>(null)
const avatarBusy = ref(false)
const avatarError = ref('')
const cohortOpen = ref(false)
const draftCohort = ref(currentUser.value?.cohort ?? 2027)
const bioOpen = ref(false)
const draftBio = ref(currentUser.value?.bio ?? '')
const bioError = ref('')
const pwdOpen = ref(false)
const oldPassword = ref('')
const newPassword = ref('')
const confirmNewPassword = ref('')
const pwdError = ref('')
const pwdSuccess = ref('')
const pwdBusy = ref(false)

const myNotes = ref<NoteSummary[]>([])
const bookmarkedNotes = ref<NoteSummary[]>([])
const notesLoading = ref(false)
const pinBusy = ref(false)
const pinPickerOpen = ref(false)

async function setProfilePin(noteId: string | null) {
  if (pinBusy.value) return
  pinBusy.value = true
  try {
    await store.setProfilePinnedNote(noteId)
    myNotes.value = myNotes.value.map((item) => ({
      ...item,
      isPinned: noteId !== null && item.id === noteId
    }))
    pinPickerOpen.value = false
    toast.success(noteId ? '已设为个人主页置顶作品' : '已取消个人主页置顶')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '置顶操作失败')
  } finally {
    pinBusy.value = false
  }
}

const brandId = ref('')
const categoryId = ref('')
const modelId = ref('')
const cardOpen = ref(false)
const cardType = ref<CardType>('SD')
const cardCapacity = ref('')
const cardLabel = ref('')
const cardImage = ref('')
const cardImageFile = ref<File | null>(null)
const cardPreview = ref('')
const cardError = ref('')
const cardBusy = ref(false)
const cardFilter = ref<'all' | CardType>('all')

const notes = computed(() => myNotes.value)

const filteredNotes = computed(() => {
  const q = spaceSearch.value.trim().toLowerCase()
  if (!q) return notes.value
  return notes.value.filter(
    (n) =>
      n.title.toLowerCase().includes(q) ||
      (n.excerpt ?? '').toLowerCase().includes(q) ||
      n.board.toLowerCase().includes(q) ||
      n.category.toLowerCase().includes(q)
  )
})

const filteredBookmarks = computed(() => {
  const q = spaceSearch.value.trim().toLowerCase()
  if (!q) return bookmarkedNotes.value
  return bookmarkedNotes.value.filter(
    (n) =>
      n.title.toLowerCase().includes(q) ||
      (n.excerpt ?? '').toLowerCase().includes(q) ||
      n.board.toLowerCase().includes(q)
  )
})

const totalLikes = computed(() => notes.value.reduce((sum, item) => sum + (item.likeCount || 0), 0))
const totalViews = computed(() => notes.value.reduce((sum, item) => sum + (item.viewCount || 0), 0))
const featuredNote = computed<NoteSummary | null>(() => {
  if (notes.value.length === 0) return null
  return notes.value.find((n) => n.isPinned) ?? notes.value[0]
})

const myActivities = computed(() => {
  if (!currentUser.value) return []
  const uid = currentUser.value.id
  return [...store.activities]
    .filter((act) => {
      const inParticipants = act.participantIds.includes(uid)
      const inCrew =
        act.crew?.photography.includes(uid) ||
        act.crew?.videography.includes(uid) ||
        act.crew?.drone.includes(uid)
      return inParticipants || inCrew
    })
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
})

const positions = computed(() =>
  currentUser.value ? getMemberPositions(currentUser.value.direction) : []
)

function submitSpaceSearch() {
  if (!spaceSearch.value.trim()) return
  if (activeTab.value === 'home' || activeTab.value === 'equipment' || activeTab.value === 'cards' || activeTab.value === 'settings') {
    switchTab('works')
  }
}

async function loadProfileNotes() {
  if (!currentUser.value) return
  notesLoading.value = true
  try {
    const [ownRes, favRes] = await Promise.all([
      store.fetchNotes({ authorId: currentUser.value.id, sort: 'newest', pageSize: 50 }),
      store.fetchNotes({ bookmarked: true, sort: 'newest', pageSize: 50 })
    ])
    myNotes.value = ownRes.items
    bookmarkedNotes.value = favRes.items
  } catch {
    myNotes.value = store.notes.filter((note) => note.authorId === currentUser.value?.id)
  } finally {
    notesLoading.value = false
  }
}

watch(() => currentUser.value?.id, () => void loadProfileNotes(), { immediate: true })

function openPwdModal() {
  oldPassword.value = ''
  newPassword.value = ''
  confirmNewPassword.value = ''
  pwdError.value = ''
  pwdSuccess.value = ''
  pwdOpen.value = true
}

async function savePassword() {
  pwdError.value = ''
  pwdSuccess.value = ''
  if (!oldPassword.value) {
    pwdError.value = '请输入当前密码。'
    return
  }
  if (newPassword.value.length < 6) {
    pwdError.value = '新密码至少需要 6 位。'
    return
  }
  if (newPassword.value !== confirmNewPassword.value) {
    pwdError.value = '两次输入的新密码不一致。'
    return
  }
  pwdBusy.value = true
  try {
    await store.changePassword(oldPassword.value, newPassword.value)
    pwdSuccess.value = '密码已修改成功。'
    oldPassword.value = ''
    newPassword.value = ''
    confirmNewPassword.value = ''
    toast.success('密码已更新')
  } catch (caught) {
    pwdError.value = caught instanceof Error ? caught.message : '密码修改失败。'
  } finally {
    pwdBusy.value = false
  }
}

const modelMap = computed(() => {
  const map = new Map<string, { brand: string; category: string; model: string }>()
  store.equipmentBrands.forEach((brand) => {
    brand.categories.forEach((category) => {
      category.models.forEach((model) => {
        map.set(model.id, { brand: brand.name, category: category.name, model: model.name })
      })
    })
  })
  return map
})
const selectedBrand = computed(() => store.equipmentBrands.find((brand) => brand.id === brandId.value))
const selectedCategory = computed(() =>
  selectedBrand.value?.categories.find((category) => category.id === categoryId.value)
)
const currentCards = computed(() =>
  store.storageCards
    .filter((card) => card.ownerId === currentUser.value?.id)
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
)
const filteredCards = computed(() =>
  cardFilter.value === 'all'
    ? currentCards.value
    : currentCards.value.filter((card) => card.type === cardFilter.value)
)
const linkedActivityByCard = computed(() => {
  const map = new Map<string, string>()
  store.activities.forEach((activity) => {
    activity.storageCardIds.forEach((cardId) => map.set(cardId, activity.name))
  })
  return map
})

function clearCardPreview() {
  if (cardPreview.value) URL.revokeObjectURL(cardPreview.value)
  cardPreview.value = ''
}

function handleAvatar(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const file = inputEl.files?.[0]
  inputEl.value = ''
  if (!file) return
  if (!file.type.startsWith('image/')) {
    avatarError.value = '请选择图片文件。'
    toast.error(avatarError.value)
    return
  }
  avatarError.value = ''
  cropperMode.value = 'avatar'
  cropperFile.value = file
  cropperOpen.value = true
}

function openCohort() {
  draftCohort.value = currentUser.value?.cohort ?? 2027
  cohortOpen.value = true
}
async function saveCohort() {
  try {
    await store.updateProfile({ cohort: Number(draftCohort.value) })
    cohortOpen.value = false
    toast.success('届数已更新')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '届数更新失败。')
  }
}

function openBio() {
  draftBio.value = currentUser.value?.bio ?? ''
  bioError.value = ''
  bioOpen.value = true
}
async function saveBio() {
  if (draftBio.value.length > 200) {
    bioError.value = '简介请控制在 200 字以内。'
    return
  }
  try {
    await store.updateProfile({ bio: draftBio.value.trim() })
    bioOpen.value = false
    toast.success('个人公告已保存')
  } catch (caught) {
    bioError.value = caught instanceof Error ? caught.message : '简介更新失败。'
  }
}

async function addEquipment() {
  if (!modelId.value || !currentUser.value) return
  if (currentUser.value.equipmentModelIds.includes(modelId.value)) {
    toast.info('该型号已经在你的设备列表中')
    return
  }
  try {
    await store.updateEquipment([...currentUser.value.equipmentModelIds, modelId.value])
    modelId.value = ''
    toast.success('已添加到我的设备')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '设备添加失败。')
  }
}
async function removeEquipment(id: string) {
  if (!currentUser.value) return
  try {
    await store.updateEquipment(currentUser.value.equipmentModelIds.filter((item) => item !== id))
    toast.info('已移除设备')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '设备移除失败。')
  }
}

function openCardModal() {
  clearCardPreview()
  cardType.value = 'SD'
  cardCapacity.value = ''
  cardLabel.value = ''
  cardImage.value = ''
  cardImageFile.value = null
  cardError.value = ''
  cardOpen.value = true
}

async function handleCardImage(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  if (!file.type.startsWith('image/')) {
    cardError.value = '请上传储存卡正面照片。'
    return
  }
  cardBusy.value = true
  cardError.value = ''
  try {
    const compressed = await compressImageFile(file, 1400, 0.84)
    clearCardPreview()
    cardImageFile.value = compressed
    cardPreview.value = URL.createObjectURL(compressed)
    cardImage.value = cardPreview.value
  } catch {
    cardError.value = '图片处理失败，请重新选择。'
  } finally {
    cardBusy.value = false
    if (cardImageInput.value) cardImageInput.value.value = ''
  }
}

async function saveCard() {
  if (!currentUser.value) return
  if (!cardImageFile.value) {
    cardError.value = '请先上传储存卡正面照片。'
    return
  }
  if (!cardCapacity.value.trim()) {
    cardError.value = '请填写储存卡容量。'
    return
  }
  cardBusy.value = true
  cardError.value = ''
  try {
    const url = await store.upload(cardImageFile.value)
    await store.createStorageCard({
      label: cardLabel.value.trim() || `${currentUser.value.name}的${cardType.value}卡`,
      type: cardType.value,
      capacity: cardCapacity.value.trim(),
      frontImage: url,
      ownerId: currentUser.value.id
    })
    clearCardPreview()
    cardOpen.value = false
    toast.success('储存卡已登记')
  } catch (caught) {
    cardError.value = caught instanceof Error ? caught.message : '储存卡保存失败。'
  } finally {
    cardBusy.value = false
  }
}

async function removeCard(cardId: string) {
  if (linkedActivityByCard.value.has(cardId)) {
    toast.error('这张储存卡已关联拍摄活动，请先联系管理员解除关联')
    return
  }
  if (!window.confirm('确认从个人储存卡中移除这张卡吗？')) return
  try {
    await store.deleteStorageCard(cardId)
    toast.info('已移除储存卡')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '储存卡移除失败。')
  }
}

function logout() {
  void store.logout()
}

function tabCount(tabId: ProfileTab): number | null {
  if (tabId === 'works') return notes.value.length
  if (tabId === 'bookmarks') return bookmarkedNotes.value.length
  if (tabId === 'equipment') return currentUser.value?.equipmentModelIds.length ?? 0
  if (tabId === 'cards') return currentCards.value.length
  return null
}

onBeforeUnmount(clearCardPreview)
</script>

<template>
  <div v-if="!currentUser" class="min-h-[70vh] bg-canvas">
    <section class="page-shell py-16">
      <EmptyState
        icon="user-graduate"
        title="登录后查看个人空间"
        description="登录后可以管理自己的作品、收藏、拍摄设备与储存卡信息。"
        action-label="注册 / 登录"
        action-to="/login?redirect=/profile"
      />
    </section>
  </div>

  <div v-else class="min-h-[80vh] bg-canvas pb-16">
    <!-- 1. 顶部通栏空间头图横幅（对标参考页顶部全宽个人封面） -->
    <section class="relative h-[168px] w-full overflow-hidden bg-[#1D1D1F] sm:h-[192px]">
      <img
        :src="currentBanner.src"
        :alt="currentBanner.label"
        class="pointer-events-none absolute inset-0 h-full w-full object-cover"
      />
      <div class="pointer-events-none absolute inset-0 bg-black/50" aria-hidden="true" />

      <div class="page-shell relative z-10 flex h-full items-end justify-between gap-4 pb-6">
        <!-- 左下角：头像 + 昵称/届数/身份徽章 + 个性签名 -->
        <div class="flex min-w-0 flex-1 items-center gap-4">
          <div class="relative shrink-0">
            <AvatarBadge :member="currentUser" :size="64" class-name="ring-2 ring-white" />
            <button
              type="button"
              aria-label="更换头像"
              title="更换头像"
              class="icon-slot-24 absolute -bottom-1 -right-1 rounded-full border border-line bg-surface text-ink shadow-soft transition-colors hover:text-apple-link"
              @click="avatarInput?.click()"
            >
              <FontAwesomeIcon icon="camera" class="h-3 w-3" />
            </button>
            <input ref="avatarInput" type="file" accept="image/*" class="sr-only" aria-label="上传新头像" @change="handleAvatar" />
          </div>

          <div class="min-w-0 text-white">
            <div class="flex flex-wrap items-center gap-2">
              <h1 class="truncate text-[20px] font-semibold leading-tight tracking-[-0.02em] text-white sm:text-[22px]">
                {{ currentUser.name }}
              </h1>
              <span class="inline-flex h-5 items-center rounded-[var(--radius-xs)] bg-[#FF6699] px-2 text-[11px] font-semibold text-white">
                {{ currentUser.cohort }} 届
              </span>
              <span
                v-if="currentUser.role === 'super_admin'"
                class="inline-flex h-5 items-center rounded-[var(--radius-xs)] bg-pujiang px-2 text-[11px] font-medium text-white"
              >
                超级管理员
              </span>
              <span
                v-else
                class="inline-flex h-5 items-center rounded-[var(--radius-xs)] border border-white/30 bg-black/40 px-2 text-[11px] font-medium text-white"
              >
                在册台员
              </span>
              <span
                v-for="pos in positions.slice(0, 2)"
                :key="pos"
                class="hidden h-5 items-center rounded-[var(--radius-xs)] bg-white/15 px-2 text-[11px] text-white sm:inline-flex"
              >
                {{ pos }}
              </span>
            </div>

            <button
              type="button"
              class="mt-2 block max-w-xl truncate text-left text-[13px] text-white/85 transition-colors hover:text-white"
              title="点击编辑个人简介"
              @click="openBio"
            >
              {{ currentUser.bio || '点击填写个人简介，向大家介绍你的拍摄方向与作品风格…' }}
            </button>
            <p v-if="avatarBusy" class="mt-1 text-[12px] text-white/80">正在上传新头像…</p>
            <p v-if="avatarError" class="mt-1 text-[12px] text-red-200">{{ avatarError }}</p>
          </div>
        </div>

        <!-- 右下角：视角入口 + 更换头图按钮（手机与桌面均可直接点击更换/上传） -->
        <input
          ref="bannerInput"
          type="file"
          accept="image/*"
          class="sr-only"
          aria-label="上传自定义空间头图"
          @change="handleBannerUpload"
        />
        <div class="flex shrink-0 items-center gap-2">
          <RouterLink
            :to="`/members/${currentUser.id}`"
            class="hidden h-8 items-center gap-2 rounded-[var(--radius-sm)] border border-white/30 bg-black/45 px-3 text-[12px] font-medium text-white transition-colors hover:bg-black/65 sm:inline-flex"
          >
            <FontAwesomeIcon icon="eye" class="h-3 w-3" aria-hidden="true" />
            视角：公开名片
          </RouterLink>
          <button
            type="button"
            aria-label="更换空间头图"
            :title="`更换头图（当前：${currentBanner.label}）`"
            class="icon-slot-32 rounded-[var(--radius-sm)] border border-white/30 bg-black/45 text-white transition-colors hover:bg-black/65"
            @click="openBannerModal"
          >
            <FontAwesomeIcon icon="images" class="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </div>
      </div>
    </section>

    <!-- 2. 空间二级白色导航条（左：Icon+Tab+内联搜索；右：4项核心数据统计） -->
    <div class="sticky top-12 z-30 border-b border-line/80 bg-surface">
      <div class="page-shell flex flex-wrap items-center justify-between gap-4 py-2 lg:flex-nowrap lg:py-0">
        <!-- 左侧：Tab 列表 + 内联搜索框 -->
        <div class="scrollbar-hide flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            type="button"
            class="relative inline-flex h-12 shrink-0 items-center gap-2 px-3 text-[13px] font-medium transition-colors"
            :class="activeTab === tab.id ? 'text-apple-link' : 'text-ink/80 hover:text-ink'"
            @click="switchTab(tab.id)"
          >
            <span class="icon-slot-16" :class="activeTab === tab.id ? 'text-apple-link' : tab.colorClass">
              <FontAwesomeIcon :icon="tab.icon" class="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <span>{{ tab.label }}</span>
            <span
              v-if="tabCount(tab.id) !== null"
              class="text-[11px] tabular-nums text-faint"
            >
              {{ tabCount(tab.id) }}
            </span>
            <span
              v-if="activeTab === tab.id"
              class="absolute inset-x-2 bottom-0 h-0.5 bg-pujiang"
              aria-hidden="true"
            />
          </button>

          <!-- 内联空间搜索框 -->
          <form class="relative ml-2 hidden shrink-0 md:block" @submit.prevent="submitSpaceSearch">
            <input
              v-model="spaceSearch"
              type="search"
              placeholder="搜索作品、收藏"
              aria-label="搜索个人空间作品与收藏"
              class="h-8 w-44 rounded-full border border-line bg-canvas pl-3 pr-8 text-[12px] text-ink placeholder:text-faint focus:border-pujiang focus:bg-surface focus:outline-none"
            />
            <button
              v-if="spaceSearch"
              type="button"
              aria-label="清空搜索"
              class="icon-slot-24 absolute right-1 top-1/2 -translate-y-1/2 rounded-full text-faint hover:text-ink"
              @click="spaceSearch = ''"
            >
              <FontAwesomeIcon icon="times" class="h-3 w-3" />
            </button>
            <button
              v-else
              type="submit"
              aria-label="搜索"
              class="icon-slot-24 absolute right-1 top-1/2 -translate-y-1/2 rounded-full text-faint hover:text-ink"
            >
              <FontAwesomeIcon icon="search" class="h-3 w-3" />
            </button>
          </form>
        </div>

        <!-- 右侧：4 项空间统计数据（对标 关注数 / 粉丝数 / 获赞数 / 播放数） -->
        <div class="hidden shrink-0 items-center gap-6 py-2 lg:flex">
          <button type="button" class="text-center transition-opacity hover:opacity-75" @click="switchTab('works')">
            <p class="text-[11px] text-faint">作品数</p>
            <p class="mt-0.5 text-[14px] font-semibold tabular-nums text-ink">{{ notes.length }}</p>
          </button>
          <button type="button" class="text-center transition-opacity hover:opacity-75" @click="switchTab('bookmarks')">
            <p class="text-[11px] text-faint">收藏数</p>
            <p class="mt-0.5 text-[14px] font-semibold tabular-nums text-ink">{{ bookmarkedNotes.length }}</p>
          </button>
          <div class="text-center">
            <p class="text-[11px] text-faint">获赞数</p>
            <p class="mt-0.5 text-[14px] font-semibold tabular-nums text-ink">{{ totalLikes }}</p>
          </div>
          <div class="text-center">
            <p class="text-[11px] text-faint">浏览数</p>
            <p class="mt-0.5 text-[14px] font-semibold tabular-nums text-ink">{{ totalViews }}</p>
          </div>
        </div>
      </div>
    </div>

    <!-- 3. 主体两栏结构（左侧主内容流 + 右侧 300px 信息与创作工具栏） -->
    <div class="page-shell mt-6 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_300px]">
      <!-- ===================== 左侧主内容区 ===================== -->
      <div class="min-w-0 space-y-6">
        <!-- TAB 1: 主页（完整还原参考图结构：视角切换 -> 置顶代表作区 -> 收藏夹架 -> 参与活动架） -->
        <template v-if="activeTab === 'home'">
          <!-- 置顶 / 代表作品模块 -->
          <section class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="inline-flex items-center gap-2">
                <button
                  type="button"
                  class="h-8 rounded-[var(--radius-sm)] px-3 text-[12px] font-medium transition-colors"
                  :class="homeViewMode === 'self' ? 'bg-pujiang text-white' : 'bg-canvas text-muted hover:text-ink'"
                  @click="homeViewMode = 'self'"
                >
                  我的视角
                </button>
                <button
                  type="button"
                  class="h-8 rounded-[var(--radius-sm)] px-3 text-[12px] font-medium transition-colors"
                  :class="homeViewMode === 'visitor' ? 'bg-pujiang text-white' : 'bg-canvas text-muted hover:text-ink'"
                  @click="homeViewMode = 'visitor'"
                >
                  访客视角
                </button>
              </div>
              <div v-if="notes.length > 0 && homeViewMode === 'self'" class="flex items-center gap-3">
                <button
                  type="button"
                  class="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-line px-3 text-[12px] font-medium text-ink transition-colors hover:border-ink/30 hover:bg-canvas"
                  @click="pinPickerOpen = true"
                >
                  <FontAwesomeIcon icon="thumbtack" class="h-3 w-3 text-apple-link" aria-hidden="true" />
                  {{ featuredNote?.isPinned ? '更换置顶作品' : '设置主页置顶' }}
                </button>
                <RouterLink
                  to="/share/new"
                  class="apple-link text-[12px]"
                >
                  发布新作品
                  <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
                </RouterLink>
              </div>
              <RouterLink
                v-else-if="notes.length > 0"
                to="/share/new"
                class="apple-link text-[12px]"
              >
                发布新作品
                <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
              </RouterLink>
            </div>

            <!-- 已有作品时：展示置顶/最新代表作横卡 -->
            <div v-if="featuredNote" class="mt-6">
              <RouterLink
                :to="`/share/${featuredNote.id}`"
                class="group grid gap-4 rounded-[var(--radius-md)] border border-line/70 bg-canvas p-4 transition-colors hover:border-ink/25 sm:grid-cols-[240px_minmax(0,1fr)]"
              >
                <div class="relative aspect-[16/10] overflow-hidden rounded-[var(--radius-sm)] bg-surface">
                  <img
                    v-if="featuredNote.mediaType !== 'text' && featuredNote.poster"
                    :src="featuredNote.poster"
                    :alt="featuredNote.title"
                    class="h-full w-full object-cover"
                  />
                  <div v-else class="flex h-full flex-col justify-end p-4 pt-9">
                    <p class="line-clamp-3 text-[13px] leading-5 text-muted">{{ featuredNote.excerpt || featuredNote.title }}</p>
                  </div>
                  <span class="absolute left-2 top-2 rounded-[var(--radius-xs)] bg-pujiang px-2 py-0.5 text-[10px] font-medium text-white">
                    {{ featuredNote.isPinned ? '置顶代表作' : '最新投稿' }}
                  </span>
                </div>

                <div class="flex min-w-0 flex-col justify-between py-1">
                  <div>
                    <div class="flex items-center gap-2 text-[12px] text-faint">
                      <span>{{ featuredNote.board }}</span>
                      <span>·</span>
                      <span>{{ featuredNote.category }}</span>
                      <span>·</span>
                      <span>{{ formatShortDate(featuredNote.publishedAt.slice(0, 10)) }}</span>
                    </div>
                    <h2 class="mt-2 line-clamp-2 text-[18px] font-semibold leading-snug text-ink group-hover:text-apple-link">
                      {{ featuredNote.title }}
                    </h2>
                    <p v-if="featuredNote.excerpt" class="mt-2 line-clamp-2 text-[13px] leading-6 text-muted">
                      {{ featuredNote.excerpt }}
                    </p>
                  </div>
                  <div class="mt-4 flex items-center gap-4 text-[12px] tabular-nums text-faint">
                    <span>{{ featuredNote.viewCount }} 浏览</span>
                    <span>{{ featuredNote.likeCount }} 赞</span>
                    <span>{{ featuredNote.commentCount }} 评论</span>
                  </div>
                </div>
              </RouterLink>
            </div>

            <!-- 尚无作品时：还原参考页居中「选择代表作 / 投稿」引导模块 -->
            <div v-else class="flex flex-col items-center justify-center py-10 text-center">
              <div class="icon-slot-40 rounded-full bg-canvas text-apple-link">
                <FontAwesomeIcon icon="film" class="h-4 w-4" aria-hidden="true" />
              </div>
              <p class="mt-4 max-w-md text-[14px] leading-6 text-muted">
                {{
                  homeViewMode === 'self'
                    ? '置顶作品是台员访问你主页时看到的第一个内容，发布你最满意的校园影像或文字帖子，让大家一饱眼福吧！'
                    : '这位台员还没有公开发布代表作，敬请期待 TA 的第一支校园影像作品。'
                }}
              </p>
              <div v-if="homeViewMode === 'self'" class="mt-4 flex flex-wrap items-center justify-center gap-3">
                <RouterLink to="/share/new" class="btn-primary">
                  <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
                  发布作品
                </RouterLink>
                <RouterLink to="/share/new?mode=text" class="btn-secondary">
                  发纯文字帖
                </RouterLink>
              </div>
            </div>
          </section>

          <!-- 收藏夹书架区（对标参考页 `收藏夹 · N` + `查看更多 >` + 3列视觉卡片） -->
          <section class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
            <div class="flex items-center justify-between gap-3">
              <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">
                收藏夹 <span class="ml-1 text-[14px] font-normal tabular-nums text-faint">· {{ bookmarkedNotes.length }}</span>
              </h2>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-line px-3 text-[12px] text-muted transition-colors hover:border-ink/30 hover:text-ink"
                @click="switchTab('bookmarks')"
              >
                查看更多
                <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" aria-hidden="true" />
              </button>
            </div>

            <div v-if="bookmarkedNotes.length > 0" class="mt-4 grid gap-4 sm:grid-cols-3">
              <RouterLink
                v-for="item in bookmarkedNotes.slice(0, 3)"
                :key="item.id"
                :to="`/share/${item.id}`"
                class="group block"
              >
                <div class="relative aspect-[16/10] overflow-hidden rounded-[var(--radius-md)] border border-line/60 bg-canvas">
                  <img
                    v-if="item.mediaType !== 'text' && item.poster"
                    :src="item.poster"
                    :alt="item.title"
                    loading="lazy"
                    class="h-full w-full object-cover"
                  />
                  <div v-else class="flex h-full flex-col justify-between p-3">
                    <span class="text-[11px] text-faint">{{ item.board }}</span>
                    <p class="line-clamp-2 text-[12px] leading-5 text-muted">{{ item.excerpt || item.title }}</p>
                  </div>
                  <span class="absolute bottom-2 right-2 rounded-[var(--radius-xs)] bg-black/75 px-2 py-0.5 text-[11px] tabular-nums text-white">
                    {{ item.commentCount }} 评
                  </span>
                </div>
                <p class="mt-2 truncate text-[14px] font-medium text-ink group-hover:text-apple-link">{{ item.title }}</p>
                <p class="mt-1 text-[12px] text-faint">{{ item.board }} · {{ item.category }}</p>
              </RouterLink>
            </div>

            <div v-else class="mt-4 flex items-center justify-between gap-4 rounded-[var(--radius-md)] border border-dashed border-line bg-canvas px-4 py-6">
              <div class="text-[13px] text-faint">还没有收藏任何帖子，在交流论坛点击「收藏」即可收录到这里。</div>
              <RouterLink to="/share" class="btn-secondary shrink-0">去逛论坛</RouterLink>
            </div>
          </section>

          <!-- 参与活动区（对标参考页底部第三块 `订阅追番 · N` 列表架） -->
          <section class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
            <div class="flex items-center justify-between gap-3">
              <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">
                参与的拍摄活动 <span class="ml-1 text-[14px] font-normal tabular-nums text-faint">· {{ myActivities.length }}</span>
              </h2>
              <RouterLink
                to="/activities"
                class="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-line px-3 text-[12px] text-muted transition-colors hover:border-ink/30 hover:text-ink"
              >
                查看全部
                <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" aria-hidden="true" />
              </RouterLink>
            </div>

            <div v-if="myActivities.length > 0" class="mt-4 grid gap-3 sm:grid-cols-2">
              <RouterLink
                v-for="act in myActivities.slice(0, 4)"
                :key="act.id"
                :to="`/activities/${act.id}`"
                class="flex items-center justify-between gap-3 rounded-[var(--radius-md)] border border-line/70 bg-canvas p-4 transition-colors hover:border-ink/30"
              >
                <div class="min-w-0">
                  <p class="truncate text-[14px] font-semibold text-ink">{{ act.name }}</p>
                  <p class="mt-1 text-[12px] tabular-nums text-faint">
                    {{ formatShortDate(act.date) }} · {{ act.location || '地点待补充' }}
                  </p>
                </div>
                <CopyStatusBadge :status="act.copyStatus" compact />
              </RouterLink>
            </div>

            <div v-else class="mt-4 flex items-center justify-between gap-4 rounded-[var(--radius-md)] border border-dashed border-line bg-canvas px-4 py-6">
              <div class="text-[13px] text-faint">还没有参与拍摄活动记录，可前往活动进程认领机位。</div>
              <RouterLink to="/activities" class="btn-secondary shrink-0">查看活动</RouterLink>
            </div>
          </section>
        </template>

        <!-- TAB 2: 投稿（全部个人作品） -->
        <section v-else-if="activeTab === 'works'" class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
          <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">
                我的投稿 <span class="ml-1 text-[14px] font-normal tabular-nums text-faint">· {{ filteredNotes.length }}</span>
              </h2>
              <p v-if="spaceSearch.trim()" class="mt-1 text-[12px] text-faint">
                当前搜索关键词：「{{ spaceSearch.trim() }}」
              </p>
            </div>
            <RouterLink to="/share/new" class="btn-primary">
              <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
              发布新作品
            </RouterLink>
          </div>
          <div v-if="filteredNotes.length > 0" class="grid gap-4 sm:grid-cols-2">
            <div v-for="note in filteredNotes" :key="note.id" class="flex flex-col gap-2">
              <NoteCard :note="note" :author="currentUser" />
              <div class="flex items-center justify-between px-1 text-[12px]">
                <span v-if="note.isPinned" class="inline-flex items-center gap-1 font-medium text-apple-link">
                  <FontAwesomeIcon icon="thumbtack" class="h-3 w-3" aria-hidden="true" />
                  当前主页置顶
                </span>
                <span v-else class="text-faint">普通投稿</span>
                <button
                  type="button"
                  class="inline-flex h-7 items-center gap-1 rounded-full px-3 text-[11px] font-medium transition-colors disabled:opacity-40"
                  :class="
                    note.isPinned
                      ? 'border border-line bg-surface text-muted hover:border-danger/40 hover:text-danger'
                      : 'border border-apple-link/40 text-apple-link hover:bg-pujiang hover:text-white'
                  "
                  :disabled="pinBusy"
                  @click="setProfilePin(note.isPinned ? null : note.id)"
                >
                  {{ note.isPinned ? '取消主页置顶' : '设为个人主页置顶' }}
                </button>
              </div>
            </div>
          </div>
          <EmptyState
            v-else
            compact
            icon="images"
            :title="spaceSearch.trim() ? '没有匹配的作品' : '还没有发布作品'"
            :description="spaceSearch.trim() ? '换个关键词试试，或清空上方搜索词。' : '把你最近拍下的照片、短片或文字心得发布到交流论坛。'"
            action-label="发布第一篇作品"
            action-to="/share/new"
          />
        </section>

        <!-- TAB 3: 收藏（全部收藏帖子） -->
        <section v-else-if="activeTab === 'bookmarks'" class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
          <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
            <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">
              我的收藏 <span class="ml-1 text-[14px] font-normal tabular-nums text-faint">· {{ filteredBookmarks.length }}</span>
            </h2>
            <RouterLink to="/share" class="btn-secondary">逛逛论坛</RouterLink>
          </div>
          <div v-if="filteredBookmarks.length > 0" class="grid gap-4 sm:grid-cols-2">
            <NoteCard
              v-for="note in filteredBookmarks"
              :key="note.id"
              :note="note"
              :author="store.members.find((m) => m.id === note.authorId)"
            />
          </div>
          <EmptyState
            v-else
            compact
            icon="bookmark"
            :title="spaceSearch.trim() ? '没有匹配的收藏' : '还没有收藏主题'"
            description="在交流论坛浏览教程、成片或活动复盘时，点击收藏即可保存到这里。"
            action-label="去交流论坛"
            action-to="/share"
          />
        </section>

        <!-- TAB 4: 设备登记与管理 -->
        <section v-else-if="activeTab === 'equipment'" class="space-y-6">
          <div class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
            <div class="flex items-center justify-between gap-3 border-b border-line/70 pb-4">
              <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">已登记个人设备</h2>
              <span class="text-[12px] tabular-nums text-faint">共 {{ currentUser.equipmentModelIds.length }} 台</span>
            </div>

            <div v-if="currentUser.equipmentModelIds.length > 0" class="mt-4 grid gap-3 sm:grid-cols-2">
              <div
                v-for="id in currentUser.equipmentModelIds"
                :key="id"
                class="flex items-center gap-3 rounded-[var(--radius-md)] border border-line/70 bg-canvas p-3"
              >
                <span class="icon-slot-40 rounded-[var(--radius-sm)] bg-surface text-apple-link">
                  <FontAwesomeIcon icon="camera" class="h-4 w-4" aria-hidden="true" />
                </span>
                <div v-if="modelMap.get(id)" class="min-w-0 flex-1">
                  <p class="text-[11px] font-medium text-faint">
                    {{ modelMap.get(id)?.brand }} · {{ modelMap.get(id)?.category }}
                  </p>
                  <p class="mt-1 truncate text-[14px] font-semibold text-ink">{{ modelMap.get(id)?.model }}</p>
                </div>
                <div v-else class="min-w-0 flex-1">
                  <p class="text-[11px] font-medium text-faint">未收录设备</p>
                  <p class="mt-1 truncate text-[14px] font-semibold text-muted">该型号已从目录移除</p>
                </div>
                <button
                  type="button"
                  :aria-label="`移除${modelMap.get(id)?.model ?? ''}`"
                  class="icon-slot-32 rounded-full text-faint transition-colors hover:bg-blush hover:text-danger"
                  @click="removeEquipment(id)"
                >
                  <FontAwesomeIcon icon="trash-alt" class="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
            <div v-else class="mt-4 rounded-[var(--radius-md)] border border-dashed border-line bg-canvas px-4 py-8 text-center">
              <p class="text-[14px] text-muted">还没有登记个人拍摄设备</p>
              <p class="mt-1 text-[12px] text-faint">在下方按品牌、大类与型号添加你的主力机身或镜头。</p>
            </div>
          </div>

          <div class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
            <h3 class="text-[16px] font-semibold text-ink">添加新设备</h3>
            <p class="mt-1 text-[12px] text-faint">方便拍摄活动前统一核对器材配置（当前目录收录 {{ store.equipmentBrands.length }} 个品牌）。</p>
            <div class="mt-4 grid gap-4 sm:grid-cols-3">
              <label class="block">
                <span class="mb-2 block text-[12px] font-medium text-ink">品牌</span>
                <select v-model="brandId" aria-label="品牌" class="field-input" @change="categoryId = ''; modelId = ''">
                  <option value="">选择品牌</option>
                  <option v-for="brand in store.equipmentBrands" :key="brand.id" :value="brand.id">{{ brand.name }}</option>
                </select>
              </label>
              <label class="block">
                <span class="mb-2 block text-[12px] font-medium text-ink">设备大类</span>
                <select v-model="categoryId" :disabled="!selectedBrand" aria-label="设备大类" class="field-input" @change="modelId = ''">
                  <option value="">{{ selectedBrand ? '选择设备大类' : '请先选品牌' }}</option>
                  <option v-for="category in selectedBrand?.categories ?? []" :key="category.id" :value="category.id">{{ category.name }}</option>
                </select>
              </label>
              <label class="block">
                <span class="mb-2 block text-[12px] font-medium text-ink">具体型号</span>
                <select v-model="modelId" :disabled="!selectedCategory" aria-label="具体型号" class="field-input">
                  <option value="">{{ selectedCategory ? '选择具体型号' : '请先选大类' }}</option>
                  <option v-for="model in selectedCategory?.models ?? []" :key="model.id" :value="model.id">{{ model.name }}</option>
                </select>
              </label>
            </div>
            <div class="mt-4 flex justify-end">
              <button type="button" class="btn-primary" :disabled="!modelId" @click="addEquipment">
                <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
                添加到我的设备
              </button>
            </div>
          </div>
        </section>

        <!-- TAB 5: 储存卡管理 -->
        <section v-else-if="activeTab === 'cards'" class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">
              我的储存卡 <span class="ml-1 text-[14px] font-normal tabular-nums text-faint">· {{ currentCards.length }}</span>
            </h2>
            <button type="button" class="btn-primary" @click="openCardModal">
              <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
              添加储存卡
            </button>
          </div>

          <div v-if="currentCards.length === 0" class="mt-6">
            <EmptyState
              compact
              icon="sd-card"
              title="还没有登记储存卡"
              description="上传储存卡正面照片并标注容量，拍摄活动后拷卡核对更清晰。"
              action-label="添加第一张储存卡"
              @action="openCardModal"
            />
          </div>
          <template v-else>
            <div class="mt-4 flex flex-wrap items-center gap-2">
              <button
                v-for="filter in [{ id: 'all', label: '全部' }, { id: 'SD', label: 'SD 卡' }, { id: 'TF', label: 'TF 卡' }]"
                :key="filter.id"
                type="button"
                class="tag-control"
                :class="cardFilter === filter.id ? 'tag-control-active' : ''"
                @click="cardFilter = filter.id as 'all' | CardType"
              >
                {{ filter.label }}
              </button>
            </div>
            <div v-if="filteredCards.length > 0" class="mt-4 grid gap-4 sm:grid-cols-2">
              <article
                v-for="card in filteredCards"
                :key="card.id"
                class="overflow-hidden rounded-[var(--radius-md)] border border-line/70 bg-canvas"
              >
                <button
                  v-if="card.frontImage"
                  type="button"
                  class="block w-full cursor-zoom-in"
                  :aria-label="`放大查看 ${card.label} 正面照片`"
                  @click="openLightbox(card.frontImage, 0, `${card.label} (${card.capacity})`)"
                >
                  <img :src="card.frontImage" :alt="`${card.label}正面照片`" class="aspect-[16/10] w-full object-cover transition duration-300 hover:opacity-90" />
                </button>
                <div v-else class="flex aspect-[16/10] items-center justify-center bg-[#1D1D1F] text-white/45">
                  <FontAwesomeIcon icon="sd-card" class="h-8 w-8" />
                </div>
                <div class="bg-surface p-4">
                  <div class="flex items-start justify-between gap-2">
                    <div class="min-w-0">
                      <p class="truncate text-[14px] font-semibold text-ink">{{ card.label }}</p>
                      <p class="mt-1 text-[12px] text-faint">{{ card.capacity }} · {{ currentUser.name }}</p>
                    </div>
                    <span class="rounded-full bg-canvas px-2 py-0.5 text-[11px] font-semibold text-apple-link">{{ card.type }}</span>
                  </div>
                  <div class="mt-3 flex items-center justify-between gap-2 border-t border-line/60 pt-3 text-[12px]">
                    <span class="truncate text-faint">{{ linkedActivityByCard.get(card.id) ? `已关联：${linkedActivityByCard.get(card.id)}` : '暂未关联活动' }}</span>
                    <button type="button" class="shrink-0 font-medium text-faint hover:text-danger" @click="removeCard(card.id)">移除</button>
                  </div>
                </div>
              </article>
            </div>
            <div v-else class="mt-4 rounded-[var(--radius-md)] border border-dashed border-line bg-canvas px-4 py-8 text-center">
              <p class="text-[13px] text-muted">当前分类下还没有储存卡</p>
              <button type="button" class="apple-link mt-2 text-[12px]" @click="cardFilter = 'all'">查看全部储存卡</button>
            </div>
          </template>
        </section>

        <!-- TAB 6: 账号设置 -->
        <section v-else class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6">
          <h2 class="text-[18px] font-semibold tracking-[-0.02em] text-ink">空间与账号设置</h2>
          <div class="mt-4 divide-y divide-line/60">
            <div class="flex items-center justify-between gap-4 py-4">
              <div>
                <p class="text-[14px] font-medium text-ink">个人头像</p>
                <p class="mt-1 text-[12px] text-faint">支持 JPG / PNG，自动压缩裁剪。</p>
              </div>
              <button type="button" class="btn-secondary" @click="avatarInput?.click()">更换头像</button>
            </div>
            <div class="flex flex-col gap-3 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
              <div class="min-w-0">
                <p class="text-[14px] font-medium text-ink">空间头图</p>
                <p class="mt-1 text-[12px] text-faint">
                  当前使用「{{ currentBanner.label }}」，支持上传自定义图片或选择 4 套校园实景。
                </p>
                <p v-if="bannerError" class="mt-1 text-[12px] text-danger">{{ bannerError }}</p>
              </div>
              <div class="flex shrink-0 flex-wrap items-center gap-2">
                <button
                  type="button"
                  class="btn-primary min-h-[36px] px-3.5 text-[13px]"
                  :disabled="bannerBusy"
                  @click="bannerInput?.click()"
                >
                  <FontAwesomeIcon icon="cloud-upload-alt" class="h-3.5 w-3.5" aria-hidden="true" />
                  {{ bannerBusy ? '上传中…' : '上传图片' }}
                </button>
                <button
                  type="button"
                  class="btn-secondary min-h-[36px] px-3.5 text-[13px]"
                  :disabled="bannerBusy"
                  @click="openBannerModal"
                >
                  更换头图
                </button>
              </div>
            </div>
            <div class="flex items-center justify-between gap-4 py-4">
              <div>
                <p class="text-[14px] font-medium text-ink">个人简介与公告</p>
                <p class="mt-1 text-[12px] text-faint">{{ currentUser.bio || '尚未填写个人简介' }}</p>
              </div>
              <button type="button" class="btn-secondary" @click="openBio">编辑</button>
            </div>
            <div class="flex items-center justify-between gap-4 py-4">
              <div>
                <p class="text-[14px] font-medium text-ink">所属届数</p>
                <p class="mt-1 text-[12px] text-faint">当前为 {{ currentUser.cohort }} 届</p>
              </div>
              <button type="button" class="btn-secondary" @click="openCohort">调整届数</button>
            </div>
            <div class="flex items-center justify-between gap-4 py-4">
              <div>
                <p class="text-[14px] font-medium text-ink">登录密码</p>
                <p class="mt-1 text-[12px] text-faint">定期更新密码以保障账号安全。</p>
              </div>
              <button type="button" class="btn-secondary" @click="openPwdModal">修改密码</button>
            </div>
            <div class="flex items-center justify-between gap-4 pt-4">
              <div>
                <p class="text-[14px] font-medium text-danger">退出登录</p>
                <p class="mt-1 text-[12px] text-faint">退出当前台员账号会话。</p>
              </div>
              <button type="button" class="btn-secondary !border-danger/30 !text-danger hover:!bg-blush" @click="logout">退出账号</button>
            </div>
          </div>
        </section>
      </div>

      <!-- ===================== 右侧边栏（对标参考图 4 张右侧功能卡） ===================== -->
      <aside class="space-y-4">
        <!-- 卡片 1：YMTV 台员认证 / 管理后台入口卡 -->
        <RouterLink
          :to="store.isAdmin ? '/admin' : '/about'"
          class="block rounded-[var(--radius-lg)] border border-line/70 bg-surface p-4 text-center transition-colors hover:border-ink/30"
        >
          <p class="inline-flex items-center justify-center gap-1.5 text-[14px] font-semibold text-ink">
            <FontAwesomeIcon icon="user-shield" class="h-3.5 w-3.5 text-apple-link" aria-hidden="true" />
            {{ store.isAdmin ? '进入 YMTV 运营管理后台' : '育明电视台 · 认证在册台员' }}
            <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5 text-faint" aria-hidden="true" />
          </p>
          <p class="mt-1 text-[12px] text-faint">
            {{ store.isAdmin ? '管理成员、活动排班、器材库与轮播' : `${currentUser.cohort} 届 · ${positions.join(' / ')}` }}
          </p>
        </RouterLink>

        <!-- 卡片 2：创作中心（对标参考图 创作中心 > + 2×2 快捷入口） -->
        <div class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-4">
          <div class="text-center">
            <RouterLink to="/share" class="inline-flex items-center gap-1.5 text-[14px] font-semibold text-apple-link hover:underline">
              <FontAwesomeIcon icon="feather-alt" class="h-3.5 w-3.5" aria-hidden="true" />
              创作中心
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" aria-hidden="true" />
            </RouterLink>
          </div>

          <div class="mt-4 grid grid-cols-2 gap-2">
            <RouterLink
              to="/share/new"
              class="inline-flex h-10 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] border border-line/70 bg-canvas px-2 text-[12px] font-medium text-ink transition-colors hover:border-ink/30"
            >
              <FontAwesomeIcon icon="cloud-upload-alt" class="h-3.5 w-3.5 text-apple-link" aria-hidden="true" />
              图文 / 视频
            </RouterLink>
            <RouterLink
              to="/share/new?mode=text"
              class="inline-flex h-10 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] border border-line/70 bg-canvas px-2 text-[12px] font-medium text-ink transition-colors hover:border-ink/30"
            >
              <FontAwesomeIcon icon="pen-nib" class="h-3.5 w-3.5 text-apple-link" aria-hidden="true" />
              纯文字投稿
            </RouterLink>
            <RouterLink
              to="/activities"
              class="inline-flex h-10 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] bg-ink px-2 text-[12px] font-medium text-ink-inverse transition-opacity hover:opacity-90"
            >
              <FontAwesomeIcon icon="calendar-alt" class="h-3.5 w-3.5" aria-hidden="true" />
              活动排班
            </RouterLink>
            <RouterLink
              to="/gear"
              class="inline-flex h-10 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] bg-pujiang px-2 text-[12px] font-medium text-white transition-colors hover:bg-pujiang-light"
            >
              <FontAwesomeIcon icon="toolbox" class="h-3.5 w-3.5" aria-hidden="true" />
              器材借用
            </RouterLink>
          </div>
        </div>

        <!-- 卡片 3：公告 / 个人简介卡（对标参考图 公告 模块） -->
        <div class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-4">
          <div class="flex items-center justify-between gap-2 border-b border-line/60 pb-3">
            <h2 class="text-[14px] font-semibold text-ink">公告</h2>
            <button type="button" class="text-[12px] text-faint transition-colors hover:text-apple-link" @click="openBio">
              编辑
            </button>
          </div>
          <button
            type="button"
            class="mt-3 block min-h-[72px] w-full rounded-[var(--radius-sm)] bg-canvas p-3 text-left text-[13px] leading-6 transition-colors hover:bg-mist/70"
            :class="currentUser.bio ? 'text-muted' : 'text-faint'"
            @click="openBio"
          >
            {{ currentUser.bio || '编辑我的空间公告与个人简介…' }}
          </button>
        </div>

        <!-- 卡片 4：个人资料卡（对标参考图底部 个人资料 + 编辑 >） -->
        <div class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-4">
          <div class="flex items-center justify-between gap-2 border-b border-line/60 pb-3">
            <h2 class="text-[14px] font-semibold text-ink">个人资料</h2>
            <button type="button" class="inline-flex items-center gap-1 text-[12px] text-faint transition-colors hover:text-apple-link" @click="switchTab('settings')">
              编辑
              <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" aria-hidden="true" />
            </button>
          </div>

          <dl class="mt-3 space-y-3 text-[13px]">
            <div class="inline-icon-row w-full text-muted">
              <span class="inline-icon-box text-faint">
                <FontAwesomeIcon icon="id-card" class="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <span class="tabular-nums">学号 {{ currentUser.studentId }}</span>
            </div>
            <div class="inline-icon-row w-full text-muted">
              <span class="inline-icon-box text-faint">
                <FontAwesomeIcon icon="user-graduate" class="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <div class="flex flex-1 items-center justify-between gap-2">
                <span>{{ currentUser.cohort }} 届 · {{ currentUser.direction }}</span>
                <button type="button" class="shrink-0 text-[12px] text-apple-link hover:underline" @click="openCohort">调整</button>
              </div>
            </div>
            <div class="inline-icon-row w-full text-muted">
              <span class="inline-icon-box text-faint">
                <FontAwesomeIcon icon="camera" class="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <button type="button" class="text-left hover:text-apple-link" @click="switchTab('equipment')">
                已登记 {{ currentUser.equipmentModelIds.length }} 台设备
              </button>
            </div>
            <div class="inline-icon-row w-full text-muted">
              <span class="inline-icon-box text-faint">
                <FontAwesomeIcon icon="sd-card" class="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <button type="button" class="text-left hover:text-apple-link" @click="switchTab('cards')">
                已登记 {{ currentCards.length }} 张储存卡
              </button>
            </div>
          </dl>

          <div class="mt-4 flex items-center justify-between border-t border-line/60 pt-3 text-[12px]">
            <button type="button" class="inline-flex items-center gap-1.5 text-muted hover:text-ink" @click="openPwdModal">
              <FontAwesomeIcon icon="key" class="h-3 w-3" aria-hidden="true" />
              修改密码
            </button>
            <button type="button" class="inline-flex items-center gap-1.5 text-faint hover:text-danger" @click="logout">
              <FontAwesomeIcon icon="sign-out-alt" class="h-3 w-3" aria-hidden="true" />
              退出登录
            </button>
          </div>
        </div>
      </aside>
    </div>

    <!-- 弹窗 1：调整届数 -->
    <AppModal :open="cohortOpen" title="调整届数" description="选择你所属的届数，保存后会同步到个人空间。" width-class="max-w-sm" @close="cohortOpen = false">
      <div class="rounded-[var(--radius-md)] border border-line bg-canvas px-4 py-4">
        <WheelColumn label="届数" :values="COHORTS" :value="draftCohort" unit="届" @update:value="draftCohort = Number($event)" />
      </div>
      <div class="mt-6 flex justify-end gap-3">
        <button type="button" class="btn-secondary" @click="cohortOpen = false">取消</button>
        <button type="button" class="btn-primary" @click="saveCohort">保存届数</button>
      </div>
    </AppModal>

    <!-- 弹窗 2：编辑个人公告 / 简介 -->
    <AppModal :open="bioOpen" title="编辑个人公告与简介" description="内容将展示在空间顶部签名、右侧公告栏及帖子作者信息中。" width-class="max-w-lg" @close="bioOpen = false">
      <label class="block">
        <span class="mb-2 flex items-center justify-between text-[12px] font-medium text-ink">
          个人简介 / 空间公告
          <span class="font-normal tabular-nums text-faint">{{ draftBio.length }} / 200</span>
        </span>
        <textarea v-model="draftBio" rows="5" maxlength="200" placeholder="介绍一下你自己、喜欢的拍摄方向或空间公告。" class="field-input resize-none leading-6" />
      </label>
      <p v-if="bioError" class="mt-3 text-[12px] text-danger">{{ bioError }}</p>
      <div class="mt-6 flex justify-end gap-3">
        <button type="button" class="btn-secondary" @click="bioOpen = false">取消</button>
        <button type="button" class="btn-primary" @click="saveBio">保存简介</button>
      </div>
    </AppModal>

    <!-- 弹窗 3：修改登录密码 -->
    <AppModal :open="pwdOpen" title="修改登录密码" description="修改后立即生效，请妥善保管新密码。" width-class="max-w-md" @close="pwdOpen = false">
      <form class="space-y-4" @submit.prevent="savePassword">
        <label class="block">
          <span class="mb-2 block text-[12px] font-medium text-ink">当前密码</span>
          <input v-model="oldPassword" type="password" autocomplete="current-password" class="field-input" />
        </label>
        <label class="block">
          <span class="mb-2 block text-[12px] font-medium text-ink">新密码（至少 6 位）</span>
          <input v-model="newPassword" type="password" autocomplete="new-password" minlength="6" class="field-input" />
        </label>
        <label class="block">
          <span class="mb-2 block text-[12px] font-medium text-ink">确认新密码</span>
          <input v-model="confirmNewPassword" type="password" autocomplete="new-password" minlength="6" class="field-input" />
        </label>
        <p v-if="pwdError" class="text-[12px] text-danger">{{ pwdError }}</p>
        <p v-if="pwdSuccess" class="text-[12px] text-apple-link">{{ pwdSuccess }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="pwdOpen = false">关闭</button>
          <button type="submit" class="btn-primary" :disabled="pwdBusy">{{ pwdBusy ? '保存中…' : '确认修改' }}</button>
        </div>
      </form>
    </AppModal>

    <!-- 弹窗 4：添加储存卡 -->
    <AppModal :open="cardOpen" title="添加储存卡" description="上传储存卡正面照片并填写容量，方便在活动拍摄后核对。" @close="cardOpen = false">
      <div class="space-y-4">
        <div>
          <span class="mb-2 block text-[12px] font-medium text-ink">卡片类型</span>
          <div class="grid grid-cols-2 gap-2">
            <button
              v-for="type in ['SD', 'TF']"
              :key="type"
              type="button"
              class="h-10 rounded-[var(--radius-md)] border text-[14px] font-medium transition-colors"
              :class="cardType === type ? 'border-pujiang bg-pujiang text-white' : 'border-line bg-surface text-muted hover:border-pujiang/40'"
              @click="cardType = type as CardType"
            >
              {{ type }} 卡
            </button>
          </div>
        </div>
        <label class="block">
          <span class="mb-2 block text-[12px] font-medium text-ink">卡片备注（选填）</span>
          <input v-model="cardLabel" type="text" maxlength="30" placeholder="例如：活动跟拍 SD-A" class="field-input" />
        </label>
        <label class="block">
          <span class="mb-2 block text-[12px] font-medium text-ink">容量</span>
          <input v-model="cardCapacity" type="text" maxlength="16" placeholder="例如：128GB" class="field-input" @input="cardError = ''" />
        </label>
        <div>
          <span class="mb-2 block text-[12px] font-medium text-ink">正面照片</span>
          <input ref="cardImageInput" type="file" accept="image/*" class="sr-only" aria-label="上传储存卡正面照片" @change="handleCardImage" />
          <div v-if="cardPreview" class="relative overflow-hidden rounded-[var(--radius-md)] border border-line">
            <img :src="cardPreview" alt="储存卡正面照片预览" class="aspect-[16/10] w-full object-cover" />
            <button
              type="button"
              class="icon-slot-32 absolute right-2 top-2 rounded-full bg-black/75 text-white hover:bg-danger"
              aria-label="移除照片"
              @click="clearCardPreview(); cardImageFile = null"
            >
              <FontAwesomeIcon icon="times" class="h-3.5 w-3.5" />
            </button>
          </div>
          <button
            v-else
            type="button"
            class="flex w-full flex-col items-center justify-center rounded-[var(--radius-md)] border border-dashed border-line bg-canvas px-4 py-8 text-center transition-colors hover:border-pujiang/50 hover:bg-mist/60"
            @click="cardImageInput?.click()"
          >
            <FontAwesomeIcon icon="cloud-upload-alt" class="h-5 w-5 text-apple-link" />
            <span class="mt-2 text-[13px] font-medium text-ink">{{ cardBusy ? '正在处理图片…' : '上传储存卡正面照片' }}</span>
            <span class="mt-1 text-[11px] text-faint">支持 JPG、PNG</span>
          </button>
        </div>
        <p v-if="cardError" class="text-[12px] text-danger">{{ cardError }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="cardOpen = false">取消</button>
          <button type="button" class="btn-primary" :disabled="cardBusy" @click="saveCard">保存储存卡</button>
        </div>
      </div>
    </AppModal>
    <!-- 弹窗 5：选择个人主页置顶作品 -->
    <AppModal
      :open="pinPickerOpen"
      title="设置个人主页置顶作品"
      description="仅展示在你个人空间主页顶部，不影响公共论坛排序。"
      width-class="max-w-lg"
      @close="pinPickerOpen = false"
    >
      <div v-if="notes.length > 0" class="max-h-[56vh] space-y-2 overflow-y-auto pr-1">
        <div
          v-for="item in notes"
          :key="item.id"
          class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] border p-3"
          :class="item.isPinned ? 'border-pujiang bg-pujiang/5' : 'border-line/70 bg-canvas'"
        >
          <div class="min-w-0 flex-1">
            <p class="truncate text-[14px] font-semibold text-ink">{{ item.title }}</p>
            <p class="mt-1 text-[12px] text-faint">
              {{ item.board }} · {{ formatShortDate(item.publishedAt.slice(0, 10)) }} · {{ item.likeCount }} 赞
            </p>
          </div>
          <button
            type="button"
            class="shrink-0"
            :class="item.isPinned ? 'btn-secondary min-h-[32px] px-3 text-[12px]' : 'btn-primary min-h-[32px] px-3 text-[12px]'"
            :disabled="pinBusy"
            @click="setProfilePin(item.isPinned ? null : item.id)"
          >
            {{ item.isPinned ? '取消置顶' : '设为置顶' }}
          </button>
        </div>
      </div>
      <p v-else class="py-8 text-center text-[13px] text-faint">还没有可置顶的作品</p>
    </AppModal>

    <!-- 弹窗 6：更换空间头图（自定义上传 + 4 套校园实景预设） -->
    <AppModal
      :open="bannerModalOpen"
      title="更换空间头图"
      description="支持上传自己的横版照片作为空间封面，也可从内置校园实景中快速选择。"
      width-class="max-w-xl"
      @close="bannerModalOpen = false"
    >
      <div class="space-y-5">
        <div>
          <div class="mb-2 flex items-center justify-between text-[12px]">
            <span class="font-medium text-ink">当前头图预览</span>
            <span class="text-faint">{{ currentBanner.label }}</span>
          </div>
          <div class="relative aspect-[16/5] w-full overflow-hidden rounded-[var(--radius-md)] border border-line bg-black">
            <img
              :src="currentBanner.src"
              :alt="currentBanner.label"
              class="h-full w-full object-cover"
            />
            <div class="pointer-events-none absolute inset-0 bg-black/30" />
            <span class="absolute bottom-2.5 left-3 rounded-full bg-black/55 px-2.5 py-0.5 text-[11px] font-medium text-white">
              {{ currentBanner.isCustom ? '自定义上传' : currentBanner.label }}
            </span>
          </div>
        </div>

        <button
          type="button"
          class="flex w-full items-center justify-center gap-2.5 rounded-[var(--radius-md)] border border-dashed border-pujiang/45 bg-canvas px-4 py-4 text-center transition-colors hover:border-pujiang hover:bg-mist/60 disabled:opacity-50"
          :disabled="bannerBusy"
          @click="bannerInput?.click()"
        >
          <FontAwesomeIcon icon="cloud-upload-alt" class="h-4 w-4 text-apple-link" aria-hidden="true" />
          <div class="text-left">
            <p class="text-[13px] font-semibold text-ink">
              {{ bannerBusy ? '正在压缩并上传图片…' : '上传自定义图片' }}
            </p>
            <p class="mt-0.5 text-[11px] text-faint">支持 JPG / PNG / WebP，推荐横版宽图（如 1920×400），自动压缩保存</p>
          </div>
        </button>

        <p v-if="bannerError" role="alert" class="text-[12px] text-danger">{{ bannerError }}</p>

        <div>
          <p class="mb-2 text-[12px] font-medium text-ink">校园实景预设</p>
          <div class="grid grid-cols-2 gap-2.5">
            <button
              v-for="(preset, idx) in BANNER_PRESETS"
              :key="preset.src"
              type="button"
              :disabled="bannerBusy"
              class="group relative aspect-[16/7] overflow-hidden rounded-[var(--radius-md)] border text-left transition-all disabled:opacity-50"
              :class="
                currentBanner.src === preset.src
                  ? 'border-pujiang ring-2 ring-pujiang/40'
                  : 'border-line hover:border-ink/40'
              "
              @click="selectBannerPreset(idx)"
            >
              <img :src="preset.src" :alt="preset.label" class="h-full w-full object-cover" loading="lazy" />
              <div class="pointer-events-none absolute inset-0 bg-black/40 transition-opacity group-hover:bg-black/25" />
              <span class="absolute bottom-2 left-2.5 text-[12px] font-medium text-white">
                {{ preset.label }}
              </span>
              <span
                v-if="currentBanner.src === preset.src"
                class="absolute right-2 top-2 inline-flex h-5 w-5 items-center justify-center rounded-full bg-pujiang text-white"
              >
                <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" aria-hidden="true" />
              </span>
            </button>
          </div>
        </div>
      </div>
    </AppModal>

    <!-- 弹窗 7：头像 / 空间头图交互式裁剪框 -->
    <ImageCropperModal
      :open="cropperOpen"
      :file="cropperFile"
      :aspect-ratio="cropperMode === 'avatar' ? 1 : 16 / 5"
      :shape="cropperMode === 'avatar' ? 'circle' : 'rect'"
      :title="cropperMode === 'avatar' ? '裁剪个人头像' : '裁剪空间头图'"
      :output-width="cropperMode === 'avatar' ? 480 : 1920"
      @close="closeCropper"
      @confirm="handleCropConfirm"
    />
  </div>
</template>
