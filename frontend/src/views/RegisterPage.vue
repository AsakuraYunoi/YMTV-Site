<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { useRouter } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import { COHORTS, MEMBER_POSITIONS } from '../lib/constants'
import { compressImageFile } from '../lib/media'
import AppLogo from '../components/AppLogo.vue'
import WheelColumn from '../components/WheelColumn.vue'

usePageMeta(
  '注册',
  '首次注册育明电视台 YMTV 账号，填写姓名、7 位学籍号与密码，选择届数与岗位。'
)

const store = useAppStore()
const router = useRouter()
const avatarInput = ref<HTMLInputElement | null>(null)
const defaultCohort = new Date().getFullYear() + 3
const name = ref('')
const studentId = ref('')
const password = ref('')
const confirmPassword = ref('')
const inviteCode = ref('')
const pendingSubmitted = ref(false)
const draftCohort = ref(defaultCohort)
const cohort = ref(0)
const position = ref(MEMBER_POSITIONS[0])
const avatarFile = ref<File | null>(null)
const avatarPreview = ref('')
const error = ref('')
const avatarBusy = ref(false)
const submitting = ref(false)

function clearPreview() {
  if (avatarPreview.value) URL.revokeObjectURL(avatarPreview.value)
  avatarPreview.value = ''
}

