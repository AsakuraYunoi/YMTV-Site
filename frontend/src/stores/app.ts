import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type {
  Activity,
  AdminMemberPatch,
  AdminYunoPassCreateUserInput,
  AdminYunoPassUserPatch,
  ApprovalStatus,
  BootstrapData,
  CarouselSlide,
  CopyStatus,
  Crew,
  EquipmentBrand,
  ForumBoardDef,
  GearLoan,
  MediaType,
  Member,
  NoteDetail,
  NoteSummary,
  NotesQuery,
  Notification,
  PaginatedNotes,
  PermissionDefinition,
  PublicMemberProfile,
  RegistrationMode,
  RegistrationSettings,
  RoleDefinition,
  RoleId,
  StationGear,
  StorageCard,
  YunoPassAdminStatus,
  YunoPassAdminUser,
  YunoPassAdminUsersResponse,
  YunoPassConfig
} from '../types'
import { apiRequest } from '../lib/api'
import { BOARD_META, CATEGORIES, FORUM_BOARDS } from '../lib/constants'
import { uploadFile, uploadImageWithOptionalOriginal, type UploadKind, type UploadOptions } from '../lib/media'
import {
  fetchRuntimeConfig as yunopassFetchRuntimeConfig,
  isPlaceholderEmail,
  passwordLogin as yunopassPasswordLogin,
  registerWithEmail as yunopassRegisterWithEmail,
  setYunoPassUnauthorizedHandler
} from '../lib/yunopass'

const DEFAULT_YUNOPASS_CONFIG: YunoPassConfig = {
  baseUrl: 'https://account.yunoi.online',
  clientId: 'YMTV-web',
  poolId: 'YMTV',
  turnstileSiteKey: '0x4AAAAAAG3ZZxwz4JVsfHbH'
}

const YUNOPASS_TOKEN_KEY = 'ymtv_yunopass_token_v1'

const DEFAULT_FORUM_BOARDS: ForumBoardDef[] = FORUM_BOARDS.map((name) => ({
  name,
  description: BOARD_META[name]?.description ?? ''
}))

const EMPTY_BOOTSTRAP: BootstrapData = {
  members: [],
  currentUserId: null,
  notes: [],
  totalNoteCount: 0,
  totalLikeCount: 0,
  totalCommentCount: 0,
  notifications: [],
  unreadCount: 0,
  activities: [],
  equipmentBrands: [],
  storageCards: [],
  stationGear: [],
  gearLoans: [],
  carousel: [],
  roles: [],
  permissions: [],
  rolePermissions: { super_admin: [], member: [], guest: [] },
  registrationSettings: { mode: 'open', inviteCode: null, inviteCodes: [] },
  bookmarkedNoteIds: [],
  csrfToken: null,
  isAdmin: false
}

