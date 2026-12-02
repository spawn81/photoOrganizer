import { effectScope, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ExcludeTarget, PlanCounts, PlanItem, PlanPage, PlanQuery } from '../bindings'
import { PAGE_SIZE, SEARCH_DEBOUNCE_MS, createPlanTable } from './usePlanTable'

const item = (id: number, over: Partial<PlanItem> = {}): PlanItem => ({
  id,
  name: `IMG_${String(id).padStart(5, '0')}.jpg`,
  date: { date: { year: 2024, month: 3, day: 15 }, source: 'Exif' },
  dest_rel: `2024/03/IMG_${id}.jpg`,
  status: 'Ok',
  action: 'Move',
  excluded: false,
  ...over,
})

const counts = (over: Partial<PlanCounts> = {}): PlanCounts => ({
  total: 1000,
  ok: 1000,
  conflict: 0,
  duplicate: 0,
  no_date: 0,
  ignored: 0,
  already_in_place: 0,
  excluded: 0,
  will_run: 1000,
  ...over,
})

/** Piano finto con `n` righe, paginato come fa Rust. */
function fakeApi(n = 1000) {
  const queryPlan = vi.fn(
    async (_id: number, _q: PlanQuery, offset: number, limit: number): Promise<PlanPage> => ({
      items: Array.from({ length: Math.max(0, Math.min(limit, n - offset)) }, (_, i) =>
        item(offset + i),
      ),
      total: n,
    }),
  )
  const setExcluded = vi.fn(async (_id: number, _t: ExcludeTarget, _e: boolean) =>
    counts({ excluded: 1 }),
  )
  const planFolders = vi.fn(async (_id: number) => [{ path: '2024/03', count: n }])
  return { api: { queryPlan, setExcluded, planFolders }, queryPlan, setExcluded, planFolders }
}

function make(n = 1000, planId: number | null = 1) {
  const f = fakeApi(n)
  const id = ref<number | null>(planId)
  const onCounts = vi.fn()
  const onError = vi.fn()
  const scope = effectScope()
  const table = scope.run(() => createPlanTable(id, { deps: { api: f.api }, onCounts, onError }))!
  return { ...f, table, id, onCounts, onError, scope }
}

describe('caricamento a pagine', () => {
  it('refresh carica la prima pagina e il totale, senza chiedere altro', async () => {
    const { table, queryPlan } = make(1000)
    await table.refresh()
    expect(table.total.value).toBe(1000)
    expect(queryPlan).toHaveBeenCalledTimes(1)
    expect(queryPlan.mock.calls[0]!.slice(2)).toEqual([0, PAGE_SIZE])
    expect(table.rowAt(0)?.id).toBe(0)
    expect(table.rowAt(PAGE_SIZE - 1)?.id).toBe(PAGE_SIZE - 1)
  })

  it('una riga fuori cache avvia il caricamento della sua pagina, una sola volta', async () => {
    const { table, queryPlan } = make(1000)
    await table.refresh()
    expect(table.rowAt(450)).toBeUndefined()
    table.rowAt(451)
    table.rowAt(452)
    await vi.waitFor(() => expect(table.rowAt(450)?.id).toBe(450))
    const pageCalls = queryPlan.mock.calls.filter((c) => c[2] === 400)
    expect(pageCalls).toHaveLength(1)
  })

  it('senza piano non chiede nulla', async () => {
    const { table, queryPlan } = make(1000, null)
    await table.refresh()
    expect(queryPlan).not.toHaveBeenCalled()
    expect(table.total.value).toBe(0)
    expect(table.rowAt(0)).toBeUndefined()
  })

  it('con 100.000 righe in cache restano solo le pagine toccate', async () => {
    const { table, queryPlan } = make(100_000)
    await table.refresh()
    for (const i of [50_000, 99_999]) {
      table.rowAt(i)
      await vi.waitFor(() => expect(table.rowAt(i)).toBeDefined())
    }
    expect(queryPlan).toHaveBeenCalledTimes(3) // pagina 0 + le due richieste
    expect(table.total.value).toBe(100_000)
  })

  it('un errore del comando viene segnalato e non blocca la tabella', async () => {
    const { table, api, onError } = make(10)
    api.queryPlan.mockRejectedValueOnce({ code: 'plan_not_found', detail: null })
    await table.refresh()
    expect(onError).toHaveBeenCalledWith({ code: 'plan_not_found', detail: null })
    expect(table.total.value).toBe(0)
  })
})

