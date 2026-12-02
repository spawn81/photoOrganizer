<script setup lang="ts">
import { computed, useId } from 'vue'

const props = defineProps<{
  modelValue: string
  label: string
  /** Nasconde l'etichetta alla vista ma la lascia ai lettori di schermo. */
  hideLabel?: boolean
  hint?: string
  error?: string
  disabled?: boolean
  placeholder?: string
  inputmode?: 'text' | 'numeric' | 'decimal' | 'search'
  maxlength?: number
}>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const id = useId()
const describedBy = computed(() => {
  const ids: string[] = []
  if (props.error) ids.push(`${id}-error`)
  if (props.hint) ids.push(`${id}-hint`)
  return ids.length ? ids.join(' ') : undefined
})

function onInput(e: Event) {
  emit('update:modelValue', (e.target as HTMLInputElement).value)
}
</script>

<template>
  <div class="flex flex-col gap-1">
    <label :for="id" :class="hideLabel ? 'sr-only' : 'text-body text-text-2'">{{ label }}</label>
    <input
      :id="id"
      :value="modelValue"
      :disabled="disabled"
      :placeholder="placeholder"
      :inputmode="inputmode"
      :maxlength="maxlength"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      type="text"
      :class="[
        'h-7 w-full rounded-1 border bg-surface px-2 text-body text-text placeholder:text-text-2 disabled:cursor-not-allowed disabled:opacity-50',
        error ? 'border-err' : 'border-control',
      ]"
      @input="onInput"
    />
    <p v-if="error" :id="`${id}-error`" class="text-table text-err">{{ error }}</p>
    <p v-if="hint" :id="`${id}-hint`" class="text-table text-text-2">{{ hint }}</p>
  </div>
</template>
