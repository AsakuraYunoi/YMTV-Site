<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import { useActionFeedback } from '../../composables/useActionFeedback'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSelect from '../../components/admin/AdminSelect.vue'
import AdminDatePicker from '../../components/admin/AdminDatePicker.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import AdminActionButton, { type ActionButtonState } from '../../components/admin/AdminActionButton.vue'
import AdminEmpty from '../../components/admin/AdminEmpty.vue'
import AppModal from '../../components/AppModal.vue'
import CopyStatusBadge from '../../components/CopyStatusBadge.vue'
import MemberPicker from '../../components/MemberPicker.vue'
import type { CopyStatus } from '../../types'
import {
  COPY_STATUS_LIST,
  COPY_STATUS_META,
  formatDate,
  getActivityParticipantCount,
  todayISO
} from '../../lib/constants'

usePageMeta(
  '活动管理',
  '育明电视台 YMTV 活动管理，与前台共用活动数据，维护活动信息、地点与拷卡状态。'
)

const store = useAppStore()
const toast = useToast()
const feedback = useActionFeedback()
const search = ref('')
const statusFilter = ref<'all' | CopyStatus>('all')
const modalOpen = ref(false)
const editingId = ref<string | null>(null)
const form = ref({
  name: '',
  date: todayISO(),
  location: '',
  copyStatus: 'pending' as CopyStatus,
  participantIds: [] as string[],
  photography: [] as string[],
  videography: [] as string[],
  drone: [] as string[]
})
const pickerTab = ref<'participants' | 'photography' | 'videography' | 'drone'>('participants')
const formError = ref('')
const saveState = ref<ActionButtonState>('idle')

const activities = computed(() =>
  store.activities
    .filter((activity) => {
      const keyword = search.value.trim().toLowerCase()
      const matchesSearch =
        !keyword ||
        activity.name.toLowerCase().includes(keyword) ||
        activity.location.toLowerCase().includes(keyword)
      const matchesStatus =
        statusFilter.value === 'all' || activity.copyStatus === statusFilter.value
      return matchesSearch && matchesStatus
    })
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
)

const statusCounts = computed(() => {
  const counts: Record<CopyStatus, number> = { pending: 0, copying: 0, done: 0 }
  store.activities.forEach((activity) => {
    counts[activity.copyStatus] += 1
  })
  return counts
})

const filterTabs = computed(() => [
  { id: 'all' as const, label: '全部', count: store.activities.length },
  ...COPY_STATUS_LIST.map((status) => ({
    id: status,
    label: COPY_STATUS_META[status].label,
    count: statusCounts.value[status]
  }))
])

const pickerTabs = computed(() => [
  { id: 'participants' as const, label: '全部参与', count: form.value.participantIds.length },
  { id: 'photography' as const, label: '摄影', count: form.value.photography.length },
  { id: 'videography' as const, label: '摄像', count: form.value.videography.length },
  { id: 'drone' as const, label: '航拍', count: form.value.drone.length }
])

function openCreate() {
  editingId.value = null
  pickerTab.value = 'participants'
  saveState.value = 'idle'
  form.value = {
    name: '',
    date: todayISO(),
    location: '',
    copyStatus: 'pending',
    participantIds: [],
    photography: [],
    videography: [],
    drone: []
  }
  formError.value = ''
  modalOpen.value = true
}

function openEdit(id: string) {
  const activity = store.activities.find((item) => item.id === id)
  if (!activity) return
  editingId.value = activity.id
  pickerTab.value = 'participants'
  saveState.value = 'idle'
  form.value = {
    name: activity.name,
    date: activity.date,
    location: activity.location,
    copyStatus: activity.copyStatus,
    participantIds: [...(activity.participantIds ?? [])],
    photography: [...(activity.crew.photography ?? [])],
    videography: [...(activity.crew.videography ?? [])],
    drone: [...(activity.crew.drone ?? [])]
  }
  formError.value = ''
  modalOpen.value = true
}

