<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import { resetPasswordWithEmail, sendEmailCode, validateEmail, validatePassword } from '../lib/yunopass'
import AppLogo from '../components/AppLogo.vue'
import AccountLoginForm from '../components/AccountLoginForm.vue'
import TurnstileWidget from '../components/TurnstileWidget.vue'

usePageMeta(
  '登录',
  '使用邮箱或 7 位学籍号和密码登录育明电视台 YMTV，或通过邮箱验证码找回密码。'
)

const store = useAppStore()
const route = useRoute()
const redirectTo = computed(() => {
  const value = route.query.redirect
  return typeof value === 'string' && value.startsWith('/') && !value.startsWith('//') && !value.startsWith('/\\') ? value : '/'
})

const mode = ref<'login' | 'reset'>('login')
const resetEmail = ref('')
const resetCode = ref('')
const resetNewPassword = ref('')
const resetConfirmPassword = ref('')
const turnstileToken = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const sendingCode = ref(false)
const resetting = ref(false)
const countdown = ref(0)
const resetError = ref('')
const resetInfo = ref('')
let timer: number | null = null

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

function switchToReset() {
  mode.value = 'reset'
  resetError.value = ''
  resetInfo.value = ''
  void store.loadYunoPassRuntimeConfig()
}

function switchToLogin() {
  mode.value = 'login'
  resetError.value = ''
  resetInfo.value = ''
}

async function handleSendResetCode() {
  resetError.value = ''
  resetInfo.value = ''
  const emailCheck = validateEmail(resetEmail.value)
  if (!emailCheck.ok || !emailCheck.value) {
    resetError.value = emailCheck.error || '请输入有效的绑定邮箱地址。'
    return
  }
  if (turnstileRequired.value && !turnstileToken.value) {
    resetError.value = '请先完成 Cloudflare 人机验证。'
    return
  }
  sendingCode.value = true
  try {
    await sendEmailCode(store.yunopassConfig, emailCheck.value, turnstileToken.value || undefined)
    resetInfo.value = '验证码已发送至邮箱，请查收（含垃圾箱）。'
    startCountdown()
  } catch (err) {
    resetError.value = err instanceof Error ? err.message : '验证码发送失败，请稍后重试。'
  } finally {
    sendingCode.value = false
    if (turnstileRequired.value) {
      turnstileRef.value?.reset()
    }
  }
}

async function handleResetSubmit() {
  resetError.value = ''
  resetInfo.value = ''
  const emailCheck = validateEmail(resetEmail.value)
  if (!emailCheck.ok || !emailCheck.value) {
    resetError.value = emailCheck.error || '请输入有效的绑定邮箱地址。'
    return
  }
  if (!/^\d{4,8}$/.test(resetCode.value.trim())) {
    resetError.value = '请输入邮箱收到的验证码。'
    return
  }
  const pwdCheck = validatePassword(resetNewPassword.value)
  if (!pwdCheck.ok) {
    resetError.value = pwdCheck.error || '新密码至少 6 个字符，且不超过 72 UTF-8 字节。'
    return
  }
  if (resetNewPassword.value !== resetConfirmPassword.value) {
    resetError.value = '两次输入的新密码不一致。'
    return
  }
  resetting.value = true
  try {
    await resetPasswordWithEmail(store.yunopassConfig, {
      email: resetEmail.value.trim(),
      code: resetCode.value.trim(),
      newPassword: resetNewPassword.value
    })
    resetInfo.value = '密码已重置成功，请返回使用新密码登录。'
    resetCode.value = ''
    resetNewPassword.value = ''
    resetConfirmPassword.value = ''
  } catch (err) {
    resetError.value = err instanceof Error ? err.message : '重置失败，请核对验证码后重试。'
  } finally {
    resetting.value = false
  }
}

onMounted(() => {
  void store.loadYunoPassRuntimeConfig()
})

onBeforeUnmount(clearTimer)
</script>

<template>
  <div class="min-h-[72vh] bg-surface py-14 sm:py-20">
    <div class="page-shell">
      <div class="mx-auto max-w-[400px]">
        <div class="text-center">
          <AppLogo :size="44" :framed="false" class="mx-auto" />
          <h1 class="mt-5 text-[28px] font-semibold tracking-[-0.025em] text-ink">
            {{ mode === 'login' ? '登录 YMTV 账号' : '找回账号密码' }}
          </h1>
          <p class="mt-2 text-[14px] text-faint">
            {{ mode === 'login' ? '使用邮箱或 7 位学籍号与密码继续' : '通过绑定邮箱验证码直接重置密码' }}
          </p>
        </div>

        <div v-if="store.currentUser" class="mt-6 flex items-center justify-between gap-3 rounded-[14px] bg-canvas px-4 py-3 text-[13px]">
          <span class="text-muted">已登录：<strong class="text-ink">{{ store.currentUser.name }}</strong></span>
          <RouterLink to="/profile" class="apple-link">个人主页</RouterLink>
        </div>

        <div v-if="mode === 'login'" class="mt-8">
          <AccountLoginForm :redirect-to="redirectTo" />
          <p class="mt-5 text-center text-[12px] leading-5 text-faint">
            <button
              type="button"
              class="font-medium text-pujiang underline decoration-pujiang/30 underline-offset-4 hover:decoration-pujiang"
              @click="switchToReset"
            >
              忘记密码？通过邮箱找回
            </button>
          </p>
        </div>

        <form v-else class="mt-8 space-y-4" @submit.prevent="handleResetSubmit">
          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">绑定邮箱</span>
            <input
              v-model="resetEmail"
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
                v-model="resetCode"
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
                @click="handleSendResetCode"
              >
                {{ countdown > 0 ? `${countdown}s 后重发` : sendingCode ? '发送中…' : '获取验证码' }}
              </button>
            </div>
          </label>

          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">新密码</span>
            <input
              v-model="resetNewPassword"
              type="password"
              autocomplete="new-password"
              minlength="6"
              placeholder="至少 6 个字符（≤72 UTF-8 字节）"
              class="field-input"
            />
          </label>

          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">确认新密码</span>
            <input
              v-model="resetConfirmPassword"
              type="password"
              autocomplete="new-password"
              minlength="6"
              placeholder="再次输入新密码"
              class="field-input"
            />
          </label>

          <p
            v-if="resetInfo"
            class="rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang"
          >
            {{ resetInfo }}
          </p>
          <p
            v-if="resetError"
            role="alert"
            class="rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] leading-5 text-[var(--status-danger-text)]"
          >
            {{ resetError }}
          </p>

          <button
            type="submit"
            class="btn-primary w-full justify-center py-3 text-[15px] disabled:cursor-not-allowed disabled:opacity-60"
            :disabled="resetting"
          >
            {{ resetting ? '正在重置…' : '重置密码' }}
          </button>

          <p class="pt-2 text-center text-[12px] text-faint">
            <button
              type="button"
              class="font-medium text-pujiang underline decoration-pujiang/30 underline-offset-4 hover:decoration-pujiang"
              @click="switchToLogin"
            >
              返回登录
            </button>
          </p>
        </form>
      </div>
    </div>
  </div>
</template>
