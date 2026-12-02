import { flushPromises, mount } from '@vue/test-utils'
import { effectScope, ref } from 'vue'
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ExcludeTarget, PlanCounts, PlanItem, PlanPage, PlanQuery } from '../bindings'
import { createPlanTable } from '../composables/usePlanTable'
import { resetLangForTests, useT } from '../composables/useT'
import PreviewTable from './PreviewTable.vue'

const item = (id: number, over: Partial<PlanItem> = {}): PlanItem => ({
  id,
  name: `IMG_${String(id).padStart(6, '0')}.jpg`,
  date: { date: { year: 2024, month: 3, day: 15 }, source: 'Exif' },
  dest_rel: `2024/03/IMG_${String(id).padStart(6, '0')}.jpg`,
  status: 'Ok',
  action: 'Move',
  excluded: false,
  ...over,
})

const counts = (): PlanCounts => ({
  total: 0,
  ok: 0,
  conflict: 0,
  duplicate: 0,
  no_date: 0,
  ignored: 0,
  already_in_place: 0,
  excluded: 1,
  will_run: 0,
})

// happy-dom non calcola il layout: il virtualizzatore legge `offsetWidth/offsetHeight`
// dell'area di scorrimento, quindi si simula una finestra di 900×280 px.
const originals: Record<string, PropertyDescriptor | undefined> = {}
beforeAll(() => {
  for (const [prop, value] of [
    ['offsetWidth', 900],
    ['offsetHeight', 280],
    ['clientHeight', 280],
  ] as const) {
    originals[prop] = Object.getOwnPropertyDescriptor(HTMLElement.prototype, prop)
    Object.defineProperty(HTMLElement.prototype, prop, { configurable: true, get: () => value })
  }
})
afterAll(() => {
  for (const [prop, desc] of Object.entries(originals)) {
    if (desc) Object.defineProperty(HTMLElement.prototype, prop, desc)
    else Reflect.deleteProperty(HTMLElement.prototype, prop)
  }
})

function setup(n = 500, overrides: Record<number, Partial<PlanItem>> = {}) {
  const queryPlan = vi.fn(
    async (_id: number, _q: PlanQuery, offset: number, limit: number): Promise<PlanPage> => ({
      items: Array.from({ length: Math.max(0, Math.min(limit, n - offset)) }, (_, i) =>
        item(offset + i, overrides[offset + i]),
      ),
      total: n,
    }),
  )
  const setExcluded = vi.fn(async (_id: number, _t: ExcludeTarget, _e: boolean) => counts())
  const planFolders = vi.fn(async () => [
    { path: '2024/03', count: 5 },
    { path: '2024/04', count: 2 },
  ])
  const scope = effectScope()
  const table = scope.run(() =>
    createPlanTable(ref<number | null>(1), {
      deps: { api: { queryPlan, setExcluded, planFolders } },
    }),
  )!
  return { table, queryPlan, setExcluded, planFolders }
}

async function mountTable(
  n = 500,
  props: Record<string, unknown> = {},
  overrides: Record<number, Partial<PlanItem>> = {},
) {
  const s = setup(n, overrides)
  await s.table.refresh()
  const w = mount(PreviewTable, {
    props: { table: s.table, ...props },
    attachTo: document.body,
  })
  await flushPromises()
  return { w, ...s }
}

const rows = (w: ReturnType<typeof mount>) => w.findAll('[role="row"][data-index]')

