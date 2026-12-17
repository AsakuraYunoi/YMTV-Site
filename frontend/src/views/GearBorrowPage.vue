<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import AppModal from '../components/AppModal.vue'
import AvatarBadge from '../components/AvatarBadge.vue'
import {
  GEAR_STATUS_META,
  formatDateTime,
  formatShortDate,
  todayISO
} from '../lib/constants'
import type { GearStatus, StationGear } from '../types'

usePageMeta(
  '器材借用',
  '育明电视台 YMTV 公用器材借用与归还登记，透明管理摄像机、稳定器、麦克风与航拍设备。'
)

const store = useAppStore()
const router = useRouter()

const statusFilter = ref<'all' | GearStatus>('all')
const categoryFilter = ref('全部')
const borrowModalOpen = ref(false)
const selectedGear = ref<StationGear | null>(null)
const purpose = ref('')
const activityId = ref('')
const dueDate = ref(todayISO())
const formError = ref('')
const busy = ref(false)

const categories = computed(() =>
  Array.from(new Set(store.stationGear.map((item) => item.category)))
)

const filteredGear = computed(() =>
  store.stationGear.filter((item) => {
    const matchStatus = statusFilter.value === 'all' || item.status === statusFilter.value
    const matchCategory = categoryFilter.value === '全部' || item.category === categoryFilter.value
    return matchStatus && matchCategory
  })
)

const activeLoans = computed(() => store.gearLoans.filter((loan) => loan.status === 'borrowed'))
const recentLoans = computed(() => store.gearLoans.slice(0, 20))

function getMember(id?: string | null) {
  if (!id) return undefined
  return store.members.find((m) => m.id === id)
}

function getGearName(id: string) {
  return store.stationGear.find((g) => g.id === id)?.name ?? '已删除器材'
}

function getActivityName(id?: string | null) {
  if (!id) return ''
  return store.activities.find((a) => a.id === id)?.name ?? ''
}

function openBorrow(gear: StationGear) {
  if (!store.currentUser) {
    void router.push('/login?redirect=/gear')
    return
  }
  selectedGear.value = gear
  purpose.value = ''
  activityId.value = ''
  const nextWeek = new Date(Date.now() + 3 * 86400000)
  dueDate.value = `${nextWeek.getFullYear()}-${String(nextWeek.getMonth() + 1).padStart(2, '0')}-${String(nextWeek.getDate()).padStart(2, '0')}`
  formError.value = ''
  borrowModalOpen.value = true
}

async function submitBorrow() {
  if (!selectedGear.value) return
  if (!purpose.value.trim()) {
    formError.value = '请填写借用用途或拍摄任务说明。'
    return
  }
  if (!dueDate.value) {
    formError.value = '请选择预计归还日期。'
    return
  }
  busy.value = true
  formError.value = ''
  try {
    await store.createGearLoan({
      gearId: selectedGear.value.id,
      activityId: activityId.value || null,
      purpose: purpose.value.trim(),
      dueDate: dueDate.value
    })
    borrowModalOpen.value = false
  } catch (caught) {
    formError.value = caught instanceof Error ? caught.message : '借用登记失败。'
  } finally {
    busy.value = false
  }
}

