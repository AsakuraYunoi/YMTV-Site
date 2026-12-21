<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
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
  '管理育明电视台 YMTV 成员资料、YunoPass 登录账号与入台注册方式。'
)

const store = useAppStore()
const toast = useToast()

// 视图切换与通用状态
const activeTab = ref<'members' | 'yunopass'>('members')
const showOwnershipLegend = ref(false)
const search = ref('')
const roleFilter = ref<'all' | RoleId | 'pending'>('all')
const busy = ref(false)

// 字段筛选：成员目录（覆盖 YMTV members 表全部字段）
type MemberColumnKey =
  | 'member'
  | 'id'
  | 'student_id'
  | 'cohort_direction'
  | 'yunopass'
  | 'yunopass_id'
  | 'email_verified'
  | 'approval_status'
  | 'role'
  | 'is_registered'
  | 'bio'
  | 'equipment_model_ids'
  | 'avatar_url'
  | 'banner_url'
  | 'created_at'

interface ColumnDef<K extends string> {
  key: K
  label: string
  defaultVisible: boolean
}

const MEMBER_COLUMNS: ColumnDef<MemberColumnKey>[] = [
  { key: 'member', label: '成员（头像/姓名）', defaultVisible: true },
  { key: 'id', label: '本地 ID', defaultVisible: false },
  { key: 'student_id', label: '学籍号', defaultVisible: true },
  { key: 'cohort_direction', label: '职位 / 届数', defaultVisible: true },
  { key: 'yunopass', label: 'YunoPass 绑定', defaultVisible: true },
  { key: 'yunopass_id', label: 'YunoPass ID', defaultVisible: false },
  { key: 'email_verified', label: '邮箱验证', defaultVisible: false },
  { key: 'approval_status', label: '状态', defaultVisible: true },
  { key: 'role', label: '账号角色', defaultVisible: true },
  { key: 'is_registered', label: '注册状态', defaultVisible: false },
  { key: 'bio', label: '个人简介', defaultVisible: false },
  { key: 'equipment_model_ids', label: '登记器材', defaultVisible: false },
  { key: 'avatar_url', label: '头像链接', defaultVisible: false },
  { key: 'banner_url', label: '头图链接', defaultVisible: false },
  { key: 'created_at', label: '加入时间', defaultVisible: true }
]

// 字段筛选：YunoPass 用户（覆盖 YunoPass users 表全部 12 个字段 + 关联本地成员）
type YpColumnKey =
  | 'uid'
  | 'id'
  | 'username'
  | 'user'
  | 'banner_url'
  | 'avatar_url'
  | 'email_verified'
  | 'has_password'
  | 'user_pool_id'
  | 'connected_apps'
  | 'linked_member'
  | 'created_at'
  | 'updated_at'

const YP_COLUMNS: ColumnDef<YpColumnKey>[] = [
  { key: 'uid', label: 'UID', defaultVisible: true },
  { key: 'id', label: '内部 ID', defaultVisible: false },
  { key: 'username', label: '用户名 (@handle)', defaultVisible: true },
  { key: 'user', label: '用户（头像/昵称/邮箱）', defaultVisible: true },
  { key: 'banner_url', label: '头图 S3 链接', defaultVisible: true },
  { key: 'avatar_url', label: '头像 S3 链接', defaultVisible: false },
  { key: 'email_verified', label: '邮箱验证', defaultVisible: false },
  { key: 'has_password', label: '密码状态', defaultVisible: false },
  { key: 'user_pool_id', label: '所属用户池', defaultVisible: false },
  { key: 'connected_apps', label: '已连接应用', defaultVisible: true },
  { key: 'linked_member', label: '关联 YMTV 成员', defaultVisible: true },
  { key: 'created_at', label: '注册时间', defaultVisible: true },
  { key: 'updated_at', label: '更新时间', defaultVisible: false }
]

const MEMBER_COLS_KEY = 'ymtv_members_columns_v1'
const YP_COLS_KEY = 'ymtv_yp_users_columns_v1'

function loadColumns<K extends string>(storageKey: string, defs: ColumnDef<K>[]): K[] {
  try {
    const raw = localStorage.getItem(storageKey)
    if (raw) {
      const parsed = JSON.parse(raw) as K[]
      const valid = new Set(defs.map((c) => c.key))
      const filtered = parsed.filter((k) => valid.has(k))
      if (filtered.length > 0) return filtered
    }
  } catch {
    // ignore storage errors
  }
  return defs.filter((c) => c.defaultVisible).map((c) => c.key)
}

function saveColumns<K extends string>(storageKey: string, cols: K[]) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(cols))
  } catch {
    // ignore storage errors
  }
}

const memberVisibleCols = ref<MemberColumnKey[]>(loadColumns(MEMBER_COLS_KEY, MEMBER_COLUMNS))
const ypVisibleCols = ref<YpColumnKey[]>(loadColumns(YP_COLS_KEY, YP_COLUMNS))
const showMemberColPicker = ref(false)
const showYpColPicker = ref(false)
const memberColPickerRef = ref<HTMLElement | null>(null)
const ypColPickerRef = ref<HTMLElement | null>(null)

function isMemberCol(key: MemberColumnKey) {
  return memberVisibleCols.value.includes(key)
}
function toggleMemberCol(key: MemberColumnKey) {
  const idx = memberVisibleCols.value.indexOf(key)
  if (idx >= 0) {
    if (memberVisibleCols.value.length <= 1) {
      toast.error('至少保留一列')
      return
    }
    memberVisibleCols.value.splice(idx, 1)
  } else {
    memberVisibleCols.value.push(key)
  }
  saveColumns(MEMBER_COLS_KEY, memberVisibleCols.value)
}
function selectAllMemberCols() {
  memberVisibleCols.value = MEMBER_COLUMNS.map((c) => c.key)
  saveColumns(MEMBER_COLS_KEY, memberVisibleCols.value)
}
function resetMemberCols() {
  memberVisibleCols.value = MEMBER_COLUMNS.filter((c) => c.defaultVisible).map((c) => c.key)
  saveColumns(MEMBER_COLS_KEY, memberVisibleCols.value)
}

