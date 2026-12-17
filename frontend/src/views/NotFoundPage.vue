<script setup lang="ts">
import { usePageMeta } from '../composables/usePageMeta'
import EmptyState from '../components/EmptyState.vue'

usePageMeta(
  '页面未找到',
  '没有找到你要访问的育明电视台 YMTV 页面，可以返回首页继续浏览。'
)
</script>

<template>
  <section class="page-shell py-16 md:py-20">
    <div class="mx-auto max-w-2xl">
      <div class="mb-6 text-center">
        <p class="text-[84px] font-semibold leading-none tracking-[-0.06em] text-pujiang/10">404</p>
      </div>
      <EmptyState
        icon="compass"
        title="没有找到这个页面"
        description="链接可能已经失效，或者页面地址有误。可以返回首页，继续浏览电视台的作品与活动。"
        action-label="返回首页"
        action-to="/"
        secondary-label="浏览交流分享"
        secondary-to="/share"
      />
      <p class="mt-5 text-center text-xs text-faint">
        如从站内链接进入此页，可联系
        <RouterLink to="/about" class="ml-1 text-pujiang underline decoration-pujiang/30 underline-offset-4">站点维护成员</RouterLink>
        进行反馈。
      </p>
    </div>
  </section>
</template>
