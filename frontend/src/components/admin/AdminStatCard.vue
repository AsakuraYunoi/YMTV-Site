<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'

const props = withDefaults(
  defineProps<{
    label: string
    value: string | number
    note: string
    icon: string
    tone?: 'blue' | 'butter' | 'blush' | 'mist'
    to?: string
    actionLabel?: string
    highlight?: boolean
  }>(),
  { tone: 'mist', to: undefined, actionLabel: undefined, highlight: false }
)

const toneClasses = computed(() => {
  switch (props.tone) {
    case 'blue':
      return 'bg-blue-500/12 text-blue-600 dark:bg-blue-400/15 dark:text-blue-300'
    case 'blush':
      return props.highlight
        ? 'bg-amber-500/15 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300'
        : 'bg-rose-500/10 text-rose-600 dark:bg-rose-400/15 dark:text-rose-300'
    case 'butter':
      return 'bg-emerald-500/12 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300'
    default:
      return 'bg-slate-500/10 text-slate-600 dark:bg-slate-400/15 dark:text-slate-300'
  }
})
</script>

<template>
  <component
    :is="to ? RouterLink : 'article'"
    :to="to"
    class="admin-card group relative flex min-w-0 flex-col justify-between p-4 sm:p-5"
    :class="[
      to ? 'admin-card-interactive cursor-pointer' : '',
      highlight ? '!border-amber-500/35' : ''
    ]"
  >
    <div class="flex items-start justify-between gap-3">
      <span class="truncate text-[13px] font-medium text-muted">{{ label }}</span>
      <span
        class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[10px] transition-transform duration-200 group-hover:scale-105"
        :class="toneClasses"
      >
        <FontAwesomeIcon :icon="icon" class="h-3.5 w-3.5" aria-hidden="true" />
      </span>
    </div>

    <div class="mt-3 flex items-baseline gap-2">
      <p class="text-[26px] font-semibold leading-none tabular-nums tracking-[-0.03em] text-ink sm:text-[30px]">
        {{ value }}
      </p>
      <span
        v-if="highlight"
        class="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-300"
      >
        <span class="h-1.5 w-1.5 rounded-full bg-amber-500" />
        待处理
      </span>
    </div>

    <div class="mt-3 flex items-center justify-between gap-2 border-t border-line/40 pt-2.5">
      <p class="line-clamp-1 text-[11px] text-faint sm:text-[12px]">{{ actionLabel || note }}</p>
      <FontAwesomeIcon
        v-if="to"
        icon="chevron-right"
        class="h-2.5 w-2.5 shrink-0 text-faint/70 transition-all duration-200 group-hover:translate-x-0.5 group-hover:text-apple-link"
        aria-hidden="true"
      />
    </div>
  </component>
</template>
