<script setup lang="ts">
import BaseButton from './BaseButton.vue'
defineProps<{
  title: string
  description: string
  buttonLabel: string
  /** Una cartella è in arrivo sopra la finestra. */
  active?: boolean
  /** Messaggio di rifiuto dell'ultimo rilascio non valido. */
  rejectTitle?: string
  rejectBody?: string
}>()
defineEmits<{ pick: [] }>()
</script>

<template>
  <div class="flex h-full items-center justify-center p-8">
    <div
      :class="[
        'flex w-full max-w-md flex-col items-center gap-3 rounded-2 border border-dashed px-8 py-10 text-center',
        active ? 'border-accent bg-accent-soft' : 'border-control bg-surface',
      ]"
    >
      <h2 class="m-0 text-title font-semibold">{{ title }}</h2>
      <p class="m-0 text-body text-text-2">{{ description }}</p>
      <BaseButton variant="primary" @click="$emit('pick')">{{ buttonLabel }}</BaseButton>
      <div v-if="rejectTitle" role="alert" class="mt-2 border-l-4 border-err pl-3 text-left">
        <p class="m-0 text-body font-medium">{{ rejectTitle }}</p>
        <p v-if="rejectBody" class="m-0 text-table text-text-2">{{ rejectBody }}</p>
      </div>
    </div>
  </div>
</template>
