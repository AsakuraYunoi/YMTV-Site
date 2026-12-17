<script setup lang="ts">
import { useAppStore } from '../stores/app'

const store = useAppStore()
const year = new Date().getFullYear()
</script>

<template>
  <footer class="border-t border-line/60 bg-canvas pb-[calc(1.5rem+env(safe-area-inset-bottom))] text-[12px] text-faint">
    <div class="page-shell py-8">
      <p class="border-b border-line/80 pb-6 leading-6">
        育明电视台 YMTV 是大连育明高级中学的校园影像与媒体实践平台。所有拍摄活动、储存卡归档、公用器材借还及论坛讨论均在站内集中维护。
      </p>

      <div class="grid grid-cols-2 gap-8 py-6 sm:grid-cols-4">
        <div>
          <h2 class="font-semibold text-ink">探索站点</h2>
          <ul class="mt-3 space-y-2">
            <li><RouterLink to="/" class="hover:text-ink hover:underline">首页</RouterLink></li>
            <li><RouterLink to="/share" class="hover:text-ink hover:underline">交流论坛</RouterLink></li>
            <li><RouterLink to="/activities" class="hover:text-ink hover:underline">活动进程</RouterLink></li>
            <li><RouterLink to="/gear" class="hover:text-ink hover:underline">器材借用</RouterLink></li>
          </ul>
        </div>
        <div>
          <h2 class="font-semibold text-ink">论坛板块</h2>
          <ul class="mt-3 space-y-2">
            <li><RouterLink to="/share?board=成片展映" class="hover:text-ink hover:underline">成片展映</RouterLink></li>
            <li><RouterLink to="/share?board=活动筹备" class="hover:text-ink hover:underline">活动筹备</RouterLink></li>
            <li><RouterLink to="/share?board=技术交流" class="hover:text-ink hover:underline">技术交流</RouterLink></li>
            <li><RouterLink to="/share?board=器材讨论" class="hover:text-ink hover:underline">器材讨论</RouterLink></li>
          </ul>
        </div>
        <div>
          <h2 class="font-semibold text-ink">成员服务</h2>
          <ul class="mt-3 space-y-2">
            <li><RouterLink to="/share/new" class="hover:text-ink hover:underline">发布图文 / 视频</RouterLink></li>
            <li><RouterLink to="/share/new?mode=text" class="hover:text-ink hover:underline">发纯文字帖</RouterLink></li>
            <li><RouterLink to="/profile" class="hover:text-ink hover:underline">个人主页</RouterLink></li>
            <li><RouterLink to="/notifications" class="hover:text-ink hover:underline">消息通知</RouterLink></li>
          </ul>
        </div>
        <div>
          <h2 class="font-semibold text-ink">关于与运营</h2>
          <ul class="mt-3 space-y-2">
            <li><RouterLink to="/about" class="hover:text-ink hover:underline">认识 YMTV</RouterLink></li>
            <li><RouterLink :to="store.isAdmin ? '/admin' : '/admin/login'" class="hover:text-ink hover:underline">运营管理后台</RouterLink></li>
            <li><RouterLink to="/register" class="hover:text-ink hover:underline">新台员注册</RouterLink></li>
          </ul>
        </div>
      </div>

      <div class="flex flex-col justify-between gap-2 border-t border-line/80 pt-6 sm:flex-row sm:items-center">
        <p>Copyright © {{ year }} 育明电视台 YMTV · 大连育明高级中学。保留所有权利。</p>
        <p>大连 · 育明</p>
      </div>
    </div>
  </footer>
</template>
