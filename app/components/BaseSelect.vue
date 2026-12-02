<script setup lang="ts" generic="T extends string | number | null">
import { useId } from 'vue'

const props = defineProps<{
  modelValue: T
  label: string
  /** Nasconde l'etichetta alla vista ma la lascia ai lettori di schermo. */
  hideLabel?: boolean
  options: ReadonlyArray<{ value: T; label: string; disabled?: boolean }>
  disabled?: boolean
}>()
const emit = defineEmits<{ 'update:modelValue': [value: T] }>()

const id = useId()

// Nel DOM il valore è l'indice: così `null` e i numeri restano tipi veri.
function onChange(e: Event) {
  const index = Number((e.target as HTMLSelectElement).value)
  const option = props.options[index]
  if (option) emit('update:modelValue', option.value)
}
</script>

<template>
  <div class="flex flex-col gap-1">
    <label :for="id" :class="hideLabel ? 'sr-only' : 'text-body text-text-2'">{{ label }}</label>
    <select
      :id="id"
      :disabled="disabled"
      class="h-7 w-full rounded-1 border border-control bg-surface px-2 text-body text-text disabled:cursor-not-allowed disabled:opacity-50"
      @change="onChange"
    >
      <option
        v-for="(o, i) in options"
        :key="i"
        :value="i"
        :selected="o.value === modelValue"
        :disabled="o.disabled"
      >
        {{ o.label }}
      </option>
    </select>
  </div>
</template>
