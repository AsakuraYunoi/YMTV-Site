<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import type { RoleId } from '../../types'
import { isRegisteredAccount } from '../../lib/constants'

type RoleTab = 'roles' | 'permissions'

usePageMeta(
  '角色与权限',
  '管理育明电视台 YMTV 后台角色与权限矩阵，区分超级管理员、电视台成员与游客。'
)

const store = useAppStore()
const toast = useToast()
const activeTab = ref<RoleTab>('roles')
const pendingMap = reactive<Record<string, boolean>>({})

const LOCKED_SUPER_ADMIN_PERMS = new Set(['admin.access', 'role.manage', 'member.manage'])

function isLocked(role: RoleId, permissionId: string) {
  return role === 'super_admin' && LOCKED_SUPER_ADMIN_PERMS.has(permissionId)
}

function pendingKey(role: RoleId, permissionId: string) {
  return `${role}:${permissionId}`
}

const tabItems = computed(() => [
  { id: 'roles' as const, label: '角色', count: store.roles.length },
  { id: 'permissions' as const, label: '权限矩阵', count: store.permissions.length }
])

const registeredMembers = computed(() => store.members.filter((member) => isRegisteredAccount(member)))

const groupedPermissions = computed(() => {
  const groups = new Map<string, typeof store.permissions>()
  store.permissions.forEach((permission) => {
    const list = groups.get(permission.group) ?? []
    list.push(permission)
    groups.set(permission.group, list)
  })
  return Array.from(groups.entries())
})

