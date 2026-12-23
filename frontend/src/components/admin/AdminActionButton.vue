<script setup lang="ts">
import { computed } from 'vue'
import { Button } from '@animate-ui/vue/primitives/buttons/button'

export type ActionButtonState = 'idle' | 'loading' | 'success' | 'error'

const props = withDefaults(
  defineProps<{
    state?: ActionButtonState
    variant?: 'primary' | 'secondary' | 'subtle'
    size?: 'sm' | 'md'
    type?: 'button' | 'submit' | 'reset'
    disabled?: boolean
    icon?: string
    label: string
    loadingLabel?: string
    successLabel?: string
    errorLabel?: string
    pill?: boolean
  }>(),
  {
    state: 'idle',
    variant: 'primary',
    size: 'md',
    type: 'button',
    disabled: false,
    icon: undefined,
    loadingLabel: '处理中…',
    successLabel: '已完成',
    errorLabel: '操作失败',
    pill: false
  }
)

const isBusy = computed(() => props.state === 'loading')

const sizeClass = computed(() => {
  if (props.size === 'sm') return 'min-h-[34px] px-3.5 text-[12px] gap-1.5'
  return 'min-h-[38px] px-4 text-[13px] gap-2'
})

const radiusClass = computed(() => (props.pill ? 'rounded-full' : 'rounded-[10px]'))

const variantClass = computed(() => {
  if (props.state === 'success') {
    return 'border border-[#40B883]/30 bg-[#40B883]/12 text-[#238a5e] dark:border-[#42D392]/35 dark:bg-[#42D392]/15 dark:text-[#42D392] shadow-[0_1px_2px_rgba(64,184,131,0.12)]'
  }
  if (props.state === 'error') {
    return 'border border-rose-500/30 bg-rose-500/10 text-rose-600 dark:border-rose-400/35 dark:bg-rose-400/15 dark:text-rose-300 admin-btn-shake'
  }
  if (props.variant === 'primary') {
    return 'border border-transparent bg-ink text-ink-inverse shadow-[0_1px_2px_rgba(0,0,0,0.12),inset_0_1px_0_rgba(255,255,255,0.12)] hover:bg-ink/88 dark:shadow-[0_1px_2px_rgba(0,0,0,0.4)]'
  }
  if (props.variant === 'subtle') {
    return 'border border-transparent bg-transparent text-faint hover:bg-canvas hover:text-ink'
  }
  return 'border border-line bg-surface text-ink shadow-[0_1px_2px_rgba(0,0,0,0.03)] hover:bg-canvas/80 hover:border-ink/20 dark:bg-canvas dark:hover:bg-surface'
})
</script>

<template>
  <Button
    :type="type"
    :disabled="disabled || isBusy"
    :hover-scale="disabled || isBusy ? 1 : 1.015"
    :tap-scale="disabled || isBusy ? 1 : 0.96"
    class="relative inline-flex shrink-0 cursor-pointer items-center justify-center overflow-hidden whitespace-nowrap font-medium select-none transition-[background-color,border-color,color,box-shadow,opacity] duration-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ink/25 focus-visible:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-55"
    :class="[sizeClass, radiusClass, variantClass]"
    :data-state="state"
  >
    <Transition name="admin-btn-content" mode="out-in">
      <span v-if="state === 'loading'" key="loading" class="inline-flex items-center gap-1.5">
        <span class="inline-flex h-3.5 w-3.5 items-center justify-center">
          <svg class="h-3.5 w-3.5 animate-spin" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <circle cx="12" cy="12" r="9.5" stroke="currentColor" stroke-width="2.4" stroke-opacity="0.22" />
            <path d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
          </svg>
        </span>
        <span>{{ loadingLabel }}</span>
      </span>

      <span v-else-if="state === 'success'" key="success" class="inline-flex items-center gap-1.5">
        <span class="admin-check-pop inline-flex h-3.5 w-3.5 items-center justify-center">
          <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="none" aria-hidden="true">
            <path
              class="admin-check-draw"
              d="M4.5 10.5L8.2 14.2L15.5 6.3"
              stroke="currentColor"
              stroke-width="2.2"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </span>
        <span>{{ successLabel }}</span>
      </span>

      <span v-else-if="state === 'error'" key="error" class="inline-flex items-center gap-1.5">
        <FontAwesomeIcon icon="exclamation" class="h-3 w-3" aria-hidden="true" />
        <span>{{ errorLabel }}</span>
      </span>

      <span v-else key="idle" class="inline-flex items-center gap-1.5">
        <FontAwesomeIcon v-if="icon" :icon="icon" class="h-3 w-3 opacity-80" aria-hidden="true" />
        <span>{{ label }}</span>
      </span>
    </Transition>
  </Button>
</template>
