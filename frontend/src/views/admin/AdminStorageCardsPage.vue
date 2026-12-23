<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import { useActionFeedback } from '../../composables/useActionFeedback'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSelect from '../../components/admin/AdminSelect.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import AdminActionButton, { type ActionButtonState } from '../../components/admin/AdminActionButton.vue'
import AppModal from '../../components/AppModal.vue'
import { compressImageFile } from '../../lib/media'
import type { CardType } from '../../types'

usePageMeta(
  '储存卡管理',
  '管理育明电视台 YMTV 的储存卡登记、卡片照片、容量、持有人与拍摄活动关联。'
)

const store = useAppStore()
const toast = useToast()
const feedback = useActionFeedback()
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
const saveState = ref<ActionButtonState>('idle')

const cards = computed(() =>
  typeFilter.value === 'all'
    ? store.storageCards
    : store.storageCards.filter((card) => card.type === typeFilter.value)
)

const linkedCount = computed(
  () => store.storageCards.filter((card) => store.activities.some((activity) => activity.storageCardIds.includes(card.id))).length
)

const filterTabs = computed(() => [
  { id: 'all' as const, label: '全部', count: store.storageCards.length },
  { id: 'SD' as const, label: 'SD 卡', count: store.storageCards.filter((c) => c.type === 'SD').length },
  { id: 'TF' as const, label: 'TF 卡', count: store.storageCards.filter((c) => c.type === 'TF').length }
])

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
  saveState.value = 'idle'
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
  const fileToUpload = frontImageFile.value
  error.value = ''
  const res = await feedback.run(saveState, async () => {
    const url = await store.upload(fileToUpload, 'storage-cards')
    await store.createStorageCard({
      label: label.value.trim() || `${owner?.name ?? '成员'}的${type.value}卡`,
      type: type.value,
      capacity: capacity.value.trim(),
      frontImage: url,
      ownerId: ownerId.value,
      activityId: activityId.value || null
    })
  }, { minLoadingMs: 420, holdMs: 900 })

  if (res.ok) {
    toast.success('储存卡已登记')
    await feedback.sleep(520)
    modalOpen.value = false
    clearPreview()
  } else {
    error.value = res.error instanceof Error ? res.error.message : '储存卡保存失败。'
  }
}

async function handleDelete(cardId: string) {
  const card = store.storageCards.find((item) => item.id === cardId)
  if (!card) return
  if (!window.confirm(`确认删除储存卡「${card.label}」吗？已关联活动的记录也会解除关联。`)) return
  try {
    await store.deleteStorageCard(cardId)
    toast.success('储存卡已删除')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '储存卡删除失败。')
  }
}

function linkedActivityId(cardId: string) {
  return store.activities.find((activity) => activity.storageCardIds.includes(cardId))?.id ?? ''
}

