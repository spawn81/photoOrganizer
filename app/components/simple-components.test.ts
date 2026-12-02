import { mount } from '@vue/test-utils'
import { effectScope, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useThrottledText } from '../composables/useThrottledText'
import { classifyDrop } from '../utils/drop'
import { buildTree } from '../utils/tree'
import { COLUMNS, clampWidth } from '../utils/columns'
import BaseField from './BaseField.vue'
import BaseSelect from './BaseSelect.vue'
import DestTree from './DestTree.vue'
import DropZone from './DropZone.vue'
import FolderField from './FolderField.vue'
import StatusCell from './StatusCell.vue'
import type { PlanStatus } from '../bindings'

describe('classifyDrop (R1.2, R1.3)', () => {
  it('un solo elemento è accettato come percorso', () => {
    expect(classifyDrop(['/Users/leon/Foto'])).toEqual({
      kind: 'ok',
      path: { text: '/Users/leon/Foto', raw: null },
    })
  })

  it('più elementi, nessun elemento o dati assenti sono rifiutati', () => {
    expect(classifyDrop(['/a', '/b']).kind).toBe('reject')
    expect(classifyDrop([]).kind).toBe('reject')
    expect(classifyDrop(undefined).kind).toBe('reject')
    expect(classifyDrop(['']).kind).toBe('reject')
  })
})

describe('buildTree', () => {
  it('somma i conteggi nelle cartelle intermedie e ordina in modo naturale', () => {
    const rows = buildTree([
      { path: '2024/10', count: 4 },
      { path: '2024/03', count: 5 },
      { path: '2023/12', count: 2 },
    ])
    expect(rows.map((r) => [r.path, r.depth, r.count])).toEqual([
      ['2023', 0, 2],
      ['2023/12', 1, 2],
      ['2024', 0, 9],
      ['2024/03', 1, 5],
      ['2024/10', 1, 4],
    ])
    expect(rows[3]!.name).toBe('03')
  })

  it('gestisce nomi con spazi e trattino (struttura "03 - marzo")', () => {
    const rows = buildTree([{ path: '2024/03 - marzo', count: 1 }])
    expect(rows.map((r) => r.name)).toEqual(['2024', '03 - marzo'])
  })

  it('senza cartelle non produce righe', () => {
    expect(buildTree([])).toEqual([])
  })
})

describe('colonne', () => {
  it('la larghezza non scende sotto il minimo e la colonna fissa non cambia', () => {
    const name = COLUMNS.find((c) => c.key === 'name')!
    const include = COLUMNS.find((c) => c.key === 'include')!
    expect(clampWidth(name, 10)).toBe(name.min)
    expect(clampWidth(name, 333.4)).toBe(333)
    expect(clampWidth(include, 500)).toBe(include.initial)
  })
})

describe('useThrottledText', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('passa il primo valore e poi al massimo uno al secondo, con quello finale garantito', async () => {
    vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
    const scope = effectScope()
    const source = ref('0')
    const text = scope.run(() => useThrottledText(source, 1000))!
    expect(text.value).toBe('0')

    for (const v of ['1', '2', '3', '4', '5']) {
      source.value = v
      await nextTick()
      vi.advanceTimersByTime(100)
    }
    // Dopo 500 ms: ancora il primo valore; il watcher ha programmato un solo aggiornamento.
    expect(text.value).toBe('1')

    vi.advanceTimersByTime(600)
    expect(text.value).toBe('5')
    scope.stop()
  })

  it('non aggiorna mai più di una volta nell’intervallo', async () => {
    vi.setSystemTime(new Date('2026-01-01T00:00:00Z'))
    const scope = effectScope()
    const source = ref('a')
    const seen: string[] = []
    const text = scope.run(() => useThrottledText(source, 1000))!
    const { watch } = await import('vue')
    scope.run(() => watch(text, (v) => seen.push(v), { flush: 'sync' }))
    for (let i = 0; i < 40; i++) {
      source.value = `v${i}`
      await nextTick()
      vi.advanceTimersByTime(50) // 40 cambi in 2 secondi
    }
    vi.advanceTimersByTime(1000)
    expect(seen.length).toBeLessThanOrEqual(3)
    expect(text.value).toBe('v39')
    scope.stop()
  })
})

describe('StatusCell', () => {
  const cases: Array<[PlanStatus, string]> = [
    ['Ok', 'dot'],
    ['Conflict', 'diamond'],
    ['Duplicate', 'square'],
    ['NoDate', 'ring'],
    ['Ignored', 'dash'],
    ['AlreadyInPlace', 'check'],
  ]

  it.each(cases)('%s ha la sua forma ed è sempre accompagnato dal testo', (status, shape) => {
    const w = mount(StatusCell, { props: { status, label: `testo-${status}` } })
    expect(w.get('svg').attributes('data-shape')).toBe(shape)
    expect(w.get('svg').attributes('aria-hidden')).toBe('true')
    expect(w.text()).toBe(`testo-${status}`)
  })

  it('ogni stato ha una forma diversa (non solo il colore)', () => {
    expect(new Set(cases.map(([, shape]) => shape)).size).toBe(cases.length)
  })
})

