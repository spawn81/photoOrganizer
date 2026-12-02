<script setup lang="ts" generic="T extends string | number">
import { useId } from 'vue'

defineProps<{
  modelValue: T
  legend: string
  options: ReadonlyArray<{ value: T; label: string; description?: string }>
  disabled?: boolean
}>()
const emit = defineEmits<{ 'update:modelValue': [value: T] }>()

const name = useId()
</script>

<template>
  <fieldset :disabled="disabled" class="m-0 flex min-w-0 flex-col gap-1 border-0 p-0">
    <legend class="mb-1 p-0 text-body text-text-2">{{ legend }}</legend>
    <div v-for="(o, i) in options" :key="String(o.value)" class="flex items-start gap-2">
      <input
        :id="`${name}-${i}`"
        type="radio"
        :name="name"
        :checked="o.value === modelValue"
        :aria-describedby="o.description ? `${name}-${i}-desc` : undefined"
        class="mt-0.5 size-4 accent-accent disabled:cursor-not-allowed disabled:opacity-50"
        @change="emit('update:modelValue', o.value)"
      />
      <div class="flex flex-col">
        <label :for="`${name}-${i}`" class="text-body text-text">{{ o.label }}</label>
        <p v-if="o.description" :id="`${name}-${i}-desc`" class="text-table text-text-2">
          {{ o.description }}
        </p>
      </div>
    </div>
  </fieldset>
</template>
