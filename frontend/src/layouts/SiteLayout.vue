<script setup lang="ts">
import SiteHeader from '../components/SiteHeader.vue'
import SiteFooter from '../components/SiteFooter.vue'
import { applyRouteScroll } from '../lib/routeScroll'

function handleBeforeEnter() {
  applyRouteScroll({ stage: 'before' })
}

function handleAfterEnter() {
  applyRouteScroll({ stage: 'after' })
}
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
        <Transition
          name="apple-page"
          mode="out-in"
          @before-enter="handleBeforeEnter"
          @after-enter="handleAfterEnter"
        >
          <KeepAlive :include="['SharePage']" :max="4">
            <component :is="Component" />
          </KeepAlive>
        </Transition>
      </RouterView>
    </main>
    <SiteFooter />
  </div>
</template>
