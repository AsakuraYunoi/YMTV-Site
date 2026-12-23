<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle
} from 'reka-ui'

withDefaults(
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
const route = useRoute()
const isAdminRoute = computed(() => route.path.startsWith('/admin'))

function onOpenChange(next: boolean) {
  if (!next) emit('close')
}
</script>

<template>
  <DialogRoot :open="open" @update:open="onOpenChange">
    <DialogPortal>
      <DialogOverlay
        class="app-modal-overlay fixed inset-0 z-[80]"
        :class="isAdminRoute ? 'bg-black/32 backdrop-blur-[2px]' : 'glass-modal-backdrop'"
      />
      <DialogContent
        class="app-modal-content fixed inset-0 z-[81] m-auto h-fit max-h-[90dvh] w-[calc(100%-1.5rem)] overflow-y-auto overscroll-contain border border-line bg-surface p-4 pb-[max(16px,env(safe-area-inset-bottom))] focus:outline-none sm:w-[calc(100%-2rem)] sm:p-6"
        :class="[
          widthClass,
          isAdminRoute
            ? 'admin-shell rounded-[16px] shadow-[0_8px_24px_rgba(0,0,0,0.08),0_28px_64px_-20px_rgba(0,0,0,0.22)]'
            : 'rounded-[var(--radius-xl)] shadow-lift'
        ]"
      >
        <div class="mb-5 flex items-start justify-between gap-4">
          <div class="min-w-0">
            <DialogTitle
              :class="isAdminRoute
                ? 'text-[17px] font-medium leading-snug tracking-[-0.02em] text-ink'
                : 'text-[20px] font-semibold leading-snug tracking-[-0.02em] text-ink'"
            >
              {{ title }}
            </DialogTitle>
            <DialogDescription
              v-if="description"
              :class="isAdminRoute
                ? 'mt-1.5 text-[13px] leading-5 text-faint'
                : 'mt-2 text-[14px] leading-6 text-faint'"
            >
              {{ description }}
            </DialogDescription>
          </div>
          <DialogClose
            aria-label="关闭弹窗"
            class="shrink-0 flex items-center justify-center transition-colors"
            :class="isAdminRoute
              ? 'h-8 w-8 rounded-[9px] text-faint hover:bg-canvas hover:text-ink'
              : 'icon-slot-40 sm:icon-slot-32 rounded-full bg-canvas text-faint hover:bg-mist hover:text-ink'"
          >
            <FontAwesomeIcon icon="times" class="h-3.5 w-3.5" />
          </DialogClose>
        </div>
        <slot />
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
