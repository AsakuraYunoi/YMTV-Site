import type { RouteLocationNormalized } from 'vue-router'

interface PendingScroll {
  top: number
  restore: boolean
  active: boolean
}

const scrollPositions = new Map<string, number>()
const MAX_ENTRIES = 120

let currentHistoryKey = ''
let isTrackingScroll = false
let pendingScroll: PendingScroll = { top: 0, restore: false, active: false }
let activeRestoreCleanup: (() => void) | null = null

function getHistoryPosition(): number {
  const pos = window.history.state?.position
  return typeof pos === 'number' && Number.isFinite(pos) ? pos : 0
}

export function buildHistoryKey(fullPath: string, position = getHistoryPosition()): string {
  return `${position}:${fullPath}`
}

function getCurrentScrollY(): number {
  return Math.max(0, window.scrollY || document.documentElement.scrollTop || document.body.scrollTop || 0)
}

function writeScrollImmediate(top: number) {
  const html = document.documentElement
  const prevBehavior = html.style.scrollBehavior
  html.style.scrollBehavior = 'auto'
  html.scrollTop = top
  document.body.scrollTop = top
  window.scrollTo(0, top)
  html.style.scrollBehavior = prevBehavior
}

function pruneMap() {
  while (scrollPositions.size > MAX_ENTRIES) {
    const oldestKey = scrollPositions.keys().next().value
    if (oldestKey === undefined) break
    scrollPositions.delete(oldestKey)
  }
}

export function cancelPendingScrollRestore() {
  if (activeRestoreCleanup) {
    activeRestoreCleanup()
    activeRestoreCleanup = null
  }
}

export function initRouteScrollTracking() {
  if (isTrackingScroll || typeof window === 'undefined') return
  isTrackingScroll = true

  if ('scrollRestoration' in window.history) {
    try {
      window.history.scrollRestoration = 'manual'
    } catch {
      // ignore
    }
  }

  window.addEventListener(
    'scroll',
    () => {
      if (!currentHistoryKey) return
      if (pendingScroll.active) return
      scrollPositions.set(currentHistoryKey, getCurrentScrollY())
      pruneMap()
    },
    { passive: true }
  )
}

export function recordCurrentScroll(fullPath: string) {
  if (!fullPath) return
  const key = currentHistoryKey || buildHistoryKey(fullPath)
  scrollPositions.set(key, getCurrentScrollY())
  pruneMap()
}

export function markActiveRoute(fullPath: string) {
  currentHistoryKey = buildHistoryKey(fullPath)
}

export function prepareRouteScroll(
  to: RouteLocationNormalized,
  from: RouteLocationNormalized,
  savedPosition: { left: number; top: number } | null
) {
  cancelPendingScrollRestore()

  const samePath = from.matched.length > 0 && from.path === to.path

  if (savedPosition) {
    const key = buildHistoryKey(to.fullPath)
    const remembered = scrollPositions.get(key)
    const targetTop = typeof remembered === 'number' ? remembered : Math.max(0, savedPosition.top)
    pendingScroll = { top: targetTop, restore: true, active: true }
    if (samePath) {
      applyRouteScroll({ stage: 'after' })
    }
    return
  }

  if (to.hash) {
    pendingScroll = { top: 0, restore: false, active: false }
    return
  }

  if (samePath) {
    if (from.query.page !== to.query.page) {
      pendingScroll = { top: 0, restore: false, active: true }
      applyRouteScroll({ stage: 'after' })
    } else {
      pendingScroll = { top: getCurrentScrollY(), restore: false, active: false }
    }
    return
  }

  pendingScroll = { top: 0, restore: false, active: true }
}

export function applyRouteScroll(options: { stage: 'before' | 'after' }) {
  if (!pendingScroll.active) return

  const { top, restore } = pendingScroll

  if (!restore) {
    writeScrollImmediate(0)
    if (options.stage === 'after') {
      window.requestAnimationFrame(() => {
        writeScrollImmediate(0)
        pendingScroll.active = false
      })
    }
    return
  }

  writeScrollImmediate(top)

  if (options.stage === 'before') {
    window.requestAnimationFrame(() => {
      if (pendingScroll.active && pendingScroll.restore) {
        writeScrollImmediate(top)
      }
    })
    return
  }

  cancelPendingScrollRestore()

  let finished = false
  let observer: ResizeObserver | null = null
  let timer: number | undefined

  const finish = () => {
    if (finished) return
    finished = true
    pendingScroll.active = false
    if (observer) {
      observer.disconnect()
      observer = null
    }
    if (timer !== undefined) {
      window.clearTimeout(timer)
      timer = undefined
    }
    window.removeEventListener('wheel', onUserInteract)
    window.removeEventListener('touchstart', onUserInteract)
    window.removeEventListener('pointerdown', onUserInteract)
    window.removeEventListener('keydown', onUserInteract)
    activeRestoreCleanup = null
  }

  const onUserInteract = () => {
    finish()
  }

  const tryApply = () => {
    if (finished) return
    writeScrollImmediate(top)
    const maxScrollable = Math.max(0, document.documentElement.scrollHeight - window.innerHeight)
    if (top === 0 || maxScrollable >= top - 4) {
      window.requestAnimationFrame(() => {
        if (!finished) {
          writeScrollImmediate(top)
          finish()
        }
      })
    }
  }

  window.addEventListener('wheel', onUserInteract, { passive: true, once: true })
  window.addEventListener('touchstart', onUserInteract, { passive: true, once: true })
  window.addEventListener('pointerdown', onUserInteract, { passive: true, once: true })
  window.addEventListener('keydown', onUserInteract, { passive: true, once: true })

  if (typeof ResizeObserver !== 'undefined') {
    observer = new ResizeObserver(() => {
      tryApply()
    })
    observer.observe(document.body)
  }

  timer = window.setTimeout(() => {
    if (!finished) {
      writeScrollImmediate(top)
      finish()
    }
  }, 750)

  activeRestoreCleanup = finish
  tryApply()
}

const SKIP_BACK_PREFIXES = ['/share/new', '/login', '/register', '/admin/login']

export function getInAppBackPath(): string | null {
  if (typeof window === 'undefined') return null
  const back = window.history.state?.back
  if (typeof back !== 'string' || !back.startsWith('/')) return null
  const backPathOnly = back.split('?')[0].split('#')[0]
  if (SKIP_BACK_PREFIXES.some((prefix) => backPathOnly === prefix || backPathOnly.startsWith(`${prefix}/`))) {
    return null
  }
  return back
}

export function getBackLabel(backPath: string | null): string {
  if (!backPath) return '返回论坛'
  const pathOnly = backPath.split('?')[0].split('#')[0]
  if (pathOnly === '/' || pathOnly === '') return '返回首页'
  if (pathOnly === '/share') return '返回论坛'
  if (pathOnly === '/profile') return '返回个人主页'
  if (pathOnly.startsWith('/members/')) return '返回台员主页'
  if (pathOnly.startsWith('/activities/')) return '返回活动详情'
  if (pathOnly === '/activities') return '返回活动进程'
  if (pathOnly === '/notifications') return '返回消息通知'
  if (pathOnly === '/gear') return '返回器材借用'
  if (pathOnly.startsWith('/admin')) return '返回管理后台'
  return '返回上一页'
}
