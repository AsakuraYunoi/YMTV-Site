<script setup lang="ts">
defineProps<{
  eyebrow?: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="mb-4 flex flex-col justify-between gap-3 sm:mb-5 md:flex-row md:items-end">
    <div class="min-w-0">
      <h2 class="text-[18px] font-semibold tracking-tight text-ink sm:text-[20px]">{{ title }}</h2>
      <p class="mt-1 max-w-2xl text-[13px] leading-6 text-faint">{{ description }}</p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2">
      <slot name="actions" />
    </div>
  </div>
</template>
