import { ref } from 'vue'
import { apiRequest } from '../lib/api'

const CACHE_PREFIX = 'ymtv_prefs_v1_'
const SAVE_DEBOUNCE_MS = 400

type PrefsMap = Record<string, unknown>

const prefs = ref<PrefsMap>({})
const loadedMemberId = ref<string | null>(null)
const currentCsrfToken = ref<string | null>(null)
const prefsVersion = ref(0)

let pendingPatch: PrefsMap = {}
let saveTimer: number | null = null
let activeHydrateId = 0

function cacheKey(memberId: string): string {
  return `${CACHE_PREFIX}${memberId}`
}

function readLocalCache(memberId: string): PrefsMap {
  if (typeof window === 'undefined') return {}
  try {
    const raw = window.localStorage.getItem(cacheKey(memberId))
    if (!raw) return {}
    const parsed = JSON.parse(raw) as unknown
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed)
      ? (parsed as PrefsMap)
      : {}
  } catch {
    return {}
  }
}

function writeLocalCache(memberId: string, data: PrefsMap) {
  if (typeof window === 'undefined') return
  try {
    window.localStorage.setItem(cacheKey(memberId), JSON.stringify(data))
  } catch {
    // ignore storage quota / private mode errors
  }
}

async function flushPendingPatch() {
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer)
    saveTimer = null
  }
  const memberId = loadedMemberId.value
  const csrf = currentCsrfToken.value
  const patch = pendingPatch
  pendingPatch = {}
  if (!memberId || !csrf || Object.keys(patch).length === 0) return

  try {
    const res = await apiRequest<{ ok: boolean; preferences: PrefsMap }>('/api/preferences', {
      method: 'PUT',
      body: { preferences: patch },
      csrfToken: csrf
    })
    if (loadedMemberId.value === memberId && res.preferences && typeof res.preferences === 'object') {
      const merged = { ...res.preferences, ...pendingPatch }
      prefs.value = merged
      writeLocalCache(memberId, merged)
    }
  } catch {
    // Local cache already updated; keep silent on transient network error
  }
}

export async function hydrateUserPreferences(memberId: string | null, csrfToken: string | null) {
  currentCsrfToken.value = csrfToken
  const hydrateId = ++activeHydrateId

  if (!memberId) {
    if (saveTimer !== null) {
      window.clearTimeout(saveTimer)
      saveTimer = null
    }
    pendingPatch = {}
    loadedMemberId.value = null
    prefs.value = {}
    prefsVersion.value += 1
    return
  }

  const switchedAccount = loadedMemberId.value !== memberId
  if (switchedAccount) {
    if (saveTimer !== null) {
      window.clearTimeout(saveTimer)
      saveTimer = null
    }
    pendingPatch = {}
    loadedMemberId.value = memberId
    prefs.value = readLocalCache(memberId)
    prefsVersion.value += 1
  }

  try {
    const res = await apiRequest<{ preferences: PrefsMap; updatedAt: string | null }>(
      '/api/preferences'
    )
    if (hydrateId !== activeHydrateId || loadedMemberId.value !== memberId) return
    const remote =
      res.preferences && typeof res.preferences === 'object' && !Array.isArray(res.preferences)
        ? res.preferences
        : {}
    const merged = { ...remote, ...pendingPatch }
    prefs.value = merged
    writeLocalCache(memberId, merged)
    prefsVersion.value += 1
  } catch {
    // Keep account-scoped local cache if request fails
  }
}

export function getUserPreference<T>(key: string): T | undefined {
  const val = prefs.value[key]
  return val === undefined ? undefined : (val as T)
}

export function setUserPreference<T>(key: string, value: T | null) {
  const memberId = loadedMemberId.value
  if (!memberId) return

  const next: PrefsMap = { ...prefs.value }
  if (value === null) {
    delete next[key]
  } else {
    next[key] = value
  }
  prefs.value = next
  writeLocalCache(memberId, next)

  pendingPatch[key] = value
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer)
  }
  saveTimer = window.setTimeout(() => {
    void flushPendingPatch()
  }, SAVE_DEBOUNCE_MS)
}

export function useUserPreferences() {
  return {
    prefs,
    loadedMemberId,
    prefsVersion,
    getUserPreference,
    setUserPreference,
    hydrateUserPreferences
  }
}
