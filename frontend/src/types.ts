export type RoleId = 'super_admin' | 'member' | 'guest'
export type StaffApplicationStatus = 'none' | 'pending' | 'approved' | 'rejected'
export type ApprovalStatus = 'approved' | 'pending' | 'rejected'
export type CopyStatus = 'pending' | 'copying' | 'done'
export type CardType = 'SD' | 'TF'
export type MediaType = 'text' | 'image' | 'video' | 'live'
export type GearStatus = 'available' | 'borrowed' | 'maintenance'
export type LoanStatus = 'borrowed' | 'returned'
export type RegistrationMode = 'open' | 'invite' | 'approval'
export type NoteSort = 'latest_reply' | 'newest' | 'most_liked' | 'most_commented'
export type NotificationType =
  | 'like'
  | 'comment'
  | 'reply'
  | 'activity'
  | 'activity-assignment'
  | 'gear-loan'

export interface Member {
  id: string
  name: string
  nickname?: string
  studentId: string
  avatar: string | null
  banner?: string | null
  cohort: number
  direction: string
  role: RoleId
  isRegistered: boolean
  approvalStatus: ApprovalStatus
  staffApplicationStatus?: StaffApplicationStatus
  profileReviewed?: boolean
  bio: string
  equipmentModelIds: string[]
  createdAt: string
  yunopassId?: string | null
  yunopassUid?: number | null
  email?: string | null
  emailVerified?: boolean
}

export interface NoteComment {
  id: string
  authorId: string
  content: string
  imageUrl?: string | null
  createdAt: string
  replyToId?: string | null
  likeCount: number
  likedByCurrentUser: boolean
  floor: number
}

export interface NoteSummary {
  id: string
  title: string
  excerpt: string
  board: string
  category: string
  mediaType: MediaType
  mediaSrc: string
  mediaUrls?: string[]
  poster: string
  authorId: string
  publishedAt: string
  lastReplyAt: string
  isPinned: boolean
  isFeatured: boolean
  isLocked: boolean
  isPublic?: boolean
  viewCount: number
  activityId?: string | null
  externalVideoUrl?: string | null
  likeCount: number
  commentCount: number
  likedByCurrentUser: boolean
  bookmarkedByCurrentUser: boolean
}

export interface NoteDetail extends NoteSummary {
  content: string
  likedByIds: string[]
  subscribedByCurrentUser: boolean
  comments: NoteComment[]
}

export type Note = NoteSummary

export interface PaginatedNotes {
  items: NoteSummary[]
  total: number
  page: number
  pageSize: number
}

export interface NotesQuery {
  board?: string
  category?: string
  q?: string
  sort?: NoteSort
  authorId?: string
  activityId?: string
  bookmarked?: boolean
  page?: number
  pageSize?: number
}

export interface Notification {
  id: string
  recipientId: string
  actorId: string
  type: NotificationType
  createdAt: string
  read: boolean
  noteId?: string | null
  noteTitle?: string | null
  notePoster?: string | null
  commentId?: string | null
  commentContent?: string | null
  commentImage?: string | null
  activityId?: string | null
  activityName?: string | null
  gearLoanId?: string | null
  gearName?: string | null
  loanDueDate?: string | null
  loanPurpose?: string | null
  loanStatus?: string | null
}

export type CrewKey = 'photography' | 'videography' | 'drone'

export type Crew = Record<CrewKey, string[]>

export interface Activity {
  id: string
  name: string
  date: string
  location: string
  copyStatus: CopyStatus
  copyStatusUpdatedBy?: string | null
  copyStatusUpdatedAt?: string | null
  createdBy?: string | null
  crew: Crew
  participantIds: string[]
  memberCopyStatuses?: Record<string, CopyStatus>
  crewCopyStatuses?: Record<string, CopyStatus>
  historyCardCount: number | null
  storageCardIds: string[]
  noteCount: number
  createdAt: string
}

