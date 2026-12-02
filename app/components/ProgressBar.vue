<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  done: number
  total: number
  label: string
  indeterminate?: boolean
}>()

const percent = computed(() =>
  props.total > 0 ? Math.min(100, Math.max(0, Math.round((props.done / props.total) * 100))) : 0,
)
</script>

<template>
  <div class="flex items-center gap-2">
    <div
      role="progressbar"
      :aria-label="label"
      aria-valuemin="0"
      :aria-valuemax="indeterminate ? undefined : total"
      :aria-valuenow="indeterminate ? undefined : done"
      class="h-2 flex-1 overflow-hidden rounded-1 border border-line bg-surface-2"
    >
      <div
        class="h-full bg-accent transition-[width]"
        :class="{ 'w-1/3': indeterminate }"
        :style="indeterminate ? undefined : { width: `${percent}%` }"
      />
    </div>
    <span v-if="!indeterminate" class="tabular w-10 text-right text-table text-text-2">
      {{ percent }}%
    </span>
  </div>
</template>
