import { computed, hasInjectionContext, inject, ref, shallowRef, type InjectionKey } from 'vue'
import type {
  AppError,
  ExecEvent,
  ExecProgress,
  ExecResult,
  FolderInfo,
  ItemError,
  ManifestSummary,
  OpenTarget,
  PathRepr,
  Plan,
  PlanCounts,
  PlanEvent,
  PlanOptions,
  UndoReport,
} from '../bindings'
import { api as defaultApi, makeChannel as defaultChannel, toAppError } from './useApi'
import type { Api, ChannelFactory } from './useApi'

/**
 * Fasi della sessione di lavoro:
 * - `empty`: nessuna cartella scelta;
 * - `idle`: cartella scelta, anteprima non ancora creata;
 * - `scanning`: scansione e creazione dell'anteprima in corso;
 * - `ready`: anteprima pronta (può essere "non aggiornata", vedi `stale`);
 * - `running`: esecuzione in corso;
 * - `done`: operazione conclusa, con riepilogo e undo;
 * - `error`: un'operazione è fallita.
 */
export type Phase = 'empty' | 'idle' | 'scanning' | 'ready' | 'running' | 'done' | 'error'

/** Fase di una preparazione dell'anteprima, per il testo di avanzamento. */
export type Stage = 'scan' | 'plan' | 'resolve'

export interface SessionDeps {
  api: Api
  makeChannel: ChannelFactory
}

/** Opzioni iniziali, finché non arrivano quelle salvate. */
export function defaultOptions(): PlanOptions {
  return {
    filters: {
      year: null,
      month: null,
      kind: 'All',
      image_exts: ['jpg', 'jpeg', 'png'],
      video_exts: ['mp4', 'mov', 'm4v'],
    },
    layout: 'YearMonth',
    mode: 'Move',
    recursive: false,
    conflict: 'Rename',
    mtime_fallback: true,
    folder_lang: 'It',
  }
}

/**
 * Stato e flusso della sessione. Contiene solo orchestrazione: ogni decisione
 * (date, filtri, conflitti, esecuzione, undo) è presa da Rust.
 */