async function togglePermission(role: RoleId, permissionId: string) {
  if (isLocked(role, permissionId)) {
    toast.info('超级管理员必须保留后台核心权限')
    return
  }
  const key = pendingKey(role, permissionId)
  if (pendingMap[key]) return

  const previous = [...(store.rolePermissions[role] ?? [])]
  const next = previous.includes(permissionId)
    ? previous.filter((id) => id !== permissionId)
    : [...previous, permissionId]

  store.rolePermissions = {
    ...store.rolePermissions,
    [role]: next
  }
  pendingMap[key] = true
  try {
    await store.updateRolePermissions(role, next)
    toast.success('权限已即时更新')
  } catch (caught) {
    store.rolePermissions = {
      ...store.rolePermissions,
      [role]: previous
    }
    toast.error(caught instanceof Error ? caught.message : '权限更新失败。')
  } finally {
    delete pendingMap[key]
  }
}
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="ACCESS CONTROL"
      title="角色与权限"
      description="配置各角色可执行的操作范围；成员的具体角色请在「成员管理」中统一分配。"
    />

    <div>
      <AdminSegmentedTabs v-model="activeTab" :items="tabItems" />
    </div>

    <div v-if="activeTab === 'roles'" class="space-y-5">
      <div class="grid gap-4 md:grid-cols-3">
        <section
          v-for="role in store.roles"
          :key="role.id"
          class="admin-card flex h-full flex-col p-6"
        >
          <div class="flex items-start justify-between gap-4">
            <span
              class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-[12px]"
              :class="role.id === 'super_admin' ? 'bg-ink text-ink-inverse' : 'bg-canvas text-ink'"
            >
              <FontAwesomeIcon
                :icon="role.id === 'super_admin' ? 'user-shield' : role.id === 'guest' ? 'user' : 'users'"
                class="h-4 w-4"
              />
            </span>
            <span
              class="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
              :style="role.id === 'super_admin' ? 'background-color: var(--vue-emerald-soft); color: var(--vue-emerald);' : ''"
              :class="role.id === 'super_admin' ? '' : 'bg-canvas text-faint'"
            >
              {{ role.id === 'super_admin' ? '系统角色' : '默认角色' }}
            </span>
          </div>
          <h2 class="mt-4 text-[17px] font-medium text-ink">{{ role.name }}</h2>
          <p class="mt-1.5 flex-1 text-[13px] leading-6 text-faint">{{ role.description }}</p>
          <div class="mt-5 grid grid-cols-2 gap-4 border-t border-line pt-4">
            <div>
              <p class="text-[12px] text-faint">成员数量</p>
              <p class="mt-1 text-[24px] font-medium tabular-nums tracking-tight text-ink">
                {{ registeredMembers.filter((member) => member.role === role.id).length }}
              </p>
            </div>
            <div>
              <p class="text-[12px] text-faint">已启用权限</p>
              <p class="mt-1 text-[24px] font-medium tabular-nums tracking-tight text-ink">
                {{ (store.rolePermissions[role.id] ?? []).length }}
              </p>
            </div>
          </div>
          <button
            type="button"
            class="btn-secondary mt-5 w-fit !min-h-[34px] !rounded-full !px-3.5 !text-[12px]"
            @click="activeTab = 'permissions'"
          >
            配置权限矩阵
            <FontAwesomeIcon icon="arrow-right" class="h-2.5 w-2.5 text-faint" />
          </button>
        </section>
      </div>

      <div class="admin-card flex items-start gap-3.5 p-5">
        <span class="mt-0.5 inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[10px] bg-canvas text-ink">
          <FontAwesomeIcon icon="lock" class="h-3.5 w-3.5" />
        </span>
        <div class="min-w-0">
          <h2 class="text-[13px] font-medium text-ink">权限边界说明</h2>
          <p class="mt-1 text-[12px] leading-6 text-faint">
            电视台成员在前台仅维护本人的作品、设备与储存卡，不进入运营管理后台。超级管理员可管理全站数据；如需调整成员身份，请前往「成员管理」使用右上角的「指定管理员」。
          </p>
        </div>
      </div>
    </div>

    <section v-else class="admin-card overflow-hidden">
      <div class="border-b border-line px-5 py-4">
        <p class="text-[15px] font-medium text-ink">权限配置</p>
        <p class="mt-0.5 text-[12px] text-faint">开关状态会即时保存；超级管理员的三项核心管理权限（后台访问、角色管理、成员管理）已锁定防止误关。</p>
      </div>

      <!-- 移动端分组开关列表 -->
      <div class="divide-y divide-line md:hidden">
        <div v-for="[group, groupPermissions] in groupedPermissions" :key="group">
          <div class="bg-canvas/70 px-4 py-2 text-[11px] font-medium text-faint">{{ group }}</div>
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
                  class="flex items-center justify-between gap-2 rounded-[10px] border border-line bg-canvas/50 px-3 py-2"
                >
                  <span class="truncate text-[11px] text-muted">{{ role.name }}</span>
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="(store.rolePermissions[role.id] ?? []).includes(permission.id)"
                    :aria-label="`${role.name}：${permission.label}`"
                    :disabled="Boolean(pendingMap[pendingKey(role.id, permission.id)]) || isLocked(role.id, permission.id)"
                    :title="isLocked(role.id, permission.id) ? '核心管理权限已锁定' : undefined"
                    class="inline-flex h-6 w-10 shrink-0 items-center rounded-full p-0.5 transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-55"
                    :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'bg-[#40B883]' : 'bg-line'"
                    @click="togglePermission(role.id, permission.id)"
                  >
                    <span
                      class="flex h-5 w-5 items-center justify-center rounded-full bg-white shadow-sm transition-transform duration-200"
                      :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'translate-x-4 text-[#40B883]' : 'translate-x-0 text-transparent'"
                    >
                      <FontAwesomeIcon
                        :icon="isLocked(role.id, permission.id) ? 'lock' : 'check'"
                        class="h-2 w-2"
                      />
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
          <thead>
            <tr>
              <th class="w-[48%]">权限项</th>
              <th v-for="role in store.roles" :key="role.id" class="text-center">{{ role.name }}</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="[group, groupPermissions] in groupedPermissions" :key="group">
              <tr class="group-row"><td :colspan="store.roles.length + 1">{{ group }}</td></tr>
              <tr v-for="permission in groupPermissions" :key="permission.id">
                <td>
                  <p class="text-[13px] font-medium text-ink">{{ permission.label }}</p>
                  <p class="mt-0.5 font-mono text-[11px] text-faint">{{ permission.id }}</p>
                </td>
                <td v-for="role in store.roles" :key="role.id" class="text-center">
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="(store.rolePermissions[role.id] ?? []).includes(permission.id)"
                    :aria-label="`${role.name}：${permission.label}`"
                    :disabled="Boolean(pendingMap[pendingKey(role.id, permission.id)]) || isLocked(role.id, permission.id)"
                    :title="isLocked(role.id, permission.id) ? '核心管理权限已锁定' : undefined"
                    class="inline-flex h-6 w-10 items-center rounded-full p-0.5 transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-55"
                    :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'bg-[#40B883]' : 'bg-line'"
                    @click="togglePermission(role.id, permission.id)"
                  >
                    <span
                      class="flex h-5 w-5 items-center justify-center rounded-full bg-white shadow-sm transition-transform duration-200"
                      :class="(store.rolePermissions[role.id] ?? []).includes(permission.id) ? 'translate-x-4 text-[#40B883]' : 'translate-x-0 text-transparent'"
                    >
                      <FontAwesomeIcon
                        :icon="isLocked(role.id, permission.id) ? 'lock' : 'check'"
                        class="h-2 w-2"
                      />
                    </span>
                  </button>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
      </div>
      <div class="border-t border-line px-5 py-3 text-[12px] text-faint">权限配置会即时保存。超级管理员账号始终保留核心管理权限。</div>
    </section>
  </div>
</template>
