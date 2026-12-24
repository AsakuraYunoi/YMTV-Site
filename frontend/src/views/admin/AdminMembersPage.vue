<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from '@animate-ui/vue/primitives/reka-ui/popover'
import { usePageMeta } from '../../composables/usePageMeta'
import { useToast } from '../../composables/useToast'
import { useUserPreferences } from '../../composables/useUserPreferences'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSelect from '../../components/admin/AdminSelect.vue'
import AdminCheckbox from '../../components/admin/AdminCheckbox.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import AppModal from '../../components/AppModal.vue'
import AvatarBadge from '../../components/AvatarBadge.vue'
import type {
  ApprovalStatus,
  Member,
  RegistrationMode,
  RoleId,
  YunoPassAdminStatus,
  YunoPassAdminUser
} from '../../types'
import {
  MEMBER_POSITIONS,
  REGISTRATION_MODE_META,
  getMemberPositions
} from '../../lib/constants'

usePageMeta(
  '成员管理',
  '统一管理育明电视台 YMTV 成员资料、登录账号与入台注册方式。'
)

const store = useAppStore()
const toast = useToast()
const { prefsVersion, getUserPreference, setUserPreference } = useUserPreferences()

// 通用状态
const search = ref('')
const roleFilter = ref<'all' | RoleId | 'pending'>('all')
const busy = ref(false)

// 统一字段筛选（聚合站内成员与登录账号全部字段）
type UnifiedColumnKey =
  | 'member'
  | 'student_id'
  | 'cohort_direction'
  | 'uid'
  | 'username'
  | 'email'
  | 'email_verified'
  | 'has_password'
  | 'connected_apps'
  | 'approval_status'
  | 'role'
  | 'bio'
  | 'equipment_model_ids'
  | 'avatar_url'
  | 'banner_url'
  | 'id'
  | 'yunopass_id'
  | 'created_at'
  | 'updated_at'

interface ColumnDef {
  key: UnifiedColumnKey
  label: string
  defaultVisible: boolean
}

const UNIFIED_COLUMNS: ColumnDef[] = [
  { key: 'member', label: '成员（头像/姓名）', defaultVisible: true },
  { key: 'student_id', label: '学籍号', defaultVisible: true },
  { key: 'cohort_direction', label: '职位 / 届数', defaultVisible: true },
  { key: 'uid', label: 'UID', defaultVisible: true },
  { key: 'username', label: '用户名 (@handle)', defaultVisible: false },
  { key: 'email', label: '邮箱', defaultVisible: true },
  { key: 'email_verified', label: '邮箱验证', defaultVisible: false },
  { key: 'has_password', label: '密码状态', defaultVisible: false },
  { key: 'connected_apps', label: '已连接应用', defaultVisible: false },
  { key: 'approval_status', label: '状态', defaultVisible: true },
  { key: 'role', label: '角色', defaultVisible: true },
  { key: 'bio', label: '个人简介', defaultVisible: false },
  { key: 'equipment_model_ids', label: '登记器材', defaultVisible: false },
  { key: 'avatar_url', label: '头像链接', defaultVisible: false },
  { key: 'banner_url', label: '头图链接', defaultVisible: false },
  { key: 'id', label: '本地 ID', defaultVisible: false },
  { key: 'yunopass_id', label: '账号 ID', defaultVisible: false },
  { key: 'created_at', label: '加入时间', defaultVisible: false },
  { key: 'updated_at', label: '更新时间', defaultVisible: false }
]

const COLS_PREF_KEY = 'membersColumns'

function loadColumns(): UnifiedColumnKey[] {
  const parsed = getUserPreference<UnifiedColumnKey[]>(COLS_PREF_KEY)
  if (Array.isArray(parsed)) {
    const valid = new Set(UNIFIED_COLUMNS.map((c) => c.key))
    const filtered = parsed.filter((k) => valid.has(k))
    if (filtered.length > 0) return filtered
  }
  return UNIFIED_COLUMNS.filter((c) => c.defaultVisible).map((c) => c.key)
}

function saveColumns(cols: UnifiedColumnKey[]) {
  setUserPreference(COLS_PREF_KEY, [...cols])
}

const visibleCols = ref<UnifiedColumnKey[]>(loadColumns())
const showColPicker = ref(false)

watch(prefsVersion, () => {
  visibleCols.value = loadColumns()
})

function isCol(key: UnifiedColumnKey) {
  return visibleCols.value.includes(key)
}
function toggleCol(key: UnifiedColumnKey) {
  const idx = visibleCols.value.indexOf(key)
  if (idx >= 0) {
    if (visibleCols.value.length <= 1) {
      toast.error('至少保留一列')
      return
    }
    visibleCols.value.splice(idx, 1)
  } else {
    visibleCols.value.push(key)
  }
  saveColumns(visibleCols.value)
}
function selectAllCols() {
  visibleCols.value = UNIFIED_COLUMNS.map((c) => c.key)
  saveColumns(visibleCols.value)
}
function resetCols() {
  visibleCols.value = UNIFIED_COLUMNS.filter((c) => c.defaultVisible).map((c) => c.key)
  saveColumns(visibleCols.value)
}

// 统一行数据结构
interface UnifiedRow {
  rowKey: string
  member: Member | null
  ypUser: YunoPassAdminUser | null
  displayName: string
  uid: number | null
  username: string
  email: string
  emailVerified: boolean
  avatarUrl: string
  bannerUrl: string
  createdAt: string
  updatedAt: string
}

// 指定管理员
const assignModalOpen = ref(false)
const assignStudentId = ref('')
const assignSearch = ref('')
const assignError = ref('')

// 注册门槛
const regMode = ref<RegistrationMode>(store.registrationSettings.mode)
const inviteCodesText = ref(
  (store.registrationSettings.inviteCodes?.length
    ? store.registrationSettings.inviteCodes
    : [store.registrationSettings.inviteCode ?? 'YMTV2026']
  )
    .filter(Boolean)
    .join('\n')
)
const regSaving = ref(false)
const regMessage = ref('')

