<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePageMeta } from '../../composables/usePageMeta'
import { useAppStore } from '../../stores/app'
import AdminPageHeader from '../../components/admin/AdminPageHeader.vue'
import AppModal from '../../components/AppModal.vue'
import { GEAR_CATEGORIES, GEAR_STATUS_META } from '../../lib/constants'
import type { EquipmentBrand, GearStatus } from '../../types'

usePageMeta(
  '设备管理',
  '维护育明电视台 YMTV 成员设备目录与台内公用器材资产。'
)

const store = useAppStore()
const activeTab = ref<'catalog' | 'station'>('catalog')

// Equipment catalog modal state
const modalOpen = ref(false)
const brandId = ref('')
const categoryId = ref('')
const modelName = ref('')
const error = ref('')
const saving = ref(false)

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
const gearSaving = ref(false)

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
const selectedBrand = computed(() => store.equipmentBrands.find((brand) => brand.id === brandId.value))
const selectedCategory = computed(() =>
  selectedBrand.value?.categories.find((category) => category.id === categoryId.value)
)

function openModal(presetBrand = '', presetCategory = '') {
  brandId.value = presetBrand
  categoryId.value = presetCategory
  modelName.value = ''
  error.value = ''
  modalOpen.value = true
}

async function handleSubmit() {
  if (!brandId.value || !categoryId.value) {
    error.value = '请选择品牌与设备大类。'
    return
  }
  if (!modelName.value.trim()) {
    error.value = '请填写设备型号名称。'
    return
  }
  if (selectedCategory.value?.models.some((model) => model.name === modelName.value.trim())) {
    error.value = '该设备大类下已存在同名型号。'
    return
  }
  const next: EquipmentBrand[] = store.equipmentBrands.map((brand) =>
    brand.id !== brandId.value
      ? brand
      : {
          ...brand,
          categories: brand.categories.map((category) =>
            category.id !== categoryId.value
              ? category
              : {
                  ...category,
                  models: [
                    ...category.models,
                    {
                      id: `model-${crypto.randomUUID()}`,
                      name: modelName.value.trim()
                    }
                  ]
                }
          )
        }
  )
  saving.value = true
  try {
    await store.updateEquipmentCatalog(next)
    modalOpen.value = false
  } catch (caught) {
    error.value = caught instanceof Error ? caught.message : '型号添加失败。'
  } finally {
    saving.value = false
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
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '型号移除失败。')
  }
}

function openCreateGear() {
  editingGearId.value = null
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
  gearSaving.value = true
  gearError.value = ''
  try {
    if (editingGearId.value) {
      await store.updateStationGear(editingGearId.value, {
        name: gearForm.value.name.trim(),
        category: gearForm.value.category,
        assetCode: gearForm.value.assetCode.trim(),
        status: gearForm.value.status,
        notes: gearForm.value.notes.trim()
      })
    } else {
      await store.createStationGear({
        name: gearForm.value.name.trim(),
        category: gearForm.value.category,
        assetCode: gearForm.value.assetCode.trim(),
        status: gearForm.value.status,
        notes: gearForm.value.notes.trim()
      })
    }
    gearModalOpen.value = false
  } catch (caught) {
    gearError.value = caught instanceof Error ? caught.message : '保存失败。'
  } finally {
    gearSaving.value = false
  }
}

async function deleteGear(gearId: string, name: string) {
  if (!window.confirm(`确认删除台内器材「${name}」及其借用记录吗？`)) return
  try {
    await store.deleteStationGear(gearId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '删除失败。')
  }
}

async function markReturned(loanId: string) {
  if (!window.confirm('确认将该器材标记为已归还入库吗？')) return
  try {
    await store.returnGearLoan(loanId)
  } catch (caught) {
    window.alert(caught instanceof Error ? caught.message : '操作失败。')
  }
}
</script>

