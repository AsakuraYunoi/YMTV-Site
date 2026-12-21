<script setup lang="ts">
defineProps<{
  eyebrow?: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="mb-5 flex flex-col justify-between gap-3.5 sm:mb-6 md:flex-row md:items-end">
    <div class="min-w-0">
      <h2 class="text-[20px] font-semibold tracking-[-0.02em] text-ink sm:text-[22px]">{{ title }}</h2>
      <p class="mt-1 max-w-2xl text-[13px] leading-6 text-faint">{{ description }}</p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2.5">
      <slot name="actions" />
    </div>
  </div>
</template>