// 登录账号管理接口状态与列表
const ypStatus = ref<YunoPassAdminStatus | null>(null)
const ypStatusLoading = ref(false)
const ypUsers = ref<YunoPassAdminUser[]>([])
const ypUsersLoading = ref(false)
const brokenYpAvatars = ref<Record<string, boolean>>({})

// 统一编辑成员弹窗（不再拆分成两个卡片和两个保存按钮）
const editModalOpen = ref(false)
const editingMember = ref<Member | null>(null)
const editingStandaloneYp = ref<YunoPassAdminUser | null>(null)
const editLoading = ref(false)
const editSaving = ref(false)
const editError = ref('')
const editForm = ref({
  name: '',
  studentId: '',
  cohort: 2026,
  direction: '摄影摄像',
  bio: '',
  username: '',
  nickname: '',
  email: '',
  password: '',
  emailVerified: false
})

// 新增账号弹窗
const createModalOpen = ref(false)
const createForm = ref({
  username: '',
  email: '',
  nickname: '',
  password: '',
  emailVerified: false
})
const createSaving = ref(false)
const createError = ref('')

watch(
  () => store.registrationSettings,
  (val) => {
    regMode.value = val.mode
    if (val.inviteCodes && val.inviteCodes.length > 0) {
      inviteCodesText.value = val.inviteCodes.join('\n')
    } else if (val.inviteCode) {
      inviteCodesText.value = val.inviteCode
    }
  },
  { deep: true }
)

onMounted(async () => {
  await loadYunoPassStatus()
  if (ypStatus.value?.connected) {
    await loadYunoPassUsers()
  }
})

function safeMediaUrl(raw?: string | null): string {
  const s = (raw || '').trim()
  if (!s) return ''
  const lower = s.toLowerCase()
  if (lower.startsWith('https://') || lower.startsWith('http://')) return s
  if (s.startsWith('/') && !s.startsWith('//')) return s
  return ''
}

function shortUrlLabel(url?: string | null): string {
  if (!url) return ''
  try {
    const u = new URL(url)
    const parts = u.pathname.split('/').filter(Boolean)
    const tail = parts[parts.length - 1] || u.pathname
    return `${u.hostname}/…/${tail}`
  } catch {
    return url.length > 26 ? `${url.slice(0, 26)}…` : url
  }
}

function formatDateTime(iso?: string): string {
  if (!iso) return '—'
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false
  })
}

async function copyText(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.success(`已复制${label}`)
  } catch {
    toast.error(`没能复制${label}，可以手动选中复制`)
  }
}

function onYpAvatarError(id: string) {
  brokenYpAvatars.value[id] = true
}

const allRegistered = computed(() => store.members.filter((member) => member.isRegistered))
const approvedMembers = computed(() =>
  allRegistered.value.filter((member) => member.approvalStatus === 'approved')
)
const pendingMembers = computed(() =>
  allRegistered.value.filter(
    (member) => member.approvalStatus === 'pending' || member.staffApplicationStatus === 'pending'
  )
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
const boundCount = computed(() => allRegistered.value.filter((m) => Boolean(m.yunopassId)).length)
const positionCoverage = computed(
  () =>
    new Set(
      approvedMembers.value.flatMap((member) =>
        getMemberPositions(member.direction).filter((item) => MEMBER_POSITIONS.includes(item))
      )
    ).size
)

const ypById = computed(() => {
  const map = new Map<string, YunoPassAdminUser>()
  for (const u of ypUsers.value) map.set(u.id, u)
  return map
})

const unifiedRows = computed<UnifiedRow[]>(() => {
  const linkedYpIds = new Set<string>()
  const list: UnifiedRow[] = allRegistered.value.map((member) => {
    const ypUser = member.yunopassId ? ypById.value.get(member.yunopassId) ?? null : null
    if (ypUser) linkedYpIds.add(ypUser.id)
    return {
      rowKey: `m-${member.id}`,
      member,
      ypUser,
      displayName: member.name,
      uid: ypUser?.uid ?? member.yunopassUid ?? null,
      username: ypUser?.username ?? '',
      email: ypUser?.email ?? member.email ?? '',
      emailVerified: ypUser ? ypUser.email_verified : Boolean(member.emailVerified),
      avatarUrl: ypUser?.avatar_url || member.avatar || '',
      bannerUrl: ypUser?.banner_url || member.banner || '',
      createdAt: member.createdAt || ypUser?.created_at || '',
      updatedAt: ypUser?.updated_at || ''
    }
  })

  for (const u of ypUsers.value) {
    if (linkedYpIds.has(u.id)) continue
    list.push({
      rowKey: `yp-${u.id}`,
      member: null,
      ypUser: u,
      displayName: u.nickname || u.username || u.email,
      uid: u.uid,
      username: u.username,
      email: u.email,
      emailVerified: u.email_verified,
      avatarUrl: u.avatar_url || '',
      bannerUrl: u.banner_url || '',
      createdAt: u.created_at || '',
      updatedAt: u.updated_at || ''
    })
  }

  return list
})

const filteredRows = computed(() => {
  const keyword = search.value.trim().toLowerCase()
  return unifiedRows.value
    .filter((row) => {
      const m = row.member
      const matchesSearch =
        !keyword ||
        row.displayName.toLowerCase().includes(keyword) ||
        (m?.studentId ?? '').includes(keyword) ||
        (m?.direction ?? '').toLowerCase().includes(keyword) ||
        row.email.toLowerCase().includes(keyword) ||
        row.username.toLowerCase().includes(keyword) ||
        String(row.uid ?? '').includes(keyword) ||
        (m?.id ?? '').toLowerCase().includes(keyword) ||
        (row.ypUser?.id ?? '').toLowerCase().includes(keyword)
      if (!matchesSearch) return false
      if (roleFilter.value === 'all') return true
      if (!m) return false
      if (roleFilter.value === 'pending') {
        return m.approvalStatus === 'pending' || m.staffApplicationStatus === 'pending'
      }
      return m.role === roleFilter.value && m.approvalStatus === 'approved'
    })
    .sort((a, b) => {
      const aPending = a.member?.approvalStatus === 'pending' ? 0 : 1
      const bPending = b.member?.approvalStatus === 'pending' ? 0 : 1
      if (aPending !== bPending) return aPending - bPending
      const aMember = a.member ? 0 : 1
      const bMember = b.member ? 0 : 1
      if (aMember !== bMember) return aMember - bMember
      return (a.uid ?? 999999999) - (b.uid ?? 999999999)
    })
})

async function loadYunoPassStatus() {
  ypStatusLoading.value = true
  try {
    ypStatus.value = await store.fetchYunoPassAdminStatus()
  } catch (caught) {
    ypStatus.value = {
      configured: false,
      connected: false,
      baseUrl: store.yunopassConfig.baseUrl,
      clientId: store.yunopassConfig.clientId,
      poolId: store.yunopassConfig.poolId,
      error: caught instanceof Error ? caught.message : '连不上 YunoPass'
    }
  } finally {
    ypStatusLoading.value = false
  }
}

async function loadYunoPassUsers() {
  if (!ypStatus.value?.connected) return
  ypUsersLoading.value = true
  try {
    const res = await store.fetchYunoPassUsers(undefined, 1, 200)
    ypUsers.value = res.users ?? []
    brokenYpAvatars.value = {}
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '同步登录账号失败。')
  } finally {
    ypUsersLoading.value = false
  }
}

