<script setup lang="ts">
import BaseButton from './BaseButton.vue'

defineProps<{ message: string; actionLabel?: string }>()
defineEmits<{ action: [] }>()
</script>

<template>
  <div
    role="alert"
    class="flex items-center gap-3 border-l-4 border-err bg-surface px-3 py-2 text-body text-text"
  >
    <p class="flex-1" data-selectable>{{ message }}</p>
    <BaseButton v-if="actionLabel" @click="$emit('action')">{{ actionLabel }}</BaseButton>
  </div>
</template>
