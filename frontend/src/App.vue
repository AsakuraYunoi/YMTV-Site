<script setup lang="ts">
import { watch } from 'vue'
import { AnimateUIProvider } from '@animate-ui/vue/provider'
import { useAppStore } from './stores/app'
import { hydrateUserPreferences } from './composables/useUserPreferences'
import { syncThemeFromUserPreferences } from './composables/useTheme'
import AppToast from './components/AppToast.vue'
import ImageLightbox from './components/ImageLightbox.vue'
import EmailBindModal from './components/EmailBindModal.vue'

const store = useAppStore()

let lastSyncedYunoPassId = ''
watch(
  () => [store.currentUser?.yunopassId || '', store.csrfToken || ''] as const,
  ([ypId, csrf]) => {
    if (!ypId || !csrf || ypId === lastSyncedYunoPassId) return
    lastSyncedYunoPassId = ypId
    void store.syncYunoPassProfile().catch(() => {
      if (lastSyncedYunoPassId === ypId) lastSyncedYunoPassId = ''
    })
  },
  { immediate: true }
)

watch(
  () => [store.currentUserId, store.csrfToken] as const,
  async ([memberId, csrf]) => {
    await hydrateUserPreferences(memberId ?? null, csrf ?? null)
    if (memberId) {
      syncThemeFromUserPreferences()
    }
  },
  { immediate: true }
)

async function retry() {
  try {
    await store.bootstrap()
  } catch {
    // The store keeps the error message for display.
  }
}
</script>

<template>
  <AnimateUIProvider :tempo="1" check-animation="pop" reduced-motion="user">
    <div v-if="store.error" class="flex min-h-screen items-center justify-center bg-canvas px-5">
      <div class="w-full max-w-md rounded-card border border-line bg-surface p-8 text-center shadow-card">
        <img src="/api/site-resource/assets/ymtv-logo.png" alt="育明电视台 YMTV 台标" class="mx-auto h-12 w-12 rounded-button" />
        <h1 class="mt-4 text-base font-semibold text-ink">无法连接站点数据</h1>
        <p class="mt-2 text-[13px] leading-6 text-muted">{{ store.error }}</p>
        <button type="button" class="btn-primary mt-5" @click="retry">重新加载</button>
      </div>
    </div>
    <RouterView v-else />
    <EmailBindModal />
    <AppToast />
    <ImageLightbox />
  </AnimateUIProvider>
</template>
