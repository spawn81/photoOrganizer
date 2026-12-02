<script setup lang="ts">
import { computed } from 'vue'
import type { PlanStatus } from '../bindings'

const props = defineProps<{ status: PlanStatus; label: string }>()

/** Forma e colore per stato. Il significato è nel testo e nella forma, non solo nel colore. */
const SHAPES: Record<PlanStatus, { shape: string; tone: string }> = {
  Ok: { shape: 'dot', tone: 'text-ok' },
  Conflict: { shape: 'diamond', tone: 'text-warn' },
  Duplicate: { shape: 'square', tone: 'text-text-2' },
  NoDate: { shape: 'ring', tone: 'text-warn' },
  Ignored: { shape: 'dash', tone: 'text-text-2' },
  AlreadyInPlace: { shape: 'check', tone: 'text-text-2' },
}
const info = computed(() => SHAPES[props.status])
</script>

<template>
  <span class="inline-flex items-center gap-1.5" :data-status="status">
    <svg
      viewBox="0 0 12 12"
      width="12"
      height="12"
      aria-hidden="true"
      :class="['shrink-0', info.tone]"
      :data-shape="info.shape"
    >
      <circle v-if="info.shape === 'dot'" cx="6" cy="6" r="4" fill="currentColor" />
      <path v-else-if="info.shape === 'diamond'" d="M6 1 11 6 6 11 1 6Z" fill="currentColor" />
      <g v-else-if="info.shape === 'square'">
        <rect
          x="1.5"
          y="1.5"
          width="9"
          height="9"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
        <rect x="4" y="4" width="4" height="4" fill="currentColor" />
      </g>
      <circle
        v-else-if="info.shape === 'ring'"
        cx="6"
        cy="6"
        r="3.75"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
      />
      <path v-else-if="info.shape === 'dash'" d="M2 6h8" stroke="currentColor" stroke-width="1.5" />
      <path v-else d="m2 6.5 2.5 2.5L10 3.5" fill="none" stroke="currentColor" stroke-width="1.5" />
    </svg>
    <span>{{ label }}</span>
  </span>
</template>
