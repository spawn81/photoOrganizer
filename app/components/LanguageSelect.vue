<script setup lang="ts">
import { useId } from 'vue'
import { LANGS, type Lang } from '../composables/useT'

defineProps<{
  modelValue: Lang
  /** Etichetta del gruppo (letta dai lettori di schermo). */
  label: string
  /** Nome esteso di ogni lingua, nella lingua stessa (es. "Italiano", "Čeština"). */
  names: Record<Lang, string>
}>()
const emit = defineEmits<{ 'update:modelValue': [value: Lang] }>()

const group = useId()
</script>

<template>
  <fieldset class="m-0 inline-flex min-w-0 border-0 p-0">
    <legend class="sr-only">{{ label }}</legend>
    <div class="inline-flex overflow-hidden rounded-1 border border-control">
      <label
        v-for="code in LANGS"
        :key="code"
        class="relative flex h-7 min-w-9 cursor-pointer items-center justify-center bg-surface px-2 text-table font-semibold text-text has-checked:bg-accent has-checked:text-accent-text not-has-checked:hover:bg-surface-2 has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-focus"
        :lang="code"
        :title="names[code]"
      >
        <input
          type="radio"
          :name="group"
          :value="code"
          :checked="modelValue === code"
          :aria-label="names[code]"
          class="absolute inset-0 m-0 size-full cursor-pointer opacity-0"
          @change="emit('update:modelValue', code)"
        />
        <span aria-hidden="true">{{ code.toUpperCase() }}</span>
      </label>
    </div>
  </fieldset>
</template>
