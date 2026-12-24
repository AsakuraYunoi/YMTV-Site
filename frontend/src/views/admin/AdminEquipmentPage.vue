<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import { useToast } from '../../composables/useToast'
import { useActionFeedback } from '../../composables/useActionFeedback'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AdminSelect from '../../components/admin/AdminSelect.vue'
import AdminSegmentedTabs from '../../components/admin/AdminSegmentedTabs.vue'
import AdminActionButton, { type ActionButtonState } from '../../components/admin/AdminActionButton.vue'
import AppModal from '../../components/AppModal.vue'
import { GEAR_CATEGORIES, GEAR_STATUS_META } from '../../lib/constants'
import type { EquipmentBrand, GearStatus } from '../../types'

usePageMeta(
  '设备管理',
  '维护育明电视台 YMTV 成员设备目录与台内公用器材资产。'
)

const store = useAppStore()
const toast = useToast()
const feedback = useActionFeedback()
const activeTab = ref<'catalog' | 'station'>('catalog')

// Equipment catalog modal state
const CUSTOM_OPTION = '__custom__'
const modalOpen = ref(false)
const brandId = ref('')
const customBrandName = ref('')
const categoryId = ref('')
const customCategoryName = ref('')
const modelName = ref('')
const error = ref('')
const catalogSaveState = ref<ActionButtonState>('idle')

// Station gear modal state
const gearModalOpen = ref(false)
const editingGearId = ref<string | null>(null)
const gearForm = ref({
  name: '',
  category: GEAR_CATEGORIES[0],
  assetCode: '',
  status: 'available' as GearStatus,
  notes: ''
})
const gearError = ref('')
const gearSaveState = ref<ActionButtonState>('idle')

const totalModels = computed(() =>
  store.equipmentBrands.reduce(
    (total, brand) =>
      total + brand.categories.reduce((sum, category) => sum + category.models.length, 0),
    0
  )
)
const totalCategories = computed(() =>
  store.equipmentBrands.reduce((total, brand) => total + brand.categories.length, 0)
)
const selectedBrand = computed(() =>
  brandId.value && brandId.value !== CUSTOM_OPTION
    ? store.equipmentBrands.find((brand) => brand.id === brandId.value)
    : undefined
)
const selectedCategory = computed(() =>
  categoryId.value && categoryId.value !== CUSTOM_OPTION
    ? selectedBrand.value?.categories.find((category) => category.id === categoryId.value)
    : undefined
)
const isCustomBrand = computed(() => brandId.value === CUSTOM_OPTION)
const isCustomCategory = computed(() => isCustomBrand.value || categoryId.value === CUSTOM_OPTION)

const brandSelectOptions = computed(() => [
  ...store.equipmentBrands.map((brand) => ({ value: brand.id, label: brand.name })),
  { value: CUSTOM_OPTION, label: '+ 自定义新品牌…' }
])

const categorySelectOptions = computed(() => [
  ...(selectedBrand.value?.categories ?? []).map((category) => ({ value: category.id, label: category.name })),
  { value: CUSTOM_OPTION, label: '+ 自定义新分类…' }
])

const tabItems = computed(() => [
  { id: 'catalog' as const, label: '个人设备目录', count: totalModels.value },
  { id: 'station' as const, label: '公用器材台账', count: store.stationGear.length }
])

function openModal(presetBrand = '', presetCategory = '') {
  brandId.value = presetBrand
  customBrandName.value = ''
  categoryId.value = presetBrand === CUSTOM_OPTION ? CUSTOM_OPTION : presetCategory
  customCategoryName.value = ''
  modelName.value = ''
  error.value = ''
  catalogSaveState.value = 'idle'
  modalOpen.value = true
}

function handleBrandChange(nextBrandId: string) {
  customBrandName.value = ''
  customCategoryName.value = ''
  categoryId.value = nextBrandId === CUSTOM_OPTION ? CUSTOM_OPTION : ''
  error.value = ''
}

