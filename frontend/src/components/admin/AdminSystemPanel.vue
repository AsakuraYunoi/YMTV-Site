<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { apiRequest } from '../../lib/api'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from '@animate-ui/vue/primitives/reka-ui/tabs'
import { CopyButton, CopyButtonIcon } from '@animate-ui/vue/primitives/buttons/copy'
import AdminActionButton, { type ActionButtonState } from './AdminActionButton.vue'

interface AdminConfigPayload {
  configPath: string
  site: {
    name: string
    description: string
    faviconUrl: string
    logoUrl: string
  }
  server: {
    listenAddr: string
    publicUrl: string
    dataDir: string
    databasePath: string
    secureCookies: boolean
    devMode: boolean
    version?: string
    os?: string
    arch?: string
  }
  cors: {
    allowedOrigins: string[]
  }
  storage: {
    mode: 'local' | 's3'
    endpoint: string
    region: string
    bucket: string
    siteResourceBucket: string
    accessKeyId: string
    secretAccessKeySet: boolean
    publicUrl: string
    presignPutTtlSecs: number
    presignGetTtlSecs: number
    maxUploadMb: number
    maxImageMb: number
    maxVideoMb: number
    configured: boolean
  }
  auth: {
    baseUrl: string
    clientId: string
    clientSecretSet: boolean
    poolId: string
    turnstileSiteKey: string
  }
  registration: {
    mode: string
    inviteCode: string
  }
  metrics?: {
    dbFileBytes: number
    dbWalBytes: number
    dbTotalBytes: number
    uploadsBytes: number
    uploadsFileCount: number
    uploadsDbBytes: number
    uploadsDbCount: number
  }
}

const props = withDefaults(
  defineProps<{
    defaultExpanded?: boolean
    standalone?: boolean
  }>(),
  { defaultExpanded: false, standalone: false }
)

const store = useAppStore()
const toast = useToast()

const expanded = ref(props.standalone || props.defaultExpanded)
const activeTab = ref<'monitor' | 'site' | 'storage' | 'auth'>('monitor')
const loadError = ref('')
const config = ref<AdminConfigPayload | null>(null)
const checkedAt = ref('')

// 清理未引用文件
const cleanupMessage = ref('')
const cleanupState = ref<ActionButtonState>('idle')

// 备份导出
const exportDbState = ref<ActionButtonState>('idle')
const exportConfigState = ref<ActionButtonState>('idle')

// 顶部操作状态
const reloadState = ref<ActionButtonState>('idle')
const refreshState = ref<ActionButtonState>('idle')

// 站点与跨域
const siteForm = reactive({
  name: '',
  description: '',
  logoUrl: '',
  faviconUrl: ''
})
const corsText = ref('')
const siteState = ref<ActionButtonState>('idle')
const corsState = ref<ActionButtonState>('idle')

// 存储
const storageForm = reactive({
  mode: 'local' as 'local' | 's3',
  endpoint: '',
  region: 'auto',
  bucket: '',
  siteResourceBucket: '',
  accessKeyId: '',
  secretAccessKey: '',
  publicUrl: '',
  presignPutTtlSecs: 600,
  presignGetTtlSecs: 600,
  maxUploadMb: 200,
  maxImageMb: 20,
  maxVideoMb: 200
})
const showS3Secret = ref(false)
const storageState = ref<ActionButtonState>('idle')
const testStorageState = ref<ActionButtonState>('idle')
const storageTestMsg = ref('')

// 认证接入
const authForm = reactive({
  baseUrl: '',
  clientId: '',
  clientSecret: '',
  poolId: '',
  turnstileSiteKey: ''
})
const showAuthSecret = ref(false)
const authState = ref<ActionButtonState>('idle')

const resetTimers = new Set<ReturnType<typeof setTimeout>>()

function sleep(ms: number) {
  return new Promise<void>((resolve) => {
    const timer = setTimeout(() => {
      resetTimers.delete(timer)
      resolve()
    }, ms)
    resetTimers.add(timer)
  })
}

function scheduleReset(stateRef: { value: ActionButtonState }, delayMs = 1700) {
  const timer = setTimeout(() => {
    resetTimers.delete(timer)
    if (stateRef.value !== 'loading') {
      stateRef.value = 'idle'
    }
  }, delayMs)
  resetTimers.add(timer)
}

async function runWithFeedback<T>(
  stateRef: { value: ActionButtonState },
  task: () => Promise<T>,
  options: { minLoadingMs?: number; holdMs?: number } = {}
): Promise<{ ok: true; value: T } | { ok: false; error: unknown }> {
  const minLoadingMs = options.minLoadingMs ?? 480
  const holdMs = options.holdMs ?? 1700
  stateRef.value = 'loading'
  const startedAt = performance.now()
  try {
    const value = await task()
    const elapsed = performance.now() - startedAt
    if (elapsed < minLoadingMs) {
      await sleep(minLoadingMs - elapsed)
    }
    stateRef.value = 'success'
    scheduleReset(stateRef, holdMs)
    return { ok: true, value }
  } catch (error) {
    const elapsed = performance.now() - startedAt
    if (elapsed < minLoadingMs) {
      await sleep(minLoadingMs - elapsed)
    }
    stateRef.value = 'error'
    scheduleReset(stateRef, holdMs)
    return { ok: false, error }
  }
}

