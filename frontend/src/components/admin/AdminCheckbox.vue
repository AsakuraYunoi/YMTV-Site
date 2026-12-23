<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    modelValue: boolean
    indeterminate?: boolean
    disabled?: boolean
    label?: string
    ariaLabel?: string
    size?: 'sm' | 'md'
  }>(),
  {
    indeterminate: false,
    disabled: false,
    label: '',
    ariaLabel: undefined,
    size: 'md'
  }
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
}>()

function toggle() {
  if (props.disabled) return
  emit('update:modelValue', !props.modelValue)
}
</script>

<template>
  <button
    type="button"
    role="checkbox"
    :aria-checked="indeterminate ? 'mixed' : modelValue"
    :aria-label="ariaLabel || label || '选择'"
    :disabled="disabled"
    class="group inline-flex shrink-0 items-center gap-2 text-left outline-none disabled:cursor-not-allowed disabled:opacity-45"
    @click.stop="toggle"
  >
    <span
      class="inline-flex shrink-0 items-center justify-center rounded-[5px] border transition-all duration-150 group-active:scale-90 group-focus-visible:ring-[3px] group-focus-visible:ring-ink/10"
      :class="[
        size === 'sm' ? 'h-4 w-4' : 'h-[18px] w-[18px]',
        modelValue || indeterminate
          ? 'border-ink bg-ink text-ink-inverse shadow-[0_1px_2px_rgba(0,0,0,0.12)]'
          : 'border-line bg-surface text-transparent group-hover:border-ink/40'
      ]"
    >
      <svg
        v-if="indeterminate && !modelValue"
        viewBox="0 0 16 16"
        fill="none"
        class="h-3 w-3 admin-check-pop"
        aria-hidden="true"
      >
        <path d="M3.5 8H12.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" />
      </svg>
      <svg
        v-else-if="modelValue"
        viewBox="0 0 16 16"
        fill="none"
        class="h-3 w-3 admin-check-pop"
        aria-hidden="true"
      >
        <path
          d="M3.25 8.5L6.5 11.75L12.75 4.75"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          class="admin-check-draw"
        />
      </svg>
    </span>
    <span v-if="label || $slots.default" class="text-[13px] text-ink">
      <slot>{{ label }}</slot>
    </span>
  </button>
</template>