function handleCategoryChange() {
  customCategoryName.value = ''
  error.value = ''
}

async function handleSubmit() {
  const trimmedModel = modelName.value.trim()
  const trimmedBrand = customBrandName.value.trim()
  const trimmedCategory = customCategoryName.value.trim()

  if (!brandId.value) {
    error.value = '请选择品牌，或选择「自定义新品牌」。'
    return
  }
  if (isCustomBrand.value && !trimmedBrand) {
    error.value = '请填写自定义品牌名称。'
    return
  }
  if (!isCustomCategory.value && !categoryId.value) {
    error.value = '请选择设备大类，或选择「自定义新分类」。'
    return
  }
  if (isCustomCategory.value && !trimmedCategory) {
    error.value = '请填写自定义设备大类名称。'
    return
  }
  if (!isCustomBrand.value && !isCustomCategory.value && !trimmedModel) {
    error.value = '请填写设备型号名称。'
    return
  }

  // Build updated catalog (merge into existing brand/category if same name already exists)
  let next: EquipmentBrand[] = store.equipmentBrands.map((brand) => ({
    ...brand,
    categories: brand.categories.map((cat) => ({
      ...cat,
      models: [...cat.models]
    }))
  }))

  let targetBrand: EquipmentBrand | undefined
  if (isCustomBrand.value) {
    targetBrand = next.find((b) => b.name.trim().toLowerCase() === trimmedBrand.toLowerCase())
    if (!targetBrand) {
      targetBrand = {
        id: `brand-${crypto.randomUUID()}`,
        name: trimmedBrand,
        categories: []
      }
      next = [...next, targetBrand]
    }
  } else {
    targetBrand = next.find((b) => b.id === brandId.value)
  }

  if (!targetBrand) {
    error.value = '未找到所选品牌。'
    return
  }

  let targetCategory = isCustomCategory.value
    ? targetBrand.categories.find((c) => c.name.trim().toLowerCase() === trimmedCategory.toLowerCase())
    : targetBrand.categories.find((c) => c.id === categoryId.value)

  const creatingNewCategory = isCustomCategory.value && !targetCategory
  if (creatingNewCategory) {
    targetCategory = {
      id: `cat-${crypto.randomUUID()}`,
      name: trimmedCategory,
      models: []
    }
    targetBrand.categories.push(targetCategory)
  }

  if (!targetCategory) {
    error.value = '未找到所选设备大类。'
    return
  }

  if (trimmedModel) {
    if (targetCategory.models.some((m) => m.name.trim().toLowerCase() === trimmedModel.toLowerCase())) {
      error.value = '该设备大类下已存在同名型号。'
      return
    }
    targetCategory.models.push({
      id: `model-${crypto.randomUUID()}`,
      name: trimmedModel
    })
  } else if (!creatingNewCategory && !isCustomBrand.value) {
    error.value = '该品牌下已存在同名设备大类，请输入型号名称或换一个分类名。'
    return
  }

  error.value = ''
  const res = await feedback.run(catalogSaveState, () => store.updateEquipmentCatalog(next), {
    minLoadingMs: 420,
    holdMs: 900
  })
  if (res.ok) {
    toast.success(trimmedModel ? '设备目录已更新' : '品牌与设备大类已添加')
    await feedback.sleep(520)
    modalOpen.value = false
  } else {
    error.value = res.error instanceof Error ? res.error.message : '保存失败。'
  }
}

