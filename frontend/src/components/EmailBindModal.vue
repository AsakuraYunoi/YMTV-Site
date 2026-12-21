<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useAppStore } from '../stores/app'
import { useToast } from '../composables/useToast'
import {
  changeEmail,
  getUserProfile,
  isPlaceholderEmail,
  sendChangeEmailCode,
  updateUserProfile,
  validateEmail,
  validateLoginIdentifier,
  validateUsername
} from '../lib/yunopass'
import TurnstileWidget from './TurnstileWidget.vue'

const store = useAppStore()
const toast = useToast()

const username = ref('')
const nickname = ref('')
const studentId = ref('')
const email = ref('')
const code = ref('')
const turnstileToken = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const sendingCode = ref(false)
const submitting = ref(false)
const countdown = ref(0)
const error = ref('')
const info = ref('')
const unlockIdentifier = ref('')
const fallbackPassword = ref('')
const emailChangedThisSession = ref(false)
let timer: number | null = null

const isVisible = computed(() => store.needsEmailBind || store.needsProfileReview)
const needsEmail = computed(() => store.needsEmailBind && !emailChangedThisSession.value)
const hasYunoPassToken = computed(() => Boolean(store.yunopassToken))
const turnstileRequired = computed(
  () => needsEmail.value && store.yunopassTurnstileEnabled && Boolean(store.yunopassConfig.turnstileSiteKey)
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

function onStudentIdInput(event: Event) {
  studentId.value = (event.target as HTMLInputElement).value.replace(/\D/g, '').slice(0, 7)
}

function defaultUnlockIdentifier(): string {
  const user = store.currentUser
  if (!user) return ''
  if (user.email && !isPlaceholderEmail(user.email)) return user.email
  if (user.studentId) return user.studentId
  return user.email || ''
}

async function prefillFromCurrent() {
  const user = store.currentUser
  if (!user) return
  if (!unlockIdentifier.value) {
    unlockIdentifier.value = defaultUnlockIdentifier()
  }
  nickname.value = user.nickname || user.name || ''
  if (/^\d{7}$/.test(user.studentId)) {
    studentId.value = user.studentId
  }
  if (store.yunopassToken) {
    try {
      const profile = await getUserProfile(store.yunopassConfig, store.yunopassToken)
      if (profile.username) {
        username.value = profile.username
        unlockIdentifier.value = profile.username
      }
      if (profile.nickname && !nickname.value) nickname.value = profile.nickname
    } catch {
      // 401 is handled by SDK onUnauthorized hook which clears yunopassToken automatically
    }
  }
}

async function handleUnlockYunoPassSession() {
  error.value = ''
  const idCheck = validateLoginIdentifier(unlockIdentifier.value)
  if (!idCheck.ok || !idCheck.value) {
    error.value = idCheck.error || '请输入你的邮箱或用户名。'
    return
  }
  if (!fallbackPassword.value) {
    error.value = '请先输入登录密码验证身份。'
    return
  }
  submitting.value = true
  try {
    await store.loginWithYunoPass(idCheck.value, fallbackPassword.value)
    fallbackPassword.value = ''
    await prefillFromCurrent()
  } catch (err) {
    error.value = err instanceof Error ? err.message : '验证失败，请核对账号密码或退出重新登录。'
  } finally {
    submitting.value = false
  }
}

async function handleSendCode() {
  error.value = ''
  info.value = ''
  const emailCheck = validateEmail(email.value)
  if (!emailCheck.ok || !emailCheck.value) {
    error.value = emailCheck.error || '请填有效的真实邮箱地址。'
    return
  }
  if (turnstileRequired.value && !turnstileToken.value) {
    error.value = '请先完成人机验证。'
    return
  }
  sendingCode.value = true
  try {
    await sendChangeEmailCode(
      store.yunopassConfig,
      store.yunopassToken,
      emailCheck.value,
      turnstileToken.value || undefined
    )
    info.value = '验证码发过去了，记得顺便看看垃圾箱。'
    startCountdown()
  } catch (err) {
    error.value = err instanceof Error ? err.message : '验证码没发出去，稍后再试。'
  } finally {
    sendingCode.value = false
    if (turnstileRequired.value) {
      turnstileRef.value?.reset()
    }
  }
}

async function handleSubmit() {
  error.value = ''
  info.value = ''

  const rawUsername = username.value.trim()
  const cleanNickname = nickname.value.trim()
  const cleanSid = studentId.value.trim()
  let cleanUsername = ''

  if (!cleanNickname || cleanNickname.length > 20) {
    error.value = '请填写 1 至 20 字的昵称。'
    return
  }
  if (rawUsername) {
    const usernameCheck = validateUsername(rawUsername)
    if (!usernameCheck.ok || !usernameCheck.value) {
      error.value = usernameCheck.error || '用户名请填 3 至 32 个字符（支持小写字母、数字、_ 或 -）。'
      return
    }
    cleanUsername = usernameCheck.value
  }
  if (cleanSid && !/^\d{7}$/.test(cleanSid)) {
    error.value = '学籍号要填 7 位数字（不用也可以留空）。'
    return
  }
  if (needsEmail.value) {
    const emailCheck = validateEmail(email.value)
    if (!emailCheck.ok || !emailCheck.value) {
      error.value = emailCheck.error || '请填写有效的真实邮箱地址。'
      return
    }
    if (!/^\d{4,8}$/.test(code.value.trim())) {
      error.value = '请填写邮箱收到的验证码。'
      return
    }
  }

  submitting.value = true
  try {
    if (needsEmail.value) {
      const res = await changeEmail(
        store.yunopassConfig,
        store.yunopassToken,
        email.value.trim(),
        code.value.trim()
      )
      if (res?.token) {
        store.setYunoPassToken(res.token)
      }
      emailChangedThisSession.value = true
    }

    if (store.needsEmailBind) {
      await store.syncYunoPassEmail()
    }

    if (cleanUsername || cleanNickname) {
      await updateUserProfile(store.yunopassConfig, store.yunopassToken, {
        ...(cleanUsername ? { username: cleanUsername } : {}),
        nickname: cleanNickname
      })
    }

    await store.completeOnboarding({
      nickname: cleanNickname,
      ...(cleanSid ? { studentId: cleanSid } : {})
    })
    emailChangedThisSession.value = false
    toast.success('资料已经更新好啦，欢迎回来！')
  } catch (err) {
    const msg = err instanceof Error ? err.message : '保存失败，请检查填写内容后重试。'
    error.value = emailChangedThisSession.value
      ? `新邮箱已在 YunoPass 生效，但同步本地资料失败：${msg}（可直接点保存重试，无需重填验证码）`
      : msg
  } finally {
    submitting.value = false
  }
}

watch(isVisible, (visible) => {
  if (visible) {
    void prefillFromCurrent()
  }
})

onMounted(() => {
  void store.loadYunoPassRuntimeConfig()
  if (isVisible.value) {
    void prefillFromCurrent()
  }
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
      aria-labelledby="onboarding-modal-title"
    >
      <div class="w-full max-w-md rounded-card border border-line bg-surface p-6 shadow-card sm:p-7">
        <div class="flex items-start gap-3">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-mist text-pujiang">
            <FontAwesomeIcon icon="user-edit" class="h-4 w-4" aria-hidden="true" />
          </span>
          <div>
            <h2 id="onboarding-modal-title" class="text-[17px] font-semibold text-ink">
              {{ needsEmail ? '重新完善你的账号资料' : '确认一下你的资料' }}
            </h2>
            <p class="mt-1 text-[12px] leading-5 text-muted">
              我们刚升级了账号规则：用户名可以自己定，对外只展示你的昵称，学籍号由 YMTV 单独保存。顺手核对并改一下就行。
            </p>
          </div>
        </div>

        <form v-if="!hasYunoPassToken" class="mt-5 space-y-4" @submit.prevent="handleUnlockYunoPassSession">
          <p class="rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">
            当前浏览器的 YunoPass 登录令牌已缺失或过期，验证身份后即可继续修改。
          </p>
          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">邮箱或用户名</span>
            <input
              v-model="unlockIdentifier"
              type="text"
              autocomplete="username"
              placeholder="请输入邮箱或用户名"
              class="field-input"
            />
          </label>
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
          <button type="submit" class="btn-primary w-full justify-center py-2.5" :disabled="submitting">
            {{ submitting ? '验证中…' : '验证并继续' }}
          </button>
        </form>

        <form v-else class="mt-5 space-y-3.5" @submit.prevent="handleSubmit">
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block">
              <span class="mb-1.5 block text-xs font-medium text-ink">唯一用户名</span>
              <input
                v-model="username"
                type="text"
                maxlength="32"
                placeholder="可自定义"
                class="field-input font-mono text-xs"
              />
            </label>
            <label class="block">
              <span class="mb-1.5 block text-xs font-medium text-ink">昵称（对外展示）</span>
              <input
                v-model="nickname"
                type="text"
                maxlength="20"
                placeholder="对外显示的名字"
                class="field-input text-xs"
              />
            </label>
          </div>

          <label class="block">
            <span class="mb-1.5 block text-xs font-medium text-ink">学籍号（7 位数字，选填/核对）</span>
            <input
              :value="studentId"
              type="text"
              inputmode="numeric"
              maxlength="7"
              placeholder="由 YMTV 独立保存"
              class="field-input font-mono text-xs tracking-[0.12em]"
              @input="onStudentIdInput"
            />
          </label>

          <template v-if="needsEmail">
            <label class="block">
              <span class="mb-1.5 block text-xs font-medium text-ink">真实邮箱</span>
              <input
                v-model="email"
                type="email"
                autocomplete="email"
                placeholder="name@example.com"
                class="field-input text-xs"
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
                  class="field-input flex-1 text-xs tracking-[0.18em]"
                />
                <button
                  type="button"
                  class="btn-secondary shrink-0 px-3.5 text-xs disabled:opacity-60"
                  :disabled="sendingCode || countdown > 0"
                  @click="handleSendCode"
                >
                  {{ countdown > 0 ? `${countdown}s 后重发` : sendingCode ? '发送中…' : '获取验证码' }}
                </button>
              </div>
            </label>
          </template>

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

          <button type="submit" class="btn-primary w-full justify-center py-2.5" :disabled="submitting">
            {{ submitting ? '正在保存…' : '确认并进入' }}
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
