<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useAppStore } from '../stores/app'
import { changeEmail, sendChangeEmailCode } from '../lib/yunopass'
import TurnstileWidget from './TurnstileWidget.vue'

const store = useAppStore()
const email = ref('')
const code = ref('')
const turnstileToken = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const sendingCode = ref(false)
const submitting = ref(false)
const countdown = ref(0)
const error = ref('')
const info = ref('')
const fallbackPassword = ref('')
let timer: number | null = null

const isVisible = computed(() => store.needsEmailBind)
const hasYunoPassToken = computed(() => Boolean(store.yunopassToken))
const turnstileRequired = computed(
  () => store.yunopassTurnstileEnabled && Boolean(store.yunopassConfig.turnstileSiteKey)
)

function clearTimer() {
  if (timer !== null) {
    window.clearInterval(timer)
    timer = null
  }
}

function startCountdown(seconds?: number) {
  clearTimer()
  countdown.value = seconds ?? store.yunopassCooldownSeconds
  timer = window.setInterval(() => {
    countdown.value -= 1
    if (countdown.value <= 0) {
      countdown.value = 0
      clearTimer()
    }
  }, 1000)
}

async function handleUnlockYunoPassSession() {
  error.value = ''
  if (!fallbackPassword.value) {
    error.value = '请输入登录密码以验证身份。'
    return
  }
  const identifier = store.currentUser?.studentId || ''
  if (!identifier) {
    error.value = '无法读取当前账号学籍号，请退出后重新登录。'
    return
  }
  submitting.value = true
  try {
    await store.loginWithYunoPass(identifier, fallbackPassword.value)
    fallbackPassword.value = ''
  } catch (err) {
    error.value = err instanceof Error ? err.message : '验证失败，请退出后重新登录。'
  } finally {
    submitting.value = false
  }
}

async function handleSendCode() {
  error.value = ''
  info.value = ''
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.value.trim())) {
    error.value = '请输入有效的真实邮箱地址。'
    return
  }
  if (turnstileRequired.value && !turnstileToken.value) {
    error.value = '请先完成 Cloudflare 人机验证。'
    return
  }
  sendingCode.value = true
  try {
    await sendChangeEmailCode(
      store.yunopassConfig,
      store.yunopassToken,
      email.value.trim(),
      turnstileToken.value || undefined
    )
    info.value = '验证码已发送，请查收邮箱（含垃圾箱）。'
    startCountdown()
  } catch (err) {
    error.value = err instanceof Error ? err.message : '验证码发送失败，请稍后重试。'
    turnstileRef.value?.reset()
  } finally {
    sendingCode.value = false
  }
}

async function handleBindEmail() {
  error.value = ''
  info.value = ''
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.value.trim())) {
    error.value = '请输入有效的真实邮箱地址。'
    return
  }
  if (!/^\d{4,8}$/.test(code.value.trim())) {
    error.value = '请输入邮箱收到的验证码。'
    return
  }
  submitting.value = true
  try {
    const res = await changeEmail(
      store.yunopassConfig,
      store.yunopassToken,
      email.value.trim(),
      code.value.trim()
    )
    if (res?.token) {
      store.setYunoPassToken(res.token)
    }
    await store.syncYunoPassEmail()
  } catch (err) {
    error.value = err instanceof Error ? err.message : '绑定失败，请核对验证码后重试。'
  } finally {
    submitting.value = false
  }
}

onMounted(() => {
  void store.loadYunoPassRuntimeConfig()
})

onBeforeUnmount(clearTimer)
</script>

<template>
  <Teleport to="body">
    <div
      v-if="isVisible"
      class="fixed inset-0 z-[120] flex items-center justify-center bg-ink/60 px-4 py-6 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="email-bind-title"
    >
      <div class="w-full max-w-md rounded-card border border-line bg-surface p-6 shadow-card sm:p-7">
        <div class="flex items-start gap-3">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-mist text-pujiang">
            <FontAwesomeIcon icon="envelope" class="h-4 w-4" aria-hidden="true" />
          </span>
          <div>
            <h2 id="email-bind-title" class="text-[17px] font-semibold text-ink">
              请绑定真实邮箱
            </h2>
            <p class="mt-1 text-[12px] leading-5 text-muted">
              你的账号已迁移至 YunoPass 统一身份认证。为保障账号安全与找回密码，请完成一次真实邮箱验证后继续使用。
            </p>
          </div>
        </div>

        <form v-if="!hasYunoPassToken" class="mt-5 space-y-4" @submit.prevent="handleUnlockYunoPassSession">
          <p class="rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">
            检测到当前浏览器尚未持有 YunoPass 令牌，请确认密码以继续绑定邮箱。
          </p>
          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">登录密码</span>
            <input
              v-model="fallbackPassword"
              type="password"
              autocomplete="current-password"
              placeholder="请输入当前账号密码"
              class="field-input"
            />
          </label>
          <p
            v-if="error"
            role="alert"
            class="rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] text-[var(--status-danger-text)]"
          >
            {{ error }}
          </p>
          <button
            type="submit"
            class="btn-primary w-full justify-center py-2.5"
            :disabled="submitting"
          >
            {{ submitting ? '正在验证…' : '验证并继续绑定' }}
          </button>
        </form>

        <form v-else class="mt-5 space-y-4" @submit.prevent="handleBindEmail">
          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">真实邮箱</span>
            <input
              v-model="email"
              type="email"
              autocomplete="email"
              placeholder="name@example.com"
              class="field-input"
            />
          </label>

          <div v-if="turnstileRequired">
            <span class="mb-1.5 block text-xs font-medium text-ink">人机验证</span>
            <TurnstileWidget
              ref="turnstileRef"
              :site-key="store.yunopassConfig.turnstileSiteKey"
              @update:token="turnstileToken = $event"
            />
          </div>

          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">邮箱验证码</span>
            <div class="flex gap-2">
              <input
                v-model="code"
                type="text"
                inputmode="numeric"
                maxlength="8"
                placeholder="6 位数字验证码"
                class="field-input flex-1 tracking-[0.18em]"
              />
              <button
                type="button"
                class="btn-secondary shrink-0 px-3.5 disabled:opacity-60"
                :disabled="sendingCode || countdown > 0"
                @click="handleSendCode"
              >
                {{ countdown > 0 ? `${countdown}s 后重发` : sendingCode ? '发送中…' : '获取验证码' }}
              </button>
            </div>
          </label>

          <p
            v-if="info"
            class="rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] text-pujiang"
          >
            {{ info }}
          </p>
          <p
            v-if="error"
            role="alert"
            class="rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] text-[var(--status-danger-text)]"
          >
            {{ error }}
          </p>

          <button
            type="submit"
            class="btn-primary w-full justify-center py-2.5"
            :disabled="submitting"
          >
            {{ submitting ? '正在绑定…' : '确认绑定并进入' }}
          </button>
        </form>

        <div class="mt-4 border-t border-line pt-3 text-center">
          <button
            type="button"
            class="text-[11px] text-faint underline underline-offset-4 hover:text-ink"
            @click="store.logout()"
          >
            退出当前账号
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
