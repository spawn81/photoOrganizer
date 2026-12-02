<script setup lang="ts">
import { useId } from 'vue'

defineProps<{
  modelValue: boolean
  label: string
  description?: string
  disabled?: boolean
}>()
const emit = defineEmits<{ 'update:modelValue': [value: boolean] }>()

const id = useId()
</script>

<template>
  <div class="flex items-start gap-2">
    <input
      :id="id"
      type="checkbox"
      :checked="modelValue"
      :disabled="disabled"
      :aria-describedby="description ? `${id}-desc` : undefined"
      class="mt-0.5 size-4 accent-accent disabled:cursor-not-allowed disabled:opacity-50"
      @change="emit('update:modelValue', ($event.target as HTMLInputElement).checked)"
    />
    <div class="flex flex-col">
      <label :for="id" class="text-body text-text">{{ label }}</label>
      <p v-if="description" :id="`${id}-desc`" class="text-table text-text-2">{{ description }}</p>
    </div>
  </div>
</template>
