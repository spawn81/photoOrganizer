<script setup lang="ts">
import type { FolderInfo, PlanOptions } from '../bindings'
import { useT, type Lang } from '../composables/useT'
import BaseButton from './BaseButton.vue'
import BaseCheckbox from './BaseCheckbox.vue'
import BaseRadioGroup from './BaseRadioGroup.vue'
import FilterGroup from './FilterGroup.vue'
import FolderField from './FolderField.vue'
import LanguageSelect from './LanguageSelect.vue'
import LayoutPicker from './LayoutPicker.vue'

const props = defineProps<{
  source: FolderInfo | null
  dest: FolderInfo | null
  modelValue: PlanOptions
  /** Durante scansione o esecuzione la configurazione non si modifica (R8.5). */
  disabled?: boolean
  lang: Lang
}>()
const emit = defineEmits<{
  'update:modelValue': [value: PlanOptions]
  'update:lang': [value: Lang]
  pickSource: []
  pickDest: []
  resetDest: []
  openSettings: []
}>()

const { t } = useT()

function patch(p: Partial<PlanOptions>) {
  emit('update:modelValue', { ...props.modelValue, ...p })
}
</script>

<template>
  <div class="flex flex-col">
    <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-2">
      <LanguageSelect
        :model-value="lang"
        :label="t('settings.uiLanguage')"
        :names="{ it: t('language.it'), cs: t('language.cs') }"
        @update:model-value="emit('update:lang', $event)"
      />
      <BaseButton variant="ghost" @click="emit('openSettings')">{{
        t('settings.open')
      }}</BaseButton>
    </div>

    <section class="flex flex-col gap-3 border-b border-line p-3" :aria-label="t('folder.title')">
      <h2 class="caps m-0">{{ t('folder.title') }}</h2>
      <FolderField
        :label="t('folder.title')"
        :folder="source"
        :empty-text="t('folder.none')"
        :action-label="source ? t('folder.change') : t('folder.choose')"
        :disabled="disabled"
        @pick="emit('pickSource')"
      />
      <FolderField
        :label="t('folder.destTitle')"
        :folder="dest"
        :empty-text="t('folder.destSame')"
        :action-label="t('folder.destChoose')"
        :reset-label="t('folder.destReset')"
        :disabled="disabled"
        @pick="emit('pickDest')"
        @reset="emit('resetDest')"
      />
    </section>

    <section class="flex flex-col gap-3 border-b border-line p-3" :aria-label="t('filters.title')">
      <h2 class="caps m-0">{{ t('filters.title') }}</h2>
      <FilterGroup
        :model-value="modelValue.filters"
        :disabled="disabled"
        @update:model-value="patch({ filters: $event })"
      />
    </section>

    <section class="flex flex-col gap-3 border-b border-line p-3">
      <LayoutPicker
        :model-value="modelValue.layout"
        :folder-lang="modelValue.folder_lang"
        :disabled="disabled"
        @update:model-value="patch({ layout: $event })"
      />
    </section>

    <section class="flex flex-col gap-3 border-b border-line p-3" :aria-label="t('mode.title')">
      <BaseRadioGroup
        :model-value="modelValue.mode"
        :legend="t('mode.title')"
        :disabled="disabled"
        :options="[
          { value: 'Move', label: t('mode.move'), description: t('mode.moveDesc') },
          { value: 'Copy', label: t('mode.copy'), description: t('mode.copyDesc') },
        ]"
        @update:model-value="patch({ mode: $event })"
      />
      <BaseCheckbox
        :model-value="modelValue.recursive"
        :label="t('mode.recursive')"
        :disabled="disabled"
        @update:model-value="patch({ recursive: $event })"
      />
      <BaseCheckbox
        :model-value="modelValue.mtime_fallback"
        :label="t('mode.mtime')"
        :description="t('mode.mtimeDesc')"
        :disabled="disabled"
        @update:model-value="patch({ mtime_fallback: $event })"
      />
    </section>

    <section class="flex flex-col gap-3 p-3">
      <BaseRadioGroup
        :model-value="modelValue.conflict"
        :legend="t('conflict.title')"
        :disabled="disabled"
        :options="[
          { value: 'Rename', label: t('conflict.rename') },
          { value: 'Skip', label: t('conflict.skip') },
        ]"
        @update:model-value="patch({ conflict: $event })"
      />
      <p class="m-0 text-table text-text-2">{{ t('conflict.note') }}</p>
    </section>
  </div>
</template>
