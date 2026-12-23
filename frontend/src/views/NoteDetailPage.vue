<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useLightbox } from '../composables/useLightbox'
import { useAppStore } from '../stores/app'
import AvatarBadge from '../components/AvatarBadge.vue'
import EmptyState from '../components/EmptyState.vue'
import AppModal from '../components/AppModal.vue'
import LivePhotoViewer from '../components/LivePhotoViewer.vue'
import YmtvVideoPlayer from '../components/YmtvVideoPlayer.vue'
import {
  BOARD_META,
  formatDateTime,
  formatFullTime,
  relativeTime,
  splitTimecodes,
  stampTime
} from '../lib/constants'
import { apiRequest } from '../lib/api'
import { compressImageFile, type MediaInfoResponse, type MediaVariant } from '../lib/media'
import { getBackLabel, getInAppBackPath } from '../lib/routeScroll'
import type { NoteComment, NoteDetail } from '../types'

const store = useAppStore()
const toast = useToast()
const { openLightbox } = useLightbox()
const route = useRoute()
const router = useRouter()

const backPath = ref<string | null>(getInAppBackPath())
const backLabel = computed(() => getBackLabel(backPath.value))

function goBack() {
  if (backPath.value) {
    router.back()
  } else {
    void router.push('/share')
  }
}

const note = ref<NoteDetail | null>(null)
const loading = ref(true)
const loadError = ref('')
const notFound = ref(false)
const likeAnimating = ref(false)
const bookmarkAnimating = ref(false)
const animatingCommentIds = ref<Set<string>>(new Set())
const videoRef = ref<InstanceType<typeof YmtvVideoPlayer> | null>(null)
const mobileLiveRef = ref<InstanceType<typeof LivePhotoViewer> | null>(null)
const mobileLivePlaying = ref(false)
const mobileLiveMuted = ref(true)
const highlightedCommentId = ref('')

const author = computed(() =>
  note.value ? store.members.find((member) => member.id === note.value?.authorId) : undefined
)
const linkedActivity = computed(() =>
  note.value?.activityId
    ? store.activities.find((act) => act.id === note.value?.activityId)
    : undefined
)
const canEditOrDelete = computed(() => {
  if (!note.value || !store.currentUser) return false
  return note.value.authorId === store.currentUser.id
})
const noteImages = computed(() => {
  if (!note.value || note.value.mediaType !== 'image') return []
  if (note.value.mediaUrls && note.value.mediaUrls.length > 0) {
    return note.value.mediaUrls
  }
  return note.value.mediaSrc ? [note.value.mediaSrc] : []
})
const originalUrlMap = ref<Record<string, string>>({})
const videoVariants = ref<MediaVariant[]>([])
const videoOriginalUrl = ref('')

async function loadPostOriginalUrls(images: string[]) {
  const next: Record<string, string> = {}
  const targets = images.filter(
    (url) => url && (url.startsWith('/media/') || url.startsWith('/api/media/'))
  )
  await Promise.all(
    targets.map(async (url) => {
      try {
        const info = await apiRequest<MediaInfoResponse>(
          `/api/media-info?url=${encodeURIComponent(url)}`
        )
        if (info.originalUrl && info.originalUrl !== url) {
          next[url] = info.originalUrl
        }
      } catch {
        // 忽略单个图片元信息查询失败
      }
    })
  )
  originalUrlMap.value = next
}

async function loadVideoMediaInfo(videoUrl: string) {
  if (!videoUrl || (!videoUrl.startsWith('/media/') && !videoUrl.startsWith('/api/media/'))) {
    videoVariants.value = []
    videoOriginalUrl.value = videoUrl
    return
  }
  try {
    const info = await apiRequest<MediaInfoResponse>(
      `/api/media-info?url=${encodeURIComponent(videoUrl)}`
    )
    videoVariants.value = info.variants ?? []
    videoOriginalUrl.value = info.originalUrl || videoUrl
  } catch {
    videoVariants.value = []
    videoOriginalUrl.value = videoUrl
  }
}

watch(noteImages, (images) => {
  if (images.length > 0) {
    void loadPostOriginalUrls(images)
  } else {
    originalUrlMap.value = {}
  }
})

watch(
  () => (note.value?.mediaType === 'video' ? note.value.mediaSrc : ''),
  (videoUrl) => {
    if (videoUrl) {
      void loadVideoMediaInfo(videoUrl)
    } else {
      videoVariants.value = []
      videoOriginalUrl.value = ''
    }
  }
)

usePageMeta(
  () => note.value?.title ?? '主题未找到',
  () => note.value?.excerpt || '这篇主题可能已被删除或链接有误。'
)

const comment = ref('')
const commentError = ref('')
const commentImageInput = ref<HTMLInputElement | null>(null)
const commentImageFile = ref<File | null>(null)
const commentImagePreview = ref('')
const replyTarget = ref<{ id: string; name: string } | null>(null)
const liking = ref(false)
const bookmarking = ref(false)
const subscribing = ref(false)
const commenting = ref(false)

const editOpen = ref(false)
const editForm = ref({
  title: '',
  board: '成片展映',
  category: '',
  activityId: '',
  externalVideoUrl: '',
  content: '',
  isPublic: false
})
const editError = ref('')
const editBusy = ref(false)

const availableBoards = computed(() =>
  store.forumBoardNames.filter((item) => item !== '公告与版规' || store.hasPermission('note.manage_all'))
)

const commentMap = computed(() => {
  const map = new Map<string, NoteComment>()
  note.value?.comments.forEach((c) => map.set(c.id, c))
  return map
})

function rootIdFor(item: NoteComment): string {
  let curr: NoteComment | undefined = item
  const visited = new Set<string>()
  while (curr?.replyToId && commentMap.value.has(curr.replyToId) && !visited.has(curr.id)) {
    visited.add(curr.id)
    curr = commentMap.value.get(curr.replyToId)
  }
  return curr?.id ?? item.id
}

const commentThreads = computed(() => {
  if (!note.value) return []
  const roots: NoteComment[] = []
  const childrenByRoot = new Map<string, NoteComment[]>()
  for (const item of note.value.comments) {
    if (!item.replyToId || !commentMap.value.has(item.replyToId)) {
      roots.push(item)
    } else {
      const rootId = rootIdFor(item)
      const list = childrenByRoot.get(rootId) ?? []
      list.push(item)
      childrenByRoot.set(rootId, list)
    }
  }
  return roots.map((root) => ({
    root,
    replies: childrenByRoot.get(root.id) ?? []
  }))
})

function getMember(id: string) {
  return store.members.find((m) => m.id === id)
}

function parentAuthorName(replyToId?: string | null) {
  if (!replyToId) return ''
  const parent = commentMap.value.get(replyToId)
  if (!parent) return ''
  return getMember(parent.authorId)?.name ?? '已离台成员'
}

