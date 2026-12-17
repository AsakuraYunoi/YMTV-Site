<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import type { Member, NoteSummary } from '../types'
import { formatFullTime } from '../lib/constants'
import { useAppStore } from '../stores/app'
import { useToast } from '../composables/useToast'
import AvatarBadge from './AvatarBadge.vue'
import LivePhotoViewer from './LivePhotoViewer.vue'

const props = defineProps<{
  note: NoteSummary
  author?: Member
}>()

const store = useAppStore()
const router = useRouter()
const toast = useToast()

const liked = ref(props.note.likedByCurrentUser)
const likeCount = ref(props.note.likeCount)
const likeAnimating = ref(false)
const liking = ref(false)

watch(
  () => [props.note.id, props.note.likedByCurrentUser, props.note.likeCount] as const,
  ([, nextLiked, nextCount]) => {
    if (!liking.value) {
      liked.value = nextLiked
      likeCount.value = nextCount
    }
  }
)

let likeAnimTimer: number | undefined

async function handleQuickLike(event?: Event) {
  if (event?.currentTarget instanceof HTMLElement) {
    event.currentTarget.blur()
  }
  if (!store.currentUser) {
    await router.push(`/login?redirect=/share/${props.note.id}`)
    return
  }
  if (liking.value) return
  liking.value = true

  const prevLiked = liked.value
  const prevCount = likeCount.value
  const nextLiked = !prevLiked
  liked.value = nextLiked
  likeCount.value = Math.max(0, prevCount + (nextLiked ? 1 : -1))
  if (likeAnimTimer) {
    window.clearTimeout(likeAnimTimer)
    likeAnimTimer = undefined
  }
  if (nextLiked) {
    likeAnimating.value = false
    requestAnimationFrame(() => {
      likeAnimating.value = true
      likeAnimTimer = window.setTimeout(() => {
        likeAnimating.value = false
      }, 460)
    })
  } else {
    likeAnimating.value = false
  }

  try {
    const res = await store.toggleLike(props.note.id)
    liked.value = res.liked
    likeCount.value = Math.max(0, prevCount + (res.liked === prevLiked ? 0 : res.liked ? 1 : -1))
  } catch (caught) {
    liked.value = prevLiked
    likeCount.value = prevCount
    toast.error(caught instanceof Error ? caught.message : '点赞失败，已恢复原状态')
  } finally {
    liking.value = false
  }
}
</script>

<template>
  <article
    class="group flex h-full flex-col overflow-hidden rounded-[var(--radius-lg)] border border-line/70 bg-surface transition-colors duration-200 hover:border-ink/25"
  >
    <RouterLink
      :to="`/share/${note.id}`"
      class="relative block aspect-[16/10] overflow-hidden bg-canvas"
    >
      <LivePhotoViewer
        v-if="note.mediaType === 'live' && note.poster && note.mediaSrc"
        :poster="note.poster"
        :video-src="note.mediaSrc"
        :alt="note.title"
        compact
      />
      <img
        v-else-if="note.mediaType !== 'text' && note.poster"
        :src="note.poster"
        :alt="note.title"
        loading="lazy"
        class="h-full w-full object-cover transition-transform duration-500 ease-apple group-hover:scale-[1.02]"
      />
      <div
        v-else
        class="flex h-full w-full flex-col justify-between bg-canvas p-4"
      >
        <span class="text-[12px] font-medium text-faint">文字主题</span>
        <p class="line-clamp-3 text-[14px] leading-6 text-muted">
          {{ note.excerpt || note.title }}
        </p>
      </div>
      <span
        v-if="note.mediaType === 'video'"
        class="absolute bottom-2 right-2 inline-flex h-6 items-center gap-1 rounded-[var(--radius-inner-in-lg-p2)] bg-black/85 px-2 text-[11px] font-medium text-white"
      >
        <FontAwesomeIcon icon="play" class="h-2.5 w-2.5" aria-hidden="true" />
        视频
      </span>
      <span
        v-else-if="note.mediaType === 'image' && note.mediaUrls && note.mediaUrls.length > 1"
        class="absolute bottom-2 right-2 inline-flex h-6 items-center gap-1 rounded-[var(--radius-inner-in-lg-p2)] bg-black/75 px-2 text-[11px] font-medium tabular-nums text-white"
      >
        <FontAwesomeIcon icon="images" class="h-2.5 w-2.5" aria-hidden="true" />
        {{ note.mediaUrls.length }} 图
      </span>
    </RouterLink>

    <div class="flex flex-1 flex-col p-4">
      <div class="flex flex-wrap items-center gap-2 text-[12px]">
        <span class="font-medium text-faint">{{ note.board }}</span>
        <span class="text-line">·</span>
        <span class="text-faint">{{ note.category }}</span>
      </div>

      <RouterLink :to="`/share/${note.id}`" class="mt-2 block">
        <h3 class="line-clamp-2 text-[16px] font-semibold leading-snug tracking-[-0.015em] text-ink transition-colors group-hover:text-apple-link">
          {{ note.title }}
        </h3>
      </RouterLink>

      <p v-if="note.mediaType !== 'text' && note.excerpt" class="mt-2 line-clamp-2 text-[13px] leading-6 text-faint">
        {{ note.excerpt }}
      </p>

      <div class="mt-auto flex items-center justify-between gap-2 pt-4 text-[12px] text-faint">
        <RouterLink
          v-if="author"
          :to="`/members/${author.id}`"
          class="flex min-w-0 items-center gap-2 hover:text-ink"
        >
          <AvatarBadge :member="author" :size="24" />
          <span class="truncate">{{ author.name }}</span>
        </RouterLink>
        <span v-else class="truncate">已离台成员</span>

        <div class="flex shrink-0 items-center gap-2.5 tabular-nums">
          <time :datetime="note.publishedAt">{{ formatFullTime(note.publishedAt) }}</time>
          <button
            type="button"
            :aria-label="liked ? '取消点赞' : '点赞'"
            :aria-pressed="liked"
            class="inline-flex touch-manipulation items-center gap-1 rounded-full px-1.5 py-0.5 [@media(hover:hover)]:hover:text-[#FF2D55]"
            :class="liked ? 'font-medium text-[#FF2D55]' : 'text-faint'"
            @click.stop.prevent="handleQuickLike($event)"
          >
            <span class="like-heart-wrap" :class="likeAnimating ? 'like-heart-burst' : ''">
              <FontAwesomeIcon
                icon="heart"
                class="h-3 w-3"
                :class="[liked ? 'text-[#FF2D55]' : '', likeAnimating ? 'like-pop' : '']"
              />
            </span>
            <span>{{ likeCount }}</span>
          </button>
          <span>{{ note.commentCount }} 评</span>
        </div>
      </div>
    </div>
  </article>
</template>
