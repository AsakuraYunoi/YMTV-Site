<script setup lang="ts">
import type { Activity } from '../types'
import {
  formatShortDate,
  getActivityCardLabel,
  getActivityParticipantCount
} from '../lib/constants'
import CopyStatusBadge from './CopyStatusBadge.vue'

withDefaults(
  defineProps<{
    activity: Activity
    compact?: boolean
  }>(),
  { compact: false }
)
</script>

<template>
  <RouterLink
    :to="`/activities/${activity.id}`"
    class="group block rounded-[var(--radius-lg)] border border-line/70 bg-surface transition-colors duration-200 hover:border-ink/25"
    :class="compact ? 'p-4' : 'p-6'"
  >
    <div class="flex items-start justify-between gap-3">
      <h3
        class="line-clamp-1 font-semibold tracking-[-0.015em] text-ink transition-colors group-hover:text-apple-link"
        :class="compact ? 'text-[15px]' : 'text-[18px]'"
      >
        {{ activity.name }}
      </h3>
      <CopyStatusBadge :status="activity.copyStatus" compact />
    </div>
    <div class="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-faint tabular-nums">
      <span>{{ formatShortDate(activity.date) }}</span>
      <span>·</span>
      <span>{{ activity.location || '地点待补充' }}</span>
    </div>
    <div class="mt-4 flex items-center justify-between gap-3 border-t border-line/60 pt-4 text-[12px] text-faint">
      <div class="flex items-center gap-2 tabular-nums">
        <span>{{ getActivityParticipantCount(activity) }} 人参与</span>
        <span>·</span>
        <span>{{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张卡</span>
        <template v-if="activity.noteCount > 0">
          <span>·</span>
          <span>{{ activity.noteCount }} 篇关联帖</span>
        </template>
      </div>
      <span class="apple-link text-[12px]">
        详情
        <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" aria-hidden="true" />
      </span>
    </div>
  </RouterLink>
</template>
