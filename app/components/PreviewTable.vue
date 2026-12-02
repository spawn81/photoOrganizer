<script setup lang="ts">
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, onScopeDispose, ref, useId, watchEffect } from 'vue'
import type { PlanStatus, SortKey } from '../bindings'
import type { PlanTable } from '../composables/usePlanTable'
import { useT } from '../composables/useT'
import { COLUMNS, clampWidth, type ColumnDef } from '../utils/columns'
import { ALL_STATUSES, sourceKey, statusKey } from '../utils/labels'
import BaseButton from './BaseButton.vue'
import BaseField from './BaseField.vue'
import BaseSelect from './BaseSelect.vue'
import DestTree from './DestTree.vue'
import StatusCell from './StatusCell.vue'

const props = defineProps<{
  table: PlanTable
  /** Durante l'esecuzione la tabella si legge ma non si modifica. */
  readOnly?: boolean
}>()

const { t, date } = useT()
const uid = useId()

const ROW_HEIGHT = 28
const HEADER_HEIGHT = 28

const scroller = ref<HTMLElement | null>(null)
const showTree = ref(false)
const gridFocused = ref(false)

// ------------------------------------------------------------ colonne

const widths = ref(COLUMNS.map((c) => c.initial))
const template = computed(() => widths.value.map((w) => `${w}px`).join(' '))
const totalWidth = computed(() => widths.value.reduce((a, b) => a + b, 0))

const SORT_KEYS: Partial<Record<ColumnDef['key'], SortKey>> = {
  name: 'Name',
  date: 'Date',
  source: 'DateSource',
  dest: 'Dest',
  status: 'Status',
}

const columnLabels = computed<Record<ColumnDef['key'], string>>(() => ({
  include: t('table.included'),
  name: t('table.file'),
  date: t('table.date'),
  source: t('table.source'),
  dest: t('table.dest'),
  status: t('table.status'),
}))

function ariaSort(key: ColumnDef['key']): 'ascending' | 'descending' | 'none' | undefined {
  const sortKey = SORT_KEYS[key]
  if (!sortKey) return undefined
  if (props.table.sort.value !== sortKey) return 'none'
  return props.table.dir.value === 'Asc' ? 'ascending' : 'descending'
}

function setWidth(index: number, width: number) {
  const next = [...widths.value]
  next[index] = clampWidth(COLUMNS[index]!, width)
  widths.value = next
}

let stopDrag: (() => void) | undefined
function startResize(index: number, e: PointerEvent) {
  e.preventDefault()
  const startX = e.clientX
  const startWidth = widths.value[index]!
  const move = (ev: PointerEvent) => setWidth(index, startWidth + ev.clientX - startX)
  const up = () => stopDrag?.()
  stopDrag = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    stopDrag = undefined
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}
onScopeDispose(() => stopDrag?.())

function onResizeKey(index: number, e: KeyboardEvent) {
  const step = e.shiftKey ? 32 : 8
  if (e.key === 'ArrowLeft') setWidth(index, widths.value[index]! - step)
  else if (e.key === 'ArrowRight') setWidth(index, widths.value[index]! + step)
  else return
  e.preventDefault()
}

// ------------------------------------------------------- virtualizzazione

const virtualizer = useVirtualizer(
  computed(() => ({
    count: props.table.total.value,
    getScrollElement: () => scroller.value,
    estimateSize: () => ROW_HEIGHT,
    overscan: 20,
    scrollMargin: HEADER_HEIGHT,
  })),
)

const virtualRows = computed(() => virtualizer.value.getVirtualItems())
const totalSize = computed(() => virtualizer.value.getTotalSize())

// Le righe visibili chiedono a Rust le pagine che mancano.
watchEffect(() => {
  for (const v of virtualRows.value) props.table.rowAt(v.index)
})

function rowId(index: number) {
  return `${uid}-row-${index}`
}

const activeId = computed(() =>
  props.table.total.value > 0 ? rowId(props.table.activeIndex.value) : undefined,
)

// -------------------------------------------------------------- tastiera

function visibleCount() {
  return Math.max(1, Math.floor((scroller.value?.clientHeight ?? 280) / ROW_HEIGHT) - 1)
}

function moveTo(index: number, e: KeyboardEvent) {
  const total = props.table.total.value
  if (total === 0) return
  const next = Math.min(Math.max(0, index), total - 1)
  if (e.shiftKey) void props.table.select(next, { range: true })
  else props.table.setActive(next)
  virtualizer.value.scrollToIndex(next, { align: 'auto' })
  e.preventDefault()
}