describe('ordinamento, filtro e ricerca', () => {
  it('cliccare la stessa colonna inverte la direzione, un’altra riparte da crescente', async () => {
    const { table, queryPlan } = make()
    await table.refresh()
    await table.setSort('Date')
    expect([table.sort.value, table.dir.value]).toEqual(['Date', 'Asc'])
    await table.setSort('Date')
    expect(table.dir.value).toBe('Desc')
    await table.setSort('Dest')
    expect([table.sort.value, table.dir.value]).toEqual(['Dest', 'Asc'])
    const last = queryPlan.mock.calls.at(-1)![1]
    expect(last).toMatchObject({ sort: 'Dest', dir: 'Asc', status: null, text: null })
  })

  it('cambiare ordine scarta la cache e rilegge dall’inizio', async () => {
    const { table, queryPlan } = make()
    await table.refresh()
    table.rowAt(450)
    await vi.waitFor(() => expect(table.rowAt(450)).toBeDefined())
    queryPlan.mockClear()
    await table.setSort('Status')
    // Solo la pagina 0: le altre si chiedono quando servono (rowAt ne avvia il caricamento).
    expect(queryPlan).toHaveBeenCalledTimes(1)
    expect(table.rowAt(450)).toBeUndefined()
  })

  it('il filtro per stato è inviato a Rust', async () => {
    const { table, queryPlan } = make()
    await table.refresh()
    await table.setStatus('Conflict')
    expect(queryPlan.mock.calls.at(-1)![1].status).toBe('Conflict')
    expect(table.filterActive.value).toBe(true)
    await table.setStatus(null)
    expect(table.filterActive.value).toBe(false)
  })

  describe('con il tempo simulato', () => {
    beforeEach(() => vi.useFakeTimers())
    afterEach(() => vi.useRealTimers())

    it('la ricerca aspetta che si smetta di digitare', async () => {
      const { table, queryPlan } = make()
      await table.refresh()
      queryPlan.mockClear()
      table.setText('i')
      table.setText('im')
      table.setText('img')
      vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS - 1)
      expect(queryPlan).not.toHaveBeenCalled()
      vi.advanceTimersByTime(2)
      await vi.waitFor(() => expect(queryPlan).toHaveBeenCalledTimes(1))
      expect(queryPlan.mock.calls[0]![1].text).toBe('img')
    })

    it('una ricerca vuota o di soli spazi non è un filtro', async () => {
      const { table } = make()
      table.setText('   ')
      expect(table.query.value.text).toBeNull()
      expect(table.filterActive.value).toBe(false)
    })
  })

  it('una risposta superata non sovrascrive quella nuova', async () => {
    const f = fakeApi(1000)
    let releaseOld: (p: PlanPage) => void = () => {}
    f.queryPlan.mockImplementationOnce(
      () => new Promise<PlanPage>((resolve) => (releaseOld = resolve)),
    )
    const id = ref<number | null>(1)
    const table = createPlanTable(id, { deps: { api: f.api } })
    const first = table.refresh() // risposta lenta, ordine Name
    await nextTick()
    await table.setSort('Date') // nuova richiesta, risposta rapida
    expect(table.rowAt(0)?.id).toBe(0)
    releaseOld({ items: [item(999)], total: 1 }) // arriva in ritardo
    await first
    expect(table.rowAt(0)?.id).toBe(0)
    expect(table.total.value).toBe(1000)
  })
})

describe('selezione', () => {
  async function loaded() {
    const m = make(1000)
    await m.table.refresh()
    return m
  }

  it('un click seleziona solo quella riga', async () => {
    const { table } = await loaded()
    await table.select(3)
    expect([...table.selection.value]).toEqual([3])
    await table.select(5)
    expect([...table.selection.value]).toEqual([5])
    expect(table.activeIndex.value).toBe(5)
  })

  it('Ctrl/Cmd aggiunge e toglie', async () => {
    const { table } = await loaded()
    await table.select(1)
    await table.select(4, { toggle: true })
    expect([...table.selection.value].sort()).toEqual([1, 4])
    await table.select(1, { toggle: true })
    expect([...table.selection.value]).toEqual([4])
  })

  it('Maiusc seleziona l’intervallo dall’ultima riga cliccata, anche all’indietro', async () => {
    const { table } = await loaded()
    await table.select(2)
    await table.select(5, { range: true })
    expect([...table.selection.value].sort((a, b) => a - b)).toEqual([2, 3, 4, 5])
    await table.select(0, { range: true })
    expect([...table.selection.value].sort((a, b) => a - b)).toEqual([0, 1, 2])
  })

  it('un intervallo su più pagine carica quelle che servono', async () => {
    const { table } = await loaded()
    await table.select(195)
    await table.select(205, { range: true })
    expect(table.selection.value.size).toBe(11)
    expect(table.selection.value.has(205)).toBe(true)
  })

  it('l’indice attivo resta nei limiti', async () => {
    const { table } = await loaded()
    table.setActive(-5)
    expect(table.activeIndex.value).toBe(0)
    table.setActive(5000)
    expect(table.activeIndex.value).toBe(999)
  })

  it('cambiare filtro azzera la selezione', async () => {
    const { table } = await loaded()
    await table.select(3)
    await table.setStatus('Ok')
    expect(table.selection.value.size).toBe(0)
  })
})

