<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    label: string
    values: Array<number | string>
    value: number | string
    unit?: string
  }>(),
  { unit: '' }
)

const emit = defineEmits<{ 'update:value': [value: number | string] }>()

const ITEM_HEIGHT = 42
const scrollRef = ref<HTMLDivElement | null>(null)
let frame: number | null = null

function scrollToValue() {
  const index = props.values.findIndex((item) => item === props.value)
  if (index < 0 || !scrollRef.value) return
  scrollRef.value.scrollTop = index * ITEM_HEIGHT
}

function handleScroll() {
  if (frame !== null) return
  frame = requestAnimationFrame(() => {
    frame = null
    const node = scrollRef.value
    if (!node) return
    const index = Math.max(0, Math.min(props.values.length - 1, Math.round(node.scrollTop / ITEM_HEIGHT)))
    const next = props.values[index]
    if (next !== props.value) emit('update:value', next)
  })
}

function selectValue(item: number | string) {
  emit('update:value', item)
  const index = props.values.findIndex((option) => option === item)
  scrollRef.value?.scrollTo({ top: index * ITEM_HEIGHT, behavior: 'smooth' })
}

onMounted(() => {
  requestAnimationFrame(scrollToValue)
})

watch(
  () => props.values,
  () => {
    void nextTick(scrollToValue)
  }
)
</script>

<template>
  <div class="w-full min-w-0">
    <span class="mb-2 block text-center text-[11px] font-medium tracking-[0.16em] text-faint">
      {{ label }}
    </span>
    <div class="relative">
      <div class="pointer-events-none absolute inset-x-0 top-0 z-10 h-[84px] bg-gradient-to-b from-white via-white/80 to-transparent" aria-hidden="true" />
      <div class="pointer-events-none absolute inset-x-0 bottom-0 z-10 h-[84px] bg-gradient-to-t from-white via-white/80 to-transparent" aria-hidden="true" />
      <div class="pointer-events-none absolute inset-x-2 top-1/2 z-10 h-[42px] -translate-y-1/2 rounded-button border border-pujiang/10 bg-mist/70" aria-hidden="true" />
      <div
        ref="scrollRef"
        class="scrollbar-hide relative z-20 h-[208px] snap-y snap-mandatory overflow-y-auto overscroll-contain"
        role="listbox"
        :aria-label="label"
        tabindex="0"
        :style="{ paddingTop: '84px', paddingBottom: '84px' }"
        @scroll="handleScroll"
      >
        <button
          v-for="item in values"
          :key="item"
          type="button"
          role="option"
          :aria-selected="item === value"
          class="flex h-[42px] w-full snap-center items-center justify-center rounded-button px-2 text-sm transition duration-250"
          :class="
            item === value
              ? 'font-semibold text-pujiang'
              : 'text-faint hover:text-muted focus-visible:text-pujiang'
          "
          @click="selectValue(item)"
        >
          {{ item }}
          <span v-if="unit" class="ml-1 text-[11px] font-normal opacity-75">{{ unit }}</span>
        </button>
      </div>
    </div>
  </div>
</template>
