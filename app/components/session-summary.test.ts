import { mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ExecProgress, ExecResult, PlanCounts, UndoReport } from '../bindings'
import { resetLangForTests, useT } from '../composables/useT'
import { errorText, errorsToText } from '../utils/errors'
import SessionBar from './SessionBar.vue'
import SummaryPanel from './SummaryPanel.vue'

const counts = (over: Partial<PlanCounts> = {}): PlanCounts => ({
  total: 12,
  ok: 8,
  conflict: 2,
  duplicate: 1,
  no_date: 1,
  ignored: 0,
  already_in_place: 0,
  excluded: 0,
  will_run: 10,
  ...over,
})

const barProps = (over: Record<string, unknown> = {}) => ({
  phase: 'ready',
  stale: false,
  counts: counts(),
  stage: null,
  scanFound: 0,
  planProgress: { done: 0, total: 0 },
  progress: null,
  mode: 'Move',
  cancelled: false,
  canPreview: true,
  canOrganize: true,
  ...over,
})

const bar = (over: Record<string, unknown> = {}) =>
  mount(SessionBar, { props: barProps(over) as never })

const status = (w: ReturnType<typeof bar>) => w.get('[data-test="status"]').text()

describe('SessionBar', () => {
  beforeEach(resetLangForTests)

  it('senza cartella invita a sceglierla e l’anteprima è disabilitata', () => {
    const w = bar({ phase: 'empty', counts: null, canPreview: false })
    expect(status(w)).toBe('Scegli una cartella per iniziare.')
    expect(w.get('[data-test="preview"]').attributes('disabled')).toBeDefined()
  })

  it('con la cartella scelta il pulsante primario è "Anteprima"', async () => {
    const w = bar({ phase: 'idle', counts: null })
    const btn = w.get('[data-test="preview"]')
    expect(btn.text()).toBe('Anteprima')
    expect(btn.classes()).toContain('bg-accent')
    await btn.trigger('click')
    expect(w.emitted('preview')).toHaveLength(1)
  })

  it('anteprima pronta: il pulsante diventa "Organizza" e compaiono i conteggi', async () => {
    const w = bar()
    expect(w.find('[data-test="preview"]').exists()).toBe(false)
    const btn = w.get('[data-test="organize"]')
    expect(btn.text()).toBe('Organizza')
    expect(status(w)).toContain('10 file da elaborare')
    expect(status(w)).toContain('8 ok · 2 conflitti · 1 duplicati · 1 senza data')
    await btn.trigger('click')
    expect(w.emitted('organize')).toHaveLength(1)
  })

  it('i conflitti hanno un avviso in testo', () => {
    const w = bar()
    expect(w.get('[data-test="conflicts"]').text()).toBe(
      '2 conflitti: verranno rinominati con (1), (2)…',
    )
    expect(
      bar({ counts: counts({ conflict: 1 }) })
        .get('[data-test="conflicts"]')
        .text(),
    ).toBe('1 conflitto: verrà rinominato con (1).')
    expect(
      bar({ counts: counts({ conflict: 0 }) })
        .find('[data-test="conflicts"]')
        .exists(),
    ).toBe(false)
  })

  it('i file esclusi sono contati', () => {
    expect(status(bar({ counts: counts({ excluded: 3 }) }))).toContain('3 esclusi')
  })

  it('anteprima non aggiornata: avviso in testo e si torna a "Anteprima" (R6.5)', () => {
    const w = bar({ stale: true })
    expect(w.get('[data-test="stale"]').text()).toBe('L’anteprima non è aggiornata: rigenerala.')
    expect(w.find('[data-test="organize"]').exists()).toBe(false)
    expect(w.get('[data-test="preview"]').attributes('disabled')).toBeUndefined()
    // I conflitti non si annunciano su un'anteprima superata.
    expect(w.find('[data-test="conflicts"]').exists()).toBe(false)
  })

  it('"Organizza" è disabilitato se non c’è nulla da eseguire', () => {
    const w = bar({ canOrganize: false })
    expect(w.get('[data-test="organize"]').attributes('disabled')).toBeDefined()
  })

  it('scansione: testo per fase, barra e pulsante "Ferma"', async () => {
    const scan = bar({ phase: 'scanning', stage: 'scan', scanFound: 12480, counts: null })
    expect(status(scan).replace(/\s/g, ' ')).toBe('Scansione… 12.480 file trovati')
    expect(scan.get('[role="progressbar"]').attributes('aria-valuenow')).toBeUndefined() // indeterminata
    await scan.get('[data-test="stop"]').trigger('click')
    expect(scan.emitted('cancel')).toHaveLength(1)

    const plan = bar({ phase: 'scanning', stage: 'plan', planProgress: { done: 50, total: 200 } })
    expect(status(plan)).toBe('Lettura delle date… 50 di 200')
    expect(plan.get('[role="progressbar"]').attributes('aria-valuenow')).toBe('50')

    expect(status(bar({ phase: 'scanning', stage: 'resolve' }))).toBe('Controllo dei conflitti…')
  })

  it('esecuzione: avanzamento, modalità e pulsante "Annulla"', async () => {
    const progress: ExecProgress = {
      done: 40,
      total: 100,
      moved: 40,
      copied: 0,
      skipped: 0,
      duplicates: 0,
      errors: 0,
      current: 'a.jpg',
    }
    const move = bar({ phase: 'running', progress })
    expect(status(move)).toBe('Spostamento 40 di 100')
    expect(move.get('[role="progressbar"]').attributes('aria-valuenow')).toBe('40')
    expect(move.get('[role="progressbar"]').attributes('aria-valuemax')).toBe('100')
    await move.get('[data-test="cancel"]').trigger('click')
    expect(move.emitted('cancel')).toHaveLength(1)
    expect(move.find('[data-test="organize"]').exists()).toBe(false)

    expect(status(bar({ phase: 'running', progress, mode: 'Copy' }))).toBe('Copia 40 di 100')
  })

  it('a operazione conclusa: titolo e "Anteprima" per ricominciare', () => {
    expect(status(bar({ phase: 'done', counts: null }))).toBe('Operazione completata')
    expect(status(bar({ phase: 'done', counts: null, cancelled: true }))).toBe(
      'Operazione interrotta',
    )
    expect(bar({ phase: 'done', counts: null }).find('[data-test="preview"]').exists()).toBe(true)
  })

  it('i testi seguono la lingua scelta', () => {
    useT().setLang('cs')
    const w = bar()
    expect(w.get('[data-test="organize"]').text()).toBe('Uspořádat')
    expect(status(w)).toContain('10 souborů ke zpracování')
    expect(w.get('[data-test="conflicts"]').text()).toContain('2 konflikty')
  })

  it('c’è una regione annunciata ai lettori di schermo (aria-live polite)', () => {
    const w = bar()
    const live = w.get('[data-test="live"]')
    expect(live.attributes('role')).toBe('status')
    expect(live.attributes('aria-live')).toBe('polite')
    expect(live.classes()).toContain('sr-only')
    expect(live.text()).toContain('10 file da elaborare')
  })

  it('durante un’operazione la barra non offre azioni distruttive in più', () => {
    const w = bar({ phase: 'running', progress: null })
    expect(w.findAll('button')).toHaveLength(1)
  })
})

