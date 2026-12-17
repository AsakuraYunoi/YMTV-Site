import { ref } from 'vue'
import type { CopyStatus, Crew, CrewKey, GearStatus, Member, NoteSort, RegistrationMode } from '../types'

// 全局共享的“当前时间”，每 30 秒刷新一次，让「N 分钟前」等相对时间自动更新
const nowTick = ref(Date.now())
if (typeof window !== 'undefined') {
  window.setInterval(() => {
    nowTick.value = Date.now()
  }, 30_000)
}

export const FORUM_BOARDS = [
  '公告与版规',
  '成片展映',
  '活动筹备',
  '技术交流',
  '器材讨论',
  '台内灌水'
]

export const BOARD_META: Record<string, { description: string; badgeClass: string }> = {
  公告与版规: {
    description: '台内通知、招新公告与规范',
    badgeClass: 'bg-pujiang/10 text-apple-link dark:bg-pujiang/20'
  },
  成片展映: {
    description: '校园摄影、微电影与短片作品',
    badgeClass: 'bg-canvas text-ink'
  },
  活动筹备: {
    description: '策划讨论、机位招募与返图',
    badgeClass: 'bg-amber-50 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300'
  },
  技术交流: {
    description: '剪辑调色、灯光收音与航拍',
    badgeClass: 'bg-canvas text-muted'
  },
  器材讨论: {
    description: '相机镜头、稳定器与配装交流',
    badgeClass: 'bg-canvas text-muted'
  },
  台内灌水: {
    description: '幕后花絮与校园日常交流',
    badgeClass: 'bg-canvas text-muted'
  }
}

export const NOTE_SORT_OPTIONS: Array<{ id: NoteSort; label: string }> = [
  { id: 'newest', label: '最新发布' },
  { id: 'latest_reply', label: '最新回复' },
  { id: 'most_liked', label: '最多点赞' },
  { id: 'most_commented', label: '最多讨论' }
]

export const CATEGORIES = [
  '风光',
  '夜景',
  '植物',
  '动物',
  'Vlog',
  '航拍',
  '视频',
  '采访',
  '文案',
  '剪辑',
  '趣闻',
  '延时摄影'
]

export const MEMBER_POSITIONS = ['摄影摄像', '剪辑师', '文案写手', '航拍飞手', '平面设计']

export const GEAR_CATEGORIES = ['摄像机', '微单/单反', '镜头', '收音设备', '稳定器', '航拍无人机', '灯光设备', '辅助支架', '其他']

export const GEAR_STATUS_META: Record<GearStatus, { label: string; className: string }> = {
  available: {
    label: '在库可借',
    className:
      'bg-emerald-50 text-emerald-700 border-emerald-200/80 dark:bg-emerald-950/60 dark:text-emerald-300 dark:border-emerald-800/70'
  },
  borrowed: {
    label: '已借出',
    className:
      'bg-amber-50 text-amber-800 border-amber-200/80 dark:bg-amber-950/60 dark:text-amber-300 dark:border-amber-800/70'
  },
  maintenance: {
    label: '维护中',
    className:
      'bg-red-50 text-red-700 border-red-200/80 dark:bg-red-950/60 dark:text-red-300 dark:border-red-800/70'
  }
}

export const REGISTRATION_MODE_META: Record<
  RegistrationMode,
  { label: string; description: string }
> = {
  open: {
    label: '自由注册',
    description: '填写 7 位学籍号与资料即可注册并直接登录'
  },
  invite: {
    label: '邀请码注册',
    description: '需填写后台配置的入台邀请码方可完成注册'
  },
  approval: {
    label: '管理员审核',
    description: '提交注册后需超级管理员在成员管理中审批通过后才能登录'
  }
}

export const COPY_STATUS_META: Record<
  CopyStatus,
  { label: string; className: string; dot: string }
> = {
  pending: {
    label: '待拷卡',
    className:
      'bg-red-50 text-red-700 border-red-200/80 dark:bg-red-950/60 dark:text-red-300 dark:border-red-800/70',
    dot: 'bg-red-500'
  },
  copying: {
    label: '拷卡中',
    className:
      'bg-amber-50 text-amber-800 border-amber-200/80 dark:bg-amber-950/60 dark:text-amber-300 dark:border-amber-800/70',
    dot: 'bg-amber-500'
  },
  done: {
    label: '已拷完',
    className:
      'bg-emerald-50 text-emerald-700 border-emerald-200/80 dark:bg-emerald-950/60 dark:text-emerald-300 dark:border-emerald-800/70',
    dot: 'bg-emerald-500'
  }
}

export const CREW_META: Record<CrewKey, { label: string; short: string }> = {
  photography: { label: '摄影', short: 'PHOTO' },
  videography: { label: '摄像', short: 'VIDEO' },
  drone: { label: '航拍飞手', short: 'AERIAL' }
}

export const COPY_STATUS_LIST: CopyStatus[] = ['pending', 'copying', 'done']
export const CREW_KEYS: CrewKey[] = ['photography', 'videography', 'drone']
export const COHORTS = Array.from({ length: 101 }, (_, index) => 2001 + index)

export function isRegisteredAccount(member: Pick<Member, 'id' | 'isRegistered' | 'approvalStatus'>) {
  const registered = member.isRegistered ?? !/^m\d{2}$/.test(member.id)
  return registered && (member.approvalStatus ?? 'approved') === 'approved'
}