async function removeCategory(brandIdValue: string, categoryIdValue: string) {
  const brand = store.equipmentBrands.find((b) => b.id === brandIdValue)
  const category = brand?.categories.find((c) => c.id === categoryIdValue)
  if (!brand || !category) return
  const warnModels =
    category.models.length > 0
      ? `该分类下的 ${category.models.length} 个型号及成员已登记记录会同步移除。`
      : ''
  if (!window.confirm(`确认移除「${brand.name} · ${category.name}」分类吗？${warnModels}`)) return
  const next = store.equipmentBrands.map((b) =>
    b.id !== brandIdValue
      ? b
      : { ...b, categories: b.categories.filter((c) => c.id !== categoryIdValue) }
  )
  try {
    await store.updateEquipmentCatalog(next)
    toast.success(`已移除分类「${category.name}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '分类移除失败。')
  }
}

async function removeBrand(brandIdValue: string) {
  const brand = store.equipmentBrands.find((b) => b.id === brandIdValue)
  if (!brand) return
  const modelCount = brand.categories.reduce((sum, c) => sum + c.models.length, 0)
  const warnModels =
    modelCount > 0 ? `该品牌下的 ${modelCount} 个型号及成员已登记记录会同步移除。` : ''
  if (!window.confirm(`确认移除品牌「${brand.name}」吗？${warnModels}`)) return
  const next = store.equipmentBrands.filter((b) => b.id !== brandIdValue)
  try {
    await store.updateEquipmentCatalog(next)
    toast.success(`已移除品牌「${brand.name}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '品牌移除失败。')
  }
}

