<script setup lang="ts">
import { computed } from 'vue'
import type { Member } from '../types'
import { avatarTone } from '../lib/constants'

const props = withDefaults(
  defineProps<{
    member: Member | null | undefined
    size?: number
    className?: string
  }>(),
  {
    size: 40,
    className: ''
  }
)

const tone = computed(() => (props.member ? avatarTone(props.member.id) : ['#EEF2F8', '#EEF2F8']))
const background = computed(() =>
  props.member?.avatar ? '#EEF2F8' : tone.value[0]
)
</script>

<template>
  <span
    v-if="!member"
    class="inline-flex shrink-0 items-center justify-center rounded-full bg-mist text-faint"
    :class="className"
    :style="{ width: `${size}px`, height: `${size}px` }"
    aria-hidden="true"
  >
    ?
  </span>
  <span
    v-else
    class="inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full font-semibold text-white ring-2 ring-white/80"
    :class="className"
    :style="{
      width: `${size}px`,
      height: `${size}px`,
      background,
      fontSize: `${Math.max(12, size * 0.36)}px`
    }"
    :aria-label="member.name"
  >
    <img
      v-if="member.avatar"
      :src="member.avatar"
      :alt="`${member.name}的头像`"
      class="h-full w-full object-cover"
    />
    <template v-else>{{ member.name.slice(0, 1) }}</template>
  </span>
</template>