function isYpCol(key: YpColumnKey) {
  return ypVisibleCols.value.includes(key)
}
function toggleYpCol(key: YpColumnKey) {
  const idx = ypVisibleCols.value.indexOf(key)
  if (idx >= 0) {
    if (ypVisibleCols.value.length <= 1) {
      toast.error('至少保留一列')
      return
    }
    ypVisibleCols.value.splice(idx, 1)
  } else {
    ypVisibleCols.value.push(key)
  }
  saveColumns(YP_COLS_KEY, ypVisibleCols.value)
}
function selectAllYpCols() {
  ypVisibleCols.value = YP_COLUMNS.map((c) => c.key)
  saveColumns(YP_COLS_KEY, ypVisibleCols.value)
}
function resetYpCols() {
  ypVisibleCols.value = YP_COLUMNS.filter((c) => c.defaultVisible).map((c) => c.key)
  saveColumns(YP_COLS_KEY, ypVisibleCols.value)
}

function onClickOutside(e: MouseEvent) {
  const target = e.target as Node
  if (showMemberColPicker.value && memberColPickerRef.value && !memberColPickerRef.value.contains(target)) {
    showMemberColPicker.value = false
  }
  if (showYpColPicker.value && ypColPickerRef.value && !ypColPickerRef.value.contains(target)) {
    showYpColPicker.value = false
  }
}