export function getMemberPositions(direction: string) {
  const positionMap: Record<string, string> = {
    摄影: '摄影摄像',
    摄像: '摄影摄像',
    摄影摄像: '摄影摄像',
    航拍: '航拍飞手',
    航拍飞手: '航拍飞手',
    文案: '文案写手',
    采访: '文案写手',
    剪辑: '剪辑师',
    调色: '剪辑师',
    后期: '剪辑师',
    平面设计: '平面设计'
  }
  return Array.from(
    new Set(
      direction
        .split('·')
        .map((item) => item.trim())
        .filter(Boolean)
        .map((item) => positionMap[item] ?? item)
    )
  )
}

export function getParticipantIds(crew: Crew) {
  return Array.from(new Set(CREW_KEYS.flatMap((key) => crew[key])))
}

export function getActivityParticipantIds(activity: { crew: Crew; participantIds?: string[] }) {
  return Array.from(new Set([...(activity.participantIds ?? []), ...getParticipantIds(activity.crew)]))
}

export function getActivityParticipantCount(activity: { crew: Crew; participantIds?: string[] }) {
  return getActivityParticipantIds(activity).length
}

export function getParticipantCount(crew: Crew) {
  return getParticipantIds(crew).length
}

export function getAssignedCrewKeys(crew: Crew) {
  return CREW_KEYS.filter((key) => crew[key].length > 0)
}

export function getActivityCardLabel(historyCardCount: number | null, storageCount: number) {
  if (typeof historyCardCount === 'number') return `${historyCardCount}`
  return `${storageCount}`
}

export function formatDate(date: string) {
  if (!date) return '日期待补充'
  const parsed = new Date(`${date}T00:00:00`)
  if (Number.isNaN(parsed.getTime())) return date
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'short'
  }).format(parsed)
}

export function formatShortDate(date: string) {
  if (!date) return '日期待补充'
  const parsed = new Date(`${date}T00:00:00`)
  if (Number.isNaN(parsed.getTime())) return date
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit'
  })
    .format(parsed)
    .replaceAll('/', '.')
}

export function formatDateTime(iso: string) {
  const parsed = new Date(iso)
  if (Number.isNaN(parsed.getTime())) return iso
  return new Intl.DateTimeFormat('zh-CN', {
    month: 'long',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false
  }).format(parsed)
}

export function relativeTime(iso: string) {
  const target = new Date(iso).getTime()
  if (Number.isNaN(target)) return ''
  const diff = nowTick.value - target
  if (diff < 0) return formatDateTime(iso)
  const seconds = Math.floor(diff / 1000)
  if (seconds < 60) return '刚刚'
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} 分钟前`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} 小时前`
  const days = Math.floor(hours / 24)
  if (days === 1) return '昨天'
  if (days < 7) return `${days} 天前`
  return formatDateTime(iso)
}

/** 完整时间戳：今年省略年份，如「12月16日 17:05」；往年显示「2025年12月16日 17:05」 */
export function formatFullTime(iso: string) {
  const parsed = new Date(iso)
  if (Number.isNaN(parsed.getTime())) return ''
  const sameYear = parsed.getFullYear() === new Date(nowTick.value).getFullYear()
  const hh = `${parsed.getHours()}`.padStart(2, '0')
  const mm = `${parsed.getMinutes()}`.padStart(2, '0')
  const date = `${parsed.getMonth() + 1}月${parsed.getDate()}日`
  return `${sameYear ? '' : `${parsed.getFullYear()}年`}${date} ${hh}:${mm}`
}

/** 「12月16日 17:05 · 3 分钟前」：同时标注绝对时间与相对时间 */
export function stampTime(iso: string) {
  const full = formatFullTime(iso)
  const rel = relativeTime(iso)
  if (!full) return rel
  if (!rel || rel === formatDateTime(iso)) return full
  return `${full} · ${rel}`
}

export function avatarTone(seed: string) {
  const tones = [
    ['#1B4F8A', '#3E7BC0'],
    ['#2E6B67', '#5D9B8F'],
    ['#8A5B3F', '#C18E66'],
    ['#66508A', '#9B86C0'],
    ['#8A4B5A', '#C9808E'],
    ['#3D5A6C', '#7893A5']
  ]
  let total = 0
  for (let index = 0; index < seed.length; index += 1) total += seed.charCodeAt(index)
  return tones[total % tones.length]
}

export function todayISO() {
  const date = new Date()
  const year = date.getFullYear()
  const month = `${date.getMonth() + 1}`.padStart(2, '0')
  const day = `${date.getDate()}`.padStart(2, '0')
  return `${year}-${month}-${day}`
}

export interface TextSegment {
  type: 'text' | 'timecode'
  text: string
  seconds?: number
}

export function splitTimecodes(input: string): TextSegment[] {
  const regex = /\b(?:(\d{1,2}):)?([0-5]?\d):([0-5]\d)\b/g
  const segments: TextSegment[] = []
  let lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = regex.exec(input)) !== null) {
    if (match.index > lastIndex) {
      segments.push({ type: 'text', text: input.slice(lastIndex, match.index) })
    }
    const hours = match[1] ? Number(match[1]) : 0
    const minutes = Number(match[2])
    const seconds = Number(match[3])
    segments.push({
      type: 'timecode',
      text: match[0],
      seconds: hours * 3600 + minutes * 60 + seconds
    })
    lastIndex = match.index + match[0].length
  }
  if (lastIndex < input.length) {
    segments.push({ type: 'text', text: input.slice(lastIndex) })
  }
  return segments
}
