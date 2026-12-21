<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    file: File | null
    aspectRatio?: number
    shape?: 'circle' | 'rect'
    title?: string
    outputWidth?: number
    quality?: number
  }>(),
  {
    aspectRatio: 1,
    shape: 'rect',
    title: '裁剪图片',
    outputWidth: 800,
    quality: 0.9
  }
)

const emit = defineEmits<{
  close: []
  confirm: [file: File]
}>()

const stageRef = ref<HTMLDivElement | null>(null)
const imageUrl = ref('')
const naturalW = ref(0)
const naturalH = ref(0)
const loaded = ref(false)
const exporting = ref(false)

const zoom = ref(1)
const offsetX = ref(0)
const offsetY = ref(0)

// Responsive stage dimensions computed on open / resize
const stageW = ref(360)
const stageH = ref(280)

const cropSize = computed(() => {
  const padX = 32
  const padY = 24
  const availW = Math.max(120, stageW.value - padX * 2)
  const availH = Math.max(80, stageH.value - padY * 2)
  const ratio = Math.max(0.25, props.aspectRatio)
  let w = availW
  let h = w / ratio
  if (h > availH) {
    h = availH
    w = h * ratio
  }
  return { width: Math.round(w), height: Math.round(h) }
})

const baseScale = computed(() => {
  if (!naturalW.value || !naturalH.value) return 1
  return Math.max(cropSize.value.width / naturalW.value, cropSize.value.height / naturalH.value)
})

const displayW = computed(() => naturalW.value * baseScale.value * zoom.value)
const displayH = computed(() => naturalH.value * baseScale.value * zoom.value)

function clampOffsets(x: number, y: number) {
  const maxX = Math.max(0, (displayW.value - cropSize.value.width) / 2)
  const maxY = Math.max(0, (displayH.value - cropSize.value.height) / 2)
  return {
    x: Math.min(maxX, Math.max(-maxX, x)),
    y: Math.min(maxY, Math.max(-maxY, y))
  }
}

function setZoom(next: number) {
  const clamped = Math.min(3, Math.max(1, Number(next.toFixed(3))))
  zoom.value = clamped
  const c = clampOffsets(offsetX.value, offsetY.value)
  offsetX.value = c.x
  offsetY.value = c.y
}

function resetTransform() {
  zoom.value = 1
  offsetX.value = 0
  offsetY.value = 0
}

function updateStageMetrics() {
  const el = stageRef.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  if (rect.width > 0 && rect.height > 0) {
    stageW.value = rect.width
    stageH.value = rect.height
    const c = clampOffsets(offsetX.value, offsetY.value)
    offsetX.value = c.x
    offsetY.value = c.y
  }
}

function revokeUrl() {
  if (imageUrl.value) {
    URL.revokeObjectURL(imageUrl.value)
    imageUrl.value = ''
  }
}

watch(
  () => [props.open, props.file] as const,
  ([isOpen, file]) => {
    revokeUrl()
    loaded.value = false
    naturalW.value = 0
    naturalH.value = 0
    resetTransform()
    if (isOpen && file) {
      const url = URL.createObjectURL(file)
      imageUrl.value = url
      const img = new Image()
      img.onload = () => {
        naturalW.value = img.naturalWidth
        naturalH.value = img.naturalHeight
        loaded.value = true
        requestAnimationFrame(updateStageMetrics)
      }
      img.src = url
    }
  },
  { immediate: true }
)

// Pointer dragging & pinch zoom
const activePointers = new Map<number, { x: number; y: number }>()
let dragStartX = 0
let dragStartY = 0
let dragOriginX = 0
let dragOriginY = 0
let pinchStartDist = 0
let pinchStartZoom = 1

function getPinchDist() {
  const pts = Array.from(activePointers.values())
  if (pts.length < 2) return 0
  return Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y)
}

function onPointerDown(event: PointerEvent) {
  if (!loaded.value) return
  ;(event.currentTarget as HTMLElement)?.setPointerCapture?.(event.pointerId)
  activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  if (activePointers.size === 1) {
    dragStartX = event.clientX
    dragStartY = event.clientY
    dragOriginX = offsetX.value
    dragOriginY = offsetY.value
  } else if (activePointers.size === 2) {
    pinchStartDist = getPinchDist()
    pinchStartZoom = zoom.value
  }
}

