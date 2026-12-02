<script setup lang="ts">
import { computed } from 'vue'
import type { FolderLang, Layout } from '../bindings'
import { useT } from '../composables/useT'
import { layoutExample } from '../utils/config'
import BaseRadioGroup from './BaseRadioGroup.vue'

const props = defineProps<{ modelValue: Layout; folderLang: FolderLang; disabled?: boolean }>()
defineEmits<{ 'update:modelValue': [value: Layout] }>()

const { t } = useT()

const LAYOUTS: Array<{ value: Layout; key: string }> = [
  { value: 'YearMonth', key: 'layout.yearMonth' },
  { value: 'YearMonthNamed', key: 'layout.yearMonthNamed' },
  { value: 'YearYm', key: 'layout.yearYm' },
  { value: 'YearYmd', key: 'layout.yearYmd' },
]

// L'esempio mostra la cartella vera: cambia con la lingua dei nomi delle cartelle.
const options = computed(() =>
  LAYOUTS.map((l) => ({
    value: l.value,
    label: t(l.key),
    description: t('layout.example', { path: layoutExample(l.value, props.folderLang) }),
  })),
)
</script>

<template>
  <BaseRadioGroup
    :model-value="modelValue"
    :legend="t('layout.title')"
    :options="options"
    :disabled="disabled"
    @update:model-value="$emit('update:modelValue', $event)"
  />
</template>
