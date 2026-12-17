<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import type { CopyStatus } from '../types'
import { COPY_STATUS_LIST, COPY_STATUS_META } from '../lib/constants'

const props = withDefaults(
  defineProps<{
    status: CopyStatus
    editable?: boolean
    disabled?: boolean
    size?: 'xs' | 'sm'
  }>(),
  {
    editable: false,
    disabled: false,
    size: 'xs'
  }
)

const emit = defineEmits<{
  (e: 'select', status: CopyStatus): void
  (e: 'open-change', open: boolean): void
}>()

const open = ref(false)
const triggerRef = ref<HTMLElement | null>(null)
const menuRef = ref<HTMLElement | null>(null)
const menuStyle = ref<Record<string, string>>({})

let hoverOpenTimer: number | undefined
let hoverCloseTimer: number | undefined

function supportsDesktopHover() {
  if (typeof window === 'undefined') return false
  return (
    window.innerWidth >= 768 &&
    window.matchMedia('(hover: hover) and (pointer: fine)').matches
  )
}

function clearTimers() {
  if (hoverOpenTimer) {
    window.clearTimeout(hoverOpenTimer)
    hoverOpenTimer = undefined
  }
  if (hoverCloseTimer) {
    window.clearTimeout(hoverCloseTimer)
    hoverCloseTimer = undefined
  }
}

