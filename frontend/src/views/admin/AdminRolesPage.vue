<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import type { RoleId } from '../../types'
import { isRegisteredAccount } from '../../lib/constants'

type RoleTab = 'roles' | 'permissions' | 'assignments'

usePageMeta(
  '角色与权限',
  '管理育明电视台 YMTV 后台角色、权限项与成员角色分配，区分超级管理员与电视台成员。'
)

const store = useAppStore()
const activeTab = ref<RoleTab>('roles')
const search = ref('')
const busy = ref(false)

const tabs: Array<{ id: RoleTab; label: string; mobileLabel: string; icon: string }> = [
  { id: 'roles', label: '角色', mobileLabel: '角色', icon: 'user-shield' },
  { id: 'permissions', label: '权限', mobileLabel: '权限', icon: 'key' },
  { id: 'assignments', label: '成员角色分配', mobileLabel: '角色分配', icon: 'users' }
]
const registeredMembers = computed(() => store.members.filter((member) => isRegisteredAccount(member)))
const adminCount = computed(
  () => registeredMembers.value.filter((member) => member.role === 'super_admin').length
)
const groupedPermissions = computed(() => {
  const groups = new Map<string, typeof store.permissions>()
  store.permissions.forEach((permission) => {
    const list = groups.get(permission.group) ?? []
    list.push(permission)
    groups.set(permission.group, list)
  })
  return Array.from(groups.entries())
})
const members = computed(() =>
  registeredMembers.value
    .filter((member) => {
      const keyword = search.value.trim().toLowerCase()
      return (
        !keyword ||
        member.name.toLowerCase().includes(keyword) ||
        member.direction.toLowerCase().includes(keyword) ||
        member.studentId.includes(keyword)
      )
    })
    .sort((a, b) => {
      if (a.role === b.role) return a.name.localeCompare(b.name, 'zh-CN')
      return a.role === 'super_admin' ? -1 : 1
    })
)

async function togglePermission(role: RoleId, permissionId: string) {
  const current = store.rolePermissions[role] ?? []
  const next = current.includes(permissionId)
    ? current.filter((id) => id !== permissionId)
    : [...current, permissionId]
  busy.value = true
  try {
    await store.updateRolePermissions(role, next)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '权限更新失败。')
  } finally {
    busy.value = false
  }
}

