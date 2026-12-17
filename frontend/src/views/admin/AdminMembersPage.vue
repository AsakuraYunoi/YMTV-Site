<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useToast } from '../../composables/useToast'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AppModal from '../../components/AppModal.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import type { ApprovalStatus, RegistrationMode, RoleId } from '../../types'
import {
  MEMBER_POSITIONS,
  REGISTRATION_MODE_META,
  getMemberPositions
} from '../../lib/constants'

usePageMeta(
  '成员管理',
  '管理育明电视台 YMTV 台员资料、入台注册门槛、新成员审核、密码重置与账号角色。'
)

const store = useAppStore()
const toast = useToast()
const search = ref('')
const roleFilter = ref<'all' | RoleId | 'pending'>('all')
const busy = ref(false)
const assignModalOpen = ref(false)
const assignStudentId = ref('')
const assignSearch = ref('')
const assignError = ref('')
const regMode = ref<RegistrationMode>(store.registrationSettings.mode)
const inviteCode = ref(store.registrationSettings.inviteCode ?? 'YMTV2026')
const regSaving = ref(false)
const regMessage = ref('')

watch(
  () => store.registrationSettings,
  (val) => {
    regMode.value = val.mode
    if (val.inviteCode) inviteCode.value = val.inviteCode
  },
  { deep: true }
)

const allRegistered = computed(() =>
  store.members.filter((member) => member.isRegistered)
)
const approvedMembers = computed(() =>
  allRegistered.value.filter((member) => member.approvalStatus === 'approved')
)
const pendingMembers = computed(() =>
  allRegistered.value.filter((member) => member.approvalStatus === 'pending')
)
const adminMembers = computed(() =>
  approvedMembers.value
    .filter((member) => member.role === 'super_admin')
    .sort((a, b) => a.name.localeCompare(b.name, 'zh-CN'))
)
const candidateMembers = computed(() => {
  const kw = assignSearch.value.trim().toLowerCase()
  return approvedMembers.value
    .filter((member) => member.role !== 'super_admin')
    .filter(
      (member) =>
        !kw ||
        member.name.toLowerCase().includes(kw) ||
        member.studentId.includes(kw) ||
        member.direction.toLowerCase().includes(kw)
    )
    .sort((a, b) => a.name.localeCompare(b.name, 'zh-CN'))
})
const adminCount = computed(() => adminMembers.value.length)
const members = computed(() =>
  allRegistered.value
    .filter((member) => {
      const keyword = search.value.trim().toLowerCase()
      const matchesSearch =
        !keyword ||
        member.name.toLowerCase().includes(keyword) ||
        member.studentId.includes(keyword) ||
        member.direction.toLowerCase().includes(keyword)
      if (!matchesSearch) return false
      if (roleFilter.value === 'pending') return member.approvalStatus === 'pending'
      if (roleFilter.value === 'all') return true
      return member.role === roleFilter.value && member.approvalStatus === 'approved'
    })
    .sort((a, b) => {
      if (a.approvalStatus === 'pending' && b.approvalStatus !== 'pending') return -1
      if (b.approvalStatus === 'pending' && a.approvalStatus !== 'pending') return 1
      return a.name.localeCompare(b.name, 'zh-CN')
    })
)
const positionCoverage = computed(
  () =>
    new Set(
      approvedMembers.value.flatMap((member) =>
        getMemberPositions(member.direction).filter((item) => MEMBER_POSITIONS.includes(item))
      )
    ).size
)

async function saveRegSettings() {
  regSaving.value = true
  regMessage.value = ''
  try {
    await store.updateRegistrationSettings(
      regMode.value,
      regMode.value === 'invite' ? inviteCode.value.trim() : undefined
    )
    regMessage.value = '注册门槛配置已保存并立即生效。'
  } catch (caught) {
    regMessage.value = caught instanceof Error ? caught.message : '保存失败。'
  } finally {
    regSaving.value = false
  }
}

function openAssignModal() {
  assignStudentId.value = ''
  assignSearch.value = ''
  assignError.value = ''
  assignModalOpen.value = true
}