function clearCommentImage() {
  if (commentImagePreview.value) URL.revokeObjectURL(commentImagePreview.value)
  commentImagePreview.value = ''
  commentImageFile.value = null
  if (commentImageInput.value) commentImageInput.value.value = ''
}

async function handleCommentImage(event: Event) {
  const selected = (event.target as HTMLInputElement).files?.[0]
  if (!selected) return
  if (!selected.type.startsWith('image/')) {
    commentError.value = '评论附件仅支持图片文件。'
    return
  }
  try {
    const compressed = await compressImageFile(selected, 1200, 0.82)
    clearCommentImage()
    commentImageFile.value = compressed
    commentImagePreview.value = URL.createObjectURL(compressed)
    commentError.value = ''
  } catch {
    commentError.value = '图片处理失败，请重试。'
  }
}

function jumpToTimecode(seconds?: number) {
  if (typeof seconds !== 'number' || !videoRef.value) return
  void videoRef.value.seekTo(seconds)
}

async function scrollToHashComment() {
  const hash = route.hash
  if (!hash || !hash.startsWith('#comment-')) return
  await nextTick()
  const el = document.querySelector(hash)
  if (el) {
    el.scrollIntoView({ behavior: 'smooth', block: 'center' })
    highlightedCommentId.value = hash.replace('#comment-', '')
    window.setTimeout(() => {
      highlightedCommentId.value = ''
    }, 3200)
  }
}

async function loadNote() {
  const noteId = String(route.params.noteId ?? '')
  if (!noteId) {
    notFound.value = true
    loading.value = false
    return
  }
  loading.value = true
  loadError.value = ''
  notFound.value = false
  try {
    note.value = await store.fetchNoteDetail(noteId)
    await scrollToHashComment()
  } catch (caught) {
    note.value = null
    const message = caught instanceof Error ? caught.message : ''
    if (message.includes('404') || message.includes('不存在') || message.includes('未找到')) {
      notFound.value = true
    } else {
      loadError.value = message || '加载主题失败，请检查网络后重试。'
    }
  } finally {
    loading.value = false
  }
}

async function refreshDetailQuiet() {
  if (!note.value) return
  try {
    note.value = await store.fetchNoteDetail(note.value.id)
  } catch {
    // ignore
  }
}

async function handleLike() {
  if (!note.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${note.value.id}`)
    return
  }
  if (liking.value) return
  liking.value = true

  // 乐观更新 + 触感回弹；失败则回滚到原状态
  const prevLiked = note.value.likedByCurrentUser
  const prevCount = note.value.likeCount
  const nextLiked = !prevLiked
  note.value.likedByCurrentUser = nextLiked
  note.value.likeCount = Math.max(0, prevCount + (nextLiked ? 1 : -1))
  if (nextLiked) {
    likeAnimating.value = false
    requestAnimationFrame(() => {
      likeAnimating.value = true
      window.setTimeout(() => {
        likeAnimating.value = false
      }, 460)
    })
  } else {
    likeAnimating.value = false
  }

  try {
    const res = await store.toggleLike(note.value.id)
    if (note.value) {
      note.value.likedByCurrentUser = res.liked
      note.value.likeCount = Math.max(0, prevCount + (res.liked === prevLiked ? 0 : res.liked ? 1 : -1))
    }
  } catch (caught) {
    if (note.value) {
      note.value.likedByCurrentUser = prevLiked
      note.value.likeCount = prevCount
    }
    toast.error(caught instanceof Error ? caught.message : '点赞失败，已恢复原状态')
  } finally {
    liking.value = false
  }
}

async function handleBookmark() {
  if (!note.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${note.value.id}`)
    return
  }
  if (bookmarking.value) return
  bookmarking.value = true

  // 乐观更新 + 失败回滚
  const prevBookmarked = note.value.bookmarkedByCurrentUser
  const nextBookmarked = !prevBookmarked
  note.value.bookmarkedByCurrentUser = nextBookmarked
  if (nextBookmarked) {
    bookmarkAnimating.value = true
    window.setTimeout(() => {
      bookmarkAnimating.value = false
    }, 360)
  }

  try {
    const res = await store.toggleBookmark(note.value.id)
    if (note.value) note.value.bookmarkedByCurrentUser = res.bookmarked
    toast.success(res.bookmarked ? '已加入我的收藏' : '已取消收藏')
  } catch (caught) {
    if (note.value) note.value.bookmarkedByCurrentUser = prevBookmarked
    toast.error(caught instanceof Error ? caught.message : '收藏操作失败，已恢复原状态')
  } finally {
    bookmarking.value = false
  }
}

async function handleSubscribe() {
  if (!note.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${note.value.id}`)
    return
  }
  if (subscribing.value) return
  subscribing.value = true

  // 乐观更新 + 失败回滚
  const prevSubscribed = note.value.subscribedByCurrentUser
  note.value.subscribedByCurrentUser = !prevSubscribed

  try {
    const res = await store.toggleSubscribe(note.value.id)
    if (note.value) note.value.subscribedByCurrentUser = res.subscribed
    toast.info(res.subscribed ? '已关注本帖新回复' : '已取消关注讨论')
  } catch (caught) {
    if (note.value) note.value.subscribedByCurrentUser = prevSubscribed
    toast.error(caught instanceof Error ? caught.message : '操作失败，已恢复原状态')
  } finally {
    subscribing.value = false
  }
}

function openEditModal() {
  if (!note.value) return
  editForm.value = {
    title: note.value.title,
    board: note.value.board,
    category: note.value.category,
    activityId: note.value.activityId ?? '',
    externalVideoUrl: note.value.externalVideoUrl ?? '',
    content: note.value.content,
    isPublic: Boolean(note.value.isPublic)
  }
  editError.value = ''
  editOpen.value = true
}

async function submitEdit() {
  if (!note.value) return
  if (note.value.mediaType === 'text' && !editForm.value.title.trim() && !editForm.value.content.trim()) {
    editError.value = '纯文字主题请至少填写标题或正文。'
    return
  }
  editBusy.value = true
  editError.value = ''
  try {
    await store.updateNote(note.value.id, {
      title: editForm.value.title.trim(),
      board: editForm.value.board,
      category: editForm.value.category,
      content: editForm.value.content.trim(),
      activityId: editForm.value.activityId || null,
      externalVideoUrl: editForm.value.externalVideoUrl.trim() || null,
      isPublic: editForm.value.isPublic
    })
    editOpen.value = false
    toast.success('修改已保存')
    await refreshDetailQuiet()
  } catch (caught) {
    editError.value = caught instanceof Error ? caught.message : '保存修改失败。'
  } finally {
    editBusy.value = false
  }
}

async function handleDeleteNote() {
  if (!note.value) return
  if (!window.confirm(`确认删除主题「${note.value.title}」吗？删除后无法恢复。`)) return
  try {
    await store.deleteNote(note.value.id)
    toast.success('主题已删除')
    if (backPath.value) {
      router.back()
    } else {
      await router.replace('/share')
    }
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除失败')
  }
}

async function handleComment() {
  if (!note.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${note.value.id}`)
    return
  }
  if (!comment.value.trim()) {
    commentError.value = '写下回复后再发送。'
    return
  }
  commenting.value = true
  commentError.value = ''
  try {
    let imageUrl: string | null = null
    if (commentImageFile.value) {
      imageUrl = await store.upload(commentImageFile.value)
    }
    await store.addComment(note.value.id, comment.value.trim(), replyTarget.value?.id, imageUrl)
    comment.value = ''
    replyTarget.value = null
    clearCommentImage()
    toast.success('回复已发表')
    await refreshDetailQuiet()
  } catch (caught) {
    commentError.value = caught instanceof Error ? caught.message : '发送失败，请稍后再试。'
  } finally {
    commenting.value = false
  }
}

