<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    value: number
    delay?: number
  }>(),
  {
    delay: 0
  }
)

interface DigitSlot {
  curr: string
  prev: string
  flipping: boolean
  flipKey: number
}

const rootRef = ref<HTMLElement | null>(null)
const displayValue = ref(0)
const hasPlayed = ref(false)
const slots = ref<DigitSlot[]>([])

let observer: IntersectionObserver | null = null
let stepTimers: number[] = []
let flipCleanTimers: number[] = []

const targetText = computed(() => String(Math.max(0, Math.floor(props.value))))

function clearAllTimers() {
  stepTimers.forEach((id) => window.clearTimeout(id))
  stepTimers = []
  flipCleanTimers.forEach((id) => window.clearTimeout(id))
  flipCleanTimers = []
}

function syncSlotsToValue(nextNum: number, animate: boolean) {
  const nextStr = String(Math.max(0, Math.floor(nextNum)))
  const chars = nextStr.split('')

  if (!animate || slots.value.length === 0) {
    slots.value = chars.map((ch) => ({
      curr: ch,
      prev: ch,
      flipping: false,
      flipKey: 0
    }))
    displayValue.value = nextNum
    return
  }

  // Right-align previous slots when digit count grows (e.g. 9 -> 10)
  const oldChars = slots.value.map((s) => s.curr)
  while (oldChars.length < chars.length) {
    oldChars.unshift('0')
  }
  const paddedOld = oldChars.slice(-chars.length)

  const nextSlots: DigitSlot[] = chars.map((ch, idx) => {
    const oldCh = paddedOld[idx] ?? '0'
    const existing = slots.value[idx]
    const changed = oldCh !== ch
    const nextKey = (existing?.flipKey ?? 0) + (changed ? 1 : 0)
    return {
      curr: ch,
      prev: oldCh,
      flipping: changed,
      flipKey: nextKey
    }
  })

  slots.value = nextSlots
  displayValue.value = nextNum

  const cleanTimer = window.setTimeout(() => {
    slots.value = slots.value.map((s) => ({
      ...s,
      prev: s.curr,
      flipping: false
    }))
  }, 340)
  flipCleanTimers.push(cleanTimer)
}

function buildSteps(from: number, to: number): number[] {
  if (from === to) return []
  const diff = Math.abs(to - from)
  if (diff <= 6) {
    const dir = to > from ? 1 : -1
    const seq: number[] = []
    for (let v = from + dir; dir > 0 ? v <= to : v >= to; v += dir) {
      seq.push(v)
    }
    return seq
  }
  // For larger numbers (e.g. 0 -> 84), step cleanly across 7 mechanical flips
  const stepsCount = 7
  const seq: number[] = []
  for (let i = 1; i <= stepsCount; i++) {
    const eased = 1 - Math.pow(1 - i / stepsCount, 1.55)
    const val = i === stepsCount ? to : Math.round(from + (to - from) * eased)
    if (seq.length === 0 || seq[seq.length - 1] !== val) {
      seq.push(val)
    }
  }
  if (seq[seq.length - 1] !== to) seq.push(to)
  return seq
}

function animateTo(target: number, startFromZero = false) {
  clearAllTimers()
  const safeTarget = Math.max(0, Math.floor(target))
  const reducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches

  if (reducedMotion) {
    syncSlotsToValue(safeTarget, false)
    return
  }

  const startVal = startFromZero ? 0 : displayValue.value
  if (startFromZero) {
    // Initialize with same digit width as target so tiles never jump horizontally
    const zeros = '0'.repeat(String(safeTarget).length)
    slots.value = zeros.split('').map((ch) => ({
      curr: ch,
      prev: ch,
      flipping: false,
      flipKey: 0
    }))
    displayValue.value = 0
  }

  const sequence = buildSteps(startVal, safeTarget)
  if (sequence.length === 0) {
    syncSlotsToValue(safeTarget, false)
    return
  }

  const baseDelay = startFromZero ? props.delay : 0
  const intervalMs = sequence.length <= 3 ? 210 : 155

  sequence.forEach((stepVal, idx) => {
    const id = window.setTimeout(() => {
      syncSlotsToValue(stepVal, true)
    }, baseDelay + idx * intervalMs + 60)
    stepTimers.push(id)
  })
}

function replay() {
  if (props.value <= 0) return
  animateTo(props.value, true)
}

onMounted(() => {
  const safeTarget = Math.max(0, Math.floor(props.value))
  // Prepare initial slots matching target digit count
  const zeros = '0'.repeat(String(safeTarget).length)
  slots.value = zeros.split('').map((ch) => ({
    curr: ch,
    prev: ch,
    flipping: false,
    flipKey: 0
  }))

  if (!rootRef.value || typeof IntersectionObserver === 'undefined') {
    hasPlayed.value = true
    animateTo(safeTarget, true)
    return
  }

  observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((e) => e.isIntersecting) && !hasPlayed.value) {
        hasPlayed.value = true
        animateTo(props.value, true)
        observer?.disconnect()
      }
    },
    { threshold: 0.15 }
  )
  observer.observe(rootRef.value)
})

watch(
  () => props.value,
  (nextVal, oldVal) => {
    if (nextVal === oldVal) return
    if (hasPlayed.value) {
      animateTo(nextVal, oldVal === 0)
    } else {
      const zeros = '0'.repeat(String(Math.max(0, Math.floor(nextVal))).length)
      slots.value = zeros.split('').map((ch) => ({
        curr: ch,
        prev: ch,
        flipping: false,
        flipKey: 0
      }))
    }
  }
)

