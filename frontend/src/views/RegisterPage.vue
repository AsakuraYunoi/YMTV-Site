<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import { COHORTS, MEMBER_POSITIONS } from '../lib/constants'
import { sendEmailCode } from '../lib/yunopass'
import AppLogo from '../components/AppLogo.vue'
import WheelColumn from '../components/WheelColumn.vue'
import TurnstileWidget from '../components/TurnstileWidget.vue'

usePageMeta(
  '注册',
  '通过 YunoPass 统一账号注册育明电视台 YMTV 成员账号，验证邮箱并填写 7 位学籍号、届数与岗位。'
)

const store = useAppStore()
const router = useRouter()
const defaultCohort = new Date().getFullYear() + 3
const name = ref('')
const studentId = ref('')
const email = ref('')
const emailCode = ref('')
const turnstileToken = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const password = ref('')
const confirmPassword = ref('')
const inviteCode = ref('')
const pendingSubmitted = ref(false)
const draftCohort = ref(defaultCohort)
const cohort = ref(0)
const position = ref(MEMBER_POSITIONS[0])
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
  if (error.value) error.value = ''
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
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.value.trim())) {
    error.value = '请先填写有效的邮箱地址。'
    return
  }
  if (turnstileRequired.value && !turnstileToken.value) {
    error.value = '请先完成 Cloudflare 人机验证。'
    return
  }
  sendingCode.value = true
  try {
    await sendEmailCode(
      store.yunopassConfig,
      email.value.trim(),
      turnstileToken.value || undefined
    )
    info.value = '验证码已发送，请查收邮箱（含垃圾箱）。'
    startCountdown()
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '验证码发送失败，请稍后重试。'
    turnstileRef.value?.reset()
  } finally {
    sendingCode.value = false
  }
}