async function handleAvatar(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  if (!file.type.startsWith('image/')) {
    error.value = '头像请选择图片文件。'
    return
  }
  avatarBusy.value = true
  error.value = ''
  try {
    const compressed = await compressImageFile(file, 480, 0.86)
    clearPreview()
    avatarFile.value = compressed
    avatarPreview.value = URL.createObjectURL(compressed)
  } catch {
    error.value = '头像处理失败，请重新选择。'
  } finally {
    avatarBusy.value = false
    if (avatarInput.value) avatarInput.value.value = ''
  }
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

async function handleSubmit() {
  error.value = ''
  if (!name.value.trim()) {
    error.value = '请填写姓名。'
    return
  }
  if (!/^\d{7}$/.test(studentId.value.trim())) {
    error.value = '请填写 7 位数字学籍号。'
    return
  }
  if (!cohort.value) {
    error.value = '请在滚轮中选择届数，并点击“确定届数”。'
    return
  }
  if (password.value.length < 8) {
    error.value = '密码至少需要 8 位。'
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
    const result = await store.register(
      {
        name: name.value.trim(),
        studentId: studentId.value.trim(),
        password: password.value,
        cohort: cohort.value,
        position: position.value,
        inviteCode: inviteCode.value.trim() || undefined
      },
      avatarFile.value
    )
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

onBeforeUnmount(clearPreview)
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
            完成首次注册后，即可在论坛发帖交流、认领拍摄机位、登记设备与借用台内器材。
          </p>
          <ul class="mt-5 space-y-2.5 border-t border-line pt-4 text-[12px] text-muted">
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="id-card" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>以 7 位数字学籍号作为唯一标识</span>
            </li>
            <li class="flex items-start gap-2.5">
              <FontAwesomeIcon icon="user-plus" class="mt-1 h-3 w-3 shrink-0 text-faint" />
              <span>选择届数与岗位，随时可在个人主页完善</span>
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
            当前站点已开启成员入台审核模式。请联系超级管理员或指导老师在后台审批通过后，使用学籍号与密码登录。
          </p>
          <div class="mt-6 flex justify-center gap-3">
            <RouterLink to="/" class="btn-secondary">返回首页</RouterLink>
            <RouterLink to="/login" class="btn-primary">前往登录页</RouterLink>
          </div>
        </div>

        <form v-else class="rounded-card border border-line/80 bg-surface p-6 shadow-card sm:p-8 md:p-9" @submit.prevent="handleSubmit">
          <div class="flex items-start justify-between gap-4 border-b border-line/80 pb-6">
            <div>
              <p class="section-eyebrow">FIRST TIME HERE</p>
              <h1 class="mt-2 text-[28px] font-semibold tracking-[-0.03em] text-ink">首次注册</h1>
              <p class="mt-2 text-sm text-muted">账号以学籍号作为唯一标识，并使用密码登录，不关联手机号或邮箱。</p>
            </div>
            <span class="hidden rounded-full bg-mist px-3 py-1.5 text-[10px] font-medium text-pujiang sm:inline-flex">新成员</span>
          </div>

          <div class="mt-6 grid gap-7 sm:grid-cols-[120px_minmax(0,1fr)]">
            <div class="flex flex-col items-center gap-3">
              <button
                type="button"
                aria-label="上传头像"
                class="group relative flex h-[116px] w-[116px] items-center justify-center overflow-hidden rounded-full border border-dashed border-pujiang/25 bg-canvas transition duration-250 hover:border-pujiang/50 hover:bg-mist"
                @click="avatarInput?.click()"
              >
                <img v-if="avatarPreview" :src="avatarPreview" alt="头像预览" class="h-full w-full object-cover" />
                <span v-else class="flex flex-col items-center gap-2 text-faint">
                  <FontAwesomeIcon icon="cloud-upload-alt" class="h-5 w-5 text-pujiang/60" />
                  <span class="text-[10px]">{{ avatarBusy ? '处理中…' : '上传头像' }}</span>
                </span>
              </button>
              <input ref="avatarInput" type="file" accept="image/*" class="sr-only" aria-label="选择头像图片" @change="handleAvatar" />
              <span class="text-center text-[10px] leading-4 text-faint">头像选填</span>
            </div>

            <div>
              <label class="block">
                <span class="mb-2 block text-xs font-medium text-ink">姓名</span>
                <input v-model="name" type="text" maxlength="20" placeholder="请输入你的姓名" class="field-input" @input="clearError" />
              </label>
              <label class="mt-4 block">
                <span class="mb-2 block text-xs font-medium text-ink">学籍号</span>
                <div class="relative">
                  <FontAwesomeIcon icon="id-card" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input :value="studentId" type="text" inputmode="numeric" placeholder="请输入 7 位数字学籍号" class="field-input pl-9 tracking-[0.12em]" @input="onStudentIdInput" />
                </div>
              </label>
              <label class="mt-4 block">
                <span class="mb-2 block text-xs font-medium text-ink">岗位</span>
                <select v-model="position" aria-label="岗位" class="field-input">
                  <option v-for="item in MEMBER_POSITIONS" :key="item" :value="item">{{ item }}</option>
                </select>
              </label>
              <label class="mt-4 block">
                <span class="mb-2 block text-xs font-medium text-ink">密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="password" type="password" placeholder="至少 8 位密码" autocomplete="new-password" minlength="8" aria-label="密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
              <label class="mt-4 block">
                <span class="mb-2 block text-xs font-medium text-ink">确认密码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="lock" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="confirmPassword" type="password" placeholder="再次输入密码" autocomplete="new-password" minlength="8" aria-label="确认密码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
              <label v-if="store.registrationSettings.mode === 'invite'" class="mt-4 block">
                <span class="mb-2 block text-xs font-medium text-ink">入台邀请码</span>
                <div class="relative">
                  <FontAwesomeIcon icon="key" class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint" />
                  <input v-model="inviteCode" type="text" maxlength="32" placeholder="请向台长或指导老师获取邀请码" class="field-input pl-9" @input="clearError" />
                </div>
              </label>
              <p v-if="store.registrationSettings.mode === 'approval'" class="mt-4 rounded-button border border-pujiang/15 bg-mist/60 px-3.5 py-2.5 text-[11px] leading-5 text-pujiang">
                当前开启了入台审核：提交注册后需管理员在后台审批通过后方可登录。
              </p>
            </div>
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

            <p v-if="error" role="alert" class="mt-4 rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] leading-5 text-[var(--status-danger-text)]">{{ error }}</p>

            <button type="submit" class="btn-primary mt-6 w-full justify-center py-3" :disabled="submitting || avatarBusy">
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