function onPointerMove(event: PointerEvent) {
  if (!activePointers.has(event.pointerId)) return
  activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  if (activePointers.size === 1) {
    const dx = event.clientX - dragStartX
    const dy = event.clientY - dragStartY
    const clamped = clampOffsets(dragOriginX + dx, dragOriginY + dy)
    offsetX.value = clamped.x
    offsetY.value = clamped.y
  } else if (activePointers.size === 2 && pinchStartDist > 0) {
    const dist = getPinchDist()
    if (dist > 0) {
      setZoom(pinchStartZoom * (dist / pinchStartDist))
    }
  }
}

function onPointerUp(event: PointerEvent) {
  activePointers.delete(event.pointerId)
  if (activePointers.size === 1) {
    const remaining = Array.from(activePointers.values())[0]
    dragStartX = remaining.x
    dragStartY = remaining.y
    dragOriginX = offsetX.value
    dragOriginY = offsetY.value
  }
}

function onWheel(event: WheelEvent) {
  if (!loaded.value) return
  event.preventDefault()
  const delta = -event.deltaY * 0.0015
  setZoom(zoom.value + delta)
}

async function confirmCrop() {
  if (!loaded.value || !imageUrl.value || exporting.value) return
  exporting.value = true
  try {
    const img = new Image()
    img.src = imageUrl.value
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve()
      img.onerror = () => reject(new Error('无法加载待裁剪图片。'))
    })

    const scale = baseScale.value * zoom.value
    const cropW = cropSize.value.width
    const cropH = cropSize.value.height

    // Image top-left relative to crop box top-left in stage coordinates
    const imgLeftInCrop = (cropW - displayW.value) / 2 + offsetX.value
    const imgTopInCrop = (cropH - displayH.value) / 2 + offsetY.value

    const sx = Math.max(0, -imgLeftInCrop / scale)
    const sy = Math.max(0, -imgTopInCrop / scale)
    const sw = Math.min(naturalW.value - sx, cropW / scale)
    const sh = Math.min(naturalH.value - sy, cropH / scale)

    const outW = props.outputWidth
    const outH = Math.max(1, Math.round(outW / Math.max(0.25, props.aspectRatio)))

    const canvas = document.createElement('canvas')
    canvas.width = outW
    canvas.height = outH
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('浏览器不支持画布裁剪。')
    ctx.imageSmoothingEnabled = true
    ctx.imageSmoothingQuality = 'high'
    ctx.fillStyle = '#000000'
    ctx.fillRect(0, 0, outW, outH)
    ctx.drawImage(img, sx, sy, sw, sh, 0, 0, outW, outH)

    const isBanner = props.aspectRatio >= 2.2
    const targetBytes = isBanner ? 380 * 1024 : 160 * 1024
    const initialQuality = isBanner ? 0.84 : 0.86
    let q = initialQuality
    let blob: Blob | null = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, 'image/webp', q)
    )
    while (blob && blob.size > targetBytes && q > 0.56) {
      q = Math.max(0.56, Number((q - 0.08).toFixed(2)))
      const next = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob(resolve, 'image/webp', q)
      )
      if (next) blob = next
      else break
    }
    if (!blob) throw new Error('裁剪图片导出失败。')
    const baseName = (props.file?.name || 'cropped').replace(/\.[^.]+$/, '')
    const ext = blob.type === 'image/webp' ? 'webp' : 'jpg'
    const croppedFile = new File([blob], `${baseName}-cropped.${ext}`, {
      type: blob.type || 'image/webp'
    })
    emit('confirm', croppedFile)
  } finally {
    exporting.value = false
  }
}

function onWindowResize() {
  if (props.open) updateStageMetrics()
}

if (typeof window !== 'undefined') {
  window.addEventListener('resize', onWindowResize)
}

