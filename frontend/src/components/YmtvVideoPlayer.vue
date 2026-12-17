<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { MediaVariant } from '../lib/media'

const props = withDefaults(
  defineProps<{
    src: string
    poster?: string
    title?: string
    /** 默认懒挂载 <video>，点击播放前 0 解码内存与 0 带宽占用 */
    lazy?: boolean
    /** 服务端转码生成的多码流 WebM 变体列表 */
    variants?: MediaVariant[]
    /** 原始视频下载/播放地址 */
    originalUrl?: string
  }>(),
  {
    poster: '',
    title: '',
    lazy: true,
    variants: () => [],
    originalUrl: ''
  }
)

const containerRef = ref<HTMLElement | null>(null)
const videoRef = ref<HTMLVideoElement | null>(null)
const progressRef = ref<HTMLElement | null>(null)

const hydrated = ref(!props.lazy)
const isPlaying = ref(false)
const isBuffering = ref(false)
const isEnded = ref(false)
const hasError = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const bufferedPercent = ref(0)
const volume = ref(1)
const isMuted = ref(false)
const playbackRate = ref(1)
const isFullscreen = ref(false)
const isPiP = ref(false)

const controlsVisible = ref(true)
const speedMenuOpen = ref(false)
const qualityMenuOpen = ref(false)
const selectedQuality = ref<string>('auto')
const isScrubbing = ref(false)

const qualityOptions = computed(() => {
  const list: Array<{ label: string; url: string }> = []
  const sorted = [...(props.variants ?? [])].sort((a, b) => b.height - a.height)
  for (const v of sorted) {
    list.push({ label: v.label, url: v.url })
  }
  const orig = props.originalUrl || props.src
  if (orig && !list.some((item) => item.url === orig)) {
    list.push({ label: '原画', url: orig })
  }
  return list
})

const activeQualityOption = computed(() => {
  if (qualityOptions.value.length === 0) {
    return { label: '原画', url: props.src }
  }
  if (selectedQuality.value === 'auto') {
    return qualityOptions.value[0]
  }
  return qualityOptions.value.find((item) => item.label === selectedQuality.value) ?? qualityOptions.value[0]
})

const activeSrc = computed(() => activeQualityOption.value.url || props.src)
const downloadUrl = computed(() => props.originalUrl || props.src)
const hoverRatio = ref<number | null>(null)
const hudMessage = ref('')
const pendingSeekSeconds = ref<number | null>(null)

const SPEED_OPTIONS = [0.5, 0.75, 1, 1.25, 1.5, 2]

let hideControlsTimer: number | undefined
let hudTimer: number | undefined
let lastTapTime = 0
let lastTapZone: 'left' | 'center' | 'right' = 'center'
let singleTapTimer: number | undefined

const supportsPiP = computed(
  () => typeof document !== 'undefined' && 'pictureInPictureEnabled' in document && document.pictureInPictureEnabled
)

const playedPercent = computed(() => {
  if (!duration.value || !Number.isFinite(duration.value)) return 0
  return Math.min(100, Math.max(0, (currentTime.value / duration.value) * 100))
})

const hoverTimeLabel = computed(() => {
  if (hoverRatio.value === null || !duration.value) return ''
  return formatClock(hoverRatio.value * duration.value)
})

