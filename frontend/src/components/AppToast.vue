<script setup lang="ts">
import { useToast } from '../composables/useToast'

const { toasts, dismiss } = useToast()
</script>

<template>
  <Teleport to="body">
    <div
      class="pointer-events-none fixed bottom-[calc(1.5rem+env(safe-area-inset-bottom))] left-1/2 z-[100] flex w-full max-w-sm -translate-x-1/2 flex-col items-center gap-2 px-4"
      aria-live="polite"
    >
      <TransitionGroup name="toast">
        <div
          v-for="item in toasts"
          :key="item.id"
          class="glass-toast pointer-events-auto inline-flex min-h-[40px] items-center gap-2 rounded-full py-2 pl-4 pr-2 text-[13px] font-medium shadow-lift"
          :class="
            item.tone === 'error'
              ? 'bg-danger text-white'
              : 'bg-[#1D1D1F] text-white dark:bg-[#2C2C2E] dark:border-white/15'
          "
        >
          <span>{{ item.message }}</span>
          <button
            type="button"
            aria-label="关闭提示"
            class="icon-slot-24 rounded-full opacity-80 transition-opacity hover:opacity-100"
            @click="dismiss(item.id)"
          >
            <FontAwesomeIcon icon="times" class="h-3 w-3" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>
