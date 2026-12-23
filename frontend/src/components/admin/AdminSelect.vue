<script setup lang="ts">
import { computed } from 'vue'
import {
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectValue,
  SelectViewport
} from 'reka-ui'

export interface AdminSelectOption {
  value: string | number
  label: string
  description?: string
  disabled?: boolean
}

const EMPTY_SENTINEL = '__YMTV_EMPTY__'

const props = withDefaults(
  defineProps<{
    modelValue: string | number | null | undefined
    options: AdminSelectOption[]
    placeholder?: string
    disabled?: boolean
    triggerClass?: string
    ariaLabel?: string
  }>(),
  {
    placeholder: '请选择',
    disabled: false,
    triggerClass: '',
    ariaLabel: undefined
  }
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

function toInternal(val: string | number | null | undefined): string {
  const s = val === null || val === undefined ? '' : String(val)
  return s === '' ? EMPTY_SENTINEL : s
}

function fromInternal(val: string): string {
  return val === EMPTY_SENTINEL ? '' : val
}

const internalValue = computed({
  get: () => toInternal(props.modelValue),
  set: (val: string) => emit('update:modelValue', fromInternal(val))
})

const selectedLabel = computed(() => {
  const key = toInternal(props.modelValue)
  return props.options.find((opt) => toInternal(opt.value) === key)?.label ?? ''
})
</script>

<template>
  <SelectRoot v-model="internalValue" :disabled="disabled">
    <SelectTrigger
      :aria-label="ariaLabel"
      class="admin-select-trigger group inline-flex h-[38px] w-full min-w-0 items-center justify-between gap-2 rounded-[10px] border border-line bg-surface px-3 text-left text-[13px] text-ink outline-none transition-all duration-150 hover:border-ink/25 focus-visible:border-ink/50 focus-visible:ring-[3px] focus-visible:ring-ink/[0.06] data-[placeholder]:text-faint disabled:cursor-not-allowed disabled:bg-canvas disabled:text-faint"
      :class="triggerClass"
    >
      <SelectValue :placeholder="placeholder" class="min-w-0 flex-1 truncate">
        {{ selectedLabel || placeholder }}
      </SelectValue>
      <FontAwesomeIcon
        icon="chevron-down"
        class="h-2.5 w-2.5 shrink-0 text-faint transition-transform duration-200 group-data-[state=open]:rotate-180 group-data-[state=open]:text-ink"
        aria-hidden="true"
      />
    </SelectTrigger>

    <SelectPortal>
      <SelectContent
        position="popper"
        :side-offset="5"
        :collision-padding="8"
        class="admin-shell admin-popover-surface z-[120] max-h-[min(320px,var(--reka-select-content-available-height))] min-w-[var(--reka-select-trigger-width)] max-w-[min(360px,calc(100vw-1rem))] overflow-hidden rounded-[12px] border border-line bg-surface p-1 shadow-[0_4px_12px_rgba(0,0,0,0.06),0_16px_36px_-12px_rgba(0,0,0,0.16)]"
      >
        <SelectViewport class="max-h-[304px] overflow-y-auto p-0.5">
          <SelectItem
            v-for="opt in options"
            :key="String(opt.value)"
            :value="toInternal(opt.value)"
            :disabled="opt.disabled"
            class="relative flex cursor-pointer select-none items-center justify-between gap-3 rounded-[8px] px-2.5 py-2 text-[13px] text-ink outline-none transition-colors duration-100 data-[disabled]:cursor-not-allowed data-[highlighted]:bg-canvas data-[state=checked]:bg-canvas/70 data-[state=checked]:font-medium data-[disabled]:opacity-40"
          >
            <div class="min-w-0 flex-1">
              <SelectItemText class="block truncate">{{ opt.label }}</SelectItemText>
              <span v-if="opt.description" class="mt-0.5 block truncate text-[11px] font-normal text-faint">
                {{ opt.description }}
              </span>
            </div>
            <SelectItemIndicator class="inline-flex h-4 w-4 shrink-0 items-center justify-center text-ink">
              <svg viewBox="0 0 16 16" fill="none" class="h-3.5 w-3.5" aria-hidden="true">
                <path
                  d="M3.25 8.5L6.5 11.75L12.75 4.75"
                  stroke="currentColor"
                  stroke-width="2"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  class="admin-check-draw"
                />
              </svg>
            </SelectItemIndicator>
          </SelectItem>
        </SelectViewport>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>