function formatClock(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return '00:00'
  const total = Math.floor(sec)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h > 0) {
    return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function showHud(text: string) {
  hudMessage.value = text
  if (hudTimer) window.clearTimeout(hudTimer)
  hudTimer = window.setTimeout(() => {
    hudMessage.value = ''
  }, 900)
}

function scheduleHideControls() {
  if (hideControlsTimer) window.clearTimeout(hideControlsTimer)
  if (!isPlaying.value || speedMenuOpen.value || qualityMenuOpen.value || isScrubbing.value) return
  hideControlsTimer = window.setTimeout(() => {
    if (isPlaying.value && !speedMenuOpen.value && !qualityMenuOpen.value && !isScrubbing.value) {
      controlsVisible.value = false
    }
  }, 2600)
}

function revealControls() {
  controlsVisible.value = true
  scheduleHideControls()
}

async function hydrateAndPlay(seekSec?: number) {
  hasError.value = false
  if (typeof seekSec === 'number') {
    pendingSeekSeconds.value = seekSec
  }
  if (!hydrated.value) {
    hydrated.value = true
    await nextTick()
  }
  const el = videoRef.value
  if (!el) return
  el.playbackRate = playbackRate.value
  el.muted = isMuted.value
  el.volume = volume.value
  if (typeof seekSec === 'number' && el.readyState >= 1) {
    el.currentTime = Math.max(0, Math.min(seekSec, el.duration || seekSec))
    pendingSeekSeconds.value = null
  }
  isBuffering.value = true
  try {
    await el.play()
  } catch {
    isBuffering.value = false
  }
}

function togglePlay() {
  if (!hydrated.value) {
    void hydrateAndPlay()
    return
  }
  const el = videoRef.value
  if (!el) return
  if (el.paused || el.ended) {
    if (el.ended) el.currentTime = 0
    isEnded.value = false
    void el.play().catch(() => {})
  } else {
    el.pause()
  }
  revealControls()
}

function seekBy(delta: number) {
  const el = videoRef.value
  if (!el) return
  const target = Math.max(0, Math.min((el.duration || duration.value || 0), el.currentTime + delta))
  el.currentTime = target
  currentTime.value = target
  isEnded.value = false
  showHud(delta > 0 ? `+${delta}s` : `${delta}s`)
  revealControls()
}

async function seekTo(seconds: number) {
  containerRef.value?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  await hydrateAndPlay(seconds)
  showHud(`跳转至 ${formatClock(seconds)}`)
  revealControls()
}

function pause() {
  videoRef.value?.pause()
}

function play() {
  void hydrateAndPlay()
}

function updateBuffered() {
  const el = videoRef.value
  if (!el || !el.duration || !el.buffered.length) {
    bufferedPercent.value = 0
    return
  }
  const end = el.buffered.end(el.buffered.length - 1)
  bufferedPercent.value = Math.min(100, Math.max(0, (end / el.duration) * 100))
}

function onLoadedMetadata() {
  const el = videoRef.value
  if (!el) return
  duration.value = Number.isFinite(el.duration) ? el.duration : 0
  el.playbackRate = playbackRate.value
  if (pendingSeekSeconds.value !== null) {
    const target = Math.max(0, Math.min(pendingSeekSeconds.value, duration.value || pendingSeekSeconds.value))
    el.currentTime = target
    currentTime.value = target
    pendingSeekSeconds.value = null
  }
  updateBuffered()
}

function onTimeUpdate() {
  const el = videoRef.value
  if (!el || isScrubbing.value) return
  currentTime.value = el.currentTime
  updateBuffered()
}

function onPlay() {
  isPlaying.value = true
  isEnded.value = false
  isBuffering.value = false
  hasError.value = false
  scheduleHideControls()
}

function onPause() {
  isPlaying.value = false
  isBuffering.value = false
  controlsVisible.value = true
  if (hideControlsTimer) window.clearTimeout(hideControlsTimer)
}

function onEnded() {
  isPlaying.value = false
  isEnded.value = true
  isBuffering.value = false
  controlsVisible.value = true
}

function onWaiting() {
  if (isPlaying.value) isBuffering.value = true
}

function onCanPlay() {
  isBuffering.value = false
  updateBuffered()
}

function onError() {
  isBuffering.value = false
  isPlaying.value = false
  hasError.value = true
  controlsVisible.value = true
}

function ratioFromClientX(clientX: number): number {
  const bar = progressRef.value
  if (!bar) return 0
  const rect = bar.getBoundingClientRect()
  if (!rect.width) return 0
  return Math.min(1, Math.max(0, (clientX - rect.left) / rect.width))
}

function applyScrub(clientX: number) {
  const el = videoRef.value
  if (!el || !duration.value) return
  const ratio = ratioFromClientX(clientX)
  const nextTime = ratio * duration.value
  currentTime.value = nextTime
  el.currentTime = nextTime
  isEnded.value = false
}

function onProgressPointerDown(event: PointerEvent) {
  const bar = progressRef.value
  if (!bar || !duration.value) return
  event.stopPropagation()
  isScrubbing.value = true
  bar.setPointerCapture?.(event.pointerId)
  applyScrub(event.clientX)
  revealControls()
}

function onProgressPointerMove(event: PointerEvent) {
  hoverRatio.value = ratioFromClientX(event.clientX)
  if (isScrubbing.value) {
    applyScrub(event.clientX)
  }
}

function onProgressPointerUp(event: PointerEvent) {
  if (!isScrubbing.value) return
  isScrubbing.value = false
  progressRef.value?.releasePointerCapture?.(event.pointerId)
  scheduleHideControls()
}

function onProgressPointerLeave() {
  if (!isScrubbing.value) hoverRatio.value = null
}

function toggleMute() {
  const el = videoRef.value
  isMuted.value = !isMuted.value
  if (el) el.muted = isMuted.value
  if (!isMuted.value && volume.value === 0) {
    volume.value = 0.6
    if (el) el.volume = 0.6
  }
  showHud(isMuted.value ? '已静音' : `音量 ${Math.round(volume.value * 100)}%`)
  revealControls()
}

function onVolumeInput(event: Event) {
  const val = Number((event.target as HTMLInputElement).value)
  volume.value = val
  isMuted.value = val === 0
  const el = videoRef.value
  if (el) {
    el.volume = val
    el.muted = isMuted.value
  }
  revealControls()
}

function selectSpeed(rate: number) {
  playbackRate.value = rate
  speedMenuOpen.value = false
  if (videoRef.value) {
    videoRef.value.playbackRate = rate
  }
  showHud(`${rate}x 倍速`)
  scheduleHideControls()
}

async function selectQuality(label: string) {
  if (activeQualityOption.value.label === label) {
    qualityMenuOpen.value = false
    return
  }
  const el = videoRef.value
  const savedTime = el ? el.currentTime : currentTime.value
  const wasPlaying = el ? !el.paused && !el.ended : false
  selectedQuality.value = label
  qualityMenuOpen.value = false
  showHud(`切换至 ${label}`)
  await nextTick()
  if (videoRef.value) {
    pendingSeekSeconds.value = savedTime > 0 ? savedTime : null
    videoRef.value.playbackRate = playbackRate.value
    videoRef.value.load()
    if (wasPlaying) {
      try {
        await videoRef.value.play()
      } catch {
        // 等待用户手势
      }
    }
  }
  scheduleHideControls()
}

async function togglePiP() {
  const el = videoRef.value
  if (!el || !supportsPiP.value) return
  try {
    if (document.pictureInPictureElement) {
      await document.exitPictureInPicture()
      isPiP.value = false
    } else {
      await el.requestPictureInPicture()
      isPiP.value = true
    }
  } catch {
    // ignore unsupported PiP state
  }
}

async function toggleFullscreen() {
  const box = containerRef.value as (HTMLElement & { webkitRequestFullscreen?: () => Promise<void> }) | null
  const el = videoRef.value as (HTMLVideoElement & { webkitEnterFullscreen?: () => void }) | null
  if (!box) return
  const doc = document as Document & {
    webkitFullscreenElement?: Element | null
    webkitExitFullscreen?: () => Promise<void>
  }
  try {
    if (doc.fullscreenElement || doc.webkitFullscreenElement) {
      if (doc.exitFullscreen) await doc.exitFullscreen()
      else if (doc.webkitExitFullscreen) await doc.webkitExitFullscreen()
    } else if (box.requestFullscreen) {
      await box.requestFullscreen()
    } else if (box.webkitRequestFullscreen) {
      await box.webkitRequestFullscreen()
    } else if (el?.webkitEnterFullscreen) {
      // iOS Safari 原生全屏视频回退
      el.webkitEnterFullscreen()
    }
  } catch {
    if (el?.webkitEnterFullscreen) el.webkitEnterFullscreen()
  }
  revealControls()
}

function onStageClick(event: MouseEvent) {
  if (speedMenuOpen.value || qualityMenuOpen.value) {
    speedMenuOpen.value = false
    qualityMenuOpen.value = false
    return
  }
  const box = containerRef.value
  if (!box) return
  const rect = box.getBoundingClientRect()
  const relX = (event.clientX - rect.left) / Math.max(1, rect.width)
  const zone: 'left' | 'center' | 'right' = relX < 0.3 ? 'left' : relX > 0.7 ? 'right' : 'center'
  const now = Date.now()

  // 检测双击 / 移动端双击快退快进
  if (now - lastTapTime < 280 && zone === lastTapZone) {
    if (singleTapTimer) {
      window.clearTimeout(singleTapTimer)
      singleTapTimer = undefined
    }
    lastTapTime = 0
    if (zone === 'left') {
      seekBy(-10)
    } else if (zone === 'right') {
      seekBy(10)
    } else {
      void toggleFullscreen()
    }
    return
  }

  lastTapTime = now
  lastTapZone = zone

  const isTouch = window.matchMedia('(hover: none)').matches
  if (isTouch) {
    // 移动端：单击切换控制栏显示/隐藏，避免误暂停
    singleTapTimer = window.setTimeout(() => {
      if (controlsVisible.value && isPlaying.value) {
        controlsVisible.value = false
      } else {
        revealControls()
      }
    }, 240)
  } else {
    // 电脑端：单击画面即播放/暂停
    singleTapTimer = window.setTimeout(() => {
      togglePlay()
    }, 180)
  }
}

function onKeyDown(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) {
    return
  }
  if (event.key === ' ' || event.key === 'k' || event.key === 'K') {
    event.preventDefault()
    togglePlay()
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault()
    seekBy(-5)
  } else if (event.key === 'ArrowRight') {
    event.preventDefault()
    seekBy(5)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    const next = Math.min(1, Math.round((volume.value + 0.1) * 10) / 10)
    volume.value = next
    isMuted.value = false
    if (videoRef.value) {
      videoRef.value.volume = next
      videoRef.value.muted = false
    }
    showHud(`音量 ${Math.round(next * 100)}%`)
  } else if (event.key === 'ArrowDown') {
    event.preventDefault()
    const next = Math.max(0, Math.round((volume.value - 0.1) * 10) / 10)
    volume.value = next
    isMuted.value = next === 0
    if (videoRef.value) {
      videoRef.value.volume = next
      videoRef.value.muted = isMuted.value
    }
    showHud(next === 0 ? '已静音' : `音量 ${Math.round(next * 100)}%`)
  } else if (event.key === 'm' || event.key === 'M') {
    event.preventDefault()
    toggleMute()
  } else if (event.key === 'f' || event.key === 'F') {
    event.preventDefault()
    void toggleFullscreen()
  }
}