onBeforeUnmount(() => {
  for (const timer of resetTimers) clearTimeout(timer)
  resetTimers.clear()
})

const isS3Active = computed(
  () => config.value?.storage.mode === 's3' && Boolean(config.value?.storage.configured)
)

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let idx = 0
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024
    idx += 1
  }
  return `${idx === 0 ? Math.round(value) : value.toFixed(value >= 100 ? 0 : 1)} ${units[idx]}`
}

const serverPlatformLabel = computed(() => {
  const os = config.value?.server.os
  const arch = config.value?.server.arch
  if (!os && !arch) return '—'
  return `${os || '—'} / ${arch || '—'}`
})

const dbFileBytes = computed(() => config.value?.metrics?.dbFileBytes ?? 0)
const dbWalBytes = computed(() => config.value?.metrics?.dbWalBytes ?? 0)
const dbTotalBytes = computed(() => config.value?.metrics?.dbTotalBytes ?? 0)

const mediaSpaceBytes = computed(() =>
  isS3Active.value
    ? (config.value?.metrics?.uploadsDbBytes ?? 0)
    : (config.value?.metrics?.uploadsBytes ?? 0)
)

const mediaFileCount = computed(() =>
  isS3Active.value
    ? (config.value?.metrics?.uploadsDbCount ?? 0)
    : (config.value?.metrics?.uploadsFileCount ?? 0)
)

const totalSpaceBytes = computed(
  () => dbTotalBytes.value + mediaSpaceBytes.value
)

const storageBadgeLabel = computed(() => {
  if (isS3Active.value) return 'S3 / R2 已就绪'
  if (config.value?.storage.mode === 's3') return 'S3 参数待补全'
  return '本地文件存储'
})

const s3DisplayLink = computed(() => {
  const st = config.value?.storage
  if (!st) return '—'
  if (st.mode !== 's3') {
    return `${config.value?.server.dataDir || './data'}/uploads`
  }
  if (st.publicUrl?.trim()) return st.publicUrl.trim()
  const ep = (st.endpoint || '').trim().replace(/\/+$/, '')
  const bucket = (st.bucket || '').trim()
  if (ep && bucket) return `${ep}/${bucket}`
  return ep || bucket || '未配置'
})

function syncForms(data: AdminConfigPayload) {
  siteForm.name = data.site.name || ''
  siteForm.description = data.site.description || ''
  siteForm.logoUrl = data.site.logoUrl || ''
  siteForm.faviconUrl = data.site.faviconUrl || ''
  corsText.value = (data.cors.allowedOrigins || []).join('\n')

  storageForm.mode = data.storage.mode || 'local'
  storageForm.endpoint = data.storage.endpoint || ''
  storageForm.region = data.storage.region || 'auto'
  storageForm.bucket = data.storage.bucket || ''
  storageForm.siteResourceBucket = data.storage.siteResourceBucket || ''
  storageForm.accessKeyId = data.storage.accessKeyId || ''
  storageForm.secretAccessKey = ''
  storageForm.publicUrl = data.storage.publicUrl || ''
  storageForm.presignPutTtlSecs = data.storage.presignPutTtlSecs || 600
  storageForm.presignGetTtlSecs = data.storage.presignGetTtlSecs || 600
  storageForm.maxUploadMb = data.storage.maxUploadMb || 200
  storageForm.maxImageMb = data.storage.maxImageMb || 20
  storageForm.maxVideoMb = data.storage.maxVideoMb || 200

  authForm.baseUrl = data.auth.baseUrl || ''
  authForm.clientId = data.auth.clientId || ''
  authForm.clientSecret = ''
  authForm.poolId = data.auth.poolId || ''
  authForm.turnstileSiteKey = data.auth.turnstileSiteKey || ''
}

async function fetchConfig() {
  const data = await apiRequest<AdminConfigPayload>('/api/admin/config')
  config.value = data
  syncForms(data)
  checkedAt.value = new Date().toLocaleTimeString('zh-CN', { hour12: false })
  return data
}

async function loadConfig(showFeedback = false) {
  loadError.value = ''
  if (!showFeedback) {
    try {
      await fetchConfig()
    } catch (caught) {
      loadError.value =
        caught instanceof Error ? caught.message : '没能拉到系统配置，检查一下后端是否在运行。'
    }
    return
  }

  const res = await runWithFeedback(refreshState, fetchConfig, { minLoadingMs: 420, holdMs: 1400 })
  if (res.ok) {
    toast.success('系统状态已刷新')
  } else {
    loadError.value =
      res.error instanceof Error ? res.error.message : '没能拉到系统配置，检查一下后端是否在运行。'
  }
}

async function downloadBackup(url: string, fallbackName: string) {
  const response = await fetch(url, {
    method: 'GET',
    credentials: 'include'
  })
  if (!response.ok) {
    let message = `导出失败（HTTP ${response.status}）`
    try {
      const payload = await response.json()
      if (payload?.error) message = payload.error
    } catch {
      // ignore non-json error body
    }
    throw new Error(message)
  }
  const disposition = response.headers.get('content-disposition') || ''
  const match = disposition.match(/filename="?([^"]+)"?/i)
  const filename = match?.[1] || fallbackName
  const blob = await response.blob()
  const objectUrl = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = objectUrl
  anchor.download = filename
  document.body.appendChild(anchor)
  anchor.click()
  anchor.remove()
  setTimeout(() => URL.revokeObjectURL(objectUrl), 1500)
  return filename
}

