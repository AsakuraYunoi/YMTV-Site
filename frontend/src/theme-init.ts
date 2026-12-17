try {
  const pref = window.localStorage.getItem('ymtv_theme')
  const systemDark =
    Boolean(window.matchMedia) && window.matchMedia('(prefers-color-scheme: dark)').matches
  const isDark = pref === 'dark' || (pref !== 'light' && systemDark)
  const root = document.documentElement
  if (isDark) root.classList.add('dark')
  if (pref === 'light' || pref === 'dark') root.dataset.theme = pref
  const meta = document.querySelector('meta[name="theme-color"][data-dynamic-theme]')
  if (meta) meta.setAttribute('content', isDark ? '#000000' : '#ffffff')
} catch {
  // Ignore storage/media query errors during early bootstrap
}