function onFullscreenChange() {
  const doc = document as Document & { webkitFullscreenElement?: Element | null }
  isFullscreen.value = Boolean(doc.fullscreenElement || doc.webkitFullscreenElement)
}

function releaseVideoMemory() {
  const el = videoRef.value
  if (!el) return
  try {
    el.pause()
    el.removeAttribute('src')
    el.load()
  } catch {
    // ignore cleanup errors
  }
}

watch(
  () => props.src,
  () => {
    releaseVideoMemory()
    selectedQuality.value = 'auto'
    qualityMenuOpen.value = false
    isPlaying.value = false
    isBuffering.value = false
    isEnded.value = false
    hasError.value = false
    currentTime.value = 0
    duration.value = 0
    bufferedPercent.value = 0
    hydrated.value = !props.lazy
  }
)

onMounted(() => {
  document.addEventListener('fullscreenchange', onFullscreenChange)
  document.addEventListener('webkitfullscreenchange', onFullscreenChange)
})

onBeforeUnmount(() => {
  if (hideControlsTimer) window.clearTimeout(hideControlsTimer)
  if (hudTimer) window.clearTimeout(hudTimer)
  if (singleTapTimer) window.clearTimeout(singleTapTimer)
  document.removeEventListener('fullscreenchange', onFullscreenChange)
  document.removeEventListener('webkitfullscreenchange', onFullscreenChange)
  // 主动卸载视频缓冲并释放硬件解码器内存
  releaseVideoMemory()
})

