import './theme-init'
import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { FontAwesomeIcon } from '@fortawesome/vue-fontawesome'
import App from './App.vue'
import router from './router'
import { useAppStore } from './stores/app'
import { vReveal } from './directives/reveal'
import { vSquircle } from './directives/squircle'
import { initTheme } from './composables/useTheme'
import './lib/icons'
import './index.css'

initTheme()

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.component('FontAwesomeIcon', FontAwesomeIcon)
app.directive('reveal', vReveal)
app.directive('squircle', vSquircle)

const store = useAppStore(pinia)
const hydrated = store.hydrateFromCache()

async function startApp() {
  if (hydrated) {
    // 命中本地快照：0ms 立即挂载渲染，后台静默刷新最新数据与会话令牌
    app.use(router)
    await router.isReady()
    app.mount('#app')
    void store.bootstrap(true).catch(() => undefined)
  } else {
    // 首次访问时最多等待 6 秒，避免弱网或代理抖动导致 Safari 长时间白屏
    await Promise.race([
      store.bootstrap().catch(() => undefined),
      new Promise<void>((resolve) => window.setTimeout(resolve, 6000))
    ])
    app.use(router)
    await router.isReady()
    app.mount('#app')
  }

  store.startPolling()
}

void startApp()
