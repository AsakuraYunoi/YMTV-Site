<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AppModal from '../../components/AppModal.vue'
import { compressImageFile } from '../../lib/media'
import type { CardType } from '../../types'

usePageMeta(
  '储存卡管理',
  '管理育明电视台 YMTV 的储存卡登记、卡片照片、容量、持有人与拍摄活动关联。'
)

const store = useAppStore()
const modalOpen = ref(false)
const typeFilter = ref<'all' | CardType>('all')
const type = ref<CardType>('SD')
const label = ref('')
const capacity = ref('')
const ownerId = ref('')
const activityId = ref('')
const frontImage = ref('')
const frontImageFile = ref<File | null>(null)
const imageBusy = ref(false)
const error = ref('')
const saving = ref(false)

const cards = computed(() =>
  typeFilter.value === 'all'
    ? store.storageCards
    : store.storageCards.filter((card) => card.type === typeFilter.value)
)
const linkedCount = computed(
  () => store.storageCards.filter((card) => store.activities.some((activity) => activity.storageCardIds.includes(card.id))).length
)

function clearPreview() {
  if (frontImage.value && frontImage.value.startsWith('blob:')) URL.revokeObjectURL(frontImage.value)
  frontImage.value = ''
}

function openModal() {
  clearPreview()
  type.value = 'SD'
  label.value = ''
  capacity.value = ''
  ownerId.value = ''
  activityId.value = ''
  frontImageFile.value = null
  error.value = ''
  modalOpen.value = true
}

async function handleImage(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  if (!file.type.startsWith('image/')) {
    error.value = '请上传储存卡正面照片。'
    return
  }
  imageBusy.value = true
  error.value = ''
  try {
    const compressed = await compressImageFile(file, 1400, 0.84)
    clearPreview()
    frontImageFile.value = compressed
    frontImage.value = URL.createObjectURL(compressed)
  } catch {
    error.value = '图片处理失败，请重新选择。'
  } finally {
    imageBusy.value = false
  }
}

async function handleSubmit() {
  if (!ownerId.value) {
    error.value = '请选择储存卡持有人。'
    return
  }
  if (!capacity.value.trim()) {
    error.value = '请填写储存卡容量。'
    return
  }
  if (!frontImageFile.value) {
    error.value = '请上传储存卡正面照片。'
    return
  }
  const owner = store.members.find((member) => member.id === ownerId.value)
  saving.value = true
  error.value = ''
  try {
    const url = await store.upload(frontImageFile.value, 'storage-cards')
    await store.createStorageCard({
      label: label.value.trim() || `${owner?.name ?? '成员'}的${type.value}卡`,
      type: type.value,
      capacity: capacity.value.trim(),
      frontImage: url,
      ownerId: ownerId.value,
      activityId: activityId.value || null
    })
    modalOpen.value = false
    clearPreview()
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '储存卡保存失败。'
  } finally {
    saving.value = false
  }
}

async function handleDelete(cardId: string) {
  const card = store.storageCards.find((item) => item.id === cardId)
  if (!card) return
  if (!window.confirm(`确认删除储存卡「${card.label}」吗？已关联活动的记录也会解除关联。`)) return
  try {
    await store.deleteStorageCard(cardId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '储存卡删除失败。')
  }
}

function linkedActivityId(cardId: string) {
  return store.activities.find((activity) => activity.storageCardIds.includes(cardId))?.id ?? ''
}