onMounted(async () => {
  document.addEventListener('click', onClickOutside)
  await loadYunoPassStatus()
})
onBeforeUnmount(() => {
  document.removeEventListener('click', onClickOutside)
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

const brokenYpAvatars = ref<Record<string, boolean>>({})
function onYpAvatarError(userId: string) {
  brokenYpAvatars.value[userId] = true
}

// 指定管理员
const assignModalOpen = ref(false)
const assignStudentId = ref('')
const assignSearch = ref('')
const assignError = ref('')

// 注册门槛
const regMode = ref<RegistrationMode>(store.registrationSettings.mode)
const inviteCodesText = ref((store.registrationSettings.inviteCodes?.length ? store.registrationSettings.inviteCodes : [store.registrationSettings.inviteCode ?? 'YMTV2026']).filter(Boolean).join('\n'))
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

// 独立 YunoPass 用户新增/编辑弹窗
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
    if (val.inviteCodes && val.inviteCodes.length > 0) {
      inviteCodesText.value = val.inviteCodes.join('\n')
    } else if (val.inviteCode) {
      inviteCodesText.value = val.inviteCode
    }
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
        String(member.yunopassUid ?? '').includes(keyword) ||
        member.id.toLowerCase().includes(keyword)
      if (!matchesSearch) return false
      if (roleFilter.value === 'pending') {
        return member.approvalStatus === 'pending' || member.staffApplicationStatus === 'pending'
      }
      if (roleFilter.value === 'all') return true
      return member.role === roleFilter.value && member.approvalStatus === 'approved'
    })
    .sort((a, b) => {
      if (a.approvalStatus === 'pending' && b.approvalStatus !== 'pending') return -1
      if (b.approvalStatus === 'pending' && a.approvalStatus !== 'pending') return 1
      return (a.yunopassUid ?? 999999999) - (b.yunopassUid ?? 999999999)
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
      u.id.toLowerCase().includes(kw) ||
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
      error: caught instanceof Error ? caught.message : '连不上 YunoPass'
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
    brokenYpAvatars.value = {}
  } catch (caught) {
    ypUsersError.value = caught instanceof Error ? caught.message : '拉取 YunoPass 用户失败了。'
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

async function saveRegSettings() {
  regSaving.value = true
  regMessage.value = ''
  try {
    const parsedCodes = inviteCodesText.value
      .split(/[\n,，;；]+/)
      .map((s) => s.trim())
      .filter(Boolean)
    await store.updateRegistrationSettings(
      regMode.value,
      parsedCodes[0] || undefined,
      parsedCodes
    )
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
      ypError.value = caught instanceof Error ? caught.message : '没拉到 YunoPass 那边的账号资料。'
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
    toast.success(`已保存「${ymtvForm.value.name.trim()}」的站内资料`)
    const latest = store.members.find((m) => m.id === editingMember.value?.id)
    if (latest) editingMember.value = latest
  } catch (caught) {
    ymtvError.value = caught instanceof Error ? caught.message : '保存失败。'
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
      ...(ypEditForm.value.password ? { password: ypEditForm.value.password } : {})
    }
    const updated = await store.updateYunoPassUser(editingMember.value.yunopassId, patch)
    ypDetail.value = updated
    ypEditForm.value.password = ''
    toast.success('已保存 YunoPass 账号并同步回来')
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
    ypError.value = '先填一个登录邮箱。'
    return
  }
  ypSaving.value = true
  ypError.value = ''
  try {
    const created = await store.createYunoPassUser({
      email: ypBindForm.value.email.trim(),
      nickname: ypBindForm.value.nickname.trim() || editingMember.value.name,
      username: ypBindForm.value.username.trim() || undefined,
      password: ypBindForm.value.password || undefined,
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
    toast.success(`已建好并绑定 YunoPass #${created.uid}`)
    const latest = store.members.find((m) => m.id === editingMember.value?.id)
    if (latest) editingMember.value = latest
    await loadYunoPassStatus()
    if (ypUsers.value.length > 0) await loadYunoPassUsers()
  } catch (caught) {
    ypError.value = caught instanceof Error ? caught.message : '创建并绑定失败。'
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
    ypStandaloneError.value = '邮箱不能为空。'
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
        password: ypStandaloneForm.value.password || undefined,
        emailVerified: ypStandaloneForm.value.emailVerified
      })
      toast.success(`已新建 YunoPass 用户 #${created.uid}`)
    } else if (ypTargetUser.value) {
      await store.updateYunoPassUser(ypTargetUser.value.id, {
        email: ypStandaloneForm.value.email.trim(),
        nickname: ypStandaloneForm.value.nickname.trim(),
        username: ypStandaloneForm.value.username.trim() || undefined,
        emailVerified: ypStandaloneForm.value.emailVerified,
        ...(ypStandaloneForm.value.password ? { password: ypStandaloneForm.value.password } : {})
      })
      toast.success('已更新 YunoPass 用户资料')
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
    ? `这个账号绑着 YMTV 成员「${linked.name}」。删除后只会解绑，TA 在 YMTV 的帖子和活动记录都会留着。`
    : '删掉后就找不回来了，确定要删除吗？'
  if (!window.confirm(`确定删除 YunoPass 用户 #${user.uid}（${user.email}）吗？\n\n${hint}`)) return
  busy.value = true
  try {
    await store.deleteYunoPassUser(user.id)
    toast.success(`已删除 YunoPass 用户 #${user.uid}`)
    await loadYunoPassUsers()
    await loadYunoPassStatus()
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
  const actionLabel = role === 'super_admin' ? `把「${member.name}」设为管理员` : `取消「${member.name}」的管理员身份`
  if (!window.confirm(`确定${actionLabel}吗？`)) return
  busy.value = true
  try {
    await store.updateMemberRole(memberId, role)
    toast.success(role === 'super_admin' ? `已把「${member.name}」设为管理员` : `已把「${member.name}」改回普通成员`)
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
    window.alert(caught instanceof Error ? caught.message : '操作失败。')
  } finally {
    busy.value = false
  }
}

async function handleResetPassword(memberId: string, memberName: string) {
  if (
    !window.confirm(
      `确定重置「${memberName}」的旧版学籍号密码吗？\n\n这不会动 TA 的 YunoPass 密码。如果要改统一登录密码，点「编辑」在右侧/下方分区改。`
    )
  ) {
    return
  }
  busy.value = true
  try {
    const res = await store.resetMemberPassword(memberId)
    window.alert(
      `「${memberName}」的旧版密码已重置。\n\n临时密码：${res.temporaryPassword}\n\n请发给本人（仅学籍号登录能用）。`
    )
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '重置失败。')
  } finally {
    busy.value = false
  }
}

async function removeMember(memberId: string) {
  const member = store.members.find((item) => item.id === memberId)
  if (!member) return
  if (member.role === 'super_admin' && adminCount.value <= 1) {
    window.alert('至少得留一位管理员。')
    return
  }
  if (!window.confirm(`确定移除「${member.name}」吗？TA 的帖子和互动也会一起删掉。`)) return
  busy.value = true
  try {
    await store.removeMember(memberId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '移除失败。')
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
      description="管站内成员资料，也能直接编辑 YunoPass 登录账号。表格右上角可以勾选想看的全部字段。"
    >
      <template #actions>
        <button type="button" class="btn-secondary" @click="showOwnershipLegend = !showOwnershipLegend">
          <FontAwesomeIcon icon="info-circle" class="h-3 w-3" />
          {{ showOwnershipLegend ? '收起说明' : '哪些字段归谁管？' }}
        </button>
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

    <!-- 字段归属说明卡片（更通俗） -->
    <section
      v-if="showOwnershipLegend"
      class="mb-5 rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5"
    >
      <h2 class="mb-3 text-[13px] font-semibold text-ink">简单来说，这些资料分两处存：</h2>
      <div class="grid gap-3 md:grid-cols-3">
        <div class="rounded-[var(--radius-md)] border border-sky-500/20 bg-sky-500/5 p-3.5">
          <span class="inline-flex items-center rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-400">
            归 YunoPass 管
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            负责登录和注册，存在用户池 <span class="font-mono text-ink">{{ ypStatus?.poolId || store.yunopassConfig.poolId }}</span> 里：UID、@用户名、邮箱、验证状态、昵称、统一登录密码、头像与头图。
          </p>
        </div>
        <div class="rounded-[var(--radius-md)] border border-line/70 bg-canvas/70 p-3.5">
          <span class="inline-flex items-center rounded-full bg-mist px-2 py-0.5 text-[10px] font-semibold text-pujiang">
            归 YMTV 自己管
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            只影响站内展示和权限：姓名、7 位学籍号、届数、职位、是不是管理员、审核状态、简介和登记的器材。
          </p>
        </div>
        <div class="rounded-[var(--radius-md)] border border-amber-500/20 bg-amber-500/5 p-3.5">
          <span class="inline-flex items-center rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-semibold text-amber-400">
            什么时候同步？
          </span>
          <p class="mt-2 text-[12px] leading-relaxed text-muted">
            成员重新登录、在后台编辑账号，或者你点开「YunoPass 用户」列表时，UID、邮箱、验证状态和头像头图会自动同步回 YMTV。
          </p>
        </div>
      </div>
    </section>

    <div class="mb-5 grid grid-cols-2 gap-3 sm:grid-cols-4">
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="users" class="h-3 w-3 text-pujiang" />正式在册</div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ approvedMembers.length }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="user-check" class="h-3 w-3 text-[var(--status-warn)]" />待审核</div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ pendingMembers.length }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="user-shield" class="h-3 w-3 text-pujiang" />管理员</div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ adminCount }}</p>
      </div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5">
        <div class="flex items-center gap-2 text-[11px] text-faint"><FontAwesomeIcon icon="link" class="h-3 w-3 text-sky-400" />已绑 YunoPass</div>
        <p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ boundCount }} <span class="text-xs font-normal text-faint">/ {{ positionCoverage }} 个岗位</span></p>
      </div>
    </div>

    <!-- YunoPass 管理接口连接状态 -->
    <section class="mb-5 flex flex-col gap-3 rounded-card border border-line/80 bg-surface px-4 py-3 shadow-soft sm:flex-row sm:items-center sm:justify-between sm:px-5">
      <div class="flex min-w-0 items-center gap-3">
        <span
          class="inline-block h-2 w-2 shrink-0 rounded-full"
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
            YunoPass 连接：
            <span v-if="ypStatusLoading" class="text-faint">检查中…</span>
            <span v-else-if="ypStatus?.connected" class="text-emerald-400">
              正常（池 {{ ypStatus.poolId }} · 共 {{ ypStatus.userCount ?? 0 }} 人）
            </span>
            <span v-else-if="!ypStatus?.configured" class="text-amber-400">还没填密钥</span>
            <span v-else class="text-amber-400">连不上</span>
          </p>
          <p v-if="!ypStatusLoading && ypStatus?.error" class="mt-0.5 break-words text-[11px] text-muted">
            {{ ypStatus.error }} — 去「后端设置 → YunoPass 接入」填好密钥，并在 YunoPass 应用里打开管理接口开关。
          </p>
          <p v-else class="mt-0.5 truncate text-[11px] text-faint">
            {{ ypStatus?.baseUrl || store.yunopassConfig.baseUrl }} · {{ ypStatus?.clientId || store.yunopassConfig.clientId }}
          </p>
        </div>
      </div>
      <button
        type="button"
        class="btn-secondary shrink-0 py-1.5 text-[11px]"
        :disabled="ypStatusLoading"
        @click="loadYunoPassStatus"
      >
        刷新状态
      </button>
    </section>

    <!-- 入台注册门槛设置 -->
    <section class="mb-5 rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
      <div class="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div class="min-w-0">
          <h2 class="text-sm font-semibold text-ink">新成员怎么加入</h2>
          <p class="mt-1 text-[12px] text-faint">{{ REGISTRATION_MODE_META[regMode]?.description }}</p>
        </div>
        <div class="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-end">
          <label class="block w-full sm:w-auto">
            <span class="mb-1.5 block text-[11px] font-medium text-faint">加入方式</span>
            <select v-model="regMode" class="field-input py-2 text-xs">
              <option value="open">直接加入</option>
              <option value="invite">凭邀请码加入</option>
              <option value="approval">管理员审核通过后加入</option>
            </select>
          </label>
          <label class="block w-full sm:w-auto">
            <span class="mb-1.5 block text-[11px] font-medium text-faint">台员邀请码（每行一个，可填多个）</span>
            <textarea
              v-model="inviteCodesText"
              rows="2"
              placeholder="如 YMTV2026&#10;YMTV2027"
              class="field-input w-full resize-y py-1.5 font-mono text-xs leading-5 sm:w-52"
            />
          </label>
          <button type="button" class="btn-primary w-full justify-center py-2 text-xs sm:w-auto" :disabled="regSaving" @click="saveRegSettings">
            {{ regSaving ? '保存中…' : '保存' }}
          </button>
        </div>
      </div>
      <p v-if="regMessage" class="mt-3 text-[11px] text-pujiang">{{ regMessage }}</p>
    </section>

    <!-- 视图切换：成员目录 / YunoPass 用户 -->
    <div class="mb-3 flex w-fit flex-wrap items-center gap-1 rounded-button border border-line bg-surface p-1">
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
      <div class="flex flex-col gap-3 border-b border-line/70 px-4 py-3.5 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="search" type="search" placeholder="搜姓名、学籍号、邮箱、UID 或 ID" aria-label="搜索成员" class="field-input py-2 pl-9 text-xs" />
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <!-- 显示字段选择器 -->
          <div ref="memberColPickerRef" class="relative">
            <button
              type="button"
              class="btn-secondary py-2 text-[11px]"
              @click.stop="showMemberColPicker = !showMemberColPicker"
            >
              <FontAwesomeIcon icon="sliders-h" class="h-3 w-3" />
              显示字段 ({{ memberVisibleCols.length }}/{{ MEMBER_COLUMNS.length }})
            </button>
            <div
              v-if="showMemberColPicker"
              class="absolute right-0 top-[calc(100%+6px)] z-40 w-56 overflow-hidden rounded-[var(--radius-md)] border border-line bg-surface shadow-xl"
            >
              <div class="flex items-center justify-between border-b border-line/70 bg-canvas px-3 py-2 text-[11px]">
                <span class="font-medium text-muted">成员表字段</span>
                <div class="flex gap-2">
                  <button type="button" class="text-apple-link hover:underline" @click="selectAllMemberCols">全选</button>
                  <button type="button" class="text-apple-link hover:underline" @click="resetMemberCols">默认</button>
                </div>
              </div>
              <div class="max-h-72 overflow-y-auto p-1.5">
                <label
                  v-for="col in MEMBER_COLUMNS"
                  :key="col.key"
                  class="flex cursor-pointer items-center gap-2 rounded-button px-2 py-1.5 text-[12px] text-ink hover:bg-canvas"
                >
                  <input type="checkbox" :checked="isMemberCol(col.key)" class="rounded border-line" @change="toggleMemberCol(col.key)" />
                  <span>{{ col.label }}</span>
                </label>
              </div>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-1 rounded-button border border-line bg-canvas/60 p-1">
            <button
              v-for="filter in [
                { id: 'all', label: '全部' },
                { id: 'pending', label: `待审核 (${pendingMembers.length})` },
                { id: 'guest', label: '游客' },
                { id: 'member', label: '台员' },
                { id: 'super_admin', label: '管理员' }
              ]"
              :key="filter.id"
              type="button"
              class="whitespace-nowrap rounded-[7px] px-2.5 py-1 text-[11px] font-medium"
              :class="roleFilter === filter.id ? 'bg-surface text-pujiang shadow-soft' : 'text-muted hover:text-ink'"
              @click="roleFilter = filter.id as 'all' | RoleId | 'pending'"
            >
              {{ filter.label }}
            </button>
          </div>
        </div>
      </div>

      <!-- 桌面端 & 横向滚动全字段表格 -->
      <div v-if="members.length > 0" class="overflow-x-auto">
        <table class="admin-table min-w-[920px]">
          <thead>
            <tr>
              <th v-if="isMemberCol('member')">成员</th>
              <th v-if="isMemberCol('id')">本地 ID</th>
              <th v-if="isMemberCol('student_id')">学籍号</th>
              <th v-if="isMemberCol('cohort_direction')">职位 / 届数</th>
              <th v-if="isMemberCol('yunopass')">YunoPass 绑定</th>
              <th v-if="isMemberCol('yunopass_id')">YunoPass ID</th>
              <th v-if="isMemberCol('email_verified')">邮箱验证</th>
              <th v-if="isMemberCol('approval_status')">状态</th>
              <th v-if="isMemberCol('role')">角色</th>
              <th v-if="isMemberCol('is_registered')">已注册</th>
              <th v-if="isMemberCol('bio')">简介</th>
              <th v-if="isMemberCol('equipment_model_ids')">登记器材</th>
              <th v-if="isMemberCol('avatar_url')">头像链接</th>
              <th v-if="isMemberCol('banner_url')">头图链接</th>
              <th v-if="isMemberCol('created_at')">加入时间</th>
              <th class="text-right">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="member in members" :key="member.id">
              <td v-if="isMemberCol('member')">
                <div class="flex items-center gap-3">
                  <AvatarBadge :member="member" :size="34" />
                  <div class="min-w-0">
                    <RouterLink :to="`/members/${member.id}`" class="whitespace-nowrap text-xs font-medium text-ink hover:text-pujiang">
                      {{ member.name }}
                      <span v-if="member.id === store.currentUser?.id" class="ml-1.5 text-[10px] font-normal text-faint">当前账号</span>
                    </RouterLink>
                  </div>
                </div>
              </td>
              <td v-if="isMemberCol('id')">
                <button
                  type="button"
                  class="inline-flex items-center gap-1 font-mono text-[11px] text-faint hover:text-ink"
                  :title="`点击复制完整 ID：${member.id}`"
                  @click="copyText(member.id, '本地 ID')"
                >
                  {{ member.id.slice(0, 8) }}…
                </button>
              </td>
              <td v-if="isMemberCol('student_id')">
                <span class="font-mono text-[11px] tracking-[0.06em] text-muted">{{ member.studentId }}</span>
              </td>
              <td v-if="isMemberCol('cohort_direction')" class="whitespace-nowrap text-xs text-muted">
                {{ member.direction }} · {{ member.cohort }} 届
              </td>
              <td v-if="isMemberCol('yunopass')">
                <div v-if="member.yunopassId" class="min-w-0">
                  <span class="inline-flex items-center rounded-full bg-sky-500/15 px-2 py-0.5 font-mono text-[10px] font-medium text-sky-400">
                    YP #{{ member.yunopassUid ?? '?' }}
                  </span>
                  <p v-if="member.email" class="mt-0.5 max-w-[180px] truncate text-[10px] text-faint" :title="member.email">
                    {{ member.email }}
                  </p>
                </div>
                <span v-else class="inline-flex items-center rounded-full bg-canvas px-2 py-0.5 text-[10px] text-faint">未绑定</span>
              </td>
              <td v-if="isMemberCol('yunopass_id')">
                <button
                  v-if="member.yunopassId"
                  type="button"
                  class="font-mono text-[11px] text-faint hover:text-ink"
                  :title="`点击复制：${member.yunopassId}`"
                  @click="copyText(member.yunopassId, 'YunoPass ID')"
                >
                  {{ member.yunopassId.slice(0, 8) }}…
                </button>
                <span v-else class="text-[11px] text-faint">—</span>
              </td>
              <td v-if="isMemberCol('email_verified')">
                <span
                  class="inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-medium"
                  :class="member.emailVerified ? 'bg-emerald-500/12 text-emerald-400' : 'bg-canvas text-faint'"
                >
                  {{ member.emailVerified ? '已验证' : '未验证' }}
                </span>
              </td>
              <td v-if="isMemberCol('approval_status')" class="whitespace-nowrap">
                <span
                  class="inline-flex items-center whitespace-nowrap rounded-full px-2.5 py-0.5 text-[10px] font-medium"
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
              <td v-if="isMemberCol('role')">
                <div class="flex items-center gap-2 whitespace-nowrap">
                  <span
                    class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                    :class="
                      member.role === 'super_admin'
                        ? 'bg-pujiang text-white'
                        : member.role === 'guest'
                          ? 'bg-amber-500/15 text-amber-400'
                          : 'bg-canvas text-muted'
                    "
                  >
                    {{ member.role === 'super_admin' ? '管理员' : member.role === 'guest' ? '游客' : '台员' }}
                  </span>
                  <button
                    v-if="member.approvalStatus === 'approved' && member.role !== 'super_admin'"
                    type="button"
                    class="inline-flex h-6 items-center rounded-full border border-apple-link/40 px-2 text-[10px] font-medium text-apple-link hover:bg-pujiang hover:text-white disabled:opacity-40"
                    :disabled="busy"
                    @click="changeRole(member.id, 'super_admin')"
                  >
                    设为管理员
                  </button>
                  <button
                    v-else-if="member.approvalStatus === 'approved' && member.role === 'super_admin' && member.id !== store.currentUser?.id && adminCount > 1"
                    type="button"
                    class="inline-flex h-6 items-center rounded-full border border-line px-2 text-[10px] text-faint hover:border-danger/40 hover:text-danger disabled:opacity-40"
                    :disabled="busy"
                    @click="changeRole(member.id, 'member')"
                  >
                    取消管理员
                  </button>
                </div>
              </td>
              <td v-if="isMemberCol('is_registered')" class="text-[11px] text-muted">
                {{ member.isRegistered ? '是' : '否' }}
              </td>
              <td v-if="isMemberCol('bio')" class="max-w-[200px] truncate text-[11px] text-muted" :title="member.bio">
                {{ member.bio || '—' }}
              </td>
              <td v-if="isMemberCol('equipment_model_ids')" class="whitespace-nowrap font-mono text-[11px] text-muted">
                {{ member.equipmentModelIds?.length ?? 0 }} 件
              </td>
              <td v-if="isMemberCol('avatar_url')">
                <div v-if="safeMediaUrl(member.avatar)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(member.avatar)" target="_blank" rel="noopener noreferrer" class="max-w-[150px] truncate font-mono text-[11px] text-apple-link hover:underline" :title="member.avatar ?? ''">
                    {{ shortUrlLabel(member.avatar) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(member.avatar), '头像链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>
              <td v-if="isMemberCol('banner_url')">
                <div v-if="safeMediaUrl(member.banner)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(member.banner)" target="_blank" rel="noopener noreferrer" class="max-w-[150px] truncate font-mono text-[11px] text-apple-link hover:underline" :title="member.banner ?? ''">
                    {{ shortUrlLabel(member.banner) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(member.banner), '头图链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>
              <td v-if="isMemberCol('created_at')" class="whitespace-nowrap font-mono text-[11px] text-faint">
                {{ formatDateTime(member.createdAt) }}
              </td>
              <td>
                <div class="flex items-center justify-end gap-1.5 whitespace-nowrap">
                  <button
                    type="button"
                    class="inline-flex h-8 items-center gap-1 rounded-button border border-pujiang/35 bg-mist/60 px-2.5 text-[10px] font-medium text-pujiang hover:bg-pujiang hover:text-white"
                    @click="openEditMemberModal(member)"
                  >
                    <FontAwesomeIcon icon="edit" class="h-2.5 w-2.5" />
                    编辑
                  </button>
                  <template v-if="member.approvalStatus === 'pending' || member.staffApplicationStatus === 'pending'">
                    <button type="button" class="rounded-button bg-pujiang px-2.5 py-1.5 text-[10px] font-medium text-white hover:bg-pujiang-light" :disabled="busy" @click="changeApproval(member.id, 'approved')">{{ member.staffApplicationStatus === 'pending' ? '通过转台员' : '通过' }}</button>
                    <button type="button" class="rounded-button border border-danger/30 bg-surface px-2.5 py-1.5 text-[10px] font-medium text-danger hover:bg-blush" :disabled="busy" @click="changeApproval(member.id, 'rejected')">拒绝</button>
                  </template>
                  <button
                    v-if="member.approvalStatus === 'approved'"
                    type="button"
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
      <div v-else class="px-6 py-12 text-center">
        <p class="text-xs text-muted">没有找到符合条件的成员</p>
      </div>
      <div class="border-t border-line/70 px-5 py-3 text-[11px] text-faint">共 {{ members.length }} 位成员</div>
    </section>

    <!-- YunoPass 用户池管理 Tab（全部 12 个表字段 + 关联 YMTV 成员） -->
    <section v-else class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/70 px-4 py-3.5 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <div class="relative min-w-0 flex-1 sm:max-w-xs">
          <FontAwesomeIcon icon="search" class="pointer-events-none absolute left-3 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
          <input v-model="ypSearch" type="search" placeholder="搜 UID、ID、邮箱、昵称、@用户名或成员名" class="field-input py-2 pl-9 text-xs" />
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <div ref="ypColPickerRef" class="relative">
            <button
              type="button"
              class="btn-secondary py-2 text-[11px]"
              @click.stop="showYpColPicker = !showYpColPicker"
            >
              <FontAwesomeIcon icon="sliders-h" class="h-3 w-3" />
              显示字段 ({{ ypVisibleCols.length }}/{{ YP_COLUMNS.length }})
            </button>
            <div
              v-if="showYpColPicker"
              class="absolute right-0 top-[calc(100%+6px)] z-40 w-56 overflow-hidden rounded-[var(--radius-md)] border border-line bg-surface shadow-xl"
            >
              <div class="flex items-center justify-between border-b border-line/70 bg-canvas px-3 py-2 text-[11px]">
                <span class="font-medium text-muted">YunoPass 用户表字段</span>
                <div class="flex gap-2">
                  <button type="button" class="text-apple-link hover:underline" @click="selectAllYpCols">全选</button>
                  <button type="button" class="text-apple-link hover:underline" @click="resetYpCols">默认</button>
                </div>
              </div>
              <div class="max-h-72 overflow-y-auto p-1.5">
                <label
                  v-for="col in YP_COLUMNS"
                  :key="col.key"
                  class="flex cursor-pointer items-center gap-2 rounded-button px-2 py-1.5 text-[12px] text-ink hover:bg-canvas"
                >
                  <input type="checkbox" :checked="isYpCol(col.key)" class="rounded border-line" @change="toggleYpCol(col.key)" />
                  <span>{{ col.label }}</span>
                </label>
              </div>
            </div>
          </div>

          <button type="button" class="btn-secondary py-2 text-xs" :disabled="ypUsersLoading || !ypStatus?.connected" @click="loadYunoPassUsers">
            {{ ypUsersLoading ? '加载中…' : '刷新并同步' }}
          </button>
          <button type="button" class="btn-primary py-2 text-xs" :disabled="!ypStatus?.connected" @click="openCreateYunoPassUserModal">
            新增用户
          </button>
        </div>
      </div>

      <div v-if="!ypStatus?.connected" class="px-6 py-12 text-center">
        <p class="text-sm font-medium text-ink">还没连上 YunoPass 管理接口</p>
        <p class="mt-2 text-xs text-muted">
          去「后端设置 → YunoPass 接入」填好 Client Secret，并确认 YunoPass 里这个应用已经开了「管理接口」开关。
        </p>
      </div>
      <div v-else-if="ypUsersError" class="px-6 py-12 text-center">
        <p class="text-xs text-danger">{{ ypUsersError }}</p>
      </div>
      <div v-else-if="ypUsersLoading" class="px-6 py-12 text-center">
        <p class="text-xs text-muted">正在加载 YunoPass 用户数据…</p>
      </div>
      <div v-else-if="filteredYpUsers.length > 0" class="overflow-x-auto">
        <table class="admin-table min-w-[920px]">
          <thead>
            <tr>
              <th v-if="isYpCol('uid')">UID</th>
              <th v-if="isYpCol('id')">内部 ID</th>
              <th v-if="isYpCol('username')">用户名</th>
              <th v-if="isYpCol('user')">用户</th>
              <th v-if="isYpCol('banner_url')">头图 S3 链接</th>
              <th v-if="isYpCol('avatar_url')">头像 S3 链接</th>
              <th v-if="isYpCol('email_verified')">邮箱验证</th>
              <th v-if="isYpCol('has_password')">密码状态</th>
              <th v-if="isYpCol('user_pool_id')">所属用户池</th>
              <th v-if="isYpCol('connected_apps')">已连接应用</th>
              <th v-if="isYpCol('linked_member')">关联 YMTV 成员</th>
              <th v-if="isYpCol('created_at')">注册时间</th>
              <th v-if="isYpCol('updated_at')">更新时间</th>
              <th class="text-right">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="u in filteredYpUsers" :key="u.id">
              <td v-if="isYpCol('uid')">
                <code class="rounded bg-sky-500/15 px-1.5 py-0.5 font-mono text-[11px] font-medium text-sky-400">#{{ u.uid }}</code>
              </td>
              <td v-if="isYpCol('id')">
                <button
                  type="button"
                  class="font-mono text-[11px] text-faint hover:text-ink"
                  :title="`点击复制完整 ID：${u.id}`"
                  @click="copyText(u.id, '内部 ID')"
                >
                  {{ u.id.slice(0, 10) }}…
                </button>
              </td>
              <td v-if="isYpCol('username')">
                <code class="whitespace-nowrap font-mono text-[11px] text-ink">@{{ u.username || '—' }}</code>
              </td>
              <td v-if="isYpCol('user')">
                <div class="flex items-center gap-2.5">
                  <div class="flex h-8 w-8 shrink-0 items-center justify-center overflow-hidden rounded-full border border-line/80 bg-canvas text-[11px] font-semibold text-ink">
                    <img
                      v-if="safeMediaUrl(u.avatar_url) && !brokenYpAvatars[u.id]"
                      :src="safeMediaUrl(u.avatar_url)"
                      :alt="u.nickname || u.email"
                      class="h-full w-full object-cover"
                      loading="lazy"
                      @error="onYpAvatarError(u.id)"
                    />
                    <span v-else>{{ (u.nickname || u.email).charAt(0).toUpperCase() }}</span>
                  </div>
                  <div class="min-w-0">
                    <p class="whitespace-nowrap text-xs font-medium text-ink">{{ u.nickname || '未设置昵称' }}</p>
                    <p class="font-mono text-[10px] text-faint">{{ u.email }}</p>
                  </div>
                </div>
              </td>
              <td v-if="isYpCol('banner_url')">
                <div v-if="safeMediaUrl(u.banner_url)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(u.banner_url)" target="_blank" rel="noopener noreferrer" class="max-w-[160px] truncate font-mono text-[11px] text-apple-link hover:underline" :title="u.banner_url ?? ''">
                    {{ shortUrlLabel(u.banner_url) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(u.banner_url), '头图链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>
              <td v-if="isYpCol('avatar_url')">
                <div v-if="safeMediaUrl(u.avatar_url)" class="flex items-center gap-1.5">
                  <a :href="safeMediaUrl(u.avatar_url)" target="_blank" rel="noopener noreferrer" class="max-w-[160px] truncate font-mono text-[11px] text-apple-link hover:underline" :title="u.avatar_url ?? ''">
                    {{ shortUrlLabel(u.avatar_url) }}
                  </a>
                  <button type="button" class="text-[10px] text-faint hover:text-ink" @click="copyText(safeMediaUrl(u.avatar_url), '头像链接')">复制</button>
                </div>
                <span v-else class="text-[11px] text-faint">未设置</span>
              </td>
              <td v-if="isYpCol('email_verified')">
                <span
                  class="rounded-full px-2 py-0.5 text-[10px] font-medium"
                  :class="u.email_verified ? 'bg-emerald-500/15 text-emerald-400' : 'bg-amber-500/15 text-amber-400'"
                >
                  {{ u.email_verified ? '已验证' : '未验证' }}
                </span>
              </td>
              <td v-if="isYpCol('has_password')">
                <span class="rounded-full bg-canvas px-2 py-0.5 text-[10px] text-muted">
                  {{ u.has_password ? '已设密码' : '无密码' }}
                </span>
              </td>
              <td v-if="isYpCol('user_pool_id')">
                <code class="rounded bg-canvas px-1.5 py-0.5 font-mono text-[10px] text-muted">{{ u.user_pool_id }}</code>
              </td>
              <td v-if="isYpCol('connected_apps')">
                <div v-if="u.connected_apps && u.connected_apps.length > 0" class="flex flex-wrap gap-1">
                  <span
                    v-for="app in u.connected_apps"
                    :key="app.client_id"
                    class="rounded bg-mist px-1.5 py-0.5 text-[10px] font-medium text-pujiang"
                    :title="`Client ID: ${app.client_id}`"
                  >
                    {{ app.app_name }}
                  </span>
                </div>
                <span v-else class="text-[11px] text-faint">暂未连接</span>
              </td>
              <td v-if="isYpCol('linked_member')">
                <template v-if="memberByYunoPassId.get(u.id)">
                  <RouterLink :to="`/members/${memberByYunoPassId.get(u.id)!.id}`" class="whitespace-nowrap text-xs font-medium text-pujiang hover:underline">
                    {{ memberByYunoPassId.get(u.id)!.name }}
                  </RouterLink>
                  <p class="font-mono text-[10px] text-faint">{{ memberByYunoPassId.get(u.id)!.studentId }}</p>
                </template>
                <span v-else class="text-[11px] text-faint">未绑定</span>
              </td>
              <td v-if="isYpCol('created_at')" class="whitespace-nowrap font-mono text-[11px] text-faint">
                {{ formatDateTime(u.created_at) }}
              </td>
              <td v-if="isYpCol('updated_at')" class="whitespace-nowrap font-mono text-[11px] text-faint">
                {{ formatDateTime(u.updated_at) }}
              </td>
              <td>
                <div class="flex items-center justify-end gap-1.5 whitespace-nowrap">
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
      <div v-if="ypStatus?.connected" class="border-t border-line/70 px-5 py-3 text-[11px] text-faint">
        用户池 {{ ypStatus.poolId }} · 共 {{ filteredYpUsers.length }} 个账号
      </div>
    </section>

    <!-- 成员综合编辑弹窗 -->
    <AppModal
      :open="editModalOpen"
      :title="editingMember ? `编辑成员：${editingMember.name}` : '编辑成员'"
      description="下面分成站内资料和 YunoPass 登录账号两块，改哪块点哪块的保存就行。"
      width-class="max-w-2xl"
      @close="editModalOpen = false"
    >
      <div v-if="editingMember" class="space-y-5">
        <section class="rounded-[var(--radius-md)] border border-line/80 bg-canvas p-4">
          <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <h3 class="text-[13px] font-semibold text-ink">站内资料</h3>
              <span class="rounded-full bg-mist px-2 py-0.5 text-[10px] font-semibold text-pujiang">归 YMTV 管</span>
            </div>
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
              {{ ymtvSaving ? '保存中…' : '保存站内资料' }}
            </button>
          </div>
        </section>

        <section class="rounded-[var(--radius-md)] border border-sky-500/30 bg-sky-500/5 p-4">
          <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <h3 class="text-[13px] font-semibold text-ink">YunoPass 登录账号</h3>
              <span class="rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-400">归 YunoPass 管</span>
            </div>
            <span class="font-mono text-[10px] text-faint">池：{{ ypStatus?.poolId || store.yunopassConfig.poolId }}</span>
          </div>

          <div v-if="!ypStatus?.connected" class="rounded-[var(--radius-inner-in-xl-p4)] border border-amber-500/30 bg-amber-500/10 p-3 text-[11px] text-amber-300">
            现在还没连上 YunoPass，先去「后端设置 → YunoPass 接入」配好密钥再编辑这里。
          </div>

          <template v-else-if="editingMember.yunopassId">
            <div v-if="ypLoadingDetail" class="py-4 text-center text-xs text-muted">正在加载账号资料…</div>
            <template v-else>
              <div class="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-[var(--radius-inner-in-xl-p4)] bg-surface/60 px-3 py-2 text-[10px] text-faint">
                <span>UID：<span class="font-mono text-ink">#{{ ypDetail?.uid ?? editingMember.yunopassUid }}</span></span>
                <span>ID：<span class="font-mono text-ink">{{ editingMember.yunopassId }}</span></span>
                <span>密码：<span class="text-ink">{{ ypDetail?.has_password ? '已设置' : '未设置' }}</span></span>
                <span v-if="ypDetail?.connected_apps?.length">
                  已连应用：<span class="text-ink">{{ ypDetail.connected_apps.map((a) => a.app_name).join('、') }}</span>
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
                  <span class="mb-1 block text-[11px] font-medium text-faint">登录邮箱（保存后会同步回 YMTV）</span>
                  <input v-model="ypEditForm.email" type="email" class="field-input py-2 text-xs" />
                </label>
                <label class="block sm:col-span-2">
                  <span class="mb-1 block text-[11px] font-medium text-faint">改统一登录密码（留空不改）</span>
                  <input v-model="ypEditForm.password" type="password" placeholder="6-72 位新密码" class="field-input py-2 text-xs" />
                </label>
              </div>
              <label class="mt-3 flex items-center gap-2 text-xs text-muted">
                <input v-model="ypEditForm.emailVerified" type="checkbox" class="rounded border-line" />
                标记邮箱已验证
              </label>
              <p v-if="ypError" class="mt-2 text-[11px] text-danger">{{ ypError }}</p>
              <div class="mt-3 flex justify-end">
                <button type="button" class="btn-primary py-2 text-xs" :disabled="ypSaving" @click="saveBoundYunoPassFields">
                  {{ ypSaving ? '保存中…' : '保存并同步' }}
                </button>
              </div>
            </template>
          </template>

          <template v-else>
            <p class="mb-3 text-[11px] text-muted">这位成员还没绑 YunoPass 账号，可以直接建一个绑上去。</p>
            <div class="grid gap-3 sm:grid-cols-2">
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">用户名（默认用学籍号）</span>
                <input v-model="ypBindForm.username" type="text" class="field-input py-2 font-mono text-xs" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">昵称</span>
                <input v-model="ypBindForm.nickname" type="text" class="field-input py-2 text-xs" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1 block text-[11px] font-medium text-faint">登录邮箱</span>
                <input v-model="ypBindForm.email" type="email" placeholder="填常用邮箱" class="field-input py-2 text-xs" />
              </label>
              <label class="block sm:col-span-2">
                <span class="mb-1 block text-[11px] font-medium text-faint">初始密码（可选）</span>
                <input v-model="ypBindForm.password" type="password" placeholder="留空也能用邮箱验证码登录" class="field-input py-2 text-xs" />
              </label>
            </div>
            <label class="mt-3 flex items-center gap-2 text-xs text-muted">
              <input v-model="ypBindForm.emailVerified" type="checkbox" class="rounded border-line" />
              标记邮箱已验证
            </label>
            <p v-if="ypError" class="mt-2 text-[11px] text-danger">{{ ypError }}</p>
            <div class="mt-3 flex justify-end">
              <button type="button" class="btn-primary py-2 text-xs" :disabled="ypSaving" @click="createAndBindYunoPass">
                {{ ypSaving ? '创建中…' : '创建并绑定' }}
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
      :description="ypUserModalMode === 'create' ? `会直接建在用户池 ${ypStatus?.poolId || store.yunopassConfig.poolId} 里。` : '改完邮箱或验证状态会自动同步给绑定的成员。'"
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
            {{ ypUserModalMode === 'create' ? '初始密码（可选，6-72 位）' : '重置密码（留空不改）' }}
          </span>
          <input v-model="ypStandaloneForm.password" type="password" class="field-input py-2 text-xs" />
        </label>
        <label class="flex items-center gap-2 text-xs text-muted">
          <input v-model="ypStandaloneForm.emailVerified" type="checkbox" class="rounded border-line" />
          标记邮箱已验证
        </label>
        <p v-if="ypStandaloneError" class="text-[11px] text-danger">{{ ypStandaloneError }}</p>
        <div class="flex justify-end gap-2 pt-2">
          <button type="button" class="btn-secondary py-2 text-xs" @click="ypUserModalOpen = false">取消</button>
          <button type="submit" class="btn-primary py-2 text-xs" :disabled="ypStandaloneSaving">
            {{ ypStandaloneSaving ? '提交中…' : ypUserModalMode === 'create' ? '创建' : '保存' }}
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
              class="h-8 w-full rounded-full border border-line bg-surface px-3 text-[12px] text-ink placeholder:text-faint focus:border-pujiang focus:outline-none sm:w-44"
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