async function handleSubmit() {
  error.value = ''
  info.value = ''
  if (!name.value.trim()) {
    error.value = '请填写姓名。'
    return
  }
  if (!/^\d{7}$/.test(studentId.value.trim())) {
    error.value = '请填写 7 位数字学籍号。'
    return
  }
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.value.trim())) {
    error.value = '请填写有效的邮箱地址。'
    return
  }
  if (!/^\d{4,8}$/.test(emailCode.value.trim())) {
    error.value = '请填写邮箱收到的 6 位验证码。'
    return
  }
  if (!cohort.value) {
    error.value = '请在滚轮中选择届数，并点击“确定届数”。'
    return
  }
  if (password.value.length < 8 || password.value.length > 72) {
    error.value = '密码长度需在 8 至 72 位之间。'
    return
  }
  if (password.value !== confirmPassword.value) {
    error.value = '两次输入的密码不一致。'
    return
  }
  if (store.registrationSettings.mode === 'invite' && !inviteCode.value.trim()) {
    error.value = '当前开启了邀请码注册，请填写台内邀请码。'
    return
  }
  submitting.value = true
  try {
    const result = await store.registerWithYunoPass({
      email: email.value.trim(),
      code: emailCode.value.trim(),
      password: password.value,
      name: name.value.trim(),
      studentId: studentId.value.trim(),
      cohort: cohort.value,
      position: position.value,
      inviteCode: inviteCode.value.trim() || undefined
    })
    if (result.pendingApproval) {
      pendingSubmitted.value = true
      return
    }
    await router.replace('/profile')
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
          <h2 class="mt-5 text-[18px] font-semibold leading-snug text-ink">建立你的台员档案</h2>
          <p class="mt-2 text-[13px] leading-6 text-muted">
            通过 YunoPass 统一身份认证完成邮箱验证后，即可在论坛发帖交流、认领拍摄机位、登记设备与借用台内器材。
          </p>
          <ul class="mt-5 space-y-2.5 border-t border-line pt-4 text-[12px] text-muted">
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="envelope" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>使用真实邮箱与验证码完成身份核验</span>
            </li>
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="id-card" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>以 7 位数字学籍号绑定台内成员档案</span>
            </li>
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="camera" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>参与作品分享、活动记录与拷卡协作</span>
            </li>
          </ul>
        </aside>

        <div v-if="pendingSubmitted" class="rounded-card border border-line/80 bg-surface p-8 text-center shadow-card sm:p-10">
          <span class="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-mist text-pujiang">
            <FontAwesomeIcon icon="user-check" class="h-5 w-5" />
          </span>
          <h2 class="mt-5 text-xl font-semibold text-ink">注册申请已提交，等待管理员审核</h2>
          <p class="mx-auto mt-3 max-w-md text-sm leading-7 text-muted">
            当前站点已开启成员入台审核模式。请联系超级管理员或指导老师在后台审批通过后，使用邮箱或学籍号登录。
          </p>
          <div class="mt-6 flex justify-center gap-3">
            <RouterLink to="/" class="btn-secondary">返回首页</RouterLink>
            <RouterLink to="/login" class="btn-primary">前往登录页</RouterLink>
          </div>
        </div>

        <form v-else class="rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-8 md:p-9" @submit.prevent="handleSubmit">
          <div class="flex items-start justify-between gap-4 border-b border-line/80 pb-6">
            <div>
              <p class="section-eyebrow">YUNOPASS IDENTITY</p>
              <h1 class="mt-2 text-[28px] font-semibold tracking-[-0.03em] text-ink">首次注册</h1>
              <p class="mt-2 text-sm text-muted">邮箱与密码由 YunoPass 安全托管，学籍号、届数与岗位仅保留在育明电视台站内。</p>
            </div>
            <span class="hidden rounded-full bg-mist px-3 py-1.5 text-[10px] font-medium text-pujiang sm:inline-flex">新成员</span>
          </div>

          <div class="mt-6 space-y-4">
            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">姓名</span>
                <input v-model="name" type="text" maxlength="20" placeholder="请输入你的姓名" class="field-input" @input="clearError" />
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">学籍号</span>
                <div class="relative">
                  <FontAwesomeIcon icon="id-card" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input :value="studentId" type="text" inputmode="numeric" placeholder="请输入 7 位数字学籍号" class="field-input pl-9 tracking-[0.12em]" @input="onStudentIdInput" />
                </div>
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

            <label class="block">
              <span class="mb-2 block text-xs font-medium text-ink">岗位</span>
              <select v-model="position" aria-label="岗位" class="field-input">
                <option v-for="item in MEMBER_POSITIONS" :key="item" :value="item">{{ item }}</option>
              </select>
            </label>

            <div class="grid gap-4 sm:grid-cols-2">
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="password" type="password" placeholder="8 至 72 位密码" autocomplete="new-password" minlength="8" maxlength="72" aria-label="密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">确认密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="confirmPassword" type="password" placeholder="再次输入密码" autocomplete="new-password" minlength="8" maxlength="72" aria-label="确认密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
            </div>

            <label v-if="store.registrationSettings.mode === 'invite'" class="block">
              <span class="mb-2 block text-xs font-medium text-ink">入台邀请码</span>
              <div class="relative">
                <FontAwesomeIcon icon="key" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                <input v-model="inviteCode" type="text" maxlength="32" placeholder="请向台长或指导老师获取邀请码" class="field-input pl-9" @input="clearError" />
              </div>
            </label>
            <p v-if="store.registrationSettings.mode === 'approval'" class="rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">
              当前开启了入台审核：提交注册后需管理员在后台审批通过后方可登录。
            </p>
          </div>

          <div class="mt-7 border-t border-line/80 pt-6">
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-sm font-semibold text-ink">选择届数</h2>
                <p class="mt-1 text-[11px] text-muted">滚动选择后点击确定，届数将被固定。</p>
              </div>
              <span v-if="cohort" class="inline-flex items-center gap-1.5 rounded-full bg-mist px-3 py-1.5 text-[10px] font-medium text-pujiang">已确定：{{ cohort }} 届</span>
            </div>
            <div class="mt-4 rounded-card border px-4 py-3 transition duration-250" :class="cohort ? 'border-pujiang/20 bg-mist/45' : 'border-line bg-canvas/60'">
              <div :class="cohort ? 'pointer-events-none opacity-60' : ''">
                <WheelColumn label="届数" :values="COHORTS" :value="draftCohort" unit="届" @update:value="updateDraft" />
              </div>
            </div>
            <div class="mt-3 flex flex-wrap items-center gap-3">
              <button v-if="cohort" type="button" class="btn-secondary" @click="cohort = 0">
                <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                重新选择届数
              </button>
              <button v-else type="button" class="btn-primary" @click="confirmCohort">确定届数</button>
              <span class="text-[10px] text-faint">{{ cohort ? '届数已固定，避免误触修改。' : '未确定届数前无法完成注册。' }}</span>
            </div>

            <p v-if="info" class="mt-4 rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">{{ info }}</p>
            <p v-if="error" role="alert" class="mt-4 rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] leading-5 text-[var(--status-danger-text)]">{{ error }}</p>

            <button type="submit" class="btn-primary mt-6 w-full justify-center py-3" :disabled="submitting">
              {{ submitting ? '正在完成注册…' : '完成注册' }}
              <FontAwesomeIcon icon="arrow-right" class="h-3 w-3" />
            </button>

            <p class="mt-5 text-center text-xs text-muted">
              已经有账号？
              <RouterLink to="/login" class="ml-1 font-medium text-pujiang underline decoration-pujiang/30 underline-offset-4 hover:decoration-pujiang">直接登录</RouterLink>
            </p>
          </div>
        </form>
      </div>
    </section>
  </div>
</template>
