<script setup lang="ts">
import BaseButton from './BaseButton.vue'
import type { FolderInfo } from '../bindings'

defineProps<{
  label: string
  folder: FolderInfo | null
  emptyText: string
  actionLabel: string
  /** Azione secondaria opzionale (es. "Usa la sorgente"). */
  resetLabel?: string
  disabled?: boolean
}>()
defineEmits<{ pick: []; reset: [] }>()
</script>

<template>
  <div class="flex flex-col gap-1">
    <span class="text-body text-text-2">{{ label }}</span>
    <div class="flex items-center gap-2">
      <div class="min-w-0 flex-1" data-selectable>
        <p v-if="folder" class="m-0 truncate text-body font-medium" :title="folder.path.text">
          {{ folder.name }}
        </p>
        <p v-else class="m-0 truncate text-body text-text-2">{{ emptyText }}</p>
        <p v-if="folder" class="m-0 truncate text-table text-text-2" :title="folder.path.text">
          {{ folder.path.text }}
        </p>
      </div>
      <BaseButton :disabled="disabled" @click="$emit('pick')">{{ actionLabel }}</BaseButton>
    </div>
    <div v-if="resetLabel && folder">
      <BaseButton variant="ghost" :disabled="disabled" @click="$emit('reset')">
        {{ resetLabel }}
      </BaseButton>
    </div>
  </div>
</template>
