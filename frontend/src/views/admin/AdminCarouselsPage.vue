<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminActionButton, { type ActionButtonState } from '../../components/admin/AdminActionButton.vue'
import AppModal from '../../components/AppModal.vue'
import { compressImageFile } from '../../lib/media'

const MAX_SLIDES = 12

usePageMeta(
  '首页轮播图管理',
  '管理育明电视台 YMTV 首页轮播主视觉，支持新增、删除、替换图片、调整顺序与控制上下线。'
)

const store = useAppStore()
const toast = useToast()
const uploadingId = ref('')
const adding = ref(false)
const deletingId = ref('')
const deleteTarget = ref<{ id: string; title: string } | null>(null)
const saveStates = reactive<Record<string, ActionButtonState>>({})
const drafts = reactive<Record<string, { title: string; summary: string; link: string }>>({})
const timers = new Set<ReturnType<typeof setTimeout>>()

const slides = computed(() => [...store.carousel].sort((a, b) => a.order - b.order))
const onlineCount = computed(() => slides.value.filter((slide) => slide.online).length)

watch(
  slides,
  (value) => {
    const activeIds = new Set(value.map((s) => s.id))
    value.forEach((slide) => {
      if (!drafts[slide.id]) {
        drafts[slide.id] = { title: slide.title, summary: slide.summary, link: slide.link }
      }
      if (!saveStates[slide.id]) {
        saveStates[slide.id] = 'idle'
      }
    })
    Object.keys(drafts).forEach((id) => {
      if (!activeIds.has(id)) delete drafts[id]
    })
    Object.keys(saveStates).forEach((id) => {
      if (!activeIds.has(id)) delete saveStates[id]
    })
  },
  { immediate: true }
)

function scheduleReset(slideId: string, delayMs = 1600) {
  const timer = setTimeout(() => {
    timers.delete(timer)
    if (saveStates[slideId] !== 'loading') saveStates[slideId] = 'idle'
  }, delayMs)
  timers.add(timer)
}

async function handleAddSlide() {
  if (adding.value || slides.value.length >= MAX_SLIDES) return
  adding.value = true
  try {
    await store.addCarousel({
      title: `新轮播图 ${slides.value.length + 1}`,
      summary: '',
      image: '',
      link: '',
      online: false
    })
    toast.success('已新增轮播图，上传图片后即可上线')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '新增轮播图失败。')
  } finally {
    adding.value = false
  }
}

async function confirmDeleteSlide() {
  const target = deleteTarget.value
  if (!target || deletingId.value) return
  deletingId.value = target.id
  try {
    await store.deleteCarousel(target.id)
    deleteTarget.value = null
    toast.success('轮播图已删除')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除轮播图失败。')
  } finally {
    deletingId.value = ''
  }
}

async function handleImage(slideId: string, event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file || !file.type.startsWith('image/')) return
  uploadingId.value = slideId
  try {
    const compressed = await compressImageFile(file, 1920, 0.85)
    const url = await store.upload(compressed, 'carousel')
    await store.updateCarousel(slideId, { image: url })
    toast.success('轮播主视觉已更新')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '图片上传失败。')
  } finally {
    uploadingId.value = ''
    ;(event.target as HTMLInputElement).value = ''
  }
}

async function saveText(slideId: string) {
  const draft = drafts[slideId]
  if (!draft) return
  saveStates[slideId] = 'loading'
  const startedAt = performance.now()
  try {
    await store.updateCarousel(slideId, {
      title: draft.title.slice(0, 40),
      summary: draft.summary.slice(0, 100),
      link: draft.link
    })
    const elapsed = performance.now() - startedAt
    if (elapsed < 460) await new Promise((r) => setTimeout(r, 460 - elapsed))
    saveStates[slideId] = 'success'
    toast.success('轮播文案已保存')
    scheduleReset(slideId)
  } catch (caught) {
    const elapsed = performance.now() - startedAt
    if (elapsed < 460) await new Promise((r) => setTimeout(r, 460 - elapsed))
    saveStates[slideId] = 'error'
    toast.error(caught instanceof Error ? caught.message : '轮播文案保存失败。')
    scheduleReset(slideId)
  }
}

async function toggleOnline(slideId: string, online: boolean) {
  try {
    await store.updateCarousel(slideId, { online: !online })
    toast.success(!online ? '已上线展示' : '已设为下线')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '上线状态更新失败。')
  }
}

