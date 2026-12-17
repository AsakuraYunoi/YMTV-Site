<script setup lang="ts">
import type { CopyStatus } from '../types'
import { COPY_STATUS_META } from '../lib/constants'

withDefaults(
  defineProps<{
    status: CopyStatus
    compact?: boolean
  }>(),
  { compact: false }
)
</script>

<template>
  <span
    class="inline-flex items-center gap-1.5 rounded-full border font-medium"
    :class="[
      COPY_STATUS_META[status].className,
      compact ? 'px-2.5 py-1 text-[11px]' : 'px-3 py-1.5 text-xs'
    ]"
  >
    <span class="h-1.5 w-1.5 rounded-full" :class="COPY_STATUS_META[status].dot" aria-hidden="true" />
    {{ COPY_STATUS_META[status].label }}
  </span>
</template>