async function handleReturn(loanId: string, gearName: string) {
  if (!window.confirm(`确认将「${gearName}」标记为已归还入库吗？`)) return
  busy.value = true
  try {
    await store.returnGearLoan(loanId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '归还登记失败。')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="min-h-[75vh] bg-canvas pb-12">
    <section class="bg-surface pb-8 pt-10 sm:pt-14">
      <div class="page-shell">
        <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
          <div>
            <h1 class="text-[34px] font-semibold tracking-[-0.03em] text-ink sm:text-[44px]">台内公用器材</h1>
            <p class="mt-2 text-[17px] text-faint">查看摄像机、稳定器、麦克风与航拍设备在库状态，线上登记借出与归还。</p>
          </div>
          <div class="flex shrink-0 items-center gap-4 text-[14px] tabular-nums">
            <span class="text-faint"><strong class="font-semibold text-[var(--status-ok)]">{{ store.stationGear.filter((g) => g.status === 'available').length }}</strong> 件可借</span>
            <span class="h-3.5 w-px bg-line" aria-hidden="true" />
            <span class="text-faint"><strong class="font-semibold text-ink">{{ activeLoans.length }}</strong> 件借出中</span>
          </div>
        </div>

        <div class="mt-7 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div class="scrollbar-hide flex items-center gap-2 overflow-x-auto">
            <button
              v-for="cat in ['全部', ...categories]"
              :key="cat"
              type="button"
              class="tag-control shrink-0"
              :class="categoryFilter === cat ? 'tag-control-active' : ''"
              @click="categoryFilter = cat"
            >
              {{ cat }}
            </button>
          </div>
          <div class="flex shrink-0 items-center rounded-full bg-canvas p-1">
            <button
              v-for="st in [
                { id: 'all', label: '全部' },
                { id: 'available', label: '可借' },
                { id: 'borrowed', label: '已借出' },
                { id: 'maintenance', label: '维护中' }
              ]"
              :key="st.id"
              type="button"
              class="rounded-full px-3 py-1 text-[12px] font-medium transition-all"
              :class="statusFilter === st.id ? 'bg-surface text-ink shadow-soft' : 'text-faint hover:text-ink'"
              @click="statusFilter = st.id as 'all' | GearStatus"
            >
              {{ st.label }}
            </button>
          </div>
        </div>
      </div>
    </section>

    <section class="page-shell mt-6">
      <div v-if="filteredGear.length > 0" class="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
        <article
          v-for="gear in filteredGear"
          :key="gear.id"
          class="flex flex-col rounded-card border border-line/80 bg-surface p-5 shadow-card"
        >
          <div class="flex items-start justify-between gap-3">
            <div>
              <p class="text-[10px] font-medium tracking-[0.1em] text-faint">
                {{ gear.category }}
                <template v-if="gear.assetCode"> · {{ gear.assetCode }}</template>
              </p>
              <h2 class="mt-1.5 text-base font-semibold text-ink">{{ gear.name }}</h2>
            </div>
            <span
              class="shrink-0 rounded-full border px-2.5 py-1 text-[10px] font-medium"
              :class="GEAR_STATUS_META[gear.status]?.className"
            >
              {{ GEAR_STATUS_META[gear.status]?.label }}
            </span>
          </div>

          <p class="mt-3 text-xs leading-6 text-muted">{{ gear.notes || '无特别说明，请爱护器材并按时归还。' }}</p>

          <div
            v-if="gear.status === 'borrowed' && gear.currentBorrowerId"
            class="mt-4 flex items-center gap-2.5 rounded-bubble bg-canvas px-3 py-2.5 text-xs"
          >
            <AvatarBadge :member="getMember(gear.currentBorrowerId)" :size="24" />
            <div class="min-w-0 flex-1">
              <p class="truncate font-medium text-ink">
                借用人：{{ getMember(gear.currentBorrowerId)?.name ?? '台员' }}
              </p>
            </div>
          </div>

          <div class="mt-auto flex items-center justify-end gap-2 border-t border-line/70 pt-4">
            <button
              v-if="gear.status === 'available'"
              type="button"
              class="btn-primary w-full justify-center"
              @click="openBorrow(gear)"
            >
              <FontAwesomeIcon icon="hand-paper" class="h-3 w-3" />
              登记借用
            </button>
            <button
              v-else-if="
                gear.status === 'borrowed' &&
                gear.activeLoanId &&
                (gear.currentBorrowerId === store.currentUser?.id || store.isAdmin)
              "
              type="button"
              class="btn-secondary w-full justify-center"
              :disabled="busy"
              @click="handleReturn(gear.activeLoanId!, gear.name)"
            >
              <FontAwesomeIcon icon="undo" class="h-3 w-3" />
              标记已归还
            </button>
            <span v-else class="w-full py-2 text-center text-[11px] text-faint">
              {{ gear.status === 'maintenance' ? '器材维护中，暂不可借' : '待借用人归还后可借' }}
            </span>
          </div>
        </article>
      </div>
      <div v-else class="rounded-card border border-dashed border-line bg-surface px-6 py-12 text-center text-sm text-faint">
        当前筛选条件下没有公用器材
      </div>
    </section>

    <section class="page-shell mt-10">
      <div class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-card">
        <div class="border-b border-line/80 px-5 py-4 sm:px-6">
          <p class="section-eyebrow">LOAN LOG</p>
          <h2 class="mt-1 text-lg font-semibold text-ink">近期借还记录</h2>
        </div>
        <div v-if="recentLoans.length > 0" class="overflow-x-auto">
          <table class="admin-table min-w-[760px]">
            <thead>
              <tr>
                <th>器材</th>
                <th>借用人</th>
                <th>用途 / 关联活动</th>
                <th>借出与预计归还</th>
                <th>状态</th>
                <th class="text-right">操作</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="loan in recentLoans" :key="loan.id">
                <td class="text-xs font-medium text-ink">{{ getGearName(loan.gearId) }}</td>
                <td>
                  <RouterLink
                    v-if="getMember(loan.borrowerId)"
                    :to="`/members/${loan.borrowerId}`"
                    class="inline-flex items-center gap-2 text-xs text-muted hover:text-pujiang"
                  >
                    <AvatarBadge :member="getMember(loan.borrowerId)" :size="22" />
                    {{ getMember(loan.borrowerId)?.name }}
                  </RouterLink>
                  <span v-else class="text-xs text-faint">已离台成员</span>
                </td>
                <td>
                  <p class="text-xs text-ink">{{ loan.purpose }}</p>
                  <RouterLink
                    v-if="loan.activityId && getActivityName(loan.activityId)"
                    :to="`/activities/${loan.activityId}`"
                    class="mt-0.5 inline-block text-[10px] text-pujiang hover:underline"
                  >
                    关联活动：{{ getActivityName(loan.activityId) }}
                  </RouterLink>
                </td>
                <td class="whitespace-nowrap text-[11px] text-muted">
                  <p>借：{{ formatDateTime(loan.borrowedAt) }}</p>
                  <p class="mt-0.5 text-[10px] text-faint">预计还：{{ formatShortDate(loan.dueDate) }}</p>
                </td>
                <td>
                  <span
                    class="rounded-full px-2.5 py-1 text-[10px] font-medium"
                    :class="loan.status === 'borrowed' ? 'bg-butter text-[var(--status-warn-text)]' : 'bg-mist text-apple-link'"
                  >
                    {{ loan.status === 'borrowed' ? '借出中' : '已归还' }}
                  </span>
                </td>
                <td class="text-right">
                  <button
                    v-if="loan.status === 'borrowed' && (loan.borrowerId === store.currentUser?.id || store.isAdmin)"
                    type="button"
                    class="btn-secondary px-3 py-1.5 text-[11px]"
                    :disabled="busy"
                    @click="handleReturn(loan.id, getGearName(loan.gearId))"
                  >
                    归还
                  </button>
                  <span v-else-if="loan.returnedAt" class="text-[10px] text-faint">
                    {{ formatDateTime(loan.returnedAt) }}
                  </span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else class="px-6 py-10 text-center text-xs text-faint">还没有借还记录</div>
      </div>
    </section>

    <AppModal
      :open="borrowModalOpen"
      title="登记借用台内器材"
      :description="selectedGear ? `正在借用：${selectedGear.name}` : ''"
      @close="borrowModalOpen = false"
    >
      <form class="space-y-4" @submit.prevent="submitBorrow">
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">借用用途</span>
          <input
            v-model="purpose"
            type="text"
            maxlength="80"
            placeholder="例如：校运动会开幕式机位拍摄"
            class="field-input"
          />
        </label>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">关联拍摄活动（选填）</span>
          <select v-model="activityId" class="field-input">
            <option value="">不关联活动</option>
            <option v-for="act in store.activities" :key="act.id" :value="act.id">
              {{ act.name }}（{{ act.date }}）
            </option>
          </select>
        </label>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">预计归还日期</span>
          <input v-model="dueDate" type="date" class="field-input" />
        </label>
        <p v-if="formError" class="text-xs text-danger">{{ formError }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="borrowModalOpen = false">取消</button>
          <button type="submit" class="btn-primary" :disabled="busy">
            {{ busy ? '提交中…' : '确认借出' }}
          </button>
        </div>
      </form>
    </AppModal>
  </div>
</template>