export const useAppStore = defineStore('app', () => {
  const members = ref<Member[]>([])
  const currentUserId = ref<string | null>(null)
  const notes = ref<NoteSummary[]>([])
  const totalNoteCount = ref(0)
  const totalLikeCount = ref(0)
  const totalCommentCount = ref(0)
  const notifications = ref<Notification[]>([])
  const serverUnreadCount = ref(0)
  const activities = ref<Activity[]>([])
  const equipmentBrands = ref<EquipmentBrand[]>([])
  const storageCards = ref<StorageCard[]>([])
  const stationGear = ref<StationGear[]>([])
  const gearLoans = ref<GearLoan[]>([])
  const carousel = ref<CarouselSlide[]>([])
  const roles = ref<RoleDefinition[]>([])
  const permissions = ref<PermissionDefinition[]>([])
  const rolePermissions = ref<Record<RoleId, string[]>>({ super_admin: [], member: [], guest: [] })
  const registrationSettings = ref<RegistrationSettings>({ mode: 'open', inviteCode: null, inviteCodes: [] })
  const forumBoards = ref<ForumBoardDef[]>([...DEFAULT_FORUM_BOARDS])
  const forumCategories = ref<string[]>([...CATEGORIES])
  const bookmarkedNoteIds = ref<string[]>([])
  const csrfToken = ref<string | null>(null)
  const isAdmin = ref(false)
  const yunopassConfig = ref<YunoPassConfig>({ ...DEFAULT_YUNOPASS_CONFIG })
  const yunopassCooldownSeconds = ref<number>(60)
  const yunopassTurnstileEnabled = ref<boolean>(true)
  const yunopassRuntimeLoaded = ref<boolean>(false)
  const yunopassToken = ref<string>(
    typeof window !== 'undefined' ? window.localStorage.getItem(YUNOPASS_TOKEN_KEY) || '' : ''
  )
  const loading = ref(true)
  const error = ref('')
  let pollTimer: number | null = null
  let pollingBusy = false

  const currentUser = computed(
    () => members.value.find((member) => member.id === currentUserId.value) ?? null
  )
  const needsEmailBind = computed(() => {
    const user = currentUser.value
    if (!user || !user.yunopassId) return false
    return isPlaceholderEmail(user.email) || !user.emailVerified
  })
  const needsProfileReview = computed(() => {
    const user = currentUser.value
    if (!user || !user.yunopassId) return false
    return user.profileReviewed === false
  })

  function setYunoPassToken(token: string) {
    yunopassToken.value = token
    try {
      if (token) {
        window.localStorage.setItem(YUNOPASS_TOKEN_KEY, token)
      } else {
        window.localStorage.removeItem(YUNOPASS_TOKEN_KEY)
      }
    } catch {
      // ignore storage quota / private mode errors
    }
  }

  setYunoPassUnauthorizedHandler(() => {
    setYunoPassToken('')
  })

  async function loadYunoPassRuntimeConfig(force = false) {
    if (yunopassRuntimeLoaded.value && !force) return
    try {
      const runtime = await yunopassFetchRuntimeConfig(yunopassConfig.value)
      if (typeof runtime.email_cooldown_seconds === 'number' && runtime.email_cooldown_seconds > 0) {
        yunopassCooldownSeconds.value = Math.min(600, Math.max(15, Math.round(runtime.email_cooldown_seconds)))
      }
      if (runtime.turnstile) {
        yunopassTurnstileEnabled.value = Boolean(runtime.turnstile.enabled)
        if (runtime.turnstile.site_key && runtime.turnstile.site_key.trim()) {
          yunopassConfig.value = {
            ...yunopassConfig.value,
            turnstileSiteKey: runtime.turnstile.site_key.trim()
          }
        }
      }
      yunopassRuntimeLoaded.value = true
    } catch {
      // Keep server-provided / default fallback config on transient failure
    }
  }
  const unreadCount = computed(() => {
    if (!currentUserId.value) return 0
    return serverUnreadCount.value
  })

  const forumBoardNames = computed(() => forumBoards.value.map((item) => item.name))

  function getBoardDescription(boardName: string) {
    return (
      forumBoards.value.find((item) => item.name === boardName)?.description ||
      BOARD_META[boardName]?.description ||
      ''
    )
  }

  function hasPermission(permissionId: string) {
    if (!currentUser.value) return false
    const list = rolePermissions.value[currentUser.value.role] ?? []
    return list.includes(permissionId)
  }

  function apply(data: BootstrapData) {
    members.value = data.members ?? []
    currentUserId.value = data.currentUserId ?? null
    notes.value = data.notes ?? []
    totalNoteCount.value = data.totalNoteCount ?? notes.value.length
    totalLikeCount.value = data.totalLikeCount ?? 0
    totalCommentCount.value = data.totalCommentCount ?? 0
    notifications.value = data.notifications ?? []
    serverUnreadCount.value =
      typeof data.unreadCount === 'number'
        ? data.unreadCount
        : notifications.value.filter((n) => !n.read).length
    activities.value = data.activities ?? []
    equipmentBrands.value = data.equipmentBrands ?? []
    storageCards.value = data.storageCards ?? []
    stationGear.value = data.stationGear ?? []
    gearLoans.value = data.gearLoans ?? []
    carousel.value = data.carousel ?? []
    roles.value = data.roles ?? []
    permissions.value = data.permissions ?? []
    rolePermissions.value = data.rolePermissions ?? { super_admin: [], member: [], guest: [] }
    registrationSettings.value = data.registrationSettings ?? { mode: 'open', inviteCode: null, inviteCodes: [] }
    forumBoards.value =
      data.forumBoards && data.forumBoards.length > 0
        ? data.forumBoards
        : [...DEFAULT_FORUM_BOARDS]
    forumCategories.value =
      data.forumCategories && data.forumCategories.length > 0
        ? data.forumCategories
        : [...CATEGORIES]
    bookmarkedNoteIds.value = data.bookmarkedNoteIds ?? []
    csrfToken.value = data.csrfToken ?? null
    isAdmin.value = Boolean(data.isAdmin)
    if (data.yunopass) {
      yunopassConfig.value = data.yunopass
    }
  }

  const BOOTSTRAP_CACHE_KEY = 'ymtv_bootstrap_swr_v1'

  function hydrateFromCache(): boolean {
    try {
      const raw = window.localStorage.getItem(BOOTSTRAP_CACHE_KEY)
      if (!raw) return false
      const parsed = JSON.parse(raw) as BootstrapData
      if (!parsed || !Array.isArray(parsed.members)) return false
      apply({ ...parsed, csrfToken: null })
      return true
    } catch {
      return false
    }
  }

  function persistBootstrapCache(data: BootstrapData) {
    try {
      const snapshot: BootstrapData = { ...data, csrfToken: null }
      window.localStorage.setItem(BOOTSTRAP_CACHE_KEY, JSON.stringify(snapshot))
    } catch {
      // Ignore storage quota / private mode errors
    }
  }

  function clearBootstrapCache() {
    try {
      window.localStorage.removeItem(BOOTSTRAP_CACHE_KEY)
    } catch {
      // ignore
    }
  }

  async function bootstrap(silent = false) {
    if (!silent) {
      loading.value = true
      error.value = ''
    }
    try {
      const data = await apiRequest<BootstrapData>('/api/bootstrap')
      apply(data)
      persistBootstrapCache(data)
      return data
    } catch (caught) {
      if (!silent) {
        error.value = caught instanceof Error ? caught.message : '数据加载失败。'
      }
      throw caught
    } finally {
      if (!silent) loading.value = false
    }
  }

  async function pollUnreadCount() {
    if (pollingBusy || !currentUserId.value) return
    pollingBusy = true
    try {
      const res = await apiRequest<{ unreadCount: number }>('/api/notifications/unread-count')
      const changed = res.unreadCount !== serverUnreadCount.value
      serverUnreadCount.value = res.unreadCount
      if (changed) {
        await fetchNotifications()
      }
    } catch {
      // Keep last known count on transient network issues
    } finally {
      pollingBusy = false
    }
  }

  function startPolling() {
    stopPolling()
    pollTimer = window.setInterval(() => {
      void pollUnreadCount()
    }, 15000)
    window.addEventListener('focus', pollUnreadCount)
  }

  function stopPolling() {
    if (pollTimer !== null) {
      window.clearInterval(pollTimer)
      pollTimer = null
    }
    window.removeEventListener('focus', pollUnreadCount)
  }

  async function mutate<T = unknown>(
    path: string,
    method: string,
    body?: unknown,
    refreshBootstrap = true
  ) {
    const result = await apiRequest<T>(path, {
      method,
      body,
      csrfToken: csrfToken.value
    })
    if (refreshBootstrap) {
      await bootstrap(true)
    }
    return result
  }

  async function fetchNotes(query: NotesQuery = {}) {
    const params = new URLSearchParams()
    if (query.board && query.board !== '全部') params.set('board', query.board)
    if (query.category && query.category !== '全部') params.set('category', query.category)
    if (query.q?.trim()) params.set('q', query.q.trim())
    if (query.sort) params.set('sort', query.sort)
    if (query.authorId) params.set('authorId', query.authorId)
    if (query.activityId) params.set('activityId', query.activityId)
    if (query.bookmarked) params.set('bookmarked', 'true')
    if (query.page) params.set('page', String(query.page))
    if (query.pageSize) params.set('pageSize', String(query.pageSize))
    const qs = params.toString()
    return apiRequest<PaginatedNotes>(`/api/notes${qs ? `?${qs}` : ''}`)
  }

  async function fetchNoteDetail(noteId: string) {
    return apiRequest<NoteDetail>(`/api/notes/${encodeURIComponent(noteId)}`)
  }

  async function fetchMemberProfile(memberId: string) {
    return apiRequest<PublicMemberProfile>(`/api/members/${encodeURIComponent(memberId)}`)
  }

  async function fetchNotifications() {
    if (!currentUserId.value) return []
    const list = await apiRequest<Notification[]>('/api/notifications')
    notifications.value = list
    serverUnreadCount.value = list.filter((n) => !n.read).length
    return list
  }

  async function login(studentId: string, password: string) {
    await apiRequest('/api/auth/login', {
      method: 'POST',
      body: { studentId, password }
    })
    const data = await bootstrap(true)
    if (!data.currentUserId) throw new Error('登录成功但没有读取到账号资料。')
    return data
  }

  async function register(
    payload: {
      name: string
      studentId: string
      password: string
      cohort: number
      position: string
      inviteCode?: string
    },
    avatar?: File | null
  ) {
    let res: { ok: boolean; pendingApproval?: boolean }
    if (avatar) {
      const formData = new FormData()
      formData.append('name', payload.name)
      formData.append('studentId', payload.studentId)
      formData.append('password', payload.password)
      formData.append('cohort', String(payload.cohort))
      formData.append('position', payload.position)
      if (payload.inviteCode) {
        formData.append('inviteCode', payload.inviteCode)
      }
      formData.append('avatar', avatar)
      res = await apiRequest<{ ok: boolean; pendingApproval?: boolean }>('/api/auth/register', {
        method: 'POST',
        formData
      })
    } else {
      res = await apiRequest<{ ok: boolean; pendingApproval?: boolean }>('/api/auth/register', {
        method: 'POST',
        body: payload
      })
    }
    if (res.pendingApproval) {
      return { pendingApproval: true as const }
    }
    let data = await bootstrap(true)
    if (!data.currentUserId) {
      await apiRequest('/api/auth/login', {
        method: 'POST',
        body: { studentId: payload.studentId, password: payload.password }
      })
      data = await bootstrap(true)
    }
    if (!data.currentUserId) throw new Error('注册成功但没有建立登录会话。')
    return { pendingApproval: false as const, data }
  }

  async function loginWithYunoPass(identifier: string, password: string) {
    const res = await yunopassPasswordLogin(yunopassConfig.value, identifier, password)
    setYunoPassToken(res.token)
    await apiRequest<{ ok: boolean; pendingApproval?: boolean; needsEmailBind?: boolean }>(
      '/api/auth/yunopass/exchange',
      {
        method: 'POST',
        body: { token: res.token }
      }
    )
    const data = await bootstrap(true)
    if (!data.currentUserId) throw new Error('登录成功但没有读取到账号资料。')
    return data
  }

  async function registerWithYunoPass(payload: {
    email: string
    code: string
    password: string
    username?: string
    nickname: string
    applyForStaff?: boolean
    name?: string
    studentId?: string
    cohort?: number
    position?: string
    inviteCode?: string
  }) {
    const authRes = await yunopassRegisterWithEmail(yunopassConfig.value, {
      email: payload.email,
      code: payload.code,
      password: payload.password,
      nickname: payload.nickname,
      username: payload.username
    })
    setYunoPassToken(authRes.token)
    const exchangeRes = await apiRequest<{
      ok: boolean
      pendingApproval?: boolean
      staffPending?: boolean
      needsEmailBind?: boolean
      needsProfileReview?: boolean
    }>('/api/auth/yunopass/exchange', {
      method: 'POST',
      body: {
        token: authRes.token,
        nickname: payload.nickname,
        applyForStaff: Boolean(payload.applyForStaff),
        studentId: payload.studentId,
        name: payload.name,
        cohort: payload.cohort,
        position: payload.position,
        inviteCode: payload.inviteCode
      }
    })
    if (exchangeRes.pendingApproval) {
      return { pendingApproval: true as const, staffPending: false as const }
    }
    const data = await bootstrap(true)
    if (!data.currentUserId) throw new Error('注册成功但没有建立登录会话。')
    return {
      pendingApproval: false as const,
      staffPending: Boolean(exchangeRes.staffPending),
      data
    }
  }

  async function syncYunoPassEmail() {
    if (!yunopassToken.value) {
      throw new Error('缺少 YunoPass 令牌，请重新登录。')
    }
    await apiRequest('/api/auth/yunopass/sync-email', {
      method: 'POST',
      body: { token: yunopassToken.value },
      csrfToken: csrfToken.value
    })
    await bootstrap(true)
  }

  async function syncYunoPassProfile() {
    const res = await apiRequest<{ ok: boolean; synced: boolean }>('/api/auth/yunopass/sync-profile', {
      method: 'POST',
      csrfToken: csrfToken.value
    })
    if (res.synced) {
      await bootstrap(true)
    }
    return res.synced
  }

  async function logout() {
    clearBootstrapCache()
    setYunoPassToken('')
    try {
      await apiRequest('/api/auth/logout', {
        method: 'POST',
        csrfToken: csrfToken.value
      })
    } finally {
      await bootstrap(true).catch(() => {
        apply(EMPTY_BOOTSTRAP)
      })
    }
  }

  async function updateProfile(patch: {
    avatar?: string
    banner?: string
    cohort?: number
    bio?: string
    nickname?: string
  }) {
    await mutate('/api/profile', 'PATCH', patch)
  }

  async function uploadProfileMedia(kind: 'avatar' | 'banner', file: File): Promise<string> {
    const formData = new FormData()
    formData.append('file', file)
    const res = await apiRequest<{ url: string; syncedToYunoPass?: boolean }>(
      `/api/profile/${kind}`,
      {
        method: 'POST',
        formData,
        csrfToken: csrfToken.value
      }
    )
    await bootstrap(true)
    return res.url
  }

  async function applyStaff(payload: {
    studentId: string
    name: string
    cohort: number
    position: string
    inviteCode?: string
  }) {
    return mutate<{ ok: boolean; role: RoleId; staffApplicationStatus: string }>(
      '/api/profile/apply-staff',
      'POST',
      payload
    )
  }

  async function completeOnboarding(payload: {
    nickname: string
    studentId?: string
  }) {
    return mutate<{ ok: boolean }>(
      '/api/profile/complete-onboarding',
      'POST',
      payload
    )
  }

  async function changePassword(currentPassword: string, newPassword: string) {
    await mutate('/api/profile/password', 'POST', { currentPassword, newPassword }, false)
  }

  async function updateEquipment(modelIds: string[]) {
    await mutate('/api/profile/equipment', 'PUT', { modelIds })
  }

  async function createNote(payload: {
    title: string
    board: string
    category: string
    content: string
    mediaType: MediaType
    mediaSrc: string
    mediaUrls?: string[]
    poster: string
    activityId?: string | null
    externalVideoUrl?: string | null
    isPublic?: boolean
  }) {
    const result = await mutate<{ id: string }>('/api/notes', 'POST', payload)
    return result.id
  }

  async function updateNote(
    id: string,
    payload: {
      title?: string
      board?: string
      category?: string
      content?: string
      activityId?: string | null
      externalVideoUrl?: string | null
      isPublic?: boolean
    }
  ) {
    await mutate(`/api/notes/${encodeURIComponent(id)}`, 'PATCH', payload)
  }

  async function setProfilePinnedNote(noteId: string | null) {
    return mutate<{ ok: boolean; pinnedNoteId: string | null }>(
      '/api/profile/pinned-note',
      'PUT',
      { noteId }
    )
  }

  async function deleteNote(id: string) {
    await mutate(`/api/notes/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function toggleLike(id: string) {
    const res = await mutate<{ ok: boolean; liked: boolean }>(
      `/api/notes/${encodeURIComponent(id)}/like`,
      'POST',
      undefined,
      false
    )
    const found = notes.value.find((n) => n.id === id)
    if (found) {
      found.likedByCurrentUser = res.liked
      found.likeCount = Math.max(0, found.likeCount + (res.liked ? 1 : -1))
    }
    return res
  }

  async function toggleBookmark(id: string) {
    const res = await mutate<{ ok: boolean; bookmarked: boolean }>(
      `/api/notes/${encodeURIComponent(id)}/bookmark`,
      'POST',
      undefined,
      false
    )
    if (res.bookmarked) {
      if (!bookmarkedNoteIds.value.includes(id)) bookmarkedNoteIds.value.unshift(id)
    } else {
      bookmarkedNoteIds.value = bookmarkedNoteIds.value.filter((item) => item !== id)
    }
    const found = notes.value.find((n) => n.id === id)
    if (found) found.bookmarkedByCurrentUser = res.bookmarked
    return res
  }

  async function toggleSubscribe(id: string) {
    return mutate<{ ok: boolean; subscribed: boolean }>(
      `/api/notes/${encodeURIComponent(id)}/subscribe`,
      'POST',
      undefined,
      false
    )
  }

  async function addComment(
    id: string,
    content: string,
    replyToId?: string,
    imageUrl?: string | null
  ) {
    const res = await mutate<{ id: string }>(
      `/api/notes/${encodeURIComponent(id)}/comments`,
      'POST',
      {
        content,
        ...(replyToId ? { replyToId } : {}),
        ...(imageUrl ? { imageUrl } : {})
      },
      false
    )
    const found = notes.value.find((n) => n.id === id)
    if (found) {
      found.commentCount += 1
      found.lastReplyAt = new Date().toISOString()
    }
    return res
  }

  async function deleteComment(noteId: string, commentId: string) {
    await mutate(
      `/api/notes/${encodeURIComponent(noteId)}/comments/${encodeURIComponent(commentId)}`,
      'DELETE',
      undefined,
      false
    )
    const found = notes.value.find((n) => n.id === noteId)
    if (found) found.commentCount = Math.max(0, found.commentCount - 1)
  }

  async function toggleCommentLike(noteId: string, commentId: string) {
    return mutate<{ ok: boolean; liked: boolean }>(
      `/api/notes/${encodeURIComponent(noteId)}/comments/${encodeURIComponent(commentId)}/like`,
      'POST',
      undefined,
      false
    )
  }

  async function createActivity(payload: {
    name: string
    date: string
    location: string
    participantIds: string[]
    crew?: Crew
    copyStatus?: string
  }) {
    const result = await mutate<{ id: string }>('/api/activities', 'POST', payload)
    return result.id
  }

  async function updateActivity(
    id: string,
    payload: Partial<{
      name: string
      date: string
      location: string
      copyStatus: string
      participantIds: string[]
      crew: Crew
    }>
  ) {
    await mutate(`/api/activities/${encodeURIComponent(id)}`, 'PATCH', payload)
  }

  async function toggleActivitySignup(id: string, role: 'photography' | 'videography' | 'drone') {
    return mutate<{ ok: boolean; signedUp: boolean }>(
      `/api/activities/${encodeURIComponent(id)}/signup`,
      'POST',
      { role }
    )
  }

  async function updateActivityMemberCopyStatus(
    activityId: string,
    memberId: string,
    copyStatus: CopyStatus,
    role?: 'photography' | 'videography' | 'drone'
  ) {
    return mutate<{ ok: boolean; copyStatus: CopyStatus; activityCopyStatus: CopyStatus }>(
      `/api/activities/${encodeURIComponent(activityId)}/members/${encodeURIComponent(memberId)}/copy-status`,
      'PATCH',
      role ? { copyStatus, role } : { copyStatus }
    )
  }

  async function deleteActivity(id: string) {
    await mutate(`/api/activities/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function createStorageCard(payload: {
    label: string
    type: 'SD' | 'TF'
    capacity: string
    frontImage: string
    ownerId: string
    activityId?: string | null
  }) {
    const result = await mutate<{ id: string }>('/api/storage-cards', 'POST', payload)
    return result.id
  }

  async function updateStorageCardActivity(id: string, activityId: string | null) {
    await mutate(`/api/storage-cards/${encodeURIComponent(id)}`, 'PATCH', { activityId })
  }

  async function deleteStorageCard(id: string) {
    await mutate(`/api/storage-cards/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function createStationGear(payload: {
    name: string
    category: string
    assetCode?: string
    status?: string
    notes?: string
  }) {
    return mutate<{ id: string }>('/api/admin/station-gear', 'POST', payload)
  }

  async function updateStationGear(
    id: string,
    patch: Partial<{ name: string; category: string; assetCode: string; status: string; notes: string }>
  ) {
    await mutate(`/api/admin/station-gear/${encodeURIComponent(id)}`, 'PATCH', patch)
  }

  async function deleteStationGear(id: string) {
    await mutate(`/api/admin/station-gear/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function createGearLoan(payload: {
    gearId: string
    activityId?: string | null
    purpose: string
    dueDate: string
  }) {
    return mutate<{ id: string }>('/api/gear-loans', 'POST', payload)
  }

  async function returnGearLoan(loanId: string) {
    await mutate(`/api/gear-loans/${encodeURIComponent(loanId)}/return`, 'POST')
  }

  async function addCarousel(payload?: {
    title?: string
    summary?: string
    image?: string
    link?: string
    online?: boolean
  }) {
    return mutate<{ ok: boolean; id: string }>('/api/carousel', 'POST', payload ?? {})
  }

  async function updateCarousel(
    id: string,
    patch: Partial<{
      title: string
      summary: string
      image: string
      link: string
      online: boolean
      order: number
    }>
  ) {
    await mutate(`/api/carousel/${encodeURIComponent(id)}`, 'PATCH', patch)
  }

  async function deleteCarousel(id: string) {
    await mutate(`/api/carousel/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function reorderCarousel(ids: string[]) {
    await mutate('/api/carousel/order', 'PUT', { ids })
  }

  async function updateMemberRole(id: string, role: RoleId) {
    await mutate(`/api/admin/members/${encodeURIComponent(id)}/role`, 'PATCH', { role })
  }

  async function updateMemberApproval(id: string, approvalStatus: ApprovalStatus) {
    await mutate(`/api/admin/members/${encodeURIComponent(id)}/approval`, 'PATCH', {
      approvalStatus
    })
  }

  async function assignAdminByStudentId(studentId: string) {
    return mutate<{ ok: boolean; id: string; name: string }>(
      '/api/admin/members/assign-admin',
      'POST',
      { studentId }
    )
  }

  async function resetMemberPassword(id: string, newPassword?: string) {
    return mutate<{ ok: boolean; temporaryPassword: string }>(
      `/api/admin/members/${encodeURIComponent(id)}/reset-password`,
      'POST',
      newPassword ? { newPassword } : {},
      false
    )
  }

  async function removeMember(id: string) {
    await mutate(`/api/admin/members/${encodeURIComponent(id)}`, 'DELETE')
  }

  async function updateMemberProfileAdmin(id: string, patch: AdminMemberPatch) {
    await mutate(`/api/admin/members/${encodeURIComponent(id)}`, 'PATCH', patch)
  }

  async function fetchYunoPassAdminStatus() {
    return apiRequest<YunoPassAdminStatus>('/api/admin/yunopass/status')
  }

  async function fetchYunoPassUsers(search?: string, page = 1, limit = 100) {
    const params = new URLSearchParams()
    params.set('page', String(page))
    params.set('limit', String(limit))
    if (search?.trim()) params.set('search', search.trim())
    return apiRequest<YunoPassAdminUsersResponse>(`/api/admin/yunopass/users?${params.toString()}`)
  }

  async function fetchYunoPassUser(yunopassId: string) {
    return apiRequest<YunoPassAdminUser>(`/api/admin/yunopass/users/${encodeURIComponent(yunopassId)}`)
  }

  async function createYunoPassUser(payload: AdminYunoPassCreateUserInput) {
    return mutate<YunoPassAdminUser>('/api/admin/yunopass/users', 'POST', payload, Boolean(payload.bindMemberId))
  }

  async function updateYunoPassUser(yunopassId: string, patch: AdminYunoPassUserPatch) {
    return mutate<YunoPassAdminUser>(`/api/admin/yunopass/users/${encodeURIComponent(yunopassId)}`, 'PATCH', patch, true)
  }

  async function deleteYunoPassUser(yunopassId: string) {
    return mutate<{ ok: boolean }>(`/api/admin/yunopass/users/${encodeURIComponent(yunopassId)}`, 'DELETE', undefined, true)
  }

  async function updateRegistrationSettings(
    mode: RegistrationMode,
    inviteCode?: string,
    inviteCodes?: string[]
  ) {
    await mutate('/api/admin/registration-settings', 'PUT', {
      mode,
      ...(inviteCode !== undefined ? { inviteCode } : {}),
      ...(inviteCodes !== undefined ? { inviteCodes } : {})
    })
  }

  async function cleanupUploads() {
    return mutate<{ ok: boolean; removedFiles: number; freedBytes: number }>(
      '/api/admin/cleanup-uploads',
      'POST',
      undefined,
      false
    )
  }

  async function updateRolePermissions(role: RoleId, permissionIds: string[]) {
    await mutate(
      `/api/admin/roles/${encodeURIComponent(role)}/permissions`,
      'PUT',
      { permissionIds },
      false
    )
  }

  async function updateEquipmentCatalog(brands: EquipmentBrand[]) {
    await mutate('/api/admin/equipment-catalog', 'PUT', { brands })
  }

  async function updateForumTaxonomy(boards: ForumBoardDef[], categories: string[]) {
    await mutate('/api/admin/forum-taxonomy', 'PUT', { boards, categories })
  }

  async function markNotificationRead(id: string) {
    await mutate(`/api/notifications/${encodeURIComponent(id)}/read`, 'PATCH', undefined, false)
    const target = notifications.value.find((n) => n.id === id)
    if (target && !target.read) {
      target.read = true
      serverUnreadCount.value = Math.max(0, serverUnreadCount.value - 1)
    }
  }

  async function markAllNotificationsRead() {
    await mutate('/api/notifications/read-all', 'POST', undefined, false)
    notifications.value.forEach((n) => {
      n.read = true
    })
    serverUnreadCount.value = 0
  }

  async function upload(file: File, kindOrOptions: UploadKind | UploadOptions = 'posts') {
    return uploadFile(file, csrfToken.value, kindOrOptions)
  }

  async function uploadImage(
    originalFile: File,
    compressedFile: File,
    keepOriginal: boolean,
    kind: UploadKind = 'posts'
  ) {
    return uploadImageWithOptionalOriginal(
      originalFile,
      compressedFile,
      csrfToken.value,
      keepOriginal,
      kind
    )
  }

  return {
    members,
    currentUserId,
    notes,
    totalNoteCount,
    totalLikeCount,
    totalCommentCount,
    notifications,
    activities,
    equipmentBrands,
    storageCards,
    stationGear,
    gearLoans,
    carousel,
    roles,
    permissions,
    rolePermissions,
    registrationSettings,
    forumBoards,
    forumCategories,
    forumBoardNames,
    getBoardDescription,
    bookmarkedNoteIds,
    csrfToken,
    isAdmin,
    loading,
    error,
    currentUser,
    unreadCount,
    hasPermission,
    hydrateFromCache,
    bootstrap,
    startPolling,
    stopPolling,
    fetchNotes,
    fetchNoteDetail,
    fetchMemberProfile,
    fetchNotifications,
    login,
    loginWithYunoPass,
    register,
    registerWithYunoPass,
    syncYunoPassEmail,
    syncYunoPassProfile,
    setYunoPassToken,
    loadYunoPassRuntimeConfig,
    yunopassConfig,
    yunopassCooldownSeconds,
    yunopassTurnstileEnabled,
    yunopassToken,
    needsEmailBind,
    needsProfileReview,
    applyStaff,
    completeOnboarding,
    logout,
    updateProfile,
    uploadProfileMedia,
    changePassword,
    updateEquipment,
    createNote,
    updateNote,
    setProfilePinnedNote,
    deleteNote,
    toggleLike,
    toggleBookmark,
    toggleSubscribe,
    addComment,
    deleteComment,
    toggleCommentLike,
    createActivity,
    updateActivity,
    toggleActivitySignup,
    updateActivityMemberCopyStatus,
    deleteActivity,
    createStorageCard,
    updateStorageCardActivity,
    deleteStorageCard,
    createStationGear,
    updateStationGear,
    deleteStationGear,
    createGearLoan,
    returnGearLoan,
    addCarousel,
    updateCarousel,
    deleteCarousel,
    reorderCarousel,
    updateMemberRole,
    assignAdminByStudentId,
    updateMemberApproval,
    resetMemberPassword,
    removeMember,
    updateMemberProfileAdmin,
    fetchYunoPassAdminStatus,
    fetchYunoPassUsers,
    fetchYunoPassUser,
    createYunoPassUser,
    updateYunoPassUser,
    deleteYunoPassUser,
    updateRegistrationSettings,
    cleanupUploads,
    updateRolePermissions,
    updateEquipmentCatalog,
    updateForumTaxonomy,
    markNotificationRead,
    markAllNotificationsRead,
    upload,
    uploadImage
  }
})
