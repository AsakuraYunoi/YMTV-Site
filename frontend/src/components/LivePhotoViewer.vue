<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    poster: string
    videoSrc: string
    alt?: string
    compact?: boolean
    hideOverlays?: boolean
    maxHeightClass?: string
  }>(),
  {
    alt: '实况照片',
    compact: false,
    hideOverlays: false,
    maxHeightClass: 'max-h-[680px]'
  }
)

const emit = defineEmits<{
  'update:playing': [playing: boolean]
  'update:muted': [muted: boolean]
}>()

const videoRef = ref<HTMLVideoElement | null>(null)
const isPlaying = ref(false)
const muted = ref(true)
const pinnedPlay = ref(false)

let longPressTimer: number | null = null
let pressStartX = 0
let pressStartY = 0
let longPressTriggered = false

function prefersReducedMotion() {
  return (
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  )
}

function clearLongPress() {
  if (longPressTimer !== null) {
    window.clearTimeout(longPressTimer)
    longPressTimer = null
  }
}

function setPlaying(val: boolean) {
  isPlaying.value = val
  emit('update:playing', val)
}

function setMuted(val: boolean) {
  muted.value = val
  if (videoRef.value) {
    videoRef.value.muted = val
  }
  emit('update:muted', val)
}

async function startPlayback(withSound = false, pin = false) {
  const el = videoRef.value
  if (!el || !props.videoSrc) return
  setMuted(props.compact ? true : !withSound)
  pinnedPlay.value = pin
  try {
    el.currentTime = 0
    await el.play()
    setPlaying(true)
  } catch {
    setMuted(true)
    try {
      await el.play()
      setPlaying(true)
    } catch {
      setPlaying(false)
      pinnedPlay.value = false
    }
  }
}

function stopPlayback() {
  clearLongPress()
  const el = videoRef.value
  if (el) {
    el.pause()
    try {
      el.currentTime = 0
    } catch {
      // ignore before metadata loaded
    }
  }
  setPlaying(false)
  pinnedPlay.value = false
}

function onPointerEnter(event: PointerEvent) {
  if (event.pointerType === 'touch' || prefersReducedMotion()) return
  void startPlayback(false, false)
}

function onPointerLeave(event: PointerEvent) {
  if (event.pointerType === 'touch') return
  clearLongPress()
  if (!pinnedPlay.value) {
    stopPlayback()
  }
}

function onPointerDown(event: PointerEvent) {
  if (event.button > 0) return
  pressStartX = event.clientX
  pressStartY = event.clientY
  longPressTriggered = false
  clearLongPress()
  const delay = event.pointerType === 'touch' ? 160 : 220
  longPressTimer = window.setTimeout(() => {
    longPressTriggered = true
    void startPlayback(!props.compact, false)
  }, delay)
}

function onPointerMove(event: PointerEvent) {
  if (longPressTimer === null) return
  const dx = Math.abs(event.clientX - pressStartX)
  const dy = Math.abs(event.clientY - pressStartY)
  if (dx > 12 || dy > 12) {
    clearLongPress()
  }
}

function onPointerUp(event: PointerEvent) {
  clearLongPress()
  if (longPressTriggered) {
    event.preventDefault()
    longPressTriggered = false
    if (!pinnedPlay.value) {
      stopPlayback()
    }
  }
}

function togglePlay(event?: Event) {
  if (event) {
    event.preventDefault()
    event.stopPropagation()
  }
  if (isPlaying.value) {
    stopPlayback()
  } else {
    void startPlayback(!props.compact, true)
  }
}

function toggleMute(event?: Event) {
  if (event) {
    event.preventDefault()
    event.stopPropagation()
  }
  setMuted(!muted.value)
}

function onEnded() {
  setPlaying(false)
  pinnedPlay.value = false
}

defineExpose({
  isPlaying,
  muted,
  startPlayback,
  stopPlayback,
  togglePlay,
  toggleMute
})

onBeforeUnmount(() => {
  clearLongPress()
  stopPlayback()
})
</script>

