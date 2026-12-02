<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ManifestSummary, UndoReport } from '../bindings'
import { useT } from '../composables/useT'
import BaseButton from './BaseButton.vue'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps<{
  /** Operazione che si può ancora annullare (anche dopo un riavvio dell'app). */
  undoable: ManifestSummary | null
  /** Esito dell'ultimo undo, finché l'utente non lo chiude. */
  undoResult: UndoReport | null
  undoing: boolean
}>()
const emit = defineEmits<{ undo: []; dismiss: [] }>()

const { t } = useT()
const confirmOpen = ref(false)

const resultText = computed(() => {
  const u = props.undoResult
  if (!u) return ''
  const done = t('summary.undoDone', { count: u.restored + u.removed_copies + u.already_restored })
  return u.errors.length > 0 ? `${done} ${t('summary.undoPartial')}` : done
})

function confirmUndo() {
  confirmOpen.value = false
  emit('undo')
}
</script>

<template>
  <div
    v-if="undoResult"
    role="status"
    class="flex items-center gap-3 border-b border-line border-l-4 border-l-ok bg-surface px-3 py-2 text-body"
    data-test="undo-result"
  >
    <p class="m-0 flex-1">{{ resultText }}</p>
    <BaseButton variant="ghost" @click="emit('dismiss')">{{ t('settings.close') }}</BaseButton>
  </div>
  <div
    v-else-if="undoable"
    class="flex items-center gap-3 border-b border-line bg-surface px-3 py-2 text-body"
    data-test="undo-available"
  >
    <p class="m-0 flex-1">{{ t('session.undoAvailable', { count: undoable.ops }) }}</p>
    <BaseButton variant="danger" :disabled="undoing" data-test="undo" @click="confirmOpen = true">
      {{ t('summary.undo') }}
    </BaseButton>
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
  </div>
</template>