async function refreshAll() {
  await loadYunoPassStatus()
  if (ypStatus.value?.connected) {
    await loadYunoPassUsers()
  }
}

async function saveRegSettings() {
  regSaving.value = true
  regMessage.value = ''
  try {
    const parsedCodes = inviteCodesText.value
      .split(/[\n,，;；]+/)
      .map((s) => s.trim())
      .filter(Boolean)
    await store.updateRegistrationSettings(regMode.value, parsedCodes[0] || undefined, parsedCodes)
    regMessage.value = `已保存（当前 ${parsedCodes.length} 个邀请码）。申请台员时填任意一个都能直接通过。`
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
    assignError.value = '学籍号要填 7 位数字。'
    return
  }
  busy.value = true
  assignError.value = ''
  try {
    const res = await store.assignAdminByStudentId(sid)
    assignStudentId.value = ''
    toast.success(`已把「${res.name}」设为管理员`)
  } catch (caught) {
    assignError.value = caught instanceof Error ? caught.message : '没能设为管理员。'
  } finally {
    busy.value = false
  }
}

async function openEditRow(row: UnifiedRow) {
  editingMember.value = row.member
  editingStandaloneYp.value = row.member ? null : row.ypUser
  editError.value = ''
  editForm.value = {
    name: row.member?.name ?? '',
    studentId: row.member?.studentId ?? '',
    cohort: row.member?.cohort ?? 2026,
    direction: row.member?.direction ?? '摄影摄像',
    bio: row.member?.bio ?? '',
    username: row.ypUser?.username ?? row.member?.studentId ?? '',
    nickname: row.ypUser?.nickname ?? row.member?.name ?? '',
    email: row.ypUser?.email ?? row.member?.email ?? '',
    password: '',
    emailVerified: row.ypUser ? row.ypUser.email_verified : Boolean(row.member?.emailVerified)
  }
  editModalOpen.value = true

  if (row.member?.yunopassId && ypStatus.value?.connected) {
    editLoading.value = true
    try {
      const detail = await store.fetchYunoPassUser(row.member.yunopassId)
      editForm.value.username = detail.username
      editForm.value.nickname = detail.nickname
      editForm.value.email = detail.email
      editForm.value.emailVerified = detail.email_verified
    } catch (caught) {
      editError.value = caught instanceof Error ? caught.message : '没拉到完整账号资料。'
    } finally {
      editLoading.value = false
    }
  }
}

async function saveUnifiedEdit() {
  editSaving.value = true
  editError.value = ''
  try {
    if (editingMember.value) {
      const member = editingMember.value
      await store.updateMemberProfileAdmin(member.id, {
        name: editForm.value.name.trim(),
        studentId: editForm.value.studentId.trim(),
        cohort: Number(editForm.value.cohort),
        direction: editForm.value.direction.trim(),
        bio: editForm.value.bio.trim()
      })

      if (ypStatus.value?.connected) {
        if (member.yunopassId) {
          await store.updateYunoPassUser(member.yunopassId, {
            username: editForm.value.username.trim(),
            email: editForm.value.email.trim(),
            nickname: editForm.value.nickname.trim(),
            emailVerified: editForm.value.emailVerified,
            ...(editForm.value.password ? { password: editForm.value.password } : {})
          })
        } else if (editForm.value.email.trim()) {
          await store.createYunoPassUser({
            email: editForm.value.email.trim(),
            nickname: editForm.value.nickname.trim() || editForm.value.name.trim(),
            username: editForm.value.username.trim() || undefined,
            password: editForm.value.password || undefined,
            emailVerified: editForm.value.emailVerified,
            bindMemberId: member.id
          })
        }
        await loadYunoPassUsers()
      }
      toast.success(`已保存「${editForm.value.name.trim()}」的资料`)
    } else if (editingStandaloneYp.value) {
      if (!editForm.value.email.trim()) {
        editError.value = '邮箱不能为空。'
        editSaving.value = false
        return
      }
      await store.updateYunoPassUser(editingStandaloneYp.value.id, {
        email: editForm.value.email.trim(),
        nickname: editForm.value.nickname.trim(),
        username: editForm.value.username.trim() || undefined,
        emailVerified: editForm.value.emailVerified,
        ...(editForm.value.password ? { password: editForm.value.password } : {})
      })
      await loadYunoPassUsers()
      toast.success('已保存账号资料')
    }
    editModalOpen.value = false
  } catch (caught) {
    editError.value = caught instanceof Error ? caught.message : '保存失败。'
  } finally {
    editSaving.value = false
  }
}

function openCreateModal() {
  createForm.value = {
    username: '',
    email: '',
    nickname: '',
    password: '',
    emailVerified: false
  }
  createError.value = ''
  createModalOpen.value = true
}

