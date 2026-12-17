<script setup lang="ts">
import { computed, onMounted, watch } from 'vue'
import { useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useLightbox } from '../composables/useLightbox'
import { useAppStore } from '../stores/app'
import AvatarBadge from '../components/AvatarBadge.vue'
import EmptyState from '../components/EmptyState.vue'
import { formatFullTime, relativeTime } from '../lib/constants'

usePageMeta(
  '消息通知',
  '查看育明电视台成员对你作品的点赞与评论消息，及时回到主题讨论。'
)

const store = useAppStore()
const router = useRouter()
const { openLightbox } = useLightbox()

let autoMarkedOnEnter = false

async function syncAndMarkAllRead() {
  if (!store.currentUser) return
  try {
    const list = await store.fetchNotifications()
    if (!autoMarkedOnEnter && list.some((item) => !item.read)) {
      autoMarkedOnEnter = true
      await store.markAllNotificationsRead()
    }
  } catch {
    // ignore fetch/mark errors on entry
  }
}

onMounted(() => {
  void syncAndMarkAllRead()
})

watch(
  () => store.currentUser?.id,
  (uid) => {
    if (uid) void syncAndMarkAllRead()
  }
)

const notifications = computed(() =>
  [...store.notifications]
    .filter((notification) => notification.recipientId === store.currentUser?.id)
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
)

const display = computed(() =>
  notifications.value.map((notification) => {
    const actor = store.members.find((member) => member.id === notification.actorId)
    const note = store.notes.find((item) => item.id === notification.noteId)
    const activity = store.activities.find((item) => item.id === notification.activityId)
    const isOwnNote = note?.authorId === store.currentUser?.id
    let actionText = '评论了你关注的主题'
    let icon = 'comment'
    let iconClass = 'bg-mist text-pujiang'
    let targetText = notification.noteTitle ?? note?.title ?? '这篇主题已删除'
    const poster = notification.notePoster ?? note?.poster ?? null

    if (notification.type === 'like') {
      actionText = '点赞了你的主题'
      icon = 'heart'
      iconClass = 'bg-blush text-[var(--status-danger-text)]'
    } else if (notification.type === 'comment') {
      actionText = isOwnNote ? '回复了你的主题' : '回复了你关注的主题'
    } else if (notification.type === 'reply') {
      actionText = '回复了你的评论'
      icon = 'reply'
      iconClass = 'bg-butter text-[var(--status-warn-text)]'
    } else if (notification.type === 'activity') {
      actionText = '发布了新活动'
      icon = 'calendar-alt'
      iconClass = 'bg-mist text-pujiang'
      targetText = notification.activityName ?? activity?.name ?? '该活动已删除'
    } else if (notification.type === 'activity-assignment') {
      actionText = '将你加入了拍摄成员'
      icon = 'user-plus'
      iconClass = 'bg-butter text-[var(--status-warn-text)]'
      targetText = notification.activityName ?? activity?.name ?? '该活动已删除'
    } else if (notification.type === 'gear-loan') {
      actionText = '借出了台内器材'
      icon = 'camera'
      iconClass = 'bg-butter text-[var(--status-warn-text)]'
      const gearLabel = notification.gearName ?? '台内器材'
      const duePart = notification.loanDueDate ? `（预计归还 ${notification.loanDueDate}）` : ''
      const purposePart = notification.loanPurpose ? ` · 用途：${notification.loanPurpose}` : ''
      targetText = `${gearLabel}${duePart}${purposePart}`
    }
    return { notification, actor, note, activity, poster, actionText, icon, iconClass, targetText }
  })
)

async function openNotification(item: (typeof display.value)[number]) {
  const { notification } = item
  try {
    if (!notification.read) await store.markNotificationRead(notification.id)
  } catch {
    // Navigation can continue even when the read marker fails.
  }
  if (notification.type === 'gear-loan') {
    await router.push('/gear')
    return
  }
  if (notification.activityId) {
    await router.push(`/activities/${notification.activityId}`)
    return
  }
  if (notification.noteId) {
    const hash = notification.commentId ? `#comment-${notification.commentId}` : ''
    await router.push(`/share/${notification.noteId}${hash}`)
  }
}

async function markAll() {
  try {
    await store.markAllNotificationsRead()
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '标记失败，请稍后再试。')
  }
}
</script>

