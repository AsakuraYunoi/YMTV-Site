import { computed, ref } from 'vue'

export type ThemePreference = 'system' | 'light' | 'dark'
export type ResolvedTheme = 'light' | 'dark'

const STORAGE_KEY = 'ymtv_theme'

const preference = ref<ThemePreference>('system')
const systemDark = ref(false)
let initialized = false

function readSavedPreference(): ThemePreference {
  if (typeof window === 'undefined') return 'system'
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (raw === 'light' || raw === 'dark' || raw === 'system') return raw
  } catch {
    // ignore storage errors
  }
  return 'system'
}

function applyThemeToDom(pref: ThemePreference, isDark: boolean) {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.classList.toggle('dark', isDark)
  if (pref === 'system') {
    delete root.dataset.theme
  } else {
    root.dataset.theme = pref
  }
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"][data-dynamic-theme]')
  if (meta) {
    meta.content = isDark ? '#000000' : '#ffffff'
  }
}

export function initTheme() {
  if (initialized || typeof window === 'undefined') return
  initialized = true

  const media = window.matchMedia('(prefers-color-scheme: dark)')
  systemDark.value = media.matches
  preference.value = readSavedPreference()

  const sync = () => {
    const isDark =
      preference.value === 'dark' || (preference.value === 'system' && systemDark.value)
    applyThemeToDom(preference.value, isDark)
  }

  sync()

  media.addEventListener('change', (event) => {
    systemDark.value = event.matches
    sync()
  })
}

export function useTheme() {
  initTheme()

  const resolvedTheme = computed<ResolvedTheme>(() =>
    preference.value === 'dark' || (preference.value === 'system' && systemDark.value)
      ? 'dark'
      : 'light'
  )

  const isDark = computed(() => resolvedTheme.value === 'dark')

  function setTheme(next: ThemePreference) {
    preference.value = next
    try {
      if (next === 'system') {
        window.localStorage.removeItem(STORAGE_KEY)
      } else {
        window.localStorage.setItem(STORAGE_KEY, next)
      }
    } catch {
      // ignore storage errors
    }
    applyThemeToDom(next, next === 'dark' || (next === 'system' && systemDark.value))
  }

  function toggleTheme() {
    setTheme(isDark.value ? 'light' : 'dark')
  }

  return {
    preference,
    resolvedTheme,
    isDark,
    setTheme,
    toggleTheme
  }
}
