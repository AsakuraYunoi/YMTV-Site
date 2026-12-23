<script setup lang="ts">
defineProps<{
  icon: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="rounded-[12px] border border-dashed border-line bg-canvas/50 px-6 py-12 text-center">
    <span class="mx-auto flex h-11 w-11 items-center justify-center rounded-full border border-line bg-surface text-faint shadow-[0_1px_2px_rgba(0,0,0,0.03)]">
      <FontAwesomeIcon :icon="icon" class="h-4 w-4" />
    </span>
    <h3 class="mt-4 text-[14px] font-medium text-ink">{{ title }}</h3>
    <p class="mx-auto mt-1.5 max-w-md text-[12px] leading-6 text-faint">{{ description }}</p>
    <div v-if="$slots.default" class="mt-4 flex justify-center"><slot /></div>
  </div>
</template>