async function submitAssignByStudentId() {
  const sid = assignStudentId.value.trim()
  if (!/^\d{7}$/.test(sid)) {
    assignError.value = '请输入 7 位数字学籍号。'
    return
  }
  busy.value = true
  assignError.value = ''
  try {
    const res = await store.assignAdminByStudentId(sid)
    assignStudentId.value = ''
    toast.success(`已将「${res.name}」指定为超级管理员`)
  } catch (caught) {
    assignError.value = caught instanceof Error ? caught.message : '指定管理员失败。'
  } finally {
    busy.value = false
  }
}

async function changeRole(memberId: string, role: RoleId) {
  const member = store.members.find((item) => item.id === memberId)
  if (!member) return
  if (member.id === store.currentUser?.id && role !== 'super_admin') {
    toast.error('不能取消当前登录账号的管理员身份')
    return
  }
  if (member.role === 'super_admin' && role !== 'super_admin' && adminCount.value <= 1) {
    toast.error('至少需要保留一位超级管理员')
    return
  }
  const actionLabel = role === 'super_admin' ? `指定「${member.name}」为超级管理员` : `取消「${member.name}」的管理员身份`
  if (!window.confirm(`确认${actionLabel}吗？`)) return
  busy.value = true
  try {
    await store.updateMemberRole(memberId, role)
    toast.success(role === 'super_admin' ? `已指定「${member.name}」为超级管理员` : `已将「${member.name}」调整为电视台成员`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '角色更新失败。')
  } finally {
    busy.value = false
  }
}

async function changeApproval(memberId: string, status: ApprovalStatus) {
  busy.value = true
  try {
    await store.updateMemberApproval(memberId, status)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '审批操作失败。')
  } finally {
    busy.value = false
  }
}

async function handleResetPassword(memberId: string, memberName: string) {
  if (!window.confirm(`确认重置成员「${memberName}」的登录密码吗？重置后将生成一个临时密码，同时使该成员现有登录失效。`)) {
    return
  }
  busy.value = true
  try {
    const res = await store.resetMemberPassword(memberId)
    window.alert(`成员「${memberName}」的密码已重置。\n\n临时密码：${res.temporaryPassword}\n\n请线下告知该成员，并提醒其登录后在个人主页尽快修改密码。`)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '密码重置失败。')
  } finally {
    busy.value = false
  }
}

