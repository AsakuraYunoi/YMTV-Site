<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useAppStore } from '../stores/app'
import AvatarBadge from '../components/AvatarBadge.vue'
import NoteCard from '../components/NoteCard.vue'
import ActivityCard from '../components/ActivityCard.vue'
import EmptyState from '../components/EmptyState.vue'
import { getMemberPositions } from '../lib/constants'
import type { PublicMemberProfile } from '../types'

const store = useAppStore()
const toast = useToast()
const route = useRoute()
const profile = ref<PublicMemberProfile | null>(null)
const loading = ref(true)
const notFound = ref(false)
const roleBusy = ref(false)
const activeTab = ref<'works' | 'activities' | 'equipment'>('works')

const canToggleAdmin = computed(() => {
  if (!store.isAdmin || !profile.value || !store.currentUser) return false
  const m = profile.value.member
  return m.id !== store.currentUser.id && m.isRegistered && m.approvalStatus === 'approved'
})

async function handleToggleAdmin() {
  if (!profile.value || roleBusy.value) return
  const target = profile.value.member
  const nextRole = target.role === 'super_admin' ? 'member' : 'super_admin'
  const label = nextRole === 'super_admin' ? `将「${target.name}」指定为超级管理员` : `取消「${target.name}」的超级管理员身份`
  if (!window.confirm(`确认${label}吗？`)) return
  roleBusy.value = true
  try {
    await store.updateMemberRole(target.id, nextRole)
    profile.value.member.role = nextRole
    toast.success(nextRole === 'super_admin' ? `已指定「${target.name}」为超级管理员` : `已取消「${target.name}」的管理员身份`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '角色更新失败')
  } finally {
    roleBusy.value = false
  }
}

usePageMeta(
  () => (profile.value ? `${profile.value.member.name} 的主页` : '台员主页'),
  () => (profile.value ? `查看育明电视台成员 ${profile.value.member.name} 的作品、活动与设备登记。` : '育明电视台台员公开主页。')
)

const sortedMemberNotes = computed(() => {
  if (!profile.value) return []
  return [...profile.value.notes].sort((a, b) => {
    if (a.isPinned !== b.isPinned) return a.isPinned ? -1 : 1
    return new Date(b.publishedAt).getTime() - new Date(a.publishedAt).getTime()
  })
})

const modelMap = computed(() => {
  const map = new Map<string, { brand: string; category: string; model: string }>()
  store.equipmentBrands.forEach((brand) => {
    brand.categories.forEach((category) => {
      category.models.forEach((model) => {
        map.set(model.id, { brand: brand.name, category: category.name, model: model.name })
      })
    })
  })
  return map
})

async function loadProfile() {
  const memberId = String(route.params.memberId ?? '')
  if (!memberId) {
    notFound.value = true
    loading.value = false
    return
  }
  loading.value = true
  notFound.value = false
  try {
    profile.value = await store.fetchMemberProfile(memberId)
  } catch {
    profile.value = null
    notFound.value = true
  } finally {
    loading.value = false
  }
}

watch(() => route.params.memberId, () => void loadProfile(), { immediate: true })
</script>

