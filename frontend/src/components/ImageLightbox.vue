<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useLightbox } from '../composables/useLightbox'

const { state, closeLightbox, prevImage, nextImage, setIndex } = useLightbox()

const currentSrc = computed(() => state.images[state.index] || '')
const hasMultiple = computed(() => state.images.length > 1)

let touchStartX = 0
let touchStartY = 0
let previousOverflow = ''

function onKeydown(event: KeyboardEvent) {
  if (!state.open) return
  if (event.key === 'Escape') {
    event.preventDefault()
    closeLightbox()
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault()
    prevImage()
  } else if (event.key === 'ArrowRight') {
    event.preventDefault()
    nextImage()
  }
}

function onTouchStart(event: TouchEvent) {
  if (event.touches.length !== 1) return
  touchStartX = event.touches[0].clientX
  touchStartY = event.touches[0].clientY
}

function onTouchEnd(event: TouchEvent) {
  if (!hasMultiple.value || event.changedTouches.length !== 1) return
  const dx = event.changedTouches[0].clientX - touchStartX
  const dy = event.changedTouches[0].clientY - touchStartY
  if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.2) {
    if (dx > 0) prevImage()
    else nextImage()
  }
}

watch(
  () => state.open,
  (isOpen) => {
    if (typeof document === 'undefined') return
    if (isOpen) {
      previousOverflow = document.body.style.overflow
      document.body.style.overflow = 'hidden'
      window.addEventListener('keydown', onKeydown)
    } else {
      document.body.style.overflow = previousOverflow
      window.removeEventListener('keydown', onKeydown)
    }
  }
)

onBeforeUnmount(() => {
  if (typeof document !== 'undefined' && state.open) {
    document.body.style.overflow = previousOverflow
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', onKeydown)
  }
})
</script>

<template>
  <Teleport to="body">
    <Transition name="lightbox-fade">
      <div
        v-if="state.open && currentSrc"
        role="dialog"
        aria-modal="true"
        aria-label="图片放大预览"
        class="fixed inset-0 z-[90] flex flex-col items-center justify-center bg-black/50 backdrop-blur-2xl select-none"
        @click.self="closeLightbox"
        @touchstart.passive="onTouchStart"
        @touchend.passive="onTouchEnd"
      >
        <!-- Top bar -->
        <div
          class="pointer-events-none fixed inset-x-0 top-0 z-10 flex items-center justify-between px-4 py-4 sm:px-6"
          style="padding-top: max(1rem, env(safe-area-inset-top))"
        >
          <span
            v-if="hasMultiple"
            class="pointer-events-auto rounded-full bg-black/55 px-3 py-1 text-[12px] font-medium tabular-nums text-white/95 backdrop-blur-md"
          >
            {{ state.index + 1 }} / {{ state.images.length }}
          </span>
          <span v-else />

          <button
            type="button"
            class="pointer-events-auto flex h-10 w-10 items-center justify-center rounded-full bg-black/55 text-white/95 backdrop-blur-md transition hover:bg-black/75 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80"
            aria-label="关闭大图预览"
            @click="closeLightbox"
          >
            <svg class="h-5 w-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M18 6 6 18M6 6l12 12" />
            </svg>
          </button>
        </div>

        <!-- Prev / Next buttons (desktop & tablet) -->
        <button
          v-if="hasMultiple"
          type="button"
          class="fixed left-3 top-1/2 z-10 hidden h-11 w-11 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition hover:bg-black/75 sm:flex"
          aria-label="上一张"
          @click.stop="prevImage"
        >
          <svg class="h-6 w-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m15 18-6-6 6-6" />
          </svg>
        </button>

        <button
          v-if="hasMultiple"
          type="button"
          class="fixed right-3 top-1/2 z-10 hidden h-11 w-11 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition hover:bg-black/75 sm:flex"
          aria-label="下一张"
          @click.stop="nextImage"
        >
          <svg class="h-6 w-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m9 18 6-6-6-6" />
          </svg>
        </button>

        <!-- Enlarged image -->
        <div
          class="lightbox-stage flex max-h-[82vh] max-w-[92vw] items-center justify-center px-2 sm:max-w-[86vw]"
          @click.self="closeLightbox"
        >
          <img
            :key="currentSrc"
            :src="currentSrc"
            :alt="state.caption || '预览大图'"
            class="max-h-[80vh] max-w-full rounded-[12px] object-contain shadow-[0_24px_80px_rgba(0,0,0,0.55)]"
            @click.stop
          />
        </div>

        <!-- Caption & thumbnail strip -->
        <div
          v-if="state.caption || hasMultiple"
          class="fixed inset-x-0 bottom-0 z-10 flex flex-col items-center gap-2.5 px-4 pb-5 pt-2"
          style="padding-bottom: max(1.25rem, env(safe-area-inset-bottom))"
          @click.stop
        >
          <p
            v-if="state.caption"
            class="max-w-xl truncate rounded-full bg-black/50 px-3.5 py-1 text-[12px] text-white/90 backdrop-blur-md"
          >
            {{ state.caption }}
          </p>
          <div
            v-if="hasMultiple"
            class="flex max-w-full items-center gap-1.5 overflow-x-auto rounded-full bg-black/45 px-2.5 py-1.5 backdrop-blur-md"
          >
            <button
              v-for="(img, idx) in state.images"
              :key="`${img}-${idx}`"
              type="button"
              class="h-10 w-10 shrink-0 overflow-hidden rounded-[6px] border-2 transition"
              :class="
                idx === state.index
                  ? 'border-white opacity-100 scale-105'
                  : 'border-transparent opacity-55 hover:opacity-85'
              "
              :aria-label="`切换到第 ${idx + 1} 张`"
              @click="setIndex(idx)"
            >
              <img :src="img" alt="" class="h-full w-full object-cover" />
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.lightbox-fade-enter-active,
.lightbox-fade-leave-active {
  transition: opacity 0.22s cubic-bezier(0.22, 1, 0.36, 1);
}
.lightbox-fade-enter-active .lightbox-stage,
.lightbox-fade-leave-active .lightbox-stage {
  transition: transform 0.24s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.22s ease;
}
.lightbox-fade-enter-from,
.lightbox-fade-leave-to {
  opacity: 0;
}
.lightbox-fade-enter-from .lightbox-stage,
.lightbox-fade-leave-to .lightbox-stage {
  transform: scale(0.92);
  opacity: 0;
}
</style>