async function removeModel(brandIdValue: string, categoryIdValue: string, modelId: string) {
  const model = store.equipmentBrands
    .find((brand) => brand.id === brandIdValue)
    ?.categories.find((category) => category.id === categoryIdValue)
    ?.models.find((item) => item.id === modelId)
  if (!model) return
  if (!window.confirm(`确认移除设备型号「${model.name}」吗？已登记该型号的成员设备会同步移除。`)) return
  const next = store.equipmentBrands.map((brand) =>
    brand.id !== brandIdValue
      ? brand
      : {
          ...brand,
          categories: brand.categories.map((category) =>
            category.id !== categoryIdValue
              ? category
              : { ...category, models: category.models.filter((item) => item.id !== modelId) }
          )
        }
  )
  try {
    await store.updateEquipmentCatalog(next)
    toast.success(`已移除型号「${model.name}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '型号移除失败。')
  }
}

function openCreateGear() {
  editingGearId.value = null
  gearSaveState.value = 'idle'
  gearForm.value = {
    name: '',
    category: GEAR_CATEGORIES[0],
    assetCode: '',
    status: 'available',
    notes: ''
  }
  gearError.value = ''
  gearModalOpen.value = true
}

function openEditGear(gearId: string) {
  const target = store.stationGear.find((g) => g.id === gearId)
  if (!target) return
  editingGearId.value = target.id
  gearSaveState.value = 'idle'
  gearForm.value = {
    name: target.name,
    category: target.category,
    assetCode: target.assetCode,
    status: target.status,
    notes: target.notes
  }
  gearError.value = ''
  gearModalOpen.value = true
}

async function saveGear() {
  if (!gearForm.value.name.trim()) {
    gearError.value = '请填写器材名称。'
    return
  }
  gearError.value = ''
  const res = await feedback.run(gearSaveState, async () => {
    const payload = {
      name: gearForm.value.name.trim(),
      category: gearForm.value.category,
      assetCode: gearForm.value.assetCode.trim(),
      status: gearForm.value.status,
      notes: gearForm.value.notes.trim()
    }
    if (editingGearId.value) {
      await store.updateStationGear(editingGearId.value, payload)
    } else {
      await store.createStationGear(payload)
    }
  }, { minLoadingMs: 420, holdMs: 900 })

  if (res.ok) {
    toast.success(editingGearId.value ? '器材信息已保存' : '公用器材已新增')
    await feedback.sleep(520)
    gearModalOpen.value = false
  } else {
    gearError.value = res.error instanceof Error ? res.error.message : '保存失败。'
  }
}

async function deleteGear(gearId: string, name: string) {
  if (!window.confirm(`确认删除台内器材「${name}」及其借用记录吗？`)) return
  try {
    await store.deleteStationGear(gearId)
    toast.success(`已删除器材「${name}」`)
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '删除失败。')
  }
}

async function markReturned(loanId: string) {
  if (!window.confirm('确认将该器材标记为已归还入库吗？')) return
  try {
    await store.returnGearLoan(loanId)
    toast.success('已标记归还入库')
  } catch (caught) {
    toast.error(caught instanceof Error ? caught.message : '操作失败。')
  }
}
</script>

<template>
  <div class="space-y-6">
    <AdminPageHeader
      eyebrow="EQUIPMENT & GEAR ROOM"
      title="设备管理"
      description="维护成员可选个人设备目录，以及电视台公用器材资产与借还状态。"
    >
      <template #actions>
        <div v-if="activeTab === 'catalog'" class="flex flex-wrap items-center gap-2">
          <button type="button" class="btn-secondary" @click="openModal(CUSTOM_OPTION, CUSTOM_OPTION)">
            <FontAwesomeIcon icon="plus" class="h-3 w-3" />
            新增品牌 / 分类
          </button>
          <button type="button" class="btn-primary" @click="openModal()">
            <FontAwesomeIcon icon="plus" class="h-3 w-3" />
            添加设备型号
          </button>
        </div>
        <button v-else type="button" class="btn-primary" @click="openCreateGear">
          <FontAwesomeIcon icon="plus" class="h-3 w-3" />
          新增公用器材
        </button>
      </template>
    </AdminPageHeader>

    <div>
      <AdminSegmentedTabs v-model="activeTab" :items="tabItems" />
    </div>

    <template v-if="activeTab === 'catalog'">
      <section class="admin-card grid grid-cols-3 divide-x divide-line overflow-hidden">
        <div class="p-4 sm:p-5">
          <p class="text-[12px] text-faint">品牌收录</p>
          <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
            {{ store.equipmentBrands.length }}
          </p>
        </div>
        <div class="p-4 sm:p-5">
          <p class="text-[12px] text-faint">设备大类</p>
          <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
            {{ totalCategories }}
          </p>
        </div>
        <div class="p-4 sm:p-5">
          <p class="text-[12px] text-faint">具体型号</p>
          <p class="mt-2 text-[26px] font-medium tabular-nums tracking-tight text-ink">
            {{ totalModels }}
          </p>
        </div>
      </section>

      <div class="grid gap-4 xl:grid-cols-2">
        <section v-for="brand in store.equipmentBrands" :key="brand.id" class="admin-card min-w-0 p-5">
          <div class="flex items-center justify-between gap-3 border-b border-line pb-4">
            <div class="flex min-w-0 items-center gap-3">
              <span class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] bg-canvas text-ink">
                <FontAwesomeIcon icon="camera" class="h-3.5 w-3.5" />
              </span>
              <div class="min-w-0">
                <h2 class="truncate text-[14px] font-medium text-ink">{{ brand.name }}</h2>
                <p class="mt-0.5 text-[11px] text-faint">
                  {{ brand.categories.length }} 个大类 · {{ brand.categories.reduce((total, category) => total + category.models.length, 0) }} 个型号
                </p>
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="btn-secondary !min-h-[32px] shrink-0 !rounded-full !px-3 !text-[12px]"
                @click="openModal(brand.id, CUSTOM_OPTION)"
              >
                <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />
                分类
              </button>
              <button
                type="button"
                class="btn-secondary !min-h-[32px] shrink-0 !rounded-full !px-3 !text-[12px]"
                @click="openModal(brand.id, brand.categories[0]?.id ?? CUSTOM_OPTION)"
              >
                <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />
                型号
              </button>
              <button
                type="button"
                :aria-label="`移除品牌 ${brand.name}`"
                class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                @click="removeBrand(brand.id)"
              >
                <FontAwesomeIcon icon="trash-alt" class="h-3 w-3" />
              </button>
            </div>
          </div>
          <div class="mt-4 space-y-4">
            <div v-for="category in brand.categories" :key="category.id">
              <div class="flex items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-2">
                  <h3 class="truncate text-[12px] font-medium text-muted">{{ category.name }}</h3>
                  <span class="font-mono text-[10px] text-faint">{{ category.models.length }}</span>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    :aria-label="`在 ${category.name} 下添加型号`"
                    class="inline-flex h-6 w-6 items-center justify-center rounded-full text-faint transition-colors hover:bg-canvas hover:text-ink"
                    @click="openModal(brand.id, category.id)"
                  >
                    <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />
                  </button>
                  <button
                    type="button"
                    :aria-label="`移除分类 ${category.name}`"
                    class="inline-flex h-6 w-6 items-center justify-center rounded-full text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                    @click="removeCategory(brand.id, category.id)"
                  >
                    <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
                  </button>
                </div>
              </div>
              <div class="mt-2 flex flex-wrap gap-1.5">
                <span
                  v-for="model in category.models"
                  :key="model.id"
                  class="inline-flex items-center gap-1 rounded-full border border-line bg-canvas/70 py-1 pl-2.5 pr-1 text-[12px] text-ink"
                >
                  {{ model.name }}
                  <button
                    type="button"
                    :aria-label="`移除${model.name}`"
                    class="inline-flex h-5 w-5 items-center justify-center rounded-full text-faint transition-colors hover:bg-rose-500/15 hover:text-danger"
                    @click="removeModel(brand.id, category.id, model.id)"
                  >
                    <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
                  </button>
                </span>
                <span v-if="category.models.length === 0" class="text-[12px] text-faint">暂未添加型号</span>
              </div>
            </div>
          </div>
        </section>
      </div>
    </template>

    <template v-else>
      <section class="admin-card overflow-hidden">
        <div class="flex flex-col gap-3 border-b border-line px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
          <div class="min-w-0">
            <h2 class="text-[15px] font-medium text-ink">电视台公用器材台账</h2>
            <p class="mt-0.5 text-[12px] text-faint">前台「器材借用」页面同步展示此列表。</p>
          </div>
          <RouterLink to="/gear" class="btn-secondary !min-h-[34px] self-start !rounded-full !px-3.5 !text-[12px] sm:self-auto">
            查看前台借用页
            <FontAwesomeIcon icon="external-link-alt" class="h-2.5 w-2.5 text-faint" />
          </RouterLink>
        </div>

        <div v-if="store.stationGear.length === 0" class="px-6 py-12 text-center">
          <p class="text-[13px] font-medium text-ink">暂未登记台内公用器材</p>
          <p class="mt-1 text-[12px] text-faint">新增器材后会同步显示在前台借用清单中。</p>
          <button type="button" class="btn-primary mt-4" @click="openCreateGear">新增公用器材</button>
        </div>

        <template v-else>
          <!-- 移动端卡片列表 -->
          <div class="divide-y divide-line md:hidden">
            <div v-for="gear in store.stationGear" :key="gear.id" class="space-y-2.5 px-4 py-4">
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0 flex-1">
                  <p class="text-[13px] font-medium text-ink">{{ gear.name }}</p>
                  <p class="mt-0.5 font-mono text-[11px] text-faint">{{ gear.category }} · 编号 {{ gear.assetCode || '-' }}</p>
                </div>
                <span class="shrink-0 rounded-full border px-2.5 py-0.5 text-[10px] font-medium" :class="GEAR_STATUS_META[gear.status]?.className">
                  {{ GEAR_STATUS_META[gear.status]?.label }}
                </span>
              </div>
              <p v-if="gear.notes" class="text-[12px] text-muted">{{ gear.notes }}</p>
              <p v-if="gear.currentBorrowerId" class="text-[12px]" style="color: var(--vue-emerald);">
                当前借用人：{{ store.members.find((m) => m.id === gear.currentBorrowerId)?.name ?? '' }}
              </p>
              <div class="flex flex-wrap items-center justify-end gap-2 pt-0.5">
                <button
                  v-if="gear.activeLoanId"
                  type="button"
                  class="btn-secondary !min-h-[32px] !px-3 !text-[12px]"
                  @click="markReturned(gear.activeLoanId)"
                >
                  标记归还
                </button>
                <button
                  type="button"
                  class="btn-secondary !min-h-[32px] !px-3 !text-[12px]"
                  @click="openEditGear(gear.id)"
                >
                  <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                  编辑
                </button>
                <button
                  type="button"
                  class="inline-flex h-8 items-center gap-1.5 rounded-[10px] border border-line bg-surface px-3 text-[12px] text-danger transition-colors hover:bg-rose-500/10"
                  @click="deleteGear(gear.id, gear.name)"
                >
                  <FontAwesomeIcon icon="trash-alt" class="h-2.5 w-2.5" />
                  删除
                </button>
              </div>
            </div>
          </div>

          <!-- 桌面端表格 -->
          <div class="hidden overflow-x-auto md:block">
            <table class="admin-table min-w-[820px]">
              <thead>
                <tr>
                  <th>器材名称</th>
                  <th>分类</th>
                  <th>资产编号</th>
                  <th>状态 / 当前借用人</th>
                  <th class="text-right">操作</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="gear in store.stationGear" :key="gear.id">
                  <td>
                    <p class="text-[13px] font-medium text-ink">{{ gear.name }}</p>
                    <p class="mt-0.5 text-[11px] text-faint">{{ gear.notes || '无备注' }}</p>
                  </td>
                  <td class="text-[12px] text-muted">{{ gear.category }}</td>
                  <td class="font-mono text-[12px] text-muted">{{ gear.assetCode || '-' }}</td>
                  <td>
                    <span class="rounded-full border px-2.5 py-0.5 text-[11px] font-medium" :class="GEAR_STATUS_META[gear.status]?.className">
                      {{ GEAR_STATUS_META[gear.status]?.label }}
                    </span>
                    <span v-if="gear.currentBorrowerId" class="ml-2 text-[12px] text-muted">
                      {{ store.members.find((m) => m.id === gear.currentBorrowerId)?.name ?? '' }}
                    </span>
                  </td>
                  <td>
                    <div class="flex items-center justify-end gap-1.5">
                      <button
                        v-if="gear.activeLoanId"
                        type="button"
                        class="btn-secondary !min-h-[30px] !rounded-full !px-3 !text-[11px]"
                        @click="markReturned(gear.activeLoanId)"
                      >
                        标记归还
                      </button>
                      <button
                        type="button"
                        class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-canvas hover:text-ink"
                        @click="openEditGear(gear.id)"
                      >
                        <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                      </button>
                      <button
                        type="button"
                        class="inline-flex h-8 w-8 items-center justify-center rounded-[10px] text-faint transition-colors hover:bg-rose-500/10 hover:text-danger"
                        @click="deleteGear(gear.id, gear.name)"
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
      </section>
    </template>

    <AppModal
      :open="modalOpen"
      :title="isCustomBrand ? '新增品牌与设备分类' : isCustomCategory ? '新增设备分类' : '添加设备型号'"
      description="支持选择已有品牌/分类，或直接自定义新增品牌与设备大类；保存后立即同步至成员设备选择列表。"
      @close="modalOpen = false"
    >
      <div class="space-y-4">
        <div class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">品牌</span>
          <AdminSelect
            v-model="brandId"
            aria-label="品牌"
            placeholder="选择品牌或自定义新品牌"
            :options="brandSelectOptions"
            @update:model-value="handleBrandChange"
          />
          <input
            v-if="isCustomBrand"
            v-model="customBrandName"
            type="text"
            maxlength="30"
            placeholder="输入新品牌名称，例如：松下 / 适马 / 罗德"
            class="field-input mt-2"
            @input="error = ''"
          />
        </div>
        <div class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">设备大类</span>
          <template v-if="isCustomBrand">
            <input
              v-model="customCategoryName"
              type="text"
              maxlength="30"
              placeholder="输入设备大类，例如：微单 / 无人机 / 镜头 / 麦克风"
              class="field-input"
              @input="error = ''"
            />
          </template>
          <template v-else>
            <AdminSelect
              v-model="categoryId"
              aria-label="设备大类"
              :disabled="!selectedBrand"
              :placeholder="selectedBrand ? '选择设备大类或自定义新分类' : '请先选择品牌'"
              :options="categorySelectOptions"
              @update:model-value="handleCategoryChange"
            />
            <input
              v-if="categoryId === CUSTOM_OPTION"
              v-model="customCategoryName"
              type="text"
              maxlength="30"
              placeholder="输入新设备大类，例如：无人机 / 镜头 / 麦克风 / 图传"
              class="field-input mt-2"
              @input="error = ''"
            />
          </template>
        </div>
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">
            型号名称{{ isCustomCategory ? '（选填，可仅创建分类）' : '' }}
          </span>
          <input v-model="modelName" type="text" maxlength="50" placeholder="例如：Mavic 4 Pro" class="field-input" @input="error = ''" />
        </label>
        <p v-if="error" class="text-[12px] text-danger">{{ error }}</p>
        <div class="flex justify-end gap-2.5 border-t border-line pt-4">
          <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
          <AdminActionButton
            :state="catalogSaveState"
            :label="modelName.trim() ? '保存并添加' : '创建分类'"
            loading-label="保存中…"
            success-label="已保存"
            error-label="保存失败"
            @click="handleSubmit"
          />
        </div>
      </div>
    </AppModal>

    <AppModal
      :open="gearModalOpen"
      :title="editingGearId ? '编辑公用器材' : '新增公用器材'"
      description="配置电视台公用器材信息与在库状态。"
      @close="gearModalOpen = false"
    >
      <form class="space-y-4" @submit.prevent="saveGear">
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">器材名称</span>
          <input v-model="gearForm.name" type="text" maxlength="60" placeholder="例如：Sony FX30 电影机套机" class="field-input" />
        </label>
        <div class="grid gap-4 sm:grid-cols-2">
          <div class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">分类</span>
            <AdminSelect
              v-model="gearForm.category"
              aria-label="分类"
              :options="GEAR_CATEGORIES.map((cat) => ({ value: cat, label: cat }))"
            />
          </div>
          <label class="block">
            <span class="mb-1.5 block text-[12px] font-medium text-muted">资产编号（选填）</span>
            <input v-model="gearForm.assetCode" type="text" maxlength="30" placeholder="如 YMTV-CAM-02" class="field-input font-mono" />
          </label>
        </div>
        <div class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">状态</span>
          <AdminSelect
            v-model="gearForm.status"
            aria-label="状态"
            :options="[
              { value: 'available', label: '在库可借' },
              { value: 'borrowed', label: '已借出' },
              { value: 'maintenance', label: '维护中' }
            ]"
          />
        </div>
        <label class="block">
          <span class="mb-1.5 block text-[12px] font-medium text-muted">配件与使用说明</span>
          <textarea v-model="gearForm.notes" rows="3" maxlength="200" placeholder="例如：含两块电池、充电器及原装兔笼" class="field-input resize-none py-2" />
        </label>
        <p v-if="gearError" class="text-[12px] text-danger">{{ gearError }}</p>
        <div class="flex justify-end gap-2.5 border-t border-line pt-4">
          <button type="button" class="btn-secondary" @click="gearModalOpen = false">取消</button>
          <AdminActionButton
            type="submit"
            :state="gearSaveState"
            label="保存器材"
            loading-label="保存中…"
            success-label="已保存"
            error-label="保存失败"
          />
        </div>
      </form>
    </AppModal>
  </div>
</template>