async function handleDeleteComment(commentId: string) {
  if (!note.value) return
  if (!window.confirm('确认删除这条回复吗？')) return
  try {
    await store.deleteComment(note.value.id, commentId)
    toast.success('回复已删除')
    await refreshDetailQuiet()
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除失败')
  }
}

async function handleCommentLike(item: NoteComment) {
  if (!note.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${note.value.id}`)
    return
  }
  // 评论点赞乐观更新 + 动效 + 失败回滚
  const prevLiked = item.likedByCurrentUser
  const prevCount = item.likeCount
  const nextLiked = !prevLiked
  item.likedByCurrentUser = nextLiked
  item.likeCount = Math.max(0, prevCount + (nextLiked ? 1 : -1))
  animatingCommentIds.value.delete(item.id)
  if (nextLiked) {
    requestAnimationFrame(() => {
      animatingCommentIds.value.add(item.id)
      window.setTimeout(() => {
        animatingCommentIds.value.delete(item.id)
      }, 460)
    })
  }
  try {
    const res = await store.toggleCommentLike(note.value.id, item.id)
    item.likedByCurrentUser = res.liked
    item.likeCount = Math.max(0, prevCount + (res.liked === prevLiked ? 0 : res.liked ? 1 : -1))
  } catch {
    item.likedByCurrentUser = prevLiked
    item.likeCount = prevCount
    toast.error('点赞失败，已恢复原状态')
  }
}

async function copyNoteLink() {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(window.location.href)
      toast.success('链接已复制')
      return
    }
  } catch {
    // fallback below
  }
  toast.info('请从浏览器地址栏复制链接')
}

function scrollToSection(id: string) {
  document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

watch(
  () => route.params.noteId,
  () => {
    backPath.value = getInAppBackPath()
    void loadNote()
  },
  { immediate: true }
)
watch(() => route.hash, () => void scrollToHashComment())
watch(() => store.currentUserId, (next, prev) => {
  if (next !== prev && note.value) void refreshDetailQuiet()
})
onBeforeUnmount(() => { clearCommentImage() })
</script>

<template>
  <!-- 骨架屏（按帖子详情两栏布局占位） -->
  <div v-if="loading" class="page-shell py-8" aria-busy="true" aria-label="正在加载主题详情">
    <div class="skeleton-shimmer h-6 w-24 rounded-full" />
    <div class="mt-5 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_272px]">
      <div class="rounded-card border border-line bg-surface p-6 shadow-soft sm:p-8">
        <div class="flex gap-2">
          <div class="skeleton-shimmer h-5 w-16 rounded-full" />
          <div class="skeleton-shimmer h-5 w-24 rounded-full" />
        </div>
        <div class="skeleton-shimmer mt-4 h-8 w-3/4 rounded-md" />
        <div class="mt-4 flex items-center gap-3">
          <div class="skeleton-shimmer h-8 w-8 rounded-full" />
          <div class="skeleton-shimmer h-4 w-32 rounded-md" />
        </div>
        <div class="skeleton-shimmer mt-6 aspect-video w-full rounded-bubble" />
        <div class="mt-6 space-y-3">
          <div class="skeleton-shimmer h-4 w-full rounded-md" />
          <div class="skeleton-shimmer h-4 w-5/6 rounded-md" />
          <div class="skeleton-shimmer h-4 w-2/3 rounded-md" />
        </div>
      </div>
      <div class="hidden rounded-card border border-line bg-surface p-5 shadow-soft lg:block">
        <div class="skeleton-shimmer h-5 w-24 rounded-md" />
        <div class="skeleton-shimmer mt-4 h-16 w-full rounded-bubble" />
      </div>
    </div>
  </div>
  <!-- 错误态 + 重试 -->
  <div v-else-if="loadError" class="page-shell py-16">
    <div class="mx-auto max-w-md rounded-card border border-danger/25 bg-surface p-8 text-center shadow-soft" role="alert">
      <FontAwesomeIcon icon="exclamation-circle" class="mx-auto h-8 w-8 text-danger" aria-hidden="true" />
      <h2 class="mt-4 text-[18px] font-semibold text-ink">加载失败</h2>
      <p class="mt-2 text-[14px] text-faint">{{ loadError }}</p>
      <div class="mt-6 flex justify-center gap-3">
        <button type="button" class="btn-primary" @click="loadNote">重新加载</button>
        <button type="button" class="btn-secondary" @click="goBack">{{ backLabel }}</button>
      </div>
    </div>
  </div>
  <div v-else-if="notFound || !note" class="page-shell py-16">
    <EmptyState
      icon="compass"
      title="没有找到这篇主题"
      description="它可能已经被删除，或者链接地址不完整。"
      :action-label="backLabel"
      @action="goBack"
    />
  </div>
  <div v-else>
    <!-- 手机端实况照片沉浸式视图（复刻 iOS 相册实况界面：纯黑画布 + 顶部悬浮胶囊 + 实况徽章 + 全宽长按播放 + 底部操作栏） -->
    <section
      v-if="note.mediaType === 'live' && note.poster && note.mediaSrc"
      class="flex min-h-[calc(100dvh-48px)] flex-col justify-between bg-black text-white md:hidden"
    >
      <!-- 顶部悬浮导航栏：返回 + 标题/时间胶囊 + 更多/编辑 -->
      <div class="flex items-center justify-between gap-2 px-4 pb-2 pt-3">
        <button
          type="button"
          :aria-label="backLabel"
          class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#1C1C1E]/90 text-white transition-colors active:scale-95"
          @click="goBack"
        >
          <FontAwesomeIcon icon="chevron-left" class="h-4 w-4" aria-hidden="true" />
        </button>

        <div class="min-w-0 max-w-[62vw] rounded-full border border-white/15 bg-[#1C1C1E]/90 px-4 py-1.5 text-center">
          <p class="truncate text-[13px] font-semibold leading-tight text-white">{{ note.title }}</p>
          <p class="mt-0.5 truncate text-[11px] leading-tight text-white/60">{{ formatDateTime(note.publishedAt) }}</p>
        </div>

        <button
          type="button"
          :aria-label="canEditOrDelete ? '编辑主题' : '查看正文与评论'"
          class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#1C1C1E]/90 text-white transition-colors active:scale-95"
          @click="canEditOrDelete ? openEditModal() : scrollToSection('note-detail-body')"
        >
          <FontAwesomeIcon icon="ellipsis-h" class="h-4 w-4" aria-hidden="true" />
        </button>
      </div>

      <!-- 画面上方次级控制条：左侧「◎ 实况」胶囊 + 右侧声音开关 -->
      <div class="flex items-center justify-between px-4 pb-2.5 pt-1">
        <button
          type="button"
          :aria-label="mobileLivePlaying ? '停止播放实况照片' : '播放实况照片'"
          class="inline-flex h-7 items-center gap-1.5 rounded-full border border-white/15 bg-[#1C1C1E]/90 px-2.5 text-[12px] font-medium transition-colors"
          :class="mobileLivePlaying ? 'text-amber-300' : 'text-white/90'"
          @click="mobileLiveRef?.togglePlay()"
        >
          <svg
            viewBox="0 0 20 20"
            fill="none"
            class="h-3.5 w-3.5 shrink-0"
            :class="mobileLivePlaying ? 'animate-pulse text-amber-300' : 'text-white/90'"
            aria-hidden="true"
          >
            <circle cx="10" cy="10" r="8" stroke="currentColor" stroke-width="1.5" stroke-dasharray="2.4 2.2" />
            <circle cx="10" cy="10" r="5" stroke="currentColor" stroke-width="1.4" />
            <circle cx="10" cy="10" r="2" fill="currentColor" />
          </svg>
          <span>实况</span>
          <FontAwesomeIcon icon="chevron-down" class="h-2 w-2 opacity-70" aria-hidden="true" />
        </button>

        <button
          type="button"
          :aria-label="mobileLiveMuted ? '开启实况声音' : '静音实况声音'"
          class="inline-flex h-7 items-center gap-1.5 rounded-full border border-white/15 bg-[#1C1C1E]/90 px-2.5 text-[11px] font-medium text-white/85"
          @click="mobileLiveRef?.toggleMute()"
        >
          <FontAwesomeIcon :icon="mobileLiveMuted ? 'volume-mute' : 'volume-up'" class="h-3 w-3" aria-hidden="true" />
          <span>{{ mobileLiveMuted ? '静音' : '有声' }}</span>
        </button>
      </div>

      <!-- 中央全宽实况照片舞台（零遮挡，长按画面任意处即刻播放） -->
      <div class="flex flex-1 items-center justify-center bg-black">
        <LivePhotoViewer
          ref="mobileLiveRef"
          :poster="note.poster"
          :video-src="note.mediaSrc"
          :alt="note.title"
          hide-overlays
          max-height-class="max-h-[60dvh]"
          @update:playing="mobileLivePlaying = $event"
          @update:muted="mobileLiveMuted = $event"
        />
      </div>

      <!-- 底部提示 + iOS 风格三段悬浮胶囊操作栏 -->
      <div class="px-4 pt-3" style="padding-bottom: max(16px, env(safe-area-inset-bottom));">
        <p
          class="mb-3 text-center text-[11px] transition-colors"
          :class="mobileLivePlaying ? 'text-amber-300/90' : 'text-white/50'"
        >
          {{ mobileLivePlaying ? '正在播放实况照片…' : '长按画面播放实况 · 上滑查看正文与评论' }}
        </p>

        <div class="flex items-center justify-between gap-3">
          <button
            type="button"
            aria-label="复制分享链接"
            class="inline-flex h-12 w-12 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#1C1C1E]/90 text-white/90 transition-transform active:scale-95"
            @click="copyNoteLink"
          >
            <FontAwesomeIcon icon="share-alt" class="h-4 w-4" aria-hidden="true" />
          </button>

          <div class="flex h-12 items-center gap-7 rounded-full border border-white/15 bg-[#1C1C1E]/90 px-6">
            <button
              type="button"
              :aria-label="note.likedByCurrentUser ? '取消点赞' : '点赞'"
              class="inline-flex touch-manipulation items-center gap-1.5 text-[13px] transition-colors active:scale-95"
              :class="note.likedByCurrentUser ? 'text-[#FF2D55]' : 'text-white/90'"
              @click="handleLike"
            >
              <span class="like-heart-wrap" :class="likeAnimating ? 'like-heart-burst' : ''">
                <FontAwesomeIcon icon="heart" class="h-[18px] w-[18px] transition-colors duration-150" :class="likeAnimating ? 'like-pop' : ''" />
              </span>
              <span v-if="note.likeCount > 0" class="tabular-nums text-[12px]">{{ note.likeCount }}</span>
            </button>

            <button
              type="button"
              aria-label="查看正文与评论"
              class="inline-flex items-center justify-center text-white/90 transition-transform active:scale-95"
              @click="scrollToSection('note-detail-body')"
            >
              <FontAwesomeIcon icon="info-circle" class="h-[18px] w-[18px]" aria-hidden="true" />
            </button>

            <button
              type="button"
              :aria-label="note.bookmarkedByCurrentUser ? '取消收藏' : '收藏'"
              class="inline-flex items-center justify-center transition-colors active:scale-95"
              :class="note.bookmarkedByCurrentUser ? 'text-amber-400' : 'text-white/90'"
              :disabled="bookmarking"
              @click="handleBookmark"
            >
              <FontAwesomeIcon icon="bookmark" class="h-[18px] w-[18px]" :class="bookmarkAnimating ? 'like-pop' : ''" />
            </button>
          </div>

          <button
            v-if="canEditOrDelete"
            type="button"
            aria-label="删除主题"
            class="inline-flex h-12 w-12 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#1C1C1E]/90 text-white/90 transition-colors hover:text-red-400 active:scale-95"
            @click="handleDeleteNote"
          >
            <FontAwesomeIcon icon="trash-alt" class="h-4 w-4" aria-hidden="true" />
          </button>
          <button
            v-else
            type="button"
            aria-label="跳转至评论区"
            class="inline-flex h-12 w-12 shrink-0 items-center justify-center rounded-full border border-white/15 bg-[#1C1C1E]/90 text-white/90 transition-transform active:scale-95"
            @click="scrollToSection('note-comments-section')"
          >
            <FontAwesomeIcon icon="comment" class="h-4 w-4" aria-hidden="true" />
          </button>
        </div>
      </div>
    </section>

    <div id="note-detail-body" class="page-shell pt-6">
    <div
      class="flex flex-wrap items-center justify-between gap-3"
      :class="note.mediaType === 'live' ? 'hidden md:flex' : ''"
    >
      <button type="button" class="btn-ghost -ml-2 text-[13px]" @click="goBack">
        <FontAwesomeIcon icon="arrow-left" class="h-3 w-3" />
        {{ backLabel }}
      </button>

      <div v-if="canEditOrDelete" class="flex flex-wrap items-center gap-1.5">
        <button type="button" class="btn-secondary h-8 px-2.5 text-[12px]" @click="openEditModal">
          编辑
        </button>
        <button
          type="button"
          class="btn-secondary h-8 px-2.5 text-[12px] !text-danger hover:!border-danger/40 hover:!bg-blush/70"
          @click="handleDeleteNote"
        >
          删除
        </button>
      </div>
    </div>

    <div class="mt-4 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_272px]">
      <!-- 左侧正文 + 评论 -->
      <div class="min-w-0 space-y-5">
        <article class="rounded-card border border-line bg-surface shadow-soft">
          <header class="border-b border-line/80 px-5 py-6 sm:px-8">
            <div class="flex flex-wrap items-center gap-1.5 text-[12px]">
              <span class="rounded-label px-2 py-0.5 font-medium" :class="BOARD_META[note.board]?.badgeClass ?? 'bg-mist text-muted'">
                {{ note.board }}
              </span>
              <span class="text-faint">{{ note.category }}</span>
              <span class="text-line">·</span>
              <time class="text-faint" :datetime="note.publishedAt" :title="`发布于 ${formatFullTime(note.publishedAt)}`">
                发布于 {{ stampTime(note.publishedAt) }}
              </time>
              <template v-if="note.lastReplyAt && note.lastReplyAt !== note.publishedAt && note.commentCount > 0">
                <span class="text-line">·</span>
                <time class="text-faint" :datetime="note.lastReplyAt">最后回复 {{ relativeTime(note.lastReplyAt) }}</time>
              </template>
            </div>

            <h1 class="mt-3 text-[24px] font-semibold leading-snug tracking-tight text-ink sm:text-[28px]">
              {{ note.title }}
            </h1>

            <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
              <RouterLink v-if="author" :to="`/members/${author.id}`" class="flex items-center gap-2.5 hover:opacity-85">
                <AvatarBadge :member="author" :size="32" />
                <div>
                  <p class="text-[13px] font-semibold text-ink">{{ author.name }}</p>
                  <p class="text-[11px] text-faint">{{ author.cohort }} 届 · {{ author.direction }}</p>
                </div>
              </RouterLink>
              <span v-else class="text-[13px] text-faint">已离台成员</span>

              <div class="flex items-center gap-3 text-[12px] tabular-nums text-faint">
                <span>{{ note.viewCount }} 浏览</span>
                <span>·</span>
                <span>{{ note.likeCount }} 赞</span>
                <span>·</span>
                <span>{{ note.commentCount }} 回复</span>
              </div>
            </div>

            <RouterLink
              v-if="linkedActivity"
              :to="`/activities/${linkedActivity.id}`"
              class="mt-4 inline-flex items-center gap-2 rounded-button border border-line bg-canvas px-3 py-1.5 text-[12px] font-medium text-ink hover:border-pujiang/35 hover:text-pujiang"
            >
              <FontAwesomeIcon icon="calendar-alt" class="h-3 w-3 text-pujiang" />
              关联拍摄活动：{{ linkedActivity.name }}
            </RouterLink>
          </header>

          <div class="px-5 py-6 sm:px-8">
            <div v-if="note.mediaType !== 'text' || note.externalVideoUrl" class="mb-6 space-y-3">
              <figure
                v-if="note.mediaType === 'live' && note.poster && note.mediaSrc"
                class="hidden overflow-hidden rounded-bubble border border-line bg-black md:block"
              >
                <LivePhotoViewer :poster="note.poster" :video-src="note.mediaSrc" :alt="note.title" />
              </figure>
              <div v-else-if="note.mediaType === 'image' && noteImages.length > 1" class="space-y-2">
                <div
                  class="grid gap-2"
                  :class="noteImages.length === 2 || noteImages.length === 4 ? 'grid-cols-2' : 'grid-cols-2 sm:grid-cols-3'"
                >
                  <button
                    v-for="(imgUrl, idx) in noteImages"
                    :key="`${imgUrl}-${idx}`"
                    type="button"
                    class="group relative aspect-square overflow-hidden rounded-[12px] border border-line bg-canvas cursor-zoom-in"
                    :aria-label="`点击放大查看第 ${idx + 1} 张图片`"
                    @click="openLightbox(noteImages, idx, `${note.title} (${idx + 1}/${noteImages.length})`)"
                  >
                    <img
                      :src="imgUrl"
                      :alt="`${note.title} 图片 ${idx + 1}`"
                      class="h-full w-full object-cover transition duration-300 group-hover:scale-[1.03]"
                      loading="lazy"
                    />
                    <a
                      v-if="originalUrlMap[imgUrl]"
                      :href="originalUrlMap[imgUrl]"
                      target="_blank"
                      rel="noopener noreferrer"
                      class="absolute bottom-2 right-2 rounded-full bg-black/65 px-2.5 py-0.5 text-[11px] font-medium text-white backdrop-blur-sm transition hover:bg-black/85"
                      @click.stop
                    >
                      原图
                    </a>
                  </button>
                </div>
                <p class="text-[11px] text-faint">共 {{ noteImages.length }} 张图片，点击任意图片可放大浏览</p>
              </div>
              <figure v-else-if="note.mediaType === 'image' && noteImages.length === 1" class="overflow-hidden rounded-bubble border border-line bg-canvas">
                <button
                  type="button"
                  class="block w-full cursor-zoom-in"
                  aria-label="点击放大查看图片"
                  @click="openLightbox(noteImages, 0, note.title)"
                >
                  <img :src="noteImages[0]" :alt="note.title" class="max-h-[680px] w-full object-contain transition duration-300 hover:opacity-95" />
                </button>
                <div
                  v-if="originalUrlMap[noteImages[0]]"
                  class="flex items-center justify-end border-t border-line/70 bg-surface px-3 py-1.5"
                >
                  <a
                    :href="originalUrlMap[noteImages[0]]"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="inline-flex items-center gap-1 text-[11px] font-medium text-apple-link hover:underline"
                  >
                    查看原图
                    <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5" />
                  </a>
                </div>
              </figure>
              <figure v-else-if="note.mediaType === 'video' && note.mediaSrc" class="overflow-hidden rounded-bubble border border-line bg-black">
                <YmtvVideoPlayer
                  ref="videoRef"
                  :src="note.mediaSrc"
                  :poster="note.poster"
                  :title="note.title"
                  :variants="videoVariants"
                  :original-url="videoOriginalUrl || note.mediaSrc"
                />
                <div class="flex flex-wrap items-center justify-between gap-2 border-t border-white/10 bg-surface px-3 py-1.5 text-[11px] text-faint">
                  <span>
                    <template v-if="videoVariants.length > 0">
                      已提供 {{ videoVariants.map((v) => v.label).join(' / ') }} 与原画切换
                    </template>
                    <template v-else>
                      当前为原视频直放
                    </template>
                  </span>
                  <a
                    :href="videoOriginalUrl || note.mediaSrc"
                    download
                    target="_blank"
                    rel="noopener noreferrer"
                    class="inline-flex items-center gap-1 font-medium text-apple-link hover:underline"
                  >
                    下载原视频
                    <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5" />
                  </a>
                </div>
              </figure>
              <a
                v-if="note.externalVideoUrl"
                :href="note.externalVideoUrl"
                target="_blank"
                rel="noopener noreferrer"
                class="flex items-center justify-between gap-3 rounded-button border border-line bg-canvas px-4 py-2.5 text-[13px] font-medium text-pujiang hover:border-pujiang/35 hover:bg-mist/70"
              >
                <span class="inline-flex min-w-0 items-center gap-2">
                  <FontAwesomeIcon icon="play" class="h-3 w-3 shrink-0" />
                  <span class="truncate">外链高清视频：{{ note.externalVideoUrl }}</span>
                </span>
                <FontAwesomeIcon icon="external-link-alt" class="h-3 w-3 shrink-0" />
              </a>
            </div>

            <div class="whitespace-pre-line text-[15px] leading-[1.9] text-ink/90">
              <template v-for="(seg, idx) in splitTimecodes(note.content)" :key="idx">
                <button
                  v-if="seg.type === 'timecode' && note.mediaType === 'video'"
                  type="button"
                  class="mx-0.5 inline-flex items-center gap-1 rounded bg-pujiang/10 px-1.5 py-0.5 font-mono text-[12px] font-semibold text-pujiang hover:bg-pujiang hover:text-white"
                  @click="jumpToTimecode(seg.seconds)"
                >
                  <FontAwesomeIcon icon="play" class="h-2 w-2" />
                  {{ seg.text }}
                </button>
                <span v-else>{{ seg.text }}</span>
              </template>
            </div>

            <div class="mt-8 flex flex-wrap items-center gap-2 border-t border-line pt-5">
              <button
                type="button"
                class="btn-secondary h-9 touch-manipulation transition-colors duration-150"
                :class="note.likedByCurrentUser ? '!border-red-300/80 !bg-red-50 !text-[#FF2D55] dark:!border-red-800/70 dark:!bg-red-950/60 dark:!text-[#FF375F]' : ''"
                @click="handleLike"
              >
                <span class="like-heart-wrap" :class="likeAnimating ? 'like-heart-burst' : ''">
                  <FontAwesomeIcon
                    icon="heart"
                    class="h-3.5 w-3.5 transition-colors duration-150"
                    :class="[note.likedByCurrentUser ? 'text-[#FF2D55]' : '', likeAnimating ? 'like-pop' : '']"
                  />
                </span>
                {{ note.likedByCurrentUser ? '已点赞' : '点赞' }}
                <span class="tabular-nums">{{ note.likeCount }}</span>
              </button>
              <button
                type="button"
                class="btn-secondary h-9"
                :class="note.bookmarkedByCurrentUser ? '!border-amber-300 !bg-amber-50 !text-amber-900 dark:!border-amber-700/70 dark:!bg-amber-950/60 dark:!text-amber-300' : ''"
                :disabled="bookmarking"
                @click="handleBookmark"
              >
                <FontAwesomeIcon icon="bookmark" class="h-3.5 w-3.5" :class="bookmarkAnimating ? 'like-pop' : ''" />
                {{ note.bookmarkedByCurrentUser ? '已收藏' : '收藏' }}
              </button>
              <button
                type="button"
                class="btn-secondary h-9"
                :class="note.subscribedByCurrentUser ? '!border-pujiang/30 !bg-pujiang/10 !text-pujiang' : ''"
                :disabled="subscribing"
                @click="handleSubscribe"
              >
                <FontAwesomeIcon :icon="note.subscribedByCurrentUser ? 'bell' : 'bell-slash'" class="h-3 w-3" />
                {{ note.subscribedByCurrentUser ? '已关注讨论' : '关注讨论' }}
              </button>
            </div>
          </div>
        </article>

        <!-- 评论与楼中楼 -->
        <section id="note-comments-section" class="rounded-card border border-line bg-surface shadow-soft">
          <div class="flex items-center justify-between border-b border-line px-5 py-4 sm:px-8">
            <h2 class="text-[15px] font-semibold text-ink">
              全部回复 <span class="ml-1 font-normal tabular-nums text-faint">{{ store.currentUser ? note.comments.length : note.commentCount }}</span>
            </h2>
            <span v-if="store.currentUser && note.mediaType === 'video'" class="hidden text-[12px] text-faint sm:inline">
              输入 01:25 等时间码可点击跳转视频
            </span>
          </div>

          <template v-if="store.currentUser">
            <div class="divide-y divide-line/80 px-5 sm:px-8">
            <div v-for="thread in commentThreads" :key="thread.root.id" class="py-5">
              <div
                :id="`comment-${thread.root.id}`"
                class="flex items-start gap-3 rounded-bubble p-1 transition-colors"
                :class="highlightedCommentId === thread.root.id ? 'bg-amber-50 dark:bg-amber-950/35' : ''"
              >
                <RouterLink v-if="getMember(thread.root.authorId)" :to="`/members/${thread.root.authorId}`" class="shrink-0">
                  <AvatarBadge :member="getMember(thread.root.authorId)" :size="32" />
                </RouterLink>
                <AvatarBadge v-else :member="undefined" :size="32" />

                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2 text-[12px]">
                    <div class="flex items-center gap-2">
                      <RouterLink
                        v-if="getMember(thread.root.authorId)"
                        :to="`/members/${thread.root.authorId}`"
                        class="font-semibold text-ink hover:text-pujiang"
                      >
                        {{ getMember(thread.root.authorId)?.name }}
                      </RouterLink>
                      <span v-else class="font-medium text-ink">已离台成员</span>
                      <span v-if="thread.root.authorId === note.authorId" class="rounded bg-pujiang/10 px-1.5 py-0.5 text-[10px] font-medium text-pujiang">
                        楼主
                      </span>
                      <span class="font-mono text-[11px] text-faint">#{{ thread.root.floor }}</span>
                    </div>
                    <time
                      class="shrink-0 text-[11px] tabular-nums text-faint"
                      :datetime="thread.root.createdAt"
                      :title="formatFullTime(thread.root.createdAt)"
                    >{{ stampTime(thread.root.createdAt) }}</time>
                  </div>

                  <p class="mt-1.5 whitespace-pre-line text-[14px] leading-relaxed text-ink/90">
                    <template v-for="(seg, idx) in splitTimecodes(thread.root.content)" :key="idx">
                      <button
                        v-if="seg.type === 'timecode' && note.mediaType === 'video'"
                        type="button"
                        class="mx-0.5 inline-flex items-center gap-1 rounded bg-pujiang/10 px-1.5 py-0.5 font-mono text-[12px] font-semibold text-pujiang hover:bg-pujiang hover:text-white"
                        @click="jumpToTimecode(seg.seconds)"
                      >
                        <FontAwesomeIcon icon="play" class="h-2 w-2" />
                        {{ seg.text }}
                      </button>
                      <span v-else>{{ seg.text }}</span>
                    </template>
                  </p>

                  <button
                    v-if="thread.root.imageUrl"
                    type="button"
                    class="mt-2.5 inline-block cursor-zoom-in overflow-hidden rounded-button border border-line transition hover:opacity-90"
                    aria-label="点击放大查看回复附图"
                    @click="openLightbox(thread.root.imageUrl!, 0, '回复附图')"
                  >
                    <img :src="thread.root.imageUrl" alt="回复附图" class="max-h-56 max-w-full object-contain" loading="lazy" />
                  </button>

                  <div class="mt-2.5 flex items-center gap-4 text-[12px] text-faint">
                    <button
                      type="button"
                      class="inline-flex touch-manipulation items-center gap-1 [@media(hover:hover)]:hover:text-[#FF2D55]"
                      :class="thread.root.likedByCurrentUser ? 'font-medium text-[#FF2D55]' : ''"
                      @click="handleCommentLike(thread.root)"
                    >
                      <span class="like-heart-wrap" :class="animatingCommentIds.has(thread.root.id) ? 'like-heart-burst' : ''">
                        <FontAwesomeIcon
                          icon="heart"
                          class="h-3 w-3"
                          :class="[
                            thread.root.likedByCurrentUser ? 'text-[#FF2D55]' : '',
                            animatingCommentIds.has(thread.root.id) ? 'like-pop' : ''
                          ]"
                        />
                      </span>
                      {{ thread.root.likeCount || '赞' }}
                    </button>
                    <button
                      v-if="store.currentUser"
                      type="button"
                      class="hover:text-ink"
                      @click="replyTarget = { id: thread.root.id, name: getMember(thread.root.authorId)?.name ?? '已离台成员' }"
                    >
                      回复
                    </button>
                    <button
                      v-if="store.currentUser && thread.root.authorId === store.currentUser.id"
                      type="button"
                      class="hover:text-danger"
                      @click="handleDeleteComment(thread.root.id)"
                    >
                      删除
                    </button>
                  </div>
                </div>
              </div>

              <!-- 楼中楼 -->
              <div v-if="thread.replies.length > 0" class="ml-11 mt-3 space-y-2.5 border-l-2 border-line pl-4">
                <div
                  v-for="reply in thread.replies"
                  :id="`comment-${reply.id}`"
                  :key="reply.id"
                  class="rounded-bubble px-3 py-2 text-[13px] transition-colors"
                  :class="highlightedCommentId === reply.id ? 'bg-amber-50 dark:bg-amber-950/35' : 'bg-canvas'"
                >
                  <div class="flex items-center justify-between gap-2 text-[12px]">
                    <div class="flex items-center gap-1.5">
                      <RouterLink
                        v-if="getMember(reply.authorId)"
                        :to="`/members/${reply.authorId}`"
                        class="font-semibold text-ink hover:text-pujiang"
                      >
                        {{ getMember(reply.authorId)?.name }}
                      </RouterLink>
                      <span v-else class="font-medium text-ink">已离台成员</span>
                      <span class="text-faint">回复 @{{ parentAuthorName(reply.replyToId) }}</span>
                      <span class="font-mono text-[11px] text-faint">#{{ reply.floor }}</span>
                    </div>
                    <time
                      class="shrink-0 text-[11px] tabular-nums text-faint"
                      :datetime="reply.createdAt"
                      :title="formatFullTime(reply.createdAt)"
                    >{{ stampTime(reply.createdAt) }}</time>
                  </div>
                  <p class="mt-1 whitespace-pre-line leading-6 text-ink/90">{{ reply.content }}</p>
                  <button
                    v-if="reply.imageUrl"
                    type="button"
                    class="mt-2 inline-block cursor-zoom-in overflow-hidden rounded-button border border-line transition hover:opacity-90"
                    aria-label="点击放大查看回复附图"
                    @click="openLightbox(reply.imageUrl!, 0, '回复附图')"
                  >
                    <img :src="reply.imageUrl" alt="回复附图" class="max-h-44 max-w-full object-contain" loading="lazy" />
                  </button>
                  <div class="mt-1.5 flex items-center gap-3.5 text-[11px] text-faint">
                    <button
                      type="button"
                      class="inline-flex touch-manipulation items-center gap-1 [@media(hover:hover)]:hover:text-[#FF2D55]"
                      :class="reply.likedByCurrentUser ? 'font-medium text-[#FF2D55]' : ''"
                      @click="handleCommentLike(reply)"
                    >
                      <span class="like-heart-wrap" :class="animatingCommentIds.has(reply.id) ? 'like-heart-burst' : ''">
                        <FontAwesomeIcon
                          icon="heart"
                          class="h-2.5 w-2.5"
                          :class="[
                            reply.likedByCurrentUser ? 'text-[#FF2D55]' : '',
                            animatingCommentIds.has(reply.id) ? 'like-pop' : ''
                          ]"
                        />
                      </span>
                      {{ reply.likeCount || '赞' }}
                    </button>
                    <button
                      v-if="store.currentUser"
                      type="button"
                      class="hover:text-ink"
                      @click="replyTarget = { id: reply.id, name: getMember(reply.authorId)?.name ?? '已离台成员' }"
                    >
                      回复
                    </button>
                    <button
                      v-if="store.currentUser && reply.authorId === store.currentUser.id"
                      type="button"
                      class="hover:text-danger"
                      @click="handleDeleteComment(reply.id)"
                    >
                      删除
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <p v-if="commentThreads.length === 0" class="py-10 text-center text-[13px] text-faint">
              还没有回复，来写下第一条评论吧。
            </p>
          </div>

          <div class="border-t border-line px-5 py-5 sm:px-8">
            <form @submit.prevent="handleComment">
              <div v-if="replyTarget" class="mb-2.5 flex items-center justify-between rounded-button bg-mist px-3 py-1.5 text-[12px] text-ink">
                <span>正在回复 @{{ replyTarget.name }}</span>
                <button type="button" class="text-faint hover:text-danger" @click="replyTarget = null">取消</button>
              </div>
              <textarea
                id="comment-content"
                v-model="comment"
                rows="3"
                maxlength="1000"
                :placeholder="store.currentUser ? (replyTarget ? `回复 @${replyTarget.name}…` : '写下你的回复…') : '登录后参与讨论'"
                :disabled="!store.currentUser"
                class="field-input resize-none leading-6"
                @input="commentError = ''"
              />
              <div v-if="commentImagePreview" class="mt-2.5 inline-flex items-center gap-2 rounded-button border border-line bg-canvas p-1.5">
                <img :src="commentImagePreview" alt="待上传附图" class="h-12 w-16 rounded object-cover" />
                <button type="button" class="px-2 text-[12px] text-danger hover:underline" @click="clearCommentImage">移除</button>
              </div>
              <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                <div class="flex items-center gap-3">
                  <input ref="commentImageInput" type="file" accept="image/*" class="sr-only" @change="handleCommentImage" />
                  <button v-if="store.currentUser" type="button" class="btn-secondary h-8 px-2.5 text-[12px]" @click="commentImageInput?.click()">
                    <FontAwesomeIcon icon="images" class="h-3 w-3 text-faint" />
                    附截图
                  </button>
                  <span class="text-[12px]" :class="commentError ? 'text-danger' : 'text-faint'">
                    {{ commentError || `${comment.length} / 1000` }}
                  </span>
                </div>
                <button type="submit" class="btn-primary h-8 px-4 text-[12px]" :disabled="commenting">
                  {{ commenting ? '发送中…' : '发表回复' }}
                </button>
              </div>
            </form>
          </div>
          </template>

          <div v-else class="px-5 py-10 text-center sm:px-8">
            <div class="mx-auto flex h-10 w-10 items-center justify-center rounded-full bg-mist text-faint">
              <FontAwesomeIcon icon="lock" class="h-4 w-4" aria-hidden="true" />
            </div>
            <h3 class="mt-3 text-[14px] font-semibold text-ink">注册或登录后查看评论</h3>
            <p class="mx-auto mt-1.5 max-w-md text-[12px] leading-6 text-faint">
              <template v-if="note.commentCount > 0">
                评论默认不对未登录访客展示，当前主题共有 {{ note.commentCount }} 条回复，注册或登录后即可查看并参与讨论。
              </template>
              <template v-else>
                评论默认不对未登录访客展示，注册或登录后即可查看并发表评论。
              </template>
            </p>
            <div class="mt-5 flex flex-wrap items-center justify-center gap-2.5">
              <RouterLink :to="`/register?redirect=${encodeURIComponent(`/share/${note.id}`)}`" class="btn-primary h-9 px-4 text-[13px]">
                注册账号
              </RouterLink>
              <RouterLink :to="`/login?redirect=${encodeURIComponent(`/share/${note.id}`)}`" class="btn-secondary h-9 px-4 text-[13px]">
                已有账号？登录
              </RouterLink>
            </div>
          </div>
        </section>
      </div>

      <!-- 右侧作者信息 -->
      <aside class="space-y-4 lg:sticky lg:top-[72px]">
        <div class="rounded-card border border-line bg-surface p-5 shadow-soft">
          <RouterLink v-if="author" :to="`/members/${author.id}`" class="flex items-center gap-3 hover:opacity-85">
            <AvatarBadge :member="author" :size="42" />
            <div class="min-w-0">
              <p class="truncate text-[14px] font-semibold text-ink">{{ author.name }}</p>
              <p class="mt-0.5 truncate text-[12px] text-faint">{{ author.cohort }} 届 · {{ author.direction }}</p>
            </div>
          </RouterLink>
          <p class="mt-3 text-[12px] leading-6 text-muted">{{ author?.bio || '育明电视台成员。' }}</p>
          <RouterLink v-if="author" :to="`/members/${author.id}`" class="btn-secondary mt-4 w-full justify-center py-1.5 text-[12px]">
            查看 Ta 的主页
          </RouterLink>
        </div>

        <div class="rounded-card border border-line bg-surface p-5 shadow-soft">
          <h2 class="text-[13px] font-semibold text-ink">主题信息</h2>
          <dl class="mt-3 space-y-2.5 text-[12px]">
            <div class="flex justify-between gap-2"><dt class="text-faint">板块</dt><dd class="font-medium text-ink">{{ note.board }}</dd></div>
            <div class="flex justify-between gap-2"><dt class="text-faint">标签</dt><dd class="text-muted">{{ note.category }}</dd></div>
            <div class="flex justify-between gap-2"><dt class="text-faint">发布</dt><dd class="tabular-nums text-muted">{{ note.publishedAt.slice(0, 10) }}</dd></div>
            <div class="flex justify-between gap-2"><dt class="text-faint">最后回复</dt><dd class="text-muted">{{ relativeTime(note.lastReplyAt || note.publishedAt) }}</dd></div>
          </dl>
        </div>
      </aside>
    </div>

    <AppModal :open="editOpen" title="编辑主题" description="修改标题、板块、正文或关联信息。" width-class="max-w-2xl" @close="editOpen = false">
      <form class="space-y-4" @submit.prevent="submitEdit">
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-ink">标题</span>
          <input v-model="editForm.title" type="text" maxlength="60" class="field-input" />
        </label>
        <div class="grid gap-3 sm:grid-cols-2">
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-ink">板块</span>
            <select v-model="editForm.board" class="field-input">
              <option v-for="b in availableBoards" :key="b" :value="b">{{ b }}</option>
            </select>
          </label>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-ink">标签</span>
            <select v-model="editForm.category" class="field-input">
              <option v-for="c in store.forumCategories" :key="c" :value="c">{{ c }}</option>
            </select>
          </label>
        </div>
        <div class="grid gap-3 sm:grid-cols-2">
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-ink">关联拍摄活动</span>
            <select v-model="editForm.activityId" class="field-input">
              <option value="">不关联活动</option>
              <option v-for="act in store.activities" :key="act.id" :value="act.id">{{ act.name }}</option>
            </select>
          </label>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-ink">外链视频地址</span>
            <input v-model="editForm.externalVideoUrl" type="url" maxlength="500" placeholder="https://..." class="field-input" />
          </label>
        </div>
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-ink">正文</span>
          <textarea v-model="editForm.content" rows="8" maxlength="5000" class="field-input resize-y leading-6" />
        </label>
        <label class="flex cursor-pointer items-center justify-between gap-3 rounded-button border border-line/80 bg-canvas px-3.5 py-2.5 text-[12px]">
          <div>
            <span class="block font-medium text-ink">对游客可见</span>
            <span class="mt-0.5 block text-[11px] text-faint">开启后，游客和未登录访客也能浏览（仅显示昵称）。</span>
          </div>
          <input v-model="editForm.isPublic" type="checkbox" class="h-4 w-4 shrink-0 rounded border-line accent-pujiang" />
        </label>
        <p v-if="editError" class="text-[12px] text-danger">{{ editError }}</p>
        <div class="flex justify-end gap-2 border-t border-line pt-4">
          <button type="button" class="btn-secondary" @click="editOpen = false">取消</button>
          <button type="submit" class="btn-primary" :disabled="editBusy">{{ editBusy ? '保存中…' : '保存修改' }}</button>
        </div>
      </form>
    </AppModal>
    </div>
  </div>
</template>
