<script setup lang="ts">
import { computed } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminStatCard from '../../components/admin/AdminStatCard.vue'
import CopyStatusBadge from '../../components/CopyStatusBadge.vue'
import {
  formatDate,
  formatShortDate,
  getActivityCardLabel,
  getActivityParticipantCount,
  isRegisteredAccount
} from '../../lib/constants'

usePageMeta(
  '运营概览',
  '育明电视台 YMTV 后台概览，查看成员、活动与器材动态。'
)

const store = useAppStore()

const quickLinks = [
  { to: '/admin/activities', label: '排活动与拷卡', description: '新建拍摄活动、标记拷卡完成', icon: 'calendar-alt', tone: 'bg-blue-500/12 text-blue-600 dark:bg-blue-400/15 dark:text-blue-300' },
  { to: '/admin/members', label: '管理台员账号', description: '改资料、审核申请、同步账号', icon: 'users', tone: 'bg-indigo-500/12 text-indigo-600 dark:bg-indigo-400/15 dark:text-indigo-300' },
  { to: '/admin/equipment', label: '维护器材目录', description: '增删品牌、分类和型号', icon: 'camera', tone: 'bg-emerald-500/12 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300' },
  { to: '/admin/storage-cards', label: '登记储存卡', description: '记录卡号并关联到活动', icon: 'sd-card', tone: 'bg-amber-500/12 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300' },
  { to: '/admin/carousels', label: '编辑首页轮播', description: '更换封面图与展示顺序', icon: 'images', tone: 'bg-rose-500/10 text-rose-600 dark:bg-rose-400/15 dark:text-rose-300' }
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
    .slice(0, 5)
)

const notes = computed(() =>
  [...store.notes]
    .sort((a, b) => new Date(b.publishedAt).getTime() - new Date(a.publishedAt).getTime())
    .slice(0, 4)
)
</script>

