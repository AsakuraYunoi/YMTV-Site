<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useToast } from '../../composables/useToast'
import { useAppStore } from '../../stores/app'
import { useActionFeedback } from '../../composables/useActionFeedback'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSelect from '../../components/admin/AdminSelect.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import AdminActionButton, { type ActionButtonState } from '../../components/admin/AdminActionButton.vue'
import AdminEmpty from '../../components/admin/AdminEmpty.vue'
import AppModal from '../../components/AppModal.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import LivePhotoViewer from '../../components/LivePhotoViewer.vue'
import { formatShortDate } from '../../lib/constants'
import { extractMotionPhotoFromJpeg } from '../../lib/livePhoto'
import { compressImageFile, createVideoPosterFile, formatFileSize, readVideoDuration } from '../../lib/media'
import type { ForumBoardDef, MediaType, NoteSummary } from '../../types'

type ComposeMode = 'text' | 'media'
type ComposeMediaKind = 'image' | 'video' | 'live'

usePageMeta(
  '交流论坛管理',
  '管理育明电视台 YMTV 交流论坛主题，支持超级管理员发布新主题、管理讨论板块与内容标签。'
)

const store = useAppStore()
const toast = useToast()
const feedback = useActionFeedback()
const composeState = ref<ActionButtonState>('idle')
const taxonomyState = ref<ActionButtonState>('idle')

const search = ref('')
const board = ref('全部')
const category = ref('全部')
const page = ref(1)
const pageSize = 15
const notes = ref<NoteSummary[]>([])
const total = ref(0)
const loading = ref(false)
const busyId = ref('')

// 发布新主题弹窗状态
const composeOpen = ref(false)
const composeMode = ref<ComposeMode>('text')
const composeTitle = ref('')
const composeBoard = ref('公告与版规')
const composeCategory = ref('')
const composeActivityId = ref('')
const composeExternalVideoUrl = ref('')
const composeContent = ref('')
const composeError = ref('')
const composeSaving = ref(false)

const mediaInputRef = ref<HTMLInputElement | null>(null)
const coverInputRef = ref<HTMLInputElement | null>(null)
const motionInputRef = ref<HTMLInputElement | null>(null)
const composeMediaKind = ref<ComposeMediaKind>('image')
const coverFile = ref<File | null>(null)
const coverPreview = ref('')
const coverIsAutoFirstFrame = ref(false)
const imageItems = ref<{ file: File; previewUrl: string }[]>([])
const videoFile = ref<File | null>(null)
const videoPreview = ref('')
const autoExtractedLive = ref(false)

// 板块与标签管理弹窗状态
const taxonomyOpen = ref(false)
const draftBoards = ref<ForumBoardDef[]>([])
const draftCategories = ref<string[]>([])
const newBoardName = ref('')
const newBoardDesc = ref('')
const newCategoryName = ref('')
const taxonomyError = ref('')
const taxonomySaving = ref(false)

const sortedActivities = computed(() =>
  [...store.activities].sort((a, b) => b.date.localeCompare(a.date))
)

async function loadNotes() {
  loading.value = true
  try {
    const res = await store.fetchNotes({
      board: board.value,
      category: category.value,
      q: search.value.trim() || undefined,
      sort: 'newest',
      page: page.value,
      pageSize
    })
    notes.value = res.items
    total.value = res.total
  } finally {
    loading.value = false
  }
}

watch([board, category], () => {
  page.value = 1
  void loadNotes()
})
watch(page, () => void loadNotes(), { immediate: true })

function clearMediaPreviews() {
  imageItems.value.forEach((item) => URL.revokeObjectURL(item.previewUrl))
  imageItems.value = []
  if (coverPreview.value) URL.revokeObjectURL(coverPreview.value)
  coverPreview.value = ''
  if (videoPreview.value) URL.revokeObjectURL(videoPreview.value)
  videoPreview.value = ''
}

function removeComposeImage(index: number) {
  const removed = imageItems.value.splice(index, 1)
  removed.forEach((item) => URL.revokeObjectURL(item.previewUrl))
  if (imageItems.value.length > 0) {
    coverFile.value = imageItems.value[0].file
    coverPreview.value = imageItems.value[0].previewUrl
  } else {
    coverFile.value = null
    coverPreview.value = ''
  }
}

function openComposeModal(initialMode: ComposeMode = 'text') {
  clearMediaPreviews()
  composeMode.value = initialMode
  composeTitle.value = ''
  composeBoard.value = store.forumBoardNames[0] ?? '公告与版规'
  composeCategory.value = store.forumCategories[0] ?? ''
  composeActivityId.value = ''
  composeExternalVideoUrl.value = ''
  composeContent.value = ''
  composeMediaKind.value = 'image'
  coverFile.value = null
  videoFile.value = null
  coverIsAutoFirstFrame.value = false
  autoExtractedLive.value = false
  composeError.value = ''
  composeState.value = 'idle'
  composeOpen.value = true
}