describe('DestTree', () => {
  it('mostra anni e mesi con i totali', () => {
    const w = mount(DestTree, {
      props: {
        title: 'Struttura',
        emptyText: 'Nessuna cartella',
        folders: [
          { path: '2024/03', count: 5 },
          { path: '2024/04', count: 2 },
        ],
      },
    })
    const items = w.findAll('li').map((li) => li.findAll('span').map((s) => s.text()))
    expect(items).toEqual([
      ['2024', '7'],
      ['03', '5'],
      ['04', '2'],
    ])
    expect(w.get('section').attributes('aria-label')).toBe('Struttura')
  })

  it('senza cartelle mostra il messaggio', () => {
    const w = mount(DestTree, { props: { title: 'S', emptyText: 'Nessuna cartella', folders: [] } })
    expect(w.text()).toContain('Nessuna cartella')
    expect(w.find('ul').exists()).toBe(false)
  })
})

describe('DropZone', () => {
  const props = { title: 'Trascina qui', description: 'Spiegazione', buttonLabel: 'Scegli' }

  it('spiega in una riga cosa succede e offre il pulsante', async () => {
    const w = mount(DropZone, { props })
    expect(w.text()).toContain('Trascina qui')
    expect(w.text()).toContain('Spiegazione')
    await w.get('button').trigger('click')
    expect(w.emitted('pick')).toHaveLength(1)
  })

  it('durante il trascinamento cambia aspetto', () => {
    const idle = mount(DropZone, { props })
    const active = mount(DropZone, { props: { ...props, active: true } })
    expect(idle.html()).toContain('border-control')
    expect(active.html()).toContain('border-accent')
  })

  it('un rilascio non valido compare come avviso annunciato', () => {
    const w = mount(DropZone, {
      props: { ...props, rejectTitle: 'Serve una cartella', rejectBody: 'x' },
    })
    expect(w.get('[role="alert"]').text()).toContain('Serve una cartella')
    expect(mount(DropZone, { props }).find('[role="alert"]').exists()).toBe(false)
  })
})

describe('FolderField', () => {
  const folder = { path: { text: '/Users/leon/Foto', raw: null }, name: 'Foto' }

  it('senza cartella mostra il testo vuoto', () => {
    const w = mount(FolderField, {
      props: {
        label: 'Cartella',
        folder: null,
        emptyText: 'Nessuna cartella',
        actionLabel: 'Scegli…',
      },
    })
    expect(w.text()).toContain('Nessuna cartella')
    expect(w.text()).toContain('Scegli…')
  })

  it('con una cartella mostra nome e percorso completo, selezionabile', () => {
    const w = mount(FolderField, {
      props: { label: 'Cartella', folder, emptyText: 'x', actionLabel: 'Cambia' },
    })
    expect(w.text()).toContain('Foto')
    expect(w.text()).toContain('/Users/leon/Foto')
    expect(w.find('[data-selectable]').exists()).toBe(true)
  })

  it('emette pick e reset', async () => {
    const w = mount(FolderField, {
      props: {
        label: 'Dest',
        folder,
        emptyText: 'x',
        actionLabel: 'Cambia',
        resetLabel: 'Usa la sorgente',
      },
    })
    const buttons = w.findAll('button')
    await buttons[0]!.trigger('click')
    await buttons[1]!.trigger('click')
    expect(w.emitted('pick')).toHaveLength(1)
    expect(w.emitted('reset')).toHaveLength(1)
  })

  it('disabilitato durante un’operazione', () => {
    const w = mount(FolderField, {
      props: { label: 'x', folder, emptyText: 'x', actionLabel: 'Cambia', disabled: true },
    })
    expect(w.get('button').attributes('disabled')).toBeDefined()
  })
})

describe('etichette nascoste (campi della barra degli strumenti)', () => {
  it('BaseField e BaseSelect nascondono l’etichetta alla vista ma non ai lettori di schermo', () => {
    const f = mount(BaseField, { props: { modelValue: '', label: 'Cerca', hideLabel: true } })
    expect(f.get('label').classes()).toContain('sr-only')
    expect(f.get('label').text()).toBe('Cerca')
    const s = mount(BaseSelect, {
      props: {
        modelValue: null,
        label: 'Stato',
        hideLabel: true,
        options: [{ value: null, label: 'Tutti' }],
      },
    })
    expect(s.get('label').classes()).toContain('sr-only')
  })
})
