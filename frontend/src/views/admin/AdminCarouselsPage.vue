<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import { compressImageFile } from '../../lib/media'

usePageMeta(
  '首页轮播图管理',
  '管理育明电视台 YMTV 首页三张轮播主视觉，替换图片、调整顺序并控制上下线。'
)

const store = useAppStore()
const uploadingId = ref('')
const savingId = ref('')
const drafts = reactive<Record<string, { title: string; summary: string; link: string }>>({})

const slides = computed(() => [...store.carousel].sort((a, b) => a.order - b.order))
const onlineCount = computed(() => slides.value.filter((slide) => slide.online).length)

watch(
  slides,
  (value) => {
    value.forEach((slide) => {
      if (!drafts[slide.id]) {
        drafts[slide.id] = { title: slide.title, summary: slide.summary, link: slide.link }
      }
    })
  },
  { immediate: true }
)

async function handleImage(slideId: string, event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file || !file.type.startsWith('image/')) return
  uploadingId.value = slideId
  try {
    const compressed = await compressImageFile(file, 1920, 0.85)
    const url = await store.upload(compressed, 'carousel')
    await store.updateCarousel(slideId, { image: url })
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '图片上传失败。')
  } finally {
    uploadingId.value = ''
    ;(event.target as HTMLInputElement).value = ''
  }
}

async function saveText(slideId: string) {
  const draft = drafts[slideId]
  if (!draft) return
  savingId.value = slideId
  try {
    await store.updateCarousel(slideId, {
      title: draft.title.slice(0, 40),
      summary: draft.summary.slice(0, 100),
      link: draft.link
    })
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '轮播文案保存失败。')
  } finally {
    savingId.value = ''
  }
}

async function toggleOnline(slideId: string, online: boolean) {
  try {
    await store.updateCarousel(slideId, { online: !online })
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '上线状态更新失败。')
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
    window.alert(caught instanceof Error ? caught.message : '排序保存失败。')
  }
}
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="HOMEPAGE HERO"
      title="首页轮播图"
      description="替换主视觉图片、调整展示顺序与上线状态。轮播每 5 秒自动向左切换，底部圆点可手动跳转。"
    >
      <template #actions>
        <span class="inline-flex items-center gap-2 rounded-button border border-line bg-surface px-3.5 py-2.5 text-[11px] text-muted shadow-soft">
          <FontAwesomeIcon icon="images" class="h-3 w-3 text-pujiang" />
          {{ onlineCount }} / {{ slides.length }} 张上线
        </span>
      </template>
    </AdminPageHeader>

    <div class="mb-5 rounded-card border border-pujiang/15 bg-mist/65 px-5 py-4 text-[11px] leading-6 text-muted">
      当前首页轮播区域为三张主视觉。图片、文案、排序和上线状态会同步到首页。
    </div>

    <div class="space-y-4">
      <section v-for="(slide, index) in slides" :key="slide.id" class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
        <div class="grid lg:grid-cols-[320px_minmax(0,1fr)]">
          <div class="relative aspect-[40/19] overflow-hidden bg-black lg:aspect-auto lg:min-h-full">
            <img :src="slide.image" :alt="`${slide.title}轮播预览`" class="absolute inset-0 h-full w-full object-contain" />
            <div class="pointer-events-none absolute inset-0 bg-black/25" />
            <div class="absolute inset-x-0 bottom-0 p-3 sm:p-4"><p class="line-clamp-1 text-[13px] font-semibold text-white sm:text-sm">{{ slide.title }}</p></div>
            <div class="absolute left-3 top-3 flex items-center gap-1.5 sm:left-4 sm:top-4 sm:gap-2">
              <span class="rounded-label bg-black/55 px-2 py-1 text-[10px] tracking-[0.1em] text-white/85">0{{ index + 1 }}</span>
              <span class="rounded-full px-2 py-1 text-[10px] font-medium" :class="slide.online ? 'bg-white/95 text-[#0062CE]' : 'bg-black/55 text-white/80'">{{ slide.online ? '已上线' : '已下线' }}</span>
            </div>
            <label class="absolute right-3 top-3 inline-flex cursor-pointer items-center gap-1.5 rounded-button bg-white/95 px-2.5 py-1.5 text-[11px] font-medium text-[#0062CE] shadow-soft hover:bg-white sm:right-4 sm:top-4">
              <FontAwesomeIcon icon="cloud-upload-alt" class="h-2.5 w-2.5" />
              {{ uploadingId === slide.id ? '上传中…' : '替换图片' }}
              <input type="file" accept="image/*" class="sr-only" @change="handleImage(slide.id, $event)" />
            </label>
          </div>

          <div class="min-w-0 p-4 sm:p-5">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="min-w-0"><p class="text-[9px] font-medium tracking-[0.16em] text-faint">SLIDE {{ index + 1 }}</p><h2 class="mt-1 truncate text-sm font-semibold text-ink">{{ slide.title }}</h2></div>
              <div class="flex shrink-0 items-center gap-1">
                <button type="button" :disabled="index === 0" :aria-label="`上移${slide.title}`" class="inline-flex h-8 w-8 items-center justify-center rounded-button border border-line text-faint hover:border-pujiang/30 hover:text-pujiang disabled:cursor-not-allowed disabled:opacity-30" @click="move(slide.id, -1)"><FontAwesomeIcon icon="arrow-up" class="h-2.5 w-2.5" /></button>
                <button type="button" :disabled="index === slides.length - 1" :aria-label="`下移${slide.title}`" class="inline-flex h-8 w-8 items-center justify-center rounded-button border border-line text-faint hover:border-pujiang/30 hover:text-pujiang disabled:cursor-not-allowed disabled:opacity-30" @click="move(slide.id, 1)"><FontAwesomeIcon icon="arrow-down" class="h-2.5 w-2.5" /></button>
                <button type="button" class="ml-1 inline-flex items-center gap-1.5 rounded-button border px-3 py-2 text-[11px] font-medium" :class="slide.online ? 'border-pujiang bg-pujiang text-white' : 'border-line bg-surface text-muted hover:border-pujiang/30'" @click="toggleOnline(slide.id, slide.online)">
                  <FontAwesomeIcon :icon="slide.online ? 'eye' : 'eye-slash'" class="h-2.5 w-2.5" />
                  {{ slide.online ? '上线中' : '已下线' }}
                </button>
              </div>
            </div>

            <div class="mt-4 space-y-3.5 sm:mt-5 sm:space-y-4">
              <label class="block">
                <span class="mb-1.5 block text-[11px] font-medium text-faint">主标题</span>
                <input v-model="drafts[slide.id].title" type="text" maxlength="40" class="field-input py-2 text-xs" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[11px] font-medium text-faint">小字简介</span>
                <textarea v-model="drafts[slide.id].summary" rows="2" maxlength="100" class="field-input resize-none py-2 text-xs leading-5" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[11px] font-medium text-faint">跳转链接</span>
                <input v-model="drafts[slide.id].link" type="text" maxlength="120" class="field-input py-2 text-xs" />
              </label>
            </div>
            <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
              <p class="text-[11px] leading-5 text-faint">文案修改后点击保存。</p>
              <button type="button" class="btn-primary px-4 py-2 text-[12px]" :disabled="savingId === slide.id" @click="saveText(slide.id)">{{ savingId === slide.id ? '保存中…' : '保存文案' }}</button>
            </div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