onBeforeUnmount(clearPreview)
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="STORAGE CARDS"
      title="储存卡"
      description="登记储存卡并关联拍摄活动。前台活动详情会展示已关联卡片的正面照片、类型、容量与持有人。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openModal"><FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />添加储存卡</button>
      </template>
    </AdminPageHeader>

    <div class="mb-5 grid grid-cols-3 gap-2.5 sm:gap-3">
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">登记总数</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ store.storageCards.length }}</p></div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">已关联</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ linkedCount }}</p></div>
      <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">未关联</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ store.storageCards.length - linkedCount }}</p></div>
    </div>

    <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
      <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <p class="text-xs font-semibold text-ink">储存卡列表</p>
        <div class="flex items-center gap-1 self-start rounded-button border border-line bg-canvas/60 p-1">
          <button
            v-for="filter in [{ id: 'all', label: '全部' }, { id: 'SD', label: 'SD 卡' }, { id: 'TF', label: 'TF 卡' }]"
            :key="filter.id"
            type="button"
            class="rounded-[7px] px-3 py-1.5 text-[11px] font-medium"
            :class="typeFilter === filter.id ? 'bg-surface text-pujiang shadow-soft' : 'text-muted hover:text-ink'"
            @click="typeFilter = filter.id as 'all' | CardType"
          >
            {{ filter.label }}
          </button>
        </div>
      </div>

      <template v-if="cards.length > 0">
        <!-- 移动端储存卡卡片列表 -->
        <div class="divide-y divide-line/70 lg:hidden">
          <div v-for="card in cards" :key="card.id" class="space-y-3 px-4 py-4">
            <div class="flex items-start gap-3">
              <img v-if="card.frontImage" :src="card.frontImage" alt="" class="h-12 w-16 shrink-0 rounded-button object-cover" />
              <span v-else class="flex h-12 w-16 shrink-0 items-center justify-center rounded-button bg-mist text-faint"><FontAwesomeIcon icon="sd-card" class="h-4 w-4" /></span>
              <div class="min-w-0 flex-1">
                <div class="flex items-center justify-between gap-2">
                  <p class="truncate text-[13px] font-semibold text-ink">{{ card.label }}</p>
                  <span class="shrink-0 rounded-label bg-mist px-2 py-0.5 text-[10px] font-medium text-pujiang">{{ card.type }} · {{ card.capacity }}</span>
                </div>
                <p class="mt-1 text-[11px] text-faint">
                  持有人：{{ store.members.find((member) => member.id === card.ownerId)?.name ?? '未关联' }} · {{ new Date(card.createdAt).toLocaleDateString('zh-CN') }}
                </p>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <select
                :value="linkedActivityId(card.id)"
                :aria-label="`关联${card.label}的活动`"
                class="field-input flex-1 py-1.5 text-[12px]"
                @change="store.updateStorageCardActivity(card.id, ($event.target as HTMLSelectElement).value || null)"
              >
                <option value="">未关联活动</option>
                <option v-for="activity in store.activities" :key="activity.id" :value="activity.id">{{ activity.name }}</option>
              </select>
              <button
                type="button"
                :aria-label="`删除${card.label}`"
                class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-button border border-line text-faint hover:bg-blush hover:text-danger"
                @click="handleDelete(card.id)"
              >
                <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
              </button>
            </div>
          </div>
        </div>

        <!-- 桌面端表格 -->
        <div class="hidden overflow-x-auto lg:block">
          <table class="admin-table min-w-[960px]">
            <thead><tr><th>储存卡</th><th>类型</th><th>容量</th><th>持有人</th><th>关联活动</th><th>登记时间</th><th class="text-right">操作</th></tr></thead>
            <tbody>
              <tr v-for="card in cards" :key="card.id">
                <td>
                  <div class="flex items-center gap-3">
                    <img v-if="card.frontImage" :src="card.frontImage" alt="" class="h-10 w-14 rounded-button object-cover" />
                    <span v-else class="flex h-10 w-14 items-center justify-center rounded-button bg-mist text-faint"><FontAwesomeIcon icon="sd-card" class="h-3.5 w-3.5" /></span>
                    <div class="min-w-0"><p class="max-w-[180px] truncate text-xs font-medium text-ink">{{ card.label }}</p><p class="mt-0.5 text-[9px] text-faint">#{{ card.id.slice(-8) }}</p></div>
                  </div>
                </td>
                <td><span class="rounded-label bg-mist px-2 py-1 text-[10px] font-medium text-pujiang">{{ card.type }}</span></td>
                <td class="text-[11px] text-muted">{{ card.capacity }}</td>
                <td class="text-[11px] text-muted">{{ store.members.find((member) => member.id === card.ownerId)?.name ?? '未关联持有人' }}</td>
                <td>
                  <select
                    :value="linkedActivityId(card.id)"
                    :aria-label="`关联${card.label}的活动`"
                    class="max-w-[170px] rounded-label border border-line bg-surface px-2 py-1.5 text-[10px] text-muted focus:border-pujiang focus:outline-none"
                    @change="store.updateStorageCardActivity(card.id, ($event.target as HTMLSelectElement).value || null)"
                  >
                    <option value="">未关联活动</option>
                    <option v-for="activity in store.activities" :key="activity.id" :value="activity.id">{{ activity.name }}</option>
                  </select>
                </td>
                <td class="whitespace-nowrap text-[10px] text-faint">{{ new Date(card.createdAt).toLocaleDateString('zh-CN') }}</td>
                <td><div class="flex justify-end"><button type="button" :aria-label="`删除${card.label}`" class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-blush hover:text-danger" @click="handleDelete(card.id)"><FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" /></button></div></td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
      <div v-else class="p-4 sm:p-5">
        <div class="rounded-card border border-dashed border-line bg-canvas/60 px-5 py-10 text-center sm:px-6 sm:py-12">
          <span class="mx-auto flex h-11 w-11 items-center justify-center rounded-full bg-surface text-faint shadow-soft"><FontAwesomeIcon icon="sd-card" class="h-4 w-4" /></span>
          <h2 class="mt-4 text-sm font-semibold text-ink">还没有登记储存卡</h2>
          <p class="mx-auto mt-2 max-w-md text-xs leading-6 text-muted">添加储存卡并关联活动后，活动详情页会展示卡片信息。</p>
          <button type="button" class="btn-primary mt-4" @click="openModal">添加第一张储存卡</button>
        </div>
      </div>
      <div class="border-t border-line/70 px-4 py-3 text-[11px] text-faint sm:px-5">共 {{ cards.length }} 张储存卡 · 关联状态即时同步到前台</div>
    </section>

    <AppModal :open="modalOpen" title="添加储存卡" description="卡片正面照片、类型、容量与持有人信息会用于活动详情展示。" width-class="max-w-2xl" @close="modalOpen = false">
      <div class="grid gap-5 sm:grid-cols-[1fr_0.9fr]">
        <div>
          <span class="mb-2 block text-xs font-medium text-ink">正面照片</span>
          <div v-if="frontImage" class="relative overflow-hidden rounded-card border border-line">
            <img :src="frontImage" alt="储存卡正面照片预览" class="aspect-[1.5] w-full object-cover" />
            <button type="button" class="absolute right-2 top-2 inline-flex h-7 w-7 items-center justify-center rounded-full bg-[#0D233D]/75 text-white hover:bg-danger" aria-label="移除照片" @click="clearPreview(); frontImageFile = null">
              <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
            </button>
          </div>
          <label v-else class="flex aspect-[1.5] w-full cursor-pointer flex-col items-center justify-center rounded-card border border-dashed border-pujiang/25 bg-canvas/60 px-4 text-center hover:border-pujiang/45 hover:bg-mist/60">
            <FontAwesomeIcon icon="cloud-upload-alt" class="h-5 w-5 text-pujiang/60" />
            <span class="mt-2 text-xs font-medium text-ink">{{ imageBusy ? '正在处理图片…' : '上传卡片正面照片' }}</span>
            <span class="mt-1 text-[10px] text-faint">支持 JPG、PNG</span>
            <input type="file" accept="image/*" class="sr-only" @change="handleImage" />
          </label>
          <div class="mt-4 rounded-bubble bg-canvas/70 p-3 text-[10px] leading-5 text-faint">
            <FontAwesomeIcon icon="link" class="mr-1.5 inline h-2.5 w-2.5 text-pujiang" />可在列表中随时调整储存卡关联的活动。
          </div>
        </div>

        <div class="space-y-4">
          <div>
            <span class="mb-2 block text-xs font-medium text-ink">卡片类型</span>
            <div class="grid grid-cols-2 gap-2">
              <button v-for="cardType in ['SD', 'TF']" :key="cardType" type="button" class="rounded-button border px-3 py-2.5 text-xs font-medium" :class="type === cardType ? 'border-pujiang bg-pujiang text-white' : 'border-line bg-surface text-muted'" @click="type = cardType as CardType">{{ cardType }} 卡</button>
            </div>
          </div>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">卡片备注（选填）</span>
            <input v-model="label" type="text" maxlength="30" placeholder="例如：运动会跟拍 SD-A" class="field-input" />
          </label>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">容量</span>
            <input v-model="capacity" type="text" maxlength="16" placeholder="例如：128GB" class="field-input" @input="error = ''" />
          </label>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">持有人</span>
            <select v-model="ownerId" aria-label="持有人" class="field-input" @change="error = ''">
              <option value="">选择持有人</option>
              <option v-for="member in store.members" :key="member.id" :value="member.id">{{ member.name }} · {{ member.direction }}</option>
            </select>
          </label>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">关联活动</span>
            <select v-model="activityId" aria-label="关联活动" class="field-input">
              <option value="">暂不关联</option>
              <option v-for="activity in store.activities" :key="activity.id" :value="activity.id">{{ activity.name }}</option>
            </select>
          </label>
        </div>
      </div>
      <p v-if="error" class="mt-4 text-xs text-danger">{{ error }}</p>
      <div class="mt-5 flex justify-end gap-3 border-t border-line/80 pt-4">
        <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
        <button type="button" class="btn-primary" :disabled="imageBusy || saving" @click="handleSubmit">{{ saving ? '保存中…' : '保存储存卡' }}</button>
      </div>
    </AppModal>
  </div>
</template>