<template>
  <div v-if="loading" class="page-shell py-16 text-center text-[13px] text-faint">正在加载台员主页…</div>
  <div v-else-if="notFound || !profile" class="page-shell py-16">
    <EmptyState
      icon="user-friends"
      title="没有找到该台员"
      description="该成员账号可能不存在或尚未通过审核。"
      action-label="返回交流论坛"
      action-to="/share"
    />
  </div>
  <div v-else class="page-shell pt-6">
    <RouterLink to="/share" class="btn-ghost -ml-2 text-[13px]">
      <FontAwesomeIcon icon="arrow-left" class="h-3 w-3" />
      返回论坛
    </RouterLink>

    <section class="mt-4 overflow-hidden rounded-card border border-line bg-surface shadow-soft">
      <div
        v-if="profile.member.banner"
        class="relative h-[120px] w-full overflow-hidden bg-black sm:h-[156px]"
      >
        <img
          :src="profile.member.banner"
          :alt="`${profile.member.name} 的空间头图`"
          class="h-full w-full object-cover"
        />
        <div class="pointer-events-none absolute inset-0 bg-black/25" aria-hidden="true" />
      </div>
      <div class="p-6 sm:p-7">
      <div class="flex flex-col gap-5 sm:flex-row sm:items-center">
        <AvatarBadge :member="profile.member" :size="76" class-name="shrink-0" />
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <h1 class="text-[22px] font-semibold tracking-tight text-ink">{{ profile.member.name }}</h1>
            <span class="rounded-label bg-mist px-2 py-0.5 text-[11px] font-medium text-muted">
              {{ profile.member.cohort }} 届
            </span>
            <span
              v-if="profile.member.role === 'super_admin'"
              class="rounded-label bg-pujiang/10 px-2 py-0.5 text-[11px] font-medium text-pujiang"
            >
              超级管理员
            </span>
          </div>
          <div class="mt-1.5 flex flex-wrap gap-1.5 text-[12px] text-faint">
            <span v-for="pos in getMemberPositions(profile.member.direction)" :key="pos">{{ pos }}</span>
          </div>
          <p class="mt-2.5 max-w-2xl text-[13px] leading-6 text-muted">
            {{ profile.member.bio || '这位台员还没有写下个人简介。' }}
          </p>
        </div>
        <div class="flex shrink-0 flex-wrap items-center gap-2 self-start">
          <button
            v-if="canToggleAdmin"
            type="button"
            :class="profile.member.role === 'super_admin' ? 'btn-secondary' : 'btn-primary'"
            :disabled="roleBusy"
            @click="handleToggleAdmin"
          >
            <FontAwesomeIcon icon="user-shield" class="h-3.5 w-3.5" aria-hidden="true" />
            {{ profile.member.role === 'super_admin' ? '取消管理员' : '指定为管理员' }}
          </button>
          <RouterLink
            v-if="store.currentUser?.id === profile.member.id"
            to="/profile"
            class="btn-secondary"
          >
            编辑我的资料
          </RouterLink>
        </div>
      </div>

      <div class="mt-5 flex flex-wrap items-center gap-6 border-t border-line pt-4 text-[13px]">
        <span><strong class="font-semibold tabular-nums text-ink">{{ profile.notes.length }}</strong> <span class="text-faint">篇主题</span></span>
        <span><strong class="font-semibold tabular-nums text-ink">{{ profile.totalLikesReceived }}</strong> <span class="text-faint">次获赞</span></span>
        <span><strong class="font-semibold tabular-nums text-ink">{{ profile.activities.length }}</strong> <span class="text-faint">场活动</span></span>
        <span><strong class="font-semibold tabular-nums text-ink">{{ profile.member.equipmentModelIds.length }}</strong> <span class="text-faint">台设备</span></span>
      </div>
      </div>
    </section>

    <div class="mt-6 flex items-center gap-1 border-b border-line">
      <button
        v-for="tab in [
          { id: 'works', label: '发布主题', count: profile.notes.length },
          { id: 'activities', label: '参与活动', count: profile.activities.length },
          { id: 'equipment', label: '登记设备', count: profile.member.equipmentModelIds.length }
        ]"
        :key="tab.id"
        type="button"
        class="relative inline-flex items-center gap-1.5 px-4 py-2.5 text-[13px] font-medium transition-colors"
        :class="activeTab === tab.id ? 'text-ink' : 'text-faint hover:text-ink'"
        @click="activeTab = tab.id as 'works' | 'activities' | 'equipment'"
      >
        {{ tab.label }}
        <span class="text-[11px] tabular-nums text-faint">{{ tab.count }}</span>
        <span v-if="activeTab === tab.id" class="absolute inset-x-3 -bottom-px h-0.5 bg-pujiang" />
      </button>
    </div>

    <div class="mt-5">
      <div v-if="activeTab === 'works'">
        <div v-if="sortedMemberNotes.length > 0" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          <div v-for="note in sortedMemberNotes" :key="note.id" class="relative">
            <span
              v-if="note.isPinned"
              class="absolute left-3 top-3 z-10 inline-flex items-center gap-1 rounded-full bg-pujiang px-2.5 py-0.5 text-[11px] font-medium text-white shadow-soft"
            >
              <FontAwesomeIcon icon="thumbtack" class="h-2.5 w-2.5" aria-hidden="true" />
              主页置顶
            </span>
            <NoteCard :note="note" :author="profile.member" />
          </div>
        </div>
        <div v-else class="rounded-card border border-line bg-surface py-12 text-center text-[13px] text-faint">
          还没有公开发布的主题
        </div>
      </div>

      <div v-else-if="activeTab === 'activities'">
        <div v-if="profile.activities.length > 0" class="grid gap-4 md:grid-cols-2">
          <ActivityCard v-for="act in profile.activities" :key="act.id" :activity="act" />
        </div>
        <div v-else class="rounded-card border border-line bg-surface py-12 text-center text-[13px] text-faint">
          还没有参与活动记录
        </div>
      </div>

      <div v-else>
        <div v-if="profile.member.equipmentModelIds.length > 0" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          <article
            v-for="id in profile.member.equipmentModelIds"
            :key="id"
            class="rounded-card border border-line bg-surface p-4 shadow-soft"
          >
            <template v-if="modelMap.get(id)">
              <p class="text-[11px] text-faint">
                {{ modelMap.get(id)?.brand }} · {{ modelMap.get(id)?.category }}
              </p>
              <p class="mt-1 truncate text-[14px] font-semibold text-ink">
                {{ modelMap.get(id)?.model }}
              </p>
            </template>
            <template v-else>
              <p class="text-[11px] text-faint">未收录设备</p>
              <p class="mt-1 truncate text-[14px] font-semibold text-muted">
                该型号已从器材目录移除
              </p>
            </template>
          </article>
        </div>
        <div v-else class="rounded-card border border-line bg-surface py-12 text-center text-[13px] text-faint">
          还没有登记个人拍摄设备
        </div>
      </div>
    </div>
  </div>
</template>
