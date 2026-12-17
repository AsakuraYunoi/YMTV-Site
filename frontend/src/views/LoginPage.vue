<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import AppLogo from '../components/AppLogo.vue'
import AccountLoginForm from '../components/AccountLoginForm.vue'

usePageMeta(
  '登录',
  '使用 7 位学籍号和密码登录育明电视台 YMTV。'
)

const store = useAppStore()
const route = useRoute()
const redirectTo = computed(() => {
  const value = route.query.redirect
  return typeof value === 'string' && value.startsWith('/') ? value : '/'
})
</script>

<template>
  <div class="min-h-[72vh] bg-surface py-14 sm:py-20">
    <div class="page-shell">
      <div class="mx-auto max-w-[400px]">
        <div class="text-center">
          <AppLogo :size="44" :framed="false" class="mx-auto" />
          <h1 class="mt-5 text-[28px] font-semibold tracking-[-0.025em] text-ink">登录 YMTV 账号</h1>
          <p class="mt-2 text-[14px] text-faint">使用 7 位学籍号与密码继续</p>
        </div>

        <div v-if="store.currentUser" class="mt-6 flex items-center justify-between gap-3 rounded-[14px] bg-canvas px-4 py-3 text-[13px]">
          <span class="text-muted">已登录：<strong class="text-ink">{{ store.currentUser.name }}</strong></span>
          <RouterLink to="/profile" class="apple-link">个人主页</RouterLink>
        </div>

        <div class="mt-8">
          <AccountLoginForm :redirect-to="redirectTo" />
        </div>

        <p class="mt-6 text-center text-[12px] leading-5 text-faint">
          忘记密码请联系超级管理员重置。
        </p>
      </div>
    </div>
  </div>
</template>
