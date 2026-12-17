<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import ActivityCard from '../components/ActivityCard.vue'
import EmptyState from '../components/EmptyState.vue'
import MemberPicker from '../components/MemberPicker.vue'
import WheelColumn from '../components/WheelColumn.vue'

usePageMeta(
  '活动进程',
  '查看育明电视台拍摄活动、人员分工、储存卡关联与拷卡进度，创建新的校园影像记录。'
)

const store = useAppStore()
const router = useRouter()
const today = new Date()
const expanded = ref(false)
const year = ref(today.getFullYear())
const month = ref(today.getMonth() + 1)
const day = ref(today.getDate())
const dateConfirmed = ref(false)
const name = ref('')
const location = ref('')
const selectedMemberIds = ref<string[]>([])
const crewPhotography = ref<string[]>([])
const crewVideography = ref<string[]>([])
const crewDrone = ref<string[]>([])
const activeCrewTab = ref<'participants' | 'photography' | 'videography' | 'drone'>('participants')
const message = ref('')
const error = ref('')
const submitting = ref(false)

const activities = computed(() =>
  [...store.activities].sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
)
const currentYear = today.getFullYear()
const years = Array.from({ length: 21 }, (_, index) => currentYear - 10 + index)
const months = Array.from({ length: 12 }, (_, index) => index + 1)
const dayCount = computed(() => new Date(year.value, month.value, 0).getDate())
const days = computed(() => Array.from({ length: dayCount.value }, (_, index) => index + 1))

function clearError() {
  if (error.value) error.value = ''
}

function invalidateDate() {
  dateConfirmed.value = false
  if (error.value) error.value = ''
}

function updateYear(value: number | string) {
  year.value = Number(value)
  const maxDay = new Date(year.value, month.value, 0).getDate()
  if (day.value > maxDay) day.value = maxDay
  invalidateDate()
}

function updateMonth(value: number | string) {
  month.value = Number(value)
  const maxDay = new Date(year.value, month.value, 0).getDate()
  if (day.value > maxDay) day.value = maxDay
  invalidateDate()
}

function updateDay(value: number | string) {
  day.value = Number(value)
  invalidateDate()
}

