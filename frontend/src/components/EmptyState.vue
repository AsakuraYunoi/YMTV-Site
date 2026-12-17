<script setup lang="ts">
withDefaults(
  defineProps<{
    icon: string
    title: string
    description: string
    actionLabel?: string
    actionTo?: string
    secondaryLabel?: string
    secondaryTo?: string
    compact?: boolean
  }>(),
  { compact: false }
)

const emit = defineEmits<{ action: [] }>()
</script>

<template>
  <div
    class="rounded-[var(--radius-xl)] border border-line/70 bg-surface text-center"
    :class="compact ? 'px-6 py-12' : 'px-6 py-16'"
  >
    <span class="icon-slot-40 mx-auto rounded-full bg-canvas text-faint">
      <FontAwesomeIcon :icon="icon" class="h-4 w-4" aria-hidden="true" />
    </span>
    <h2 class="mt-4 text-[18px] font-semibold tracking-[-0.015em] text-ink">{{ title }}</h2>
    <p class="mx-auto mt-2 max-w-md text-[14px] leading-6 text-faint">{{ description }}</p>
    <div v-if="actionLabel || secondaryLabel" class="mt-6 flex flex-wrap items-center justify-center gap-3">
      <RouterLink v-if="actionLabel && actionTo" :to="actionTo" class="btn-primary">
        {{ actionLabel }}
      </RouterLink>
      <button v-else-if="actionLabel" type="button" class="btn-primary" @click="emit('action')">
        {{ actionLabel }}
      </button>
      <RouterLink v-if="secondaryLabel && secondaryTo" :to="secondaryTo" class="btn-secondary">
        {{ secondaryLabel }}
      </RouterLink>
    </div>
  </div>
</template>