function onKeydown(e: KeyboardEvent) {
  const i = props.table.activeIndex.value
  switch (e.key) {
    case 'ArrowDown':
      return moveTo(i + 1, e)
    case 'ArrowUp':
      return moveTo(i - 1, e)
    case 'PageDown':
      return moveTo(i + visibleCount(), e)
    case 'PageUp':
      return moveTo(i - visibleCount(), e)
    case 'Home':
      return moveTo(0, e)
    case 'End':
      return moveTo(props.table.total.value - 1, e)
    case ' ': {
      e.preventDefault()
      const row = props.table.rowAt(i)
      if (row && !props.readOnly) void props.table.toggleRow(row)
      return
    }
  }
}

function onRowClick(index: number, e: MouseEvent) {
  scroller.value?.focus()
  void props.table.select(index, { toggle: e.ctrlKey || e.metaKey, range: e.shiftKey })
}

// ------------------------------------------------------------ presentazione

const statusOptions = computed(() => [
  { value: null as PlanStatus | null, label: t('table.allStatuses') },
  ...ALL_STATUSES.map((s) => ({ value: s as PlanStatus | null, label: t(statusKey(s)) })),
])

const searchText = computed({
  get: () => props.table.text.value,
  set: (v: string) => props.table.setText(v),
})

function includedLabel(name: string) {
  return `${t('table.included')}: ${name}`
}
</script>