async function handleComposeMedia(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const files = Array.from(inputEl.files ?? [])
  if (files.length === 0) return
  const first = files[0]
  const allImages = files.every((f) => f.type.startsWith('image/'))
  const hasVideo = files.some((f) => f.type.startsWith('video/'))
  if (!allImages && !first.type.startsWith('video/')) {
    composeError.value = '请选择图片或视频文件（多选时请全部选择图片）。'
    inputEl.value = ''
    return
  }
  if (hasVideo && files.length > 1) {
    composeError.value = '视频与图片暂不支持混合多选。'
    inputEl.value = ''
    return
  }
  if (first.type.startsWith('video/') && first.size > 50 * 1024 * 1024) {
    composeError.value = '视频文件请控制在 50 MB 以内。'
    inputEl.value = ''
    return
  }
  composeError.value = ''
  clearMediaPreviews()
  if (allImages) {
    if (files.length === 1) {
      const extracted = await extractMotionPhotoFromJpeg(first).catch(() => null)
      if (extracted) {
        composeMediaKind.value = 'live'
        coverFile.value = extracted.coverFile
        coverPreview.value = URL.createObjectURL(extracted.coverFile)
        videoFile.value = extracted.videoFile
        videoPreview.value = URL.createObjectURL(extracted.videoFile)
        coverIsAutoFirstFrame.value = false
        autoExtractedLive.value = true
      } else {
        composeMediaKind.value = 'image'
        const previewUrl = URL.createObjectURL(first)
        imageItems.value = [{ file: first, previewUrl }]
        coverFile.value = first
        coverPreview.value = previewUrl
        videoFile.value = null
        coverIsAutoFirstFrame.value = false
        autoExtractedLive.value = false
      }
    } else {
      composeMediaKind.value = 'image'
      const picked = files.slice(0, 9)
      imageItems.value = picked.map((file) => ({ file, previewUrl: URL.createObjectURL(file) }))
      coverFile.value = imageItems.value[0].file
      coverPreview.value = imageItems.value[0].previewUrl
      videoFile.value = null
      coverIsAutoFirstFrame.value = false
      autoExtractedLive.value = false
    }
  } else {
    videoFile.value = first
    videoPreview.value = URL.createObjectURL(first)
    autoExtractedLive.value = false
    const [duration, firstFrame] = await Promise.all([
      readVideoDuration(first),
      createVideoPosterFile(first, true).catch(() => null)
    ])
    if (firstFrame) {
      coverFile.value = firstFrame
      coverPreview.value = URL.createObjectURL(firstFrame)
      coverIsAutoFirstFrame.value = true
    } else {
      coverFile.value = null
      coverIsAutoFirstFrame.value = false
    }
    composeMediaKind.value = duration > 0 && duration <= 8 ? 'live' : 'video'
  }
  inputEl.value = ''
}

function handleComposeCover(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const selected = inputEl.files?.[0]
  if (!selected || !selected.type.startsWith('image/')) return
  if (coverPreview.value) URL.revokeObjectURL(coverPreview.value)
  coverFile.value = selected
  coverPreview.value = URL.createObjectURL(selected)
  coverIsAutoFirstFrame.value = false
  inputEl.value = ''
}

function handleComposeMotionVideo(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const selected = inputEl.files?.[0]
  if (!selected || !selected.type.startsWith('video/')) return
  if (selected.size > 25 * 1024 * 1024) {
    composeError.value = '实况动态视频请控制在 25 MB 以内。'
    inputEl.value = ''
    return
  }
  if (videoPreview.value) URL.revokeObjectURL(videoPreview.value)
  videoFile.value = selected
  videoPreview.value = URL.createObjectURL(selected)
  composeMediaKind.value = 'live'
  autoExtractedLive.value = false
  composeError.value = ''
  inputEl.value = ''
}

