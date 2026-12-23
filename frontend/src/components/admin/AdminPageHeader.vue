<script setup lang="ts">
defineProps<{
  eyebrow?: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="mb-5 flex flex-col justify-between gap-3.5 sm:mb-7 sm:gap-4 md:flex-row md:items-end">
    <div class="min-w-0">
      <div
        v-if="eyebrow"
        class="mb-3 inline-flex items-center gap-1.5 rounded-full bg-canvas px-3 py-1 text-[11px] font-medium text-faint"
      >
        <span class="h-1.5 w-1.5 rounded-full" style="background-color: var(--vue-emerald);" aria-hidden="true" />
        <span>{{ eyebrow }}</span>
      </div>
      <h2 class="text-[24px] font-medium leading-[1.2] tracking-[-0.02em] text-ink sm:text-[32px] sm:leading-[1.15]">
        {{ title }}
      </h2>
      <p class="mt-2 max-w-2xl text-[14px] leading-relaxed text-faint">{{ description }}</p>
    </div>
    <div v-if="$slots.actions" class="flex flex-wrap items-center gap-2 sm:gap-2.5">
      <slot name="actions" />
    </div>
  </div>
</template>