async function submitCreateUser() {
  if (!createForm.value.email.trim()) {
    createError.value = '邮箱不能为空。'
    return
  }
  createSaving.value = true
  createError.value = ''
  try {
    const created = await store.createYunoPassUser({
      email: createForm.value.email.trim(),
      nickname: createForm.value.nickname.trim() || createForm.value.email.trim().split('@')[0],
      username: createForm.value.username.trim() || undefined,
      password: createForm.value.password || undefined,
      emailVerified: createForm.value.emailVerified
    })
    toast.success(`已新建账号 #${created.uid}`)
    createModalOpen.value = false
    await refreshAll()
  } catch (caught) {
    createError.value = caught instanceof Error ? caught.message : '创建失败。'
  } finally {
    createSaving.value = false
  }
}

async function handleDeleteStandaloneYp(user: YunoPassAdminUser) {
  if (!window.confirm(`确定删除账号 #${user.uid}（${user.email}）吗？删掉后无法恢复。`)) return
  busy.value = true
  try {
    await store.deleteYunoPassUser(user.id)
    toast.success(`已删除账号 #${user.uid}`)
    await refreshAll()
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除失败。')
  } finally {
    busy.value = false
  }
}

async function changeRole(memberId: string, role: RoleId) {
  const member = store.members.find((item) => item.id === memberId)
  if (!member) return
  if (member.id === store.currentUser?.id && role !== 'super_admin') {
    toast.error('不能取消自己当前的管理员身份')
    return
  }
  if (member.role === 'super_admin' && role !== 'super_admin' && adminCount.value <= 1) {
    toast.error('至少得留一位管理员')
    return
  }
  const actionLabel =
    role === 'super_admin' ? `把「${member.name}」设为管理员` : `取消「${member.name}」的管理员身份`
  if (!window.confirm(`确定${actionLabel}吗？`)) return
  busy.value = true
  try {
    await store.updateMemberRole(memberId, role)
    toast.success(
      role === 'super_admin'
        ? `已把「${member.name}」设为管理员`
        : `已把「${member.name}」改回普通成员`
    )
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
    toast.error(caught instanceof Error ? caught.message : '操作失败。')
  } finally {
    busy.value = false
  }
}

async function handleResetPassword(memberId: string, memberName: string) {
  if (
    !window.confirm(
      `确定重置「${memberName}」的本地学籍号密码吗？\n\n这不会影响统一登录密码，如需修改请点「编辑」。`
    )
  ) {
    return
  }
  busy.value = true
  try {
    const res = await store.resetMemberPassword(memberId)
    toast.success(`「${memberName}」临时密码：${res.temporaryPassword}`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '重置失败。')
  } finally {
    busy.value = false
  }
}

