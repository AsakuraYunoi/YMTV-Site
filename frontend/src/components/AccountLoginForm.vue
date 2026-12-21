<script setup lang="ts">
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAppStore } from '../stores/app'
import { validateLoginIdentifier } from '../lib/yunopass'

const props = withDefaults(
  defineProps<{
    adminOnly?: boolean
    redirectTo?: string
  }>(),
  {
    adminOnly: false,
    redirectTo: '/'
  }
)

const store = useAppStore()
const router = useRouter()
const identifier = ref('')
const password = ref('')
const error = ref('')
const submitting = ref(false)

function onIdentifierInput() {
  if (error.value) error.value = ''
}

function onPasswordInput() {
  if (error.value) error.value = ''
}

async function handleSubmit() {
  error.value = ''
  const idCheck = validateLoginIdentifier(identifier.value)
  if (!idCheck.ok || !idCheck.value) {
    error.value = idCheck.error || '请输入有效的邮箱地址或用户名。'
    return
  }
  const trimmed = idCheck.value
  if (!password.value) {
    error.value = '请输入密码。'
    return
  }
  submitting.value = true
  try {
    if (/^\d{7}$/.test(trimmed)) {
      try {
        await store.login(trimmed, password.value)
      } catch {
        await store.loginWithYunoPass(trimmed, password.value)
      }
    } else {
      await store.loginWithYunoPass(trimmed, password.value)
    }
    if (props.adminOnly && !store.isAdmin) {
      await store.logout()
      error.value = '该账号没有运营管理后台权限。'
      return
    }
    await router.replace(props.redirectTo.startsWith('/') && !props.redirectTo.startsWith('//') && !props.redirectTo.startsWith('/\\') ? props.redirectTo : '/')
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '登录失败，请稍后再试。'
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <form @submit.prevent="handleSubmit">
    <label class="block">
      <span class="mb-2 block text-xs font-medium text-ink">邮箱或用户名</span>
      <div class="relative">
        <FontAwesomeIcon
          icon="id-card"
          class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint"
          aria-hidden="true"
        />
        <input
          v-model="identifier"
          type="text"
          placeholder="请输入邮箱或用户名（也支持学籍号）"
          autocomplete="username"
          aria-label="邮箱或用户名"
          class="field-input pl-9"
          @input="onIdentifierInput"
        />
      </div>
    </label>

    <label class="mt-4 block">
      <span class="mb-2 block text-xs font-medium text-ink">密码</span>
      <div class="relative">
        <FontAwesomeIcon
          icon="lock"
          class="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-faint"
          aria-hidden="true"
        />
        <input
          v-model="password"
          type="password"
          placeholder="请输入账号密码"
          autocomplete="current-password"
          aria-label="密码"
          class="field-input pl-9"
          @input="onPasswordInput"
        />
      </div>
    </label>

    <div
      v-if="error"
      role="alert"
      class="mt-4 rounded-button border border-danger/25 bg-blush/70 px-3.5 py-2.5 text-[11px] leading-5 text-[var(--status-danger-text)]"
    >
      <p>{{ error }}</p>
      <RouterLink
        v-if="!adminOnly"
        to="/register"
        class="mt-1 inline-flex items-center gap-1 font-medium underline decoration-[#8A3A35]/40 underline-offset-2 hover:decoration-[#8A3A35]"
      >
        还没有账号？前往注册
        <FontAwesomeIcon icon="arrow-right" class="h-2 w-2" aria-hidden="true" />
      </RouterLink>
    </div>

    <button
      type="submit"
      class="btn-primary mt-6 w-full justify-center py-3 text-[15px] disabled:cursor-not-allowed disabled:opacity-60"
      :disabled="submitting"
    >
      {{ submitting ? '正在登录…' : adminOnly ? '进入管理后台' : '登录' }}
    </button>

    <p v-if="!adminOnly" class="mt-6 text-center text-[13px] text-faint">
      还没有账号？
      <RouterLink to="/register" class="apple-link ml-1">
        立即注册
        <FontAwesomeIcon icon="chevron-right" class="h-2 w-2" aria-hidden="true" />
      </RouterLink>
    </p>
  </form>
</template>