describe('PreviewTable', () => {
  beforeEach(resetLangForTests)

  it('è una griglia accessibile con il numero totale di righe (intestazione inclusa)', async () => {
    const { w } = await mountTable(500)
    const grid = w.get('[role="grid"]')
    expect(grid.attributes('aria-rowcount')).toBe('501')
    expect(grid.attributes('aria-colcount')).toBe('6')
    expect(grid.attributes('aria-label')).toBe('Anteprima dei file')
    expect(grid.attributes('tabindex')).toBe('0')
    w.unmount()
  })

  it('ha sei intestazioni e quelle ordinabili hanno aria-sort', async () => {
    const { w } = await mountTable(50)
    const headers = w.findAll('[role="columnheader"]')
    expect(headers).toHaveLength(6)
    const sortable = headers.filter((h) => h.attributes('aria-sort') !== undefined)
    expect(sortable).toHaveLength(5)
    expect(headers.find((h) => h.text().includes('File'))!.attributes('aria-sort')).toBe(
      'ascending',
    )
    expect(headers.find((h) => h.text() === 'Data')!.attributes('aria-sort')).toBe('none')
    w.unmount()
  })

  it('con 100.000 righe nel DOM ce ne sono solo poche decine', async () => {
    const { w, table } = await mountTable(100_000)
    expect(table.total.value).toBe(100_000)
    const n = rows(w).length
    expect(n).toBeGreaterThan(0)
    expect(n).toBeLessThan(100)
    expect(w.get('[role="grid"]').attributes('aria-rowcount')).toBe('100001')
    w.unmount()
  })

  it('le righe sono alte 28 px e posizionate una sotto l’altra', async () => {
    const { w } = await mountTable(100)
    const r = rows(w)
    expect(r[0]!.attributes('style')).toContain('height: 28px')
    expect(r[0]!.attributes('style')).toContain('translateY(0px)')
    expect(r[1]!.attributes('style')).toContain('translateY(28px)')
    expect(r[0]!.attributes('aria-rowindex')).toBe('2')
    w.unmount()
  })

  it('mostra nome, data, fonte, destinazione e stato con forma e testo', async () => {
    const { w } = await mountTable(10, {}, { 1: { status: 'Conflict', action: 'RenameThenMove' } })
    const first = rows(w)[0]!
    const cells = first.findAll('[role="gridcell"]').map((c) => c.text())
    expect(cells[1]).toBe('IMG_000000.jpg')
    expect(cells[2]).toBe('15/03/2024')
    expect(cells[3]).toBe('EXIF')
    expect(cells[4]).toBe('2024/03/IMG_000000.jpg')
    expect(cells[5]).toBe('Ok')
    const second = rows(w)[1]!
    expect(second.get('svg').attributes('data-shape')).toBe('diamond')
    expect(second.text()).toContain('Conflitto')
    w.unmount()
  })

  it('una riga senza data mostra un trattino e nessuna fonte', async () => {
    const { w } = await mountTable(
      3,
      {},
      { 0: { date: null, dest_rel: null, status: 'NoDate', action: 'Skip' } },
    )
    const cells = rows(w)[0]!
      .findAll('[role="gridcell"]')
      .map((c) => c.text())
    expect(cells[2]).toBe('—')
    expect(cells[3]).toBe('')
    expect(cells[4]).toBe('—')
    expect(cells[5]).toBe('Senza data')
    w.unmount()
  })

  it('i testi seguono la lingua scelta', async () => {
    useT().setLang('cs')
    const { w } = await mountTable(3, {}, { 0: { status: 'Duplicate', action: 'Skip' } })
    expect(w.text()).toContain('Soubor')
    expect(w.text()).toContain('Duplikát')
    expect(rows(w)[0]!.text()).toContain('15. 03. 2024'.replace(/ /g, ' '))
    w.unmount()
  })

  it('cliccare un’intestazione ordina e aggiorna aria-sort', async () => {
    const { w, queryPlan } = await mountTable(50)
    const dataHeader = w.findAll('[role="columnheader"]').find((h) => h.text() === 'Data')!
    await dataHeader.get('button').trigger('click')
    await flushPromises()
    expect(queryPlan.mock.calls.at(-1)![1]).toMatchObject({ sort: 'Date', dir: 'Asc' })
    expect(dataHeader.attributes('aria-sort')).toBe('ascending')
    await dataHeader.get('button').trigger('click')
    await flushPromises()
    expect(dataHeader.attributes('aria-sort')).toBe('descending')
    w.unmount()
  })

  it('la casella esclude la riga e il click sulla casella non la seleziona', async () => {
    const { w, setExcluded, table } = await mountTable(10)
    const box = rows(w)[2]!.get('input[type="checkbox"]')
    expect((box.element as HTMLInputElement).checked).toBe(true)
    await box.setValue(false)
    await flushPromises()
    expect(setExcluded).toHaveBeenCalledWith(1, { Ids: [2] }, true)
    expect((rows(w)[2]!.get('input').element as HTMLInputElement).checked).toBe(false)
    expect(table.selection.value.size).toBe(0)
    w.unmount()
  })

  it('le righe che non verranno eseguite hanno la casella spenta e disabilitata', async () => {
    const { w } = await mountTable(
      4,
      {},
      {
        0: { status: 'Duplicate', action: 'Skip' },
        1: { status: 'NoDate', action: 'Skip', date: null },
        2: { status: 'AlreadyInPlace', action: 'Skip' },
      },
    )
    for (let i = 0; i < 3; i++) {
      const box = rows(w)[i]!.get('input').element as HTMLInputElement
      expect(box.checked, `riga ${i}`).toBe(false)
      expect(box.disabled, `riga ${i}`).toBe(true)
    }
    expect((rows(w)[3]!.get('input').element as HTMLInputElement).disabled).toBe(false)
    w.unmount()
  })

  it('le righe escluse sono attenuate', async () => {
    const { w } = await mountTable(3, {}, { 1: { excluded: true } })
    expect(rows(w)[1]!.classes()).toContain('text-text-2')
    expect(rows(w)[0]!.classes()).not.toContain('text-text-2')
    w.unmount()
  })

  it('sola lettura (esecuzione in corso): nessuna modifica possibile', async () => {
    const { w, setExcluded } = await mountTable(5, { readOnly: true })
    expect(w.get('[role="grid"]').attributes('aria-readonly')).toBe('true')
    expect((rows(w)[0]!.get('input').element as HTMLInputElement).disabled).toBe(true)
    for (const b of w.findAll('button').filter((x) => /Escludi|Includi/.test(x.text()))) {
      expect(b.attributes('disabled')).toBeDefined()
    }
    await w.get('[role="grid"]').trigger('keydown', { key: ' ' })
    expect(setExcluded).not.toHaveBeenCalled()
    w.unmount()
  })

  describe('tastiera (N5)', () => {
    it('le frecce spostano la riga attiva e aria-activedescendant la indica', async () => {
      const { w, table } = await mountTable(50)
      const grid = w.get('[role="grid"]')
      const first = grid.attributes('aria-activedescendant')
      expect(first).toBeTruthy()
      await grid.trigger('keydown', { key: 'ArrowDown' })
      await grid.trigger('keydown', { key: 'ArrowDown' })
      expect(table.activeIndex.value).toBe(2)
      expect(grid.attributes('aria-activedescendant')).not.toBe(first)
      await grid.trigger('keydown', { key: 'ArrowUp' })
      expect(table.activeIndex.value).toBe(1)
      await grid.trigger('keydown', { key: 'ArrowUp' })
      await grid.trigger('keydown', { key: 'ArrowUp' })
      expect(table.activeIndex.value).toBe(0) // non esce dai limiti
      w.unmount()
    })

    it('Home e End vanno alla prima e all’ultima riga', async () => {
      const { w, table } = await mountTable(50)
      const grid = w.get('[role="grid"]')
      await grid.trigger('keydown', { key: 'End' })
      expect(table.activeIndex.value).toBe(49)
      await grid.trigger('keydown', { key: 'Home' })
      expect(table.activeIndex.value).toBe(0)
      w.unmount()
    })

    it('la barra spaziatrice esclude e riabilita la riga attiva', async () => {
      const { w, setExcluded } = await mountTable(10)
      const grid = w.get('[role="grid"]')
      await grid.trigger('keydown', { key: 'ArrowDown' })
      await grid.trigger('keydown', { key: ' ' })
      await flushPromises()
      expect(setExcluded).toHaveBeenLastCalledWith(1, { Ids: [1] }, true)
      await grid.trigger('keydown', { key: ' ' })
      await flushPromises()
      expect(setExcluded).toHaveBeenLastCalledWith(1, { Ids: [1] }, false)
      w.unmount()
    })

    it('Maiusc+freccia seleziona un intervallo', async () => {
      const { w, table } = await mountTable(50)
      const grid = w.get('[role="grid"]')
      await grid.trigger('keydown', { key: 'ArrowDown', shiftKey: true })
      await grid.trigger('keydown', { key: 'ArrowDown', shiftKey: true })
      await flushPromises()
      expect([...table.selection.value].sort((a, b) => a - b)).toEqual([0, 1, 2])
      w.unmount()
    })

    it('i tasti non gestiti non vengono bloccati', async () => {
      const { w } = await mountTable(5)
      const ev = new KeyboardEvent('keydown', { key: 'Tab', cancelable: true, bubbles: true })
      w.get('[role="grid"]').element.dispatchEvent(ev)
      expect(ev.defaultPrevented).toBe(false)
      w.unmount()
    })

    it('le frecce non fanno nulla senza righe', async () => {
      const { w, table } = await mountTable(0)
      await w.get('[role="grid"]').trigger('keydown', { key: 'ArrowDown' })
      expect(table.activeIndex.value).toBe(0)
      expect(w.get('[role="grid"]').attributes('aria-activedescendant')).toBeUndefined()
      w.unmount()
    })
  })

  describe('selezione con il mouse', () => {
    it('click seleziona, Ctrl aggiunge, Maiusc estende', async () => {
      const { w, table } = await mountTable(30)
      await rows(w)[2]!.trigger('click')
      expect([...table.selection.value]).toEqual([2])
      await rows(w)[5]!.trigger('click', { ctrlKey: true })
      expect([...table.selection.value].sort((a, b) => a - b)).toEqual([2, 5])
      await rows(w)[8]!.trigger('click', { shiftKey: true })
      await flushPromises()
      expect([...table.selection.value].sort((a, b) => a - b)).toEqual([5, 6, 7, 8])
      w.unmount()
    })

    it('la riga selezionata ha aria-selected e un segno oltre al colore', async () => {
      const { w } = await mountTable(10)
      await rows(w)[1]!.trigger('click')
      const sel = rows(w)[1]!
      expect(sel.attributes('aria-selected')).toBe('true')
      expect(sel.classes().join(' ')).toContain('inset_2px_0_0')
      expect(rows(w)[0]!.attributes('aria-selected')).toBe('false')
      w.unmount()
    })
  })

  describe('colonne ridimensionabili', () => {
    const sep = (w: ReturnType<typeof mount>, i: number) => w.findAll('[role="separator"]')[i]!

    it('con la tastiera: ← e → cambiano la larghezza, mai sotto il minimo', async () => {
      const { w } = await mountTable(5)
      const s = sep(w, 0) // colonna "File"
      const start = Number(s.attributes('aria-valuenow'))
      await s.trigger('keydown', { key: 'ArrowRight' })
      expect(Number(s.attributes('aria-valuenow'))).toBe(start + 8)
      await s.trigger('keydown', { key: 'ArrowRight', shiftKey: true })
      expect(Number(s.attributes('aria-valuenow'))).toBe(start + 8 + 32)
      for (let i = 0; i < 100; i++) await s.trigger('keydown', { key: 'ArrowLeft', shiftKey: true })
      expect(Number(s.attributes('aria-valuenow'))).toBe(Number(s.attributes('aria-valuemin')))
      w.unmount()
    })

    it('la larghezza si applica a intestazione e righe', async () => {
      const { w } = await mountTable(5)
      const before = w.get('[role="row"]').attributes('style')
      await sep(w, 0).trigger('keydown', { key: 'ArrowRight', shiftKey: true })
      const after = w.get('[role="row"]').attributes('style')
      expect(after).not.toBe(before)
      expect(rows(w)[0]!.attributes('style')).toContain('272px')
      w.unmount()
    })

    it('la colonna della casella non ha maniglia e ogni maniglia ha un nome', async () => {
      const { w } = await mountTable(5)
      const seps = w.findAll('[role="separator"]')
      expect(seps).toHaveLength(5)
      for (const s of seps) {
        expect(s.attributes('aria-label')).toMatch(/Ridimensiona la colonna/)
        expect(s.attributes('tabindex')).toBe('0')
      }
      w.unmount()
    })

    it('le frecce sulla maniglia non spostano la riga attiva della griglia', async () => {
      const { w, table } = await mountTable(5)
      await sep(w, 0).trigger('keydown', { key: 'ArrowRight' })
      expect(table.activeIndex.value).toBe(0)
      w.unmount()
    })
  })

  describe('barra strumenti', () => {
    it('il filtro per stato ha tutti gli stati e interroga Rust', async () => {
      const { w, queryPlan } = await mountTable(20)
      const select = w.get('select')
      const labels = select.findAll('option').map((o) => o.text())
      expect(labels).toEqual([
        'Tutti gli stati',
        'Ok',
        'Conflitto',
        'Duplicato',
        'Senza data',
        'Ignorato',
        'Già a posto',
      ])
      await select.setValue('3')
      await flushPromises()
      expect(queryPlan.mock.calls.at(-1)![1].status).toBe('Duplicate')
      w.unmount()
    })

    it('mostra il numero di righe', async () => {
      const { w } = await mountTable(1)
      expect(w.text()).toContain('1 riga')
      w.unmount()
      const b = await mountTable(12345)
      expect(b.w.text().replace(/\s/g, ' ')).toContain('12.345 righe')
      b.w.unmount()
    })

    it('"Escludi/Includi" sono disabilitati senza selezione né filtro e si abilitano con una selezione', async () => {
      const { w, setExcluded } = await mountTable(10)
      const bulk = () =>
        w.findAll('button').filter((x) => /Escludi selezionati|Includi selezionati/.test(x.text()))
      expect(bulk()).toHaveLength(2)
      for (const b of bulk()) expect(b.attributes('disabled')).toBeDefined()
      await rows(w)[0]!.trigger('click')
      await rows(w)[2]!.trigger('click', { shiftKey: true })
      await flushPromises()
      for (const b of bulk()) expect(b.attributes('disabled')).toBeUndefined()
      await bulk()[0]!.trigger('click')
      await flushPromises()
      expect(setExcluded).toHaveBeenCalledWith(1, { Ids: [0, 1, 2] }, true)
      w.unmount()
    })

    it('il campo di ricerca ha un’etichetta per i lettori di schermo', async () => {
      const { w } = await mountTable(3)
      const input = w.get('input[type="text"]')
      const label = w.get(`label[for="${input.attributes('id')}"]`)
      expect(label.classes()).toContain('sr-only')
      expect(label.text()).toBe('Cerca')
      w.unmount()
    })

    it('"Struttura" apre e chiude l’albero delle cartelle', async () => {
      const { w } = await mountTable(10)
      const toggle = w.findAll('button').find((b) => b.text() === 'Struttura')!
      expect(toggle.attributes('aria-expanded')).toBe('false')
      expect(w.find('aside').exists()).toBe(false)
      await toggle.trigger('click')
      expect(toggle.attributes('aria-expanded')).toBe('true')
      const tree = w.get('aside')
      expect(tree.text()).toContain('2024')
      expect(tree.text()).toContain('04')
      expect(toggle.attributes('aria-controls')).toBe(tree.attributes('id'))
      await toggle.trigger('click')
      expect(w.find('aside').exists()).toBe(false)
      w.unmount()
    })
  })

  it('senza risultati mostra il messaggio, ma non prima del caricamento', async () => {
    const s = setup(0)
    const w = mount(PreviewTable, {
      props: { table: s.table },
      attachTo: document.body,
    })
    expect(w.text()).not.toContain('Nessun file corrisponde')
    await s.table.refresh()
    await flushPromises()
    expect(w.text()).toContain('Nessun file corrisponde')
    w.unmount()
  })
})