async function handleCreate() {
  if (!store.currentUser) {
    await router.push('/login?redirect=/activities')
    return
  }
  if (!name.value.trim()) {
    error.value = '请填写活动名称。'
    return
  }
  if (!location.value.trim()) {
    error.value = '请填写活动地点。'
    return
  }
  if (!dateConfirmed.value) {
    error.value = '请先确定活动日期。'
    return
  }
  error.value = ''
  submitting.value = true
  try {
    const date = `${year.value}-${String(month.value).padStart(2, '0')}-${String(day.value).padStart(2, '0')}`
    await store.createActivity({
      name: name.value,
      date,
      location: location.value,
      participantIds: selectedMemberIds.value,
      crew: {
        photography: crewPhotography.value,
        videography: crewVideography.value,
        drone: crewDrone.value
      }
    })
    name.value = ''
    location.value = ''
    selectedMemberIds.value = []
    crewPhotography.value = []
    crewVideography.value = []
    crewDrone.value = []
    dateConfirmed.value = false
    expanded.value = false
    message.value = '活动已创建并置顶，消息通知已发送给成员。'
    window.scrollTo({ top: 0, behavior: 'smooth' })
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '活动创建失败，请稍后再试。'
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div class="min-h-[75vh] bg-canvas pb-12">
    <section class="bg-surface pb-8 pt-10 sm:pt-14">
      <div class="page-shell flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
        <div>
          <h1 class="text-[34px] font-semibold tracking-[-0.03em] text-ink sm:text-[44px]">活动进程</h1>
          <p class="mt-2 text-[17px] text-faint">集中管理校园拍摄安排、机位分工、储存卡关联与拷卡进度。</p>
        </div>
        <div class="flex shrink-0 items-center gap-4 text-[14px] tabular-nums">
          <span class="text-faint">共 <strong class="font-semibold text-ink">{{ activities.length }}</strong> 场活动</span>
          <span class="h-3.5 w-px bg-line" aria-hidden="true" />
          <span class="text-faint"><strong class="font-semibold text-danger">{{ activities.filter((activity) => activity.copyStatus === 'pending').length }}</strong> 场待拷卡</span>
        </div>
      </div>
    </section>

    <section class="page-shell mt-8">
      <p v-if="message" role="status" class="mb-4 rounded-button border border-pujiang/15 bg-mist px-4 py-3 text-xs text-pujiang">{{ message }}</p>

      <div class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-card">
        <button
          type="button"
          :aria-expanded="expanded"
          class="flex w-full items-center justify-between gap-4 px-6 py-5 text-left transition duration-250 hover:bg-canvas/70"
          @click="expanded = !expanded; message = ''; error = ''"
        >
          <span class="flex items-center gap-4">
            <span class="inline-flex h-10 w-10 items-center justify-center rounded-button bg-mist text-pujiang">
              <FontAwesomeIcon icon="calendar-plus" class="h-4 w-4" />
            </span>
            <span>
              <span class="block text-sm font-semibold text-ink">添加新活动</span>
              <span class="mt-1 block text-[11px] text-muted">选择日期、填写活动信息并添加拍摄成员，创建后自动置顶</span>
            </span>
          </span>
          <FontAwesomeIcon icon="chevron-down" class="h-3.5 w-3.5 text-faint transition duration-250" :class="expanded ? 'rotate-180' : ''" />
        </button>

        <div v-if="expanded" class="border-t border-line/80 px-5 pb-6 pt-6 sm:px-6">
          <div class="grid gap-6 lg:grid-cols-[1fr_0.9fr] lg:gap-8">
            <div>
              <div class="flex items-center justify-between gap-3">
                <span class="text-xs font-medium text-ink">活动日期</span>
                <span class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[9px] font-medium" :class="dateConfirmed ? 'bg-mist text-pujiang' : 'bg-canvas text-faint'">
                  <FontAwesomeIcon v-if="dateConfirmed" icon="check" class="h-2 w-2" />
                  {{ dateConfirmed ? '日期已确定' : '待确定' }}
                </span>
              </div>
              <div class="mt-2.5 grid grid-cols-3 gap-2 rounded-card border border-line/80 bg-canvas/60 px-3 py-4 sm:px-5">
                <WheelColumn label="年" :values="years" :value="year" unit="年" @update:value="updateYear" />
                <WheelColumn label="月" :values="months" :value="month" unit="月" @update:value="updateMonth" />
                <WheelColumn :key="`${year}-${month}`" label="日" :values="days" :value="day" unit="日" @update:value="updateDay" />
              </div>
              <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                <p class="text-[11px] text-faint">{{ year }} 年 {{ month }} 月 {{ day }} 日</p>
                <button type="button" class="btn-secondary px-3.5 py-2 text-[11px]" @click="dateConfirmed = true; error = ''">
                  <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" />
                  确定
                </button>
              </div>
            </div>

            <div class="space-y-4">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">活动名称</span>
                <input id="new-activity-name" v-model="name" type="text" maxlength="40" placeholder="例如：校园合唱比赛" class="field-input" @input="clearError" />
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">活动地点</span>
                <input v-model="location" type="text" maxlength="30" placeholder="例如：四阶报告厅" class="field-input" @input="clearError" />
              </label>
              <p class="text-[10px] leading-5 text-faint">创建后状态默认为“待拷卡”。所有注册成员会收到活动通知，被加入拍摄成员的成员会收到额外通知。</p>
            </div>
          </div>

          <div class="mt-6">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-3">
              <span class="text-xs font-medium text-ink">拍摄人员与岗位分工</span>
              <div class="flex flex-wrap items-center gap-1 rounded-button border border-line bg-canvas/60 p-1">
                <button
                  v-for="tab in [
                    { id: 'participants', label: `全部参与 (${selectedMemberIds.length})` },
                    { id: 'photography', label: `摄影 (${crewPhotography.length})` },
                    { id: 'videography', label: `摄像 (${crewVideography.length})` },
                    { id: 'drone', label: `航拍飞手 (${crewDrone.length})` }
                  ]"
                  :key="tab.id"
                  type="button"
                  class="rounded-[7px] px-2.5 py-1 text-[10px] font-medium"
                  :class="activeCrewTab === tab.id ? 'bg-surface text-pujiang shadow-soft' : 'text-muted hover:text-ink'"
                  @click="activeCrewTab = tab.id as 'participants' | 'photography' | 'videography' | 'drone'"
                >
                  {{ tab.label }}
                </button>
              </div>
            </div>
            <MemberPicker v-if="activeCrewTab === 'participants'" v-model:selectedIds="selectedMemberIds" :members="store.members" />
            <MemberPicker v-else-if="activeCrewTab === 'photography'" v-model:selectedIds="crewPhotography" :members="store.members" />
            <MemberPicker v-else-if="activeCrewTab === 'videography'" v-model:selectedIds="crewVideography" :members="store.members" />
            <MemberPicker v-else v-model:selectedIds="crewDrone" :members="store.members" />
          </div>

          <p v-if="error" class="mt-4 text-xs text-danger">{{ error }}</p>

          <div class="mt-5 flex flex-wrap items-center justify-end gap-3 border-t border-line/80 pt-4">
            <button type="button" class="btn-secondary" @click="expanded = false; error = ''">取消</button>
            <button
              type="button"
              class="btn-primary"
              :disabled="!name.trim() || !location.trim() || !dateConfirmed || submitting"
              @click="handleCreate"
            >
              <FontAwesomeIcon icon="plus" class="h-3 w-3" />
              {{ submitting ? '创建中…' : '创建活动' }}
            </button>
          </div>
        </div>
      </div>
    </section>

    <section class="page-shell mt-6">
      <div v-if="activities.length > 0" class="grid gap-4 md:grid-cols-2">
        <ActivityCard v-for="activity in activities" :key="activity.id" :activity="activity" />
      </div>
      <EmptyState
        v-else
        icon="calendar-alt"
        title="还没有拍摄活动"
        description="创建第一场活动，记录拍摄分工与拷卡进度。"
        action-label="添加活动"
        action-to="/activities"
      />
    </section>
  </div>
</template>
