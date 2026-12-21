<script setup lang="ts">
import { usePageMeta } from '../../composables/usePageMeta'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSystemPanel from '../../components/admin/AdminSystemPanel.vue'

usePageMeta(
  '后端设置',
  '管理育明电视台 YMTV 后台运行状态、站点信息、跨域域名、S3 存储与 YunoPass 登录接入。'
)
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="BACKEND SETTINGS"
      title="后端设置"
      description="查看服务运行状态，配置站点基本信息、跨域域名、S3/R2 存储以及 YunoPass 统一登录接入。"
    />

    <AdminSystemPanel default-expanded standalone />
  </div>
</template>
