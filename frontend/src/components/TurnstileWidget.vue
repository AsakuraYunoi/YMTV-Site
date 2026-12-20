<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

declare global {
  interface Window {
    turnstile?: {
      render: (
        container: HTMLElement,
        options: {
          sitekey: string
          callback: (token: string) => void
          'expired-callback'?: () => void
          'error-callback'?: () => void
          theme?: 'auto' | 'light' | 'dark'
        }
      ) => string
      reset: (widgetId?: string) => void
      remove: (widgetId?: string) => void
    }
  }
}

const props = defineProps<{
  siteKey: string
  theme?: 'auto' | 'light' | 'dark'
}>()

const emit = defineEmits<{
  (e: 'update:token', value: string): void
}>()

const container = ref<HTMLElement | null>(null)
const loadError = ref('')
let widgetId: string | null = null
let scriptPromise: Promise<void> | null = null

const SCRIPT_ID = 'cf-turnstile-api-script'
const SCRIPT_SRC = ['https://', 'challenges.cloudflare.com', '/turnstile/v0/api.js?render=explicit'].join('')

function ensureScript(): Promise<void> {
  if (window.turnstile) return Promise.resolve()
  if (scriptPromise) return scriptPromise

  scriptPromise = new Promise<void>((resolve, reject) => {
    const existing = document.getElementById(SCRIPT_ID) as HTMLScriptElement | null
    if (existing) {
      existing.addEventListener('load', () => resolve(), { once: true })
      existing.addEventListener('error', () => reject(new Error('Turnstile 脚本加载失败')), { once: true })
      return
    }
    const script = document.createElement('script')
    script.id = SCRIPT_ID
    script.src = SCRIPT_SRC
    script.async = true
    script.defer = true
    script.onload = () => resolve()
    script.onerror = () => reject(new Error('无法加载 Cloudflare Turnstile 验证组件'))
    document.head.appendChild(script)
  })
  return scriptPromise
}

function destroyWidget() {
  if (widgetId && window.turnstile) {
    try {
      window.turnstile.remove(widgetId)
    } catch {
      // ignore
    }
  }
  widgetId = null
}

async function mountWidget() {
  loadError.value = ''
  emit('update:token', '')
  if (!props.siteKey || !container.value) return
  try {
    await ensureScript()
    if (!container.value || !window.turnstile) return
    destroyWidget()
    widgetId = window.turnstile.render(container.value, {
      sitekey: props.siteKey,
      theme: props.theme ?? 'auto',
      callback: (token: string) => emit('update:token', token),
      'expired-callback': () => emit('update:token', ''),
      'error-callback': () => {
        emit('update:token', '')
        loadError.value = '人机验证失败，请刷新重试。'
      }
    })
  } catch (err) {
    loadError.value = err instanceof Error ? err.message : '人机验证加载失败。'
  }
}

function reset() {
  emit('update:token', '')
  if (widgetId && window.turnstile) {
    window.turnstile.reset(widgetId)
  }
}

defineExpose({ reset })

onMounted(() => {
  void mountWidget()
})

watch(
  () => props.siteKey,
  () => {
    void mountWidget()
  }
)

onBeforeUnmount(() => {
  destroyWidget()
})
</script>

<template>
  <div class="space-y-2">
    <div ref="container" class="min-h-[65px]" />
    <p v-if="loadError" class="text-[11px] text-[var(--status-danger-text)]">{{ loadError }}</p>
  </div>
</template>