async function removeMember(memberId: string) {
  const member = store.members.find((item) => item.id === memberId)
  if (!member) return
  if (member.role === 'super_admin' && adminCount.value <= 1) {
    window.alert('至少需要保留一位超级管理员。')
    return
  }
  if (!window.confirm(`确认移除成员「${member.name}」吗？该成员发布的作品与相关互动也会一并移除。`)) return
  busy.value = true
  try {
    await store.removeMember(memberId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '成员移除失败。')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="MEMBER DIRECTORY"
      title="成员管理"
      description="管理前台注册成员、入台注册门槛、新成员审核与忘记密码后的临时密码重置。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openAssignModal">
          <FontAwesomeIcon icon="user-shield" class="h-3 w-3" />
          指定管理员
        </button>
        <RouterLink to="/admin/roles" class="btn-secondary"><FontAwesomeIcon icon="key" class="h-3 w-3" />角色与权限</RouterLink>
      </template>
    </AdminPageHeader>

    <div class="mb-5 grid grid-cols-2 gap-3 sm:grid-cols-4">
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="users" class="h-3 w-3 text-pujiang" />正式在册</div>
        <p class="mt-2 text-xl font-semibold text-ink">{{ approvedMembers.length }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="user-check" class="h-3 w-3 text-[var(--status-warn)]" />待审核申请</div>
        <p class="mt-2 text-xl font-semibold text-ink">{{ pendingMembers.length }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="user-shield" class="h-3 w-3 text-pujiang" />超级管理员</div>
        <p class="mt-2 text-xl font-semibold text-ink">{{ adminCount }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="user-plus" class="h-3 w-3 text-pujiang" />职位覆盖</div>
        <p class="mt-2 text-xl font-semibold text-ink">{{ positionCoverage }}</p>
      </div>
    </div>

    <!-- 入台注册门槛设置 -->
    <section class="mb-5 rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
      <div class="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div class="min-w-0">
          <p class="text-[9px] font-semibold tracking-[0.16em] text-faint">REGISTRATION GATE</p>
          <h2 class="mt-1 text-sm font-semibold text-ink">入台注册门槛设置</h2>
          <p class="mt-1 text-[12px] text-muted">{{ REGISTRATION_MODE_META[regMode]?.description }}</p>
        </div>
        <div class="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-end">
          <label class="block w-full sm:w-auto">
            <span class="mb-1.5 block text-[11px] font-medium text-faint">注册方式</span>
            <select v-model="regMode" class="field-input py-2 text-xs">
              <option value="open">自由注册</option>
              <option value="invite">邀请码注册</option>
              <option value="approval">管理员审核制</option>
            </select>
          </label>
          <label v-if="regMode === 'invite'" class="block w-full sm:w-auto">
            <span class="mb-1.5 block text-[11px] font-medium text-faint">当前入台邀请码</span>
            <input v-model="inviteCode" type="text" maxlength="32" placeholder="4-32 位字符" class="field-input w-full py-2 font-mono text-xs sm:w-44" />
          </label>
          <button type="button" class="btn-primary w-full justify-center py-2 text-xs sm:w-auto" :disabled="regSaving" @click="saveRegSettings">
            {{ regSaving ? '保存中…' : '保存设置' }}
          </button>
        </div>
      </div>
      <p v-if="regMessage" class="mt-3 text-[11px] text-pujiang">{{ regMessage }}</p>
    </section>

    <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜索姓名、职位或学籍号" aria-label="搜索成员" class="field-input py-2 pl-9 text-xs" />
        </div>
        <div class="flex flex-wrap items-center gap-1 rounded-button border border-line bg-canvas/60 p-1">
          <button
            v-for="filter in [
              { id: 'all', label: '全部' },
              { id: 'pending', label: `待审核 (${pendingMembers.length})` },
              { id: 'member', label: '成员' },
              { id: 'super_admin', label: '管理员' }
            ]"
            :key="filter.id"
            type="button"
            class="flex-1 whitespace-nowrap rounded-[7px] px-2.5 py-1.5 text-[11px] font-medium sm:flex-none sm:px-3"
            :class="roleFilter === filter.id ? 'bg-surface text-pujiang shadow-soft' : 'text-muted hover:text-ink'"
            @click="roleFilter = filter.id as 'all' | RoleId | 'pending'"
          >
            {{ filter.label }}
          </button>
        </div>
      </div>

      <!-- 移动端成员卡片列表 -->
      <div v-if="members.length > 0" class="divide-y divide-line/70 lg:hidden">
        <div v-for="member in members" :key="member.id" class="space-y-3 px-4 py-4">
          <div class="flex items-start justify-between gap-3">
            <div class="flex min-w-0 items-center gap-3">
              <AvatarBadge :member="member" :size="36" />
              <div class="min-w-0">
                <RouterLink :to="`/members/${member.id}`" class="block truncate text-[13px] font-semibold text-ink hover:text-pujiang">
                  {{ member.name }}
                  <span v-if="member.id === store.currentUser?.id" class="ml-1 text-[10px] font-normal text-faint">当前账号</span>
                </RouterLink>
                <p class="mt-0.5 truncate font-mono text-[11px] text-faint">
                  {{ member.studentId }} · {{ member.direction }} · {{ member.cohort }} 届
                </p>
              </div>
            </div>
            <span
              class="shrink-0 rounded-full px-2.5 py-0.5 text-[10px] font-medium"
              :class="
                member.approvalStatus === 'approved'
                  ? 'bg-mist text-pujiang'
                  : member.approvalStatus === 'pending'
                    ? 'bg-butter text-[var(--status-warn-text)]'
                    : 'bg-blush text-[var(--status-danger-text)]'
              "
            >
              {{ member.approvalStatus === 'approved' ? '正常' : member.approvalStatus === 'pending' ? '待审核' : '已拒绝' }}
            </span>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <span
              class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-medium"
              :class="member.role === 'super_admin' ? 'bg-pujiang text-white' : 'bg-canvas text-muted'"
            >
              {{ member.role === 'super_admin' ? '超级管理员' : '电视台成员' }}
            </span>
            <span class="text-[11px] text-faint">注册于 {{ new Date(member.createdAt).toLocaleDateString('zh-CN') }}</span>
          </div>

          <div class="flex flex-wrap items-center gap-2 pt-0.5">
            <template v-if="member.approvalStatus === 'pending'">
              <button
                type="button"
                class="rounded-button bg-pujiang px-3 py-1.5 text-[11px] font-medium text-white hover:bg-pujiang-light"
                :disabled="busy"
                @click="changeApproval(member.id, 'approved')"
              >
                通过
              </button>
              <button
                type="button"
                class="rounded-button border border-danger/30 bg-surface px-3 py-1.5 text-[11px] font-medium text-danger hover:bg-blush"
                :disabled="busy"
                @click="changeApproval(member.id, 'rejected')"
              >
                拒绝
              </button>
            </template>
            <button
              v-if="member.approvalStatus === 'approved' && member.role !== 'super_admin'"
              type="button"
              class="inline-flex h-8 items-center rounded-full border border-apple-link/40 px-3 text-[11px] font-medium text-apple-link hover:bg-pujiang hover:text-white disabled:opacity-40"
              :disabled="busy"
              @click="changeRole(member.id, 'super_admin')"
            >
              设为管理员
            </button>
            <button
              v-else-if="member.approvalStatus === 'approved' && member.role === 'super_admin' && member.id !== store.currentUser?.id && adminCount > 1"
              type="button"
              class="inline-flex h-8 items-center rounded-full border border-line px-3 text-[11px] text-faint hover:border-danger/40 hover:text-danger disabled:opacity-40"
              :disabled="busy"
              @click="changeRole(member.id, 'member')"
            >
              取消管理员
            </button>
            <button
              v-if="member.approvalStatus === 'approved'"
              type="button"
              class="inline-flex h-8 items-center gap-1 rounded-button border border-line bg-surface px-2.5 text-[11px] text-muted hover:border-pujiang/30 hover:text-pujiang"
              :disabled="busy"
              @click="handleResetPassword(member.id, member.name)"
            >
              <FontAwesomeIcon icon="key" class="h-2.5 w-2.5" />
              重置密码
            </button>
            <button
              type="button"
              :disabled="member.id === store.currentUser?.id || (member.role === 'super_admin' && adminCount <= 1) || busy"
              :aria-label="`移除${member.name}`"
              class="ml-auto inline-flex h-8 items-center gap-1 rounded-button px-2.5 text-[11px] text-faint hover:bg-blush hover:text-danger disabled:cursor-not-allowed disabled:opacity-30"
              @click="removeMember(member.id)"
            >
              <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
              移除
            </button>
          </div>
        </div>
      </div>

      <!-- 桌面端表格 -->
      <div v-if="members.length > 0" class="hidden overflow-x-auto lg:block">
        <table class="admin-table min-w-[960px]">
          <thead><tr><th>成员</th><th>职位 / 届数</th><th>学籍号</th><th>状态</th><th>账号角色</th><th class="text-right">操作</th></tr></thead>
          <tbody>
            <tr v-for="member in members" :key="member.id">
              <td>
                <div class="flex items-center gap-3">
                  <AvatarBadge :member="member" :size="34" />
                  <div class="min-w-0">
                    <RouterLink :to="`/members/${member.id}`" class="truncate text-xs font-medium text-ink hover:text-pujiang">
                      {{ member.name }}
                      <span v-if="member.id === store.currentUser?.id" class="ml-2 text-[9px] text-faint">当前账号</span>
                    </RouterLink>
                    <p class="mt-0.5 text-[10px] text-faint">{{ new Date(member.createdAt).toLocaleDateString('zh-CN') }}</p>
                  </div>
                </div>
              </td>
              <td class="whitespace-nowrap text-xs text-muted">{{ member.direction }} · {{ member.cohort }} 届</td>
              <td><p class="font-mono text-[11px] tracking-[0.08em] text-muted">{{ member.studentId }}</p></td>
              <td>
                <span
                  class="rounded-full px-2.5 py-1 text-[10px] font-medium"
                  :class="
                    member.approvalStatus === 'approved'
                      ? 'bg-mist text-pujiang'
                      : member.approvalStatus === 'pending'
                        ? 'bg-butter text-[var(--status-warn-text)]'
                        : 'bg-blush text-[var(--status-danger-text)]'
                  "
                >
                  {{ member.approvalStatus === 'approved' ? '正常' : member.approvalStatus === 'pending' ? '待审核' : '已拒绝' }}
                </span>
              </td>
              <td>
                <div class="flex items-center gap-2">
                  <span
                    class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                    :class="member.role === 'super_admin' ? 'bg-pujiang text-white' : 'bg-canvas text-muted'"
                  >
                    {{ member.role === 'super_admin' ? '超级管理员' : '电视台成员' }}
                  </span>
                  <button
                    v-if="member.approvalStatus === 'approved' && member.role !== 'super_admin'"
                    type="button"
                    class="inline-flex h-7 items-center rounded-full border border-apple-link/40 px-2.5 text-[11px] font-medium text-apple-link transition-colors hover:bg-pujiang hover:text-white disabled:opacity-40"
                    :disabled="busy"
                    @click="changeRole(member.id, 'super_admin')"
                  >
                    设为管理员
                  </button>
                  <button
                    v-else-if="member.approvalStatus === 'approved' && member.role === 'super_admin' && member.id !== store.currentUser?.id && adminCount > 1"
                    type="button"
                    class="inline-flex h-7 items-center rounded-full border border-line px-2.5 text-[11px] text-faint transition-colors hover:border-danger/40 hover:text-danger disabled:opacity-40"
                    :disabled="busy"
                    @click="changeRole(member.id, 'member')"
                  >
                    取消管理员
                  </button>
                </div>
              </td>
              <td>
                <div class="flex items-center justify-end gap-1.5">
                  <template v-if="member.approvalStatus === 'pending'">
                    <button
                      type="button"
                      class="rounded-button bg-pujiang px-2.5 py-1.5 text-[10px] font-medium text-white hover:bg-pujiang-light"
                      :disabled="busy"
                      @click="changeApproval(member.id, 'approved')"
                    >
                      通过
                    </button>
                    <button
                      type="button"
                      class="rounded-button border border-danger/30 bg-surface px-2.5 py-1.5 text-[10px] font-medium text-danger hover:bg-blush"
                      :disabled="busy"
                      @click="changeApproval(member.id, 'rejected')"
                    >
                      拒绝
                    </button>
                  </template>
                  <button
                    v-if="member.approvalStatus === 'approved'"
                    type="button"
                    :title="`重置${member.name}的密码`"
                    :aria-label="`重置${member.name}的密码`"
                    class="inline-flex h-8 items-center gap-1 rounded-button border border-line bg-surface px-2.5 text-[10px] text-muted hover:border-pujiang/30 hover:text-pujiang"
                    :disabled="busy"
                    @click="handleResetPassword(member.id, member.name)"
                  >
                    <FontAwesomeIcon icon="key" class="h-2.5 w-2.5" />
                    重置密码
                  </button>
                  <button
                    type="button"
                    :disabled="member.id === store.currentUser?.id || (member.role === 'super_admin' && adminCount <= 1) || busy"
                    :aria-label="`移除${member.name}`"
                    class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-blush hover:text-danger disabled:cursor-not-allowed disabled:opacity-30"
                    @click="removeMember(member.id)"
                  >
                    <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <div v-if="members.length === 0" class="px-6 py-12 text-center">
        <p class="text-xs text-muted">没有符合条件的已注册成员</p>
      </div>
      <div class="border-t border-line/70 px-5 py-3 text-[10px] text-faint">共 {{ members.length }} 位成员</div>
    </section>

    <!-- 指定管理员弹窗：支持输入 7 位学籍号直接指定，或从在册台员列表一键指定 / 取消 -->
    <AppModal
      :open="assignModalOpen"
      title="指定管理员"
      description="将已注册且审核通过的在册台员指定为超级管理员，共享全站运营管理权限。"
      width-class="max-w-xl"
      @close="assignModalOpen = false"
    >
      <div class="space-y-6">
        <form class="rounded-[var(--radius-md)] border border-line/70 bg-canvas p-4" @submit.prevent="submitAssignByStudentId">
          <p class="text-[12px] font-semibold text-ink">按学籍号快速指定</p>
          <div class="mt-2 flex flex-col gap-2 sm:flex-row">
            <input
              v-model="assignStudentId"
              type="text"
              inputmode="numeric"
              maxlength="7"
              placeholder="输入 7 位数字学籍号（如 2025227）"
              class="field-input flex-1 font-mono"
              @input="assignError = ''"
            />
            <button type="submit" class="btn-primary w-full shrink-0 justify-center sm:w-auto" :disabled="busy || !assignStudentId.trim()">
              立即指定
            </button>
          </div>
          <p v-if="assignError" class="mt-2 text-[12px] text-danger">{{ assignError }}</p>
        </form>

        <div>
          <div class="mb-2 flex items-center justify-between text-[12px]">
            <h3 class="font-semibold text-ink">当前管理员</h3>
            <span class="tabular-nums text-faint">{{ adminMembers.length }} 位</span>
          </div>
          <div class="space-y-2">
            <div
              v-for="admin in adminMembers"
              :key="admin.id"
              class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas p-3"
            >
              <div class="flex min-w-0 items-center gap-3">
                <AvatarBadge :member="admin" :size="32" />
                <div class="min-w-0">
                  <p class="truncate text-[13px] font-semibold text-ink">
                    {{ admin.name }}
                    <span v-if="admin.id === store.currentUser?.id" class="ml-1 text-[11px] font-normal text-faint">（当前账号）</span>
                  </p>
                  <p class="font-mono text-[11px] text-faint">{{ admin.studentId }} · {{ admin.cohort }} 届 · {{ admin.direction }}</p>
                </div>
              </div>
              <button
                v-if="admin.id !== store.currentUser?.id && adminCount > 1"
                type="button"
                class="btn-secondary min-h-[32px] px-3 text-[12px] hover:!border-danger/40 hover:!text-danger"
                :disabled="busy"
                @click="changeRole(admin.id, 'member')"
              >
                取消管理员
              </button>
              <span v-else class="text-[11px] text-faint">受保护</span>
            </div>
          </div>
        </div>

        <div>
          <div class="mb-2 flex flex-col gap-2 text-[12px] sm:flex-row sm:items-center sm:justify-between">
            <h3 class="font-semibold text-ink">从在册台员中选择</h3>
            <input
              v-model="assignSearch"
              type="search"
              placeholder="筛选姓名或学籍号"
              class="h-8 w-full rounded-full border border-line bg-surface px-3 text-[12px] text-ink placeholder:text-faint focus:border-pujiang focus:outline-none sm:w-44"
            />
          </div>
          <div v-if="candidateMembers.length > 0" class="max-h-56 space-y-2 overflow-y-auto pr-1">
            <div
              v-for="member in candidateMembers"
              :key="member.id"
              class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] border border-line/60 bg-surface p-3"
            >
              <div class="flex min-w-0 items-center gap-3">
                <AvatarBadge :member="member" :size="32" />
                <div class="min-w-0">
                  <p class="truncate text-[13px] font-semibold text-ink">{{ member.name }}</p>
                  <p class="font-mono text-[11px] text-faint">{{ member.studentId }} · {{ member.cohort }} 届 · {{ member.direction }}</p>
                </div>
              </div>
              <button
                type="button"
                class="btn-primary min-h-[32px] px-3 text-[12px]"
                :disabled="busy"
                @click="changeRole(member.id, 'super_admin')"
              >
                设为管理员
              </button>
            </div>
          </div>
          <p v-else class="rounded-[var(--radius-inner-in-xl-p4)] bg-canvas py-6 text-center text-[12px] text-faint">
            {{ assignSearch.trim() ? '没有匹配的普通台员' : '暂无其他可指定的在册台员' }}
          </p>
        </div>
      </div>
    </AppModal>
  </div>
</template>