<template>
  <div
    class="live-photo-root relative overflow-hidden bg-black select-none"
    :class="compact ? 'h-full w-full' : 'w-full'"
    @pointerenter="onPointerEnter"
    @pointerleave="onPointerLeave"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @contextmenu.prevent
  >
    <!-- 静态封面照（播放实况时平滑淡出，无重影） -->
    <img
      :src="poster"
      :alt="alt"
      loading="lazy"
      draggable="false"
      class="live-photo-media block w-full transition-all duration-300 ease-apple"
      :class="[
        compact ? 'h-full object-cover' : `${maxHeightClass} object-contain`,
        isPlaying ? 'scale-[1.018] opacity-0' : 'scale-100 opacity-100'
      ]"
    />

    <!-- 实况动态视频层（播放时平滑淡入） -->
    <video
      v-if="videoSrc"
      ref="videoRef"
      :src="videoSrc"
      :poster="poster"
      :muted="muted"
      playsinline
      webkit-playsinline="true"
      preload="metadata"
      class="pointer-events-none absolute inset-0 h-full w-full transition-all duration-300 ease-apple"
      :class="[
        compact ? 'object-cover' : 'object-contain',
        isPlaying ? 'scale-[1.018] opacity-100' : 'scale-100 opacity-0'
      ]"
      @ended="onEnded"
    />

    <!-- 非沉浸舞台模式下，显示左上角 iOS 风格「◎ 实况」徽章与底部声音/提示 -->
    <template v-if="!hideOverlays">
      <button
        type="button"
        :aria-label="isPlaying ? '停止播放实况照片' : '播放实况照片'"
        :title="isPlaying ? '点击停止实况' : '长按画面或点击播放实况'"
        class="absolute left-2.5 top-2.5 z-10 inline-flex items-center gap-1 rounded-full border border-white/20 bg-black/65 font-medium text-white backdrop-blur-sm transition-colors hover:bg-black/85"
        :class="compact ? 'h-6 px-2 text-[11px]' : 'h-7 px-2.5 text-[12px]'"
        @click="togglePlay"
      >
        <svg
          viewBox="0 0 20 20"
          fill="none"
          class="shrink-0"
          :class="[compact ? 'h-3 w-3' : 'h-3.5 w-3.5', isPlaying ? 'live-ring-pulse text-amber-300' : 'text-white']"
          aria-hidden="true"
        >
          <circle cx="10" cy="10" r="8" stroke="currentColor" stroke-width="1.5" stroke-dasharray="2.4 2.2" />
          <circle cx="10" cy="10" r="5" stroke="currentColor" stroke-width="1.4" />
          <circle cx="10" cy="10" r="2" fill="currentColor" />
        </svg>
        <span>实况</span>
      </button>

      <template v-if="!compact">
        <button
          v-if="videoSrc"
          type="button"
          :aria-label="muted ? '开启实况声音' : '静音实况声音'"
          :title="muted ? '开启声音' : '静音'"
          class="absolute bottom-3 right-3 z-10 inline-flex h-8 w-8 items-center justify-center rounded-full border border-white/20 bg-black/65 text-white backdrop-blur-sm transition-colors hover:bg-black/85"
          @click="toggleMute"
        >
          <FontAwesomeIcon :icon="muted ? 'volume-mute' : 'volume-up'" class="h-3.5 w-3.5" aria-hidden="true" />
        </button>

        <span
          class="pointer-events-none absolute bottom-3 left-3 z-10 rounded-full bg-black/55 px-2.5 py-1 text-[11px] text-white/90 transition-opacity duration-200"
          :class="isPlaying ? 'opacity-0' : 'opacity-100'"
        >
          长按画面或点击「实况」播放
        </span>
      </template>
    </template>
  </div>
</template>

<style scoped>
.live-photo-root {
  -webkit-touch-callout: none;
  -webkit-user-select: none;
  user-select: none;
  touch-action: pan-y;
}

.live-photo-media {
  -webkit-touch-callout: none;
  pointer-events: none;
}

@keyframes live-pulse {
  0%,
  100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.72;
    transform: scale(1.1);
  }
}

.live-ring-pulse {
  animation: live-pulse 1.1s ease-in-out infinite;
}

@media (prefers-reduced-motion: reduce) {
  .live-ring-pulse {
    animation: none;
  }
}
</style>