export function createSession(
  deps: SessionDeps = { api: defaultApi, makeChannel: defaultChannel },
) {
  const { api, makeChannel } = deps

  const phase = ref<Phase>('empty')
  const source = shallowRef<FolderInfo | null>(null)
  const dest = shallowRef<FolderInfo | null>(null)
  const options = ref<PlanOptions>(defaultOptions())

  const plan = shallowRef<Plan | null>(null)
  const counts = shallowRef<PlanCounts | null>(null)
  const stale = ref(false)

  const stage = ref<Stage | null>(null)
  const scanFound = ref(0)
  const planProgress = ref({ done: 0, total: 0 })

  const progress = ref<ExecProgress | null>(null)
  const liveErrors = ref(0)
  const result = shallowRef<ExecResult | null>(null)
  const undoable = shallowRef<ManifestSummary | null>(null)
  const undoing = ref(false)
  const undoResult = shallowRef<UndoReport | null>(null)

  const error = shallowRef<AppError | null>(null)
  /** Fase a cui tornare quando l'utente chiude l'errore. */
  const returnPhase = ref<Phase>('empty')
  /** Fase da disegnare: con un errore si continua a mostrare ciò che c'era prima. */
  const viewPhase = computed<Phase>(() =>
    phase.value === 'error' ? returnPhase.value : phase.value,
  )

  const hasSource = computed(() => source.value !== null)
  const busy = computed(
    () => phase.value === 'scanning' || phase.value === 'running' || undoing.value,
  )

  /** Righe che l'operazione sposterà o copierà davvero (calcolate da Rust). */
  const willRun = computed(() => counts.value?.will_run ?? 0)

  const canPreview = computed(
    () =>
      hasSource.value &&
      (phase.value === 'idle' || phase.value === 'ready' || phase.value === 'done'),
  )
  const canOrganize = computed(
    () => phase.value === 'ready' && !stale.value && plan.value !== null && willRun.value > 0,
  )

  // ------------------------------------------------------------- utilità

  function fail(e: unknown, returnTo: Phase) {
    const err = toAppError(e)
    if (err.code === 'cancelled') {
      phase.value = returnTo
      return
    }
    error.value = err
    returnPhase.value = returnTo
    phase.value = 'error'
  }

  function resetResult() {
    result.value = null
    undoResult.value = null
    progress.value = null
    liveErrors.value = 0
  }

  function resetPlan() {
    plan.value = null
    counts.value = null
    stale.value = false
  }

  // ------------------------------------------------------ cartelle

  function setSource(info: FolderInfo) {
    source.value = info
    resetPlan()
    resetResult()
    error.value = null
    phase.value = 'idle'
  }

  /** Dialog nativo; `title` è già tradotto. Annullare il dialog non è un errore. */
  async function pickSource(title: string) {
    try {
      const info = await api.pickFolder(title)
      if (info) setSource(info)
    } catch (e) {
      fail(e, viewPhase.value)
    }
  }

  /** Cartella rilasciata sulla finestra: va validata da Rust. */
  async function dropSource(path: PathRepr) {
    try {
      setSource(await api.validateFolder(path))
    } catch (e) {
      fail(e, viewPhase.value)
    }
  }

  /**
   * Cartella dell'ultima sessione, all'avvio: se non c'è più o non è valida si resta nello
   * stato vuoto, senza mostrare un errore che l'utente non ha causato.
   */
  async function restoreSource(path: PathRepr) {
    try {
      const info = await api.validateFolder(path)
      if (phase.value === 'empty') setSource(info)
    } catch {
      // Cartella sparita, disco scollegato, permessi cambiati: si parte da zero.
    }
  }

  /** Errore arrivato da un componente (es. la tabella): lo mostra senza cambiare fase. */
  function reportError(e: unknown) {
    const err = toAppError(e)
    if (err.code === 'cancelled') return
    error.value = err
    returnPhase.value = viewPhase.value
    phase.value = 'error'
  }

  async function pickDest(title: string) {
    try {
      const info = await api.pickFolder(title)
      if (info) {
        dest.value = info
        markStale()
      }
    } catch (e) {
      fail(e, phase.value)
    }
  }

  function resetDest() {
    dest.value = null
    markStale()
  }

  // ------------------------------------------------------ opzioni

  /** Dopo l'anteprima ogni modifica la rende non aggiornata (R6.5). */
  function markStale() {
    if (phase.value === 'ready') stale.value = true
  }

  function updateOptions(next: PlanOptions) {
    options.value = next
    markStale()
  }

  // ------------------------------------------------------ anteprima

  async function buildPreview() {
    if (!source.value || !canPreview.value) return
    const returnTo: Phase = plan.value ? 'ready' : 'idle'
    resetResult()
    phase.value = 'scanning'
    stage.value = 'scan'
    scanFound.value = 0
    planProgress.value = { done: 0, total: 0 }
    const channel = makeChannel<PlanEvent>((e) => {
      if (e === 'Resolving') {
        stage.value = 'resolve'
      } else if (e.Scanning) {
        stage.value = 'scan'
        scanFound.value = e.Scanning.found
      } else if (e.Planning) {
        stage.value = 'plan'
        planProgress.value = { done: e.Planning.done, total: e.Planning.total }
      }
    })
    try {
      const built = await api.buildPlan(
        source.value.path,
        dest.value?.path ?? null,
        options.value,
        channel,
      )
      plan.value = built
      counts.value = built.counts
      stale.value = false
      stage.value = null
      phase.value = 'ready'
    } catch (e) {
      stage.value = null
      fail(e, returnTo)
    }
  }

  /** Aggiorna i conteggi dopo un'esclusione (arrivano da Rust). */
  function setCounts(next: PlanCounts) {
    counts.value = next
  }

  // ------------------------------------------------------ esecuzione

  async function execute() {
    if (!plan.value || !canOrganize.value) return
    resetResult()
    phase.value = 'running'
    const channel = makeChannel<ExecEvent>((e) => {
      if (e.Progress) progress.value = e.Progress
      else if (e.ItemError) liveErrors.value += 1
    })
    try {
      result.value = await api.executePlan(plan.value.id, channel)
      // L'anteprima non descrive più il disco.
      resetPlan()
      await refreshUndoable()
      phase.value = 'done'
    } catch (e) {
      fail(e, 'ready')
    }
  }

  async function cancel() {
    try {
      await api.cancelOperation()
    } catch {
      // Se non c'è nulla da annullare non c'è niente da segnalare.
    }
  }

  // ------------------------------------------------------ undo

  async function refreshUndoable() {
    try {
      undoable.value = await api.lastManifest()
    } catch {
      undoable.value = null
    }
  }

  async function undo() {
    if (undoing.value) return
    undoing.value = true
    undoResult.value = null
    const channel = makeChannel<ExecEvent>((e) => {
      if (e.Progress) progress.value = e.Progress
    })
    try {
      undoResult.value = await api.undoLast(channel)
      undoable.value = null
      if (phase.value !== 'done') phase.value = source.value ? 'idle' : 'empty'
    } catch (e) {
      fail(e, phase.value === 'error' ? returnPhase.value : 'done')
    } finally {
      undoing.value = false
    }
  }

  async function openFolder(target: OpenTarget) {
    try {
      await api.openFolder(target)
    } catch (e) {
      fail(e, viewPhase.value)
    }
  }

  /** Chiude il messaggio sull'esito dell'ultimo undo. */
  function dismissUndoResult() {
    undoResult.value = null
  }

  /** Dal riepilogo torna alla scelta delle opzioni sulla stessa cartella. */
  function newPreview() {
    resetResult()
    resetPlan()
    phase.value = source.value ? 'idle' : 'empty'
  }

  function dismissError() {
    error.value = null
    phase.value = returnPhase.value
  }

  /** All'avvio: l'ultima operazione si può ancora annullare anche dopo un riavvio. */
  async function init() {
    await refreshUndoable()
  }

  return {
    /** I comandi usati dalla sessione: i componenti figli (tabella) usano gli stessi. */
    api,
    // stato
    phase,
    viewPhase,
    source,
    dest,
    options,
    plan,
    counts,
    stale,
    stage,
    scanFound,
    planProgress,
    progress,
    liveErrors,
    result,
    undoable,
    undoing,
    undoResult,
    error,
    // derivati
    hasSource,
    busy,
    canPreview,
    canOrganize,
    willRun,
    // azioni
    setSource,
    pickSource,
    dropSource,
    restoreSource,
    reportError,
    pickDest,
    resetDest,
    updateOptions,
    markStale,
    buildPreview,
    setCounts,
    execute,
    cancel,
    undo,
    openFolder,
    newPreview,
    dismissUndoResult,
    dismissError,
    init,
  }
}

export type Session = ReturnType<typeof createSession>

/** Chiave per fornire una sessione diversa da quella condivisa (test). */
export const SessionKey: InjectionKey<Session> = Symbol('session')

let shared: Session | null = null

/** La sessione condivisa dell'app (una sola finestra, una sola sessione). */
export function useSession(): Session {
  if (hasInjectionContext()) {
    const provided = inject(SessionKey, null)
    if (provided) return provided
  }
  shared ??= createSession()
  return shared
}

export type { ItemError }
