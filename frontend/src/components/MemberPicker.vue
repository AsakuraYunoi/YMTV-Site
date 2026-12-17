<script setup lang="ts">
import { computed } from 'vue'
import type { Member } from '../types'
import { getMemberPositions, isRegisteredAccount } from '../lib/constants'
import AvatarBadge from './AvatarBadge.vue'

const props = defineProps<{
  members: Member[]
  selectedIds: string[]
}>()

const emit = defineEmits<{ 'update:selectedIds': [ids: string[]] }>()

const groupedMembers = computed(() => {
  const available = props.members
    .filter((member) => isRegisteredAccount(member))
    .sort((a, b) => a.cohort - b.cohort || a.name.localeCompare(b.name, 'zh-CN'))
  const groups = new Map<number, Member[]>()
  available.forEach((member) => {
    const list = groups.get(member.cohort) ?? []
    list.push(member)
    groups.set(member.cohort, list)
  })
  return Array.from(groups.entries())
})

function toggle(memberId: string) {
  if (props.selectedIds.includes(memberId)) {
    emit(
      'update:selectedIds',
      props.selectedIds.filter((id) => id !== memberId)
    )
    return
  }
  emit('update:selectedIds', [...props.selectedIds, memberId])
}
</script>

<template>
  <div v-if="groupedMembers.length === 0" class="rounded-bubble border border-dashed border-line bg-canvas/60 px-5 py-8 text-center">
    <FontAwesomeIcon icon="user-friends" class="mx-auto h-4 w-4 text-faint" aria-hidden="true" />
    <p class="mt-3 text-xs text-muted">暂无可选成员</p>
    <p class="mt-1 text-[10px] text-faint">成员完成注册后，会按届数出现在这里。</p>
  </div>
  <div v-else class="rounded-bubble border border-line/80 bg-canvas/45">
    <div class="flex items-center justify-between gap-3 border-b border-line/80 px-4 py-3">
      <p class="text-[11px] font-medium text-ink">
        已选择 <span class="text-pujiang">{{ selectedIds.length }}</span> 人
      </p>
      <button
        v-if="selectedIds.length > 0"
        type="button"
        class="text-[10px] font-medium text-faint transition duration-250 hover:text-danger"
        @click="emit('update:selectedIds', [])"
      >
        清空选择
      </button>
    </div>
    <div class="max-h-[320px] overflow-y-auto px-3 py-3">
      <section v-for="[cohort, cohortMembers] in groupedMembers" :key="cohort" class="mb-4 last:mb-0">
        <div class="mb-2 flex items-center justify-between px-1">
          <h3 class="text-[10px] font-semibold tracking-[0.06em] text-pujiang">{{ cohort }} 届</h3>
          <span class="text-[9px] text-faint">{{ cohortMembers.length }} 人</span>
        </div>
        <div class="grid gap-1.5 sm:grid-cols-2">
          <button
            v-for="member in cohortMembers"
            :key="member.id"
            type="button"
            :aria-pressed="selectedIds.includes(member.id)"
            class="flex items-center gap-2.5 rounded-button border px-2.5 py-2 text-left transition duration-250"
            :class="
              selectedIds.includes(member.id)
                ? 'border-pujiang/35 bg-surface shadow-soft'
                : 'border-transparent bg-surface/65 hover:border-line hover:bg-surface'
            "
            @click="toggle(member.id)"
          >
            <AvatarBadge :member="member" :size="26" />
            <span class="min-w-0 flex-1">
              <span class="block truncate text-[11px] font-medium text-ink">{{ member.name }}</span>
              <span class="mt-0.5 block truncate text-[9px] text-faint">
                {{ getMemberPositions(member.direction).join(' / ') }}
              </span>
            </span>
            <span
              class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full border"
              :class="
                selectedIds.includes(member.id)
                  ? 'border-pujiang bg-pujiang text-white'
                  : 'border-line bg-surface text-transparent'
              "
              aria-hidden="true"
            >
              <FontAwesomeIcon icon="check" class="h-1.5 w-1.5" />
            </span>
          </button>
        </div>
      </section>
    </div>
  </div>
</template>