async function submitCompose() {
  composeError.value = ''
  if (composeMode.value === 'text' && !composeTitle.value.trim() && !composeContent.value.trim()) {
    composeError.value = '纯文字主题请至少填写标题或正文。'
    return
  }
  if (!composeBoard.value) {
    composeError.value = '请选择发布板块。'
    return
  }
  if (!composeCategory.value) {
    composeError.value = '请选择内容标签。'
    return
  }
  if (composeMode.value === 'media' && imageItems.value.length === 0 && !coverFile.value && !videoFile.value) {
    composeError.value = '请上传图片、实况照片或视频文件。'
    return
  }
  const trimmedExt = composeExternalVideoUrl.value.trim()
  if (trimmedExt && !/^https?:\/\//i.test(trimmedExt)) {
    composeError.value = '外链视频地址需以 http:// 或 https:// 开头。'
    return
  }

  composeSaving.value = true
  composeState.value = 'loading'
  try {
    let mediaType: MediaType = 'text'
    let mediaSrc = ''
    let mediaUrls: string[] | undefined
    let poster = ''

    if (composeMode.value === 'media') {
      if (composeMediaKind.value === 'live' && videoFile.value) {
        mediaType = 'live'
        let posterSource = coverFile.value
        if (!posterSource) {
          posterSource = await createVideoPosterFile(videoFile.value, true).catch(() => null)
        }
        poster = posterSource
          ? await store.upload(await compressImageFile(posterSource, 1600, 0.86))
          : '/api/site-resource/assets/note-clouds.webp'
        mediaSrc = await store.upload(videoFile.value)
      } else if (composeMediaKind.value === 'video' && videoFile.value) {
        mediaType = 'video'
        mediaSrc = await store.upload(videoFile.value)
        let posterSource = coverFile.value
        if (!posterSource) {
          posterSource = await createVideoPosterFile(videoFile.value, true).catch(() => null)
        }
        poster = posterSource
          ? await store.upload(await compressImageFile(posterSource, 1600, 0.84))
          : '/api/site-resource/assets/note-clouds.webp'
      } else if (imageItems.value.length > 0) {
        mediaType = 'image'
        const uploaded: string[] = []
        for (const item of imageItems.value) {
          const compressed = await compressImageFile(item.file, 1600, 0.84)
          uploaded.push(await store.upload(compressed))
        }
        mediaUrls = uploaded
        mediaSrc = uploaded[0]
        poster = uploaded[0]
      } else if (coverFile.value) {
        mediaType = 'image'
        const compressed = await compressImageFile(coverFile.value, 1600, 0.84)
        mediaSrc = await store.upload(compressed)
        mediaUrls = [mediaSrc]
        poster = mediaSrc
      }
    }

    await store.createNote({
      title: composeTitle.value.trim(),
      board: composeBoard.value,
      category: composeCategory.value,
      content: composeContent.value.trim(),
      mediaType,
      mediaSrc,
      mediaUrls,
      poster,
      activityId: composeActivityId.value || null,
      externalVideoUrl: trimmedExt || null
    })

    composeState.value = 'success'
    page.value = 1
    await loadNotes()
    toast.success('新主题已发布到交流论坛')
    await feedback.sleep(560)
    composeOpen.value = false
    clearMediaPreviews()
    composeState.value = 'idle'
  } catch (caught) {
    composeState.value = 'error'
    composeError.value = caught instanceof Error ? caught.message : '主题发布失败。'
    await feedback.sleep(1400)
    composeState.value = 'idle'
  } finally {
    composeSaving.value = false
  }
}

function openTaxonomyModal() {
  draftBoards.value = store.forumBoards.map((item) => ({ ...item }))
  draftCategories.value = [...store.forumCategories]
  newBoardName.value = ''
  newBoardDesc.value = ''
  newCategoryName.value = ''
  taxonomyError.value = ''
  taxonomyState.value = 'idle'
  taxonomyOpen.value = true
}

function addDraftBoard() {
  const name = newBoardName.value.trim()
  const description = newBoardDesc.value.trim()
  if (!name) {
    taxonomyError.value = '请填写新板块名称。'
    return
  }
  if (draftBoards.value.some((item) => item.name === name)) {
    taxonomyError.value = `板块「${name}」已存在。`
    return
  }
  if (draftBoards.value.length >= 20) {
    taxonomyError.value = '最多支持 20 个论坛板块。'
    return
  }
  draftBoards.value.push({ name, description: description || `${name}相关讨论与分享` })
  newBoardName.value = ''
  newBoardDesc.value = ''
  taxonomyError.value = ''
}

function moveDraftBoard(index: number, delta: -1 | 1) {
  const nextIdx = index + delta
  if (nextIdx < 0 || nextIdx >= draftBoards.value.length) return
  const list = [...draftBoards.value]
  const item = list[index]
  list[index] = list[nextIdx]
  list[nextIdx] = item
  draftBoards.value = list
}

function removeDraftBoard(index: number) {
  if (draftBoards.value.length <= 1) {
    taxonomyError.value = '至少需要保留一个论坛板块。'
    return
  }
  draftBoards.value.splice(index, 1)
  taxonomyError.value = ''
}

function addDraftCategory() {
  const tag = newCategoryName.value.trim()
  if (!tag) {
    taxonomyError.value = '请填写新标签名称。'
    return
  }
  if (draftCategories.value.includes(tag)) {
    taxonomyError.value = `标签「${tag}」已存在。`
    return
  }
  if (draftCategories.value.length >= 30) {
    taxonomyError.value = '最多支持 30 个内容标签。'
    return
  }
  draftCategories.value.push(tag)
  newCategoryName.value = ''
  taxonomyError.value = ''
}

function removeDraftCategory(index: number) {
  if (draftCategories.value.length <= 1) {
    taxonomyError.value = '至少需要保留一个内容标签。'
    return
  }
  draftCategories.value.splice(index, 1)
  taxonomyError.value = ''
}