defineExpose({ seekTo, pause, play })
</script>

<template>
  <div
    ref="containerRef"
    tabindex="0"
    class="group relative aspect-video w-full select-none overflow-hidden bg-black text-white outline-none focus-visible:ring-2 focus-visible:ring-pujiang"
    :class="isFullscreen ? 'flex h-screen w-screen items-center justify-center' : ''"
    @mousemove="revealControls"
    @mouseleave="isPlaying && !speedMenuOpen && !qualityMenuOpen && !isScrubbing ? (controlsVisible = false) : undefined"
    @keydown="onKeyDown"
  >
    <!-- 懒加载封面阶段：未点击播放前不创建 <video> 解码实例，零视频内存占用 -->
    <template v-if="!hydrated">
      <img
        v-if="poster"
        :src="poster"
        :alt="title || '视频封面'"
        loading="lazy"
        decoding="async"
        class="h-full w-full object-contain"
      />
      <div
        v-else
        class="flex h-full w-full items-center justify-center bg-[#0d0d10]"
        aria-hidden="true"
      >
        <svg class="h-12 w-12 text-white/25" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <rect x="2" y="4" width="20" height="16" rx="3" />
          <path d="M10 9l5 3-5 3V9z" fill="currentColor" stroke="none" />
        </svg>
      </div>
      <button
        type="button"
        aria-label="播放视频"
        class="absolute inset-0 flex touch-manipulation items-center justify-center bg-black/25 transition-colors hover:bg-black/35"
        @click="hydrateAndPlay()"
      >
        <span class="flex h-16 w-16 items-center justify-center rounded-full border border-white/30 bg-black/60 text-white shadow-lift backdrop-blur-md transition-transform duration-200 group-hover:scale-105 active:scale-95">
          <svg class="ml-1 h-7 w-7" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M8 5.14v13.72a1 1 0 0 0 1.52.85l11.02-6.86a1 1 0 0 0 0-1.7L9.52 4.29A1 1 0 0 0 8 5.14z" />
          </svg>
        </span>
      </button>
    </template>

    <!-- 实际播放阶段：原生流式 Range 分片解码，关闭页面自动释放内存 -->
    <template v-else>
      <video
        ref="videoRef"
        :src="activeSrc"
        :poster="poster || undefined"
        playsinline
        webkit-playsinline="true"
        preload="metadata"
        class="h-full w-full object-contain"
        @click="onStageClick"
        @loadedmetadata="onLoadedMetadata"
        @timeupdate="onTimeUpdate"
        @progress="updateBuffered"
        @play="onPlay"
        @pause="onPause"
        @ended="onEnded"
        @waiting="onWaiting"
        @canplay="onCanPlay"
        @error="onError"
      >
        当前浏览器不支持视频播放。
      </video>

      <!-- 缓冲动画 -->
      <div
        v-if="isBuffering && !hasError"
        class="pointer-events-none absolute inset-0 flex items-center justify-center"
        aria-live="polite"
      >
        <span class="flex h-12 w-12 items-center justify-center rounded-full bg-black/55 backdrop-blur-sm">
          <span class="h-6 w-6 animate-spin rounded-full border-2 border-white/25 border-t-white" />
        </span>
      </div>

      <!-- 快捷操作 HUD 提示（快进/快退/音量/倍速） -->
      <Transition name="modal">
        <div
          v-if="hudMessage"
          class="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-black/70 px-3.5 py-1.5 text-[13px] font-medium tabular-nums text-white backdrop-blur-sm"
        >
          {{ hudMessage }}
        </div>
      </Transition>

      <!-- 居中暂停/重播大按钮 -->
      <button
        v-if="(!isPlaying || isEnded) && !isBuffering && !hasError"
        type="button"
        :aria-label="isEnded ? '重新播放' : '播放视频'"
        class="absolute left-1/2 top-1/2 flex h-14 w-14 -translate-x-1/2 -translate-y-1/2 touch-manipulation items-center justify-center rounded-full border border-white/25 bg-black/60 text-white shadow-lift backdrop-blur-md transition-transform duration-150 hover:scale-105 active:scale-95"
        @click.stop="togglePlay"
      >
        <svg v-if="isEnded" class="h-6 w-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
          <path d="M3 3v5h5" />
        </svg>
        <svg v-else class="ml-0.5 h-6 w-6" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M8 5.14v13.72a1 1 0 0 0 1.52.85l11.02-6.86a1 1 0 0 0 0-1.7L9.52 4.29A1 1 0 0 0 8 5.14z" />
        </svg>
      </button>

      <!-- 播放失败重试提示 -->
      <div
        v-if="hasError"
        class="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-black/80 px-4 text-center"
      >
        <p class="text-[13px] text-white/85">视频加载失败，请检查网络或格式后重试</p>
        <button
          type="button"
          class="rounded-full bg-white px-4 py-1.5 text-[12px] font-medium text-[#1D1D1F] transition-opacity hover:opacity-90"
          @click.stop="hydrateAndPlay(currentTime)"
        >
          重新加载
        </button>
      </div>

      <!-- 底部控制栏 -->
      <div
        class="absolute inset-x-0 bottom-0 z-10 bg-gradient-to-t from-black/85 via-black/45 to-transparent px-3 pb-2.5 pt-8 transition-opacity duration-200 sm:px-4 sm:pb-3"
        :class="controlsVisible || !isPlaying ? 'opacity-100' : 'pointer-events-none opacity-0'"
        @click.stop
      >
        <!-- 进度条（含缓冲条与悬浮时间预览） -->
        <div
          ref="progressRef"
          role="slider"
          aria-label="播放进度"
          :aria-valuemin="0"
          :aria-valuemax="Math.round(duration)"
          :aria-valuenow="Math.round(currentTime)"
          class="group/bar relative flex h-5 cursor-pointer touch-none items-center"
          @pointerdown="onProgressPointerDown"
          @pointermove="onProgressPointerMove"
          @pointerup="onProgressPointerUp"
          @pointercancel="onProgressPointerUp"
          @pointerleave="onProgressPointerLeave"
        >
          <!-- 悬浮时间气泡 -->
          <span
            v-if="hoverRatio !== null && duration > 0"
            class="pointer-events-none absolute -top-7 -translate-x-1/2 rounded bg-black/80 px-1.5 py-0.5 font-mono text-[11px] tabular-nums text-white"
            :style="{ left: `${Math.min(94, Math.max(6, hoverRatio * 100))}%` }"
          >
            {{ hoverTimeLabel }}
          </span>
          <!-- 轨道 -->
          <div class="relative h-1 w-full overflow-hidden rounded-full bg-white/25 transition-all group-hover/bar:h-1.5">
            <div
              class="absolute inset-y-0 left-0 bg-white/35"
              :style="{ width: `${bufferedPercent}%` }"
            />
            <div
              class="absolute inset-y-0 left-0 bg-pujiang"
              :style="{ width: `${playedPercent}%` }"
            />
          </div>
          <!-- 拖拽圆点 -->
          <span
            class="pointer-events-none absolute h-3 w-3 -translate-x-1/2 rounded-full bg-white shadow transition-transform duration-100"
            :class="isScrubbing ? 'scale-125' : 'scale-0 group-hover/bar:scale-100'"
            :style="{ left: `${playedPercent}%` }"
          />
        </div>

        <!-- 按钮控制行 -->
        <div class="mt-0.5 flex items-center justify-between gap-2">
          <div class="flex items-center gap-2 sm:gap-3">
            <!-- 播放 / 暂停 -->
            <button
              type="button"
              :aria-label="isPlaying ? '暂停' : '播放'"
              class="flex h-8 w-8 touch-manipulation items-center justify-center rounded-full text-white transition-colors hover:bg-white/15"
              @click="togglePlay"
            >
              <svg v-if="isPlaying" class="h-4 w-4" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <rect x="6" y="4" width="4" height="16" rx="1" />
                <rect x="14" y="4" width="4" height="16" rx="1" />
              </svg>
              <svg v-else class="ml-0.5 h-4 w-4" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <path d="M8 5.14v13.72a1 1 0 0 0 1.52.85l11.02-6.86a1 1 0 0 0 0-1.7L9.52 4.29A1 1 0 0 0 8 5.14z" />
              </svg>
            </button>

            <!-- 时间显示 -->
            <span class="font-mono text-[11px] tabular-nums text-white/90 sm:text-[12px]">
              {{ formatClock(currentTime) }}
              <span class="mx-0.5 text-white/45">/</span>
              <span class="text-white/70">{{ formatClock(duration) }}</span>
            </span>
          </div>

          <div class="flex items-center gap-1 sm:gap-1.5">
            <!-- 清晰度切换（当有多码流 WebM 变体时显示） -->
            <div v-if="qualityOptions.length > 1" class="relative">
              <button
                type="button"
                aria-label="清晰度切换"
                :aria-expanded="qualityMenuOpen"
                class="flex h-8 touch-manipulation items-center rounded-full px-2 text-[11px] font-medium tabular-nums text-white/90 transition-colors hover:bg-white/15 sm:text-[12px]"
                @click="qualityMenuOpen = !qualityMenuOpen; speedMenuOpen = false"
              >
                {{ activeQualityOption.label }}
              </button>
              <div
                v-if="qualityMenuOpen"
                class="absolute bottom-10 right-0 z-20 w-24 overflow-hidden rounded-[12px] border border-white/15 bg-black/90 p-1 shadow-lift backdrop-blur-md"
              >
                <button
                  v-for="opt in qualityOptions"
                  :key="opt.label"
                  type="button"
                  class="flex w-full items-center justify-center rounded-[8px] py-1.5 text-[12px] tabular-nums transition-colors"
                  :class="activeQualityOption.label === opt.label ? 'bg-pujiang text-white font-semibold' : 'text-white/80 hover:bg-white/15 hover:text-white'"
                  @click="selectQuality(opt.label)"
                >
                  {{ opt.label }}
                </button>
              </div>
            </div>

            <!-- 下载原视频 -->
            <a
              v-if="downloadUrl"
              :href="downloadUrl"
              download
              target="_blank"
              rel="noopener noreferrer"
              title="下载原视频"
              aria-label="下载原视频"
              class="flex h-8 w-8 touch-manipulation items-center justify-center rounded-full text-white/90 transition-colors hover:bg-white/15"
              @click.stop
            >
              <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                <polyline points="7 10 12 15 17 10" />
                <line x1="12" y1="15" x2="12" y2="3" />
              </svg>
            </a>

            <!-- 倍速选择 -->
            <div class="relative">
              <button
                type="button"
                aria-label="播放倍速"
                :aria-expanded="speedMenuOpen"
                class="flex h-8 touch-manipulation items-center rounded-full px-2 text-[11px] font-medium tabular-nums text-white/90 transition-colors hover:bg-white/15 sm:text-[12px]"
                @click="speedMenuOpen = !speedMenuOpen"
              >
                {{ playbackRate === 1 ? '倍速' : `${playbackRate}x` }}
              </button>
              <div
                v-if="speedMenuOpen"
                class="absolute bottom-10 right-0 z-20 w-20 overflow-hidden rounded-[12px] border border-white/15 bg-black/90 p-1 shadow-lift backdrop-blur-md"
              >
                <button
                  v-for="rate in SPEED_OPTIONS"
                  :key="rate"
                  type="button"
                  class="flex w-full items-center justify-center rounded-[8px] py-1.5 text-[12px] tabular-nums transition-colors"
                  :class="playbackRate === rate ? 'bg-pujiang text-white font-semibold' : 'text-white/80 hover:bg-white/15 hover:text-white'"
                  @click="selectSpeed(rate)"
                >
                  {{ rate }}x
                </button>
              </div>
            </div>

            <!-- 静音 + 音量滑块（桌面端显示滑块） -->
            <div class="group/vol flex items-center">
              <button
                type="button"
                :aria-label="isMuted || volume === 0 ? '取消静音' : '静音'"
                class="flex h-8 w-8 touch-manipulation items-center justify-center rounded-full text-white transition-colors hover:bg-white/15"
                @click="toggleMute"
              >
                <svg v-if="isMuted || volume === 0" class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M11 5L6 9H2v6h4l5 4V5z" />
                  <line x1="23" y1="9" x2="17" y2="15" />
                  <line x1="17" y1="9" x2="23" y2="15" />
                </svg>
                <svg v-else class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M11 5L6 9H2v6h4l5 4V5z" />
                  <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
                  <path v-if="volume > 0.5" d="M19.07 4.93a10 10 0 0 1 0 14.14" />
                </svg>
              </button>
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                :value="isMuted ? 0 : volume"
                aria-label="音量"
                class="hidden h-1 w-0 cursor-pointer accent-pujiang opacity-0 transition-all duration-200 sm:block sm:group-hover/vol:mr-1 sm:group-hover/vol:w-16 sm:group-hover/vol:opacity-100"
                @input="onVolumeInput"
              />
            </div>

            <!-- 画中画 -->
            <button
              v-if="supportsPiP"
              type="button"
              aria-label="画中画"
              class="hidden h-8 w-8 items-center justify-center rounded-full text-white transition-colors hover:bg-white/15 sm:flex"
              :class="isPiP ? 'text-pujiang' : ''"
              @click="togglePiP"
            >
              <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2" y="4" width="20" height="16" rx="2" />
                <rect x="12" y="11" width="7" height="5" rx="1" fill="currentColor" stroke="none" />
              </svg>
            </button>

            <!-- 全屏 -->
            <button
              type="button"
              :aria-label="isFullscreen ? '退出全屏' : '全屏播放'"
              class="flex h-8 w-8 touch-manipulation items-center justify-center rounded-full text-white transition-colors hover:bg-white/15"
              @click="toggleFullscreen"
            >
              <svg v-if="isFullscreen" class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M8 3v3a2 2 0 0 1-2 2H3" />
                <path d="M21 8h-3a2 2 0 0 1-2-2V3" />
                <path d="M3 16h3a2 2 0 0 1 2 2v3" />
                <path d="M16 21v-3a2 2 0 0 1 2-2h3" />
              </svg>
              <svg v-else class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M8 3H5a2 2 0 0 0-2 2v3" />
                <path d="M21 8V5a2 2 0 0 0-2-2h-3" />
                <path d="M3 16v3a2 2 0 0 0 2 2h3" />
                <path d="M16 21h3a2 2 0 0 0 2-2v-3" />
              </svg>
            </button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>
