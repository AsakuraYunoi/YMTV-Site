<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    description?: string
    widthClass?: string
  }>(),
  {
    description: '',
    widthClass: 'max-w-lg'
  }
)

const emit = defineEmits<{ close: [] }>()

let lockedScrollY = 0
let lockedPath = ''
let isScrollLocked = false

function currentUrlPath() {
  return `${window.location.pathname}${window.location.search}`
}

function lockBodyScroll() {
  if (isScrollLocked) return
  lockedScrollY = window.scrollY
  lockedPath = currentUrlPath()
  isScrollLocked = true
  document.body.style.position = 'fixed'
  document.body.style.top = `-${lockedScrollY}px`
  document.body.style.left = '0'
  document.body.style.right = '0'
  document.body.style.overflow = 'hidden'
}

function unlockBodyScroll() {
  if (!isScrollLocked) return
  isScrollLocked = false
  const samePage = currentUrlPath() === lockedPath
  document.body.style.position = ''
  document.body.style.top = ''
  document.body.style.left = ''
  document.body.style.right = ''
  document.body.style.overflow = ''
  if (samePage) {
    document.documentElement.scrollTop = lockedScrollY
    window.scrollTo({ top: lockedScrollY, behavior: 'auto' })
  } else {
    document.documentElement.scrollTop = 0
    document.body.scrollTop = 0
    window.scrollTo({ top: 0, behavior: 'auto' })
  }
}

const onKey = (event: KeyboardEvent) => {
  if (event.key === 'Escape' && props.open) emit('close')
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      lockBodyScroll()
      window.addEventListener('keydown', onKey)
    } else {
      unlockBodyScroll()
      window.removeEventListener('keydown', onKey)
    }
  },
  { immediate: true }
)

onBeforeUnmount(() => {
  unlockBodyScroll()
  window.removeEventListener('keydown', onKey)
})
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="open"
        class="glass-modal-backdrop fixed inset-0 z-[80] flex items-center justify-center overscroll-contain px-4 py-6 sm:py-8"
        role="presentation"
        @mousedown.self="emit('close')"
      >
        <section
          role="dialog"
          aria-modal="true"
          aria-labelledby="modal-title"
          class="modal-panel max-h-[88dvh] w-full overflow-y-auto overscroll-contain rounded-[var(--radius-xl)] border border-line bg-surface p-4 pb-[calc(16px+env(safe-area-inset-bottom))] shadow-lift sm:p-6"
          :class="widthClass"
        >
          <div class="mb-6 flex items-start justify-between gap-4">
            <div>
              <h2 id="modal-title" class="text-[20px] font-semibold leading-snug tracking-[-0.02em] text-ink">{{ title }}</h2>
              <p v-if="description" class="mt-2 text-[14px] leading-6 text-faint">{{ description }}</p>
            </div>
            <button
              type="button"
              aria-label="关闭弹窗"
              class="icon-slot-40 sm:icon-slot-32 rounded-full bg-canvas text-faint transition-colors hover:bg-mist hover:text-ink"
              @click="emit('close')"
            >
              <FontAwesomeIcon icon="times" class="h-4 w-4" />
            </button>
          </div>
          <slot />
        </section>
      </div>
    </Transition>
  </Teleport>
</template>