// ------------------------------------------------------------------------

const execResult = (
  over: Partial<ExecResult['report']> = {},
  top: Partial<ExecResult> = {},
): ExecResult => ({
  report: {
    op_id: 'op-1',
    moved: 38,
    copied: 0,
    skipped: 2,
    duplicates: 1,
    errors: [],
    cancelled: false,
    ...over,
  },
  undoable: true,
  manifest_error: null,
  ...top,
})

const undoReport = (over: Partial<UndoReport> = {}): UndoReport => ({
  op_id: 'op-1',
  restored: 38,
  removed_copies: 0,
  already_restored: 0,
  removed_dirs: 3,
  errors: [],
  cancelled: false,
  ...over,
})

const panel = (props: Record<string, unknown> = {}) =>
  mount(SummaryPanel, {
    props: { result: execResult(), undoResult: null, undoable: true, undoing: false, ...props },
    attachTo: document.body,
  })

const stat = (w: ReturnType<typeof panel>, key: string) => {
  const box = w.get(`[data-stat="${key}"]`)
  return `${box.get('dt').text()} ${box.get('dd').text()}`
}

describe('SummaryPanel', () => {
  beforeEach(resetLangForTests)

  it('mostra i conteggi di spostati, saltati, duplicati ed errori', () => {
    const w = panel()
    expect(w.get('h2').text()).toBe('Operazione completata')
    expect(stat(w, 'moved')).toBe('Spostati 38')
    expect(stat(w, 'skipped')).toBe('Saltati 2')
    expect(stat(w, 'duplicates')).toBe('Duplicati 1')
    expect(stat(w, 'errors')).toBe('Errori 0')
    expect(w.find('[data-stat="copied"]').exists()).toBe(false)
    w.unmount()
  })

  it('in modalità copia mostra "Copiati" al posto di "Spostati"', () => {
    const w = panel({ result: execResult({ moved: 0, copied: 12 }) })
    expect(stat(w, 'copied')).toBe('Copiati 12')
    expect(w.find('[data-stat="moved"]').exists()).toBe(false)
    w.unmount()
  })

  it('un’operazione interrotta ha un altro titolo', () => {
    const w = panel({ result: execResult({ cancelled: true }) })
    expect(w.get('h2').text()).toBe('Operazione interrotta')
    w.unmount()
  })

  it('senza errori non c’è la tabella né "Copia elenco errori"', () => {
    const w = panel()
    expect(w.find('table').exists()).toBe(false)
    expect(w.find('[data-test="copy"]').exists()).toBe(false)
    w.unmount()
  })

  const errors = [
    { id: 1, name: 'IMG_1.jpg', code: 'permission_denied', detail: 'EACCES' },
    { id: 2, name: 'IMG_2.jpg', code: 'in_use', detail: null },
    { id: 3, name: 'IMG_3.jpg', code: 'codice_nuovo_senza_traduzione', detail: null },
  ]

  it('gli errori hanno il motivo tradotto; un codice sconosciuto non mostra la chiave grezza', () => {
    const w = panel({ result: execResult({ errors }) })
    const rows = w.findAll('tbody tr').map((r) => r.findAll('td').map((c) => c.text()))
    expect(rows).toEqual([
      ['IMG_1.jpg', 'Permesso negato.'],
      ['IMG_2.jpg', 'Il file è in uso da un altro programma.'],
      ['IMG_3.jpg', 'Si è verificato un errore imprevisto.'],
    ])
    expect(w.html()).not.toContain('error.codice_nuovo')
    expect(stat(w, 'errors')).toBe('Errori 3')
    expect(w.get('[data-stat="errors"] dd').classes()).toContain('text-err')
    w.unmount()
  })

  it('la tabella ha intestazioni di colonna e il dettaglio tecnico come suggerimento', () => {
    const w = panel({ result: execResult({ errors }) })
    expect(w.findAll('th').map((h) => h.attributes('scope'))).toEqual(['col', 'col'])
    expect(w.findAll('tbody tr')[0]!.findAll('td')[1]!.attributes('title')).toBe('EACCES')
    w.unmount()
  })

  it('con moltissimi errori ne disegna solo una parte e lo dice', () => {
    const many = Array.from({ length: 1200 }, (_, i) => ({
      id: i,
      name: `f${i}.jpg`,
      code: 'io',
      detail: null,
    }))
    const w = panel({ result: execResult({ errors: many }) })
    expect(w.findAll('tbody tr')).toHaveLength(500)
    expect(w.get('[data-test="truncated"]').text()).toContain('700')
    w.unmount()
  })

  it('"Copia elenco errori" copia TUTTI gli errori e conferma', async () => {
    const writeText = vi.fn(async (_text: string) => {})
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
    const many = Array.from({ length: 600 }, (_, i) => ({
      id: i,
      name: `f${i}.jpg`,
      code: 'permission_denied',
      detail: null,
    }))
    const w = panel({ result: execResult({ errors: many }) })
    await w.get('[data-test="copy"]').trigger('click')
    await Promise.resolve()
    await w.vm.$nextTick()
    const text = writeText.mock.calls[0]![0]
    expect(text.split('\n')).toHaveLength(600)
    expect(text.split('\n')[0]).toBe('f0.jpg\tPermesso negato.')
    expect(w.get('[data-test="copied"]').text()).toBe('Elenco copiato negli appunti')
    w.unmount()
  })

  it('se gli appunti non sono disponibili non dichiara un successo', async () => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: vi.fn(async () => {
          throw new Error('negato')
        }),
      },
    })
    const w = panel({ result: execResult({ errors: [errors[0]!] }) })
    await w.get('[data-test="copy"]').trigger('click')
    await Promise.resolve()
    await w.vm.$nextTick()
    expect(w.find('[data-test="copied"]').exists()).toBe(false)
    w.unmount()
  })

  it('"Apri cartella" e "Nuova anteprima" emettono gli eventi', async () => {
    const w = panel()
    await w.get('[data-test="open"]').trigger('click')
    await w.get('[data-test="new"]').trigger('click')
    expect(w.emitted('openFolder')).toHaveLength(1)
    expect(w.emitted('newPreview')).toHaveLength(1)
    w.unmount()
  })

  describe('annulla operazione (undo)', () => {
    it('chiede conferma prima di annullare e il focus iniziale è su "Indietro"', async () => {
      const w = panel()
      const dialog = w.get('dialog').element as HTMLDialogElement
      expect(dialog.open).toBe(false)
      await w.get('[data-test="undo"]').trigger('click')
      expect(dialog.open).toBe(true)
      expect(w.get('dialog h2').text()).toBe('Annullare l’operazione?')
      expect(w.get('dialog [data-test="cancel"]').attributes('autofocus')).toBeDefined()
      expect(w.emitted('undo')).toBeUndefined()
      w.unmount()
    })

    it('confermando emette "undo" e chiude il dialog', async () => {
      const w = panel()
      await w.get('[data-test="undo"]').trigger('click')
      await w.get('dialog [data-test="confirm"]').trigger('click')
      expect(w.emitted('undo')).toHaveLength(1)
      expect((w.get('dialog').element as HTMLDialogElement).open).toBe(false)
      w.unmount()
    })

    it('"Indietro" chiude senza annullare', async () => {
      const w = panel()
      await w.get('[data-test="undo"]').trigger('click')
      await w.get('dialog [data-test="cancel"]').trigger('click')
      expect(w.emitted('undo')).toBeUndefined()
      expect((w.get('dialog').element as HTMLDialogElement).open).toBe(false)
      w.unmount()
    })

    it('il pulsante non c’è se non c’è nulla da annullare o è già stato annullato', () => {
      expect(panel({ undoable: false }).find('[data-test="undo"]').exists()).toBe(false)
      expect(panel({ undoResult: undoReport() }).find('[data-test="undo"]').exists()).toBe(false)
    })

    it('durante l’annullamento i pulsanti sono bloccati', () => {
      const w = panel({ undoing: true })
      expect(w.get('[data-test="undo"]').attributes('disabled')).toBeDefined()
      expect(w.get('[data-test="new"]').attributes('disabled')).toBeDefined()
      w.unmount()
    })

    it('dopo l’undo mostra l’esito con il numero di file ripristinati', () => {
      const one = panel({ undoResult: undoReport({ restored: 1 }) })
      expect(one.get('[data-test="undo-message"]').text()).toBe(
        'Operazione annullata: 1 file ripristinato.',
      )
      const many = panel({ undoResult: undoReport({ restored: 30, removed_copies: 8 }) })
      expect(many.get('[data-test="undo-message"]').text()).toBe(
        'Operazione annullata: 38 file ripristinati.',
      )
      one.unmount()
      many.unmount()
    })

    it('se alcuni file non si sono ripristinati lo dice', () => {
      const w = panel({
        undoResult: undoReport({
          errors: [{ id: 0, name: 'a.jpg', code: 'undo_modified', detail: null }],
        }),
      })
      expect(w.get('[data-test="undo-message"]').text()).toContain(
        'Alcuni file non si sono potuti ripristinare.',
      )
      w.unmount()
    })
  })

  it('segnala se il manifest non è stato salvato (l’undo non sarà possibile)', () => {
    const w = panel({
      result: execResult({}, { manifest_error: 'io', undoable: false }),
      undoable: false,
    })
    expect(w.get('[data-test="manifest-error"]').attributes('role')).toBe('alert')
    w.unmount()
  })

  it('in ceco titoli, etichette e plurali cambiano', () => {
    useT().setLang('cs')
    const w = panel({ undoResult: undoReport({ restored: 3 }) })
    expect(w.get('h2').text()).toBe('Operace dokončena')
    expect(stat(w, 'moved')).toBe('Přesunuto 38')
    expect(w.get('[data-test="undo-message"]').text()).toBe('Operace vrácena: obnoveny 3 soubory.')
    w.unmount()
  })
})

describe('errorsToText e errorText', () => {
  beforeEach(resetLangForTests)

  it('una riga per errore: nome, tab, motivo e dettaglio tecnico', () => {
    const { t } = useT()
    const text = errorsToText(
      [
        { id: 1, name: 'a.jpg', code: 'in_use', detail: 'sharing violation' },
        { id: 2, name: 'b.jpg', code: 'io', detail: null },
      ],
      t,
    )
    expect(text).toBe(
      'a.jpg\tIl file è in uso da un altro programma. (sharing violation)\nb.jpg\tErrore di lettura o scrittura.',
    )
  })

  it('codice sconosciuto: messaggio generico', () => {
    expect(errorText(useT().t, 'boh')).toBe('Si è verificato un errore imprevisto.')
  })
})
