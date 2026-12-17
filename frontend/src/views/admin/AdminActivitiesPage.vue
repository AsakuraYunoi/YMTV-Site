<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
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
const saving = ref(false)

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

function openCreate() {
  editingId.value = null
  pickerTab.value = 'participants'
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
  saving.value = true
  formError.value = ''
  try {
    const crew = {
      photography: form.value.photography,
      videography: form.value.videography,
      drone: form.value.drone
    }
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
    modalOpen.value = false
  } catch (caught) {
    formError.value = caught instanceof Error ? caught.message : '活动保存失败。'
  } finally {
    saving.value = false
  }
}

async function handleDelete(id: string) {
  const activity = store.activities.find((item) => item.id === id)
  if (!activity) return
  if (!window.confirm(`确认删除活动「${activity.name}」吗？删除后不会影响已登记的储存卡。`)) return
  try {
    await store.deleteActivity(id)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '活动删除失败。')
  }
}
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="PRODUCTION MANAGEMENT"
      title="活动管理"
      description="维护拍摄活动的基础信息与拷卡状态。此处的修改会同步显示在前台活动进程页面。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openCreate"><FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />新建活动</button>
      </template>
    </AdminPageHeader>

    <section class="mb-5 grid grid-cols-3 gap-2.5 sm:gap-3">
      <article v-for="status in COPY_STATUS_LIST" :key="status" class="rounded-card border border-line/80 bg-surface p-3.5 shadow-soft sm:p-4">
        <div class="flex items-center justify-between gap-2">
          <span class="truncate text-[11px] font-medium text-faint">{{ COPY_STATUS_META[status].label }}</span>
          <span class="h-2 w-2 shrink-0 rounded-full" :class="COPY_STATUS_META[status].dot" aria-hidden="true" />
        </div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ statusCounts[status] }}</p>
      </article>
    </section>

    <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜索活动名称或地点" aria-label="搜索活动" class="field-input py-2 pl-9 text-xs" />
        </div>
        <select v-model="statusFilter" aria-label="按拷卡状态筛选" class="field-input w-full py-2 text-xs sm:w-auto">
          <option value="all">全部拷卡状态</option>
          <option v-for="status in COPY_STATUS_LIST" :key="status" :value="status">{{ COPY_STATUS_META[status].label }}</option>
        </select>
      </div>

      <template v-if="activities.length > 0">
        <!-- 移动端卡片列表 -->
        <div class="divide-y divide-line/70 md:hidden">
          <div v-for="activity in activities" :key="activity.id" class="space-y-2.5 px-4 py-4">
            <div class="flex items-start justify-between gap-2">
              <p class="min-w-0 flex-1 text-[13px] font-semibold text-ink">{{ activity.name }}</p>
              <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
            </div>
            <p class="text-[11px] text-faint">
              {{ formatDate(activity.date) }} · {{ activity.location || '地点待补充' }} · {{ getActivityParticipantCount(activity) }} 人参与 · {{ activity.storageCardIds.length }} 张卡
            </p>
            <div class="flex items-center justify-end gap-2 pt-0.5">
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-button border border-line bg-surface px-3 text-[11px] text-muted hover:border-pujiang/30 hover:text-pujiang"
                @click="openEdit(activity.id)"
              >
                <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                编辑
              </button>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-button border border-line bg-surface px-3 text-[11px] text-danger hover:bg-blush"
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
          <table class="admin-table min-w-[880px]">
            <thead><tr><th>活动名称</th><th>日期</th><th>地点</th><th>拷卡状态</th><th>关联卡数量</th><th class="text-right">操作</th></tr></thead>
            <tbody>
              <tr v-for="activity in activities" :key="activity.id">
                <td><p class="text-xs font-medium text-ink">{{ activity.name }}</p><p class="mt-0.5 text-[10px] text-faint">{{ getActivityParticipantCount(activity) }} 人参与</p></td>
                <td class="whitespace-nowrap text-[11px] text-muted">{{ formatDate(activity.date) }}</td>
                <td class="whitespace-nowrap text-[11px] text-muted">{{ activity.location || '地点待补充' }}</td>
                <td><CopyStatusBadge :status="activity.copyStatus" compact /></td>
                <td class="text-[11px] text-muted">{{ activity.storageCardIds.length }} 张</td>
                <td>
                  <div class="flex items-center justify-end gap-1">
                    <button type="button" :aria-label="`编辑${activity.name}`" class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-mist hover:text-pujiang" @click="openEdit(activity.id)"><FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" /></button>
                    <button type="button" :aria-label="`删除${activity.name}`" class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-blush hover:text-danger" @click="handleDelete(activity.id)"><FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" /></button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
      <div v-else class="p-4 sm:p-5">
        <AdminEmpty icon="plus" title="没有符合条件的活动" description="可以调整筛选条件，或新建一场拍摄活动。">
          <button type="button" class="btn-primary" @click="openCreate">新建活动</button>
        </AdminEmpty>
      </div>
      <div class="border-t border-line/70 px-4 py-3 text-[11px] text-faint sm:px-5">共 {{ activities.length }} 场活动 · 数据与前台同步</div>
    </section>

    <AppModal :open="modalOpen" :title="editingId ? '编辑活动' : '新建活动'" description="活动日期、地点、拍摄成员与拷卡状态会同步到前台。" width-class="max-w-3xl" @close="modalOpen = false">
      <form class="space-y-4" @submit.prevent="handleSubmit">
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">活动名称</span>
          <input v-model="form.name" type="text" maxlength="40" aria-label="活动名称" placeholder="请输入活动名称" class="field-input" @input="formError = ''" />
        </label>
        <div class="grid gap-4 sm:grid-cols-2">
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">活动日期</span>
            <input v-model="form.date" type="date" aria-label="活动日期" class="field-input" />
          </label>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">拍摄地点</span>
            <input v-model="form.location" type="text" maxlength="30" aria-label="拍摄地点" placeholder="例如：四阶" class="field-input" />
          </label>
        </div>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">拷卡状态</span>
          <select v-model="form.copyStatus" aria-label="拷卡状态" class="field-input">
            <option v-for="status in COPY_STATUS_LIST" :key="status" :value="status">{{ COPY_STATUS_META[status].label }}</option>
          </select>
        </label>
        <div>
          <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
            <span class="text-xs font-medium text-ink">拍摄成员与岗位分工</span>
            <div class="flex flex-wrap items-center gap-1 rounded-button border border-line bg-canvas/60 p-1">
              <button
                v-for="tab in [
                  { id: 'participants', label: `全部参与 (${form.participantIds.length})` },
                  { id: 'photography', label: `摄影 (${form.photography.length})` },
                  { id: 'videography', label: `摄像 (${form.videography.length})` },
                  { id: 'drone', label: `航拍 (${form.drone.length})` }
                ]"
                :key="tab.id"
                type="button"
                class="rounded-[7px] px-2.5 py-1 text-[10px] font-medium"
                :class="pickerTab === tab.id ? 'bg-surface text-pujiang shadow-soft' : 'text-muted hover:text-ink'"
                @click="pickerTab = tab.id as 'participants' | 'photography' | 'videography' | 'drone'"
              >
                {{ tab.label }}
              </button>
            </div>
          </div>
          <MemberPicker v-if="pickerTab === 'participants'" v-model:selectedIds="form.participantIds" :members="store.members" />
          <MemberPicker v-else-if="pickerTab === 'photography'" v-model:selectedIds="form.photography" :members="store.members" />
          <MemberPicker v-else-if="pickerTab === 'videography'" v-model:selectedIds="form.videography" :members="store.members" />
          <MemberPicker v-else v-model:selectedIds="form.drone" :members="store.members" />
          <p class="mt-2 text-[10px] leading-5 text-faint">新加入的成员会收到“被加入拍摄成员”的通知。</p>
        </div>
        <p v-if="formError" class="text-xs text-danger">{{ formError }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
          <button type="submit" class="btn-primary" :disabled="saving">{{ saving ? '保存中…' : editingId ? '保存修改' : '创建活动' }}</button>
        </div>
      </form>
    </AppModal>
  </div>
</template>