describe('esclusioni', () => {
  it('la casella di una riga invia l’id e aggiorna la cache locale e i conteggi', async () => {
    const { table, setExcluded, onCounts } = make()
    await table.refresh()
    await table.toggleRow(table.rowAt(7)!)
    expect(setExcluded).toHaveBeenCalledWith(1, { Ids: [7] }, true)
    expect(table.rowAt(7)?.excluded).toBe(true)
    expect(table.rowAt(8)?.excluded).toBe(false)
    expect(onCounts).toHaveBeenCalledWith(expect.objectContaining({ excluded: 1 }))
    await table.toggleRow(table.rowAt(7)!)
    expect(setExcluded).toHaveBeenLastCalledWith(1, { Ids: [7] }, false)
    expect(table.rowAt(7)?.excluded).toBe(false)
  })

  it('le righe che l’esecuzione non tocca non si possono escludere', async () => {
    const f = fakeApi(3)
    f.queryPlan.mockResolvedValueOnce({
      items: [
        item(0, { status: 'NoDate', action: 'Skip' }),
        item(1, { status: 'Duplicate', action: 'Skip' }),
        item(2),
      ],
      total: 3,
    })
    const table = createPlanTable(ref(1), { deps: { api: f.api } })
    await table.refresh()
    await table.toggleRow(table.rowAt(0)!)
    await table.toggleRow(table.rowAt(1)!)
    expect(f.setExcluded).not.toHaveBeenCalled()
    expect(table.isActionable(table.rowAt(2))).toBe(true)
    expect(table.isActionable(table.rowAt(0))).toBe(false)
  })

  it('"Escludi" agisce sulla selezione', async () => {
    const { table, setExcluded } = make()
    await table.refresh()
    await table.select(1)
    await table.select(3, { range: true })
    await table.excludeSelectionOrMatching(true)
    const [, target, excluded] = setExcluded.mock.calls[0]!
    expect(target).toEqual({ Ids: [1, 2, 3] })
    expect(excluded).toBe(true)
    expect(table.rowAt(2)?.excluded).toBe(true)
  })

  it('senza selezione, con un filtro attivo, agisce su tutte le righe filtrate', async () => {
    const { table, setExcluded } = make()
    await table.refresh()
    await table.setStatus('Duplicate')
    expect(table.canBulk.value).toBe(true)
    await table.excludeSelectionOrMatching(true)
    const [, target] = setExcluded.mock.calls[0]!
    expect(target).toMatchObject({ Matching: { status: 'Duplicate' } })
  })

  it('senza selezione né filtro non fa nulla (evita di escludere tutto per sbaglio)', async () => {
    const { table, setExcluded } = make()
    await table.refresh()
    expect(table.canBulk.value).toBe(false)
    await table.excludeSelectionOrMatching(true)
    expect(setExcluded).not.toHaveBeenCalled()
  })

  it('dopo un’esclusione ricarica l’albero delle cartelle', async () => {
    const { table, planFolders } = make()
    await table.refresh()
    expect(planFolders).toHaveBeenCalledTimes(1)
    await table.toggleRow(table.rowAt(0)!)
    expect(planFolders).toHaveBeenCalledTimes(2)
    expect(table.folders.value).toEqual([{ path: '2024/03', count: 1000 }])
  })

  it('un cambio di piano durante la richiesta ignora la risposta', async () => {
    const { table, id, onCounts, api } = make()
    await table.refresh()
    let release: (c: PlanCounts) => void = () => {}
    api.setExcluded.mockImplementationOnce(() => new Promise<PlanCounts>((r) => (release = r)))
    const pending = table.toggleRow(table.rowAt(0)!)
    id.value = 2
    release(counts())
    await pending
    expect(onCounts).not.toHaveBeenCalled()
  })
})