export interface EquipmentModel {
  id: string
  name: string
}

export interface EquipmentCategory {
  id: string
  name: string
  models: EquipmentModel[]
}

export interface EquipmentBrand {
  id: string
  name: string
  categories: EquipmentCategory[]
}

export interface StorageCard {
  id: string
  ownerId: string
  label: string
  type: CardType
  capacity: string
  frontImage: string | null
  createdAt: string
}

export interface StationGear {
  id: string
  name: string
  category: string
  assetCode: string
  status: GearStatus
  notes: string
  createdAt: string
  activeLoanId?: string | null
  currentBorrowerId?: string | null
}

export interface GearLoan {
  id: string
  gearId: string
  borrowerId: string
  activityId?: string | null
  purpose: string
  borrowedAt: string
  dueDate: string
  returnedAt?: string | null
  status: LoanStatus
  createdAt: string
}

export interface CarouselSlide {
  id: string
  image: string
  title: string
  summary: string
  link: string
  online: boolean
  order: number
}

export interface RoleDefinition {
  id: RoleId
  name: string
  description: string
}

export interface PermissionDefinition {
  id: string
  label: string
  group: string
}

export interface RegistrationSettings {
  mode: RegistrationMode
  inviteCode?: string | null
  inviteCodes?: string[]
}

export interface PublicMemberProfile {
  member: Member
  notes: NoteSummary[]
  activities: Activity[]
  totalLikesReceived: number
}

export interface ForumBoardDef {
  name: string
  description: string
}

export interface YunoPassConfig {
  baseUrl: string
  clientId: string
  poolId: string
  turnstileSiteKey: string
}

export interface YunoPassConnectedApp {
  client_id: string
  app_name: string
  first_authorized_at: string
  last_authorized_at: string
}

export interface YunoPassAdminUser {
  id: string
  uid: number
  username: string
  email: string
  nickname: string
  avatar_url?: string | null
  banner_url?: string | null
  user_pool_id: string
  email_verified: boolean
  has_password: boolean
  created_at: string
  updated_at: string
  connected_apps: YunoPassConnectedApp[]
}

export interface YunoPassAdminUsersResponse {
  users: YunoPassAdminUser[]
  total: number
  page: number
  limit: number
  pool_id?: string
}

export interface YunoPassAdminStatus {
  configured: boolean
  connected: boolean
  baseUrl: string
  clientId: string
  poolId: string
  userCount?: number
  error?: string
}

export interface AdminMemberPatch {
  name?: string
  studentId?: string
  cohort?: number
  direction?: string
  bio?: string
}

export interface AdminYunoPassCreateUserInput {
  email: string
  nickname: string
  username?: string
  password?: string
  emailVerified?: boolean
  avatarUrl?: string
  bannerUrl?: string
  bindMemberId?: string
}

export interface AdminYunoPassUserPatch {
  email?: string
  username?: string
  nickname?: string
  password?: string
  emailVerified?: boolean
  avatarUrl?: string
  bannerUrl?: string
}

export interface BootstrapData {
  members: Member[]
  currentUserId: string | null
  notes: NoteSummary[]
  totalNoteCount: number
  totalLikeCount: number
  totalCommentCount: number
  notifications: Notification[]
  unreadCount: number
  activities: Activity[]
  equipmentBrands: EquipmentBrand[]
  storageCards: StorageCard[]
  stationGear: StationGear[]
  gearLoans: GearLoan[]
  carousel: CarouselSlide[]
  roles: RoleDefinition[]
  permissions: PermissionDefinition[]
  rolePermissions: Record<RoleId, string[]>
  registrationSettings: RegistrationSettings
  forumBoards?: ForumBoardDef[]
  forumCategories?: string[]
  bookmarkedNoteIds: string[]
  csrfToken: string | null
  isAdmin: boolean
  yunopass?: YunoPassConfig
}

export type AppState = BootstrapData