onBeforeUnmount(clearPreview)
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="STORAGE CARDS"
      title="储存卡"
      description="登记储存卡并关联拍摄活动。前台活动详情会展示已关联卡片的正面照片、类型、容量与持有人。"
    >
      <template #actions>
        <button type="button" class="btn-primary" @click="openModal">
          <FontAwesomeIcon icon="plus" class="h-3 w-3" />
          添加储存卡
        </button>
      </template>
    </AdminPageHeader>

    <section class="admin-card grid grid-cols-3 divide-x divide-line overflow-hidden">
      <div class="p-4 sm:p-5">
        <p class="text-[12px] text-faint">登记总数</p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ store.storageCards.length }}
        </p>
      </div>
      <div class="p-4 sm:p-5">
        <p class="inline-flex items-center gap-1.5 text-[12px] text-faint">
          已关联
          <span class="h-1.5 w-1.5 rounded-full" style="background-color: var(--vue-emerald);" />
        </p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ linkedCount }}
        </p>
      </div>
      <div class="p-4 sm:p-5">
        <p class="text-[12px] text-faint">未关联</p>
        <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
          {{ store.storageCards.length - linkedCount }}
        </p>
      </div>
    </section>

    <section class="admin-card overflow-hidden">
      <div class="flex flex-col gap-3 border-b border-line px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
        <p class="text-[15px] font-medium text-ink">储存卡列表</p>
        <AdminSegmentedTabs v-model="typeFilter" :items="filterTabs" size="sm" />
      </div>

      <template v-if="cards.length > 0">
        <!-- 移动端储存卡卡片列表 -->
        <div class="divide-y divide-line lg:hidden">
          <div v-for="card in cards" :key="card.id" class="space-y-3 px-4 py-4">
            <div class="flex items-start gap-3">
              <img v-if="card.frontImage" :src="card.frontImage" alt="" class="h-12 w-16 shrink-0 rounded-[8px] object-cover ring-1 ring-line" />
              <span v-else class="flex h-12 w-16 shrink-0 items-center justify-center rounded-[8px] bg-canvas text-faint">
                <FontAwesomeIcon icon="sd-card" class="h-4 w-4" />
              </span>
              <div class="min-w-0 flex-1">
                <div class="flex items-center justify-between gap-2">
                  <p class="truncate text-[13px] font-medium text-ink">{{ card.label }}</p>
                  <span class="shrink-0 rounded-full bg-canvas px-2.5 py-0.5 font-mono text-[10px] font-medium text-ink">
                    {{ card.type }} · {{ card.capacity }}
                  </span>
                </div>
                <p class="mt-1 text-[12px] text-faint">
                  持有人：{{ store.members.find((member) => member.id === card.ownerId)?.name ?? '未关联' }} · {{ new Date(card.createdAt).toLocaleDateString('zh-CN') }}
                </p>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <AdminSelect
                :model-value="linkedActivityId(card.id)"
                :aria-label="`关联${card.label}的活动`"
                placeholder="未关联活动"
                trigger-class="flex-1"
                :options="[{ value: '', label: '未关联活动' }, ...store.activities.map((activity) => ({ value: activity.id, label: activity.name }))]"
                @update:model-value="store.updateStorageCardActivity(card.id, $event || null)"
              />
              <button
                type="button"
                :aria-label="`删除${card.label}`"
                class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] border border-line text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                @click="handleDelete(card.id)"
              >
                <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
              </button>
            </div>
          </div>
        </div>

        <!-- 桌面端表格 -->
        <div class="hidden overflow-x-auto lg:block">
          <table class="admin-table min-w-[920px]">
            <thead><tr><th>储存卡</th><th>类型</th><th>容量</th><th>持有人</th><th>关联活动</th><th>登记时间</th><th class="text-right">操作</th></tr></thead>
            <tbody>
              <tr v-for="card in cards" :key="card.id">
                <td>
                  <div class="flex items-center gap-3">
                    <img v-if="card.frontImage" :src="card.frontImage" alt="" class="h-10 w-14 rounded-[8px] object-cover ring-1 ring-line" />
                    <span v-else class="flex h-10 w-14 items-center justify-center rounded-[8px] bg-canvas text-faint">
                      <FontAwesomeIcon icon="sd-card" class="h-3.5 w-3.5" />
                    </span>
                    <div class="min-w-0">
                      <p class="max-w-[180px] truncate text-[13px] font-medium text-ink">{{ card.label }}</p>
                      <p class="mt-0.5 font-mono text-[10px] text-faint">#{{ card.id.slice(-8) }}</p>
                    </div>
                  </div>
                </td>
                <td><span class="rounded-full bg-canvas px-2.5 py-0.5 font-mono text-[11px] font-medium text-ink">{{ card.type }}</span></td>
                <td class="font-mono text-[12px] text-muted">{{ card.capacity }}</td>
                <td class="text-[12px] text-muted">{{ store.members.find((member) => member.id === card.ownerId)?.name ?? '未关联持有人' }}</td>
                <td>
                  <AdminSelect
                    :model-value="linkedActivityId(card.id)"
                    :aria-label="`关联${card.label}的活动`"
                    placeholder="未关联活动"
                    trigger-class="!h-[34px] !w-[168px] !text-[12px]"
                    :options="[{ value: '', label: '未关联活动' }, ...store.activities.map((activity) => ({ value: activity.id, label: activity.name }))]"
                    @update:model-value="store.updateStorageCardActivity(card.id, $event || null)"
                  />
                </td>
                <td class="whitespace-nowrap font-mono text-[11px] text-faint">{{ new Date(card.createdAt).toLocaleDateString('zh-CN') }}</td>
                <td>
                  <div class="flex justify-end">
                    <button
                      type="button"
                      :aria-label="`删除${card.label}`"
                      class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                      @click="handleDelete(card.id)"
                    >
                      <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                    </button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>
      <div v-else class="p-6">
        <div class="rounded-[12px] border border-dashed border-line bg-canvas/50 px-6 py-12 text-center">
          <span class="mx-auto flex h-11 w-11 items-center justify-center rounded-full bg-surface text-faint ring-1 ring-line">
            <FontAwesomeIcon icon="sd-card" class="h-4 w-4" />
          </span>
          <h2 class="mt-4 text-[14px] font-medium text-ink">还没有登记储存卡</h2>
          <p class="mx-auto mt-1.5 max-w-md text-[12px] leading-6 text-faint">添加储存卡并关联活动后，活动详情页会展示卡片信息。</p>
          <button type="button" class="btn-primary mt-4" @click="openModal">添加第一张储存卡</button>
        </div>
      </div>
      <div class="border-t border-line px-5 py-3 text-[12px] text-faint">共 {{ cards.length }} 张储存卡 · 关联状态即时同步到前台</div>
    </section>

    <AppModal
      :open="modalOpen"
      title="添加储存卡"
      description="卡片正面照片、类型、容量与持有人信息会用于活动详情展示。"
      width-class="max-w-2xl"
      @close="modalOpen = false"
    >
      <div class="grid gap-5 sm:grid-cols-[1fr_0.9fr]">
        <div>
          <span class="mb-1.5 block text-[12px] font-medium text-muted">正面照片</span>
          <div v-if="frontImage" class="relative overflow-hidden rounded-[12px] border border-line">
            <img :src="frontImage" alt="储存卡正面照片预览" class="aspect-[1.5] w-full object-cover" />
            <button
              type="button"
              class="absolute right-2 top-2 inline-flex h-7 w-7 items-center justify-center rounded-full bg-black/70 text-white backdrop-blur-sm transition-colors hover:bg-rose-500"
              aria-label="移除照片"
              @click="clearPreview(); frontImageFile = null"
            >
              <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
            </button>
          </div>
          <label
            v-else
            class="flex aspect-[1.5] w-full cursor-pointer flex-col items-center justify-center rounded-[12px] border border-dashed border-line bg-canvas/50 px-4 text-center transition-colors hover:border-ink/30 hover:bg-canvas"
          >
            <FontAwesomeIcon icon="cloud-upload-alt" class="h-5 w-5 text-faint" />
            <span class="mt-2 text-[13px] font-medium text-ink">{{ imageBusy ? '正在处理图片…' : '上传卡片正面照片' }}</span>
            <span class="mt-1 text-[11px] text-faint">支持 JPG、PNG</span>
            <input type="file" accept="image/*" class="sr-only" @change="handleImage" />
          </label>
          <div class="mt-4 rounded-[10px] bg-canvas/70 p-3 text-[11px] leading-5 text-faint">
            <FontAwesomeIcon icon="link" class="mr-1.5 inline h-2.5 w-2.5" style="color: var(--vue-emerald);" />
            可在列表中随时调整储存卡关联的活动。
          </div>
        </div>

        <div class="space-y-4">
          <div>
            <span class="mb-1.5 block text-[12px] font-medium text-muted">卡片类型</span>
            <AdminSegmentedTabs
              v-model="type"
              :items="[
                { id: 'SD', label: 'SD 卡' },
                { id: 'TF', label: 'TF 卡' }
              ]"
              size="sm"
            />
          </div>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">卡片备注（选填）</span>
            <input v-model="label" type="text" maxlength="30" placeholder="例如：运动会跟拍 SD-A" class="field-input" />
          </label>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">容量</span>
            <input v-model="capacity" type="text" maxlength="16" placeholder="例如：128GB" class="field-input font-mono" @input="error = ''" />
          </label>
          <div class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">持有人</span>
            <AdminSelect
              v-model="ownerId"
              aria-label="持有人"
              placeholder="选择持有人"
              :options="store.members.map((member) => ({ value: member.id, label: `${member.name} · ${member.direction}` }))"
              @update:model-value="error = ''"
            />
          </div>
          <div class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">关联活动</span>
            <AdminSelect
              v-model="activityId"
              aria-label="关联活动"
              placeholder="暂不关联"
              :options="[{ value: '', label: '暂不关联' }, ...store.activities.map((activity) => ({ value: activity.id, label: activity.name }))]"
            />
          </div>
        </div>
      </div>
      <p v-if="error" class="mt-4 text-[12px] text-danger">{{ error }}</p>
      <div class="mt-5 flex justify-end gap-2.5 border-t border-line pt-4">
        <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
        <AdminActionButton
          :state="saveState"
          :disabled="imageBusy"
          label="保存储存卡"
          loading-label="保存中…"
          success-label="已登记"
          error-label="保存失败"
          @click="handleSubmit"
        />
      </div>
    </AppModal>
  </div>
</template>
