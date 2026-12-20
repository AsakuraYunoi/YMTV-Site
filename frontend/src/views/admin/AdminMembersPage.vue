<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useToast } from '../../composables/useToast'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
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
  '管理育明电视台 YMTV 台员资料、YunoPass 登录账号、字段归属说明、入台注册门槛与新成员审核。'
)

const store = useAppStore()
const toast = useToast()

// 视图切换与通用状态
const activeTab = ref<'members' | 'yunopass'>('members')
const showOwnershipLegend = ref(false)
const search = ref('')
const roleFilter = ref<'all' | RoleId | 'pending'>('all')
const busy = ref(false)

// 指定管理员
const assignModalOpen = ref(false)
const assignStudentId = ref('')
const assignSearch = ref('')
const assignError = ref('')

// 注册门槛
const regMode = ref<RegistrationMode>(store.registrationSettings.mode)
const inviteCode = ref(store.registrationSettings.inviteCode ?? 'YMTV2026')
const regSaving = ref(false)
const regMessage = ref('')

// YunoPass 管理接口状态与用户列表
const ypStatus = ref<YunoPassAdminStatus | null>(null)
const ypStatusLoading = ref(false)
const ypUsers = ref<YunoPassAdminUser[]>([])
const ypUsersLoading = ref(false)
const ypUsersError = ref('')
const ypSearch = ref('')

// 成员编辑弹窗（YMTV + YunoPass 分区）
const editModalOpen = ref(false)
const editingMember = ref<Member | null>(null)
const ymtvForm = ref({
  name: '',
  studentId: '',
  cohort: 2026,
  direction: '摄影摄像',
  bio: ''
})
const ymtvSaving = ref(false)
const ymtvError = ref('')

const ypLoadingDetail = ref(false)
const ypSaving = ref(false)
const ypError = ref('')
const ypDetail = ref<YunoPassAdminUser | null>(null)
const ypEditForm = ref({
  username: '',
  email: '',
  nickname: '',
  password: '',
  emailVerified: false
})
const ypBindForm = ref({
  username: '',
  email: '',
  nickname: '',
  password: '',
  emailVerified: false
})

// 独立 YunoPass 用户新增/编辑弹窗（YunoPass 用户标签页）
const ypUserModalOpen = ref(false)
const ypUserModalMode = ref<'create' | 'edit'>('create')
const ypTargetUser = ref<YunoPassAdminUser | null>(null)
const ypStandaloneForm = ref({
  username: '',
  email: '',
  nickname: '',
  password: '',
  emailVerified: false
})
const ypStandaloneSaving = ref(false)
const ypStandaloneError = ref('')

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
const boundCount = computed(
  () => allRegistered.value.filter((member) => Boolean(member.yunopassId)).length
)

const memberByYunoPassId = computed(() => {
  const map = new Map<string, Member>()
  for (const m of store.members) {
    if (m.yunopassId) map.set(m.yunopassId, m)
  }
  return map
})

