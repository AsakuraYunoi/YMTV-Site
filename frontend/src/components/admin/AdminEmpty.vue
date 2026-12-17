<script setup lang="ts">
defineProps<{
  icon: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="rounded-card border border-dashed border-line bg-canvas/60 px-6 py-12 text-center">
    <span class="mx-auto flex h-11 w-11 items-center justify-center rounded-full bg-surface text-faint shadow-soft">
      <FontAwesomeIcon :icon="icon" class="h-4 w-4" />
    </span>
    <h3 class="mt-4 text-sm font-semibold text-ink">{{ title }}</h3>
    <p class="mx-auto mt-2 max-w-md text-xs leading-6 text-muted">{{ description }}</p>
    <div v-if="$slots.default" class="mt-4 flex justify-center"><slot /></div>
  </div>
</template>