<template>
  <div class="flex h-full min-h-0 min-w-0 flex-col">
    <!-- Barra strumenti -->
    <div class="flex flex-wrap items-end gap-3 border-b border-line bg-surface px-3 py-2">
      <div class="w-44">
        <BaseSelect
          :model-value="table.status.value"
          :label="t('table.statusFilter')"
          hide-label
          :options="statusOptions"
          @update:model-value="table.setStatus($event)"
        />
      </div>
      <div class="w-56">
        <BaseField
          v-model="searchText"
          :label="t('table.search')"
          hide-label
          :placeholder="t('table.search')"
        />
      </div>
      <div class="flex gap-2">
        <BaseButton
          :disabled="readOnly || !table.canBulk.value"
          @click="table.excludeSelectionOrMatching(true)"
        >
          {{ t('table.excludeSelected') }}
        </BaseButton>
        <BaseButton
          :disabled="readOnly || !table.canBulk.value"
          @click="table.excludeSelectionOrMatching(false)"
        >
          {{ t('table.includeSelected') }}
        </BaseButton>
      </div>
      <p class="tabular m-0 ml-auto self-center text-table text-text-2">
        {{ t('table.rowCount', { count: table.total.value }) }}
      </p>
      <BaseButton
        variant="ghost"
        :aria-expanded="showTree"
        :aria-controls="`${uid}-tree`"
        @click="showTree = !showTree"
      >
        {{ t('tree.title') }}
      </BaseButton>
    </div>

    <div class="flex min-h-0 flex-1">
      <!-- Griglia -->
      <div class="relative min-w-0 flex-1">
        <div
          ref="scroller"
          role="grid"
          tabindex="0"
          :aria-label="t('table.label')"
          :aria-rowcount="table.total.value + 1"
          :aria-colcount="COLUMNS.length"
          :aria-activedescendant="activeId"
          aria-multiselectable="true"
          :aria-readonly="readOnly ? 'true' : undefined"
          class="absolute inset-0 overflow-auto bg-surface focus-visible:outline-offset-[-2px]"
          data-selectable
          @keydown="onKeydown"
          @focus="gridFocused = true"
          @blur="gridFocused = false"
        >
          <div :style="{ width: `${totalWidth}px`, minWidth: '100%' }">
            <!-- Intestazione fissa in alto -->
            <div
              role="row"
              aria-rowindex="1"
              class="sticky top-0 z-10 grid border-b border-line bg-surface-2 text-table font-semibold"
              :style="{ gridTemplateColumns: template, height: `${HEADER_HEIGHT}px` }"
            >
              <div
                v-for="(col, i) in COLUMNS"
                :key="col.key"
                role="columnheader"
                :aria-sort="ariaSort(col.key)"
                class="relative flex min-w-0 items-center px-2"
              >
                <button
                  v-if="SORT_KEYS[col.key]"
                  type="button"
                  class="flex min-w-0 items-center gap-1 rounded-1 text-left"
                  @click="table.setSort(SORT_KEYS[col.key]!)"
                >
                  <span class="truncate">{{ columnLabels[col.key] }}</span>
                  <svg
                    v-if="ariaSort(col.key) !== 'none'"
                    viewBox="0 0 8 8"
                    width="8"
                    height="8"
                    aria-hidden="true"
                    class="shrink-0"
                  >
                    <path
                      :d="ariaSort(col.key) === 'ascending' ? 'M4 1 7 6H1Z' : 'M4 7 1 2h6Z'"
                      fill="currentColor"
                    />
                  </svg>
                </button>
                <span v-else class="sr-only">{{ columnLabels[col.key] }}</span>
                <span
                  v-if="!col.fixed"
                  role="separator"
                  aria-orientation="vertical"
                  tabindex="0"
                  :aria-label="t('table.resizeColumn', { name: columnLabels[col.key] })"
                  :aria-valuenow="widths[i]"
                  :aria-valuemin="col.min"
                  class="absolute inset-y-0 right-0 w-1.5 cursor-col-resize hover:bg-accent"
                  @pointerdown="startResize(i, $event)"
                  @keydown="onResizeKey(i, $event)"
                />
              </div>
            </div>

            <!-- Righe virtualizzate -->
            <div class="relative" :style="{ height: `${totalSize}px` }">
              <p
                v-if="table.loaded.value && table.total.value === 0"
                class="m-0 p-4 text-body text-text-2"
              >
                {{ t('table.empty') }}
              </p>
              <div
                v-for="v in virtualRows"
                :id="rowId(v.index)"
                :key="v.index"
                role="row"
                :aria-rowindex="v.index + 2"
                :aria-selected="
                  table.rowAt(v.index) ? table.selection.value.has(table.rowAt(v.index)!.id) : false
                "
                :data-index="v.index"
                :class="[
                  'absolute left-0 grid w-full items-center border-b border-line text-table',
                  table.rowAt(v.index) && table.selection.value.has(table.rowAt(v.index)!.id)
                    ? 'bg-accent-soft shadow-[inset_2px_0_0_var(--accent)]'
                    : 'hover:bg-surface-2',
                  gridFocused && v.index === table.activeIndex.value
                    ? 'outline-2 -outline-offset-2 outline-focus'
                    : '',
                  table.rowAt(v.index)?.excluded ? 'text-text-2' : '',
                ]"
                :style="{
                  height: `${ROW_HEIGHT}px`,
                  transform: `translateY(${v.start - HEADER_HEIGHT}px)`,
                  gridTemplateColumns: template,
                }"
                @click="onRowClick(v.index, $event)"
              >
                <template v-if="table.rowAt(v.index)">
                  <div role="gridcell" class="flex items-center justify-center">
                    <input
                      type="checkbox"
                      class="size-4 accent-accent disabled:cursor-not-allowed disabled:opacity-50"
                      :checked="
                        table.isActionable(table.rowAt(v.index)) && !table.rowAt(v.index)!.excluded
                      "
                      :disabled="readOnly || !table.isActionable(table.rowAt(v.index))"
                      :aria-label="includedLabel(table.rowAt(v.index)!.name)"
                      tabindex="-1"
                      @click.stop
                      @change="table.toggleRow(table.rowAt(v.index)!)"
                    />
                  </div>
                  <div role="gridcell" class="truncate px-2" :title="table.rowAt(v.index)!.name">
                    {{ table.rowAt(v.index)!.name }}
                  </div>
                  <div role="gridcell" class="tabular truncate px-2">
                    {{
                      table.rowAt(v.index)!.date
                        ? date(table.rowAt(v.index)!.date!.date)
                        : t('table.noDate')
                    }}
                  </div>
                  <div role="gridcell" class="truncate px-2 text-text-2">
                    {{
                      table.rowAt(v.index)!.date
                        ? t(sourceKey(table.rowAt(v.index)!.date!.source))
                        : ''
                    }}
                  </div>
                  <div
                    role="gridcell"
                    class="truncate px-2"
                    :title="table.rowAt(v.index)!.dest_rel ?? ''"
                  >
                    {{ table.rowAt(v.index)!.dest_rel ?? t('table.noDate') }}
                  </div>
                  <div role="gridcell" class="truncate px-2">
                    <StatusCell
                      :status="table.rowAt(v.index)!.status"
                      :label="t(statusKey(table.rowAt(v.index)!.status))"
                    />
                  </div>
                </template>
                <template v-else>
                  <div role="gridcell" />
                  <div role="gridcell" class="px-2 text-text-2" aria-busy="true">…</div>
                </template>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Albero della destinazione -->
      <aside
        v-if="showTree"
        :id="`${uid}-tree`"
        class="flex w-56 shrink-0 flex-col border-l border-line bg-surface"
      >
        <DestTree
          :folders="table.folders.value"
          :title="t('tree.label')"
          :empty-text="t('tree.empty')"
        />
      </aside>
    </div>
  </div>
</template>
