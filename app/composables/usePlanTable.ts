import { computed, onScopeDispose, ref, shallowReactive, shallowRef, type Ref } from 'vue'
import type {
  DestFolder,
  ExcludeTarget,
  PlanCounts,
  PlanItem,
  PlanQuery,
  PlanStatus,
  SortDir,
  SortKey,
} from '../bindings'
import { api as defaultApi, toAppError } from './useApi'
import type { Api } from './useApi'

/** Righe richieste a Rust per volta. */
export const PAGE_SIZE = 200
/** Attesa prima di interrogare Rust mentre si digita nel campo di ricerca. */
export const SEARCH_DEBOUNCE_MS = 150

export interface PlanTableDeps {
  api: Pick<Api, 'queryPlan' | 'setExcluded' | 'planFolders'>
}

/**
 * Finestra sul piano che vive in Rust: l'elenco completo (anche 100.000 righe) non
 * arriva mai al frontend, che chiede solo le pagine visibili e le tiene in cache.
 * Cambiare ordinamento, filtro o ricerca scarta la cache; le risposte in volo per una
 * richiesta ormai superata vengono ignorate.
 */
export function createPlanTable(
  planId: Ref<number | null>,
  options: {
    deps?: PlanTableDeps
    onCounts?: (counts: PlanCounts) => void
    onError?: (error: ReturnType<typeof toAppError>) => void
  } = {},
) {
  const { api } = options.deps ?? { api: defaultApi }

  const sort = ref<SortKey>('Name')
  const dir = ref<SortDir>('Asc')
  const status = ref<PlanStatus | null>(null)
  const text = ref('')

  const total = ref(0)
  /** Falso finché non è arrivata la prima pagina: evita di mostrare "nessun file" per un istante. */
  const loaded = ref(false)
  const pages = shallowReactive(new Map<number, PlanItem[]>())
  const folders = shallowRef<DestFolder[]>([])
  const selection = ref<Set<number>>(new Set())
  const activeIndex = ref(0)
  let anchor = 0

  let version = 0
  const inFlight = new Set<number>()
  let searchTimer: ReturnType<typeof setTimeout> | undefined

  const query = computed<PlanQuery>(() => ({
    sort: sort.value,
    dir: dir.value,
    status: status.value,
    text: text.value.trim() === '' ? null : text.value.trim(),
  }))

  const filterActive = computed(() => status.value !== null || query.value.text !== null)

  // ------------------------------------------------------------ caricamento

  async function loadPage(page: number) {
    const id = planId.value
    if (id === null || pages.has(page) || inFlight.has(page)) return
    const mine = version
    inFlight.add(page)
    try {
      const result = await api.queryPlan(id, query.value, page * PAGE_SIZE, PAGE_SIZE)
      if (mine !== version) return // richiesta superata
      pages.set(page, result.items)
      total.value = result.total
    } catch (e) {
      if (mine === version) options.onError?.(toAppError(e))
    } finally {
      inFlight.delete(page)
    }
  }

  /** Riga all'indice dato, se già in cache; altrimenti ne avvia il caricamento. */
  function rowAt(index: number): PlanItem | undefined {
    const page = Math.floor(index / PAGE_SIZE)
    const items = pages.get(page)
    if (!items) {
      void loadPage(page)
      return undefined
    }
    return items[index - page * PAGE_SIZE]
  }

  async function loadFolders() {
    const id = planId.value
    if (id === null) {
      folders.value = []
      return
    }
    try {
      const result = await api.planFolders(id)
      if (planId.value === id) folders.value = result
    } catch (e) {
      options.onError?.(toAppError(e))
    }
  }

  /** Riparte da zero: nuova cache, nuova pagina 0 (che fornisce anche il totale). */
  async function refresh() {
    version += 1
    pages.clear()
    inFlight.clear()
    selection.value = new Set()
    activeIndex.value = 0
    anchor = 0
    loaded.value = false
    if (planId.value === null) {
      total.value = 0
      folders.value = []
      return
    }
    const mine = version
    await Promise.all([loadPage(0), loadFolders()])
    if (mine === version) loaded.value = true
  }

  // ------------------------------------------------- ordinamento e filtri

  function setSort(key: SortKey) {
    if (sort.value === key) dir.value = dir.value === 'Asc' ? 'Desc' : 'Asc'
    else {
      sort.value = key
      dir.value = 'Asc'
    }
    return refresh()
  }

  function setStatus(next: PlanStatus | null) {
    status.value = next
    return refresh()
  }

  /** La ricerca aspetta che si smetta di digitare. */
  function setText(next: string) {
    text.value = next
    if (searchTimer !== undefined) clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      searchTimer = undefined
      void refresh()
    }, SEARCH_DEBOUNCE_MS)
  }

  onScopeDispose(() => {
    if (searchTimer !== undefined) clearTimeout(searchTimer)
  })

  // -------------------------------------------------------------- selezione

  /** Righe selezionabili: solo quelle che l'esecuzione può toccare. */
  function isActionable(row: PlanItem | undefined): row is PlanItem {
    return row !== undefined && (row.status === 'Ok' || row.status === 'Conflict')
  }

  function setActive(index: number) {
    activeIndex.value = Math.min(Math.max(0, index), Math.max(0, total.value - 1))
  }

  /** Click su una riga: semplice, con Ctrl/Cmd (aggiunge o toglie) o con Maiusc (intervallo). */
  async function select(index: number, mods: { toggle?: boolean; range?: boolean } = {}) {
    setActive(index)
    const row = rowAt(index)
    if (mods.range) {
      const [from, to] = index < anchor ? [index, anchor] : [anchor, index]
      await ensureRange(from, to)
      const next = new Set<number>()
      for (let i = from; i <= to; i++) {
        const r = rowAt(i)
        if (r) next.add(r.id)
      }
      selection.value = next
      return
    }
    anchor = index
    if (!row) return
    if (mods.toggle) {
      const next = new Set(selection.value)
      if (next.has(row.id)) next.delete(row.id)
      else next.add(row.id)
      selection.value = next
    } else {
      selection.value = new Set([row.id])
    }
  }

  async function ensureRange(from: number, to: number) {
    const first = Math.floor(from / PAGE_SIZE)
    const last = Math.floor(to / PAGE_SIZE)
    const jobs: Promise<void>[] = []
    for (let p = first; p <= last; p++) jobs.push(loadPage(p))
    await Promise.all(jobs)
  }

  function clearSelection() {
    selection.value = new Set()
  }

  // ------------------------------------------------------------- esclusioni

  /** Aggiorna le righe già in cache dopo un'esclusione. */
  function applyLocal(ids: ReadonlySet<number>, excluded: boolean) {
    for (const [page, items] of pages) {
      if (items.some((r) => ids.has(r.id))) {
        pages.set(
          page,
          items.map((r) => (ids.has(r.id) ? { ...r, excluded } : r)),
        )
      }
    }
  }

  async function setExcluded(target: ExcludeTarget, excluded: boolean, ids?: ReadonlySet<number>) {
    const id = planId.value
    if (id === null) return
    try {
      const counts = await api.setExcluded(id, target, excluded)
      if (planId.value !== id) return
      options.onCounts?.(counts)
      if (ids) applyLocal(ids, excluded)
      else await refreshKeepingView()
      await loadFolders()
    } catch (e) {
      options.onError?.(toAppError(e))
    }
  }

  /** Dopo un'esclusione per filtro le righe cambiano tutte: si ricarica senza perdere l'ordine. */
  async function refreshKeepingView() {
    const keep = activeIndex.value
    await refresh()
    setActive(keep)
  }

  /** Attiva/disattiva una singola riga (casella o barra spaziatrice). */
  function toggleRow(row: PlanItem) {
    if (!isActionable(row)) return Promise.resolve()
    return setExcluded({ Ids: [row.id] }, !row.excluded, new Set([row.id]))
  }

  /**
   * "Escludi" / "Includi" della barra strumenti: agiscono sulla selezione; se non c'è
   * nessuna selezione, su tutte le righe che soddisfano il filtro attivo.
   */
  function excludeSelectionOrMatching(excluded: boolean) {
    if (selection.value.size > 0) {
      const ids = new Set(selection.value)
      return setExcluded({ Ids: [...ids] }, excluded, ids)
    }
    if (filterActive.value) return setExcluded({ Matching: query.value }, excluded)
    return Promise.resolve()
  }

  const canBulk = computed(() => selection.value.size > 0 || filterActive.value)

  return {
    // stato
    sort,
    dir,
    status,
    text,
    total,
    loaded,
    folders,
    selection,
    activeIndex,
    query,
    filterActive,
    canBulk,
    // azioni
    rowAt,
    refresh,
    loadFolders,
    setSort,
    setStatus,
    setText,
    select,
    setActive,
    clearSelection,
    toggleRow,
    excludeSelectionOrMatching,
    isActionable,
  }
}

export type PlanTable = ReturnType<typeof createPlanTable>
