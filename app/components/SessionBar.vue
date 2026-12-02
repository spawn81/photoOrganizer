<script setup lang="ts">
import { computed, toRef } from 'vue'
import type { ExecProgress, Mode, PlanCounts } from '../bindings'
import type { Phase, Stage } from '../composables/useSession'
import { useT } from '../composables/useT'
import { useThrottledText } from '../composables/useThrottledText'
import BaseButton from './BaseButton.vue'
import ProgressBar from './ProgressBar.vue'

const props = defineProps<{
  phase: Phase
  stale: boolean
  counts: PlanCounts | null
  stage: Stage | null
  scanFound: number
  planProgress: { done: number; total: number }
  progress: ExecProgress | null
  mode: Mode
  cancelled: boolean
  canPreview: boolean
  canOrganize: boolean
}>()
const emit = defineEmits<{ preview: []; organize: []; cancel: [] }>()

const { t } = useT()

const busy = computed(() => props.phase === 'scanning' || props.phase === 'running')

/** Testo di stato (una riga, numeri tabulari). */
const statusText = computed(() => {
  switch (props.phase) {
    case 'empty':
      return t('session.idle')
    case 'idle':
      return t('session.idleReady')
    case 'scanning':
      if (props.stage === 'plan') {
        return t('session.planning', {
          done: props.planProgress.done,
          total: props.planProgress.total,
        })
      }
      if (props.stage === 'resolve') return t('session.resolving')
      return t('session.scanning', { count: props.scanFound })
    case 'ready': {
      const c = props.counts
      if (!c) return ''
      const parts = [
        t('session.willRun', { count: c.will_run }),
        t('session.counts', {
          ok: c.ok,
          conflict: c.conflict,
          duplicate: c.duplicate,
          noDate: c.no_date,
        }),
      ]
      if (c.excluded > 0) parts.push(t('session.excluded', { count: c.excluded }))
      return parts.join(' · ')
    }
    case 'running': {
      const p = props.progress
      const key = props.mode === 'Copy' ? 'session.runningCopy' : 'session.runningMove'
      return t(key, { done: p?.done ?? 0, total: p?.total ?? 0 })
    }
    case 'done':
      return props.cancelled ? t('summary.titleCancelled') : t('summary.title')
    default:
      return ''
  }
})

/** Avviso sui conflitti: sempre testo, non solo colore. */
const conflictNote = computed(() =>
  props.phase === 'ready' && !props.stale && props.counts && props.counts.conflict > 0
    ? t('session.conflictsNote', { count: props.counts.conflict })
    : '',
)

// Un lettore di schermo riceve l'avanzamento al massimo una volta al secondo.
const announced = useThrottledText(
  toRef(() => statusText.value),
  1000,
)

const progressDone = computed(() =>
  props.phase === 'running' ? (props.progress?.done ?? 0) : props.planProgress.done,
)
const progressTotal = computed(() =>
  props.phase === 'running' ? (props.progress?.total ?? 0) : props.planProgress.total,
)
const determinate = computed(
  () => props.phase === 'running' || (props.phase === 'scanning' && props.stage === 'plan'),
)

const showOrganize = computed(() => props.phase === 'ready' && !props.stale)
</script>

<template>
  <footer class="flex min-h-12 items-center gap-4 border-t border-line bg-surface px-3 py-1.5">
    <div class="flex min-w-0 flex-1 flex-col justify-center gap-0.5">
      <div class="flex min-w-0 items-center gap-3">
        <p class="tabular m-0 min-w-0 truncate text-body" data-test="status">{{ statusText }}</p>
        <p
          v-if="phase === 'ready' && stale"
          class="m-0 shrink-0 border-l-4 border-warn pl-2 text-body font-medium text-warn"
          data-test="stale"
        >
          {{ t('session.stale') }}
        </p>
        <div v-if="busy" class="w-64 shrink-0">
          <ProgressBar
            :done="progressDone"
            :total="progressTotal"
            :label="t('session.progressLabel')"
            :indeterminate="!determinate"
          />
        </div>
      </div>
      <p v-if="conflictNote" class="m-0 text-table text-text-2" data-test="conflicts">
        {{ conflictNote }}
      </p>
    </div>

    <!-- Annunci per i lettori di schermo -->
    <p class="sr-only" role="status" aria-live="polite" data-test="live">{{ announced }}</p>

    <div class="flex shrink-0 gap-2">
      <BaseButton v-if="phase === 'scanning'" data-test="stop" @click="emit('cancel')">
        {{ t('session.stop') }}
      </BaseButton>
      <BaseButton v-else-if="phase === 'running'" data-test="cancel" @click="emit('cancel')">
        {{ t('session.cancel') }}
      </BaseButton>
      <BaseButton
        v-else-if="showOrganize"
        variant="primary"
        :disabled="!canOrganize"
        data-test="organize"
        @click="emit('organize')"
      >
        {{ t('session.organize') }}
      </BaseButton>
      <BaseButton
        v-else
        variant="primary"
        :disabled="!canPreview"
        data-test="preview"
        @click="emit('preview')"
      >
        {{ t('session.preview') }}
      </BaseButton>
    </div>
  </footer>
</template>