async function saveTaxonomy() {
  taxonomyError.value = ''
  if (draftBoards.value.length === 0) {
    taxonomyError.value = '至少需要保留一个论坛板块。'
    return
  }
  if (draftCategories.value.length === 0) {
    taxonomyError.value = '至少需要保留一个内容标签。'
    return
  }
  taxonomySaving.value = true
  const res = await feedback.run(taxonomyState, async () => {
    await store.updateForumTaxonomy(draftBoards.value, draftCategories.value)
    if (board.value !== '全部' && !store.forumBoardNames.includes(board.value)) {
      board.value = '全部'
    }
    if (category.value !== '全部' && !store.forumCategories.includes(category.value)) {
      category.value = '全部'
    }
  }, { minLoadingMs: 420, holdMs: 900 })
  taxonomySaving.value = false
  if (res.ok) {
    toast.success('论坛板块与标签已更新并同步全站')
    await feedback.sleep(520)
    taxonomyOpen.value = false
  } else {
    taxonomyError.value = res.error instanceof Error ? res.error.message : '保存失败。'
  }
}

async function handleDelete(note: NoteSummary) {
  if (!window.confirm(`确认删除主题「${note.title}」吗？相关互动消息和孤儿媒体文件也会一并清理。`)) return
  busyId.value = note.id
  try {
    await store.deleteNote(note.id)
    await loadNotes()
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除失败。')
  } finally {
    busyId.value = ''
  }
}

