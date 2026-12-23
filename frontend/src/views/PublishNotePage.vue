<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useLightbox } from '../composables/useLightbox'
import { useAppStore } from '../stores/app'
import { extractMotionPhotoFromJpeg } from '../lib/livePhoto'
import {
  compressImageFile,
  createVideoPosterFile,
  formatFileSize,
  readVideoDuration
} from '../lib/media'
import type { MediaType } from '../types'
import LivePhotoViewer from '../components/LivePhotoViewer.vue'
import YmtvVideoPlayer from '../components/YmtvVideoPlayer.vue'

type PostMode = 'media' | 'text'
type MediaKind = 'image' | 'video' | 'live'

usePageMeta(
  '发布主题',
  '在育明电视台交流论坛发布图文、实况照片、视频或纯文字讨论帖，记录校园影像与台员交流。'
)

const store = useAppStore()
const route = useRoute()
const router = useRouter()
const { openLightbox } = useLightbox()

const primaryInputRef = ref<HTMLInputElement | null>(null)
const addImagesInputRef = ref<HTMLInputElement | null>(null)
const coverInputRef = ref<HTMLInputElement | null>(null)
const motionVideoInputRef = ref<HTMLInputElement | null>(null)

const postMode = ref<PostMode>(route.query.mode === 'text' ? 'text' : 'media')

// 统一媒体状态（自动兼容单/多图、视频与实况照片）
const MAX_IMAGES = 9
const mediaKind = ref<MediaKind>('image')
const imageItems = ref<{ file: File; previewUrl: string }[]>([])
const coverFile = ref<File | null>(null)
const coverPreviewUrl = ref('')
const coverIsAutoFirstFrame = ref(false)
const videoFile = ref<File | null>(null)
const videoPreviewUrl = ref('')
const autoExtractedLive = ref(false)
const mediaBusy = ref(false)
const keepOriginal = ref(false)

const hasMedia = computed(() => Boolean(imageItems.value.length > 0 || coverFile.value || videoFile.value))
const imagePreviewUrls = computed(() => imageItems.value.map((item) => item.previewUrl))

const title = ref('')
const availableBoards = computed(() =>
  store.forumBoardNames.filter(
    (item) => item !== '公告与版规' || store.hasPermission('note.manage_all')
  )
)
const defaultBoard = computed(() => {
  const preferred = postMode.value === 'text' ? '技术交流' : '成片展映'
  if (availableBoards.value.includes(preferred)) return preferred
  return availableBoards.value[0] ?? '成片展映'
})
const board = ref(defaultBoard.value)
const category = ref('')
const activityId = ref(typeof route.query.activityId === 'string' ? route.query.activityId : '')
const externalVideoUrl = ref('')
const content = ref('')
const isPublic = ref(false)
const error = ref('')
const publishing = ref(false)

watch(availableBoards, (list) => {
  if (list.length > 0 && !list.includes(board.value)) {
    board.value = list[0]
  }
})

const sortedActivities = computed(() =>
  [...store.activities].sort((a, b) => b.date.localeCompare(a.date))
)

function revokeImageItems() {
  imageItems.value.forEach((item) => URL.revokeObjectURL(item.previewUrl))
  imageItems.value = []
}

function removeImageAt(index: number) {
  const removed = imageItems.value.splice(index, 1)
  removed.forEach((item) => URL.revokeObjectURL(item.previewUrl))
  if (imageItems.value.length === 0) {
    coverFile.value = null
    coverPreviewUrl.value = ''
  } else {
    coverFile.value = imageItems.value[0].file
    coverPreviewUrl.value = imageItems.value[0].previewUrl
  }
}

function revokeCover() {
  if (coverPreviewUrl.value && !imageItems.value.some((i) => i.previewUrl === coverPreviewUrl.value)) {
    URL.revokeObjectURL(coverPreviewUrl.value)
  }
  coverPreviewUrl.value = ''
}

function revokeVideo() {
  if (videoPreviewUrl.value) URL.revokeObjectURL(videoPreviewUrl.value)
  videoPreviewUrl.value = ''
}

function clearMedia() {
  revokeImageItems()
  revokeCover()
  revokeVideo()
  coverFile.value = null
  videoFile.value = null
  coverIsAutoFirstFrame.value = false
  autoExtractedLive.value = false
  mediaKind.value = 'image'
  if (primaryInputRef.value) primaryInputRef.value.value = ''
  if (addImagesInputRef.value) addImagesInputRef.value.value = ''
  if (coverInputRef.value) coverInputRef.value.value = ''
  if (motionVideoInputRef.value) motionVideoInputRef.value.value = ''
}