async function handleExportDatabase() {
  const stamp = new Date().toISOString().slice(0, 19).replace(/[-:T]/g, '')
  const res = await runWithFeedback(
    exportDbState,
    () => downloadBackup('/api/admin/backup/database', `ymtv-backup-${stamp}.sqlite`),
    { minLoadingMs: 520, holdMs: 1800 }
  )
  if (res.ok) {
    toast.success(`已合并 WAL 缓存并导出 ${res.value}`)
    // 导出合并后刷新一次文件大小
    void fetchConfig()
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '导出数据库备份失败，请确认后端已重启。')
  }
}

async function handleExportConfig() {
  const stamp = new Date().toISOString().slice(0, 19).replace(/[-:T]/g, '')
  const res = await runWithFeedback(
    exportConfigState,
    () => downloadBackup('/api/admin/backup/config', `config-backup-${stamp}.yaml`),
    { minLoadingMs: 420, holdMs: 1600 }
  )
  if (res.ok) {
    toast.success(`已导出配置文件 ${res.value}`)
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '导出配置文件失败，请确认后端已重启。')
  }
}

async function handleCleanup() {
  if (
    !window.confirm(
      '会扫描服务器里没人再引用的图片和视频（帖子、评论、头像、储存卡、轮播都没用到），并直接清理掉。确定现在清理吗？'
    )
  ) {
    return
  }
  cleanupMessage.value = ''
  const res = await runWithFeedback(cleanupState, () => store.cleanupUploads(), {
    minLoadingMs: 520,
    holdMs: 2000
  })
  if (res.ok) {
    const kb = (res.value.freedBytes / 1024).toFixed(1)
    cleanupMessage.value = `清掉了 ${res.value.removedFiles} 个闲置文件，腾出 ${kb} KB 空间。`
    toast.success(cleanupMessage.value)
  } else {
    cleanupMessage.value = res.error instanceof Error ? res.error.message : '清理失败，稍后再试。'
    toast.error(cleanupMessage.value)
  }
}

async function handleReload() {
  const res = await runWithFeedback(
    reloadState,
    async () => {
      await apiRequest('/api/admin/config/reload', {
        method: 'POST',
        csrfToken: store.csrfToken
      })
      await fetchConfig()
    },
    { minLoadingMs: 500, holdMs: 1800 }
  )
  if (res.ok) {
    toast.success('已重新读取配置文件并生效')
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '重载配置失败')
  }
}

async function saveSite() {
  const res = await runWithFeedback(siteState, async () => {
    await apiRequest('/api/admin/config/site', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: {
        name: siteForm.name.trim(),
        description: siteForm.description.trim(),
        logoUrl: siteForm.logoUrl.trim(),
        faviconUrl: siteForm.faviconUrl.trim()
      }
    })
    await fetchConfig()
  })
  if (res.ok) {
    toast.success('站点信息已保存')
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '保存失败')
  }
}

async function saveCors() {
  const res = await runWithFeedback(corsState, async () => {
    const allowedOrigins = corsText.value
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    await apiRequest('/api/admin/config/cors', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: { allowedOrigins }
    })
    await fetchConfig()
  })
  if (res.ok) {
    toast.success('允许访问的域名已更新')
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '更新失败')
  }
}

function buildStoragePayload() {
  return {
    mode: storageForm.mode,
    endpoint: storageForm.endpoint.trim(),
    region: storageForm.region.trim() || 'auto',
    bucket: storageForm.bucket.trim(),
    siteResourceBucket: storageForm.siteResourceBucket.trim(),
    accessKeyId: storageForm.accessKeyId.trim(),
    secretAccessKey: storageForm.secretAccessKey.trim(),
    publicUrl: storageForm.publicUrl.trim(),
    presignPutTtlSecs: Number(storageForm.presignPutTtlSecs) || 600,
    presignGetTtlSecs: Number(storageForm.presignGetTtlSecs) || 600,
    maxUploadMb: Number(storageForm.maxUploadMb) || 200,
    maxImageMb: Number(storageForm.maxImageMb) || 20,
    maxVideoMb: Number(storageForm.maxVideoMb) || 200
  }
}

async function saveStorage() {
  const res = await runWithFeedback(storageState, async () => {
    await apiRequest('/api/admin/config/storage', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: buildStoragePayload()
    })
    storageForm.secretAccessKey = ''
    await fetchConfig()
  })
  if (res.ok) {
    toast.success('存储设置已保存并立即生效')
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '保存存储设置失败')
  }
}

async function testStorage() {
  storageTestMsg.value = ''
  const res = await runWithFeedback(
    testStorageState,
    () =>
      apiRequest<{ ok: boolean; message: string }>('/api/admin/config/storage/test', {
        method: 'POST',
        csrfToken: store.csrfToken,
        body: buildStoragePayload()
      }),
    { minLoadingMs: 560, holdMs: 2200 }
  )
  if (res.ok) {
    storageTestMsg.value = res.value.message || '读写测试通过'
    toast.success(storageTestMsg.value)
  } else {
    storageTestMsg.value = res.error instanceof Error ? res.error.message : '测试失败，请检查参数。'
    toast.error(storageTestMsg.value)
  }
}