onBeforeUnmount(() => {
  revokeUrl()
  if (typeof window !== 'undefined') {
    window.removeEventListener('resize', onWindowResize)
  }
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      class="fixed inset-0 z-[85] flex items-center justify-center bg-black/55 p-4 backdrop-blur-md"
      @click.self="emit('close')"
    >
      <div class="w-full max-w-[540px] overflow-hidden rounded-[20px] border border-line bg-surface shadow-modal">
        <div class="flex items-center justify-between border-b border-line px-5 py-3.5">
          <div>
            <h3 class="text-[16px] font-semibold text-ink">{{ title }}</h3>
            <p class="mt-0.5 text-[12px] text-muted">拖动调整位置，滑动或滚轮缩放裁剪范围</p>
          </div>
          <button
            type="button"
            class="flex h-8 w-8 items-center justify-center rounded-full text-muted transition hover:bg-canvas hover:text-ink"
            aria-label="关闭裁剪框"
            @click="emit('close')"
          >
            <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M18 6 6 18M6 6l12 12" />
            </svg>
          </button>
        </div>

        <!-- Interactive crop stage -->
        <div
          ref="stageRef"
          class="relative h-[300px] w-full cursor-grab overflow-hidden bg-[#0e0e11] touch-none select-none active:cursor-grabbing sm:h-[340px]"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="onPointerUp"
          @wheel="onWheel"
        >
          <img
            v-if="imageUrl && loaded"
            :src="imageUrl"
            alt="待裁剪图片"
            draggable="false"
            class="pointer-events-none absolute left-1/2 top-1/2 max-w-none will-change-transform"
            :style="{
              width: `${displayW}px`,
              height: `${displayH}px`,
              transform: `translate(calc(-50% + ${offsetX}px), calc(-50% + ${offsetY}px))`
            }"
          />
          <div v-else class="flex h-full items-center justify-center text-[13px] text-white/60">
            正在载入图片…
          </div>

          <!-- Crop frame + darkened outer mask -->
          <div
            class="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 border-2 border-white/95 shadow-[0_0_0_9999px_rgba(0,0,0,0.58)]"
            :class="shape === 'circle' ? 'rounded-full' : 'rounded-[10px]'"
            :style="{
              width: `${cropSize.width}px`,
              height: `${cropSize.height}px`
            }"
          >
            <!-- Rule-of-thirds gridlines for rectangular crop -->
            <template v-if="shape === 'rect'">
              <span class="absolute inset-y-0 left-1/3 w-px bg-white/30" />
              <span class="absolute inset-y-0 left-2/3 w-px bg-white/30" />
              <span class="absolute inset-x-0 top-1/3 h-px bg-white/30" />
              <span class="absolute inset-x-0 top-2/3 h-px bg-white/30" />
            </template>
          </div>
        </div>

        <!-- Zoom controls & actions -->
        <div class="space-y-4 px-5 py-4">
          <div class="flex items-center gap-3">
            <button
              type="button"
              class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-line text-muted transition hover:text-ink"
              aria-label="缩小"
              @click="setZoom(zoom - 0.15)"
            >
              <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="11" cy="11" r="8" />
                <path d="m21 21-4.3-4.3M8 11h6" />
              </svg>
            </button>
            <input
              type="range"
              min="1"
              max="3"
              step="0.01"
              :value="zoom"
              aria-label="缩放比例"
              class="h-1.5 w-full cursor-pointer accent-apple-blue"
              @input="setZoom(Number(($event.target as HTMLInputElement).value))"
            />
            <button
              type="button"
              class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-line text-muted transition hover:text-ink"
              aria-label="放大"
              @click="setZoom(zoom + 0.15)"
            >
              <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="11" cy="11" r="8" />
                <path d="m21 21-4.3-4.3M11 8v6M8 11h6" />
              </svg>
            </button>
            <button
              type="button"
              class="flex h-8 shrink-0 items-center gap-1 rounded-full border border-line px-2.5 text-[12px] text-muted transition hover:text-ink"
              @click="resetTransform"
            >
              <svg class="h-3.5 w-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                <path d="M3 3v5h5" />
              </svg>
              重置
            </button>
          </div>

          <div class="flex items-center justify-end gap-2">
            <button
              type="button"
              class="btn-secondary !px-4 !py-2 text-[13px]"
              :disabled="exporting"
              @click="emit('close')"
            >
              取消
            </button>
            <button
              type="button"
              class="btn-primary !px-5 !py-2 text-[13px]"
              :disabled="!loaded || exporting"
              @click="confirmCrop"
            >
              {{ exporting ? '正在裁剪…' : '确认裁剪并保存' }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
