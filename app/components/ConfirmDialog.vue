<script setup lang="ts">
import { onMounted, ref, useId, watch } from 'vue'
import BaseButton from './BaseButton.vue'

const props = defineProps<{
  open: boolean
  title: string
  confirmLabel: string
  cancelLabel: string
  /** Azione distruttiva: il focus iniziale va su "annulla", non su "conferma". */
  danger?: boolean
}>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()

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

// Esc: il genitore decide se chiudere (imposta `open` a falso). Al `close()` il browser
// riporta il focus sull'elemento che aveva aperto il dialog.
function onCancel(e: Event) {
  e.preventDefault()
  emit('cancel')
}
</script>

<template>
  <dialog
    ref="dialog"
    :aria-labelledby="titleId"
    class="m-auto w-[420px] max-w-[calc(100vw-32px)] rounded-2 border border-line bg-surface p-4 text-text shadow-dialog backdrop:bg-overlay"
    @cancel="onCancel"
  >
    <h2 :id="titleId" class="m-0 mb-2 text-title font-semibold">{{ title }}</h2>
    <div class="mb-4 text-body text-text-2"><slot /></div>
    <div class="flex justify-end gap-2">
      <BaseButton :autofocus="danger || undefined" data-test="cancel" @click="emit('cancel')">
        {{ cancelLabel }}
      </BaseButton>
      <BaseButton
        :variant="danger ? 'danger' : 'primary'"
        :autofocus="!danger || undefined"
        data-test="confirm"
        @click="emit('confirm')"
      >
        {{ confirmLabel }}
      </BaseButton>
    </div>
  </dialog>
</template>
