<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminStatCard from '../../components/admin/AdminStatCard.vue'
import CopyStatusBadge from '../../components/CopyStatusBadge.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import {
  formatDate,
  formatShortDate,
  getActivityCardLabel,
  getActivityParticipantCount,
  isRegisteredAccount
} from '../../lib/constants'

usePageMeta(
  '运营概览',
  '育明电视台 YMTV 运营管理后台概览，查看成员、活动、拷卡进度、设备与最新笔记。'
)

const store = useAppStore()
const cleaning = ref(false)
const cleanupMessage = ref('')

async function handleCleanup() {
  if (!window.confirm('确认扫描并清理服务器 userdata 目录中未被任何帖子、评论、头像、储存卡或轮播引用的孤儿文件吗？')) {
    return
  }
  cleaning.value = true
  cleanupMessage.value = ''
  try {
    const res = await store.cleanupUploads()
    const kb = (res.freedBytes / 1024).toFixed(1)
    cleanupMessage.value = `已清理 ${res.removedFiles} 个未引用文件，释放 ${kb} KB 空间。`
  } catch (caught) {
    cleanupMessage.value = caught instanceof Error ? caught.message : '清理失败。'
  } finally {
    cleaning.value = false
  }
}
const quickLinks = [
  { to: '/admin/activities', label: '活动管理', description: '补充活动信息与拷卡状态', icon: 'calendar-alt' },
  { to: '/admin/equipment', label: '设备目录', description: '维护品牌、大类与型号', icon: 'camera' },
  { to: '/admin/storage-cards', label: '储存卡', description: '登记卡片并关联拍摄活动', icon: 'sd-card' },
  { to: '/admin/carousels', label: '首页轮播图', description: '替换图片与调整展示顺序', icon: 'images' }
]
const equipmentCount = computed(() =>
  store.equipmentBrands.reduce(
    (total, brand) =>
      total + brand.categories.reduce((sum, category) => sum + category.models.length, 0),
    0
  )
)
const registeredMemberCount = computed(
  () => store.members.filter((member) => isRegisteredAccount(member)).length
)
const pendingCount = computed(
  () => store.activities.filter((activity) => activity.copyStatus === 'pending').length
)
const activities = computed(() =>
  [...store.activities]
    .sort((a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime())
    .slice(0, 4)
)
const notes = computed(() =>
  [...store.notes]
    .sort((a, b) => new Date(b.publishedAt).getTime() - new Date(a.publishedAt).getTime())
    .slice(0, 4)
)
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="DASHBOARD"
      :title="`${store.currentUser?.name ?? ''}，欢迎回来`"
      description="这里汇总了站点当前的运营数据。活动与笔记的修改会同步到前台展示。"
    >
      <template #actions>
        <RouterLink to="/" class="btn-secondary">查看前台 <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5" /></RouterLink>
      </template>
    </AdminPageHeader>

    <div class="grid grid-cols-2 gap-3 sm:gap-4 xl:grid-cols-4">
      <AdminStatCard label="在册台员" :value="registeredMemberCount" note="仅统计通过前台注册的账号" icon="users" tone="blue" />
      <AdminStatCard label="拍摄活动" :value="store.activities.length" note="按创建时间集中维护" icon="calendar-alt" tone="mist" />
      <AdminStatCard label="待拷卡" :value="pendingCount" note="需要跟进拷卡进度的活动" icon="sd-card" tone="blush" />
      <AdminStatCard label="设备型号" :value="equipmentCount" :note="`覆盖 ${store.equipmentBrands.length} 大品牌目录`" icon="camera" tone="butter" />
    </div>

    <div class="mt-5 grid items-start gap-5 sm:mt-6 sm:gap-6 xl:grid-cols-[minmax(0,1.4fr)_minmax(290px,0.6fr)]">
      <div class="min-w-0 space-y-5 sm:space-y-6">
        <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
          <div class="flex items-center justify-between gap-3 border-b border-line/80 px-4 py-3.5 sm:px-5 sm:py-4">
            <div class="min-w-0">
              <p class="text-[9px] font-semibold tracking-[0.18em] text-faint">RECENT ACTIVITIES</p>
              <h2 class="mt-1 text-sm font-semibold text-ink">近期活动</h2>
            </div>
            <RouterLink to="/admin/activities" class="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium text-pujiang hover:gap-2.5">活动管理 <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5" /></RouterLink>
          </div>

          <div v-if="activities.length === 0" class="px-4 py-10 text-center sm:px-5">
            <p class="text-xs text-muted">暂无拍摄活动</p>
            <p class="mt-1 text-[11px] text-faint">可在活动管理中新建拍摄活动。</p>
          </div>
          <template v-else>
            <!-- 移动端卡片列表 -->
            <div class="divide-y divide-line/70 md:hidden">
              <div v-for="activity in activities" :key="activity.id" class="px-4 py-3.5">
                <div class="flex items-start justify-between gap-2">
                  <RouterLink :to="`/activities/${activity.id}`" class="min-w-0 flex-1 truncate text-[13px] font-medium text-ink hover:text-pujiang">
                    {{ activity.name }}
                  </RouterLink>
                  <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
                </div>
                <p class="mt-1.5 text-[11px] text-faint">
                  {{ formatDate(activity.date) }} · {{ activity.location || '地点待补充' }} · {{ getActivityParticipantCount(activity) }} 人 · {{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张卡
                </p>
              </div>
            </div>

            <!-- 桌面端表格 -->
            <div class="hidden overflow-x-auto md:block">
              <table class="admin-table min-w-[620px]">
                <thead><tr><th>活动名称</th><th>日期</th><th>参与人数</th><th>卡片数量</th><th>拷卡状态</th></tr></thead>
                <tbody>
                  <tr v-for="activity in activities" :key="activity.id">
                    <td>
                      <RouterLink :to="`/activities/${activity.id}`" class="font-medium text-ink hover:text-pujiang">{{ activity.name }}</RouterLink>
                      <p class="mt-1 text-[10px] text-faint">{{ activity.location || '地点待补充' }}</p>
                    </td>
                    <td class="whitespace-nowrap text-muted">{{ formatDate(activity.date) }}</td>
                    <td class="text-muted">{{ getActivityParticipantCount(activity) }} 人</td>
                    <td class="text-muted">{{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张</td>
                    <td><CopyStatusBadge :status="activity.copyStatus" compact /></td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </section>

        <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
          <div class="flex items-center justify-between gap-3 border-b border-line/80 px-4 py-3.5 sm:px-5 sm:py-4">
            <div class="min-w-0">
              <p class="text-[9px] font-semibold tracking-[0.18em] text-faint">LATEST NOTES</p>
              <h2 class="mt-1 text-sm font-semibold text-ink">最新笔记</h2>
            </div>
            <RouterLink to="/admin/notes" class="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium text-pujiang hover:gap-2.5">交流分享 <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5" /></RouterLink>
          </div>
          <div v-if="notes.length === 0" class="px-4 py-10 text-center sm:px-5">
            <p class="text-xs text-muted">还没有发布笔记</p>
            <p class="mt-1 text-[11px] text-faint">成员发布作品后会显示在这里。</p>
          </div>
          <div v-else class="divide-y divide-line/70">
            <div v-for="note in notes" :key="note.id" class="flex items-center gap-3 px-4 py-3.5 sm:gap-4 sm:px-5">
              <img v-if="note.mediaType !== 'text' && note.poster" :src="note.poster" alt="" class="h-12 w-16 shrink-0 rounded-button object-cover" loading="lazy" />
              <span v-else class="inline-flex h-12 w-16 shrink-0 items-center justify-center rounded-button bg-mist text-pujiang"><FontAwesomeIcon icon="feather-alt" class="h-4 w-4" /></span>
              <div class="min-w-0 flex-1">
                <RouterLink :to="`/share/${note.id}`" class="line-clamp-1 text-xs font-medium text-ink hover:text-pujiang">{{ note.title }}</RouterLink>
                <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-faint">
                  <span>{{ store.members.find((member) => member.id === note.authorId)?.name ?? '已离台成员' }}</span>
                  <span aria-hidden="true">·</span><span>{{ note.category }}</span><span aria-hidden="true">·</span>
                  <span>{{ formatShortDate(note.publishedAt.slice(0, 10)) }}</span>
                </div>
              </div>
              <div class="hidden shrink-0 items-center gap-3 text-[11px] text-faint sm:flex">
                <span>{{ note.likeCount }} 赞</span><span>{{ note.commentCount }} 评</span>
              </div>
            </div>
          </div>
        </section>
      </div>

      <div class="min-w-0 space-y-5 sm:space-y-6">
        <section class="rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
          <div class="flex items-center gap-2.5">
            <span class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-button bg-mist text-pujiang"><FontAwesomeIcon icon="chart-line" class="h-3 w-3" /></span>
            <div class="min-w-0"><p class="text-[9px] font-semibold tracking-[0.16em] text-faint">QUICK ACCESS</p><h2 class="mt-0.5 text-sm font-semibold text-ink">快捷入口</h2></div>
          </div>
          <div class="mt-4 grid gap-2">
            <RouterLink v-for="link in quickLinks" :key="link.to" :to="link.to" class="group flex items-center gap-3 rounded-bubble border border-line/80 bg-surface px-3.5 py-3 hover:border-pujiang/25 hover:bg-canvas/70">
              <span class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-button bg-mist/80 text-pujiang"><FontAwesomeIcon :icon="link.icon" class="h-3 w-3" /></span>
              <span class="min-w-0 flex-1"><span class="block text-[12px] font-medium text-ink">{{ link.label }}</span><span class="mt-0.5 block truncate text-[11px] text-faint">{{ link.description }}</span></span>
              <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 shrink-0 text-pujiang/30 group-hover:translate-x-0.5 group-hover:text-pujiang" />
            </RouterLink>
          </div>
        </section>

        <section class="rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
          <div class="flex items-center justify-between gap-3">
            <div class="min-w-0"><p class="text-[9px] font-semibold tracking-[0.16em] text-faint">SITE STATUS</p><h2 class="mt-1 text-sm font-semibold text-ink">站点状态</h2></div>
            <span class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-mist px-2.5 py-1 text-[10px] font-medium text-pujiang"><span class="h-1.5 w-1.5 rounded-full bg-pujiang" />正常</span>
          </div>
          <dl class="mt-4 space-y-3 text-[12px]">
            <div class="flex items-center justify-between gap-3"><dt class="text-faint">交流论坛</dt><dd class="font-medium text-ink">{{ store.totalNoteCount }} 篇主题</dd></div>
            <div class="flex items-center justify-between gap-3"><dt class="text-faint">台内公用器材</dt><dd class="font-medium text-ink">{{ store.stationGear.length }} 件</dd></div>
            <div class="flex items-center justify-between gap-3"><dt class="text-faint">首页轮播</dt><dd class="font-medium text-ink">{{ store.carousel.filter((slide) => slide.online).length }} / {{ store.carousel.length }} 张上线</dd></div>
            <div class="flex items-center justify-between gap-3"><dt class="text-faint">储存卡登记</dt><dd class="font-medium text-ink">{{ store.storageCards.length }} 张</dd></div>
          </dl>
          <div class="mt-4 border-t border-line/70 pt-4">
            <button
              type="button"
              class="btn-secondary w-full justify-center py-2 text-[12px]"
              :disabled="cleaning"
              @click="handleCleanup"
            >
              <FontAwesomeIcon icon="broom" class="h-3 w-3" />
              {{ cleaning ? '正在清理…' : '清理未引用媒体文件' }}
            </button>
            <p v-if="cleanupMessage" class="mt-2 text-[11px] leading-5 text-pujiang">{{ cleanupMessage }}</p>
          </div>
          <div class="mt-4 flex items-center gap-3 border-t border-line/70 pt-4">
            <AvatarBadge :member="store.currentUser" :size="32" />
            <div class="min-w-0 flex-1"><p class="truncate text-[12px] font-medium text-ink">{{ store.currentUser?.name }}</p><p class="mt-0.5 text-[10px] text-faint">超级管理员 · 当前登录</p></div>
            <FontAwesomeIcon icon="comments" class="h-3 w-3 shrink-0 text-faint" />
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