function updatePosition() {
  const trigger = triggerRef.value
  if (!trigger) return
  const rect = trigger.getBoundingClientRect()
  const margin = 12
  const menuWidth = 140
  const estimatedHeight = 140
  const spaceBelow = window.innerHeight - rect.bottom - margin
  const spaceAbove = rect.top - 52

  const flipTop = spaceBelow < estimatedHeight && spaceAbove >= estimatedHeight

  let left = rect.left + rect.width / 2 - menuWidth / 2
  left = Math.max(margin, Math.min(left, window.innerWidth - menuWidth - margin))

  if (flipTop) {
    menuStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(window.innerHeight - rect.top + 6)}px`,
      width: `${menuWidth}px`
    }
  } else {
    menuStyle.value = {
      left: `${Math.round(left)}px`,
      top: `${Math.round(rect.bottom + 6)}px`,
      width: `${menuWidth}px`
    }
  }
}

function setOpen(next: boolean) {
  if (open.value === next) return
  open.value = next
  emit('open-change', next)
  if (next) {
    void nextTick(updatePosition)
  }
}

function closeNow() {
  clearTimers()
  setOpen(false)
}

function onTriggerMouseEnter() {
  if (!props.editable || props.disabled || !supportsDesktopHover()) return
  if (hoverCloseTimer) {
    window.clearTimeout(hoverCloseTimer)
    hoverCloseTimer = undefined
  }
  if (open.value) {
    updatePosition()
    return
  }
  if (hoverOpenTimer) window.clearTimeout(hoverOpenTimer)
  hoverOpenTimer = window.setTimeout(() => {
    setOpen(true)
  }, 300)
}

function onTriggerMouseLeave() {
  if (hoverOpenTimer) {
    window.clearTimeout(hoverOpenTimer)
    hoverOpenTimer = undefined
  }
  if (!open.value || !supportsDesktopHover()) return
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  hoverCloseTimer = window.setTimeout(() => {
    closeNow()
  }, 180)
}

function onMenuMouseEnter() {
  if (hoverCloseTimer) {
    window.clearTimeout(hoverCloseTimer)
    hoverCloseTimer = undefined
  }
}

function onMenuMouseLeave() {
  if (!supportsDesktopHover()) return
  if (hoverCloseTimer) window.clearTimeout(hoverCloseTimer)
  hoverCloseTimer = window.setTimeout(() => {
    closeNow()
  }, 180)
}

function onTriggerClick() {
  if (!props.editable || props.disabled) return
  clearTimers()
  setOpen(!open.value)
}

function handleSelect(nextStatus: CopyStatus) {
  closeNow()
  if (nextStatus !== props.status) {
    emit('select', nextStatus)
  }
}

function onDocPointerDown(event: MouseEvent) {
  if (!open.value) return
  const target = event.target as Node | null
  if (!target) return
  if (triggerRef.value?.contains(target) || menuRef.value?.contains(target)) return
  closeNow()
}

function onWindowKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && open.value) {
    closeNow()
  }
}

function onViewportChange() {
  if (!open.value) return
  const rect = triggerRef.value?.getBoundingClientRect()
  if (!rect || rect.bottom < 0 || rect.top > window.innerHeight) {
    closeNow()
  } else {
    updatePosition()
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocPointerDown)
  window.addEventListener('keydown', onWindowKeyDown)
  window.addEventListener('resize', onViewportChange, { passive: true })
  window.addEventListener('scroll', onViewportChange, { passive: true, capture: true })
})

onBeforeUnmount(() => {
  clearTimers()
  if (open.value) emit('open-change', false)
  document.removeEventListener('pointerdown', onDocPointerDown)
  window.removeEventListener('keydown', onWindowKeyDown)
  window.removeEventListener('resize', onViewportChange)
  window.removeEventListener('scroll', onViewportChange, true)
})
</script>

<template>
  <button
    v-if="editable"
    ref="triggerRef"
    type="button"
    aria-haspopup="listbox"
    :aria-expanded="open"
    :disabled="disabled"
    class="inline-flex touch-manipulation select-none items-center gap-1 rounded-full border font-medium leading-none transition-colors active:scale-95 disabled:opacity-50"
    :class="[
      COPY_STATUS_META[status].className,
      size === 'sm'
        ? 'min-h-[28px] px-2.5 py-1 text-[11px] md:min-h-0 md:px-2 md:py-0.5 md:text-[10px]'
        : 'min-h-[26px] px-2 py-1 text-[11px] md:min-h-0 md:px-1.5 md:py-0.5 md:text-[10px]'
    ]"
    @mouseenter="onTriggerMouseEnter"
    @mouseleave="onTriggerMouseLeave"
    @click.stop.prevent="onTriggerClick"
  >
    <span class="h-1.5 w-1.5 shrink-0 rounded-full" :class="COPY_STATUS_META[status].dot" aria-hidden="true" />
    <span>{{ COPY_STATUS_META[status].label }}</span>
    <FontAwesomeIcon
      icon="chevron-down"
      class="h-2 w-2 shrink-0 opacity-75 transition-transform duration-200"
      :class="open ? 'rotate-180' : ''"
      aria-hidden="true"
    />
  </button>

  <span
    v-else
    class="inline-flex items-center gap-1 rounded-full border font-medium leading-none"
    :class="[
      COPY_STATUS_META[status].className,
      size === 'sm' ? 'px-2 py-0.5 text-[10px]' : 'px-1.5 py-0.5 text-[10px]'
    ]"
  >
    <span class="h-1.5 w-1.5 shrink-0 rounded-full" :class="COPY_STATUS_META[status].dot" aria-hidden="true" />
    <span>{{ COPY_STATUS_META[status].label }}</span>
  </span>

  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="open && editable"
        ref="menuRef"
        data-member-copy-menu="true"
        role="listbox"
        aria-label="修改我的拷卡状态"
        class="fixed z-[120] rounded-[var(--radius-lg)] border border-line bg-surface p-1.5 shadow-lift"
        :style="menuStyle"
        @mouseenter="onMenuMouseEnter"
        @mouseleave="onMenuMouseLeave"
        @click.stop
      >
        <button
          v-for="item in COPY_STATUS_LIST"
          :key="item"
          type="button"
          role="option"
          :aria-selected="status === item"
          class="flex min-h-[38px] w-full touch-manipulation items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-left text-[13px] font-medium transition-colors active:bg-canvas md:min-h-0 md:py-1.5 md:text-[12px]"
          :class="
            status === item
              ? 'bg-canvas text-ink'
              : 'text-muted [@media(hover:hover)]:hover:bg-canvas [@media(hover:hover)]:hover:text-ink'
          "
          @click="handleSelect(item)"
        >
          <span class="inline-flex items-center gap-2">
            <span class="h-1.5 w-1.5 rounded-full" :class="COPY_STATUS_META[item].dot" aria-hidden="true" />
            <span>{{ COPY_STATUS_META[item].label }}</span>
          </span>
          <FontAwesomeIcon v-if="status === item" icon="check" class="h-2.5 w-2.5 text-apple-link" aria-hidden="true" />
        </button>
      </div>
    </Transition>
  </Teleport>
</template>