async function removeMember(memberId: string) {
  const member = store.members.find((item) => item.id === memberId)
  if (!member) return
  if (member.role === 'super_admin' && adminCount.value <= 1) {
    toast.error('至少得留一位管理员。')
    return
  }
  if (!window.confirm(`确定移除「${member.name}」吗？TA 的帖子和互动也会一起删掉。`)) return
  busy.value = true
  try {
    await store.removeMember(memberId)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '移除失败。')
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
      description="统一查看和编辑成员资料、登录账号与入台方式。表格右上角可勾选要显示的字段。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openAssignModal">
          <FontAwesomeIcon icon="user-shield" class="h-3 w-3" />
          指定管理员
        </button>
        <RouterLink to="/admin/roles" class="btn-secondary">
          <FontAwesomeIcon icon="key" class="h-3 w-3" />
          角色与权限
        </RouterLink>
      </template>
    </AdminPageHeader>

    <div class="mb-5 grid grid-cols-2 gap-3 sm:grid-cols-4">
      <div class="admin-card px-4 py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint">
          <FontAwesomeIcon icon="users" class="h-3 w-3 text-ink" />
          正式在册
        </div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ approvedMembers.length }}</p>
      </div>
      <div class="admin-card px-4 py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint">
          <FontAwesomeIcon icon="user-check" class="h-3 w-3 text-[var(--status-warn)]" />
          待审核
        </div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ pendingMembers.length }}</p>
      </div>
      <div class="admin-card px-4 py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint">
          <FontAwesomeIcon icon="user-shield" class="h-3 w-3 text-ink" />
          管理员
        </div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ adminCount }}</p>
      </div>
      <div class="admin-card px-4 py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint">
          <FontAwesomeIcon icon="link" class="h-3 w-3 text-[#40B883]" />
          已绑定账号
        </div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">
          {{ boundCount }}
          <span class="text-xs font-normal text-faint">/ {{ positionCoverage }} 个岗位</span>
        </p>
      </div>
    </div>

    <!-- 账号服务连接状态 -->
    <section class="mb-5 flex flex-col gap-3 admin-card px-4 py-3 sm:flex-row sm:items-center sm:justify-between sm:px-5">
      <div class="flex min-w-0 items-center gap-3">
        <span
          class="inline-block h-2 w-2 shrink-0 rounded-full"
          :class="
            ypStatusLoading
              ? 'bg-faint animate-pulse'
              : ypStatus?.connected
                ? 'bg-[#40B883]'
                : 'bg-amber-400'
          "
        />
        <div class="min-w-0 text-[12px]">
          <p class="font-medium text-ink">
            YunoPass 连接：
            <span v-if="ypStatusLoading" class="text-faint">检查中…</span>
            <span v-else-if="ypStatus?.connected" class="text-[#238a5e] dark:text-[#42D392]">
              正常（{{ ypStatus.poolId }} · 共 {{ ypStatus.userCount ?? ypUsers.length }} 人）
            </span>
            <span v-else-if="!ypStatus?.configured" class="text-amber-700 dark:text-amber-300">还没填密钥</span>
            <span v-else class="text-amber-700 dark:text-amber-300">连不上</span>
          </p>
          <p v-if="!ypStatusLoading && ypStatus?.error" class="mt-0.5 break-words text-[11px] text-muted">
            {{ ypStatus.error }} — 请在「后端设置 → YunoPass 接入」检查密钥与管理接口开关。
          </p>
          <p v-else class="mt-0.5 truncate text-[11px] text-faint">
            {{ ypStatus?.baseUrl || store.yunopassConfig.baseUrl }} · {{ ypStatus?.clientId || store.yunopassConfig.clientId }}
          </p>
        </div>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <button
          type="button"
          class="btn-secondary !min-h-[34px] !px-3.5 !text-[12px]"
          :disabled="ypStatusLoading || ypUsersLoading"
          @click="refreshAll"
        >
          {{ ypUsersLoading ? '同步中…' : '刷新并同步' }}
        </button>
        <button
          v-if="ypStatus?.connected"
          type="button"
          class="btn-primary !min-h-[34px] !px-3.5 !text-[12px]"
          @click="openCreateModal"
        >
          新增账号
        </button>
      </div>
    </section>

    <!-- 入台注册门槛设置 -->
    <section class="mb-5 admin-card p-4 sm:p-5">
      <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div class="min-w-0">
          <h2 class="text-sm font-semibold text-ink">新成员怎么加入</h2>
          <p class="mt-1 text-[12px] text-faint">{{ REGISTRATION_MODE_META[regMode]?.description }}</p>
        </div>
        <button
          type="button"
          class="btn-primary w-full shrink-0 justify-center px-4 py-2 text-xs sm:w-auto"
          :disabled="regSaving"
          @click="saveRegSettings"
        >
          {{ regSaving ? '保存中…' : '保存设置' }}
        </button>
      </div>

      <div class="mt-4 grid gap-4 border-t border-line/60 pt-4 md:grid-cols-[240px_1fr] md:items-start">
        <div class="block">
          <span class="mb-1.5 block text-[11px] font-medium text-faint">加入方式</span>
          <AdminSelect
            v-model="regMode"
            aria-label="加入方式"
            :options="[
              { value: 'open', label: '直接加入' },
              { value: 'invite', label: '凭邀请码加入' },
              { value: 'approval', label: '管理员审核通过后加入' }
            ]"
          />
        </div>

        <label class="block">
          <div class="mb-1.5 flex items-baseline justify-between gap-2">
            <span class="text-[11px] font-medium text-faint">台员邀请码</span>
            <span class="text-[10px] text-faint/80">每行一个，可填多个</span>
          </div>
          <textarea
            v-model="inviteCodesText"
            rows="2"
            placeholder="如 YMTV2026&#10;YMTV2027"
            class="field-input min-h-[68px] w-full resize-none py-2 font-mono text-xs leading-5"
          />
        </label>
      </div>

      <p v-if="regMessage" class="mt-3 text-[11px] text-ink">{{ regMessage }}</p>
    </section>

    <!-- 统一聚合表格（不再拆分成两个页签） -->
    <section class="admin-card overflow-hidden">
      <div class="flex flex-col gap-3 border-b border-line/70 px-4 py-3.5 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input
            v-model="search"
            type="search"
            placeholder="搜姓名、学籍号、邮箱、@用户名或 UID"
            aria-label="搜索成员"
            class="field-input py-2 pl-9 text-xs"
          />
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <PopoverRoot v-model:open="showColPicker">
            <PopoverTrigger as-child>
              <button type="button" class="btn-secondary py-2 text-[11px]">
                <FontAwesomeIcon icon="sliders-h" class="h-3 w-3" />
                显示字段 ({{ visibleCols.length }}/{{ UNIFIED_COLUMNS.length }})
              </button>
            </PopoverTrigger>
            <PopoverPortal>
              <PopoverContent
                align="end"
                :side-offset="6"
                :collision-padding="8"
                class="admin-shell admin-popover-surface z-[120] w-56 overflow-hidden rounded-[12px] border border-line bg-surface shadow-[0_4px_12px_rgba(0,0,0,0.06),0_16px_36px_-12px_rgba(0,0,0,0.16)] focus:outline-none"
              >
                <div class="flex items-center justify-between border-b border-line/70 bg-canvas px-3 py-2 text-[11px]">
                  <span class="font-medium text-muted">表格显示字段</span>
                  <div class="flex gap-2">
                    <button type="button" class="font-medium text-ink hover:underline" @click="selectAllCols">全选</button>
                    <button type="button" class="font-medium text-ink hover:underline" @click="resetCols">默认</button>
                  </div>
                </div>
                <div class="max-h-72 overflow-y-auto p-1.5">
                  <div
                    v-for="col in UNIFIED_COLUMNS"
                    :key="col.key"
                    class="flex cursor-pointer items-center rounded-[8px] px-2 py-1.5 transition-colors hover:bg-canvas"
                    @click="toggleCol(col.key)"
                  >
                    <AdminCheckbox
                      :model-value="isCol(col.key)"
                      size="sm"
                      :label="col.label"
                      @update:model-value="toggleCol(col.key)"
                    />
                  </div>
                </div>
              </PopoverContent>
            </PopoverPortal>
          </PopoverRoot>

          <AdminSegmentedTabs
            v-model="roleFilter"
            variant="surface"
            size="sm"
            :items="[
              { id: 'all', label: '全部' },
              { id: 'pending', label: '待审核', count: pendingMembers.length },
              { id: 'guest', label: '游客' },
              { id: 'member', label: '台员' },
              { id: 'super_admin', label: '管理员' }
            ]"
          />
        </div>
      </div>

      <div v-if="filteredRows.length > 0" class="overflow-x-auto">
        <table class="admin-table min-w-[900px]">
          <thead>
            <tr>
              <th v-if="isCol('member')">成员</th>
              <th v-if="isCol('student_id')">学籍号</th>
              <th v-if="isCol('cohort_direction')">职位 / 届数</th>
              <th v-if="isCol('uid')">UID</th>
              <th v-if="isCol('username')">用户名</th>
              <th v-if="isCol('email')">邮箱</th>
              <th v-if="isCol('email_verified')">邮箱验证</th>
              <th v-if="isCol('has_password')">密码状态</th>
              <th v-if="isCol('connected_apps')">已连接应用</th>
              <th v-if="isCol('approval_status')">状态</th>
              <th v-if="isCol('role')">角色</th>
              <th v-if="isCol('bio')">简介</th>
              <th v-if="isCol('equipment_model_ids')">登记器材</th>
              <th v-if="isCol('avatar_url')">头像链接</th>
              <th v-if="isCol('banner_url')">头图链接</th>
              <th v-if="isCol('id')">本地 ID</th>
              <th v-if="isCol('yunopass_id')">账号 ID</th>
              <th v-if="isCol('created_at')">加入时间</th>
              <th v-if="isCol('updated_at')">更新时间</th>
              <th class="text-right">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in filteredRows" :key="row.rowKey">
              <td v-if="isCol('member')">
                <div class="flex items-center gap-3">
                  <AvatarBadge v-if="row.member" :member="row.member" :size="34" />
                  <div
                    v-else
                    class="flex h-[34px] w-[34px] shrink-0 items-center justify-center overflow-hidden rounded-full border border-line/80 bg-canvas text-[11px] font-semibold text-ink"
                  >
                    <img
                      v-if="safeMediaUrl(row.avatarUrl) && !brokenYpAvatars[row.rowKey]"
                      :src="safeMediaUrl(row.avatarUrl)"
                      :alt="row.displayName"
                      class="h-full w-full object-cover"
                      loading="lazy"
                      @error="onYpAvatarError(row.rowKey)"
                    />
                    <span v-else>{{ row.displayName.charAt(0).toUpperCase() }}</span>
                  </div>
                  <div class="min-w-0">
                    <RouterLink
                      v-if="row.member"
                      :to="`/members/${row.member.id}`"
                      class="whitespace-nowrap text-[13px] font-medium text-ink hover:underline"
                    >
                      {{ row.displayName }}
                      <span v-if="row.member.id === store.currentUser?.id" class="ml-1.5 text-[10px] font-normal text-faint">当前账号</span>
                    </RouterLink>
                    <p v-else class="whitespace-nowrap text-[13px] font-medium text-ink">
                      {{ row.displayName }}
                      <span class="ml-1.5 rounded-full bg-canvas px-1.5 py-0.5 text-[10px] font-normal text-faint">未建档案</span>
                    </p>
                  </div>
                </div>
              </td>

              <td v-if="isCol('student_id')">
                <span v-if="row.member" class="font-mono text-[11px] tracking-[0.06em] text-muted">{{ row.member.studentId }}</span>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('cohort_direction')" class="whitespace-nowrap text-[12px] text-muted">
                <template v-if="row.member">{{ row.member.direction }} · {{ row.member.cohort }} 届</template>
                <span v-else class="text-faint">—</span>
              </td>

              <td v-if="isCol('uid')">
                <span
                  v-if="row.uid !== null"
                  class="inline-flex items-center rounded-full bg-canvas px-2 py-0.5 font-mono text-[11px] font-medium text-ink"
                >
                  #{{ row.uid }}
                </span>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('username')">
                <code v-if="row.username" class="whitespace-nowrap font-mono text-[11px] text-ink">@{{ row.username }}</code>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('email')">
                <span v-if="row.email" class="block max-w-[200px] truncate font-mono text-[11px] text-muted" :title="row.email">
                  {{ row.email }}
                </span>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('email_verified')">
                <span
                  class="inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-medium"
                  :class="row.emailVerified ? 'bg-[#40B883]/12 text-[#238a5e] dark:text-[#42D392]' : 'bg-canvas text-faint'"
                >
                  {{ row.emailVerified ? '已验证' : '未验证' }}
                </span>
              </td>

              <td v-if="isCol('has_password')">
                <span v-if="row.ypUser" class="rounded-full bg-canvas px-2 py-0.5 text-[10px] text-muted">
                  {{ row.ypUser.has_password ? '已设密码' : '无密码' }}
                </span>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('connected_apps')">
                <div v-if="row.ypUser?.connected_apps?.length" class="flex flex-wrap gap-1">
                  <span
                    v-for="app in row.ypUser.connected_apps"
                    :key="app.client_id"
                    class="rounded bg-[#40B883]/12 px-1.5 py-0.5 text-[10px] font-medium text-[#238a5e] dark:text-[#42D392]"
                    :title="`Client ID: ${app.client_id}`"
                  >
                    {{ app.app_name }}
                  </span>
                </div>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('approval_status')" class="whitespace-nowrap">
                <span
                  v-if="row.member"
                  class="inline-flex items-center whitespace-nowrap rounded-full px-2.5 py-0.5 text-[10px] font-medium"
                  :class="
                    row.member.approvalStatus === 'approved'
                      ? 'bg-canvas text-ink'
                      : row.member.approvalStatus === 'pending'
                        ? 'bg-butter text-[var(--status-warn-text)]'
                        : 'bg-blush text-[var(--status-danger-text)]'
                  "
                >
                  {{ row.member.approvalStatus === 'approved' ? '正常' : row.member.approvalStatus === 'pending' ? '待审核' : '已拒绝' }}
                </span>
                <span v-else class="inline-flex items-center rounded-full bg-canvas px-2 py-0.5 text-[10px] text-faint">待完善</span>
              </td>

              <!-- 图三：仅保留角色徽章，不再重复提供行内「设为管理员/取消管理员」按钮 -->
              <td v-if="isCol('role')" class="whitespace-nowrap">
                <span
                  v-if="row.member"
                  class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                  :class="
                    row.member.role === 'super_admin'
                      ? 'bg-ink text-ink-inverse'
                      : row.member.role === 'guest'
                        ? 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
                        : 'bg-canvas text-muted'
                  "
                >
                  {{ row.member.role === 'super_admin' ? '管理员' : row.member.role === 'guest' ? '游客' : '台员' }}
                </span>
                <span v-else class="inline-flex items-center rounded-full bg-canvas px-2.5 py-0.5 text-[11px] text-faint">账号</span>
              </td>

              <td v-if="isCol('bio')" class="max-w-[200px] truncate text-[11px] text-muted" :title="row.member?.bio">
                {{ row.member?.bio || '—' }}
              </td>

              <td v-if="isCol('equipment_model_ids')" class="whitespace-nowrap font-mono text-[11px] text-muted">
                {{ row.member ? `${row.member.equipmentModelIds?.length ?? 0} 件` : '—' }}
              </td>

              <td v-if="isCol('avatar_url')">
                <div v-if="safeMediaUrl(row.avatarUrl)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(row.avatarUrl)" target="_blank" rel="noopener noreferrer" class="max-w-[150px] truncate font-mono text-[11px] text-ink hover:underline" :title="row.avatarUrl">
                    {{ shortUrlLabel(row.avatarUrl) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(row.avatarUrl), '头像链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>

              <td v-if="isCol('banner_url')">
                <div v-if="safeMediaUrl(row.bannerUrl)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(row.bannerUrl)" target="_blank" rel="noopener noreferrer" class="max-w-[150px] truncate font-mono text-[11px] text-ink hover:underline" :title="row.bannerUrl">
                    {{ shortUrlLabel(row.bannerUrl) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(row.bannerUrl), '头图链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>

              <td v-if="isCol('id')">
                <button
                  v-if="row.member"
                  type="button"
                  class="font-mono text-[11px] text-faint hover:text-ink"
                  :title="`点击复制完整 ID：${row.member.id}`"
                  @click="copyText(row.member.id, '本地 ID')"
                >
                  {{ row.member.id.slice(0, 8) }}…
                </button>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('yunopass_id')">
                <button
                  v-if="row.ypUser?.id || row.member?.yunopassId"
                  type="button"
                  class="font-mono text-[11px] text-faint hover:text-ink"
                  :title="`点击复制：${row.ypUser?.id || row.member?.yunopassId}`"
                  @click="copyText((row.ypUser?.id || row.member?.yunopassId)!, '账号 ID')"
                >
                  {{ (row.ypUser?.id || row.member?.yunopassId)!.slice(0, 8) }}…
                </button>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>

              <td v-if="isCol('created_at')" class="whitespace-nowrap font-mono text-[11px] text-faint">
                {{ formatDateTime(row.createdAt) }}
              </td>

              <td v-if="isCol('updated_at')" class="whitespace-nowrap font-mono text-[11px] text-faint">
                {{ formatDateTime(row.updatedAt) }}
              </td>

              <td>
                <div class="flex items-center justify-end gap-1.5 whitespace-nowrap">
                  <button
                    type="button"
                    class="inline-flex h-8 items-center gap-1 rounded-[10px] border border-line bg-surface px-2.5 text-[11px] font-medium text-ink transition-colors hover:border-ink hover:bg-ink hover:text-ink-inverse"
                    @click="openEditRow(row)"
                  >
                    <FontAwesomeIcon icon="edit" class="h-2.5 w-2.5" />
                    编辑
                  </button>
                  <template v-if="row.member && (row.member.approvalStatus === 'pending' || row.member.staffApplicationStatus === 'pending')">
                    <button
                      type="button"
                      class="rounded-[10px] bg-ink px-2.5 py-1.5 text-[11px] font-medium text-ink-inverse hover:bg-ink/85"
                      :disabled="busy"
                      @click="changeApproval(row.member.id, 'approved')"
                    >
                      {{ row.member.staffApplicationStatus === 'pending' ? '通过转台员' : '通过' }}
                    </button>
                    <button
                      type="button"
                      class="rounded-[10px] border border-danger/30 bg-surface px-2.5 py-1.5 text-[11px] font-medium text-danger hover:bg-blush"
                      :disabled="busy"
                      @click="changeApproval(row.member.id, 'rejected')"
                    >
                      拒绝
                    </button>
                  </template>
                  <button
                    v-if="row.member && row.member.approvalStatus === 'approved'"
                    type="button"
                    class="inline-flex h-8 items-center gap-1 rounded-[10px] border border-line bg-surface px-2.5 text-[11px] text-muted transition-colors hover:border-ink/25 hover:text-ink"
                    :disabled="busy"
                    @click="handleResetPassword(row.member.id, row.member.name)"
                  >
                    <FontAwesomeIcon icon="key" class="h-2.5 w-2.5" />
                    本地密码
                  </button>
                  <button
                    v-if="row.member"
                    type="button"
                    :disabled="row.member.id === store.currentUser?.id || (row.member.role === 'super_admin' && adminCount <= 1) || busy"
                    :aria-label="`移除${row.member.name}`"
                    class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger disabled:cursor-not-allowed disabled:opacity-30"
                    @click="removeMember(row.member.id)"
                  >
                    <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
                  </button>
                  <button
                    v-else-if="row.ypUser"
                    type="button"
                    :disabled="busy"
                    :aria-label="`删除账号 ${row.ypUser.email}`"
                    class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger disabled:opacity-30"
                    @click="handleDeleteStandaloneYp(row.ypUser)"
                  >
                    <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <div v-else class="px-6 py-12 text-center">
        <p class="text-xs text-muted">没有找到符合条件的成员</p>
      </div>
      <div class="border-t border-line/70 px-5 py-3 text-[11px] text-faint">共 {{ filteredRows.length }} 条记录</div>
    </section>

    <!-- 统一成员编辑弹窗（聚合表单、单个保存按钮） -->
    <AppModal
      :open="editModalOpen"
      :title="editingMember ? `编辑成员：${editingMember.name}` : `编辑账号 #${editingStandaloneYp?.uid ?? ''}`"
      width-class="max-w-xl"
      @close="editModalOpen = false"
    >
      <form class="space-y-4" @submit.prevent="saveUnifiedEdit">
        <div v-if="editLoading" class="py-3 text-center text-xs text-muted">正在读取最新资料…</div>

        <template v-else>
          <div class="grid gap-3.5 sm:grid-cols-2">
            <template v-if="editingMember">
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">姓名</span>
                <input v-model="editForm.name" type="text" maxlength="20" class="field-input" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">学籍号（7 位数字）</span>
                <input v-model="editForm.studentId" type="text" inputmode="numeric" maxlength="7" class="field-input font-mono" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">届数</span>
                <input v-model.number="editForm.cohort" type="number" min="2001" max="2101" class="field-input" />
              </label>
              <div class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">岗位方向</span>
                <AdminSelect
                  v-model="editForm.direction"
                  aria-label="岗位方向"
                  :options="MEMBER_POSITIONS.map((pos) => ({ value: pos, label: pos }))"
                />
              </div>
              <label class="block sm:col-span-2">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">个人简介</span>
                <textarea v-model="editForm.bio" rows="2" maxlength="200" class="field-input resize-none" />
              </label>
            </template>

            <template v-if="ypStatus?.connected || editingStandaloneYp">
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">用户名（@handle）</span>
                <input v-model="editForm.username" type="text" class="field-input font-mono" />
              </label>
              <label class="block">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">昵称</span>
                <input v-model="editForm.nickname" type="text" class="field-input" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">登录邮箱</span>
                <input v-model="editForm.email" type="email" class="field-input" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1.5 block text-[12px] font-medium text-faint">新密码（留空不改）</span>
                <input v-model="editForm.password" type="password" placeholder="6-72 位新密码" class="field-input" />
              </label>
              <div class="sm:col-span-2">
                <AdminCheckbox v-model="editForm.emailVerified" size="sm" label="邮箱已验证" />
              </div>
            </template>
          </div>

          <p v-if="editError" class="text-[12px] text-danger">{{ editError }}</p>

          <div class="flex justify-end gap-2 border-t border-line pt-4">
            <button type="button" class="btn-secondary" @click="editModalOpen = false">取消</button>
            <button type="submit" class="btn-primary" :disabled="editSaving">
              {{ editSaving ? '保存中…' : '保存' }}
            </button>
          </div>
        </template>
      </form>
    </AppModal>

    <!-- 新增账号弹窗 -->
    <AppModal
      :open="createModalOpen"
      title="新增账号"
      width-class="max-w-lg"
      @close="createModalOpen = false"
    >
      <form class="space-y-3.5" @submit.prevent="submitCreateUser">
        <div class="grid gap-3.5 sm:grid-cols-2">
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-faint">用户名（可选）</span>
            <input v-model="createForm.username" type="text" class="field-input font-mono" />
          </label>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-faint">昵称</span>
            <input v-model="createForm.nickname" type="text" class="field-input" />
          </label>
        </div>
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-faint">电子邮箱</span>
          <input v-model="createForm.email" type="email" required class="field-input" />
        </label>
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-faint">初始密码（可选，6-72 位）</span>
          <input v-model="createForm.password" type="password" class="field-input" />
        </label>
        <div>
          <AdminCheckbox v-model="createForm.emailVerified" size="sm" label="邮箱已验证" />
        </div>
        <p v-if="createError" class="text-[12px] text-danger">{{ createError }}</p>
        <div class="flex justify-end gap-2 border-t border-line pt-4">
          <button type="button" class="btn-secondary" @click="createModalOpen = false">取消</button>
          <button type="submit" class="btn-primary" :disabled="createSaving">
            {{ createSaving ? '创建中…' : '创建' }}
          </button>
        </div>
      </form>
    </AppModal>

    <!-- 指定管理员弹窗 -->
    <AppModal
      :open="assignModalOpen"
      title="指定管理员"
      description="选一位审核通过的成员设为管理员，TA 就能一起管理整个后台。"
      width-class="max-w-xl"
      @close="assignModalOpen = false"
    >
      <div class="space-y-6">
        <form class="rounded-[var(--radius-md)] border border-line/70 bg-canvas p-4" @submit.prevent="submitAssignByStudentId">
          <p class="text-[12px] font-semibold text-ink">按学籍号指定</p>
          <div class="mt-2 flex flex-col gap-2 sm:flex-row">
            <input
              v-model="assignStudentId"
              type="text"
              inputmode="numeric"
              maxlength="7"
              placeholder="输入 7 位学籍号（比如 2025227）"
              class="field-input flex-1 font-mono"
              @input="assignError = ''"
            />
            <button type="submit" class="btn-primary w-full shrink-0 justify-center sm:w-auto" :disabled="busy || !assignStudentId.trim()">
              设为管理员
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
            <div v-for="admin in adminMembers" :key="admin.id" class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] bg-canvas p-3">
              <div class="flex min-w-0 items-center gap-3">
                <AvatarBadge :member="admin" :size="32" />
                <div class="min-w-0">
                  <p class="truncate text-[13px] font-semibold text-ink">
                    {{ admin.name }}
                    <span v-if="admin.id === store.currentUser?.id" class="ml-1 text-[11px] font-normal text-faint">（你）</span>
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
              <span v-else class="text-[11px] text-faint">不能取消</span>
            </div>
          </div>
        </div>

        <div>
          <div class="mb-2 flex flex-col gap-2 text-[12px] sm:flex-row sm:items-center sm:justify-between">
            <h3 class="font-semibold text-ink">从成员列表里挑</h3>
            <input
              v-model="assignSearch"
              type="search"
              placeholder="搜姓名或学籍号"
              class="h-8 w-full rounded-[10px] border border-line bg-surface px-3 text-[12px] text-ink placeholder:text-faint transition-colors focus:border-ink/45 focus:outline-none sm:w-44"
            />
          </div>
          <div v-if="candidateMembers.length > 0" class="max-h-56 space-y-2 overflow-y-auto pr-1">
            <div v-for="member in candidateMembers" :key="member.id" class="flex items-center justify-between gap-3 rounded-[var(--radius-inner-in-xl-p4)] border border-line/60 bg-surface p-3">
              <div class="flex min-w-0 items-center gap-3">
                <AvatarBadge :member="member" :size="32" />
                <div class="min-w-0">
                  <p class="truncate text-[13px] font-semibold text-ink">{{ member.name }}</p>
                  <p class="font-mono text-[11px] text-faint">{{ member.studentId }} · {{ member.cohort }} 届 · {{ member.direction }}</p>
                </div>
              </div>
              <button type="button" class="btn-primary min-h-[32px] px-3 text-[12px]" :disabled="busy" @click="changeRole(member.id, 'super_admin')">
                设为管理员
              </button>
            </div>
          </div>
          <p v-else class="rounded-[var(--radius-inner-in-xl-p4)] bg-canvas py-6 text-center text-[12px] text-faint">
            {{ assignSearch.trim() ? '没找到匹配的成员' : '暂时没有其他成员可以设为管理员' }}
          </p>
        </div>
      </div>
    </AppModal>
  </div>
</template>
