<script setup lang="ts">
import { usePageMeta } from '../composables/usePageMeta'
import AppLogo from '../components/AppLogo.vue'
import AccountLoginForm from '../components/AccountLoginForm.vue'

usePageMeta(
  '运营管理后台登录',
  '登录育明电视台 YMTV 运营管理后台。'
)
</script>

<template>
  <div class="flex min-h-screen flex-col items-center justify-center bg-canvas px-4 py-12">
    <div class="w-full max-w-[400px] rounded-[22px] bg-surface p-8 shadow-card sm:p-9">
      <div class="text-center">
        <AppLogo :size="44" :framed="false" class="mx-auto" />
        <h1 class="mt-4 text-[24px] font-semibold tracking-[-0.025em] text-ink">运营管理后台</h1>
        <p class="mt-1.5 text-[13px] text-faint">请使用超级管理员学籍号登录</p>
      </div>

      <div class="mt-7">
        <AccountLoginForm admin-only redirect-to="/admin" />
      </div>

      <div class="mt-5 text-center">
        <RouterLink to="/" class="apple-link text-[13px]">返回前台首页</RouterLink>
      </div>
    </div>
  </div>
</template>