onBeforeUnmount(() => {
  clearAllTimers()
  observer?.disconnect()
})
</script>

<template>
  <span
    ref="rootRef"
    class="inline-flex cursor-pointer select-none items-center justify-center gap-1.5"
    :aria-label="targetText"
    title="点击重播翻页效果"
    @click="replay"
  >
    <span
      v-for="(slot, idx) in slots"
      :key="idx"
      class="flip-card"
      aria-hidden="true"
    >
      <!-- 上半静片：显示新数字上半部 -->
      <span class="flip-half flip-half--top">
        <span class="flip-glyph">{{ slot.curr }}</span>
      </span>

      <!-- 下半静片：翻页前半段保留旧数字下半部，翻完后显示新数字下半部 -->
      <span class="flip-half flip-half--bottom">
        <span class="flip-glyph">{{ slot.flipping ? slot.prev : slot.curr }}</span>
      </span>

      <!-- 上半翻页动片：旧数字上半部向下折至 -90deg -->
      <span
        v-if="slot.flipping"
        :key="`top-${slot.flipKey}`"
        class="flip-leaf flip-leaf--top"
      >
        <span class="flip-glyph">{{ slot.prev }}</span>
      </span>

      <!-- 下半翻页动片：新数字下半部从 90deg 展开至 0deg -->
      <span
        v-if="slot.flipping"
        :key="`bot-${slot.flipKey}`"
        class="flip-leaf flip-leaf--bottom"
      >
        <span class="flip-glyph">{{ slot.curr }}</span>
      </span>

      <!-- 机械中缝线 -->
      <span class="flip-hinge" />
    </span>
  </span>
</template>

<style scoped>
.flip-card {
  position: relative;
  display: inline-block;
  width: 44px;
  height: 56px;
  border-radius: var(--radius-sm, 8px);
  background-color: #1d1d1f;
  color: #ffffff;
  font-size: 32px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  line-height: 56px;
  letter-spacing: -0.02em;
  perspective: 360px;
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.14);
}

@media (min-width: 640px) {
  .flip-card {
    width: 52px;
    height: 64px;
    font-size: 38px;
    line-height: 64px;
  }
}

:global(html.dark) .flip-card {
  background-color: #242426;
  border: 1px solid rgba(255, 255, 255, 0.14);
}

@media (prefers-color-scheme: dark) {
  :global(html:not([data-theme='light'])) .flip-card {
    background-color: #242426;
    border: 1px solid rgba(255, 255, 255, 0.14);
  }
}

.flip-half,
.flip-leaf {
  position: absolute;
  left: 0;
  right: 0;
  height: 50%;
  overflow: hidden;
  background-color: #1d1d1f;
  backface-visibility: hidden;
  -webkit-backface-visibility: hidden;
}

:global(html.dark) .flip-half,
:global(html.dark) .flip-leaf {
  background-color: #242426;
}

@media (prefers-color-scheme: dark) {
  :global(html:not([data-theme='light'])) .flip-half,
  :global(html:not([data-theme='light'])) .flip-leaf {
    background-color: #242426;
  }
}

.flip-half--top,
.flip-leaf--top {
  top: 0;
  border-radius: var(--radius-sm, 8px) var(--radius-sm, 8px) 0 0;
}

.flip-half--bottom,
.flip-leaf--bottom {
  bottom: 0;
  border-radius: 0 0 var(--radius-sm, 8px) var(--radius-sm, 8px);
  background-color: #262629;
}

:global(html.dark) .flip-half--bottom,
:global(html.dark) .flip-leaf--bottom {
  background-color: #2c2c2e;
}

@media (prefers-color-scheme: dark) {
  :global(html:not([data-theme='light'])) .flip-half--bottom,
  :global(html:not([data-theme='light'])) .flip-leaf--bottom {
    background-color: #2c2c2e;
  }
}

.flip-glyph {
  position: absolute;
  left: 0;
  right: 0;
  display: block;
  height: 200%;
  text-align: center;
}

.flip-half--top .flip-glyph,
.flip-leaf--top .flip-glyph {
  top: 0;
}

.flip-half--bottom .flip-glyph,
.flip-leaf--bottom .flip-glyph {
  bottom: 0;
}

.flip-leaf--top {
  z-index: 3;
  transform-origin: bottom center;
  animation: flip-top-down 160ms cubic-bezier(0.4, 0, 1, 1) forwards;
}

.flip-leaf--bottom {
  z-index: 4;
  transform-origin: top center;
  transform: rotateX(90deg);
  animation: flip-bottom-land 170ms cubic-bezier(0, 0, 0.2, 1) 150ms forwards;
}

.flip-hinge {
  position: absolute;
  left: 0;
  right: 0;
  top: 50%;
  z-index: 5;
  height: 1px;
  background-color: rgba(0, 0, 0, 0.55);
  transform: translateY(-0.5px);
}

@keyframes flip-top-down {
  0% {
    transform: rotateX(0deg);
  }
  100% {
    transform: rotateX(-90deg);
  }
}

@keyframes flip-bottom-land {
  0% {
    transform: rotateX(90deg);
  }
  100% {
    transform: rotateX(0deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .flip-leaf--top,
  .flip-leaf--bottom {
    animation: none !important;
  }
}
</style>