async function saveAuth() {
  const res = await runWithFeedback(authState, async () => {
    await apiRequest('/api/admin/config/auth', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: {
        baseUrl: authForm.baseUrl.trim(),
        clientId: authForm.clientId.trim(),
        clientSecret: authForm.clientSecret.trim(),
        poolId: authForm.poolId.trim(),
        turnstileSiteKey: authForm.turnstileSiteKey.trim()
      }
    })
    authForm.clientSecret = ''
    await fetchConfig()
  })
  if (res.ok) {
    toast.success('登录接入设置已保存')
  } else {
    toast.error(res.error instanceof Error ? res.error.message : '保存失败')
  }
}

function onStorageModeChange(value: string | number) {
  storageForm.mode = value === 's3' ? 's3' : 'local'
}

onMounted(() => {
  loadConfig(false)
})
</script>

<template>
  <div class="space-y-6">
    <div
      v-if="loadError"
      class="rounded-[12px] border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-[13px] text-amber-700 dark:text-amber-300"
    >
      {{ loadError }}
    </div>

    <TabsRoot v-model="activeTab" activation-mode="automatic" class="space-y-5">
      <!-- Animate UI 滑动药丸分段控制器 -->
      <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <TabsList
          class="relative inline-flex max-w-full items-center gap-0.5 overflow-x-auto scrollbar-hide rounded-full border border-line/70 bg-canvas p-1 shadow-[inset_0_1px_2px_rgba(0,0,0,0.03)]"
        >
          <TabsTrigger
            v-for="tab in [
              { id: 'monitor', label: '运行概览' },
              { id: 'site', label: '站点与跨域' },
              { id: 'storage', label: '存储配置' },
              { id: 'auth', label: 'YunoPass 接入' }
            ]"
            :key="tab.id"
            :value="tab.id"
            class="relative z-10 inline-flex shrink-0 items-center whitespace-nowrap rounded-full px-4 py-1.5 text-[13px] font-medium text-faint transition-colors hover:text-ink focus-visible:outline-none data-[state=active]:bg-surface data-[state=active]:text-ink data-[state=active]:shadow-[0_1px_3px_rgba(0,0,0,0.07)]"
          >
            {{ tab.label }}
          </TabsTrigger>
        </TabsList>

        <div class="flex flex-wrap items-center gap-2 sm:shrink-0">
          <template v-if="expanded">
            <AdminActionButton
              :state="reloadState"
              variant="secondary"
              size="sm"
              pill
              icon="sync"
              label="重读配置"
              loading-label="读取中…"
              success-label="已重载"
              error-label="重载失败"
              @click="handleReload"
            />
            <AdminActionButton
              :state="refreshState"
              variant="secondary"
              size="sm"
              pill
              icon="redo"
              label="刷新"
              loading-label="刷新中…"
              success-label="已最新"
              error-label="刷新失败"
              @click="loadConfig(true)"
            />
          </template>
          <button
            v-if="!props.standalone"
            type="button"
            class="btn-secondary !min-h-[34px] !rounded-full !px-3.5 !text-[12px]"
            :aria-expanded="expanded"
            @click="expanded = !expanded"
          >
            {{ expanded ? '收起' : '展开设置' }}
          </button>
        </div>
      </div>

      <!-- Animate UI 精致嵌套窗口容器 -->
      <div
        v-if="expanded"
        class="admin-window-frame overflow-hidden rounded-[18px] border border-line bg-canvas p-1.5"
      >
        <!-- macOS 极简顶栏 -->
        <div class="flex flex-wrap items-center justify-between gap-2 px-3 py-2.5 sm:gap-3 sm:px-3.5">
          <div class="flex min-w-0 flex-1 items-center gap-2.5 sm:gap-3">
            <div class="flex shrink-0 items-center gap-1.5" aria-hidden="true">
              <span class="h-2.5 w-2.5 rounded-full bg-ink/15 transition-colors hover:bg-rose-400/80" />
              <span class="h-2.5 w-2.5 rounded-full bg-ink/15 transition-colors hover:bg-amber-400/80" />
              <span class="h-2.5 w-2.5 rounded-full bg-ink/15 transition-colors hover:bg-emerald-400/80" />
            </div>
            <CopyButton
              :content="config?.configPath || 'config.yaml'"
              class="inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-full border border-line/80 bg-surface px-2.5 py-0.5 font-mono text-[11px] text-faint shadow-[0_1px_2px_rgba(0,0,0,0.02)] transition-colors hover:border-ink/20 hover:text-ink"
              title="点击复制配置文件路径"
            >
              <span class="truncate">{{ config?.configPath || 'config.yaml' }}</span>
              <CopyButtonIcon class="inline-flex h-3 w-3 shrink-0 items-center justify-center">
                <template #icon>
                  <FontAwesomeIcon icon="copy" class="h-2.5 w-2.5 opacity-60" />
                </template>
                <template #copied-icon>
                  <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" style="color: var(--vue-emerald);" />
                </template>
              </CopyButtonIcon>
            </CopyButton>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <span
              class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-medium"
              style="background-color: var(--vue-emerald-soft); color: var(--vue-emerald);"
            >
              <span class="relative flex h-1.5 w-1.5">
                <span class="absolute inline-flex h-full w-full animate-ping rounded-full opacity-60" style="background-color: var(--vue-emerald);" />
                <span class="relative inline-flex h-1.5 w-1.5 rounded-full" style="background-color: var(--vue-emerald);" />
              </span>
              运行正常
            </span>
          </div>
        </div>

        <!-- 内层纯白工作区 -->
        <div class="overflow-hidden rounded-[13px] border border-line bg-surface">
          <!-- Tab 1: 运行概览 -->
          <TabsContent value="monitor" class="focus:outline-none">
            <div class="grid divide-y divide-line lg:grid-cols-12 lg:divide-x lg:divide-y-0">
              <!-- 左栏：环境状态 + 备份导出 + 维护 -->
              <div class="flex flex-col justify-between gap-6 p-4 sm:p-6 lg:col-span-5">
                <div class="space-y-5 sm:space-y-6">
                  <div>
                    <p class="text-[12px] text-faint">运行环境</p>
                    <p class="mt-1 break-words text-[20px] font-medium tracking-tight text-ink sm:text-[22px]">
                      {{ serverPlatformLabel }}
                    </p>
                    <p class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 font-mono text-[12px] text-faint">
                      <span v-if="config?.server.version">版本 v{{ config.server.version }}</span>
                      <span v-if="config?.server.version && config?.server.listenAddr" class="text-line" aria-hidden="true">·</span>
                      <span v-if="config?.server.listenAddr">监听 {{ config.server.listenAddr }}</span>
                    </p>
                  </div>

                  <ul class="space-y-3 text-[13px]">
                    <li class="flex items-center gap-2.5">
                      <span
                        class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[10px] text-white"
                        style="background-color: var(--vue-emerald);"
                      >
                        <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" />
                      </span>
                      <span class="text-muted">SQLite 数据库</span>
                      <code class="ml-auto shrink-0 rounded-md border border-line/60 bg-canvas px-2 py-0.5 font-mono text-[11px] text-ink">
                        {{ formatBytes(dbTotalBytes) }}
                      </code>
                    </li>
                    <li class="flex items-center gap-2.5">
                      <span
                        class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[10px] text-white"
                        :style="isS3Active ? 'background-color: var(--vue-emerald);' : 'background-color: rgb(var(--faint-rgb));'"
                      >
                        <FontAwesomeIcon icon="check" class="h-2.5 w-2.5" />
                      </span>
                      <span class="text-muted">对象存储</span>
                      <code class="ml-auto shrink-0 rounded-md border border-line/60 bg-canvas px-2 py-0.5 font-mono text-[11px] text-ink">
                        {{ storageBadgeLabel }}
                      </code>
                    </li>
                    <li class="flex items-center gap-2.5">
                      <span
                        class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[10px] text-white"
                        :style="config?.auth.clientSecretSet ? 'background-color: var(--vue-emerald);' : 'background-color: #d97706;'"
                      >
                        <FontAwesomeIcon :icon="config?.auth.clientSecretSet ? 'check' : 'exclamation'" class="h-2.5 w-2.5" />
                      </span>
                      <span class="text-muted">YunoPass 密钥</span>
                      <code class="ml-auto shrink-0 rounded-md border border-line/60 bg-canvas px-2 py-0.5 font-mono text-[11px] text-ink">
                        {{ config?.auth.clientSecretSet ? '已配置' : '待补全' }}
                      </code>
                    </li>
                  </ul>
                </div>

                <!-- 便捷备份导出 -->
                <div class="space-y-4 border-t border-line pt-5">
                  <div>
                    <p class="text-[13px] font-medium text-ink">数据与配置备份</p>
                    <p class="mt-0.5 text-[11px] leading-5 text-faint">
                      导出 SQLite 时会自动执行 WAL 检查点合并缓存并生成一致快照。
                    </p>
                  </div>
                  <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <AdminActionButton
                      :state="exportDbState"
                      variant="primary"
                      size="sm"
                      icon="database"
                      label="导出数据库"
                      loading-label="合并并导出…"
                      success-label="已开始下载"
                      error-label="导出失败"
                      class="w-full justify-center"
                      @click="handleExportDatabase"
                    />
                    <AdminActionButton
                      :state="exportConfigState"
                      variant="secondary"
                      size="sm"
                      icon="download"
                      label="导出 config.yaml"
                      loading-label="打包中…"
                      success-label="已开始下载"
                      error-label="导出失败"
                      class="w-full justify-center"
                      @click="handleExportConfig"
                    />
                  </div>

                  <div class="flex flex-col items-start gap-2.5 border-t border-line/70 pt-4 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
                    <p class="text-[12px] text-faint">清理无引用的闲置媒体文件</p>
                    <AdminActionButton
                      :state="cleanupState"
                      variant="secondary"
                      size="sm"
                      label="立即清理"
                      loading-label="扫描中…"
                      success-label="已清理"
                      error-label="清理失败"
                      @click="handleCleanup"
                    />
                  </div>
                  <p v-if="cleanupMessage" class="text-[12px]" style="color: var(--vue-emerald);">
                    {{ cleanupMessage }}
                  </p>
                </div>
              </div>

              <!-- 右栏：SQLite 与 S3 空间卡片 + 路径详情 -->
              <div class="admin-dot-bg flex flex-col justify-between gap-4 p-4 sm:gap-5 sm:p-6 lg:col-span-7">
                <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <div class="admin-card p-3.5 sm:p-4">
                    <p class="text-[12px] text-faint">SQLite 数据库</p>
                    <p class="mt-2 text-[22px] font-medium tabular-nums tracking-tight text-ink sm:text-[24px]">
                      {{ formatBytes(dbTotalBytes) }}
                    </p>
                    <p class="mt-1 font-mono text-[11px] leading-4 text-faint">
                      主库 {{ formatBytes(dbFileBytes) }} · WAL {{ formatBytes(dbWalBytes) }}
                    </p>
                  </div>
                  <div class="admin-card p-3.5 sm:p-4">
                    <p class="text-[12px] text-faint">{{ isS3Active ? 'S3 媒体占用' : '本地媒体占用' }}</p>
                    <p class="mt-2 text-[22px] font-medium tabular-nums tracking-tight text-ink sm:text-[24px]">
                      {{ formatBytes(mediaSpaceBytes) }}
                    </p>
                    <p class="mt-1 font-mono text-[11px] leading-4 text-faint">
                      共 {{ mediaFileCount }} 个对象
                    </p>
                  </div>
                  <div class="admin-card p-3.5 sm:p-4">
                    <p class="text-[12px] text-faint">合计总占用</p>
                    <p class="mt-2 text-[22px] font-medium tabular-nums tracking-tight text-ink sm:text-[24px]">
                      {{ formatBytes(totalSpaceBytes) }}
                    </p>
                    <p class="mt-1 font-mono text-[11px] leading-4 text-faint">
                      数据库与媒体合计
                    </p>
                  </div>
                </div>

                <!-- 关键路径（支持一键复制） -->
                <div class="admin-card overflow-hidden">
                  <dl class="divide-y divide-line px-3.5 text-[12px] sm:px-4">
                    <div class="flex flex-col items-start gap-1.5 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">数据库路径</dt>
                      <dd class="flex w-full min-w-0 items-center justify-between gap-1.5 sm:w-auto sm:max-w-[70%] sm:justify-end">
                        <span class="truncate font-mono text-ink" :title="config?.server.databasePath || ''">
                          {{ config?.server.databasePath || '—' }}
                        </span>
                        <CopyButton
                          v-if="config?.server.databasePath"
                          :content="config.server.databasePath"
                          class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-line/70 bg-canvas text-faint transition-colors hover:border-ink/25 hover:text-ink"
                          title="复制数据库路径"
                        >
                          <CopyButtonIcon class="inline-flex h-3 w-3 items-center justify-center">
                            <template #icon><FontAwesomeIcon icon="copy" class="h-2.5 w-2.5" /></template>
                            <template #copied-icon><FontAwesomeIcon icon="check" class="h-2.5 w-2.5" style="color: var(--vue-emerald);" /></template>
                          </CopyButtonIcon>
                        </CopyButton>
                      </dd>
                    </div>

                    <div class="flex flex-col items-start gap-1.5 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">{{ isS3Active ? 'S3 链接路径' : '本地媒体路径' }}</dt>
                      <dd class="flex w-full min-w-0 items-center justify-between gap-1.5 sm:w-auto sm:max-w-[70%] sm:justify-end">
                        <span class="truncate font-mono text-ink" :title="s3DisplayLink">
                          {{ s3DisplayLink }}
                        </span>
                        <CopyButton
                          v-if="s3DisplayLink !== '—' && s3DisplayLink !== '未配置'"
                          :content="s3DisplayLink"
                          class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-line/70 bg-canvas text-faint transition-colors hover:border-ink/25 hover:text-ink"
                          title="复制 S3 链接路径"
                        >
                          <CopyButtonIcon class="inline-flex h-3 w-3 items-center justify-center">
                            <template #icon><FontAwesomeIcon icon="copy" class="h-2.5 w-2.5" /></template>
                            <template #copied-icon><FontAwesomeIcon icon="check" class="h-2.5 w-2.5" style="color: var(--vue-emerald);" /></template>
                          </CopyButtonIcon>
                        </CopyButton>
                      </dd>
                    </div>

                    <div v-if="config?.storage.mode === 's3'" class="flex flex-col items-start gap-1 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">存储桶 / 区域</dt>
                      <dd class="max-w-full truncate font-mono text-ink">
                        {{ config?.storage.bucket || '—' }} / {{ config?.storage.region || 'auto' }}
                      </dd>
                    </div>

                    <div class="flex flex-col items-start gap-1 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">对外网址</dt>
                      <dd class="max-w-full truncate font-mono text-ink">{{ config?.server.publicUrl || '未设置' }}</dd>
                    </div>

                    <div class="flex flex-col items-start gap-1 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">安全 Cookie / 开发模式</dt>
                      <dd class="font-mono text-ink">
                        {{ config?.server.secureCookies ? 'on' : 'off' }} / {{ config?.server.devMode ? 'on' : 'off' }}
                      </dd>
                    </div>

                    <div class="flex flex-col items-start gap-1 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4">
                      <dt class="shrink-0 text-faint">最近检查</dt>
                      <dd class="font-mono text-faint">{{ checkedAt || '—' }}</dd>
                    </div>
                  </dl>
                </div>
              </div>
            </div>
          </TabsContent>

          <!-- Tab 2: 站点与跨域 -->
          <TabsContent value="site" class="focus:outline-none">
            <div class="grid divide-y divide-line lg:grid-cols-2 lg:divide-x lg:divide-y-0">
              <form class="flex flex-col p-4 sm:p-6" @submit.prevent="saveSite">
                <h3 class="text-[16px] font-medium text-ink">站点基本信息</h3>
                <p class="mt-1 text-[13px] text-faint">修改后前台标题、描述和图标立即生效。</p>
                <div class="mt-5 flex-1 space-y-4">
                  <label class="block">
                    <span class="mb-1.5 block text-[12px] font-medium text-muted">站点名称</span>
                    <input v-model="siteForm.name" type="text" class="field-input" />
                  </label>
                  <label class="block">
                    <span class="mb-1.5 block text-[12px] font-medium text-muted">站点简介</span>
                    <textarea v-model="siteForm.description" rows="2" class="field-input resize-none py-2" />
                  </label>
                  <div class="grid gap-3 sm:grid-cols-2">
                    <label class="block">
                      <span class="mb-1.5 block text-[12px] font-medium text-muted">Logo 地址</span>
                      <input v-model="siteForm.logoUrl" type="text" placeholder="留空默认" class="field-input font-mono text-[12px]" />
                    </label>
                    <label class="block">
                      <span class="mb-1.5 block text-[12px] font-medium text-muted">Favicon 地址</span>
                      <input v-model="siteForm.faviconUrl" type="text" placeholder="留空默认" class="field-input font-mono text-[12px]" />
                    </label>
                  </div>
                </div>
                <div class="mt-6 flex justify-end">
                  <AdminActionButton
                    type="submit"
                    :state="siteState"
                    label="保存站点信息"
                    loading-label="保存中…"
                    success-label="已保存"
                    error-label="保存失败"
                  />
                </div>
              </form>

              <form class="admin-dot-bg flex flex-col p-4 sm:p-6" @submit.prevent="saveCors">
                <h3 class="text-[16px] font-medium text-ink">允许跨域访问的域名</h3>
                <p class="mt-1 text-[13px] text-faint">每行一个完整 Origin（含协议和端口，无末尾斜杠）。</p>
                <div class="mt-5 flex-1">
                  <textarea
                    v-model="corsText"
                    rows="7"
                    class="field-input h-full min-h-[180px] w-full resize-none py-3 font-mono text-[12px] leading-6"
                    placeholder="https://example.com"
                  />
                </div>
                <div class="mt-6 flex justify-end">
                  <AdminActionButton
                    type="submit"
                    :state="corsState"
                    label="保存域名列表"
                    loading-label="更新中…"
                    success-label="已更新"
                    error-label="更新失败"
                  />
                </div>
              </form>
            </div>
          </TabsContent>

          <!-- Tab 3: 存储配置 -->
          <TabsContent value="storage" class="focus:outline-none">
            <form class="p-4 sm:p-6" @submit.prevent="saveStorage">
              <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <div>
                  <h3 class="text-[16px] font-medium text-ink">对象存储配置</h3>
                  <p class="mt-1 text-[13px] text-faint">切换本地目录或 S3 / Cloudflare R2 存储桶。</p>
                </div>
                <TabsRoot :model-value="storageForm.mode" activation-mode="automatic" @update:model-value="onStorageModeChange">
                  <TabsList class="relative inline-flex rounded-full border border-line/70 bg-canvas p-1 shadow-[inset_0_1px_2px_rgba(0,0,0,0.03)]">
                    <TabsTrigger
                      value="local"
                      class="relative z-10 rounded-full px-3.5 py-1 text-[12px] font-medium text-faint transition-colors hover:text-ink data-[state=active]:bg-surface data-[state=active]:text-ink data-[state=active]:shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                    >
                      本地目录
                    </TabsTrigger>
                    <TabsTrigger
                      value="s3"
                      class="relative z-10 rounded-full px-3.5 py-1 text-[12px] font-medium text-faint transition-colors hover:text-ink data-[state=active]:bg-surface data-[state=active]:text-ink data-[state=active]:shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                    >
                      S3 / R2
                    </TabsTrigger>
                  </TabsList>
                </TabsRoot>
              </div>

              <div v-if="storageForm.mode === 's3'" class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Endpoint</span>
                  <input v-model="storageForm.endpoint" type="text" class="field-input font-mono text-[12px]" placeholder="https://..." />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Region</span>
                  <input v-model="storageForm.region" type="text" class="field-input font-mono text-[12px]" placeholder="auto" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Bucket 桶名</span>
                  <input v-model="storageForm.bucket" type="text" class="field-input font-mono text-[12px]" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Access Key ID</span>
                  <input v-model="storageForm.accessKeyId" type="text" class="field-input font-mono text-[12px]" autocomplete="off" />
                </label>
                <label class="block">
                  <span class="mb-1.5 flex items-center justify-between text-[12px] font-medium text-muted">
                    <span>Secret Access Key</span>
                    <span
                      v-if="config?.storage.secretAccessKeySet"
                      class="rounded-full px-2 py-0.5 text-[10px] font-medium"
                      style="background-color: var(--vue-emerald-soft); color: var(--vue-emerald);"
                    >
                      已保存
                    </span>
                  </span>
                  <div class="flex gap-1.5">
                    <input
                      v-model="storageForm.secretAccessKey"
                      :type="showS3Secret ? 'text' : 'password'"
                      class="field-input flex-1 font-mono text-[12px]"
                      placeholder="留空保持原密钥"
                      autocomplete="off"
                    />
                    <button
                      type="button"
                      class="btn-secondary shrink-0 !px-3 !text-[12px]"
                      @click="showS3Secret = !showS3Secret"
                    >
                      {{ showS3Secret ? '隐藏' : '显示' }}
                    </button>
                  </div>
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">对外访问域名（可选）</span>
                  <input v-model="storageForm.publicUrl" type="text" class="field-input font-mono text-[12px]" placeholder="留空走后端转发" />
                </label>
              </div>

              <div class="mt-6 grid gap-4 border-t border-line pt-5 sm:grid-cols-3">
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">单张图片上限 (MB)</span>
                  <input v-model.number="storageForm.maxImageMb" type="number" min="1" class="field-input font-mono" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">单个视频上限 (MB)</span>
                  <input v-model.number="storageForm.maxVideoMb" type="number" min="1" class="field-input font-mono" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">上传总上限 (MB)</span>
                  <input v-model.number="storageForm.maxUploadMb" type="number" min="1" class="field-input font-mono" />
                </label>
              </div>

              <p v-if="storageTestMsg" class="mt-4 text-[12px]" style="color: var(--vue-emerald);">{{ storageTestMsg }}</p>

              <div class="mt-6 flex flex-wrap items-center justify-end gap-2.5">
                <AdminActionButton
                  v-if="storageForm.mode === 's3'"
                  :state="testStorageState"
                  variant="secondary"
                  label="测试读写连通性"
                  loading-label="测试中…"
                  success-label="连通正常"
                  error-label="测试失败"
                  @click="testStorage"
                />
                <AdminActionButton
                  type="submit"
                  :state="storageState"
                  label="保存存储设置"
                  loading-label="保存中…"
                  success-label="已保存生效"
                  error-label="保存失败"
                />
              </div>
            </form>
          </TabsContent>

          <!-- Tab 4: YunoPass 接入 -->
          <TabsContent value="auth" class="focus:outline-none">
            <form class="p-4 sm:p-6" @submit.prevent="saveAuth">
              <h3 class="text-[16px] font-medium text-ink">YunoPass 统一登录接入</h3>
              <p class="mt-1 text-[13px] text-faint">密钥留空保存时不会清空原有密钥。</p>
              <div class="mt-6 grid gap-4 sm:grid-cols-2">
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">服务地址</span>
                  <input v-model="authForm.baseUrl" type="text" class="field-input font-mono text-[12px]" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">所属用户池 ID</span>
                  <input v-model="authForm.poolId" type="text" class="field-input font-mono text-[12px]" />
                </label>
                <label class="block">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Client ID</span>
                  <input v-model="authForm.clientId" type="text" class="field-input font-mono text-[12px]" />
                </label>
                <label class="block">
                  <span class="mb-1.5 flex items-center justify-between text-[12px] font-medium text-muted">
                    <span>Client Secret</span>
                    <span
                      class="rounded-full px-2 py-0.5 text-[10px] font-medium"
                      :style="config?.auth.clientSecretSet ? 'background-color: var(--vue-emerald-soft); color: var(--vue-emerald);' : ''"
                      :class="config?.auth.clientSecretSet ? '' : 'bg-amber-500/15 text-amber-700 dark:text-amber-300'"
                    >
                      {{ config?.auth.clientSecretSet ? '已保存' : '未填' }}
                    </span>
                  </span>
                  <div class="flex gap-1.5">
                    <input
                      v-model="authForm.clientSecret"
                      :type="showAuthSecret ? 'text' : 'password'"
                      class="field-input flex-1 font-mono text-[12px]"
                      placeholder="留空保持原密钥"
                      autocomplete="off"
                    />
                    <button
                      type="button"
                      class="btn-secondary shrink-0 !px-3 !text-[12px]"
                      @click="showAuthSecret = !showAuthSecret"
                    >
                      {{ showAuthSecret ? '隐藏' : '显示' }}
                    </button>
                  </div>
                </label>
                <label class="block sm:col-span-2">
                  <span class="mb-1.5 block text-[12px] font-medium text-muted">Turnstile Site Key（可选）</span>
                  <input v-model="authForm.turnstileSiteKey" type="text" class="field-input font-mono text-[12px]" />
                </label>
              </div>
              <div class="mt-6 flex justify-end">
                <AdminActionButton
                  type="submit"
                  :state="authState"
                  label="保存接入设置"
                  loading-label="保存中…"
                  success-label="已保存"
                  error-label="保存失败"
                />
              </div>
            </form>
          </TabsContent>
        </div>
      </div>
    </TabsRoot>
  </div>
</template>
