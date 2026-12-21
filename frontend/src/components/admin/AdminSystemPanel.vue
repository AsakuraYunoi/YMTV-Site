<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { apiRequest } from '../../lib/api'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'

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
const loading = ref(false)
const loadError = ref('')
const config = ref<AdminConfigPayload | null>(null)
const checkedAt = ref('')

// 清理未引用文件
const cleaning = ref(false)
const cleanupMessage = ref('')

// 热重载
const reloading = ref(false)

// 站点与跨域
const siteForm = reactive({
  name: '',
  description: '',
  logoUrl: '',
  faviconUrl: ''
})
const corsText = ref('')
const savingSite = ref(false)
const savingCors = ref(false)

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
const savingStorage = ref(false)
const testingStorage = ref(false)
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
const savingAuth = ref(false)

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
  () => (config.value?.metrics?.dbTotalBytes ?? 0) + mediaSpaceBytes.value
)

const storageBadgeLabel = computed(() => {
  if (isS3Active.value) return 'S3 存储已就绪'
  if (config.value?.storage.mode === 's3') return 'S3 参数待补全'
  return '本地文件存储'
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

async function loadConfig(showSuccess = false) {
  loading.value = true
  loadError.value = ''
  try {
    const data = await apiRequest<AdminConfigPayload>('/api/admin/config')
    config.value = data
    syncForms(data)
    checkedAt.value = new Date().toLocaleTimeString('zh-CN', { hour12: false })
    if (showSuccess) toast.success('系统状态已刷新')
  } catch (caught) {
    loadError.value =
      caught instanceof Error ? caught.message : '没能拉到系统配置，检查一下后端是否在运行。'
  } finally {
    loading.value = false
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
  cleaning.value = true
  cleanupMessage.value = ''
  try {
    const res = await store.cleanupUploads()
    const kb = (res.freedBytes / 1024).toFixed(1)
    cleanupMessage.value = `清掉了 ${res.removedFiles} 个闲置文件，腾出 ${kb} KB 空间。`
    toast.success(cleanupMessage.value)
  } catch (caught) {
    cleanupMessage.value = caught instanceof Error ? caught.message : '清理失败，稍后再试。'
  } finally {
    cleaning.value = false
  }
}

async function handleReload() {
  reloading.value = true
  try {
    await apiRequest('/api/admin/config/reload', {
      method: 'POST',
      csrfToken: store.csrfToken
    })
    await loadConfig(false)
    toast.success('已重新读取配置文件并生效')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '重载配置失败')
  } finally {
    reloading.value = false
  }
}

async function saveSite() {
  savingSite.value = true
  try {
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
    toast.success('站点信息已保存')
    await loadConfig(false)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '保存失败')
  } finally {
    savingSite.value = false
  }
}

async function saveCors() {
  savingCors.value = true
  try {
    const allowedOrigins = corsText.value
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    await apiRequest('/api/admin/config/cors', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: { allowedOrigins }
    })
    toast.success('允许访问的域名已更新')
    await loadConfig(false)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '更新失败')
  } finally {
    savingCors.value = false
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
  savingStorage.value = true
  try {
    await apiRequest('/api/admin/config/storage', {
      method: 'PUT',
      csrfToken: store.csrfToken,
      body: buildStoragePayload()
    })
    storageForm.secretAccessKey = ''
    toast.success('存储设置已保存并立即生效')
    await loadConfig(false)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '保存存储设置失败')
  } finally {
    savingStorage.value = false
  }
}

async function testStorage() {
  testingStorage.value = true
  storageTestMsg.value = ''
  try {
    const res = await apiRequest<{ ok: boolean; message: string }>(
      '/api/admin/config/storage/test',
      {
        method: 'POST',
        csrfToken: store.csrfToken,
        body: buildStoragePayload()
      }
    )
    storageTestMsg.value = res.message || '读写测试通过'
    toast.success(storageTestMsg.value)
  } catch (caught) {
    storageTestMsg.value = caught instanceof Error ? caught.message : '测试失败，请检查参数。'
    toast.error(storageTestMsg.value)
  } finally {
    testingStorage.value = false
  }
}

async function saveAuth() {
  savingAuth.value = true
  try {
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
    toast.success('登录接入设置已保存')
    await loadConfig(false)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '保存失败')
  } finally {
    savingAuth.value = false
  }
}

onMounted(() => {
  loadConfig(false)
})
</script>