<template>
  <div class="space-y-6 sm:space-y-7">
    <AdminPageHeader
      :title="`${store.currentUser?.name ?? '管理员'}，欢迎回来`"
      description="点击下方任一卡片即可直接进入对应模块。日常改动会实时同步到前台。"
    >
      <template #actions>
        <RouterLink to="/admin/activities" class="btn-primary min-h-[38px] px-4 text-[13px]">
          <FontAwesomeIcon icon="plus" class="h-3 w-3" aria-hidden="true" />
          管理活动
        </RouterLink>
        <RouterLink to="/admin/members" class="btn-secondary min-h-[38px] px-4 text-[13px]">
          管理成员
        </RouterLink>
      </template>
    </AdminPageHeader>

    <!-- 可点击核心数据卡片 -->
    <div class="grid grid-cols-2 gap-3.5 sm:gap-4 xl:grid-cols-4">
      <AdminStatCard
        label="在册台员"
        :value="registeredMemberCount"
        note="已注册的台员账号"
        action-label="前往管理成员"
        icon="users"
        tone="blue"
        to="/admin/members"
      />
      <AdminStatCard
        label="拍摄活动"
        :value="store.activities.length"
        note="全部活动记录"
        action-label="查看全部活动"
        icon="calendar-alt"
        tone="mist"
        to="/admin/activities"
      />
      <AdminStatCard
        label="待拷卡"
        :value="pendingCount"
        :note="pendingCount > 0 ? '还有活动素材未拷完' : '当前没有待办'"
        :action-label="pendingCount > 0 ? '点击处理拷卡进度' : '全部素材已归档'"
        icon="sd-card"
        tone="blush"
        to="/admin/activities"
        :highlight="pendingCount > 0"
      />
      <AdminStatCard
        label="设备型号"
        :value="equipmentCount"
        :note="`共 ${store.equipmentBrands.length} 个品牌`"
        :action-label="`共 ${store.equipmentBrands.length} 个品牌 · 去维护`"
        icon="camera"
        tone="butter"
        to="/admin/equipment"
      />
    </div>

    <!-- 主工作区：左侧日常动态 + 右侧清晰快捷入口 -->
    <div class="grid items-start gap-5 sm:gap-6 xl:grid-cols-[minmax(0,1.5fr)_minmax(290px,0.5fr)]">
      <div class="min-w-0 space-y-5 sm:space-y-6">
        <section class="admin-card overflow-hidden">
          <div class="flex items-center justify-between gap-3 border-b border-line/45 px-5 py-4">
            <div class="min-w-0">
              <h3 class="text-[15px] font-semibold text-ink">近期活动</h3>
              <p class="mt-0.5 text-[12px] text-faint">点击活动名称可查看前台详情</p>
            </div>
            <RouterLink
              to="/admin/activities"
              class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-mist/70 px-3 py-1.5 text-[12px] font-medium text-muted transition-colors hover:bg-pujiang/12 hover:text-apple-link"
            >
              全部活动
              <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5" aria-hidden="true" />
            </RouterLink>
          </div>

          <div v-if="activities.length === 0" class="px-5 py-12 text-center">
            <p class="text-[13px] font-medium text-muted">暂时还没有活动</p>
            <p class="mt-1 text-[12px] text-faint">点击右上角「全部活动」即可新建第一场拍摄活动。</p>
          </div>
          <template v-else>
            <div class="divide-y divide-line/40 md:hidden">
              <RouterLink
                v-for="activity in activities"
                :key="activity.id"
                :to="`/activities/${activity.id}`"
                class="block px-5 py-3.5 transition-colors hover:bg-mist/40"
              >
                <div class="flex items-start justify-between gap-2">
                  <span class="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">
                    {{ activity.name }}
                  </span>
                  <CopyStatusBadge :status="activity.copyStatus" compact class="shrink-0" />
                </div>
                <p class="mt-1.5 text-[12px] text-faint">
                  {{ formatDate(activity.date) }} · {{ activity.location || '未填地点' }} · {{ getActivityParticipantCount(activity) }} 人 · {{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张卡
                </p>
              </RouterLink>
            </div>

            <div class="hidden overflow-x-auto md:block">
              <table class="admin-table min-w-[600px]">
                <thead>
                  <tr>
                    <th>活动名称</th>
                    <th>日期</th>
                    <th>参与人数</th>
                    <th>卡片</th>
                    <th>拷卡状态</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="activity in activities" :key="activity.id">
                    <td>
                      <RouterLink :to="`/activities/${activity.id}`" class="font-medium text-ink transition-colors hover:text-apple-link">
                        {{ activity.name }}
                      </RouterLink>
                      <p class="mt-0.5 text-[11px] text-faint">{{ activity.location || '未填地点' }}</p>
                    </td>
                    <td class="whitespace-nowrap text-muted">{{ formatDate(activity.date) }}</td>
                    <td class="text-muted tabular-nums">{{ getActivityParticipantCount(activity) }} 人</td>
                    <td class="text-muted tabular-nums">{{ getActivityCardLabel(activity.historyCardCount, activity.storageCardIds.length) }} 张</td>
                    <td><CopyStatusBadge :status="activity.copyStatus" compact /></td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </section>

        <section class="admin-card overflow-hidden">
          <div class="flex items-center justify-between gap-3 border-b border-line/45 px-5 py-4">
            <div class="min-w-0">
              <h3 class="text-[15px] font-semibold text-ink">最新论坛帖子</h3>
              <p class="mt-0.5 text-[12px] text-faint">台员发布的最新作品与讨论</p>
            </div>
            <RouterLink
              to="/admin/notes"
              class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-mist/70 px-3 py-1.5 text-[12px] font-medium text-muted transition-colors hover:bg-pujiang/12 hover:text-apple-link"
            >
              管理帖子
              <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5" aria-hidden="true" />
            </RouterLink>
          </div>

          <div v-if="notes.length === 0" class="px-5 py-12 text-center">
            <p class="text-[13px] font-medium text-muted">暂时还没有帖子</p>
            <p class="mt-1 text-[12px] text-faint">台员发作品后会自动出现在这里。</p>
          </div>
          <div v-else class="divide-y divide-line/35">
            <RouterLink
              v-for="note in notes"
              :key="note.id"
              :to="`/share/${note.id}`"
              class="group flex items-center gap-3.5 px-5 py-3.5 transition-colors hover:bg-mist/40 sm:gap-4"
            >
              <img
                v-if="note.mediaType !== 'text' && note.poster"
                :src="note.poster"
                alt=""
                class="h-12 w-16 shrink-0 rounded-[10px] object-cover ring-1 ring-line/40"
                loading="lazy"
              />
              <span
                v-else
                class="inline-flex h-12 w-16 shrink-0 items-center justify-center rounded-[10px] bg-mist/80 text-apple-link"
              >
                <FontAwesomeIcon icon="feather-alt" class="h-4 w-4" aria-hidden="true" />
              </span>
              <div class="min-w-0 flex-1">
                <p class="line-clamp-1 text-[13px] font-medium text-ink transition-colors group-hover:text-apple-link">
                  {{ note.title }}
                </p>
                <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-faint">
                  <span>{{ store.members.find((member) => member.id === note.authorId)?.name ?? '已离台成员' }}</span>
                  <span aria-hidden="true">·</span>
                  <span>{{ note.category }}</span>
                  <span aria-hidden="true">·</span>
                  <span>{{ formatShortDate(note.publishedAt.slice(0, 10)) }}</span>
                </div>
              </div>
              <div class="hidden shrink-0 items-center gap-3 text-[11px] tabular-nums text-faint sm:flex">
                <span>{{ note.likeCount }} 赞</span>
                <span>{{ note.commentCount }} 评</span>
              </div>
            </RouterLink>
          </div>
        </section>
      </div>

      <!-- 右侧：明确的操作引导 -->
      <section class="admin-card p-5">
        <div class="mb-4">
          <h3 class="text-[15px] font-semibold text-ink">常用入口</h3>
          <p class="mt-0.5 text-[12px] text-faint">不知道点哪里时，从这里开始</p>
        </div>
        <div class="grid gap-2.5">
          <RouterLink
            v-for="link in quickLinks"
            :key="link.to"
            :to="link.to"
            class="group flex items-center gap-3 rounded-[13px] border border-line/45 bg-canvas/45 px-3.5 py-3 transition-all duration-150 hover:border-pujiang/35 hover:bg-mist/55"
          >
            <span
              class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] transition-transform duration-150 group-hover:scale-105"
              :class="link.tone"
            >
              <FontAwesomeIcon :icon="link.icon" class="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <span class="min-w-0 flex-1">
              <span class="block text-[13px] font-medium text-ink transition-colors group-hover:text-apple-link">
                {{ link.label }}
              </span>
              <span class="mt-0.5 block truncate text-[11px] text-faint">{{ link.description }}</span>
            </span>
            <FontAwesomeIcon
              icon="chevron-right"
              class="h-2.5 w-2.5 shrink-0 text-faint/60 transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-apple-link"
              aria-hidden="true"
            />
          </RouterLink>
        </div>
      </section>
    </div>

  </div>
</template>
