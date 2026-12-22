<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useToast } from '../composables/useToast'
import { useAppStore } from '../stores/app'
import { COHORTS, MEMBER_POSITIONS } from '../lib/constants'
import { sendEmailCode, validateEmail, validatePassword, validateUsername } from '../lib/yunopass'
import AppLogo from '../components/AppLogo.vue'
import WheelColumn from '../components/WheelColumn.vue'
import TurnstileWidget from '../components/TurnstileWidget.vue'

usePageMeta(
  '注册',
  '注册育明电视台 YMTV 账号：先填写基础信息注册为游客，也可同时填写台员申请表。'
)

const store = useAppStore()
const toast = useToast()
const route = useRoute()
const router = useRouter()
const redirectTo = computed(() => {
  const value = route.query.redirect
  return typeof value === 'string' && value.startsWith('/') && !value.startsWith('//') && !value.startsWith('/\\') ? value : '/share'
})
const defaultCohort = new Date().getFullYear() + 3

// 基础信息（所有账号必填，默认注册为游客）
const username = ref('')
const nickname = ref('')
const email = ref('')
const emailCode = ref('')
const turnstileToken = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const password = ref('')
const confirmPassword = ref('')

// 台员附加申请表（选填）
const applyForStaff = ref(false)
const name = ref('')
const studentId = ref('')
const draftCohort = ref(defaultCohort)
const cohort = ref(0)
const position = ref(MEMBER_POSITIONS[0])
const inviteCode = ref('')

const error = ref('')
const info = ref('')
const sendingCode = ref(false)
const countdown = ref(0)
const submitting = ref(false)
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

function onStudentIdInput(event: Event) {
  studentId.value = (event.target as HTMLInputElement).value.replace(/\D/g, '').slice(0, 7)
  clearError()
}

function clearError() {
  if (error.value) error.value = ''
}

function confirmCohort() {
  cohort.value = Number(draftCohort.value)
  error.value = ''
}

function updateDraft(value: number | string) {
  if (cohort.value) return
  draftCohort.value = Number(value)
}