<template>
  <section class="admin-card overflow-hidden">
    <!-- 顶部折叠状态栏 -->
    <div
      class="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between"
      :class="expanded ? 'border-b border-line/45' : ''"
    >
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-2">
          <span class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[10px] bg-mist/80 text-apple-link">
            <FontAwesomeIcon icon="sliders-h" class="h-3.5 w-3.5" aria-hidden="true" />
          </span>
          <h2 class="text-[15px] font-semibold text-ink">系统设置与运行状态</h2>
          <span class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/12 px-2.5 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
            <span class="h-1.5 w-1.5 rounded-full bg-emerald-500" />
            运行正常
          </span>
          <span
            class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-medium"
            :class="
              isS3Active
                ? 'bg-blue-500/12 text-blue-700 dark:text-blue-300'
                : config?.storage.mode === 's3'
                  ? 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
                  : 'bg-mist/80 text-muted'
            "
          >
            {{ storageBadgeLabel }}
          </span>
        </div>
        <p class="mt-1.5 text-[12px] text-faint sm:pl-10">
          {{ props.standalone ? '站点信息、跨域域名、S3 存储和 YunoPass 登录接入，修改后按需热重载或即时生效。' : '低频高级配置：站点信息、跨域域名、S3 存储和 YunoPass 登录接入。平时无需展开。' }}
        </p>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-2 sm:pl-0 pl-10">
        <template v-if="expanded">
          <button
            type="button"
            class="btn-secondary min-h-[34px] px-3 text-[12px]"
            :disabled="reloading"
            @click="handleReload"
          >
            <FontAwesomeIcon icon="sync" class="h-2.5 w-2.5" :class="{ 'animate-spin': reloading }" />
            {{ reloading ? '读取中…' : '重读配置' }}
          </button>
          <button
            type="button"
            class="btn-secondary min-h-[34px] px-3 text-[12px]"
            :disabled="loading"
            @click="loadConfig(true)"
          >
            {{ loading ? '刷新中…' : '刷新' }}
          </button>
        </template>
        <button
          v-if="!props.standalone"
          type="button"
          class="inline-flex min-h-[34px] items-center gap-1.5 rounded-full border border-line/70 bg-canvas/70 px-3.5 text-[12px] font-medium text-ink transition-colors hover:border-pujiang/40 hover:bg-mist/80 hover:text-apple-link"
          :aria-expanded="expanded"
          @click="expanded = !expanded"
        >
          {{ expanded ? '收起设置' : '展开系统设置' }}
          <FontAwesomeIcon
            :icon="expanded ? 'chevron-down' : 'chevron-right'"
            class="h-2.5 w-2.5 transition-transform duration-200"
            aria-hidden="true"
          />
        </button>
      </div>
    </div>

    <template v-if="expanded">
      <!-- 分段标签 -->
      <div class="border-b border-line/45 bg-canvas/40 px-5 py-3">
        <div class="inline-flex flex-wrap items-center gap-1 rounded-[12px] bg-mist/60 p-1">
          <button
            v-for="tab in [
              { id: 'monitor', label: '运行概览' },
              { id: 'site', label: '站点与跨域' },
              { id: 'storage', label: '存储配置' },
              { id: 'auth', label: 'YunoPass 接入' }
            ]"
            :key="tab.id"
            type="button"
            class="rounded-[9px] px-3.5 py-1.5 text-[12px] font-medium transition-all"
            :class="
              activeTab === tab.id
                ? 'bg-surface text-ink shadow-soft'
                : 'text-faint hover:text-ink'
            "
            @click="activeTab = tab.id as 'monitor' | 'site' | 'storage' | 'auth'"
          >
            {{ tab.label }}
          </button>
        </div>
      </div>

      <div class="p-5">
        <div
          v-if="loadError"
          class="mb-4 rounded-[12px] border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-[12px] text-amber-600 dark:text-amber-300"
        >
          {{ loadError }}
        </div>

        <!-- Tab 1: 运行概览 -->
        <div v-if="activeTab === 'monitor'" class="space-y-4">
          <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-[14px] bg-canvas/55 p-4">
              <p class="text-[11px] text-faint">服务器信息</p>
              <p class="mt-1.5 truncate text-xl font-semibold text-ink">{{ serverPlatformLabel }}</p>
              <p class="mt-1 truncate font-mono text-[11px] text-faint">v{{ config?.server.version || '—' }} · {{ config?.server.listenAddr || '—' }}</p>
            </div>
            <div class="rounded-[14px] bg-canvas/55 p-4">
              <p class="text-[11px] text-faint">存储与数据库</p>
              <p class="mt-1.5 text-xl font-semibold tabular-nums text-ink">{{ formatBytes(totalSpaceBytes) }}</p>
              <p class="mt-1 truncate text-[11px] text-faint">DB {{ formatBytes(config?.metrics?.dbTotalBytes ?? 0) }} · 媒体 {{ formatBytes(mediaSpaceBytes) }}（{{ mediaFileCount }} 个）</p>
            </div>
            <div class="rounded-[14px] bg-canvas/55 p-4">
              <p class="text-[11px] text-faint">存储模式</p>
              <p class="mt-1.5 text-xl font-semibold text-ink">{{ config?.storage.mode === 's3' ? 'S3' : '本地' }}</p>
              <p class="mt-1 truncate font-mono text-[11px] text-faint">{{ config?.storage.bucket || '本地上传目录' }}</p>
            </div>
            <div class="rounded-[14px] bg-canvas/55 p-4">
              <p class="text-[11px] text-faint">登录接入</p>
              <p class="mt-1.5 text-xl font-semibold text-ink">{{ config?.auth.clientSecretSet ? '已配密钥' : '待配密钥' }}</p>
              <p class="mt-1 truncate font-mono text-[11px] text-faint">池 {{ config?.auth.poolId || '—' }}</p>
            </div>
          </div>

          <div class="grid gap-4 lg:grid-cols-2">
            <div class="rounded-[14px] bg-canvas/45 p-4">
              <h3 class="text-[13px] font-semibold text-ink">服务与数据库</h3>
              <dl class="mt-3 divide-y divide-line/35 text-[12px]">
                <div class="flex items-center justify-between gap-3 py-2">
                  <dt class="text-faint">监听地址</dt>
                  <dd class="font-mono text-ink">{{ config?.server.listenAddr || '—' }}</dd>
                </div>
                <div class="flex items-center justify-between gap-3 py-2">
                  <dt class="text-faint">对外网址</dt>
                  <dd class="truncate font-mono text-ink">{{ config?.server.publicUrl || '未设置' }}</dd>
                </div>
                <div class="flex items-center justify-between gap-3 py-2">
                  <dt class="text-faint">数据库文件</dt>
                  <dd class="truncate font-mono text-ink" :title="config?.server.databasePath">{{ config?.server.databasePath || '—' }}</dd>
                </div>
                <div class="flex items-center justify-between gap-3 py-2">
                  <dt class="text-faint">配置文件路径</dt>
                  <dd class="truncate font-mono text-ink" :title="config?.configPath">{{ config?.configPath || '—' }}</dd>
                </div>
              </dl>
            </div>

            <div class="flex flex-col justify-between gap-4 rounded-[14px] bg-canvas/45 p-4">
              <div>
                <h3 class="text-[13px] font-semibold text-ink">开关与维护</h3>
                <div class="mt-3 flex flex-wrap gap-2">
                  <span class="rounded-full bg-surface px-2.5 py-1 text-[11px] text-muted ring-1 ring-line/45">
                    安全 Cookie：{{ config?.server.secureCookies ? '开' : '关' }}
                  </span>
                  <span class="rounded-full bg-surface px-2.5 py-1 text-[11px] text-muted ring-1 ring-line/45">
                    开发模式：{{ config?.server.devMode ? '开' : '关' }}
                  </span>
                  <span class="rounded-full bg-surface px-2.5 py-1 text-[11px] text-muted ring-1 ring-line/45">
                    单图上限 {{ config?.storage.maxImageMb ?? 20 }} MB
                  </span>
                  <span class="rounded-full bg-surface px-2.5 py-1 text-[11px] text-muted ring-1 ring-line/45">
                    视频上限 {{ config?.storage.maxVideoMb ?? 200 }} MB
                  </span>
                  <span class="rounded-full bg-surface px-2.5 py-1 text-[11px] text-muted ring-1 ring-line/45">
                    最近刷新 {{ checkedAt || '—' }}
                  </span>
                </div>
              </div>

              <div class="border-t border-line/40 pt-3">
                <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                  <p class="text-[11px] text-faint">清理删帖或换头像后遗留的无用媒体文件。</p>
                  <button
                    type="button"
                    class="btn-secondary min-h-[34px] shrink-0 justify-center px-3 text-[12px]"
                    :disabled="cleaning"
                    @click="handleCleanup"
                  >
                    <FontAwesomeIcon icon="broom" class="h-3 w-3" />
                    {{ cleaning ? '正在清理…' : '清理未引用媒体' }}
                  </button>
                </div>
                <p v-if="cleanupMessage" class="mt-2 text-[11px] text-apple-link">{{ cleanupMessage }}</p>
              </div>
            </div>
          </div>
        </div>

        <!-- Tab 2: 站点与跨域 -->
        <div v-else-if="activeTab === 'site'" class="grid gap-4 lg:grid-cols-2">
          <form class="space-y-3 rounded-[14px] bg-canvas/45 p-4" @submit.prevent="saveSite">
            <div>
              <h3 class="text-[13px] font-semibold text-ink">站点基本信息</h3>
              <p class="mt-0.5 text-[11px] text-faint">修改后前台标题、描述和图标会直接生效。</p>
            </div>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">站点名称</span>
              <input v-model="siteForm.name" type="text" class="field-input py-2 text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">站点简介</span>
              <textarea v-model="siteForm.description" rows="2" class="field-input py-2 text-xs" />
            </label>
            <div class="grid gap-3 sm:grid-cols-2">
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Logo 地址</span>
                <input v-model="siteForm.logoUrl" type="text" placeholder="留空使用默认图标" class="field-input py-2 font-mono text-xs" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Favicon 图标地址</span>
                <input v-model="siteForm.faviconUrl" type="text" placeholder="留空使用默认图标" class="field-input py-2 font-mono text-xs" />
              </label>
            </div>
            <div class="flex justify-end pt-1">
              <button type="submit" class="btn-primary min-h-[36px] px-4 text-xs" :disabled="savingSite">
                {{ savingSite ? '保存中…' : '保存站点信息' }}
              </button>
            </div>
          </form>

          <form class="flex flex-col justify-between gap-3 rounded-[14px] bg-canvas/45 p-4" @submit.prevent="saveCors">
            <div class="space-y-3">
              <div>
                <h3 class="text-[13px] font-semibold text-ink">允许跨域访问的域名</h3>
                <p class="mt-0.5 text-[11px] text-faint">一行一个完整域名（带协议和端口，不要带末尾斜杠）。同域部署一般不用修改。</p>
              </div>
              <textarea
                v-model="corsText"
                rows="6"
                class="field-input py-2 font-mono text-xs"
                placeholder="一行一个域名"
              />
            </div>
            <div class="flex justify-end pt-1">
              <button type="submit" class="btn-primary min-h-[36px] px-4 text-xs" :disabled="savingCors">
                {{ savingCors ? '保存中…' : '保存域名列表' }}
              </button>
            </div>
          </form>
        </div>

        <!-- Tab 3: 存储配置 -->
        <form
          v-else-if="activeTab === 'storage'"
          class="space-y-4 rounded-[14px] bg-canvas/45 p-4"
          @submit.prevent="saveStorage"
        >
          <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <h3 class="text-[13px] font-semibold text-ink">图片与视频存哪里</h3>
              <p class="mt-0.5 text-[11px] text-faint">本地目录最省事；S3 / R2 可把大文件存到云存储桶。</p>
            </div>
            <div class="inline-flex rounded-[10px] bg-mist/70 p-0.5">
              <button
                type="button"
                class="rounded-[8px] px-3 py-1.5 text-[11px] font-medium transition-colors"
                :class="storageForm.mode === 'local' ? 'bg-pujiang text-white' : 'text-faint hover:text-ink'"
                @click="storageForm.mode = 'local'"
              >
                本地目录
              </button>
              <button
                type="button"
                class="rounded-[8px] px-3 py-1.5 text-[11px] font-medium transition-colors"
                :class="storageForm.mode === 's3' ? 'bg-pujiang text-white' : 'text-faint hover:text-ink'"
                @click="storageForm.mode = 's3'"
              >
                S3 / R2 存储桶
              </button>
            </div>
          </div>

          <template v-if="storageForm.mode === 's3'">
            <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Endpoint</span>
                <input v-model="storageForm.endpoint" type="text" class="field-input py-2 font-mono text-xs" placeholder="服务商给的 S3 地址" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Region</span>
                <input v-model="storageForm.region" type="text" class="field-input py-2 font-mono text-xs" placeholder="auto" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Bucket 桶名</span>
                <input v-model="storageForm.bucket" type="text" class="field-input py-2 font-mono text-xs" placeholder="填写桶名" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">Access Key ID</span>
                <input v-model="storageForm.accessKeyId" type="text" class="field-input py-2 font-mono text-xs" autocomplete="off" />
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">
                  Secret Access Key
                  <span v-if="config?.storage.secretAccessKeySet" class="ml-1 text-emerald-500">已填</span>
                </span>
                <div class="flex gap-1.5">
                  <input
                    v-model="storageForm.secretAccessKey"
                    :type="showS3Secret ? 'text' : 'password'"
                    class="field-input flex-1 py-2 font-mono text-xs"
                    placeholder="留空保持原密钥"
                    autocomplete="off"
                  />
                  <button
                    type="button"
                    class="btn-secondary min-h-[38px] shrink-0 px-3 text-[11px]"
                    @click="showS3Secret = !showS3Secret"
                  >
                    {{ showS3Secret ? '隐藏' : '显示' }}
                  </button>
                </div>
              </label>
              <label class="block">
                <span class="mb-1 block text-[11px] font-medium text-faint">对外访问域名（可选）</span>
                <input v-model="storageForm.publicUrl" type="text" class="field-input py-2 font-mono text-xs" placeholder="留空则走后端转发" />
              </label>
            </div>
          </template>

          <div class="grid gap-3 border-t border-line/40 pt-3 sm:grid-cols-3">
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">单张图片上限 (MB)</span>
              <input v-model.number="storageForm.maxImageMb" type="number" min="1" class="field-input py-2 font-mono text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">单个视频上限 (MB)</span>
              <input v-model.number="storageForm.maxVideoMb" type="number" min="1" class="field-input py-2 font-mono text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">上传总上限 (MB)</span>
              <input v-model.number="storageForm.maxUploadMb" type="number" min="1" class="field-input py-2 font-mono text-xs" />
            </label>
          </div>

          <p v-if="storageTestMsg" class="text-[11px] text-apple-link">{{ storageTestMsg }}</p>

          <div class="flex flex-wrap items-center justify-end gap-2 pt-1">
            <button
              v-if="storageForm.mode === 's3'"
              type="button"
              class="btn-secondary min-h-[36px] px-3.5 text-xs"
              :disabled="testingStorage"
              @click="testStorage"
            >
              {{ testingStorage ? '测试中…' : '测试读写连通性' }}
            </button>
            <button type="submit" class="btn-primary min-h-[36px] px-4 text-xs" :disabled="savingStorage">
              {{ savingStorage ? '保存中…' : '保存存储设置' }}
            </button>
          </div>
        </form>

        <!-- Tab 4: YunoPass 接入 -->
        <form
          v-else
          class="space-y-4 rounded-[14px] bg-canvas/45 p-4"
          @submit.prevent="saveAuth"
        >
          <div>
            <h3 class="text-[13px] font-semibold text-ink">YunoPass 统一登录接入</h3>
            <p class="mt-0.5 text-[11px] text-faint">填好地址、Client ID 和密钥后，后台就能直接编辑 YunoPass 用户。密钥留空不会清掉原密钥。</p>
          </div>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">YunoPass 服务地址</span>
              <input v-model="authForm.baseUrl" type="text" class="field-input py-2 font-mono text-xs" placeholder="填写 YunoPass 地址" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">所属用户池 ID</span>
              <input v-model="authForm.poolId" type="text" class="field-input py-2 font-mono text-xs" placeholder="例如 YMTV" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">Client ID</span>
              <input v-model="authForm.clientId" type="text" class="field-input py-2 font-mono text-xs" />
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] font-medium text-faint">
                Client Secret
                <span v-if="config?.auth.clientSecretSet" class="ml-1 text-emerald-500">已填</span>
                <span v-else class="ml-1 text-amber-500">未填</span>
              </span>
              <div class="flex gap-1.5">
                <input
                  v-model="authForm.clientSecret"
                  :type="showAuthSecret ? 'text' : 'password'"
                  class="field-input flex-1 py-2 font-mono text-xs"
                  placeholder="留空保持原密钥"
                  autocomplete="off"
                />
                <button
                  type="button"
                  class="btn-secondary min-h-[38px] shrink-0 px-3 text-[11px]"
                  @click="showAuthSecret = !showAuthSecret"
                >
                  {{ showAuthSecret ? '隐藏' : '显示' }}
                </button>
              </div>
            </label>
            <label class="block sm:col-span-2">
              <span class="mb-1 block text-[11px] font-medium text-faint">Turnstile Site Key（可选，没开人机验证不用填）</span>
              <input v-model="authForm.turnstileSiteKey" type="text" class="field-input py-2 font-mono text-xs" />
            </label>
          </div>
          <div class="flex justify-end pt-1">
            <button type="submit" class="btn-primary min-h-[36px] px-4 text-xs" :disabled="savingAuth">
              {{ savingAuth ? '保存中…' : '保存接入设置' }}
            </button>
          </div>
        </form>
      </div>
    </template>
  </section>
</template>