async function move(slideId: string, direction: -1 | 1) {
  const sorted = [...slides.value]
  const index = sorted.findIndex((slide) => slide.id === slideId)
  const nextIndex = index + direction
  if (index < 0 || nextIndex < 0 || nextIndex >= sorted.length) return
  const next = [...sorted]
  const current = next[index]
  next[index] = next[nextIndex]
  next[nextIndex] = current
  try {
    await store.reorderCarousel(next.map((slide) => slide.id))
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '排序保存失败。')
  }
}
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="HOMEPAGE HERO"
      title="首页轮播图"
      :description="`支持新增或删除轮播主视觉（最多 ${MAX_SLIDES} 张），调整展示顺序与上线状态。`"
    >
      <template #actions>
        <span class="inline-flex items-center gap-2 rounded-full border border-line bg-surface px-3.5 py-1.5 text-[12px] font-medium text-muted shadow-[0_1px_2px_rgba(0,0,0,0.03)]">
          <span
            class="h-1.5 w-1.5 rounded-full"
            :style="onlineCount > 0 ? 'background-color: var(--vue-emerald);' : 'background-color: rgb(var(--faint-rgb));'"
          />
          {{ onlineCount }} / {{ slides.length }} 张上线
        </span>
        <button
          type="button"
          class="btn-primary"
          :disabled="adding || slides.length >= MAX_SLIDES"
          @click="handleAddSlide"
        >
          <FontAwesomeIcon :icon="adding ? 'sync' : 'plus'" class="h-3 w-3" :class="{ 'animate-spin': adding }" />
          {{ adding ? '创建中…' : '新增轮播图' }}
        </button>
      </template>
    </AdminPageHeader>

    <div class="space-y-5">
      <section v-for="(slide, index) in slides" :key="slide.id" class="admin-card overflow-hidden">
        <div class="grid lg:grid-cols-[340px_minmax(0,1fr)]">
          <div class="relative aspect-[40/19] overflow-hidden bg-zinc-950 lg:aspect-auto lg:min-h-full">
            <img
              v-if="slide.image"
              :src="slide.image"
              :alt="`${slide.title}轮播预览`"
              class="absolute inset-0 h-full w-full object-contain"
            />
            <div v-else class="absolute inset-0 flex flex-col items-center justify-center gap-2 text-white/55">
              <FontAwesomeIcon icon="images" class="h-7 w-7" />
              <span class="text-[12px]">暂未上传图片</span>
            </div>
            <div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/55 via-black/10 to-black/25" />
            <div class="absolute inset-x-0 bottom-0 p-4">
              <p class="line-clamp-1 text-[13px] font-medium text-white">{{ slide.title }}</p>
            </div>
            <div class="absolute left-3.5 top-3.5 flex items-center gap-1.5">
              <span class="rounded-full bg-black/55 px-2.5 py-0.5 font-mono text-[10px] tracking-wider text-white/90 backdrop-blur-sm">
                {{ String(index + 1).padStart(2, '0') }}
              </span>
              <span
                class="rounded-full px-2.5 py-0.5 text-[10px] font-medium backdrop-blur-sm"
                :class="slide.online ? 'bg-white/95 text-[#0A0A0A]' : 'bg-black/55 text-white/80'"
              >
                {{ slide.online ? '已上线' : '已下线' }}
              </span>
            </div>
            <label class="absolute right-3.5 top-3.5 inline-flex cursor-pointer items-center gap-1.5 rounded-full bg-white/95 px-3 py-1.5 text-[11px] font-medium text-[#0A0A0A] shadow-sm backdrop-blur-sm transition-transform hover:scale-[1.03] active:scale-[0.97]">
              <FontAwesomeIcon :icon="uploadingId === slide.id ? 'sync' : 'cloud-upload-alt'" class="h-2.5 w-2.5" :class="{ 'animate-spin': uploadingId === slide.id }" />
              {{ uploadingId === slide.id ? '上传中…' : slide.image ? '替换图片' : '上传图片' }}
              <input type="file" accept="image/*" class="sr-only" @change="handleImage(slide.id, $event)" />
            </label>
          </div>

          <div class="min-w-0 p-5 sm:p-6">
            <div class="flex flex-wrap items-center justify-between gap-3 border-b border-line pb-4">
              <div class="min-w-0">
                <p class="font-mono text-[10px] font-medium tracking-[0.14em] text-faint">SLIDE {{ index + 1 }}</p>
                <h2 class="mt-0.5 truncate text-[15px] font-medium text-ink">{{ slide.title }}</h2>
              </div>
              <div class="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  :disabled="index === 0"
                  :aria-label="`上移${slide.title}`"
                  class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] border border-line bg-surface text-faint transition-colors hover:border-ink/25 hover:text-ink disabled:cursor-not-allowed disabled:opacity-30"
                  @click="move(slide.id, -1)"
                >
                  <FontAwesomeIcon icon="arrow-up" class="h-2.5 w-2.5" />
                </button>
                <button
                  type="button"
                  :disabled="index === slides.length - 1"
                  :aria-label="`下移${slide.title}`"
                  class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] border border-line bg-surface text-faint transition-colors hover:border-ink/25 hover:text-ink disabled:cursor-not-allowed disabled:opacity-30"
                  @click="move(slide.id, 1)"
                >
                  <FontAwesomeIcon icon="arrow-down" class="h-2.5 w-2.5" />
                </button>
                <button
                  type="button"
                  class="ml-1 inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[11px] font-medium transition-colors"
                  :class="
                    slide.online
                      ? 'border-[#40B883]/30 bg-[#40B883]/12 text-[#238a5e] dark:border-[#42D392]/35 dark:bg-[#42D392]/15 dark:text-[#42D392]'
                      : 'border-line bg-canvas text-faint hover:text-ink'
                  "
                  @click="toggleOnline(slide.id, slide.online)"
                >
                  <FontAwesomeIcon :icon="slide.online ? 'eye' : 'eye-slash'" class="h-2.5 w-2.5" />
                  {{ slide.online ? '上线中' : '已下线' }}
                </button>
                <button
                  type="button"
                  :disabled="slides.length <= 1"
                  :title="slides.length <= 1 ? '至少保留一张轮播图' : '删除此轮播图'"
                  :aria-label="`删除${slide.title}`"
                  class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] border border-line bg-surface text-faint transition-colors hover:border-red-300 hover:bg-red-50 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-30 dark:hover:border-red-500/40 dark:hover:bg-red-500/15 dark:hover:text-red-400"
                  @click="deleteTarget = { id: slide.id, title: slide.title }"
                >
                  <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                </button>
              </div>
            </div>

            <div v-if="drafts[slide.id]" class="mt-5 grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-muted">主标题</span>
                <input v-model="drafts[slide.id].title" type="text" maxlength="40" class="field-input" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-muted">跳转链接</span>
                <input v-model="drafts[slide.id].link" type="text" maxlength="120" class="field-input font-mono text-[12px]" placeholder="/activities 或 https://..." />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1.5 block text-[12px] font-medium text-muted">小字简介</span>
                <textarea v-model="drafts[slide.id].summary" rows="2" maxlength="100" class="field-input resize-none py-2 leading-5" />
              </label>
            </div>
            <div class="mt-5 flex flex-wrap items-center justify-between gap-3 pt-1">
              <p class="text-[12px] text-faint">图片、排序和状态即时生效，文案修改后请点击保存。</p>
              <AdminActionButton
                :state="saveStates[slide.id] ?? 'idle'"
                size="sm"
                label="保存文案"
                loading-label="保存中…"
                success-label="已保存"
                error-label="保存失败"
                @click="saveText(slide.id)"
              />
            </div>
          </div>
        </div>
      </section>
    </div>

    <AppModal
      :open="Boolean(deleteTarget)"
      title="删除轮播图"
      :description="deleteTarget ? `确认删除「${deleteTarget.title}」吗？删除后不可恢复。` : ''"
      width-class="max-w-md"
      @close="deleteTarget = null"
    >
      <div class="flex items-center justify-end gap-2 pt-2">
        <button type="button" class="btn-secondary" :disabled="Boolean(deletingId)" @click="deleteTarget = null">
          取消
        </button>
        <button
          type="button"
          class="inline-flex min-h-[38px] items-center justify-center rounded-[10px] bg-red-600 px-4 text-[13px] font-medium text-white transition-colors hover:bg-red-700 disabled:opacity-50"
          :disabled="Boolean(deletingId)"
          @click="confirmDeleteSlide"
        >
          {{ deletingId ? '删除中…' : '确认删除' }}
        </button>
      </div>
    </AppModal>
  </div>
</template>