<template>
  <div>
    <AdminPageHeader
      eyebrow="EQUIPMENT & GEAR ROOM"
      title="设备管理"
      description="维护成员可选个人设备目录，以及电视台公用器材资产与借还状态。"
    >
      <template #actions>
        <button v-if="activeTab === 'catalog'" type="button" class="btn-primary" @click="openModal()">
          <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />添加设备型号
        </button>
        <button v-else type="button" class="btn-primary" @click="openCreateGear">
          <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />新增公用器材
        </button>
      </template>
    </AdminPageHeader>

    <div class="mb-5 grid grid-cols-2 gap-1 rounded-card border border-line/80 bg-surface p-1.5 shadow-soft sm:inline-flex sm:items-center">
      <button
        type="button"
        class="inline-flex items-center justify-center gap-1.5 rounded-button px-3 py-2 text-[12px] font-medium transition duration-250 sm:px-4"
        :class="activeTab === 'catalog' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:bg-mist hover:text-pujiang'"
        @click="activeTab = 'catalog'"
      >
        <FontAwesomeIcon icon="camera" class="h-3 w-3 shrink-0" />
        <span class="truncate">个人设备（{{ totalModels }}）</span>
      </button>
      <button
        type="button"
        class="inline-flex items-center justify-center gap-1.5 rounded-button px-3 py-2 text-[12px] font-medium transition duration-250 sm:px-4"
        :class="activeTab === 'station' ? 'bg-pujiang text-white shadow-soft' : 'text-muted hover:bg-mist hover:text-pujiang'"
        @click="activeTab = 'station'"
      >
        <FontAwesomeIcon icon="toolbox" class="h-3 w-3 shrink-0" />
        <span class="truncate">公用器材（{{ store.stationGear.length }}）</span>
      </button>
    </div>

    <template v-if="activeTab === 'catalog'">
      <div class="mb-5 grid grid-cols-3 gap-2.5 sm:gap-3">
        <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">品牌收录</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ store.equipmentBrands.length }}</p></div>
        <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">设备大类</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ totalCategories }}</p></div>
        <div class="rounded-card border border-line/80 bg-surface px-3.5 py-3 shadow-soft sm:px-4 sm:py-3.5"><p class="text-[11px] text-faint">具体型号</p><p class="mt-2 text-xl font-semibold tabular-nums text-ink">{{ totalModels }}</p></div>
      </div>

      <div class="grid gap-4 xl:grid-cols-2">
        <section v-for="brand in store.equipmentBrands" :key="brand.id" class="min-w-0 rounded-card border border-line/80 bg-surface p-4 shadow-soft sm:p-5">
          <div class="flex items-center justify-between gap-3 border-b border-line/80 pb-4">
            <div class="flex min-w-0 items-center gap-3">
              <span class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-button bg-mist text-pujiang"><FontAwesomeIcon icon="camera" class="h-3.5 w-3.5" /></span>
              <div class="min-w-0">
                <h2 class="truncate text-sm font-semibold text-ink">{{ brand.name }}</h2>
                <p class="mt-0.5 text-[11px] text-faint">{{ brand.categories.length }} 个大类 · {{ brand.categories.reduce((total, category) => total + category.models.length, 0) }} 个型号</p>
              </div>
            </div>
            <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-button border border-line px-2.5 py-1.5 text-[11px] text-muted hover:border-pujiang/30 hover:text-pujiang" @click="openModal(brand.id, brand.categories[0]?.id)">
              <FontAwesomeIcon icon="plus" class="h-2.5 w-2.5" />添加
            </button>
          </div>
          <div class="mt-4 space-y-4">
            <div v-for="category in brand.categories" :key="category.id">
              <div class="flex items-center justify-between gap-2">
                <h3 class="text-[12px] font-medium text-muted">{{ category.name }}</h3>
                <span class="text-[10px] text-faint">{{ category.models.length }} 个型号</span>
              </div>
              <div class="mt-2 flex flex-wrap gap-1.5">
                <span v-for="model in category.models" :key="model.id" class="group inline-flex items-center gap-1.5 rounded-label border border-line bg-canvas/60 py-1 pl-2.5 pr-1 text-[11px] text-muted">
                  {{ model.name }}
                  <button type="button" :aria-label="`移除${model.name}`" class="inline-flex h-5 w-5 items-center justify-center rounded-full text-faint hover:bg-blush hover:text-danger" @click="removeModel(brand.id, category.id, model.id)">
                    <FontAwesomeIcon icon="times" class="h-2.5 w-2.5" />
                  </button>
                </span>
                <span v-if="category.models.length === 0" class="text-[11px] text-faint">暂未添加型号</span>
              </div>
            </div>
          </div>
        </section>
      </div>
    </template>

    <template v-else>
      <section class="overflow-hidden rounded-card border border-line/80 bg-surface shadow-soft">
        <div class="flex flex-col gap-3 border-b border-line/80 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
          <div class="min-w-0">
            <h2 class="text-sm font-semibold text-ink">电视台公用器材台账</h2>
            <p class="mt-0.5 text-[11px] text-faint">前台「器材借用」页面同步展示此列表。</p>
          </div>
          <RouterLink to="/gear" class="btn-secondary self-start py-1.5 text-[11px] sm:self-auto">查看前台借用页</RouterLink>
        </div>

        <div v-if="store.stationGear.length === 0" class="px-4 py-12 text-center sm:px-6">
          <p class="text-xs font-medium text-muted">暂未登记台内公用器材</p>
          <p class="mt-1 text-[11px] text-faint">新增器材后会同步显示在前台借用清单中。</p>
          <button type="button" class="btn-primary mt-4" @click="openCreateGear">新增公用器材</button>
        </div>

        <template v-else>
          <!-- 移动端卡片列表 -->
          <div class="divide-y divide-line/70 md:hidden">
            <div v-for="gear in store.stationGear" :key="gear.id" class="space-y-2.5 px-4 py-4">
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0 flex-1">
                  <p class="text-[13px] font-semibold text-ink">{{ gear.name }}</p>
                  <p class="mt-0.5 text-[11px] text-faint">{{ gear.category }} · 编号 {{ gear.assetCode || '-' }}</p>
                </div>
                <span class="shrink-0 rounded-full border px-2.5 py-0.5 text-[10px] font-medium" :class="GEAR_STATUS_META[gear.status]?.className">
                  {{ GEAR_STATUS_META[gear.status]?.label }}
                </span>
              </div>
              <p v-if="gear.notes" class="text-[11px] text-muted">{{ gear.notes }}</p>
              <p v-if="gear.currentBorrowerId" class="text-[11px] text-pujiang">
                当前借用人：{{ store.members.find((m) => m.id === gear.currentBorrowerId)?.name ?? '' }}
              </p>
              <div class="flex flex-wrap items-center justify-end gap-2 pt-0.5">
                <button
                  v-if="gear.activeLoanId"
                  type="button"
                  class="inline-flex h-8 items-center rounded-button border border-line bg-surface px-3 text-[11px] text-pujiang hover:bg-mist"
                  @click="markReturned(gear.activeLoanId)"
                >
                  标记归还
                </button>
                <button
                  type="button"
                  class="inline-flex h-8 items-center gap-1.5 rounded-button border border-line bg-surface px-3 text-[11px] text-muted hover:border-pujiang/30 hover:text-pujiang"
                  @click="openEditGear(gear.id)"
                >
                  <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                  编辑
                </button>
                <button
                  type="button"
                  class="inline-flex h-8 items-center gap-1.5 rounded-button border border-line bg-surface px-3 text-[11px] text-danger hover:bg-blush"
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
                    <p class="text-xs font-medium text-ink">{{ gear.name }}</p>
                    <p class="mt-0.5 text-[10px] text-faint">{{ gear.notes || '无备注' }}</p>
                  </td>
                  <td class="text-xs text-muted">{{ gear.category }}</td>
                  <td class="font-mono text-[11px] text-muted">{{ gear.assetCode || '-' }}</td>
                  <td>
                    <span class="rounded-full border px-2.5 py-0.5 text-[10px] font-medium" :class="GEAR_STATUS_META[gear.status]?.className">
                      {{ GEAR_STATUS_META[gear.status]?.label }}
                    </span>
                    <span v-if="gear.currentBorrowerId" class="ml-2 text-[11px] text-muted">
                      {{ store.members.find((m) => m.id === gear.currentBorrowerId)?.name ?? '' }}
                    </span>
                  </td>
                  <td>
                    <div class="flex items-center justify-end gap-1.5">
                      <button
                        v-if="gear.activeLoanId"
                        type="button"
                        class="rounded-button border border-line bg-surface px-2.5 py-1.5 text-[10px] text-pujiang hover:bg-mist"
                        @click="markReturned(gear.activeLoanId)"
                      >
                        标记归还
                      </button>
                      <button type="button" class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-mist hover:text-pujiang" @click="openEditGear(gear.id)">
                        <FontAwesomeIcon icon="pen" class="h-2.5 w-2.5" />
                      </button>
                      <button type="button" class="inline-flex h-8 w-8 items-center justify-center rounded-button text-faint hover:bg-blush hover:text-danger" @click="deleteGear(gear.id, gear.name)">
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

    <AppModal :open="modalOpen" title="添加设备型号" description="型号添加后会立即出现在成员个人主页的设备选择列表中。" @close="modalOpen = false">
      <div class="space-y-4">
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">品牌</span>
          <select v-model="brandId" aria-label="品牌" class="field-input" @change="categoryId = ''; error = ''">
            <option value="">选择品牌</option>
            <option v-for="brand in store.equipmentBrands" :key="brand.id" :value="brand.id">{{ brand.name }}</option>
          </select>
        </label>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">设备大类</span>
          <select v-model="categoryId" :disabled="!selectedBrand" aria-label="设备大类" class="field-input" @change="error = ''">
            <option value="">{{ selectedBrand ? '选择设备大类' : '请先选择品牌' }}</option>
            <option v-for="category in selectedBrand?.categories ?? []" :key="category.id" :value="category.id">{{ category.name }}</option>
          </select>
        </label>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">型号名称</span>
          <input v-model="modelName" type="text" maxlength="50" placeholder="例如：Mavic 4 Pro" class="field-input" @input="error = ''" />
        </label>
        <p v-if="error" class="text-xs text-danger">{{ error }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="modalOpen = false">取消</button>
          <button type="button" class="btn-primary" :disabled="saving" @click="handleSubmit">{{ saving ? '保存中…' : '添加型号' }}</button>
        </div>
      </div>
    </AppModal>

    <AppModal :open="gearModalOpen" :title="editingGearId ? '编辑公用器材' : '新增公用器材'" description="配置电视台公用器材信息与在库状态。" @close="gearModalOpen = false">
      <form class="space-y-4" @submit.prevent="saveGear">
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">器材名称</span>
          <input v-model="gearForm.name" type="text" maxlength="60" placeholder="例如：Sony FX30 电影机套机" class="field-input" />
        </label>
        <div class="grid gap-4 sm:grid-cols-2">
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">分类</span>
            <select v-model="gearForm.category" class="field-input">
              <option v-for="cat in GEAR_CATEGORIES" :key="cat" :value="cat">{{ cat }}</option>
            </select>
          </label>
          <label class="block">
            <span class="mb-2 block text-xs font-medium text-ink">资产编号（选填）</span>
            <input v-model="gearForm.assetCode" type="text" maxlength="30" placeholder="如 YMTV-CAM-02" class="field-input" />
          </label>
        </div>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">状态</span>
          <select v-model="gearForm.status" class="field-input">
            <option value="available">在库可借</option>
            <option value="borrowed">已借出</option>
            <option value="maintenance">维护中</option>
          </select>
        </label>
        <label class="block">
          <span class="mb-2 block text-xs font-medium text-ink">配件与使用说明</span>
          <textarea v-model="gearForm.notes" rows="3" maxlength="200" placeholder="例如：含两块电池、充电器及原装兔笼" class="field-input resize-none" />
        </label>
        <p v-if="gearError" class="text-xs text-danger">{{ gearError }}</p>
        <div class="flex justify-end gap-3 border-t border-line/80 pt-4">
          <button type="button" class="btn-secondary" @click="gearModalOpen = false">取消</button>
          <button type="submit" class="btn-primary" :disabled="gearSaving">{{ gearSaving ? '保存中…' : '保存器材' }}</button>
        </div>
      </form>
    </AppModal>
  </div>
</template>
