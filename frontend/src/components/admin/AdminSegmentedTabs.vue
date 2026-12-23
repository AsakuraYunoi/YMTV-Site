<script setup lang="ts" generic="T extends string">
import { TabsList, TabsRoot, TabsTrigger } from '@animate-ui/vue/primitives/reka-ui/tabs'

export interface SegmentedTabItem<K extends string = string> {
  id: K
  label: string
  count?: number | null
}

withDefaults(
  defineProps<{
    modelValue: T
    items: SegmentedTabItem<T>[]
    variant?: 'primary' | 'surface'
    size?: 'sm' | 'md'
    pill?: boolean
  }>(),
  {
    variant: 'surface',
    size: 'md',
    pill: true
  }
)

const emit = defineEmits<{
  'update:modelValue': [value: T]
}>()

function onUpdate(value: string | number) {
  emit('update:modelValue', String(value) as T)
}
</script>

<template>
  <TabsRoot
    :model-value="modelValue"
    activation-mode="automatic"
    @update:model-value="onUpdate"
  >
    <TabsList
      class="relative inline-flex max-w-full items-center gap-0.5 overflow-x-auto scrollbar-hide bg-canvas p-1"
      :class="pill ? 'rounded-full' : 'rounded-[10px]'"
    >
      <TabsTrigger
        v-for="item in items"
        :key="item.id"
        :value="item.id"
        class="relative z-10 inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap font-medium transition-colors duration-200 focus-visible:outline-none"
        :class="[
          pill ? 'rounded-full' : 'rounded-[8px]',
          size === 'sm' ? 'px-3 py-1 text-[12px]' : 'px-4 py-1.5 text-[13px]',
          variant === 'primary'
            ? 'text-faint hover:text-ink data-[state=active]:bg-ink data-[state=active]:text-ink-inverse'
            : 'text-faint hover:text-ink data-[state=active]:bg-surface data-[state=active]:text-ink data-[state=active]:shadow-[0_1px_3px_rgba(0,0,0,0.06)]'
        ]"
      >
        <span>{{ item.label }}</span>
        <span
          v-if="typeof item.count === 'number'"
          class="inline-flex min-w-[18px] items-center justify-center rounded-full px-1.5 py-px font-mono text-[10px] font-medium tabular-nums leading-[14px] transition-colors duration-200"
          :class="
            modelValue === item.id
              ? variant === 'primary'
                ? 'bg-ink-inverse/20 text-ink-inverse'
                : 'bg-canvas text-ink'
              : 'bg-surface/80 text-faint'
          "
        >
          {{ item.count }}
        </span>
      </TabsTrigger>
    </TabsList>
  </TabsRoot>
</template>