function switchMode(mode: PostMode) {
  postMode.value = mode
  error.value = ''
}

async function handlePrimaryFile(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const files = Array.from(inputEl.files ?? [])
  if (files.length === 0) return

  const first = files[0]
  const allImages = files.every((f) => f.type.startsWith('image/'))
  const hasVideo = files.some((f) => f.type.startsWith('video/'))

  if (!allImages && !first.type.startsWith('video/')) {
    error.value = '请选择图片或视频文件（多选时请全部选择图片）。'
    inputEl.value = ''
    return
  }
  if (hasVideo && files.length > 1) {
    error.value = '视频与图片暂不支持混合多选，请单独选择视频或批量选择最多 9 张图片。'
    inputEl.value = ''
    return
  }
  if (first.type.startsWith('video/') && first.size > 50 * 1024 * 1024) {
    error.value = '视频文件请控制在 50 MB 以内；更长的高清成片可上传封面图并填写外链视频地址。'
    inputEl.value = ''
    return
  }

  error.value = ''
  mediaBusy.value = true
  try {
    if (allImages) {
      if (files.length === 1) {
        const extracted = await extractMotionPhotoFromJpeg(first)
        revokeImageItems()
        revokeCover()
        revokeVideo()
        if (extracted) {
          mediaKind.value = 'live'
          coverFile.value = extracted.coverFile
          coverPreviewUrl.value = URL.createObjectURL(extracted.coverFile)
          videoFile.value = extracted.videoFile
          videoPreviewUrl.value = URL.createObjectURL(extracted.videoFile)
          coverIsAutoFirstFrame.value = false
          autoExtractedLive.value = true
        } else {
          mediaKind.value = 'image'
          const previewUrl = URL.createObjectURL(first)
          imageItems.value = [{ file: first, previewUrl }]
          coverFile.value = first
          coverPreviewUrl.value = previewUrl
          videoFile.value = null
          coverIsAutoFirstFrame.value = false
          autoExtractedLive.value = false
        }
      } else {
        revokeImageItems()
        revokeCover()
        revokeVideo()
        const picked = files.slice(0, MAX_IMAGES)
        if (files.length > MAX_IMAGES) {
          error.value = `最多支持 ${MAX_IMAGES} 张图片，已为你保留前 ${MAX_IMAGES} 张。`
        }
        mediaKind.value = 'image'
        imageItems.value = picked.map((file) => ({
          file,
          previewUrl: URL.createObjectURL(file)
        }))
        coverFile.value = imageItems.value[0].file
        coverPreviewUrl.value = imageItems.value[0].previewUrl
        videoFile.value = null
        coverIsAutoFirstFrame.value = false
        autoExtractedLive.value = false
      }
    } else {
      // 视频或实况短片：自动截取第一帧作为默认封面，短片段（<= 8s）自动识别为实况照片，可一键切换
      revokeImageItems()
      revokeCover()
      revokeVideo()
      videoFile.value = first
      videoPreviewUrl.value = URL.createObjectURL(first)
      autoExtractedLive.value = false

      const [duration, firstFrame] = await Promise.all([
        readVideoDuration(first),
        createVideoPosterFile(first, true).catch(() => null)
      ])
      if (firstFrame) {
        coverFile.value = firstFrame
        coverPreviewUrl.value = URL.createObjectURL(firstFrame)
        coverIsAutoFirstFrame.value = true
      } else {
        coverFile.value = null
        coverIsAutoFirstFrame.value = false
      }
      mediaKind.value = duration > 0 && duration <= 8 ? 'live' : 'video'
    }
  } finally {
    mediaBusy.value = false
    inputEl.value = ''
  }
}

function handleAddMoreImages(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const files = Array.from(inputEl.files ?? []).filter((f) => f.type.startsWith('image/'))
  inputEl.value = ''
  if (files.length === 0) return
  const remaining = MAX_IMAGES - imageItems.value.length
  if (remaining <= 0) {
    error.value = `最多上传 ${MAX_IMAGES} 张图片。`
    return
  }
  const toAdd = files.slice(0, remaining)
  if (files.length > remaining) {
    error.value = `最多上传 ${MAX_IMAGES} 张图片，已追加前 ${remaining} 张。`
  } else {
    error.value = ''
  }
  for (const file of toAdd) {
    imageItems.value.push({ file, previewUrl: URL.createObjectURL(file) })
  }
  if (imageItems.value.length > 0) {
    coverFile.value = imageItems.value[0].file
    coverPreviewUrl.value = imageItems.value[0].previewUrl
  }
}

