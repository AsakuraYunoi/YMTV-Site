<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'

const props = withDefaults(
  defineProps<{
    modelValue: string
    placeholder?: string
    disabled?: boolean
    required?: boolean
  }>(),
  {
    placeholder: '选择日期',
    disabled: false,
    required: false
  }
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const open = ref(false)
const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日']

function parseIso(raw: string): { year: number; month: number; day: number } | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(raw.trim())
  if (!m) return null
  const year = Number(m[1])
  const month = Number(m[2]) - 1
  const day = Number(m[3])
  if (month < 0 || month > 11 || day < 1 || day > 31) return null
  return { year, month, day }
}

function toIso(year: number, month: number, day: number): string {
  return `${year}-${String(month + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}

const today = new Date()
const todayIso = toIso(today.getFullYear(), today.getMonth(), today.getDate())

const initial = parseIso(props.modelValue)
const viewYear = ref(initial?.year ?? today.getFullYear())
const viewMonth = ref(initial?.month ?? today.getMonth())

watch(open, (isOpen) => {
  if (!isOpen) return
  const parsed = parseIso(props.modelValue)
  if (parsed) {
    viewYear.value = parsed.year
    viewMonth.value = parsed.month
  }
})

const displayText = computed(() => {
  const parsed = parseIso(props.modelValue)
  if (!parsed) return ''
  return `${parsed.year} / ${String(parsed.month + 1).padStart(2, '0')} / ${String(parsed.day).padStart(2, '0')}`
})

const monthLabel = computed(() => `${viewYear.value} 年 ${viewMonth.value + 1} 月`)

interface CalendarCell {
  iso: string
  day: number
  currentMonth: boolean
  isToday: boolean
  isSelected: boolean
}

const cells = computed<CalendarCell[]>(() => {
  const firstDay = new Date(viewYear.value, viewMonth.value, 1)
  // 0=Sun..6=Sat -> 0=Mon..6=Sun
  const startOffset = (firstDay.getDay() + 6) % 7
  const daysInMonth = new Date(viewYear.value, viewMonth.value + 1, 0).getDate()
  const daysInPrev = new Date(viewYear.value, viewMonth.value, 0).getDate()

  const list: CalendarCell[] = []
  for (let i = startOffset - 1; i >= 0; i--) {
    const d = daysInPrev - i
    const prevDate = new Date(viewYear.value, viewMonth.value - 1, d)
    const iso = toIso(prevDate.getFullYear(), prevDate.getMonth(), prevDate.getDate())
    list.push({
      iso,
      day: d,
      currentMonth: false,
      isToday: iso === todayIso,
      isSelected: iso === props.modelValue
    })
  }
  for (let d = 1; d <= daysInMonth; d++) {
    const iso = toIso(viewYear.value, viewMonth.value, d)
    list.push({
      iso,
      day: d,
      currentMonth: true,
      isToday: iso === todayIso,
      isSelected: iso === props.modelValue
    })
  }
  const remaining = 42 - list.length
  for (let d = 1; d <= remaining; d++) {
    const nextDate = new Date(viewYear.value, viewMonth.value + 1, d)
    const iso = toIso(nextDate.getFullYear(), nextDate.getMonth(), nextDate.getDate())
    list.push({
      iso,
      day: d,
      currentMonth: false,
      isToday: iso === todayIso,
      isSelected: iso === props.modelValue
    })
  }
  return list
})

function prevMonth() {
  if (viewMonth.value === 0) {
    viewYear.value -= 1
    viewMonth.value = 11
  } else {
    viewMonth.value -= 1
  }
}

function nextMonth() {
  if (viewMonth.value === 11) {
    viewYear.value += 1
    viewMonth.value = 0
  } else {
    viewMonth.value += 1
  }
}

function selectDay(iso: string) {
  emit('update:modelValue', iso)
  open.value = false
}

function pickToday() {
  viewYear.value = today.getFullYear()
  viewMonth.value = today.getMonth()
  selectDay(todayIso)
}
</script>

<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger
      as-child
      :disabled="disabled"
    >
      <button
        type="button"
        class="group inline-flex h-[38px] w-full min-w-0 items-center justify-between gap-2 rounded-[10px] border border-line bg-surface px-3 text-left text-[13px] outline-none transition-all duration-150 hover:border-ink/25 focus-visible:border-ink/50 focus-visible:ring-[3px] focus-visible:ring-ink/[0.06] disabled:cursor-not-allowed disabled:bg-canvas disabled:text-faint"
        :class="displayText ? 'text-ink' : 'text-faint'"
      >
        <span class="truncate font-mono text-[13px] tabular-nums">{{ displayText || placeholder }}</span>
        <FontAwesomeIcon
          icon="calendar-alt"
          class="h-3.5 w-3.5 shrink-0 text-faint transition-colors group-hover:text-ink"
          aria-hidden="true"
        />
      </button>
    </PopoverTrigger>

    <PopoverPortal>
      <PopoverContent
        align="start"
        :side-offset="6"
        :collision-padding="8"
        class="admin-shell admin-popover-surface z-[120] w-[280px] rounded-[14px] border border-line bg-surface p-3 shadow-[0_4px_12px_rgba(0,0,0,0.06),0_18px_40px_-14px_rgba(0,0,0,0.18)]"
      >
        <div class="mb-2.5 flex items-center justify-between">
          <button
            type="button"
            class="inline-flex h-7 w-7 items-center justify-center rounded-[8px] text-faint transition-colors hover:bg-canvas hover:text-ink"
            aria-label="上个月"
            @click="prevMonth"
          >
            <FontAwesomeIcon icon="chevron-left" class="h-2.5 w-2.5" />
          </button>
          <span class="text-[13px] font-medium tabular-nums text-ink">{{ monthLabel }}</span>
          <button
            type="button"
            class="inline-flex h-7 w-7 items-center justify-center rounded-[8px] text-faint transition-colors hover:bg-canvas hover:text-ink"
            aria-label="下个月"
            @click="nextMonth"
          >
            <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
          </button>
        </div>

        <div class="mb-1 grid grid-cols-7 text-center">
          <span v-for="wd in WEEKDAYS" :key="wd" class="py-1 text-[11px] font-medium text-faint">
            {{ wd }}
          </span>
        </div>

        <div class="grid grid-cols-7 gap-y-0.5">
          <button
            v-for="cell in cells"
            :key="cell.iso"
            type="button"
            class="relative mx-auto flex h-8 w-8 items-center justify-center rounded-[8px] font-mono text-[12px] tabular-nums transition-all duration-100 active:scale-90"
            :class="[
              cell.isSelected
                ? 'bg-ink font-medium text-ink-inverse shadow-[0_1px_2px_rgba(0,0,0,0.14)]'
                : cell.currentMonth
                  ? 'text-ink hover:bg-canvas'
                  : 'text-faint/45 hover:bg-canvas/70'
            ]"
            @click="selectDay(cell.iso)"
          >
            {{ cell.day }}
            <span
              v-if="cell.isToday && !cell.isSelected"
              class="absolute bottom-1 left-1/2 h-1 w-1 -translate-x-1/2 rounded-full"
              style="background-color: var(--vue-emerald);"
            />
          </button>
        </div>

        <div class="mt-2.5 flex items-center justify-between border-t border-line pt-2.5">
          <button
            type="button"
            class="rounded-[7px] px-2 py-1 text-[12px] font-medium text-ink transition-colors hover:bg-canvas"
            @click="pickToday"
          >
            今天
          </button>
          <button
            v-if="!required && modelValue"
            type="button"
            class="rounded-[7px] px-2 py-1 text-[12px] text-faint transition-colors hover:bg-canvas hover:text-ink"
            @click="selectDay('')"
          >
            清除
          </button>
        </div>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>