async function changeMemberRole(memberId: string, role: RoleId) {
  const target = store.members.find((member) => member.id === memberId)
  if (!target) return
  if (target.id === store.currentUser?.id) {
    window.alert('不能在这里修改当前登录账号的角色。')
    return
  }
  if (target.role === 'super_admin' && role !== 'super_admin' && adminCount.value <= 1) {
    window.alert('至少需要保留一位超级管理员。')
    return
  }
  busy.value = true
  try {
    await store.updateMemberRole(memberId, role)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '角色更新失败。')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="ACCESS CONTROL"
      title="角色与权限"
      description="前台成员仅能维护本人数据，超级管理员可以管理全站内容、成员与目录配置。"
    />

    <div class="mb-5 grid grid-cols-3 gap-1 rounded-card border border-line/80 bg-surface p-1.5 shadow-soft sm:inline-flex sm:items-center">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        type="button"
        class="inline-flex items-center justify-center gap-1.5 rounded-button px-2.5 py-2 text-[12px] font-medium transition duration-250 sm:px-4 sm:py-2.5"
        :class="activeTab === tab.id ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:bg-mist hover:text-pujiang'"
        @click="activeTab = tab.id"
      >
        <FontAwesomeIcon :icon="tab.icon" class="h-3 w-3 shrink-0" />
        <span class="sm:hidden">{{ tab.mobileLabel }}</span>
        <span class="hidden sm:inline">{{ tab.label }}</span>
      </button>
    </div>

    <div v-if="activeTab === 'roles'" class="space-y-5 sm:space-y-6">
      <div class="grid gap-4 lg:grid-cols-2">
        <section v-for="role in store.roles" :key="role.id" class="min-w-0 rounded-card border border-line/80 bg-surface p-5 shadow-soft sm:p-6" :class="role.id === 'super_admin' ? 'border-pujiang/20' : ''">
          <div class="flex items-start justify-between gap-4">
            <span class="inline-flex h-11 w-11 items-center justify-center rounded-card" :class="role.id === 'super_admin' ? 'bg-pujiang text-white' : 'bg-mist text-pujiang'">
              <FontAwesomeIcon :icon="role.id === 'super_admin' ? 'user-shield' : 'users'" class="h-4 w-4" />
            </span>
            <span class="rounded-full border border-line bg-canvas/60 px-2.5 py-1 text-[10px] font-medium text-faint">{{ role.id === 'super_admin' ? '系统角色' : '默认角色' }}</span>
          </div>
          <h2 class="mt-4 text-lg font-semibold text-ink">{{ role.name }}</h2>
          <p class="mt-2 min-h-[42px] text-xs leading-6 text-muted">{{ role.description }}</p>
          <div class="mt-5 grid grid-cols-2 gap-3 border-t border-line/70 pt-4">
            <div><p class="text-[10px] text-faint">成员数量</p><p class="mt-1 text-lg font-semibold tabular-nums text-ink">{{ registeredMembers.filter((member) => member.role === role.id).length }}</p></div>
            <div><p class="text-[10px] text-faint">已启用权限</p><p class="mt-1 text-lg font-semibold tabular-nums text-ink">{{ (store.rolePermissions[role.id] ?? []).length }}</p></div>
          </div>
          <button type="button" class="mt-5 inline-flex items-center gap-1.5 text-[12px] font-medium text-pujiang hover:gap-2.5" @click="activeTab = 'permissions'">查看权限配置 <FontAwesomeIcon icon="key" class="h-2.5 w-2.5" /></button>
        </section>
      </div>
      <div class="rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
        <div class="flex items-start gap-3">
          <span class="mt-0.5 inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-button bg-mist text-pujiang"><FontAwesomeIcon icon="lock" class="h-3 w-3" /></span>
          <div class="min-w-0"><h2 class="text-sm font-semibold text-ink">权限边界说明</h2><p class="mt-2 text-xs leading-6 text-muted">电视台成员在前台仅维护本人的作品、设备与储存卡，不进入运营管理后台。超级管理员可管理全站数据；系统始终要求至少保留一位超级管理员。</p></div>
        </div>
      </div>
    </div>

    <section v-else-if="activeTab === 'permissions'" class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="border-b border-line/80 px-4 py-4 sm:px-5"><p class="text-sm font-semibold text-ink">权限配置</p><p class="mt-1 text-[11px] leading-5 text-muted">权限开关会即时保存，用于区分不同角色可执行的操作。</p></div>

      <!-- 移动端分组开关列表 -->
      <div class="divide-y divide-line/80 md:hidden">
        <div v-for="[group, groupPermissions] in groupedPermissions" :key="group">
          <div class="bg-canvas/70 px-4 py-2 text-[11px] font-semibold text-muted">{{ group }}</div>
          <div class="divide-y divide-line/60">
            <div v-for="permission in groupPermissions" :key="permission.id" class="space-y-2.5 px-4 py-3.5">
              <div>
                <p class="text-[13px] font-medium text-ink">{{ permission.label }}</p>
                <p class="mt-0.5 font-mono text-[10px] text-faint">{{ permission.id }}</p>
              </div>
              <div class="grid grid-cols-2 gap-2">
                <div
                  v-for="role in store.roles"
                  :key="role.id"
                  class="flex items-center justify-between gap-2 rounded-button border border-line/70 bg-canvas/50 px-3 py-2"
                >
                  <span class="truncate text-[11px] text-muted">{{ role.name }}</span>
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="(store.rolePermissions[role.id] ?? []).includes(permission.id)"
                    :aria-label="`${role.name}：${permission.label}`"
                    :disabled="busy"
                    class="inline-flex h-6 w-10 shrink-0 items-center rounded-full p-0.5 transition duration-250 disabled:opacity-50"
                    :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'bg-pujiang' : 'bg-line'"
                    @click="togglePermission(role.id, permission.id)"
                  >
                    <span class="flex h-5 w-5 items-center justify-center rounded-full bg-white shadow-sm transition duration-250" :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'translate-x-4 text-pujiang' : 'translate-x-0 text-transparent'">
                      <FontAwesomeIcon icon="check" class="h-2 w-2" />
                    </span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- 桌面端表格 -->
      <div class="hidden overflow-x-auto md:block">
        <table class="admin-table min-w-[680px]">
          <thead><tr><th class="w-[48%]">权限项</th><th v-for="role in store.roles" :key="role.id" class="text-center">{{ role.name }}</th></tr></thead>
          <tbody>
            <template v-for="[group, groupPermissions] in groupedPermissions" :key="group">
              <tr class="group-row"><td :colspan="store.roles.length + 1">{{ group }}</td></tr>
              <tr v-for="permission in groupPermissions" :key="permission.id">
                <td><p class="text-xs text-ink">{{ permission.label }}</p><p class="mt-0.5 text-[9px] text-faint">{{ permission.id }}</p></td>
                <td v-for="role in store.roles" :key="role.id" class="text-center">
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="(store.rolePermissions[role.id] ?? []).includes(permission.id)"
                    :aria-label="`${role.name}：${permission.label}`"
                    :disabled="busy"
                    class="inline-flex h-6 w-10 items-center rounded-full p-0.5 transition duration-250 disabled:opacity-50"
                    :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'bg-pujiang' : 'bg-line'"
                    @click="togglePermission(role.id, permission.id)"
                  >
                    <span class="flex h-5 w-5 items-center justify-center rounded-full bg-white shadow-sm transition duration-250" :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'translate-x-4 text-pujiang' : 'translate-x-0 text-transparent'">
                      <FontAwesomeIcon icon="check" class="h-2 w-2" />
                    </span>
                  </button>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
      </div>
      <div class="border-t border-line/70 px-4 py-3 text-[11px] text-faint sm:px-5">权限配置会即时保存。超级管理员账号始终具备后台访问角色。</div>
    </section>

    <section v-else class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div><p class="text-sm font-semibold text-ink">成员角色分配</p><p class="mt-1 text-[11px] text-faint">当前共 {{ registeredMembers.length }} 位已注册成员</p></div>
        <div class="relative min-w-0 sm:w-64">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜索成员" aria-label="搜索成员" class="field-input py-2 pl-9 text-xs" />
        </div>
      </div>

      <!-- 移动端成员角色卡片 -->
      <div v-if="members.length > 0" class="divide-y divide-line/70 md:hidden">
        <div v-for="member in members" :key="member.id" class="space-y-3 px-4 py-4">
          <div class="flex items-center justify-between gap-3">
            <div class="flex min-w-0 items-center gap-3">
              <AvatarBadge :member="member" :size="34" />
              <div class="min-w-0">
                <p class="truncate text-[13px] font-semibold text-ink">
                  {{ member.name }}
                  <span v-if="member.id === store.currentUser?.id" class="ml-1 text-[10px] font-normal text-faint">当前账号</span>
                </p>
                <p class="mt-0.5 truncate font-mono text-[11px] text-faint">{{ member.studentId }} · {{ member.direction }} · {{ member.cohort }} 届</p>
              </div>
            </div>
            <span class="shrink-0 rounded-full px-2.5 py-0.5 text-[10px] font-medium" :class="member.role === 'super_admin' ? 'bg-pujiang text-white' : 'bg-mist text-pujiang'">
              {{ member.role === 'super_admin' ? '超级管理员' : '电视台成员' }}
            </span>
          </div>
          <select
            :value="member.role"
            :disabled="member.id === store.currentUser?.id || (member.role === 'super_admin' && adminCount <= 1) || busy"
            :aria-label="`分配${member.name}的角色`"
            class="field-input py-2 text-xs"
            @change="changeMemberRole(member.id, ($event.target as HTMLSelectElement).value as RoleId)"
          >
            <option value="member">电视台成员</option>
            <option value="super_admin">超级管理员</option>
          </select>
        </div>
      </div>

      <!-- 桌面端表格 -->
      <div v-if="members.length > 0" class="hidden overflow-x-auto md:block">
        <table class="admin-table min-w-[760px]">
          <thead><tr><th>成员</th><th>职位</th><th>届数</th><th>当前角色</th><th>角色分配</th></tr></thead>
          <tbody>
            <tr v-for="member in members" :key="member.id">
              <td>
                <div class="flex items-center gap-3">
                  <AvatarBadge :member="member" :size="32" />
                  <div><p class="text-xs font-medium text-ink">{{ member.name }}<span v-if="member.id === store.currentUser?.id" class="ml-2 text-[9px] text-faint">当前账号</span></p><p class="mt-0.5 font-mono text-[9px] text-faint">学籍号 {{ member.studentId }}</p></div>
                </div>
              </td>
              <td class="text-[11px] text-muted">{{ member.direction }}</td>
              <td class="text-[11px] text-muted">{{ member.cohort }} 届</td>
              <td><span class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[9px] font-medium" :class="member.role === 'super_admin' ? 'bg-pujiang text-white' : 'bg-mist text-pujiang'">{{ member.role === 'super_admin' ? '超级管理员' : '电视台成员' }}</span></td>
              <td>
                <select
                  :value="member.role"
                  :disabled="member.id === store.currentUser?.id || (member.role === 'super_admin' && adminCount <= 1) || busy"
                  :aria-label="`分配${member.name}的角色`"
                  class="rounded-label border border-line bg-surface px-2.5 py-1.5 text-[10px] text-muted focus:border-pujiang focus:outline-none disabled:cursor-not-allowed disabled:bg-canvas disabled:text-faint"
                  @change="changeMemberRole(member.id, ($event.target as HTMLSelectElement).value as RoleId)"
                >
                  <option value="member">电视台成员</option>
                  <option value="super_admin">超级管理员</option>
                </select>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <div v-if="members.length === 0" class="px-6 py-12 text-center text-xs text-faint">没有符合条件的成员</div>
      <div class="border-t border-line/70 px-4 py-3 text-[11px] text-faint sm:px-5">为保证后台可用，当前登录账号与最后一位超级管理员的角色不可在此处修改。</div>
    </section>
  </div>
</template>
