<script setup lang="ts">
import { onMounted, ref, useId, watch } from 'vue'
import type { FolderLang } from '../bindings'
import { useT, type Lang } from '../composables/useT'
import type { ThemePref } from '../composables/useTheme'
import BaseButton from './BaseButton.vue'
import BaseRadioGroup from './BaseRadioGroup.vue'
import LanguageSelect from './LanguageSelect.vue'

const props = defineProps<{
  open: boolean
  theme: ThemePref
  uiLang: Lang
  folderLang: FolderLang
}>()
const emit = defineEmits<{
  close: []
  'update:theme': [value: ThemePref]
  'update:uiLang': [value: Lang]
  'update:folderLang': [value: FolderLang]
}>()

const { t } = useT()
const dialog = ref<HTMLDialogElement | null>(null)
const titleId = useId()

function sync(open: boolean) {
  const d = dialog.value
  if (!d) return
  if (open && !d.open) d.showModal()
  if (!open && d.open) d.close()
}
onMounted(() => sync(props.open))
watch(
  () => props.open,
  (open) => sync(open),
  { flush: 'post' },
)

function onCancel(e: Event) {
  e.preventDefault()
  emit('close')
}

const names = () => ({ it: t('language.it'), cs: t('language.cs') })
const toLang = (f: FolderLang): Lang => (f === 'Cs' ? 'cs' : 'it')
const toFolderLang = (l: Lang): FolderLang => (l === 'cs' ? 'Cs' : 'It')
</script>

<template>
  <dialog
    ref="dialog"
    :aria-labelledby="titleId"
    class="m-auto w-[440px] max-w-[calc(100vw-32px)] rounded-2 border border-line bg-surface p-4 text-text shadow-dialog backdrop:bg-overlay"
    @cancel="onCancel"
  >
    <h2 :id="titleId" class="m-0 mb-3 text-title font-semibold">{{ t('settings.title') }}</h2>

    <div class="flex flex-col gap-4">
      <BaseRadioGroup
        :model-value="theme"
        :legend="t('settings.theme')"
        :options="[
          { value: 'system', label: t('settings.themeSystem') },
          { value: 'light', label: t('settings.themeLight') },
          { value: 'dark', label: t('settings.themeDark') },
        ]"
        @update:model-value="emit('update:theme', $event as ThemePref)"
      />

      <div class="flex flex-col gap-1">
        <span class="text-body text-text-2">{{ t('settings.uiLanguage') }}</span>
        <LanguageSelect
          :model-value="uiLang"
          :label="t('settings.uiLanguage')"
          :names="names()"
          @update:model-value="emit('update:uiLang', $event)"
        />
      </div>

      <div class="flex flex-col gap-1">
        <span class="text-body text-text-2">{{ t('settings.folderLanguage') }}</span>
        <LanguageSelect
          :model-value="toLang(folderLang)"
          :label="t('settings.folderLanguage')"
          :names="names()"
          @update:model-value="emit('update:folderLang', toFolderLang($event))"
        />
        <p class="m-0 text-table text-text-2">{{ t('settings.folderLanguageHint') }}</p>
      </div>
    </div>

    <div class="mt-4 flex justify-end">
      <BaseButton variant="primary" autofocus data-test="close" @click="emit('close')">
        {{ t('settings.close') }}
      </BaseButton>
    </div>
  </dialog>
</template>
