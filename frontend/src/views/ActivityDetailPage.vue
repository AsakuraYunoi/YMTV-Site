<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import AvatarBadge from '../components/AvatarBadge.vue'
import CopyStatusBadge from '../components/CopyStatusBadge.vue'
import MemberCopyStatusMenu from '../components/MemberCopyStatusMenu.vue'
import EmptyState from '../components/EmptyState.vue'
import NoteCard from '../components/NoteCard.vue'
import type { CopyStatus, CrewKey, NoteSummary } from '../types'
import {
  COPY_STATUS_LIST,
  COPY_STATUS_META,
  CREW_KEYS,
  CREW_META,
  formatDate,
  formatDateTime,
  getActivityCardLabel,
  getActivityParticipantCount,
  getActivityParticipantIds
} from '../lib/constants'

const store = useAppStore()
const route = useRoute()
const router = useRouter()
const activity = computed(() => store.activities.find((item) => item.id === route.params.activityId))
usePageMeta(
  () => activity.value?.name ?? '活动未找到',
  () =>
    `${activity.value?.name ?? '活动'}的拍摄活动详情，包含拍摄分工、拷卡状态、储存卡与关联作品。`
)

const statusBusy = ref(false)
const signupBusy = ref<CrewKey | ''>('')
const memberStatusBusy = ref('')
const relatedNotes = ref<NoteSummary[]>([])
const loadingNotes = ref(false)

const crewIcons: Record<CrewKey, string> = {
  photography: 'camera',
  videography: 'video',
  drone: 'paper-plane'
}
const progressIndex: Record<CopyStatus, number> = { pending: 0, copying: 1, done: 2 }
const participantIds = computed(() => (activity.value ? getActivityParticipantIds(activity.value) : []))
const participants = computed(() => (activity.value ? getActivityParticipantCount(activity.value) : 0))
const assignedIds = computed(
  () => new Set(activity.value ? CREW_KEYS.flatMap((key) => activity.value?.crew[key] ?? []) : [])
)
const unassignedParticipants = computed(() =>
  participantIds.value
    .filter((memberId) => !assignedIds.value.has(memberId))
    .map((memberId) => store.members.find((member) => member.id === memberId))
    .filter((member): member is NonNullable<typeof member> => Boolean(member))
)
const cardLabel = computed(() =>
  activity.value
    ? getActivityCardLabel(activity.value.historyCardCount, activity.value.storageCardIds.length)
    : 'n'
)
const linkedCards = computed(() => {
  if (!activity.value) return []
  return activity.value.storageCardIds
    .map((cardId) => store.storageCards.find((card) => card.id === cardId))
    .filter((card): card is NonNullable<typeof card> => Boolean(card))
})
const statusMeta = computed(() =>
  activity.value ? COPY_STATUS_META[activity.value.copyStatus] : COPY_STATUS_META.pending
)
const roleMemberCount = computed(() => {
  const value = activity.value
  if (!value) return 0
  return CREW_KEYS.reduce((total, key) => total + value.crew[key].length, 0)
})
const canUpdateCopyStatus = computed(() => {
  if (!activity.value || !store.currentUser) return false
  if (store.hasPermission('activity.manage_all')) return true
  if (!store.hasPermission('activity.copy_own')) return false
  const uid = store.currentUser.id
  return (
    activity.value.createdBy === uid ||
    participantIds.value.includes(uid)
  )
})
const statusUpdaterName = computed(() => {
  if (!activity.value?.copyStatusUpdatedBy) return ''
  return store.members.find((m) => m.id === activity.value?.copyStatusUpdatedBy)?.name ?? ''
})

function isSignedUp(role: CrewKey) {
  if (!activity.value || !store.currentUser) return false
  return activity.value.crew[role].includes(store.currentUser.id)
}

