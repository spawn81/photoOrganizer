<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Filters, KindFilter } from '../bindings'
import { useT } from '../composables/useT'
import { formatExtensions, parseExtensions, parseYear } from '../utils/config'
import BaseField from './BaseField.vue'
import BaseSelect from './BaseSelect.vue'

const props = defineProps<{ modelValue: Filters; disabled?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [value: Filters] }>()

const { t } = useT()

// Il testo dei campi è locale: se si riformattasse a ogni tasto il cursore salterebbe.
const yearText = ref(props.modelValue.year === null ? '' : String(props.modelValue.year))
const imageText = ref(formatExtensions(props.modelValue.image_exts))
const videoText = ref(formatExtensions(props.modelValue.video_exts))
const yearInvalid = ref(false)

watch(
  () => props.modelValue,
  (f) => {
    const current = parseYear(yearText.value)
    if (!current.valid || current.value !== f.year)
      yearText.value = f.year === null ? '' : String(f.year)
    if (parseExtensions(imageText.value).join() !== f.image_exts.join())
      imageText.value = formatExtensions(f.image_exts)
    if (parseExtensions(videoText.value).join() !== f.video_exts.join())
      videoText.value = formatExtensions(f.video_exts)
  },
)

function update(patch: Partial<Filters>) {
  emit('update:modelValue', { ...props.modelValue, ...patch })
}

function onYear(text: string) {
  yearText.value = text
  const r = parseYear(text)
  yearInvalid.value = !r.valid
  if (r.valid) update({ year: r.value })
}

const months = computed(() => [
  { value: null as number | null, label: t('filters.allMonths') },
  ...Array.from({ length: 12 }, (_, i) => ({ value: i + 1, label: t(`month.${i + 1}`) })),
])

const kinds = computed<Array<{ value: KindFilter; label: string }>>(() => [
  { value: 'All', label: t('filters.kindAll') },
  { value: 'Images', label: t('filters.kindImages') },
  { value: 'Videos', label: t('filters.kindVideos') },
])
</script>

<template>
  <div class="flex flex-col gap-3">
    <div class="grid grid-cols-2 gap-2">
      <BaseField
        :model-value="yearText"
        :label="t('filters.year')"
        :placeholder="t('filters.yearPlaceholder')"
        :error="yearInvalid ? t('filters.yearInvalid') : undefined"
        :disabled="disabled"
        inputmode="numeric"
        :maxlength="4"
        @update:model-value="onYear"
      />
      <BaseSelect
        :model-value="modelValue.month"
        :label="t('filters.month')"
        :options="months"
        :disabled="disabled"
        @update:model-value="(v) => update({ month: v })"
      />
    </div>
    <BaseSelect
      :model-value="modelValue.kind"
      :label="t('filters.kind')"
      :options="kinds"
      :disabled="disabled"
      @update:model-value="(v) => update({ kind: v })"
    />
    <BaseField
      :model-value="imageText"
      :label="t('filters.imageExts')"
      :hint="t('filters.extsHint')"
      :disabled="disabled"
      @update:model-value="
        (v) => {
          imageText = v
          update({ image_exts: parseExtensions(v) })
        }
      "
    />
    <BaseField
      :model-value="videoText"
      :label="t('filters.videoExts')"
      :disabled="disabled"
      @update:model-value="
        (v) => {
          videoText = v
          update({ video_exts: parseExtensions(v) })
        }
      "
    />
  </div>
</template>
