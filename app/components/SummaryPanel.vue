<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ExecResult, UndoReport } from '../bindings'
import { useT } from '../composables/useT'
import { MAX_ERROR_ROWS, errorText, errorsToText } from '../utils/errors'
import BaseButton from './BaseButton.vue'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps<{
  result: ExecResult
  undoResult: UndoReport | null
  /** Esiste un manifest dell'ultima operazione e non è stato ancora annullato. */
  undoable: boolean
  undoing: boolean
}>()
const emit = defineEmits<{ openFolder: []; undo: []; newPreview: [] }>()

const { t } = useT()
const confirmOpen = ref(false)
const copied = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | undefined

const report = computed(() => props.result.report)
const errors = computed(() => report.value.errors)
const shownErrors = computed(() => errors.value.slice(0, MAX_ERROR_ROWS))
const hiddenErrors = computed(() => Math.max(0, errors.value.length - MAX_ERROR_ROWS))

const stats = computed(() => {
  const r = report.value
  const list: Array<{ key: string; label: string; value: number }> = []
  if (r.moved > 0 || r.copied === 0)
    list.push({ key: 'moved', label: t('summary.moved'), value: r.moved })
  if (r.copied > 0) list.push({ key: 'copied', label: t('summary.copied'), value: r.copied })
  list.push(
    { key: 'skipped', label: t('summary.skipped'), value: r.skipped },
    { key: 'duplicates', label: t('summary.duplicates'), value: r.duplicates },
    { key: 'errors', label: t('summary.errors'), value: r.errors.length },
  )
  return list
})

const undoMessage = computed(() => {
  const u = props.undoResult
  if (!u) return ''
  const done = t('summary.undoDone', { count: u.restored + u.removed_copies + u.already_restored })
  return u.errors.length > 0 ? `${done} ${t('summary.undoPartial')}` : done
})

async function copyErrors() {
  try {
    await navigator.clipboard.writeText(errorsToText(errors.value, t))
    copied.value = true
    if (copiedTimer) clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => (copied.value = false), 3000)
  } catch {
    // Appunti non disponibili: nessun messaggio di successo.
    copied.value = false
  }
}

function confirmUndo() {
  confirmOpen.value = false
  emit('undo')
}
</script>

<template>
  <section
    class="flex h-full min-h-0 flex-col gap-4 overflow-y-auto p-4"
    aria-labelledby="summary-title"
  >
    <h2 id="summary-title" class="m-0 text-title font-semibold">
      {{ report.cancelled ? t('summary.titleCancelled') : t('summary.title') }}
    </h2>

    <dl
      class="m-0 grid grid-cols-[repeat(auto-fit,minmax(110px,1fr))] gap-3"
      :aria-label="t('summary.statsLabel')"
    >
      <div v-for="s in stats" :key="s.key" class="border-l-2 border-line pl-3" :data-stat="s.key">
        <dt class="text-table text-text-2">{{ s.label }}</dt>
        <dd
          class="tabular m-0 text-title font-semibold"
          :class="s.key === 'errors' && s.value > 0 ? 'text-err' : ''"
        >
          {{ s.value }}
        </dd>
      </div>
    </dl>

    <p
      v-if="result.manifest_error"
      role="alert"
      class="m-0 border-l-4 border-err pl-3 text-body"
      data-test="manifest-error"
    >
      {{ t('summary.manifestNotSaved') }}
    </p>

    <p
      v-if="undoMessage"
      role="status"
      class="m-0 border-l-4 border-ok pl-3 text-body"
      data-test="undo-message"
    >
      {{ undoMessage }}
    </p>

    <div v-if="errors.length > 0" class="flex min-h-0 flex-col">
      <table class="w-full border-collapse text-table" data-selectable>
        <caption class="caps mb-1 text-left">
          {{
            t('summary.errorsLabel')
          }}
        </caption>
        <thead>
          <tr class="border-b border-line text-left text-text-2">
            <th scope="col" class="py-1 pr-3 font-semibold">{{ t('summary.errorFile') }}</th>
            <th scope="col" class="py-1 font-semibold">{{ t('summary.errorReason') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="e in shownErrors" :key="e.id" class="border-b border-line align-top">
            <td class="break-all py-1 pr-3">{{ e.name }}</td>
            <td class="py-1" :title="e.detail ?? undefined">{{ errorText(t, e.code) }}</td>
          </tr>
        </tbody>
      </table>
      <p v-if="hiddenErrors > 0" class="m-0 mt-1 text-table text-text-2" data-test="truncated">
        {{ t('summary.errorsTruncated', { count: hiddenErrors }) }}
      </p>
    </div>

    <div class="mt-auto flex flex-wrap items-center gap-2 border-t border-line pt-3">
      <BaseButton data-test="open" @click="emit('openFolder')">{{
        t('summary.openFolder')
      }}</BaseButton>
      <BaseButton v-if="errors.length > 0" data-test="copy" @click="copyErrors">
        {{ t('summary.copyErrors') }}
      </BaseButton>
      <span v-if="copied" role="status" class="text-table text-text-2" data-test="copied">
        {{ t('summary.copiedToClipboard') }}
      </span>
      <span class="flex-1" />
      <BaseButton
        v-if="undoable && !undoResult"
        variant="danger"
        :disabled="undoing"
        data-test="undo"
        @click="confirmOpen = true"
      >
        {{ t('summary.undo') }}
      </BaseButton>
      <BaseButton variant="primary" :disabled="undoing" data-test="new" @click="emit('newPreview')">
        {{ t('summary.newPreview') }}
      </BaseButton>
    </div>

    <ConfirmDialog
      :open="confirmOpen"
      :title="t('summary.undoConfirmTitle')"
      :confirm-label="t('summary.undoConfirm')"
      :cancel-label="t('summary.undoBack')"
      danger
      @confirm="confirmUndo"
      @cancel="confirmOpen = false"
    >
      {{ t('summary.undoConfirmBody') }}
    </ConfirmDialog>
  </section>
</template>
