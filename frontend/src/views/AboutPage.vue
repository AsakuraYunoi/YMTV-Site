<script setup lang="ts">
import { computed } from 'vue'
import { usePageMeta } from '../composables/usePageMeta'
import { useAppStore } from '../stores/app'
import { isRegisteredAccount } from '../lib/constants'
import AppLogo from '../components/AppLogo.vue'
import FlipNumber from '../components/FlipNumber.vue'

usePageMeta(
  '关于 YMTV',
  '认识育明电视台 YMTV：大连育明高级中学学生成员与指导老师共同运营的校园媒体实践平台。'
)

const articles = [
  {
    title: '我们是谁',
    body: '育明电视台（YMTV）是大连育明高级中学的校园媒体实践平台，由学生成员与指导老师共同运营，用镜头记录校园里的日常与重要时刻。'
  },
  {
    title: '我们在做什么',
    body: '从开学典礼、运动会、合唱比赛到课本剧大赛，我们承担活动纪实、短片制作与幕后记录，按摄影摄像、剪辑师、文案写手、航拍飞手、平面设计分工协作。'
  },
  {
    title: '我们相信',
    body: '好作品来自默契的协作。比起独自完成，我们更珍惜在一次次活动现场里认真准备、彼此配合、共同把校园记忆留存下来的过程。'
  }
]

const roles = [
  { name: '摄影摄像', description: '校园活动纪实、短片拍摄与现场转播' },
  { name: '航拍飞手', description: '无人机与穿越机校园航拍、航线规划' },
  { name: '剪辑师', description: '镜头节奏剪辑、调色、字幕与成片输出' },
  { name: '文案写手', description: '视频脚本文案、采访提纲与文字记录' },
  { name: '平面设计', description: '海报视觉、封面排版与节目包装设计' }
]

const store = useAppStore()
const registeredCount = computed(
  () => store.members.filter((member) => isRegisteredAccount(member)).length
)
const equipmentCount = computed(() =>
  store.equipmentBrands.reduce(
    (total, brand) =>
      total + brand.categories.reduce((sum, category) => sum + category.models.length, 0),
    0
  )
)
</script>

<template>
  <div>
    <!-- Apple 产品故事风格大标题 -->
    <section class="bg-page-base py-16 text-center sm:py-24">
      <div class="page-shell">
        <AppLogo :size="56" :framed="false" class="mx-auto" />
        <h1 class="mx-auto mt-6 max-w-3xl text-[36px] font-semibold leading-[1.12] tracking-[-0.035em] text-ink sm:text-[52px]">
          育明电视台 YMTV。<br />用镜头记录青春时刻。
        </h1>
        <p class="mx-auto mt-5 max-w-2xl text-[18px] leading-relaxed text-faint sm:text-[21px]">
          大连育明高级中学的校园媒体实践平台。我们把镜头对准课堂、操场与每一次相聚，在真实的现场学习观察、协作与表达。
        </p>

        <div class="mx-auto mt-12 grid max-w-2xl grid-cols-3 gap-6 border-t border-line/70 pt-10">
          <div class="flex flex-col items-center">
            <FlipNumber :value="registeredCount" :delay="0" />
            <p class="mt-3 text-[13px] text-faint">在册台员</p>
          </div>
          <div class="flex flex-col items-center">
            <FlipNumber :value="store.activities.length" :delay="120" />
            <p class="mt-3 text-[13px] text-faint">拍摄活动</p>
          </div>
          <div class="flex flex-col items-center">
            <FlipNumber :value="equipmentCount" :delay="240" />
            <p class="mt-3 text-[13px] text-faint">收录设备型号</p>
          </div>
        </div>
      </div>
    </section>

    <!-- 浅灰三联理念卡 -->
    <section class="bg-canvas py-16">
      <div class="page-shell">
        <div class="grid gap-4 md:grid-cols-3 md:gap-6">
          <article
            v-for="(article, index) in articles"
            :key="article.title"
            v-reveal="index * 80"
            class="rounded-[var(--radius-lg)] border border-line/70 bg-surface p-6"
          >
            <h2 class="text-[20px] font-semibold tracking-[-0.02em] text-ink">{{ article.title }}</h2>
            <p class="mt-3 text-[15px] leading-7 text-muted">{{ article.body }}</p>
          </article>
        </div>
      </div>
    </section>

    <!-- 深色五类分工展示 -->
    <section class="bg-black py-16 text-white">
      <div class="page-shell text-center">
        <h2 v-reveal class="text-[32px] font-semibold tracking-[-0.03em] sm:text-[40px]">
          五个岗位，默契协作。
        </h2>
        <p v-reveal="80" class="mx-auto mt-3 max-w-xl text-[16px] text-[#A1A1A6]">
          从前期策划、现场拍摄到后期成片与视觉包装，每一位成员都在这里找到自己的位置。
        </p>

        <div class="mt-12 grid gap-4 text-left sm:grid-cols-2 lg:grid-cols-5">
          <div
            v-for="(role, idx) in roles"
            :key="role.name"
            v-reveal="idx * 60"
            class="rounded-[var(--radius-lg)] border border-white/10 bg-[#1C1C1E] p-6 transition-colors hover:bg-[#2C2C2E]"
          >
            <p class="text-[16px] font-semibold text-white">{{ role.name }}</p>
            <p class="mt-2 text-[13px] leading-6 text-[#AEAEB2]">{{ role.description }}</p>
          </div>
        </div>

        <div class="mt-12 flex flex-wrap items-center justify-center gap-4">
          <RouterLink to="/share" class="btn-primary px-6 py-2.5 text-[15px]">进入交流论坛</RouterLink>
          <RouterLink to="/activities" class="apple-link-dark text-[15px]">
            查看活动进程
            <FontAwesomeIcon icon="chevron-right" class="h-2.5 w-2.5" />
          </RouterLink>
        </div>
      </div>
    </section>
  </div>
</template>