const members = computed(() =>
  allRegistered.value
    .filter((member) => {
      const keyword = search.value.trim().toLowerCase()
      const matchesSearch =
        !keyword ||
        member.name.toLowerCase().includes(keyword) ||
        member.studentId.includes(keyword) ||
        member.direction.toLowerCase().includes(keyword) ||
        (member.email ?? '').toLowerCase().includes(keyword) ||
        String(member.yunopassUid ?? '').includes(keyword)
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

const filteredYpUsers = computed(() => {
  const kw = ypSearch.value.trim().toLowerCase()
  if (!kw) return ypUsers.value
  return ypUsers.value.filter((u) => {
    const linked = memberByYunoPassId.value.get(u.id)
    return (
      u.email.toLowerCase().includes(kw) ||
      u.nickname.toLowerCase().includes(kw) ||
      u.username.toLowerCase().includes(kw) ||
      String(u.uid).includes(kw) ||
      (linked?.name ?? '').toLowerCase().includes(kw) ||
      (linked?.studentId ?? '').includes(kw)
    )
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
      error: caught instanceof Error ? caught.message : '无法检查 YunoPass 连接状态'
    }
  } finally {
    ypStatusLoading.value = false
  }
}

async function loadYunoPassUsers() {
  ypUsersLoading.value = true
  ypUsersError.value = ''
  try {
    const res = await store.fetchYunoPassUsers(undefined, 1, 200)
    ypUsers.value = res.users ?? []
  } catch (caught) {
    ypUsersError.value = caught instanceof Error ? caught.message : '加载 YunoPass 用户列表失败。'
  } finally {
    ypUsersLoading.value = false
  }
}

async function switchTab(tab: 'members' | 'yunopass') {
  activeTab.value = tab
  if (tab === 'yunopass' && ypUsers.value.length === 0 && ypStatus.value?.connected) {
    await loadYunoPassUsers()
  }
}

onMounted(async () => {
  await loadYunoPassStatus()
})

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

async function openEditMemberModal(member: Member) {
  editingMember.value = member
  ymtvForm.value = {
    name: member.name,
    studentId: member.studentId,
    cohort: member.cohort,
    direction: member.direction,
    bio: member.bio ?? ''
  }
  ymtvError.value = ''
  ypError.value = ''
  ypDetail.value = null
  ypBindForm.value = {
    username: member.studentId,
    email: member.email ?? '',
    nickname: member.name,
    password: '',
    emailVerified: Boolean(member.emailVerified)
  }
  editModalOpen.value = true

  if (member.yunopassId && ypStatus.value?.connected) {
    ypLoadingDetail.value = true
    try {
      const detail = await store.fetchYunoPassUser(member.yunopassId)
      ypDetail.value = detail
      ypEditForm.value = {
        username: detail.username,
        email: detail.email,
        nickname: detail.nickname,
        password: '',
        emailVerified: detail.email_verified
      }
    } catch (caught) {
      ypError.value = caught instanceof Error ? caught.message : '读取 YunoPass 账号详情失败。'
    } finally {
      ypLoadingDetail.value = false
    }
  }
}

async function saveYmtvFields() {
  if (!editingMember.value) return
  ymtvSaving.value = true
  ymtvError.value = ''
  try {
    await store.updateMemberProfileAdmin(editingMember.value.id, {
      name: ymtvForm.value.name.trim(),
      studentId: ymtvForm.value.studentId.trim(),
      cohort: Number(ymtvForm.value.cohort),
      direction: ymtvForm.value.direction.trim(),
      bio: ymtvForm.value.bio.trim()
    })
    toast.success(`已更新「${ymtvForm.value.name.trim()}」的 YMTV 本地资料`)
    const latest = store.members.find((m) => m.id === editingMember.value?.id)
    if (latest) editingMember.value = latest
  } catch (caught) {
    ymtvError.value = caught instanceof Error ? caught.message : '保存 YMTV 本地资料失败。'
  } finally {
    ymtvSaving.value = false
  }
}

async function saveBoundYunoPassFields() {
  if (!editingMember.value?.yunopassId) return
  ypSaving.value = true
  ypError.value = ''
  try {
    const patch = {
      username: ypEditForm.value.username.trim(),
      email: ypEditForm.value.email.trim(),
      nickname: ypEditForm.value.nickname.trim(),
      emailVerified: ypEditForm.value.emailVerified,
      ...(ypEditForm.value.password.trim() ? { password: ypEditForm.value.password.trim() } : {})
    }
    const updated = await store.updateYunoPassUser(editingMember.value.yunopassId, patch)
    ypDetail.value = updated
    ypEditForm.value.password = ''
    toast.success('已更新 YunoPass 账号并同步邮箱状态至 YMTV')
    const latest = store.members.find((m) => m.id === editingMember.value?.id)
    if (latest) editingMember.value = latest
    if (ypUsers.value.length > 0) await loadYunoPassUsers()
  } catch (caught) {
    ypError.value = caught instanceof Error ? caught.message : '保存 YunoPass 账号失败。'
  } finally {
    ypSaving.value = false
  }
}

async function createAndBindYunoPass() {
  if (!editingMember.value) return
  if (!ypBindForm.value.email.trim()) {
    ypError.value = '请填写 YunoPass 登录邮箱。'
    return
  }
  ypSaving.value = true
  ypError.value = ''
  try {
    const created = await store.createYunoPassUser({
      email: ypBindForm.value.email.trim(),
      nickname: ypBindForm.value.nickname.trim() || editingMember.value.name,
      username: ypBindForm.value.username.trim() || undefined,
      password: ypBindForm.value.password.trim() || undefined,
      emailVerified: ypBindForm.value.emailVerified,
      bindMemberId: editingMember.value.id
    })
    ypDetail.value = created
    ypEditForm.value = {
      username: created.username,
      email: created.email,
      nickname: created.nickname,
      password: '',
      emailVerified: created.email_verified
    }
    toast.success(`已为「${editingMember.value.name}」创建并绑定 YunoPass #${created.uid}`)
    const latest = store.members.find((m) => m.id === editingMember.value?.id)
    if (latest) editingMember.value = latest
    await loadYunoPassStatus()
    if (ypUsers.value.length > 0) await loadYunoPassUsers()
  } catch (caught) {
    ypError.value = caught instanceof Error ? caught.message : '创建并绑定 YunoPass 账号失败。'
  } finally {
    ypSaving.value = false
  }
}

function openCreateYunoPassUserModal() {
  ypUserModalMode.value = 'create'
  ypTargetUser.value = null
  ypStandaloneForm.value = {
    username: '',
    email: '',
    nickname: '',
    password: '',
    emailVerified: false
  }
  ypStandaloneError.value = ''
  ypUserModalOpen.value = true
}

function openEditYunoPassUserModal(user: YunoPassAdminUser) {
  ypUserModalMode.value = 'edit'
  ypTargetUser.value = user
  ypStandaloneForm.value = {
    username: user.username,
    email: user.email,
    nickname: user.nickname,
    password: '',
    emailVerified: user.email_verified
  }
  ypStandaloneError.value = ''
  ypUserModalOpen.value = true
}

async function submitStandaloneYunoPassUser() {
  if (!ypStandaloneForm.value.email.trim()) {
    ypStandaloneError.value = '请填写电子邮箱。'
    return
  }
  ypStandaloneSaving.value = true
  ypStandaloneError.value = ''
  try {
    if (ypUserModalMode.value === 'create') {
      const created = await store.createYunoPassUser({
        email: ypStandaloneForm.value.email.trim(),
        nickname: ypStandaloneForm.value.nickname.trim() || ypStandaloneForm.value.email.trim().split('@')[0],
        username: ypStandaloneForm.value.username.trim() || undefined,
        password: ypStandaloneForm.value.password.trim() || undefined,
        emailVerified: ypStandaloneForm.value.emailVerified
      })
      toast.success(`已创建 YunoPass 用户 #${created.uid}`)
    } else if (ypTargetUser.value) {
      await store.updateYunoPassUser(ypTargetUser.value.id, {
        email: ypStandaloneForm.value.email.trim(),
        nickname: ypStandaloneForm.value.nickname.trim(),
        username: ypStandaloneForm.value.username.trim() || undefined,
        emailVerified: ypStandaloneForm.value.emailVerified,
        ...(ypStandaloneForm.value.password.trim() ? { password: ypStandaloneForm.value.password.trim() } : {})
      })
      toast.success('已更新 YunoPass 用户信息')
    }
    ypUserModalOpen.value = false
    await loadYunoPassUsers()
    await loadYunoPassStatus()
  } catch (caught) {
    ypStandaloneError.value = caught instanceof Error ? caught.message : '操作失败。'
  } finally {
    ypStandaloneSaving.value = false
  }
}

async function handleDeleteYunoPassUser(user: YunoPassAdminUser) {
  const linked = memberByYunoPassId.value.get(user.id)
  const hint = linked
    ? `该账号已绑定 YMTV 成员「${linked.name}」。删除后仅解除绑定，保留该成员在 YMTV 的作品与活动记录。`
    : '确认从 YunoPass 用户池中永久删除该账号吗？'
  if (!window.confirm(`确认删除 YunoPass 用户 #${user.uid}（${user.email}）吗？\n\n${hint}`)) return
  busy.value = true
  try {
    await store.deleteYunoPassUser(user.id)
    toast.success(`已删除 YunoPass 用户 #${user.uid}`)
    await loadYunoPassUsers()
    await loadYunoPassStatus()
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除 YunoPass 用户失败。')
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
  if (
    !window.confirm(
      `确认重置成员「${memberName}」的 YMTV 本地旧版密码吗？\n\n注意：这不会修改 YunoPass 统一登录密码。如需重置 YunoPass 密码，请点击该成员的「编辑」按钮。`
    )
  ) {
    return
  }
  busy.value = true
  try {
    const res = await store.resetMemberPassword(memberId)
    window.alert(
      `成员「${memberName}」的 YMTV 本地旧版密码已重置。\n\n临时密码：${res.temporaryPassword}\n\n请线下告知该成员（仅用于学籍号本地登录）。`
    )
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
      description="统一管理 YMTV 本地台员资料与 YunoPass 登录注册账号，并清晰标注各字段的数据归属。"
    >
      <template #actions>
        <button type="button" class="btn-secondary" @click="showOwnershipLegend = !showOwnershipLegend">
          <FontAwesomeIcon icon="info-circle" class="h-3 w-3" />
          {{ showOwnershipLegend ? '收起字段归属' : '字段归属说明' }}
        </button>
        <button type="button" class="btn-primary" @click="openAssignModal">
          <FontAwesomeIcon icon="user-shield" class="h-3 w-3" />
          指定管理员
        </button>
        <RouterLink to="/admin/roles" class="btn-secondary"><FontAwesomeIcon icon="key" class="h-3 w-3" />角色与权限</RouterLink>
      </template>
    </AdminPageHeader>

    <!-- 字段归属说明卡片 -->
    <section
      v-if="showOwnershipLegend"
      class="mb-5 rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5"
    >
      <div class="mb-3 flex items-center justify-between gap-2">
        <div>
          <p class="text-[9px] font-semibold tracking-[0.16em] text-faint">FIELD OWNERSHIP</p>
          <h2 class="mt-0.5 text-sm font-semibold text-ink">字段归属说明（谁在控制哪份数据）</h2>
        </div>
      </div>
      <div class="grid gap-3 md:grid-cols-3">
        <div class="rounded-[var(--radius-md)] border border-sky-500/25 bg-sky-500/5 p-3.5">
          <span class="inline-flex items-center rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-400">
            YunoPass 托管
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            存储在 YunoPass 用户池 <span class="font-mono text-ink">{{ ypStatus?.poolId || store.yunopassConfig.poolId }}</span>，用于统一登录注册：
          </p>
          <p class="mt-1.5 font-mono text-[11px] leading-relaxed text-ink/90">
            id / uid（只读）、username（@用户名）、email、email_verified、nickname、统一登录密码、connected_apps
          </p>
        </div>
        <div class="rounded-[var(--radius-md)] border border-line/80 bg-canvas/70 p-3.5">
          <span class="inline-flex items-center rounded-full bg-mist px-2 py-0.5 text-[10px] font-semibold text-pujiang">
            YMTV 本地托管
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            仅存储在 YMTV 数据库，控制站内展示、权限与审核：
          </p>
          <p class="mt-1.5 font-mono text-[11px] leading-relaxed text-ink/90">
            姓名、7位学籍号、届数、职位、角色、审核状态、个人简介、器材清单、本地旧版密码
          </p>
        </div>
        <div class="rounded-[var(--radius-md)] border border-amber-500/25 bg-amber-500/5 p-3.5">
          <span class="inline-flex items-center rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-semibold text-amber-400">
            登录/编辑时同步
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            在 YunoPass 修改或重新登录时会自动同步到 YMTV：
          </p>
          <p class="mt-1.5 text-[11px] leading-relaxed text-ink/90">
            <span class="font-mono">email / email_verified</span> 从 YunoPass 同步至 YMTV；<span class="font-mono">avatar_url / banner_url</span> 登录时若 YunoPass 非空会覆盖本地。
          </p>
        </div>
      </div>
    </section>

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
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="link" class="h-3 w-3 text-sky-400" />已绑 YunoPass</div>
        <p class="mt-2 text-xl font-semibold text-ink">{{ boundCount }} <span class="text-xs font-normal text-faint">/ {{ positionCoverage }} 职位</span></p>
      </div>
    </div>

    <!-- YunoPass 管理接口连接状态 -->
    <section class="mb-5 flex flex-col gap-3 rounded-card border border-line/80 bg-surface px-4 py-3.5 shadow-soft sm:flex-row sm:items-center sm:justify-between sm:px-5">
      <div class="flex min-w-0 items-start gap-3">
        <span
          class="mt-1 inline-block h-2.5 w-2.5 shrink-0 rounded-full"
          :class="
            ypStatusLoading
              ? 'bg-faint animate-pulse'
              : ypStatus?.connected
                ? 'bg-emerald-400'
                : 'bg-amber-400'
          "
        />
        <div class="min-w-0 text-[12px]">
          <p class="font-medium text-ink">
            YunoPass 池级管理接口：
            <span v-if="ypStatusLoading" class="text-faint">检测中…</span>
            <span v-else-if="ypStatus?.connected" class="text-emerald-400">
              已连接（池 {{ ypStatus.poolId }} · 共 {{ ypStatus.userCount ?? 0 }} 个账号）
            </span>
            <span v-else-if="!ypStatus?.configured" class="text-amber-400">
              未配置管理密钥
            </span>
            <span v-else class="text-amber-400">
              连接异常
            </span>
          </p>
          <p v-if="!ypStatusLoading && ypStatus?.error" class="mt-0.5 break-words text-[11px] text-muted">
            {{ ypStatus.error }}（请在 YMTV 后端设置 <span class="font-mono">YUNOPASS_CLIENT_SECRET</span>，并在 YunoPass 为 <span class="font-mono">{{ ypStatus?.clientId || store.yunopassConfig.clientId }}</span> 开启 <span class="font-mono">allow_user_admin: true</span>）
          </p>
          <p v-else class="mt-0.5 truncate text-[11px] text-faint">
            {{ ypStatus?.baseUrl || store.yunopassConfig.baseUrl }} · 客户端 {{ ypStatus?.clientId || store.yunopassConfig.clientId }}
          </p>
        </div>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <button
          type="button"
          class="btn-secondary py-1.5 text-[11px]"
          :disabled="ypStatusLoading"
          @click="loadYunoPassStatus"
        >
          刷新状态
        </button>
      </div>
    </section>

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

    <!-- 视图切换：成员目录 / YunoPass 用户 -->
    <div class="mb-3 flex flex-wrap items-center gap-1 rounded-button border border-line bg-surface p-1 w-fit">
      <button
        type="button"
        class="rounded-[7px] px-3.5 py-1.5 text-xs font-medium transition-colors"
        :class="activeTab === 'members' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:text-ink'"
        @click="switchTab('members')"
      >
        成员目录 ({{ allRegistered.length }})
      </button>
      <button
        type="button"
        class="rounded-[7px] px-3.5 py-1.5 text-xs font-medium transition-colors"
        :class="activeTab === 'yunopass' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:text-ink'"
        @click="switchTab('yunopass')"
      >
        YunoPass 用户
        <span v-if="ypStatus?.connected" class="ml-1 opacity-80">({{ ypStatus.userCount ?? ypUsers.length }})</span>
      </button>
    </div>

    <!-- 成员目录 Tab -->
    <section v-if="activeTab === 'members'" class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜索姓名、职位、学籍号、邮箱或 YP UID" aria-label="搜索成员" class="field-input py-2 pl-9 text-xs" />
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
            <span
              v-if="member.yunopassId"
              class="inline-flex items-center rounded-full bg-sky-500/15 px-2 py-0.5 font-mono text-[10px] font-medium text-sky-400"
            >
              YP #{{ member.yunopassUid ?? '?' }}
            </span>
            <span v-else class="inline-flex items-center rounded-full bg-canvas px-2 py-0.5 text-[10px] text-faint">
              未绑 YP
            </span>
            <span v-if="member.email" class="truncate text-[11px] text-faint">{{ member.email }}</span>
          </div>

          <div class="flex flex-wrap items-center gap-2 pt-0.5">
            <button
              type="button"
              class="inline-flex h-8 items-center gap-1 rounded-button border border-pujiang/35 bg-mist/60 px-3 text-[11px] font-medium text-pujiang hover:bg-pujiang hover:text-white"
              @click="openEditMemberModal(member)"
            >
              <FontAwesomeIcon icon="edit" class="h-2.5 w-2.5" />
              编辑
            </button>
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
              本地密码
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
        <table class="admin-table min-w-[1040px]">
          <thead>
            <tr>
              <th>成员</th>
              <th>职位 / 届数</th>
              <th>学籍号</th>
              <th>YunoPass 绑定</th>
              <th>状态</th>
              <th>账号角色</th>
              <th class="text-right">操作</th>
            </tr>
          </thead>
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
                <div v-if="member.yunopassId" class="min-w-0">
                  <span class="inline-flex items-center rounded-full bg-sky-500/15 px-2 py-0.5 font-mono text-[10px] font-medium text-sky-400">
                    YP #{{ member.yunopassUid ?? '?' }}
                  </span>
                  <p v-if="member.email" class="mt-0.5 max-w-[180px] truncate text-[10px] text-faint" :title="member.email">
                    {{ member.email }}
                    <span v-if="member.emailVerified" class="ml-1 text-emerald-400">已验证</span>
                  </p>
                </div>
                <span v-else class="inline-flex items-center rounded-full bg-canvas px-2 py-0.5 text-[10px] text-faint">
                  未绑定
                </span>
              </td>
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
                  <button
                    type="button"
                    :title="`编辑${member.name}（YMTV 本地与 YunoPass 字段）`"
                    class="inline-flex h-8 items-center gap-1 rounded-button border border-pujiang/35 bg-mist/60 px-2.5 text-[10px] font-medium text-pujiang hover:bg-pujiang hover:text-white"
                    @click="openEditMemberModal(member)"
                  >
                    <FontAwesomeIcon icon="edit" class="h-2.5 w-2.5" />
                    编辑
                  </button>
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
                    :title="`重置${member.name}的 YMTV 本地旧版密码（不影响 YunoPass 登录密码）`"
                    :aria-label="`重置${member.name}的本地旧版密码`"
                    class="inline-flex h-8 items-center gap-1 rounded-button border border-line bg-surface px-2.5 text-[10px] text-muted hover:border-pujiang/30 hover:text-pujiang"
                    :disabled="busy"
                    @click="handleResetPassword(member.id, member.name)"
                  >
                    <FontAwesomeIcon icon="key" class="h-2.5 w-2.5" />
                    本地密码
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

    <!-- YunoPass 用户池管理 Tab -->
    <section v-else class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="ypSearch" type="search" placeholder="搜索邮箱、昵称、@用户名、UID 或关联成员" class="field-input py-2 pl-9 text-xs" />
        </div>
        <div class="flex items-center gap-2">
          <button type="button" class="btn-secondary py-2 text-xs" :disabled="ypUsersLoading || !ypStatus?.connected" @click="loadYunoPassUsers">
            {{ ypUsersLoading ? '加载中…' : '刷新列表' }}
          </button>
          <button type="button" class="btn-primary py-2 text-xs" :disabled="!ypStatus?.connected" @click="openCreateYunoPassUserModal">
            新增 YunoPass 用户
          </button>
        </div>
      </div>

      <div v-if="!ypStatus?.connected" class="px-6 py-12 text-center">
        <p class="text-sm font-medium text-ink">YunoPass 池级管理接口尚未连接</p>
        <p class="mt-2 text-xs text-muted">
          请在 YMTV 后端配置 <span class="font-mono">YUNOPASS_CLIENT_SECRET</span>（或 <span class="font-mono">yunopass.client_secret</span>），并确保 YunoPass 中该客户端已设置 <span class="font-mono">allow_user_admin: true</span>。
        </p>
      </div>
      <div v-else-if="ypUsersError" class="px-6 py-12 text-center">
        <p class="text-xs text-danger">{{ ypUsersError }}</p>
      </div>
      <div v-else-if="ypUsersLoading" class="px-6 py-12 text-center">
        <p class="text-xs text-muted">正在加载 YunoPass 用户池数据…</p>
      </div>
      <div v-else-if="filteredYpUsers.length > 0" class="overflow-x-auto">
        <table class="admin-table min-w-[960px]">
          <thead>
            <tr>
              <th>UID / 账号</th>
              <th>邮箱（YunoPass）</th>
              <th>关联 YMTV 成员</th>
              <th>密码状态</th>
              <th>创建时间</th>
              <th class="text-right">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="u in filteredYpUsers" :key="u.id">
              <td>
                <div class="min-w-0">
                  <p class="text-xs font-medium text-ink">
                    {{ u.nickname || '未设置昵称' }}
                    <span class="ml-1.5 rounded bg-sky-500/15 px-1.5 py-0.5 font-mono text-[10px] text-sky-400">#{{ u.uid }}</span>
                  </p>
                  <p class="mt-0.5 font-mono text-[10px] text-faint">@{{ u.username }}</p>
                </div>
              </td>
              <td>
                <div class="flex items-center gap-1.5">
                  <span class="text-xs text-muted">{{ u.email }}</span>
                  <span
                    class="rounded-full px-1.5 py-0.5 text-[9px] font-medium"
                    :class="u.email_verified ? 'bg-emerald-500/15 text-emerald-400' : 'bg-amber-500/15 text-amber-400'"
                  >
                    {{ u.email_verified ? '已验证' : '未验证' }}
                  </span>
                </div>
              </td>
              <td>
                <template v-if="memberByYunoPassId.get(u.id)">
                  <RouterLink
                    :to="`/members/${memberByYunoPassId.get(u.id)!.id}`"
                    class="text-xs font-medium text-pujiang hover:underline"
                  >
                    {{ memberByYunoPassId.get(u.id)!.name }}
                  </RouterLink>
                  <p class="font-mono text-[10px] text-faint">{{ memberByYunoPassId.get(u.id)!.studentId }}</p>
                </template>
                <span v-else class="text-[11px] text-faint">未绑定</span>
              </td>
              <td>
                <span class="text-[11px]" :class="u.has_password ? 'text-muted' : 'text-faint'">
                  {{ u.has_password ? '已设密码' : '无密码' }}
                </span>
              </td>
              <td class="text-[11px] text-faint">
                {{ new Date(u.created_at).toLocaleDateString('zh-CN') }}
              </td>
              <td>
                <div class="flex items-center justify-end gap-1.5">
                  <button
                    type="button"
                    class="inline-flex h-8 items-center gap-1 rounded-button border border-sky-500/35 bg-sky-500/10 px-2.5 text-[10px] font-medium text-sky-400 hover:bg-sky-500 hover:text-white"
                    @click="openEditYunoPassUserModal(u)"
                  >
                    <FontAwesomeIcon icon="edit" class="h-2.5 w-2.5" />
                    编辑
                  </button>
                  <button
                    type="button"
                    class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-blush hover:text-danger disabled:opacity-30"
                    :disabled="busy"
                    :aria-label="`删除 YunoPass 用户 ${u.email}`"
                    @click="handleDeleteYunoPassUser(u)"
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
        <p class="text-xs text-muted">没有匹配的 YunoPass 用户</p>
      </div>
      <div v-if="ypStatus?.connected" class="border-t border-line/70 px-5 py-3 text-[10px] text-faint">
        用户池 {{ ypStatus.poolId }} · 共 {{ filteredYpUsers.length }} 个账号
      </div>
    </section>

    <!-- 成员综合编辑弹窗：分区展示 YMTV 本地字段 vs YunoPass 托管字段 -->
    <AppModal
      :open="editModalOpen"
      :title="editingMember ? `编辑成员：${editingMember.name}` : '编辑成员'"
      description="下方已按数据归属拆分，修改任一分区时请点击对应分区的保存按钮。"
      width-class="max-w-2xl"
      @close="editModalOpen = false"
    >
      <div v-if="editingMember" class="space-y-5">
        <!-- 分区 1：YMTV 本地托管 -->
        <section class="rounded-[var(--radius-md)] border border-line/80 bg-canvas p-4">
          <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <h3 class="text-[13px] font-semibold text-ink">站内档案资料</h3>
              <span class="rounded-full bg-mist px-2 py-0.5 text-[10px] font-semibold text-pujiang">YMTV 本地托管</span>
            </div>
            <span class="font-mono text-[10px] text-faint">ymtv.sqlite</span>
          </div>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">姓名</span>
              <input v-model="ymtvForm.name" type="text" maxlength="20" class="field-input py-2 text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">学籍号（7 位数字）</span>
              <input v-model="ymtvForm.studentId" type="text" inputmode="numeric" maxlength="7" class="field-input py-2 font-mono text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">届数</span>
              <input v-model.number="ymtvForm.cohort" type="number" min="2001" max="2101" class="field-input py-2 text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">岗位方向</span>
              <select v-model="ymtvForm.direction" class="field-input py-2 text-xs">
                <option v-for="pos in MEMBER_POSITIONS" :key="pos" :value="pos">{{ pos }}</option>
              </select>
            </label>
          </div>
          <label class="mt-3 block">
            <span class="mb-1 block text-[11px] font-medium text-faint">个人简介（最多 200 字）</span>
            <textarea v-model="ymtvForm.bio" rows="2" maxlength="200" class="field-input py-2 text-xs" />
          </label>
          <p v-if="ymtvError" class="mt-2 text-[11px] text-danger">{{ ymtvError }}</p>
          <div class="mt-3 flex justify-end">
            <button type="button" class="btn-primary py-2 text-xs" :disabled="ymtvSaving" @click="saveYmtvFields">
              {{ ymtvSaving ? '保存中…' : '保存 YMTV 本地资料' }}
            </button>
          </div>
        </section>

        <!-- 分区 2：YunoPass 托管 -->
        <section class="rounded-[var(--radius-md)] border border-sky-500/30 bg-sky-500/5 p-4">
          <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <h3 class="text-[13px] font-semibold text-ink">统一登录注册账号</h3>
              <span class="rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-400">YunoPass 托管</span>
            </div>
            <span class="font-mono text-[10px] text-faint">池：{{ ypStatus?.poolId || store.yunopassConfig.poolId }}</span>
          </div>

          <div v-if="!ypStatus?.connected" class="rounded-[var(--radius-inner-in-xl-p4)] border border-amber-500/30 bg-amber-500/10 p-3 text-[11px] text-amber-300">
            当前未连接 YunoPass 池级管理接口，无法直接编辑此区域。请配置 <span class="font-mono">YUNOPASS_CLIENT_SECRET</span> 并在 YunoPass 开启 <span class="font-mono">allow_user_admin: true</span>。
          </div>

          <!-- 已绑定 YunoPass 账号 -->
          <template v-else-if="editingMember.yunopassId">
            <div v-if="ypLoadingDetail" class="py-4 text-center text-xs text-muted">正在加载 YunoPass 账号详情…</div>
            <template v-else>
              <div class="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-[var(--radius-inner-in-xl-p4)] bg-surface/60 px-3 py-2 text-[10px] text-faint">
                <span>UID：<span class="font-mono text-ink">#{{ ypDetail?.uid ?? editingMember.yunopassUid }}</span></span>
                <span>ID：<span class="font-mono text-ink">{{ editingMember.yunopassId }}</span></span>
                <span>密码：<span class="text-ink">{{ ypDetail?.has_password ? '已设置' : '未设置' }}</span></span>
                <span v-if="ypDetail?.connected_apps?.length">
                  已连接应用：<span class="text-ink">{{ ypDetail.connected_apps.map((a) => a.app_name).join('、') }}</span>
                </span>
              </div>
              <div class="grid gap-3 sm:grid-cols-2">
                <label class="block">
                  <span class="mb-1 block text-[11px] font-medium text-faint">用户名（@handle）</span>
                  <input v-model="ypEditForm.username" type="text" class="field-input py-2 font-mono text-xs" />
                </label>
                <label class="block">
                  <span class="mb-1 block text-[11px] font-medium text-faint">YunoPass 昵称</span>
                  <input v-model="ypEditForm.nickname" type="text" class="field-input py-2 text-xs" />
                </label>
                <label class="block sm:col-span-2">
                  <span class="mb-1 block text-[11px] font-medium text-faint">登录邮箱（保存后同步至 YMTV）</span>
                  <input v-model="ypEditForm.email" type="email" class="field-input py-2 text-xs" />
                </label>
                <label class="block sm:col-span-2">
                  <span class="mb-1 block text-[11px] font-medium text-faint">重置 YunoPass 登录密码（留空则不修改）</span>
                  <input v-model="ypEditForm.password" type="password" placeholder="输入 6-72 位新密码，留空保持不变" class="field-input py-2 text-xs" />
                </label>
              </div>
              <label class="mt-3 flex items-center gap-2 text-xs text-muted">
                <input v-model="ypEditForm.emailVerified" type="checkbox" class="rounded border-line" />
                邮箱已验证（email_verified，同步至 YMTV）
              </label>
              <p v-if="ypError" class="mt-2 text-[11px] text-danger">{{ ypError }}</p>
              <div class="mt-3 flex justify-end">
                <button type="button" class="btn-primary py-2 text-xs" :disabled="ypSaving" @click="saveBoundYunoPassFields">
                  {{ ypSaving ? '保存中…' : '保存并同步 YunoPass 账号' }}
                </button>
              </div>
            </template>
          </template>

          <!-- 未绑定 YunoPass 账号：提供快速创建并绑定 -->
          <template v-else>
            <p class="mb-3 text-[11px] text-muted">该成员尚未绑定 YunoPass 账号。可直接在此创建并绑定到 <span class="font-mono text-ink">{{ editingMember.name }}</span>。</p>
            <div class="grid gap-3 sm:grid-cols-2">
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">用户名（默认学籍号）</span>
                <input v-model="ypBindForm.username" type="text" class="field-input py-2 font-mono text-xs" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">昵称</span>
                <input v-model="ypBindForm.nickname" type="text" class="field-input py-2 text-xs" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1 block text-[11px] font-medium text-faint">登录邮箱</span>
                <input v-model="ypBindForm.email" type="email" placeholder="example@domain.com" class="field-input py-2 text-xs" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1 block text-[11px] font-medium text-faint">初始密码（可选，6-72 位）</span>
                <input v-model="ypBindForm.password" type="password" placeholder="留空则用户可通过邮箱验证码登录" class="field-input py-2 text-xs" />
              </label>
            </div>
            <label class="mt-3 flex items-center gap-2 text-xs text-muted">
              <input v-model="ypBindForm.emailVerified" type="checkbox" class="rounded border-line" />
              标记邮箱为已验证
            </label>
            <p v-if="ypError" class="mt-2 text-[11px] text-danger">{{ ypError }}</p>
            <div class="mt-3 flex justify-end">
              <button type="button" class="btn-primary py-2 text-xs" :disabled="ypSaving" @click="createAndBindYunoPass">
                {{ ypSaving ? '创建中…' : '创建并绑定 YunoPass 账号' }}
              </button>
            </div>
          </template>
        </section>
      </div>
    </AppModal>

    <!-- YunoPass 独立新增/编辑弹窗 -->
    <AppModal
      :open="ypUserModalOpen"
      :title="ypUserModalMode === 'create' ? '新增 YunoPass 用户' : `编辑 YunoPass 用户 #${ypTargetUser?.uid ?? ''}`"
      :description="ypUserModalMode === 'create' ? `将在用户池 ${ypStatus?.poolId || store.yunopassConfig.poolId} 中直接创建账号。` : '修改邮箱或验证状态后将自动同步至已绑定的 YMTV 成员。'"
      width-class="max-w-lg"
      @close="ypUserModalOpen = false"
    >
      <form class="space-y-3" @submit.prevent="submitStandaloneYunoPassUser">
        <div class="grid gap-3 sm:grid-cols-2">
          <label class="block">
            <span class="mb-1 block text-[11px] font-medium text-faint">用户名（@handle，可选）</span>
            <input v-model="ypStandaloneForm.username" type="text" class="field-input py-2 font-mono text-xs" />
          </label>
          <label class="block">
            <span class="mb-1 block text-[11px] font-medium text-faint">昵称</span>
            <input v-model="ypStandaloneForm.nickname" type="text" class="field-input py-2 text-xs" />
          </label>
        </div>
        <label class="block">
          <span class="mb-1 block text-[11px] font-medium text-faint">电子邮箱</span>
          <input v-model="ypStandaloneForm.email" type="email" required class="field-input py-2 text-xs" />
        </label>
        <label class="block">
          <span class="mb-1 block text-[11px] font-medium text-faint">
            {{ ypUserModalMode === 'create' ? '初始密码（可选，6-72 位）' : '重置密码（留空则不修改）' }}
          </span>
          <input v-model="ypStandaloneForm.password" type="password" class="field-input py-2 text-xs" />
        </label>
        <label class="flex items-center gap-2 text-xs text-muted">
          <input v-model="ypStandaloneForm.emailVerified" type="checkbox" class="rounded border-line" />
          邮箱已验证（email_verified）
        </label>
        <p v-if="ypStandaloneError" class="text-[11px] text-danger">{{ ypStandaloneError }}</p>
        <div class="flex justify-end gap-2 pt-2">
          <button type="button" class="btn-secondary py-2 text-xs" @click="ypUserModalOpen = false">取消</button>
          <button type="submit" class="btn-primary py-2 text-xs" :disabled="ypStandaloneSaving">
            {{ ypStandaloneSaving ? '提交中…' : ypUserModalMode === 'create' ? '创建用户' : '保存修改' }}
          </button>
        </div>
      </form>
    </AppModal>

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
