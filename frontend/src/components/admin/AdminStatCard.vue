<script setup lang="ts">
withDefaults(
  defineProps<{
    label: string
    value: string | number
    note: string
    icon: string
    tone?: 'blue' | 'butter' | 'blush' | 'mist'
  }>(),
  { tone: 'mist' }
)
</script>

<template>
  <article class="min-w-0 rounded-card border border-line bg-surface p-3.5 shadow-soft sm:p-4">
    <div class="flex items-center justify-between gap-2 text-[12px] text-faint">
      <span class="truncate">{{ label }}</span>
      <FontAwesomeIcon :icon="icon" class="h-3.5 w-3.5 shrink-0 opacity-60" aria-hidden="true" />
    </div>
    <p class="mt-2 text-[22px] font-semibold leading-none tabular-nums tracking-tight text-ink sm:text-[26px]">{{ value }}</p>
    <p class="mt-2 line-clamp-2 text-[11px] leading-4 text-faint sm:text-[12px]">{{ note }}</p>
  </article>
</template>