async function handleSubmit() {
  if (!form.value.name.trim()) {
    formError.value = '请填写活动名称。'
    return
  }
  if (!form.value.date) {
    formError.value = '请选择活动日期。'
    return
  }
  formError.value = ''
  const crew = {
    photography: form.value.photography,
    videography: form.value.videography,
    drone: form.value.drone
  }
  const res = await feedback.run(saveState, async () => {
    if (editingId.value) {
      await store.updateActivity(editingId.value, {
        name: form.value.name.trim(),
        date: form.value.date,
        location: form.value.location.trim(),
        copyStatus: form.value.copyStatus,
        participantIds: form.value.participantIds,
        crew
      })
    } else {
      await store.createActivity({
        name: form.value.name.trim(),
        date: form.value.date,
        location: form.value.location.trim(),
        participantIds: form.value.participantIds,
        crew,
        copyStatus: form.value.copyStatus
      })
    }
  }, { minLoadingMs: 420, holdMs: 900 })

  if (res.ok) {
    toast.success(editingId.value ? '活动修改已保存' : '新活动已创建')
    await feedback.sleep(520)
    modalOpen.value = false
  } else {
    formError.value = res.error instanceof Error ? res.error.message : '活动保存失败。'
  }
}

async function handleDelete(id: string) {
  const activity = store.activities.find((item) => item.id === id)
  if (!activity) return
  if (!window.confirm(`确认删除活动「${activity.name}」吗？删除后不会影响已登记的储存卡。`)) return
  try {
    await store.deleteActivity(id)
    toast.success('活动已删除')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '活动删除失败。')
  }
}
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="PRODUCTION MANAGEMENT"
      title="活动管理"
      description="维护拍摄活动的基础信息与拷卡状态。此处的修改会同步显示在前台活动进程页面。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openCreate">
          <FontAwesomeIcon icon="plus" class="h-3 w-3" />
          新建活动
        </button>
      </template>
    </AdminPageHeader>

    <section class="admin-card grid grid-cols-3 divide-x divide-line overflow-hidden">
      <div v-for="status in COPY_STATUS_LIST" :key="status" class="p-4 sm:p-5">
        <div class="flex items-center justify-between gap-2">
          <span class="truncate text-[12px] text-faint">{{ COPY_STATUS_META[status].label }}</span>
          <span class="h-2 w-2 shrink-0 rounded-full" :class="COPY_STATUS_META[status].dot" aria-hidden="true" />
        </div>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ statusCounts[status] }}
        </p>
      </div>
    </section>

    <section class="admin-card overflow-hidden">
      <div class="flex flex-col gap-3 border-b border-line px-4 py-4 lg:flex-row lg:items-center lg:justify-between sm:px-5">
        <AdminSegmentedTabs v-model="statusFilter" :items="filterTabs" size="sm" />
        <div class="relative min-w-0 lg:w-64">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜索活动名称或地点" aria-label="搜索活动" class="field-input pl-9" />
        </div>
      </div>

      <template v-if="activities.length > 0">
        <!-- 移动端卡片列表 -->
        <div class="divide-y divide-line md:hidden">
          <div v-for="activity in activities" :key="activity.id" class="space-y-2.5 px-4 py-4">
            <div class="flex items-start justify-between gap-2">
              <p class="min-w-0 flex-1 text-[13px] font-medium text-ink">{{ activity.name }}</p>
              <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
            </div>
            <p class="text-[12px] text-faint">
              {{ formatDate(activity.date) }} · {{ activity.location || '地点待补充' }} · {{ getActivityParticipantCount(activity) }} 人参与 · {{ activity.storageCardIds.length }} 张卡
            </p>
            <div class="flex items-center justify-end gap-2 pt-0.5">
              <button
                type="button"
                class="btn-secondary !min-h-[32px] !px-3 !text-[12px]"
                @click="openEdit(activity.id)"
              >
                <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                编辑
              </button>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-[10px] border border-line bg-surface px-3 text-[12px] text-danger transition-colors hover:bg-rose-500/10"
                @click="handleDelete(activity.id)"
              >
                <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                删除
              </button>
            </div>
          </div>
        </div>

        <!-- 桌面端表格 -->
        <div class="hidden overflow-x-auto md:block">
          <table class="admin-table min-w-[820px]">
            <thead><tr><th>活动名称</th><th>日期</th><th>地点</th><th>拷卡状态</th><th>关联卡数量</th><th class="text-right">操作</th></tr></thead>
            <tbody>
              <tr v-for="activity in activities" :key="activity.id">
                <td>
                  <p class="text-[13px] font-medium text-ink">{{ activity.name }}</p>
                  <p class="mt-0.5 text-[11px] text-faint">{{ getActivityParticipantCount(activity) }} 人参与</p>
                </td>
                <td class="whitespace-nowrap font-mono text-[12px] text-faint">{{ formatDate(activity.date) }}</td>
                <td class="whitespace-nowrap text-[12px] text-muted">{{ activity.location || '地点待补充' }}</td>
                <td><CopyStatusBadge :status="activity.copyStatus" compact /></td>
                <td class="font-mono text-[12px] tabular-nums text-muted">{{ activity.storageCardIds.length }} 张</td>
                <td>
                  <div class="flex items-center justify-end gap-1">
                    <button
                      type="button"
                      :aria-label="`编辑${activity.name}`"
                      class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-canvas hover:text-ink"
                      @click="openEdit(activity.id)"
                    >
                      <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                    </button>
                    <button
                      type="button"
                      :aria-label="`删除${activity.name}`"
                      class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                      @click="handleDelete(activity.id)"
                    >
                      <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                    </button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
      <div v-else class="p-5">
        <AdminEmpty icon="plus" title="没有符合条件的活动" description="可以调整筛选条件，或新建一场拍摄活动。">
          <button type="button" class="btn-primary" @click="openCreate">新建活动</button>
        </AdminEmpty>
      </div>
      <div class="border-t border-line px-5 py-3 text-[12px] text-faint">共 {{ activities.length }} 场活动 · 数据与前台同步</div>
    </section>

    <AppModal
      :open="modalOpen"
      :title="editingId ? '编辑活动' : '新建活动'"
      description="活动日期、地点、拍摄成员与拷卡状态会同步到前台。"
      width-class="max-w-3xl"
      @close="modalOpen = false"
    >
      <form class="space-y-4" @submit.prevent="handleSubmit">
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">活动名称</span>
          <input v-model="form.name" type="text" maxlength="40" aria-label="活动名称" placeholder="请输入活动名称" class="field-input" @input="formError = ''" />
        </label>
        <div class="grid gap-4 sm:grid-cols-2">
          <div class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">活动日期</span>
            <AdminDatePicker v-model="form.date" placeholder="选择活动日期" required />
          </div>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">拍摄地点</span>
            <input v-model="form.location" type="text" maxlength="30" aria-label="拍摄地点" placeholder="例如：四阶" class="field-input" />
          </label>
        </div>
        <div class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">拷卡状态</span>
          <AdminSelect
            v-model="form.copyStatus"
            aria-label="拷卡状态"
            :options="COPY_STATUS_LIST.map((status) => ({ value: status, label: COPY_STATUS_META[status].label }))"
          />
        </div>
        <div class="space-y-2.5">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <span class="text-[12px] font-medium text-muted">拍摄成员与岗位分工</span>
            <AdminSegmentedTabs v-model="pickerTab" :items="pickerTabs" size="sm" />
          </div>
          <MemberPicker v-if="pickerTab === 'participants'" v-model:selectedIds="form.participantIds" :members="store.members" />
          <MemberPicker v-else-if="pickerTab === 'photography'" v-model:selectedIds="form.photography" :members="store.members" />
          <MemberPicker v-else-if="pickerTab === 'videography'" v-model:selectedIds="form.videography" :members="store.members" />
          <MemberPicker v-else v-model:selectedIds="form.drone" :members="store.members" />
          <p class="text-[11px] text-faint">新加入的成员会收到“被加入拍摄成员”的通知。</p>
        </div>
        <p v-if="formError" class="text-[12px] text-danger">{{ formError }}</p>
        <div class="flex justify-end gap-2.5 border-t border-line pt-4">
          <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
          <AdminActionButton
            type="submit"
            :state="saveState"
            :label="editingId ? '保存修改' : '创建活动'"
            loading-label="保存中…"
            :success-label="editingId ? '已保存' : '已创建'"
            error-label="保存失败"
          />
        </div>
      </form>
    </AppModal>
  </div>
</template>
