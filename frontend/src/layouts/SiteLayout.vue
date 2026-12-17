<script setup lang="ts">
import { watch } from 'vue'
import { useRoute } from 'vue-router'
import SiteHeader from '../components/SiteHeader.vue'
import SiteFooter from '../components/SiteFooter.vue'

const route = useRoute()

function resetScrollTop() {
  // 跳过 html { scroll-behavior: smooth }，确保切页瞬间回到页面顶部
  const html = document.documentElement
  const prevBehavior = html.style.scrollBehavior
  html.style.scrollBehavior = 'auto'
  html.scrollTop = 0
  document.body.scrollTop = 0
  window.scrollTo(0, 0)
  html.style.scrollBehavior = prevBehavior
}

watch(
  () => route.fullPath,
  () => {
    resetScrollTop()
    window.requestAnimationFrame(resetScrollTop)
  }
)
</script>

<template>
  <div class="bg-page-base flex min-h-screen flex-col">
    <a
      href="#main-content"
      class="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[100] focus:rounded-full focus:bg-surface focus:px-4 focus:py-2 focus:text-sm focus:text-apple-link focus:shadow-lift"
    >
      跳到主要内容
    </a>
    <SiteHeader />
    <main id="main-content" class="flex-1">
      <RouterView v-slot="{ Component }">
        <Transition name="apple-page" mode="out-in" @before-enter="resetScrollTop">
          <component :is="Component" />
        </Transition>
      </RouterView>
    </main>
    <SiteFooter />
  </div>
</template>