async function handleCustomCover(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const selected = inputEl.files?.[0]
  if (!selected) return
  if (!selected.type.startsWith('image/')) {
    error.value = '请选择 JPG、PNG 或 WebP 图片作为封面。'
    inputEl.value = ''
    return
  }
  revokeCover()
  coverFile.value = selected
  coverPreviewUrl.value = URL.createObjectURL(selected)
  coverIsAutoFirstFrame.value = false
  error.value = ''
  inputEl.value = ''
}

async function resetCoverToFirstFrame() {
  if (!videoFile.value) return
  mediaBusy.value = true
  try {
    const firstFrame = await createVideoPosterFile(videoFile.value, true)
    revokeCover()
    coverFile.value = firstFrame
    coverPreviewUrl.value = URL.createObjectURL(firstFrame)
    coverIsAutoFirstFrame.value = true
  } catch {
    error.value = '无法截取第一帧封面，请手动选择封面图片。'
  } finally {
    mediaBusy.value = false
  }
}

function handleAttachMotionVideo(event: Event) {
  const inputEl = event.target as HTMLInputElement
  const selected = inputEl.files?.[0]
  if (!selected) return
  if (!selected.type.startsWith('video/')) {
    error.value = '请选择 MP4、MOV 或 WebM 格式的动态视频。'
    inputEl.value = ''
    return
  }
  if (selected.size > 25 * 1024 * 1024) {
    error.value = '实况动态视频请控制在 25 MB 以内。'
    inputEl.value = ''
    return
  }
  revokeVideo()
  videoFile.value = selected
  videoPreviewUrl.value = URL.createObjectURL(selected)
  mediaKind.value = 'live'
  autoExtractedLive.value = false
  error.value = ''
  inputEl.value = ''
}

async function handleSubmit() {
  error.value = ''
  if (postMode.value === 'media' && !hasMedia.value) {
    error.value = '请先上传图片、实况照片或视频，或切换到「只发文字」模式。'
    return
  }
  if (postMode.value === 'text' && !title.value.trim() && !content.value.trim()) {
    error.value = '纯文字主题请至少填写标题或正文。'
    return
  }
  if (!board.value) {
    error.value = '请选择发布板块。'
    return
  }
  if (!category.value) {
    error.value = '请选择内容标签。'
    return
  }
  const trimmedExt = externalVideoUrl.value.trim()
  if (trimmedExt && !/^https?:\/\//i.test(trimmedExt)) {
    error.value = '外链视频地址需以 http:// 或 https:// 开头。'
    return
  }

  publishing.value = true
  try {
    let mediaType: MediaType = 'text'
    let mediaSrc = ''
    let mediaUrls: string[] | undefined
    let poster = ''

    if (postMode.value === 'media') {
      if (mediaKind.value === 'live' && videoFile.value) {
        mediaType = 'live'
        let posterSource = coverFile.value
        if (!posterSource) {
          try {
            posterSource = await createVideoPosterFile(videoFile.value, true)
          } catch {
            posterSource = null
          }
        }
        if (posterSource) {
          const compressedCover = await compressImageFile(posterSource, 1600, 0.86)
          poster = await store.upload(compressedCover)
        } else {
          poster = '/api/site-resource/assets/note-clouds.webp'
        }
        mediaSrc = await store.upload(videoFile.value)
      } else if (mediaKind.value === 'video' && videoFile.value) {
        mediaType = 'video'
        mediaSrc = await store.upload(videoFile.value)
        let posterSource = coverFile.value
        if (!posterSource) {
          try {
            posterSource = await createVideoPosterFile(videoFile.value, true)
          } catch {
            posterSource = null
          }
        }
        if (posterSource) {
          const compressedCover = await compressImageFile(posterSource, 1600, 0.84)
          poster = await store.upload(compressedCover)
        } else {
          poster = '/api/site-resource/assets/note-clouds.webp'
        }
      } else if (imageItems.value.length > 0) {
        mediaType = 'image'
        const uploaded: string[] = []
        for (const item of imageItems.value) {
          const compressed = await compressImageFile(item.file, 1600, 0.84)
          uploaded.push(await store.uploadImage(item.file, compressed, keepOriginal.value, 'posts'))
        }
        mediaUrls = uploaded
        mediaSrc = uploaded[0]
        poster = uploaded[0]
      } else if (coverFile.value) {
        mediaType = 'image'
        const compressed = await compressImageFile(coverFile.value, 1600, 0.84)
        mediaSrc = await store.uploadImage(coverFile.value, compressed, keepOriginal.value, 'posts')
        mediaUrls = [mediaSrc]
        poster = mediaSrc
      }
    }

    const noteId = await store.createNote({
      title: title.value.trim(),
      board: board.value,
      category: category.value,
      content: content.value.trim(),
      mediaType,
      mediaSrc,
      mediaUrls,
      poster,
      activityId: activityId.value || null,
      externalVideoUrl: trimmedExt || null,
      isPublic: isPublic.value
    })
    await router.replace(`/share/${noteId}`)
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '发布失败，请稍后再试。'
  } finally {
    publishing.value = false
  }
}