async function handleSendCode() {
  error.value = ''
  info.value = ''
  const emailCheck = validateEmail(email.value)
  if (!emailCheck.ok || !emailCheck.value) {
    error.value = emailCheck.error || '请先填一个有效的邮箱地址。'
    return
  }
  if (turnstileRequired.value && !turnstileToken.value) {
    error.value = '请先完成下面的人机验证。'
    return
  }
  sendingCode.value = true
  try {
    await sendEmailCode(
      store.yunopassConfig,
      emailCheck.value,
      turnstileToken.value || undefined
    )
    info.value = '验证码发过去了，记得顺便看看垃圾箱。'
    startCountdown()
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '验证码没发出去，稍后再试一次。'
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

  const usernameCheck = validateUsername(username.value)
  if (!usernameCheck.ok || !usernameCheck.value) {
    error.value = usernameCheck.error || '用户名请填 3 至 32 个字符（支持小写字母、数字、_ 或 -）。'
    return
  }
  const cleanUsername = usernameCheck.value
  const cleanNickname = nickname.value.trim()
  if (!cleanNickname || cleanNickname.length > 20) {
    error.value = '昵称长度请在 1 至 20 个字以内。'
    return
  }
  const emailCheck = validateEmail(email.value)
  if (!emailCheck.ok || !emailCheck.value) {
    error.value = emailCheck.error || '请填有效的邮箱地址。'
    return
  }
  if (!/^\d{4,8}$/.test(emailCode.value.trim())) {
    error.value = '请填邮箱收到的验证码。'
    return
  }
  const pwdCheck = validatePassword(password.value)
  if (!pwdCheck.ok) {
    error.value = pwdCheck.error || '密码至少 6 个字符，且不超过 72 UTF-8 字节。'
    return
  }
  if (password.value !== confirmPassword.value) {
    error.value = '两次输入的密码不一样。'
    return
  }

  if (applyForStaff.value) {
    if (!name.value.trim() || name.value.trim().length > 20) {
      error.value = '申请台员请填写真实姓名（1 至 20 字）。'
      return
    }
    if (!/^\d{7}$/.test(studentId.value.trim())) {
      error.value = '申请台员请填写 7 位数字学籍号。'
      return
    }
    if (!cohort.value) {
      error.value = '请在滚轮里选好届数，并点一下“确定届数”。'
      return
    }
  }

  submitting.value = true
  try {
    const result = await store.registerWithYunoPass({
      email: email.value.trim(),
      code: emailCode.value.trim(),
      password: password.value,
      username: cleanUsername,
      nickname: cleanNickname,
      applyForStaff: applyForStaff.value,
      ...(applyForStaff.value
        ? {
            name: name.value.trim(),
            studentId: studentId.value.trim(),
            cohort: cohort.value,
            position: position.value,
            inviteCode: inviteCode.value.trim() || undefined
          }
        : {})
    })
    if (result.staffPending) {
      toast.info('已注册为游客，台员申请已提交，审核通过后自动升级。')
    } else if (applyForStaff.value && inviteCode.value.trim()) {
      toast.success('邀请码验证通过，欢迎加入育明电视台！')
    } else {
      toast.success('注册成功，你现在可以浏览公开帖子并参与评论点赞。')
    }
    await router.replace(redirectTo.value)
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '注册失败，请稍后再试。'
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
  <div>
    <section class="page-shell pt-6 md:pt-8">
      <RouterLink to="/login" class="inline-flex items-center gap-2 text-xs font-medium text-muted hover:text-pujiang">
        <FontAwesomeIcon icon="arrow-left" class="h-2.5 w-2.5" />
        返回登录
      </RouterLink>

      <div class="mt-5 grid items-start gap-6 lg:grid-cols-[280px_minmax(0,1fr)]">
        <aside class="rounded-card border border-line bg-surface p-6 shadow-soft lg:sticky lg:top-[72px]">
          <div class="flex items-center gap-3">
            <AppLogo :size="36" />
            <div>
              <p class="text-[14px] font-semibold text-ink">育明电视台 YMTV</p>
              <p class="text-[12px] text-faint">大连育明高级中学</p>
            </div>
          </div>
          <h2 class="mt-5 text-[18px] font-semibold leading-snug text-ink">先注册游客，台员可选</h2>
          <p class="mt-2 text-[13px] leading-6 text-muted">
            填完基础信息就能注册成游客账号，可以浏览公开帖子、点赞、收藏和评论。如果你是电视台成员，打开下面的“申请成为台员”表就行。
          </p>
          <ul class="mt-5 space-y-2.5 border-t border-line pt-4 text-[12px] text-muted">
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="user" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>用户名可以自己定，对外默认显示你的昵称</span>
            </li>
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="comment" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>游客能评论和点赞，但不能发新帖</span>
            </li>
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="id-card" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>台员可填邀请码秒过，没邀请码会进管理员审核</span>
            </li>
          </ul>
        </aside>

        <form class="rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-8 md:p-9" @submit.prevent="handleSubmit">
          <div class="flex items-start justify-between gap-4 border-b border-line/80 pb-6">
            <div>
              <p class="section-eyebrow">YUNOPASS IDENTITY</p>
              <h1 class="mt-2 text-[28px] font-semibold tracking-[-0.03em] text-ink">创建账号</h1>
              <p class="mt-2 text-sm text-muted">基础信息存在 YunoPass；学籍号与台员资料仅由 YMTV 独立管理。</p>
            </div>
            <span class="hidden rounded-full bg-mist px-3 py-1.5 text-[10px] font-medium text-pujiang sm:inline-flex">
              {{ applyForStaff ? '台员申请' : '游客账号' }}
            </span>
          </div>

          <div class="mt-6 space-y-4">
            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">唯一用户名</span>
                <input
                  v-model="username"
                  type="text"
                  maxlength="32"
                  autocomplete="username"
                  placeholder="自定义，如 xiaoming_26"
                  class="field-input font-mono"
                  @input="clearError"
                />
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">昵称（对外展示）</span>
                <input
                  v-model="nickname"
                  type="text"
                  maxlength="20"
                  placeholder="对外显示的名字"
                  class="field-input"
                  @input="clearError"
                />
              </label>
            </div>

            <label class="block">
              <span class="mb-2 block text-xs font-medium text-ink">邮箱</span>
              <input v-model="email" type="email" autocomplete="email" placeholder="name@example.com" class="field-input" @input="clearError" />
            </label>

            <div v-if="turnstileRequired">
              <span class="mb-2 block text-xs font-medium text-ink">人机验证</span>
              <TurnstileWidget
                ref="turnstileRef"
                :site-key="store.yunopassConfig.turnstileSiteKey"
                @update:token="turnstileToken = $event"
              />
            </div>

            <label class="block">
              <span class="mb-2 block text-xs font-medium text-ink">邮箱验证码</span>
              <div class="flex gap-2">
                <input
                  v-model="emailCode"
                  type="text"
                  inputmode="numeric"
                  maxlength="8"
                  placeholder="请输入 6 位验证码"
                  class="field-input flex-1 tracking-[0.18em]"
                  @input="clearError"
                />
                <button
                  type="button"
                  class="btn-secondary shrink-0 px-4 disabled:opacity-60"
                  :disabled="sendingCode || countdown > 0"
                  @click="handleSendCode"
                >
                  {{ countdown > 0 ? `${countdown}s 后重发` : sendingCode ? '发送中…' : '获取验证码' }}
                </button>
              </div>
            </label>

            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="password" type="password" placeholder="至少 6 位（上限 72 UTF-8 字节）" autocomplete="new-password" minlength="6" aria-label="密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">确认密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="confirmPassword" type="password" placeholder="再输入一次密码" autocomplete="new-password" minlength="6" aria-label="确认密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
            </div>
          </div>

          <!-- 可选：申请成为台员 -->
          <div class="mt-7 border-t border-line/80 pt-6">
            <label class="flex cursor-pointer items-center justify-between gap-3 rounded-card border border-line bg-canvas/70 px-4 py-3.5">
              <div>
                <span class="block text-sm font-semibold text-ink">同时申请成为育明电视台台员</span>
                <span class="mt-0.5 block text-[11px] text-muted">
                  不打开的话，注册后就是普通游客。打开并填写台内资料后，有邀请码可直接通过，没邀请码会进入审核（审核期间也能以游客身份评论点赞）。
                </span>
              </div>
              <input
                v-model="applyForStaff"
                type="checkbox"
                class="h-4 w-4 shrink-0 rounded border-line accent-pujiang"
              />
            </label>

            <div v-if="applyForStaff" class="mt-5 space-y-4 rounded-card border border-pujiang/20 bg-mist/25 p-4 sm:p-5">
              <div class="grid gap-4 sm:grid-cols-2">
                <label class="block">
                  <span class="mb-2 block text-xs font-medium text-ink">真实姓名（仅台里人可见）</span>
                  <input v-model="name" type="text" maxlength="20" placeholder="请输入真实姓名" class="field-input" @input="clearError" />
                </label>
                <label class="block">
                  <span class="mb-2 block text-xs font-medium text-ink">学籍号（7 位数字）</span>
                  <input :value="studentId" type="text" inputmode="numeric" placeholder="请输入 7 位数字学籍号" class="field-input font-mono tracking-[0.12em]" @input="onStudentIdInput" />
                </label>
              </div>

              <div class="grid gap-4 sm:grid-cols-2">
                <label class="block">
                  <span class="mb-2 block text-xs font-medium text-ink">岗位方向</span>
                  <select v-model="position" aria-label="岗位方向" class="field-input">
                    <option v-for="item in MEMBER_POSITIONS" :key="item" :value="item">{{ item }}</option>
                  </select>
                </label>
                <label class="block">
                  <span class="mb-2 block text-xs font-medium text-ink">入台邀请码（选填）</span>
                  <input v-model="inviteCode" type="text" maxlength="32" placeholder="有邀请码直接过，没有就留空" class="field-input font-mono" @input="clearError" />
                </label>
              </div>

              <div class="pt-2">
                <div class="flex items-center justify-between gap-3">
                  <div>
                    <h3 class="text-xs font-semibold text-ink">选择届数</h3>
                    <p class="mt-0.5 text-[11px] text-muted">滚轮选好后点确定。</p>
                  </div>
                  <span v-if="cohort" class="inline-flex items-center gap-1.5 rounded-full bg-mist px-3 py-1 text-[10px] font-medium text-pujiang">已确定：{{ cohort }} 届</span>
                </div>
                <div class="mt-3 rounded-card border px-4 py-2 transition duration-250" :class="cohort ? 'border-pujiang/20 bg-mist/45' : 'border-line bg-surface'">
                  <div :class="cohort ? 'pointer-events-none opacity-60' : ''">
                    <WheelColumn label="届数" :values="COHORTS" :value="draftCohort" unit="届" @update:value="updateDraft" />
                  </div>
                </div>
                <div class="mt-3 flex flex-wrap items-center gap-3">
                  <button v-if="cohort" type="button" class="btn-secondary" @click="cohort = 0">
                    <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                    重选届数
                  </button>
                  <button v-else type="button" class="btn-primary" @click="confirmCohort">确定届数</button>
                </div>
              </div>
            </div>

            <p v-if="info" class="mt-4 rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">{{ info }}</p>
            <p v-if="error" role="alert" class="mt-4 rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] leading-5 text-[var(--status-danger-text)]">{{ error }}</p>

            <button type="submit" class="btn-primary mt-6 w-full justify-center py-3" :disabled="submitting">
              {{ submitting ? '正在注册…' : applyForStaff ? (inviteCode.trim() ? '验证邀请码并注册台员' : '注册并提交台员审核') : '注册游客账号' }}
              <FontAwesomeIcon icon="arrow-right" class="h-3 w-3" />
            </button>

            <p class="mt-5 text-center text-xs text-muted">
              已经有账号了？
              <RouterLink to="/login" class="ml-1 font-medium text-pujiang underline decoration-pujiang/30 underline-offset-4 hover:decoration-pujiang">直接登录</RouterLink>
            </p>
          </div>
        </form>
      </div>
    </section>
  </div>
</template>
