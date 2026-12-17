<script setup lang="ts">
withDefaults(
  defineProps<{
    size?: number
    framed?: boolean
    className?: string
  }>(),
  {
    size: 40,
    framed: true,
    className: ''
  }
)
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center overflow-hidden"
    :class="[framed ? 'rounded-[9px] bg-white p-1' : 'rounded-[9px]', className]"
    :style="{ width: `${size}px`, height: `${size}px` }"
  >
    <img src="/api/site-resource/assets/ymtv-logo.png" alt="育明电视台 YMTV 台标" class="h-full w-full object-contain" />
  </span>
</template>