async function handleSignup(role: CrewKey) {
  if (!activity.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/activities/${activity.value.id}`)
    return
  }
  signupBusy.value = role
  try {
    await store.toggleActivitySignup(activity.value.id, role)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '操作失败。')
  } finally {
    signupBusy.value = ''
  }
}

function getMemberCopyStatus(memberId: string, role?: CrewKey): CopyStatus {
  const status = role
    ? activity.value?.crewCopyStatuses?.[`${role}:${memberId}`] ?? activity.value?.memberCopyStatuses?.[memberId]
    : activity.value?.memberCopyStatuses?.[memberId]
  if (status === 'copying' || status === 'done' || status === 'pending') return status
  return 'pending'
}

function canEditMemberCopyStatus(memberId: string) {
  return Boolean(store.currentUser && store.currentUser.id === memberId)
}

async function handleSelectMemberCopyStatus(memberId: string, next: CopyStatus, role?: CrewKey) {
  const busyKey = `${role ?? 'member'}:${memberId}`
  if (!activity.value || memberStatusBusy.value === busyKey) return
  if (!canEditMemberCopyStatus(memberId)) return
  if (getMemberCopyStatus(memberId, role) === next) return
  memberStatusBusy.value = busyKey
  try {
    await store.updateActivityMemberCopyStatus(activity.value.id, memberId, next, role)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '拷卡状态更新失败。')
  } finally {
    memberStatusBusy.value = ''
  }
}

async function handleCopyStatus(status: CopyStatus) {
  if (!activity.value) return
  if (!store.currentUser) {
    await router.push(`/login?redirect=/activities/${activity.value.id}`)
    return
  }
  if (!canUpdateCopyStatus.value) {
    window.alert('仅活动参与成员、创建者或管理员可更新拷卡状态；可先在左侧认领机位参与该活动。')
    return
  }
  statusBusy.value = true
  try {
    await store.updateActivity(activity.value.id, { copyStatus: status })
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '状态更新失败。')
  } finally {
    statusBusy.value = false
  }
}

async function loadRelatedNotes() {
  const id = String(route.params.activityId ?? '')
  if (!id || !store.currentUser) {
    relatedNotes.value = []
    return
  }
  loadingNotes.value = true
  try {
    const res = await store.fetchNotes({ activityId: id, pageSize: 12 })
    relatedNotes.value = res.items
  } catch {
    relatedNotes.value = []
  } finally {
    loadingNotes.value = false
  }
}

watch(() => route.params.activityId, () => void loadRelatedNotes(), { immediate: true })
</script>

<template>
  <div v-if="!activity">
    <section class="page-shell py-16">
      <EmptyState
        icon="calendar-alt"
        title="没有找到这场活动"
        description="它可能已经被删除，或者链接地址不完整。"
        action-label="返回活动进程"
        action-to="/activities"
      />
    </section>
  </div>
  <div v-else>
    <section class="page-shell pt-8 md:pt-10">
      <RouterLink to="/activities" class="inline-flex items-center gap-2 text-xs font-medium text-muted hover:text-pujiang">
        <FontAwesomeIcon icon="arrow-left" class="h-2.5 w-2.5" />
        返回活动进程
      </RouterLink>

      <div class="relative mt-6 overflow-hidden rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-8">
        <div class="pointer-events-none absolute inset-y-0 right-0 w-1/3 bg-[radial-gradient(circle_at_80%_25%,rgba(62,123,192,0.12),transparent_65%)]" aria-hidden="true" />
        <div class="relative flex flex-col justify-between gap-4 sm:flex-row sm:items-start">
          <div>
            <div class="flex flex-wrap items-center gap-2.5">
              <CopyStatusBadge :status="activity.copyStatus" />
              <span class="text-[10px] font-medium tracking-[0.16em] text-faint">SHOOTING LOG</span>
            </div>
            <h1 class="mt-4 max-w-3xl text-[30px] font-semibold leading-[1.35] tracking-[-0.03em] text-ink sm:text-[38px]">{{ activity.name }}</h1>
            <div class="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 text-sm text-muted">
              <span class="inline-flex items-center gap-2"><FontAwesomeIcon icon="calendar-alt" class="h-3 w-3 text-faint" />{{ formatDate(activity.date) }}</span>
              <span class="inline-flex items-center gap-2"><FontAwesomeIcon icon="map-marker-alt" class="h-3 w-3 text-faint" />{{ activity.location || '地点待补充' }}</span>
            </div>
            <div class="mt-6 flex flex-wrap gap-2">
              <span class="inline-flex items-center gap-2 rounded-full bg-mist px-3.5 py-1.5 text-[11px] text-muted"><FontAwesomeIcon icon="user-friends" class="h-2.5 w-2.5 text-pujiang" />{{ participants }} 人参与</span>
              <span class="inline-flex items-center gap-2 rounded-full bg-mist px-3.5 py-1.5 text-[11px] text-muted"><FontAwesomeIcon icon="sd-card" class="h-2.5 w-2.5 text-pujiang" />{{ cardLabel }} 张卡</span>
              <span class="inline-flex items-center gap-2 rounded-full bg-mist px-3.5 py-1.5 text-[11px] text-muted"><FontAwesomeIcon icon="comments" class="h-2.5 w-2.5 text-pujiang" />{{ relatedNotes.length }} 篇关联主题</span>
            </div>
          </div>
          <RouterLink :to="`/share/new?activityId=${activity.id}`" class="btn-primary shrink-0 self-start">
            <FontAwesomeIcon icon="pen-nib" class="h-3 w-3" />
            为此活动发帖 / 交片
          </RouterLink>
        </div>
      </div>

      <div class="mt-6 grid items-start gap-6 lg:grid-cols-[minmax(0,1.35fr)_minmax(300px,0.8fr)]">
        <div class="space-y-6">
          <section class="rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-7">
            <div class="flex flex-wrap items-end justify-between gap-3 border-b border-line/80 pb-5">
              <div>
                <p class="section-eyebrow">CREW ON SET</p>
                <h2 class="mt-1.5 text-xl font-semibold tracking-[-0.02em] text-ink">拍摄人员分工与机位认领</h2>
              </div>
              <p class="text-[11px] text-faint">{{ roleMemberCount }} 个岗位人次 · 点击右侧按钮可自主认领机位</p>
            </div>

            <div class="mt-6 space-y-4">
              <div v-for="key in CREW_KEYS" :key="key" class="rounded-bubble border border-line/80 bg-canvas/45 p-4 sm:p-5">
                <div class="flex flex-wrap items-center justify-between gap-3">
                  <div class="flex items-center gap-3">
                    <span class="inline-flex h-9 w-9 items-center justify-center rounded-button bg-surface text-pujiang shadow-soft">
                      <FontAwesomeIcon :icon="crewIcons[key]" class="h-3.5 w-3.5" />
                    </span>
                    <div>
                      <h3 class="text-sm font-semibold text-ink">{{ CREW_META[key].label }}</h3>
                      <p class="mt-0.5 text-[9px] tracking-[0.14em] text-faint">{{ CREW_META[key].short }} · {{ activity.crew[key].length }} 人</p>
                    </div>
                  </div>
                  <button
                    type="button"
                    class="rounded-button border px-3 py-1.5 text-[11px] font-medium transition duration-250"
                    :class="isSignedUp(key) ? 'border-pujiang bg-pujiang text-white' : 'border-line bg-surface text-muted hover:border-pujiang/35 hover:text-pujiang'"
                    :disabled="signupBusy === key"
                    @click="handleSignup(key)"
                  >
                    {{ isSignedUp(key) ? '已认领 · 取消' : `认领${CREW_META[key].label}机位` }}
                  </button>
                </div>
                <div v-if="activity.crew[key].length > 0" class="mt-4 flex flex-wrap gap-2">
                  <div
                    v-for="memberId in activity.crew[key]"
                    :key="memberId"
                    class="inline-flex items-center gap-2 rounded-full border border-line bg-surface py-1 pl-1.5 pr-1.5 text-[12px] text-muted sm:gap-1.5 sm:py-1 sm:pl-1 sm:text-[11px]"
                  >
                    <RouterLink
                      :to="`/members/${memberId}`"
                      class="inline-flex items-center gap-2 pr-1 text-ink transition-colors hover:text-pujiang"
                    >
                      <AvatarBadge :member="store.members.find((item) => item.id === memberId)" :size="22" />
                      {{ store.members.find((item) => item.id === memberId)?.name ?? '已离台成员' }}
                    </RouterLink>
                    <MemberCopyStatusMenu
                      :status="getMemberCopyStatus(memberId, key)"
                      :editable="canEditMemberCopyStatus(memberId)"
                      :disabled="memberStatusBusy === `${key}:${memberId}`"
                      size="sm"
                      @select="(next) => handleSelectMemberCopyStatus(memberId, next, key)"
                    />
                  </div>
                </div>
                <p v-else class="mt-3 text-[11px] text-faint">该机位暂未安排人员</p>
              </div>
            </div>

            <div v-if="unassignedParticipants.length > 0" class="mt-5 rounded-bubble border border-line/80 bg-surface p-4 sm:p-5">
              <div class="flex items-center justify-between gap-3">
                <div>
                  <h3 class="text-sm font-semibold text-ink">其他参与成员</h3>
                  <p class="mt-0.5 text-[10px] text-faint">暂未分配具体拍摄机位</p>
                </div>
                <span class="rounded-full bg-mist px-2.5 py-1 text-[10px] font-medium text-muted">{{ unassignedParticipants.length }} 人</span>
              </div>
              <div class="mt-4 flex flex-wrap gap-2">
                <div
                  v-for="member in unassignedParticipants"
                  :key="member.id"
                  class="inline-flex items-center gap-2 rounded-full border border-line bg-canvas/50 py-1 pl-1.5 pr-1.5 text-[12px] text-muted sm:gap-1.5 sm:py-1 sm:pl-1 sm:text-[11px]"
                >
                  <RouterLink
                    :to="`/members/${member.id}`"
                    class="inline-flex items-center gap-2 pr-1 text-ink transition-colors hover:text-pujiang"
                  >
                    <AvatarBadge :member="member" :size="22" />
                    {{ member.name }}
                  </RouterLink>
                  <MemberCopyStatusMenu
                    :status="getMemberCopyStatus(member.id)"
                    :editable="canEditMemberCopyStatus(member.id)"
                    :disabled="memberStatusBusy === `member:${member.id}`"
                    size="sm"
                    @select="(next) => handleSelectMemberCopyStatus(member.id, next)"
                  />
                </div>
              </div>
            </div>
          </section>

          <!-- 关联论坛帖子与成片 -->
          <section class="rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-7">
            <div class="flex flex-wrap items-end justify-between gap-3 border-b border-line/80 pb-5">
              <div>
                <p class="section-eyebrow">RELATED TOPICS &amp; WORKS</p>
                <h2 class="mt-1.5 text-xl font-semibold tracking-[-0.02em] text-ink">关联讨论与成片</h2>
              </div>
              <RouterLink :to="`/share/new?activityId=${activity.id}`" class="text-xs font-medium text-pujiang hover:underline">
                发布关联主题 →
              </RouterLink>
            </div>
            <div v-if="!store.currentUser" class="mt-5 rounded-bubble border border-dashed border-line bg-canvas/60 px-5 py-8 text-center">
              <p class="text-xs text-muted">登录后可查看本活动关联的论坛主题与成片</p>
              <RouterLink :to="`/login?redirect=${encodeURIComponent(route.fullPath)}`" class="btn-primary mt-3">前往登录</RouterLink>
            </div>
            <div v-else-if="loadingNotes" class="py-8 text-center text-xs text-faint">正在加载关联主题…</div>
            <div v-else-if="relatedNotes.length > 0" class="mt-5 grid gap-4 sm:grid-cols-2">
              <NoteCard
                v-for="note in relatedNotes"
                :key="note.id"
                :note="note"
                :author="store.members.find((m) => m.id === note.authorId)"
              />
            </div>
            <div v-else class="mt-5 rounded-bubble border border-dashed border-line bg-canvas/60 px-5 py-8 text-center">
              <p class="text-xs text-muted">还没有关联到本活动的筹备帖、返图或成片</p>
              <RouterLink :to="`/share/new?activityId=${activity.id}`" class="btn-secondary mt-3">去发布第一篇关联主题</RouterLink>
            </div>
          </section>
        </div>

        <aside class="space-y-6">
          <section class="rounded-card border border-line/80 bg-surface p-6 shadow-card">
            <p class="section-eyebrow">CARD STATUS</p>
            <h2 class="mt-1.5 text-xl font-semibold tracking-[-0.02em] text-ink">拷卡状态</h2>
            <div class="mt-6 rounded-bubble bg-canvas/70 px-4 py-4">
              <div class="flex items-center justify-between"><span class="text-xs text-muted">当前进度</span><span class="text-xs font-semibold text-pujiang">{{ statusMeta.label }}</span></div>
              <div class="mt-3 flex items-center gap-1.5">
                <span
                  v-for="(status, index) in COPY_STATUS_LIST"
                  :key="status"
                  class="h-1.5 flex-1 rounded-full"
                  :class="index <= progressIndex[activity.copyStatus] ? (status === 'pending' ? 'bg-[#C55F58]' : status === 'copying' ? 'bg-[#B79A32]' : 'bg-pujiang') : 'bg-line'"
                />
              </div>
              <div class="mt-2 flex justify-between text-[9px] tracking-[0.04em] text-faint"><span>待拷卡</span><span>拷卡中</span><span>拷卡完成</span></div>
            </div>
            <div class="mt-5 grid gap-2">
              <button
                v-for="status in COPY_STATUS_LIST"
                :key="status"
                type="button"
                :aria-pressed="activity.copyStatus === status"
                :disabled="statusBusy || (store.currentUser ? !canUpdateCopyStatus : false)"
                class="inline-flex items-center justify-between gap-3 rounded-button border px-4 py-3 text-xs font-medium transition duration-250 disabled:cursor-not-allowed disabled:opacity-55"
                :class="
                  activity.copyStatus === status
                    ? status === 'pending'
                      ? 'border-danger/35 bg-blush text-[var(--status-danger-text)]'
                      : status === 'copying'
                        ? 'border-amber-400/50 bg-butter text-[var(--status-warn-text)]'
                        : 'border-pujiang bg-pujiang text-white'
                    : 'border-line bg-surface text-muted hover:border-pujiang/30 hover:text-pujiang'
                "
                @click="handleCopyStatus(status)"
              >
                <span class="inline-flex items-center gap-2">
                  <FontAwesomeIcon v-if="activity.copyStatus === status" icon="check" class="h-2.5 w-2.5" />
                  <span v-else class="h-1.5 w-1.5 rounded-full" :class="COPY_STATUS_META[status].dot" />
                  {{ COPY_STATUS_META[status].label }}
                </span>
                <span v-if="activity.copyStatus === status" class="text-[10px] opacity-75">当前状态</span>
              </button>
            </div>
            <p v-if="statusUpdaterName && activity.copyStatusUpdatedAt" class="mt-4 text-[10px] leading-5 text-muted">
              最近更新：{{ statusUpdaterName }} · {{ formatDateTime(activity.copyStatusUpdatedAt) }}
            </p>
            <p class="mt-2 text-[10px] leading-5 text-faint">
              {{ canUpdateCopyStatus ? '更新状态后，活动列表与操作记录会即时同步。' : '仅本活动参与成员或管理员可修改拷卡状态。' }}
            </p>
          </section>

          <section class="rounded-card border border-line/80 bg-surface p-6 shadow-card">
            <div class="flex items-end justify-between gap-3">
              <div>
                <p class="section-eyebrow">MEMORY CARDS</p>
                <h2 class="mt-1.5 text-xl font-semibold tracking-[-0.02em] text-ink">使用的储存卡</h2>
              </div>
              <span class="inline-flex items-center gap-1.5 text-[10px] text-faint"><FontAwesomeIcon icon="database" class="h-2.5 w-2.5" />{{ linkedCards.length }} 张</span>
            </div>
            <div v-if="linkedCards.length > 0" class="mt-5 space-y-3">
              <article v-for="card in linkedCards" :key="card.id" class="overflow-hidden rounded-bubble border border-line/80">
                <img v-if="card.frontImage" :src="card.frontImage" :alt="`${card.label}储存卡正面照片`" class="aspect-[1.9] w-full object-cover" />
                <div v-else class="flex aspect-[1.9] items-center justify-center bg-[#0D233D] text-white/50"><FontAwesomeIcon icon="sd-card" class="h-7 w-7" /></div>
                <div class="flex items-center justify-between gap-3 px-4 py-3">
                  <div class="min-w-0">
                    <p class="truncate text-xs font-medium text-ink">{{ card.label }}</p>
                    <p class="mt-0.5 text-[10px] text-faint">{{ card.type }} · {{ card.capacity }} · {{ store.members.find((member) => member.id === card.ownerId)?.name ?? '未关联持有人' }}</p>
                  </div>
                  <span class="shrink-0 rounded-label bg-mist px-2 py-1 text-[10px] font-medium text-pujiang">{{ card.type }}</span>
                </div>
              </article>
            </div>
            <div v-else class="mt-5 rounded-bubble border border-dashed border-line bg-canvas/60 px-5 py-9 text-center">
              <span class="mx-auto flex h-10 w-10 items-center justify-center rounded-full bg-surface text-faint shadow-soft"><FontAwesomeIcon icon="sd-card" class="h-3.5 w-3.5" /></span>
              <p class="mt-3 text-xs leading-6 text-faint">该活动暂未关联储存卡。</p>
            </div>
          </section>
        </aside>
      </div>
    </section>
  </div>
</template>