onBeforeUnmount(clearMediaPreviews)
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="FORUM MODERATION"
      title="交流论坛管理"
      description="超级管理员可直接发布新主题（含文字、图文视频与实况照片），并自定义维护论坛板块与内容标签（帖子仅发布者本人可删除）。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openComposeModal('text')">
          <FontAwesomeIcon icon="plus" class="h-3 w-3" />
          添加主题
        </button>
        <button type="button" class="btn-secondary" @click="openTaxonomyModal">
          <FontAwesomeIcon icon="layer-group" class="h-3 w-3" />
          管理板块与标签
        </button>
        <RouterLink to="/share" class="btn-secondary">
          查看前台论坛
          <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5" />
        </RouterLink>
      </template>
    </AdminPageHeader>

    <section class="admin-card mb-6 grid grid-cols-3 divide-x divide-line overflow-hidden">
      <div class="p-4 sm:p-5">
        <p class="text-[12px] text-faint">主题总数</p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ store.totalNoteCount }}
        </p>
      </div>
      <div class="p-4 sm:p-5">
        <p class="text-[12px] text-faint">论坛板块</p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ store.forumBoards.length }}
        </p>
      </div>
      <div class="p-4 sm:p-5">
        <p class="text-[12px] text-faint">累计回复</p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ store.totalCommentCount }}
        </p>
      </div>
    </section>

    <section class="admin-card overflow-hidden">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <form class="relative flex min-w-0 flex-1 gap-2 sm:max-w-sm" @submit.prevent="page = 1; loadNotes()">
          <div class="relative min-w-0 flex-1">
            <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
            <input v-model="search" type="search" placeholder="搜索标题、作者或内容" aria-label="搜索主题" class="field-input py-2 pl-9 text-xs" />
          </div>
          <button type="submit" class="btn-secondary shrink-0 px-3 py-2 text-xs">搜索</button>
        </form>
        <div class="grid grid-cols-2 gap-2 sm:flex sm:flex-wrap sm:items-center">
          <AdminSelect
            v-model="board"
            aria-label="按板块筛选"
            trigger-class="!h-[34px] !min-w-[120px] !text-[12px] sm:!w-auto"
            :options="[{ value: '全部', label: '全部板块' }, ...store.forumBoardNames.map((item) => ({ value: item, label: item }))]"
          />
          <AdminSelect
            v-model="category"
            aria-label="按标签筛选"
            trigger-class="!h-[34px] !min-w-[120px] !text-[12px] sm:!w-auto"
            :options="[{ value: '全部', label: '全部标签' }, ...store.forumCategories.map((item) => ({ value: item, label: item }))]"
          />
        </div>
      </div>

      <div v-if="loading && notes.length === 0" class="px-6 py-12 text-center text-xs text-faint">正在加载…</div>
      <template v-else-if="notes.length > 0">
        <!-- 移动端论坛主题卡片列表 -->
        <div class="divide-y divide-line/70 lg:hidden">
          <div v-for="note in notes" :key="note.id" class="space-y-3 px-4 py-4">
            <div class="flex items-start gap-3">
              <div v-if="note.mediaType !== 'text' && note.poster" class="relative h-12 w-16 shrink-0 overflow-hidden rounded-[8px] bg-canvas">
                <img :src="note.poster" alt="" class="h-full w-full object-cover" loading="lazy" />
                <span
                  v-if="note.mediaType === 'live'"
                  class="absolute left-1 top-1 rounded bg-black/75 px-1 text-[9px] font-medium text-white"
                >
                  实况
                </span>
              </div>
              <span v-else class="inline-flex h-12 w-16 shrink-0 items-center justify-center rounded-[8px] bg-canvas text-ink">
                <FontAwesomeIcon icon="feather-alt" class="h-4 w-4" />
              </span>
              <div class="min-w-0 flex-1">
                <RouterLink :to="`/share/${note.id}`" class="line-clamp-1 text-[13px] font-semibold text-ink hover:underline">{{ note.title }}</RouterLink>
                <p class="mt-0.5 line-clamp-2 text-[11px] leading-relaxed text-faint">{{ note.excerpt }}</p>
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-1.5">
              <span class="rounded-full bg-canvas px-2 py-0.5 text-[10px] font-medium text-ink">{{ note.board }}</span>
              <span class="rounded-full border border-line px-2 py-0.5 text-[10px] text-muted">{{ note.category }}</span>
              <span v-if="note.mediaType === 'live'" class="rounded-full bg-[#40B883]/12 px-2 py-0.5 text-[10px] font-medium text-[#238a5e] dark:text-[#42D392]">实况照片</span>
              <span class="ml-auto text-[11px] text-faint">{{ formatShortDate(note.publishedAt.slice(0, 10)) }}</span>
            </div>

            <div class="flex items-center justify-between gap-2 pt-0.5">
              <div class="flex min-w-0 items-center gap-2 text-[11px] text-faint">
                <AvatarBadge :member="store.members.find((member) => member.id === note.authorId)" :size="22" />
                <span class="truncate text-muted">{{ store.members.find((member) => member.id === note.authorId)?.name ?? '已离台成员' }}</span>
                <span aria-hidden="true">·</span>
                <span class="whitespace-nowrap">{{ note.viewCount }} 阅 · {{ note.likeCount }} 赞 · {{ note.commentCount }} 评</span>
              </div>
              <div class="flex shrink-0 items-center gap-1.5">
                <RouterLink :to="`/share/${note.id}`" class="inline-flex h-8 items-center rounded-[10px] border border-line px-2.5 text-[11px] font-medium text-muted transition-colors hover:bg-canvas hover:text-ink">
                  查看
                </RouterLink>
                <button
                  v-if="note.authorId === store.currentUser?.id"
                  type="button"
                  :aria-label="`删除${note.title}`"
                  class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] border border-line text-danger transition-colors hover:bg-rose-500/10"
                  :disabled="busyId === note.id"
                  @click="handleDelete(note)"
                >
                  <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- 桌面端表格 -->
        <div class="hidden overflow-x-auto lg:block">
          <table class="admin-table min-w-[980px]">
            <thead><tr><th>主题</th><th>作者</th><th>板块 / 标签</th><th>互动</th><th>发布时间</th><th class="text-right">操作</th></tr></thead>
            <tbody>
              <tr v-for="note in notes" :key="note.id">
                <td>
                  <div class="flex items-center gap-3">
                    <div v-if="note.mediaType !== 'text' && note.poster" class="relative h-11 w-16 shrink-0 overflow-hidden rounded-[8px] bg-canvas">
                      <img :src="note.poster" alt="" class="h-full w-full object-cover" loading="lazy" />
                      <span
                        v-if="note.mediaType === 'live'"
                        class="absolute left-1 top-1 rounded bg-black/75 px-1 text-[9px] font-medium text-white"
                      >
                        实况
                      </span>
                    </div>
                    <span v-else class="inline-flex h-11 w-16 shrink-0 items-center justify-center rounded-[8px] bg-canvas text-ink">
                      <FontAwesomeIcon icon="feather-alt" class="h-3.5 w-3.5" />
                    </span>
                    <div class="min-w-0">
                      <div class="flex items-center gap-1.5">
                        <RouterLink :to="`/share/${note.id}`" class="line-clamp-1 max-w-[260px] text-xs font-medium text-ink hover:underline">{{ note.title }}</RouterLink>
                        <span v-if="note.mediaType === 'live'" class="shrink-0 rounded bg-[#40B883]/12 px-1.5 py-0.5 text-[9px] font-medium text-[#238a5e] dark:text-[#42D392]">实况</span>
                      </div>
                      <p class="mt-1 line-clamp-1 max-w-[280px] text-[10px] text-faint">{{ note.excerpt }}</p>
                    </div>
                  </div>
                </td>
                <td>
                  <div class="flex items-center gap-2">
                    <AvatarBadge :member="store.members.find((member) => member.id === note.authorId)" :size="24" />
                    <span class="whitespace-nowrap text-[11px] text-muted">{{ store.members.find((member) => member.id === note.authorId)?.name ?? '已离台成员' }}</span>
                  </div>
                </td>
                <td>
                  <div class="flex flex-wrap items-center gap-1">
                    <span class="rounded-full bg-canvas px-2 py-0.5 text-[10px] font-medium text-ink">{{ note.board }}</span>
                    <span class="rounded-full border border-line px-2 py-0.5 text-[10px] text-muted">{{ note.category }}</span>
                  </div>
                </td>
                <td class="whitespace-nowrap text-[10px] text-faint">{{ note.viewCount }} 阅 · {{ note.likeCount }} 赞 · {{ note.commentCount }} 评</td>
                <td class="whitespace-nowrap text-[10px] text-faint">{{ formatShortDate(note.publishedAt.slice(0, 10)) }}</td>
                <td>
                  <div class="flex items-center justify-end gap-1">
                    <RouterLink
                      :to="`/share/${note.id}`"
                      class="inline-flex h-8 items-center rounded-[10px] px-2.5 text-[11px] font-medium text-muted transition-colors hover:bg-canvas hover:text-ink"
                    >
                      查看
                    </RouterLink>
                    <button
                      v-if="note.authorId === store.currentUser?.id"
                      type="button"
                      :aria-label="`删除${note.title}`"
                      class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                      :disabled="busyId === note.id"
                      @click="handleDelete(note)"
                    >
                      <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                    </button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
      <div v-else class="p-4 sm:p-5">
        <AdminEmpty icon="comments" title="没有符合条件的主题" description="可以调整搜索条件，或点击下方直接发布一篇新主题。">
          <button type="button" class="btn-primary" @click="openComposeModal('text')">
            <FontAwesomeIcon icon="plus" class="h-3 w-3" />
            添加第一篇主题
          </button>
        </AdminEmpty>
      </div>
      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line/70 px-4 py-3 text-[11px] text-faint sm:px-5">
        <span>共 {{ total }} 篇主题</span>
        <div v-if="total > pageSize" class="flex items-center gap-2">
          <button type="button" class="btn-secondary px-2.5 py-1 text-[11px]" :disabled="page <= 1" @click="page -= 1">上一页</button>
          <span>第 {{ page }} / {{ Math.ceil(total / pageSize) }} 页</span>
          <button type="button" class="btn-secondary px-2.5 py-1 text-[11px]" :disabled="page >= Math.ceil(total / pageSize)" @click="page += 1">下一页</button>
        </div>
      </div>
    </section>

    <!-- 弹窗 1：超级管理员直接添加主题（支持纯文字 / 图文视频 / 实况照片） -->
    <AppModal
      :open="composeOpen"
      title="添加论坛主题"
      description="发布后将立即同步显示在前台交流论坛，支持公告通知、图文视频与实况照片。"
      width-class="max-w-2xl"
      @close="composeOpen = false"
    >
      <form class="space-y-4" @submit.prevent="submitCompose">
        <AdminSegmentedTabs
          v-model="composeMode"
          :items="[
            { id: 'media', label: '图文 / 实况 / 视频' },
            { id: 'text', label: '纯文字' }
          ]"
          size="sm"
          @update:model-value="composeError = ''"
        />

        <label class="block">
          <span class="mb-1.5 flex items-center justify-between text-xs font-medium text-ink">
            主题标题（选填）
            <span class="font-normal text-faint">{{ composeTitle.length }} / 60</span>
          </span>
          <input v-model="composeTitle" type="text" maxlength="60" placeholder="选填，留空将自动按正文或媒体生成标题" class="field-input" />
        </label>

        <div class="grid gap-3 sm:grid-cols-2">
          <div class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">所属板块</span>
            <AdminSelect
              v-model="composeBoard"
              aria-label="所属板块"
              :options="store.forumBoardNames.map((item) => ({ value: item, label: item }))"
            />
          </div>
          <div class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">内容标签</span>
            <AdminSelect
              v-model="composeCategory"
              aria-label="内容标签"
              placeholder="请选择标签"
              :options="[{ value: '', label: '请选择标签' }, ...store.forumCategories.map((item) => ({ value: item, label: item }))]"
            />
          </div>
        </div>

        <!-- 统一图文 / 实况 / 视频上传 -->
        <div v-if="composeMode === 'media'" class="space-y-3 rounded-[var(--radius-md)] border border-line bg-canvas p-3.5">
          <input ref="mediaInputRef" type="file" accept="image/*,video/*" multiple class="sr-only" aria-label="选择主题媒体文件" @change="handleComposeMedia" />
          <input ref="coverInputRef" type="file" accept="image/*" class="sr-only" aria-label="更换主题封面" @change="handleComposeCover" />
          <input ref="motionInputRef" type="file" accept="video/mp4,video/quicktime,video/webm,video/*" class="sr-only" aria-label="补充实况短视频" @change="handleComposeMotionVideo" />

          <template v-if="imageItems.length > 1 && composeMediaKind === 'image'">
            <div class="grid grid-cols-3 gap-2">
              <div
                v-for="(item, idx) in imageItems"
                :key="item.previewUrl"
                class="relative aspect-square overflow-hidden rounded-[var(--radius-sm)] border border-line bg-surface"
              >
                <img :src="item.previewUrl" :alt="`图片 ${idx + 1}`" class="h-full w-full object-cover" />
                <button
                  type="button"
                  aria-label="移除该图片"
                  class="absolute right-1 top-1 inline-flex h-5 w-5 items-center justify-center rounded-full bg-black/70 text-white hover:bg-danger"
                  @click="removeComposeImage(idx)"
                >
                  <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
                </button>
              </div>
            </div>
            <div class="flex items-center justify-between text-[11px] text-faint">
              <span>已选 {{ imageItems.length }} 张图片（最多 9 张）</span>
              <button type="button" class="font-medium text-ink hover:underline" @click="mediaInputRef?.click()">重选</button>
            </div>
          </template>
          <template v-else-if="coverFile || videoFile">
            <div class="overflow-hidden rounded-[var(--radius-sm)] bg-black">
              <LivePhotoViewer
                v-if="composeMediaKind === 'live' && coverPreview && videoPreview"
                :poster="coverPreview"
                :video-src="videoPreview"
                alt="实况预览"
                max-height-class="max-h-56"
              />
              <video v-else-if="videoPreview" :src="videoPreview" :poster="coverPreview || undefined" controls class="aspect-video w-full object-contain" />
              <img v-else-if="coverPreview" :src="coverPreview" alt="预览" class="max-h-56 w-full object-contain" />
            </div>

            <div v-if="videoFile" class="flex flex-wrap items-center justify-between gap-2 text-[11px]">
              <div class="inline-flex items-center gap-1 rounded-full border border-line bg-surface p-0.5">
                <button
                  type="button"
                  class="rounded-full px-2.5 py-1 font-medium"
                  :class="composeMediaKind === 'live' ? 'bg-ink text-ink-inverse' : 'text-muted'"
                  @click="composeMediaKind = 'live'"
                >
                  实况照片
                </button>
                <button
                  type="button"
                  class="rounded-full px-2.5 py-1 font-medium"
                  :class="composeMediaKind === 'video' ? 'bg-ink text-ink-inverse' : 'text-muted'"
                  @click="composeMediaKind = 'video'"
                >
                  普通视频
                </button>
              </div>
              <div class="flex items-center gap-3 text-faint">
                <span>{{ coverIsAutoFirstFrame ? '默认首帧封面' : autoExtractedLive ? '已识别实况' : '已设封面' }}</span>
                <button type="button" class="font-medium text-ink hover:underline" @click="coverInputRef?.click()">更换封面</button>
                <button type="button" class="font-medium text-ink hover:underline" @click="mediaInputRef?.click()">重选文件</button>
              </div>
            </div>

            <div v-else-if="coverFile" class="flex flex-wrap items-center justify-between gap-2 text-[11px] text-faint">
              <span class="truncate">{{ coverFile.name }}（{{ formatFileSize(coverFile.size) }}）</span>
              <div class="flex items-center gap-3">
                <button type="button" class="font-medium text-ink hover:underline" @click="motionInputRef?.click()">+ 补充动态视频转为实况</button>
                <button type="button" class="font-medium text-ink hover:underline" @click="mediaInputRef?.click()">重选</button>
              </div>
            </div>
          </template>

          <button
            v-else
            type="button"
            class="flex w-full flex-col items-center justify-center gap-1.5 rounded-[var(--radius-sm)] border border-dashed border-line bg-surface py-6 text-xs font-medium text-ink hover:border-ink/35"
            @click="mediaInputRef?.click()"
          >
            <FontAwesomeIcon icon="cloud-upload-alt" class="h-4 w-4 text-faint" />
            <span>点击上传图片、实况照片或 50 MB 以内视频</span>
            <span class="text-[11px] font-normal text-faint">上传短视频默认取第一帧作封面，可直接以实况照片发布</span>
          </button>
        </div>

        <div class="grid gap-3 sm:grid-cols-2">
          <div class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">关联拍摄活动（选填）</span>
            <AdminSelect
              v-model="composeActivityId"
              aria-label="关联拍摄活动"
              placeholder="不关联活动"
              :options="[{ value: '', label: '不关联活动' }, ...sortedActivities.map((act) => ({ value: act.id, label: `${act.name}（${act.date}）` }))]"
            />
          </div>
          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">外链视频地址（选填）</span>
            <input v-model="composeExternalVideoUrl" type="url" maxlength="500" placeholder="https://..." class="field-input" />
          </label>
        </div>

        <label class="block">
          <span class="mb-1.5 flex items-center justify-between text-xs font-medium text-ink">
            正文内容（选填）
            <span class="font-normal text-faint">{{ composeContent.length }} / 5000</span>
          </span>
          <textarea v-model="composeContent" rows="5" maxlength="5000" placeholder="选填，输入主题正文、公告详情或拍摄心得…" class="field-input resize-y leading-6" />
        </label>

        <p v-if="composeError" role="alert" class="text-xs text-danger">{{ composeError }}</p>

        <div class="flex justify-end gap-2 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="composeOpen = false">取消</button>
          <AdminActionButton
            type="submit"
            :state="composeState"
            label="立即发布"
            loading-label="发布中…"
            success-label="已发布"
            error-label="发布失败"
          />
        </div>
      </form>
    </AppModal>

    <!-- 弹窗 2：管理论坛板块与内容标签 -->
    <AppModal
      :open="taxonomyOpen"
      title="管理论坛板块与标签"
      description="新增、排序或移除论坛板块与内容标签，保存后全站发帖与筛选将立即同步。"
      width-class="max-w-2xl"
      @close="taxonomyOpen = false"
    >
      <div class="space-y-6">
        <!-- 板块列表 -->
        <div>
          <div class="mb-2 flex items-center justify-between">
            <h3 class="text-[13px] font-semibold text-ink">讨论板块（{{ draftBoards.length }}）</h3>
            <span class="text-[11px] text-faint">建议保持简短清晰</span>
          </div>
          <div class="max-h-52 space-y-2 overflow-y-auto pr-1">
            <div
              v-for="(item, idx) in draftBoards"
              :key="`${item.name}-${idx}`"
              class="flex items-center justify-between gap-2 rounded-[var(--radius-md)] border border-line/70 bg-canvas px-3 py-2"
            >
              <div class="min-w-0 flex-1">
                <p class="truncate text-[13px] font-semibold text-ink">{{ item.name }}</p>
                <p class="truncate text-[11px] text-faint">{{ item.description || '无简介' }}</p>
              </div>
              <div class="flex shrink-0 items-center gap-1">
                <button
                  type="button"
                  :disabled="idx === 0"
                  aria-label="上移板块"
                  class="inline-flex h-7 w-7 items-center justify-center rounded-[10px] border border-line bg-surface text-faint transition-colors hover:border-ink/25 hover:text-ink disabled:opacity-30"
                  @click="moveDraftBoard(idx, -1)"
                >
                  <FontAwesomeIcon icon="arrow-up" class="h-2.5 w-2.5" />
                </button>
                <button
                  type="button"
                  :disabled="idx === draftBoards.length - 1"
                  aria-label="下移板块"
                  class="inline-flex h-7 w-7 items-center justify-center rounded-[10px] border border-line bg-surface text-faint transition-colors hover:border-ink/25 hover:text-ink disabled:opacity-30"
                  @click="moveDraftBoard(idx, 1)"
                >
                  <FontAwesomeIcon icon="arrow-down" class="h-2.5 w-2.5" />
                </button>
                <button
                  type="button"
                  :disabled="draftBoards.length <= 1"
                  :aria-label="`移除板块${item.name}`"
                  class="inline-flex h-7 w-7 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger disabled:opacity-30"
                  @click="removeDraftBoard(idx)"
                >
                  <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                </button>
              </div>
            </div>
          </div>

          <div class="mt-3 flex flex-col gap-2 sm:flex-row">
            <input v-model="newBoardName" type="text" maxlength="20" placeholder="新板块名称（如：校园纪实）" class="field-input flex-1 py-2 text-xs" />
            <input v-model="newBoardDesc" type="text" maxlength="80" placeholder="板块简介（选填）" class="field-input flex-1 py-2 text-xs" />
            <button type="button" class="btn-secondary shrink-0 justify-center text-xs" @click="addDraftBoard">添加板块</button>
          </div>
        </div>

        <!-- 标签列表 -->
        <div class="border-t border-line/70 pt-5">
          <div class="mb-2 flex items-center justify-between">
            <h3 class="text-[13px] font-semibold text-ink">内容标签（{{ draftCategories.length }}）</h3>
          </div>
          <div class="flex flex-wrap gap-1.5">
            <span
              v-for="(tag, idx) in draftCategories"
              :key="`${tag}-${idx}`"
              class="inline-flex items-center gap-1.5 rounded-full border border-line bg-canvas py-1 pl-3 pr-1.5 text-[12px] text-ink"
            >
              {{ tag }}
              <button
                type="button"
                :disabled="draftCategories.length <= 1"
                :aria-label="`移除标签${tag}`"
                class="inline-flex h-5 w-5 items-center justify-center rounded-full text-faint hover:bg-blush hover:text-danger disabled:opacity-30"
                @click="removeDraftCategory(idx)"
              >
                <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
              </button>
            </span>
          </div>
          <div class="mt-3 flex gap-2">
            <input
              v-model="newCategoryName"
              type="text"
              maxlength="16"
              placeholder="新增标签（如：实况 / 人物 / 幕后）"
              class="field-input flex-1 py-2 text-xs"
              @keydown.enter.prevent="addDraftCategory"
            />
            <button type="button" class="btn-secondary shrink-0 text-xs" @click="addDraftCategory">添加标签</button>
          </div>
        </div>

        <p v-if="taxonomyError" role="alert" class="text-xs text-danger">{{ taxonomyError }}</p>

        <div class="flex justify-end gap-2 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="taxonomyOpen = false">取消</button>
          <AdminActionButton
            :state="taxonomyState"
            label="保存配置"
            loading-label="保存中…"
            success-label="已保存"
            error-label="保存失败"
            @click="saveTaxonomy"
          />
        </div>
      </div>
    </AppModal>
  </div>
</template>