onBeforeUnmount(() => {
  revokeImageItems()
  revokeCover()
  revokeVideo()
})
</script>

<template>
  <div>
    <section class="page-shell pt-8 md:pt-10">
      <RouterLink to="/share" class="inline-flex items-center gap-2 text-xs font-medium text-muted transition duration-250 hover:text-pujiang">
        <FontAwesomeIcon icon="arrow-left" class="h-2.5 w-2.5" />
        返回交流论坛
      </RouterLink>
      <div class="mt-5 flex flex-col justify-between gap-4 border-b border-line pb-7 sm:flex-row sm:items-end">
        <div>
          <p class="section-eyebrow">NEW FORUM TOPIC</p>
          <h1 class="mt-2 text-[30px] font-semibold tracking-[-0.03em] text-ink sm:text-[36px]">发布新主题</h1>
          <p class="mt-2 text-sm text-muted">支持图文、实况照片、本地视频与纯文字讨论帖。</p>
        </div>
        <div class="flex flex-col items-start gap-2 sm:items-end">
          <div class="inline-flex items-center gap-1 rounded-button border border-line bg-surface p-1 shadow-soft">
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium transition duration-250"
              :class="postMode === 'media' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:text-ink'"
              @click="switchMode('media')"
            >
              <FontAwesomeIcon icon="images" class="h-3 w-3" />
              图文 / 实况 / 视频
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium transition duration-250"
              :class="postMode === 'text' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:text-ink'"
              @click="switchMode('text')"
            >
              <FontAwesomeIcon icon="feather-alt" class="h-3 w-3" />
              只发文字
            </button>
          </div>
          <p class="text-[11px] tracking-[0.04em] text-faint">发布账号：{{ store.currentUser?.name ?? '未登录' }}</p>
        </div>
      </div>
    </section>

    <form class="page-shell mt-7" @submit.prevent="handleSubmit">
      <div
        class="grid items-start gap-6"
        :class="postMode === 'media' ? 'lg:grid-cols-[minmax(0,0.92fr)_minmax(0,1.08fr)]' : 'mx-auto max-w-3xl'"
      >
        <!-- 统一媒体上传区（自动识别图片 / 实况照片 / 视频，缺封面默认截取第一帧） -->
        <div v-if="postMode === 'media'" class="rounded-card border border-line/80 bg-surface p-5 shadow-card sm:p-6">
          <h2 class="text-sm font-semibold text-ink">作品文件</h2>
          <p class="mt-1 text-xs leading-6 text-muted">
            直接上传单张或最多 9 张照片、实况照片或 50 MB 以内视频；实况照片若未单独设置封面，将默认使用第一帧作为封面。
          </p>

          <input
            ref="primaryInputRef"
            type="file"
            accept="image/*,video/*"
            multiple
            class="sr-only"
            aria-label="选择图片、实况或视频"
            @change="handlePrimaryFile"
          />
          <input
            ref="addImagesInputRef"
            type="file"
            accept="image/*"
            multiple
            class="sr-only"
            aria-label="继续添加图片"
            @change="handleAddMoreImages"
          />
          <input
            ref="coverInputRef"
            type="file"
            accept="image/*"
            class="sr-only"
            aria-label="自定义封面图片"
            @change="handleCustomCover"
          />
          <input
            ref="motionVideoInputRef"
            type="file"
            accept="video/mp4,video/quicktime,video/webm,video/*"
            class="sr-only"
            aria-label="补充实况动态视频"
            @change="handleAttachMotionVideo"
          />

          <div v-if="hasMedia" class="mt-5 space-y-3">
            <!-- 多图九宫格预览（当选择了多张图片时） -->
            <div v-if="mediaKind === 'image' && imageItems.length > 1" class="space-y-3">
              <div class="grid grid-cols-3 gap-2">
                <div
                  v-for="(item, idx) in imageItems"
                  :key="item.previewUrl"
                  class="group relative aspect-square overflow-hidden rounded-[12px] border border-line bg-canvas"
                >
                  <button
                    type="button"
                    class="h-full w-full cursor-zoom-in"
                    @click="openLightbox(imagePreviewUrls, idx, `待发布图片 ${idx + 1}/${imageItems.length}`)"
                  >
                    <img :src="item.previewUrl" :alt="`待发布图片 ${idx + 1}`" class="h-full w-full object-cover" />
                  </button>
                  <span
                    v-if="idx === 0"
                    class="pointer-events-none absolute left-1.5 top-1.5 rounded-full bg-black/70 px-2 py-0.5 text-[10px] font-medium text-white"
                  >
                    封面
                  </span>
                  <button
                    type="button"
                    aria-label="移除该图片"
                    class="absolute right-1.5 top-1.5 inline-flex h-6 w-6 items-center justify-center rounded-full bg-black/70 text-white transition hover:bg-danger"
                    @click="removeImageAt(idx)"
                  >
                    <FontAwesomeIcon icon="times" class="h-3 w-3" />
                  </button>
                </div>

                <button
                  v-if="imageItems.length < MAX_IMAGES"
                  type="button"
                  class="flex aspect-square flex-col items-center justify-center gap-1 rounded-[12px] border border-dashed border-line bg-canvas text-muted transition hover:border-pujiang/50 hover:text-pujiang"
                  @click="addImagesInputRef?.click()"
                >
                  <FontAwesomeIcon icon="plus" class="h-4 w-4" />
                  <span class="text-[11px] font-medium">添加图片</span>
                  <span class="text-[10px] text-faint">{{ imageItems.length }}/{{ MAX_IMAGES }}</span>
                </button>
              </div>
              <div class="flex items-center justify-between text-xs text-muted">
                <span>已选 {{ imageItems.length }} 张图片，首张将作为列表封面</span>
                <button type="button" class="text-danger hover:underline" @click="clearMedia">清空重选</button>
              </div>
            </div>

            <!-- 单图 / 实况 / 视频预览舞台 -->
            <div v-else class="relative overflow-hidden rounded-card border border-line bg-black">
              <LivePhotoViewer
                v-if="mediaKind === 'live' && videoPreviewUrl && coverPreviewUrl"
                :poster="coverPreviewUrl"
                :video-src="videoPreviewUrl"
                alt="实况照片预览"
                max-height-class="max-h-[430px]"
              />
              <YmtvVideoPlayer
                v-else-if="videoPreviewUrl"
                :src="videoPreviewUrl"
                :poster="coverPreviewUrl || undefined"
                :lazy="false"
              />
              <button
                v-else-if="coverPreviewUrl"
                type="button"
                class="block w-full cursor-zoom-in"
                @click="openLightbox(coverPreviewUrl, 0, '待发布作品预览')"
              >
                <img
                  :src="coverPreviewUrl"
                  alt="待发布作品预览"
                  class="max-h-[430px] w-full object-contain"
                />
              </button>
              <button
                type="button"
                aria-label="移除已选文件"
                class="absolute right-3 top-3 z-20 inline-flex h-8 w-8 items-center justify-center rounded-full bg-black/75 text-white hover:bg-danger"
                @click="clearMedia"
              >
                <FontAwesomeIcon icon="times-circle" class="h-4 w-4" />
              </button>
            </div>

            <!-- 含视频文件时：一键切换「实况照片」或「普通视频」 -->
            <div v-if="videoFile" class="space-y-2.5 rounded-[var(--radius-md)] border border-line/70 bg-canvas p-3">
              <div class="flex items-center justify-between gap-2">
                <span class="text-xs font-medium text-ink">展示方式</span>
                <div class="inline-flex items-center gap-1 rounded-full border border-line bg-surface p-0.5">
                  <button
                    type="button"
                    class="rounded-full px-3 py-1 text-[11px] font-medium transition-colors"
                    :class="mediaKind === 'live' ? 'bg-pujiang text-white' : 'text-muted hover:text-ink'"
                    @click="mediaKind = 'live'"
                  >
                    实况照片
                  </button>
                  <button
                    type="button"
                    class="rounded-full px-3 py-1 text-[11px] font-medium transition-colors"
                    :class="mediaKind === 'video' ? 'bg-pujiang text-white' : 'text-muted hover:text-ink'"
                    @click="mediaKind = 'video'"
                  >
                    普通视频
                  </button>
                </div>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-2 text-[11px] text-faint">
                <span v-if="autoExtractedLive" class="text-[var(--status-ok)]">已自动识别实况动态画面，长按即可预览</span>
                <span v-else-if="coverIsAutoFirstFrame">当前已自动截取第一帧作为封面</span>
                <span v-else-if="coverFile">已使用自定义封面：{{ coverFile.name }}</span>
                <span v-else>发布时将默认以第一帧作为封面</span>

                <div class="flex items-center gap-2">
                  <button type="button" class="text-apple-link hover:underline" @click="coverInputRef?.click()">
                    {{ coverIsAutoFirstFrame || !coverFile ? '更换封面' : '重选封面' }}
                  </button>
                  <button
                    v-if="!coverIsAutoFirstFrame && videoFile && !autoExtractedLive"
                    type="button"
                    class="text-muted hover:text-ink"
                    @click="resetCoverToFirstFrame"
                  >
                    恢复第一帧
                  </button>
                </div>
              </div>
            </div>

            <!-- 仅选择了单张静态图片时：可继续加图或附加动态视频转为实况照片 -->
            <div v-else-if="imageItems.length === 1 && coverFile" class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border border-line/70 bg-canvas px-3 py-2.5 text-xs">
              <span class="min-w-0 truncate text-muted">
                {{ coverFile.name }}（{{ formatFileSize(coverFile.size) }}）
              </span>
              <div class="flex shrink-0 items-center gap-3">
                <button
                  type="button"
                  class="font-medium text-apple-link hover:underline"
                  @click="addImagesInputRef?.click()"
                >
                  + 继续添加图片
                </button>
                <button
                  type="button"
                  class="font-medium text-apple-link hover:underline"
                  @click="motionVideoInputRef?.click()"
                >
                  + 补充动态视频转为实况
                </button>
              </div>
            </div>

            <label
              v-if="mediaKind === 'image' && (imageItems.length > 0 || coverFile)"
              class="flex cursor-pointer items-center gap-2.5 rounded-[var(--radius-md)] border border-line/70 bg-canvas px-3 py-2.5 text-xs text-ink"
            >
              <input
                v-model="keepOriginal"
                type="checkbox"
                class="h-4 w-4 rounded border-line accent-pujiang"
              />
              <span>保留原图（默认加载压缩 WebP，大图预览可查看原图）</span>
            </label>

            <button type="button" class="btn-secondary w-full justify-center" @click="primaryInputRef?.click()">
              重新选择文件
            </button>
          </div>

          <button
            v-else
            type="button"
            class="mt-5 flex min-h-[320px] w-full flex-col items-center justify-center rounded-card border border-dashed border-line bg-canvas px-6 py-10 text-center transition duration-250 hover:border-pujiang/50 hover:bg-mist/60"
            @click="primaryInputRef?.click()"
          >
            <span class="inline-flex h-14 w-14 items-center justify-center rounded-full bg-surface text-apple-link shadow-soft">
              <FontAwesomeIcon icon="cloud-upload-alt" class="h-5 w-5" />
            </span>
            <span class="mt-4 text-sm font-semibold text-ink">
              {{ mediaBusy ? '正在处理媒体文件…' : '点击上传图片（支持多图）、实况照片或视频' }}
            </span>
            <span class="mt-2 text-xs leading-6 text-muted">
              一次可选 1–9 张照片组成多图帖；支持自动识别实况动态画面；上传短视频默认截取第一帧作封面
            </span>
            <span class="mt-4 inline-flex items-center gap-4 text-[10px] tracking-[0.08em] text-faint">
              <span class="inline-flex items-center gap-1.5"><FontAwesomeIcon icon="images" class="h-2.5 w-2.5" />JPG / PNG / 实况</span>
              <span class="inline-flex items-center gap-1.5"><FontAwesomeIcon icon="video" class="h-2.5 w-2.5" />MP4 / MOV / WebM</span>
            </span>
          </button>
        </div>

        <!-- 右侧 / 主表单区域 -->
        <div class="rounded-card border border-line/80 bg-surface p-5 shadow-card sm:p-6">
          <div class="flex items-center justify-between gap-3">
            <h2 class="text-sm font-semibold text-ink">
              {{ postMode === 'text' ? '纯文字主题' : '主题信息' }}
            </h2>
            <span v-if="postMode === 'text'" class="rounded-label bg-mist px-2.5 py-1 text-[10px] font-medium text-apple-link">
              无需上传媒体文件
            </span>
            <span v-else-if="hasMedia && mediaKind === 'live'" class="rounded-label bg-mist px-2.5 py-1 text-[10px] font-medium text-apple-link">
              将以实况照片发布 · 长按播放
            </span>
          </div>
          <div class="mt-5 space-y-4">
            <label class="block">
              <span class="mb-2 flex items-center justify-between text-xs font-medium text-ink">标题（选填）<span class="font-normal text-faint">{{ title.length }} / 60</span></span>
              <input v-model="title" type="text" placeholder="选填，留空将自动按正文或媒体生成标题" maxlength="60" class="field-input" />
            </label>

            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">所属板块</span>
                <select v-model="board" class="field-input">
                  <option v-for="item in availableBoards" :key="item" :value="item">{{ item }}</option>
                </select>
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">内容标签</span>
                <select v-model="category" class="field-input">
                  <option value="">请选择一个标签</option>
                  <option v-for="item in store.forumCategories" :key="item" :value="item">{{ item }}</option>
                </select>
              </label>
            </div>

            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">关联拍摄活动（选填）</span>
                <select v-model="activityId" class="field-input">
                  <option value="">不关联活动</option>
                  <option v-for="act in sortedActivities" :key="act.id" :value="act.id">
                    {{ act.name }}（{{ act.date }}）
                  </option>
                </select>
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">外链视频地址（选填）</span>
                <input
                  v-model="externalVideoUrl"
                  type="url"
                  maxlength="500"
                  placeholder="如 B 站 / 校内网盘链接 https://..."
                  class="field-input"
                />
              </label>
            </div>

            <label class="block">
              <span class="mb-2 flex items-center justify-between text-xs font-medium text-ink">
                正文（选填）
                <span class="font-normal" :class="content.length >= 4800 ? 'text-danger' : 'text-faint'">{{ content.length }} / 5000</span>
              </span>
              <textarea
                v-model="content"
                :placeholder="postMode === 'text' ? '选填（标题与正文至少填写一项）…' : '选填，可写下拍摄思路、校园瞬间或后期参数；视频支持 01:25 时间码定位。'"
                maxlength="5000"
                :rows="postMode === 'text' ? 14 : 11"
                class="field-input resize-y leading-7"
              />
            </label>
          </div>

          <label class="mt-4 flex cursor-pointer items-center justify-between gap-3 rounded-button border border-line/80 bg-canvas px-3.5 py-3 text-xs">
            <div>
              <span class="block font-medium text-ink">对游客可见</span>
              <span class="mt-0.5 block text-[11px] text-faint">开启后，未登录访客和游客账号也能查看这篇帖子（并会对外部隐去真名，仅显示昵称）。</span>
            </div>
            <input
              v-model="isPublic"
              type="checkbox"
              class="h-4 w-4 shrink-0 rounded border-line accent-pujiang"
            />
          </label>

          <p v-if="error" role="alert" class="mt-5 rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-xs leading-5 text-[var(--status-danger-text)]">{{ error }}</p>

          <div class="mt-6 flex flex-col-reverse items-stretch gap-3 border-t border-line/80 pt-5 sm:flex-row sm:items-center sm:justify-end">
            <RouterLink to="/share" class="btn-secondary justify-center">取消</RouterLink>
            <button type="submit" class="btn-primary justify-center" :disabled="publishing || mediaBusy">
              {{ publishing ? '正在发布…' : hasMedia && mediaKind === 'live' ? '发布实况照片' : '发布主题' }}
            </button>
          </div>
        </div>
      </div>
    </form>
  </div>
</template>
