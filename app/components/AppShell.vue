<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { createPlanTable } from '../composables/usePlanTable'
import { useDropTarget } from '../composables/useDropTarget'
import { useSession } from '../composables/useSession'
import { useSettings } from '../composables/useSettings'
import { useT } from '../composables/useT'
import { useTheme } from '../composables/useTheme'
import { errorText } from '../utils/errors'
import ConfigPanel from './ConfigPanel.vue'
import DropZone from './DropZone.vue'
import ErrorBanner from './ErrorBanner.vue'
import PreviewTable from './PreviewTable.vue'
import ProgressBar from './ProgressBar.vue'
import SessionBar from './SessionBar.vue'
import SettingsDialog from './SettingsDialog.vue'
import SummaryPanel from './SummaryPanel.vue'
import UndoNotice from './UndoNotice.vue'

// `reactive` toglie l'incarto dei ref: nel template si scrive `s.phase`, non `s.phase.value`.
const session = useSession()
const s = reactive(session)
const settings = useSettings()
const theme = useTheme()
const { t, lang } = useT()

const settingsOpen = ref(false)
const rejected = ref(false)

const planId = computed(() => s.plan?.id ?? null)
const table = createPlanTable(planId, {
  deps: { api: session.api },
  onCounts: (c) => s.setCounts(c),
  onError: (e) => s.reportError(e),
})
watch(planId, () => void table.refresh(), { immediate: true })

const drop = useDropTarget({
  onFolder: (path) => {
    rejected.value = false
    void s.dropSource(path)
  },
  onReject: () => {
    rejected.value = true
  },
})

onMounted(async () => {
  void drop.start()
  await settings.load()
  await s.init()
})

const errorMessage = computed(() => (s.error ? errorText(t, s.error.code) : ''))
const busy = computed(() => s.busy)
const cancelled = computed(() => s.result?.report.cancelled ?? false)
</script>

<template>
  <div
    class="grid h-screen grid-cols-[280px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_auto] bg-bg text-body text-text"
  >
    <aside
      class="min-h-0 overflow-y-auto border-r border-line bg-surface"
      :aria-label="t('app.title')"
    >
      <ConfigPanel
        :source="s.source"
        :dest="s.dest"
        :model-value="s.options"
        :disabled="busy"
        :lang="lang"
        @update:model-value="s.updateOptions($event)"
        @update:lang="settings.setUiLang($event)"
        @pick-source="s.pickSource(t('folder.dialogSource'))"
        @pick-dest="s.pickDest(t('folder.dialogDest'))"
        @reset-dest="s.resetDest()"
        @open-settings="settingsOpen = true"
      />
    </aside>

    <main class="relative flex min-h-0 min-w-0 flex-col">
      <ErrorBanner
        v-if="s.error"
        :message="errorMessage"
        :action-label="t('settings.close')"
        @action="s.dismissError()"
      />

      <!-- L'ultima operazione si può annullare anche dopo un riavvio; nel riepilogo c'è già il pulsante. -->
      <UndoNotice
        v-if="s.viewPhase !== 'done' && s.viewPhase !== 'scanning' && s.viewPhase !== 'running'"
        :undoable="s.undoable"
        :undo-result="s.undoResult"
        :undoing="s.undoing"
        @undo="s.undo()"
        @dismiss="s.dismissUndoResult()"
      />

      <div class="min-h-0 flex-1">
        <DropZone
          v-if="s.viewPhase === 'empty'"
          :title="t('drop.title')"
          :description="t('drop.description')"
          :button-label="t('folder.choose')"
          :active="drop.active.value"
          :reject-title="rejected ? t('drop.rejectTitle') : undefined"
          :reject-body="rejected ? t('drop.rejectBody') : undefined"
          @pick="s.pickSource(t('folder.dialogSource'))"
        />

        <div
          v-else-if="s.viewPhase === 'idle'"
          class="flex h-full items-center justify-center p-8 text-center"
        >
          <p class="m-0 text-body text-text-2">{{ t('session.idleReady') }}</p>
        </div>

        <div
          v-else-if="s.viewPhase === 'scanning'"
          class="flex h-full flex-col items-center justify-center gap-3 p-8"
        >
          <h2 class="m-0 text-title font-semibold">{{ t('session.scanningTitle') }}</h2>
          <div class="w-72">
            <ProgressBar
              :done="s.planProgress.done"
              :total="s.planProgress.total"
              :label="t('session.progressLabel')"
              :indeterminate="s.stage !== 'plan'"
            />
          </div>
        </div>

        <PreviewTable
          v-else-if="s.viewPhase === 'ready' || s.viewPhase === 'running'"
          :table="table"
          :read-only="s.viewPhase === 'running'"
        />

        <SummaryPanel
          v-else-if="s.viewPhase === 'done' && s.result"
          :result="s.result"
          :undo-result="s.undoResult"
          :undoable="s.undoable !== null"
          :undoing="s.undoing"
          @open-folder="s.openFolder('Dest')"
          @undo="s.undo()"
          @new-preview="s.newPreview()"
        />
      </div>

      <!-- Una cartella in arrivo sopra una finestra che ne ha già una -->
      <div
        v-if="drop.active.value && s.viewPhase !== 'empty'"
        class="pointer-events-none absolute inset-2 flex items-center justify-center rounded-2 border-2 border-dashed border-accent bg-accent-soft"
        aria-hidden="true"
      >
        <p class="m-0 text-title font-semibold">{{ t('drop.release') }}</p>
      </div>
    </main>

    <SessionBar
      class="col-span-2"
      :phase="s.viewPhase"
      :stale="s.stale"
      :counts="s.counts"
      :stage="s.stage"
      :scan-found="s.scanFound"
      :plan-progress="s.planProgress"
      :progress="s.progress"
      :mode="s.options.mode"
      :cancelled="cancelled"
      :can-preview="s.canPreview"
      :can-organize="s.canOrganize"
      @preview="s.buildPreview()"
      @organize="s.execute()"
      @cancel="s.cancel()"
    />

    <SettingsDialog
      :open="settingsOpen"
      :theme="theme.pref.value"
      :ui-lang="lang"
      :folder-lang="s.options.folder_lang"
      @close="settingsOpen = false"
      @update:theme="settings.setTheme($event)"
      @update:ui-lang="settings.setUiLang($event)"
      @update:folder-lang="settings.setFolderLang($event)"
    />
  </div>
</template>