<template>
  <div v-if="!store.currentUser">
    <section class="page-shell py-16">
      <EmptyState
        icon="bell"
        title="登录后查看消息通知"
        description="其他人点赞、回复你的主题或评论时，提醒会出现在这里。"
        action-label="注册 / 登录"
        action-to="/login?redirect=/notifications"
      />
    </section>
  </div>
  <div v-else>
    <section class="page-shell pt-9 md:pt-12">
      <div class="flex flex-col justify-between gap-5 sm:flex-row sm:items-end">
        <div>
          <p class="section-eyebrow">NOTIFICATIONS</p>
          <h1 class="mt-2 text-[32px] font-semibold tracking-[-0.035em] text-ink sm:text-[38px]">消息通知</h1>
          <p class="mt-3 max-w-2xl text-sm leading-7 text-muted">
            你收到 {{ notifications.length }} 条消息通知{{ store.unreadCount > 0 ? `，其中 ${store.unreadCount} 条未读。` : '，已全部读完。' }}
          </p>
        </div>
        <button
          type="button"
          class="btn-secondary self-start disabled:cursor-not-allowed disabled:opacity-45 sm:self-auto"
          :disabled="notifications.length === 0 || store.unreadCount === 0"
          @click="markAll"
        >
          <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" />
          全部标为已读
        </button>
      </div>
    </section>

    <section class="page-shell mt-8">
      <div v-if="display.length > 0" class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-card">
        <div
          v-for="item in display"
          :key="item.notification.id"
          role="button"
          tabindex="0"
          class="group flex w-full cursor-pointer items-start gap-3.5 border-b border-line/70 px-4 py-4 text-left transition duration-200 last:border-b-0 sm:gap-4 sm:px-6 sm:py-5"
          :class="item.notification.read ? 'bg-surface hover:bg-canvas/60' : 'bg-mist/35 hover:bg-mist/60'"
          @click="openNotification(item)"
          @keydown.enter.prevent="openNotification(item)"
          @keydown.space.prevent="openNotification(item)"
        >
          <span class="relative shrink-0 pt-0.5">
            <AvatarBadge :member="item.actor" :size="40" />
            <span class="absolute -bottom-1 -right-1 inline-flex h-5 w-5 items-center justify-center rounded-full border-2 border-surface" :class="item.iconClass">
              <FontAwesomeIcon :icon="item.icon" class="h-2 w-2" />
            </span>
          </span>

          <div class="min-w-0 flex-1">
            <!-- Row 1: Commenter / actor name + subtle action -->
            <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
              <span class="text-[15px] font-semibold text-apple-link">{{ item.actor?.name ?? '已离台成员' }}</span>
              <span class="text-[12px] text-muted">{{ item.actionText }}</span>
              <span v-if="!item.notification.read" class="h-1.5 w-1.5 shrink-0 rounded-full bg-danger" aria-label="未读" />
            </div>

            <!-- Row 2: Comment text + inline square comment image (Moments style) -->
            <div
              v-if="item.notification.type === 'comment' || item.notification.type === 'reply'"
              class="mt-1.5 flex flex-wrap items-center gap-2"
            >
              <span
                v-if="item.notification.commentContent"
                class="break-words text-[15px] leading-snug text-ink"
              >
                {{ item.notification.commentContent }}
              </span>
              <span
                v-else-if="!item.notification.commentImage"
                class="text-[13px] text-muted"
              >
                {{ item.targetText }}
              </span>
              <button
                v-if="item.notification.commentImage"
                type="button"
                class="h-11 w-11 shrink-0 overflow-hidden rounded-[6px] border border-line/70 bg-canvas cursor-zoom-in transition hover:opacity-90"
                :aria-label="`放大查看 ${item.actor?.name ?? '成员'} 的评论附图`"
                @click.stop="openLightbox(item.notification.commentImage!, 0, `${item.actor?.name ?? '成员'} 的评论附图`)"
              >
                <img :src="item.notification.commentImage" alt="评论附图" class="h-full w-full object-cover" loading="lazy" />
              </button>
            </div>

            <!-- Row 2 fallback for like / activity notifications -->
            <p v-else class="mt-1 line-clamp-2 text-[14px] leading-snug text-ink">
              {{ item.targetText }}
            </p>

            <!-- Row 3: Timestamp + post title hint -->
            <div class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12px] text-faint">
              <time :datetime="item.notification.createdAt" :title="formatFullTime(item.notification.createdAt)">
                {{ formatFullTime(item.notification.createdAt) }} · {{ relativeTime(item.notification.createdAt) }}
              </time>
              <template v-if="item.notification.type === 'comment' || item.notification.type === 'reply'">
                <span aria-hidden="true">·</span>
                <span class="line-clamp-1 max-w-[220px] sm:max-w-[360px]">{{ item.targetText }}</span>
              </template>
            </div>
          </div>

          <!-- Right square target preview (visible on mobile & desktop) -->
          <div v-if="item.poster || item.notification.noteId || item.notification.activityId || item.notification.type === 'gear-loan'" class="flex shrink-0 items-center">
            <img
              v-if="item.poster"
              :src="item.poster"
              :alt="item.targetText"
              class="h-14 w-14 rounded-[8px] border border-line/60 object-cover"
              loading="lazy"
            />
            <span
              v-else-if="item.notification.type === 'gear-loan'"
              class="inline-flex h-14 w-14 items-center justify-center rounded-[8px] bg-butter text-[var(--status-warn-text)]"
            >
              <FontAwesomeIcon icon="camera" class="h-5 w-5" />
            </span>
            <span
              v-else-if="item.notification.activityId"
              class="inline-flex h-14 w-14 items-center justify-center rounded-[8px] bg-mist text-pujiang"
            >
              <FontAwesomeIcon icon="calendar-alt" class="h-5 w-5" />
            </span>
            <span
              v-else
              class="flex h-14 w-14 items-center justify-center overflow-hidden rounded-[8px] border border-line/60 bg-canvas p-1.5 text-[11px] leading-[1.25] text-muted"
            >
              <span class="line-clamp-3 break-all">{{ item.targetText }}</span>
            </span>
          </div>
        </div>
      </div>
      <EmptyState
        v-else
        icon="bell"
        title="还没有互动消息。"
        description="当你的主题收到点赞、回复，或你关注的讨论有新评论，或电视台创建新活动时，提醒会出现在这里。"
        action-label="去交流论坛"
        action-to="/share"
      />
    </section>
  </div>
</template>
