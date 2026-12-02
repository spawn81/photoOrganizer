import { flushPromises, mount } from '@vue/test-utils'
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import type {
  ExecEvent,
  ExecResult,
  FolderInfo,
  PathRepr,
  Plan,
  PlanCounts,
  PlanItem,
  Settings,
  UndoReport,
} from '../bindings'
import type { Api, ChannelFactory } from '../composables/useApi'
import { SessionKey, createSession, defaultOptions } from '../composables/useSession'
import { SettingsKey, createSettings } from '../composables/useSettings'
import { resetLangForTests } from '../composables/useT'
import { resetThemeForTests } from '../composables/useTheme'
import AppShell from './AppShell.vue'

// Il virtualizzatore legge le dimensioni dell'area di scorrimento: happy-dom non fa layout.
const originals: Record<string, PropertyDescriptor | undefined> = {}
beforeAll(() => {
  for (const [prop, value] of [
    ['offsetWidth', 900],
    ['offsetHeight', 400],
    ['clientHeight', 400],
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

const path = (text: string): PathRepr => ({ text, raw: null })
const folder = (text: string): FolderInfo => ({ path: path(text), name: text.split('/').pop()! })

const counts = (over: Partial<PlanCounts> = {}): PlanCounts => ({
  total: 3,
  ok: 2,
  conflict: 1,
  duplicate: 0,
  no_date: 0,
  ignored: 0,
  already_in_place: 0,
  excluded: 0,
  will_run: 3,
  ...over,
})

const item = (id: number): PlanItem => ({
  id,
  name: `IMG_${id}.jpg`,
  date: { date: { year: 2024, month: 3, day: 15 }, source: 'Exif' },
  dest_rel: `2024/03/IMG_${id}.jpg`,
  status: id === 2 ? 'Conflict' : 'Ok',
  action: id === 2 ? 'RenameThenMove' : 'Move',
  excluded: false,
})

const settings = (over: Partial<Settings> = {}): Settings => ({
  schema_version: 1,
  theme: 'System',
  ui_lang: 'It',
  folder_lang: 'It',
  layout: 'YearMonth',
  conflict: 'Rename',
  mode: 'Move',
  recursive: false,
  mtime_fallback: true,
  image_exts: ['jpg', 'jpeg', 'png'],
  video_exts: ['mp4', 'mov', 'm4v'],
  last_folder: null,
  ...over,
})

const execResult = (): ExecResult => ({
  report: {
    op_id: 'op-1',
    moved: 3,
    copied: 0,
    skipped: 0,
    duplicates: 0,
    errors: [],
    cancelled: false,
  },
  undoable: true,
  manifest_error: null,
})

const undoReport = (): UndoReport => ({
  op_id: 'op-1',
  restored: 3,
  removed_copies: 0,
  already_restored: 0,
  removed_dirs: 2,
  errors: [],
  cancelled: false,
})

const makeChannel: ChannelFactory = <T>(onMessage: (m: T) => void) =>
  ({ send: onMessage }) as unknown as ReturnType<ChannelFactory>

function build(initial: Settings = settings(), over: Record<string, unknown> = {}) {
  let manifest = false
  const mocks = {
    loadSettings: vi.fn(async (_l: string) => initial),
    saveSettings: vi.fn(async (s: Settings) => s),
    pickFolder: vi.fn(async (_t: string) => folder('/Users/leon/Foto') as FolderInfo | null),
    validateFolder: vi.fn(async (p: PathRepr) => folder(p.text)),
    buildPlan: vi.fn(async (..._a: unknown[]): Promise<Plan> => ({
      id: 1,
      source: path('/Users/leon/Foto'),
      dest: path('/Users/leon/Foto'),
      options: defaultOptions(),
      counts: counts(),
    })),
    queryPlan: vi.fn(async (_id: number, _q: unknown, offset: number, limit: number) => ({
      items: [0, 1, 2].slice(offset, offset + limit).map(item),
      total: 3,
    })),
    planFolders: vi.fn(async (_id: number) => [{ path: '2024/03', count: 3 }]),
    setExcluded: vi.fn(async (..._a: unknown[]) => counts({ excluded: 1, will_run: 2 })),
    executePlan: vi.fn(async (_id: number, _ch: unknown) => {
      manifest = true
      return execResult()
    }),
    cancelOperation: vi.fn(async () => true),
    lastManifest: vi.fn(async () =>
      manifest
        ? { op_id: 'op-1', created_at: 1, mode: 'Move' as const, ops: 3, undone: false }
        : null,
    ),
    undoLast: vi.fn(async (_ch: unknown) => {
      manifest = false
      return undoReport()
    }),
    openFolder: vi.fn(async (_t: unknown) => null),
    ...over,
  }
  const api = mocks as unknown as Api
  const session = createSession({ api, makeChannel })
  const store = createSettings({ api, session, locale: () => 'it-IT' })
  return { mocks, session, store }
}

async function mountApp(initial?: Settings, over?: Record<string, unknown>) {
  const b = build(initial, over)
  const w = mount(AppShell, {
    global: { provide: { [SessionKey as symbol]: b.session, [SettingsKey as symbol]: b.store } },
    attachTo: document.body,
  })
  await flushPromises()
  return { w, ...b }
}

const button = (w: ReturnType<typeof mount>, label: string) =>
  w.findAll('button').find((b) => b.text() === label)

describe('AppShell: flusso completo', () => {
  beforeEach(() => {
    resetLangForTests()
    resetThemeForTests()
  })
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('all’avvio senza cartella mostra la zona di rilascio sobria e il pannello di configurazione', async () => {
    const { w } = await mountApp()
    expect(w.text()).toContain('Trascina qui una cartella')
    expect(w.text()).toContain('Le foto e i video vengono ordinati in cartelle per data di scatto.')
    expect(w.text()).toContain('Filtri')
    expect(w.get('footer').text()).toContain('Scegli una cartella per iniziare.')
    expect(w.get('[data-test="preview"]').attributes('disabled')).toBeDefined()
    w.unmount()
  })

  it('carica le impostazioni salvate: lingua ceca e opzioni', async () => {
    const { w, mocks } = await mountApp(settings({ ui_lang: 'Cs', mode: 'Copy', layout: 'YearYm' }))
    expect(mocks.loadSettings).toHaveBeenCalledWith('it-IT')
    expect(w.text()).toContain('Přetáhněte sem složku')
    expect(w.text()).toContain('Rok/Rok-Měsíc')
    w.unmount()
  })

  it('riapre l’ultima cartella e propone di creare l’anteprima', async () => {
    const { w } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
    expect(w.text()).toContain('Foto')
    expect(w.text()).toContain('/Users/leon/Foto')
    expect(w.text()).toContain('Premi Anteprima per vedere cosa verrà fatto.')
    expect(w.get('[data-test="preview"]').attributes('disabled')).toBeUndefined()
    w.unmount()
  })

  it('scelta cartella → anteprima → tabella con i file e conteggi nella barra', async () => {
    const { w, mocks } = await mountApp()
    await button(w, 'Scegli cartella…')!.trigger('click')
    await flushPromises()
    expect(mocks.pickFolder).toHaveBeenCalledWith('Scegli la cartella delle foto')
    expect(w.get('footer').text()).toContain('Premi Anteprima')

    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    expect(w.find('[role="grid"]').exists()).toBe(true)
    const names = w
      .findAll('[role="row"][data-index]')
      .map((r) => r.findAll('[role="gridcell"]')[1]!.text())
    expect(names).toEqual(['IMG_0.jpg', 'IMG_1.jpg', 'IMG_2.jpg'])
    expect(w.get('footer').text()).toContain('3 file da elaborare')
    expect(w.get('footer').text()).toContain('1 conflitto: verrà rinominato con (1).')
    expect(w.find('[data-test="organize"]').exists()).toBe(true)
    w.unmount()
  })

  it('cambiare un’opzione dopo l’anteprima la segna non aggiornata e blocca "Organizza"', async () => {
    const { w } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    const copy = w
      .findAll('input[type="radio"]')
      .find((r) => r.element.parentElement?.textContent?.includes('Copia'))!
    await copy.setValue(true)
    await flushPromises()
    expect(w.get('[data-test="stale"]').text()).toBe('L’anteprima non è aggiornata: rigenerala.')
    expect(w.find('[data-test="organize"]').exists()).toBe(false)
    expect(w.get('[data-test="preview"]').attributes('disabled')).toBeUndefined()
    w.unmount()
  })

  it('organizza → riepilogo → annulla operazione (con conferma) → stato ripristinato', async () => {
    const { w, mocks } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    await w.get('[data-test="organize"]').trigger('click')
    await flushPromises()

    expect(mocks.executePlan).toHaveBeenCalledTimes(1)
    expect(w.get('h2#summary-title').text()).toBe('Operazione completata')
    expect(w.find('[data-stat="moved"]').text()).toContain('3')
    expect(w.find('[role="grid"]').exists()).toBe(false) // l'anteprima non è più valida

    await w.get('[data-test="undo"]').trigger('click')
    expect(
      (w.get('dialog:not([aria-labelledby=""])').element as HTMLDialogElement).open,
    ).toBeDefined()
    await w.get('section dialog [data-test="confirm"]').trigger('click')
    await flushPromises()
    expect(mocks.undoLast).toHaveBeenCalledTimes(1)
    expect(w.get('[data-test="undo-message"]').text()).toBe(
      'Operazione annullata: 3 file ripristinati.',
    )
    expect(w.find('[data-test="undo"]').exists()).toBe(false)
    w.unmount()
  })

  it('"Apri cartella" chiede a Rust di aprire la destinazione', async () => {
    const { w, mocks } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    await w.get('[data-test="organize"]').trigger('click')
    await flushPromises()
    await w.get('[data-test="open"]').trigger('click')
    expect(mocks.openFolder).toHaveBeenCalledWith('Dest')
    w.unmount()
  })

  it('un errore appare in un banner nella lingua scelta e si chiude senza perdere il lavoro', async () => {
    const { w } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }), {
      buildPlan: vi.fn(async () => {
        throw { code: 'permission_denied', detail: 'EACCES' }
      }),
    })
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    const alert = w.get('[role="alert"]')
    expect(alert.text()).toContain('Permesso negato.')
    expect(w.text()).toContain('Premi Anteprima') // il contenuto precedente resta
    await alert.get('button').trigger('click')
    expect(w.find('[role="alert"]').exists()).toBe(false)
    w.unmount()
  })

  it('un errore sconosciuto non mostra mai una chiave grezza', async () => {
    const { w } = await mountApp(settings({ last_folder: path('/x') }), {
      buildPlan: vi.fn(async () => {
        throw { code: 'qualcosa_di_nuovo', detail: null }
      }),
    })
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    expect(w.get('[role="alert"]').text()).toContain('Si è verificato un errore imprevisto.')
    expect(w.html()).not.toContain('error.qualcosa')
    w.unmount()
  })

  it('durante l’esecuzione la configurazione è disabilitata e la tabella è in sola lettura', async () => {
    let release: (r: ExecResult) => void = () => {}
    const { w, session } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }), {
      executePlan: vi.fn(
        (_id: number, ch: { send: (e: ExecEvent) => void }) =>
          new Promise<ExecResult>((resolve) => {
            ch.send({
              Progress: {
                done: 1,
                total: 3,
                moved: 1,
                copied: 0,
                skipped: 0,
                duplicates: 0,
                errors: 0,
                current: 'a.jpg',
              },
            })
            release = resolve
          }),
      ),
    })
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    void w.get('[data-test="organize"]').trigger('click')
    await flushPromises()

    expect(session.phase.value).toBe('running')
    expect(w.get('footer').text()).toContain('Spostamento 1 di 3')
    expect(w.get('[data-test="cancel"]').text()).toBe('Annulla')
    expect(w.get('[role="grid"]').attributes('aria-readonly')).toBe('true')
    const filterInputs = w.get('aside').findAll('input[type="text"], select')
    expect(filterInputs.length).toBeGreaterThan(3)
    for (const el of filterInputs) expect(el.attributes('disabled')).toBeDefined()

    release(execResult())
    await flushPromises()
    expect(session.phase.value).toBe('done')
    w.unmount()
  })

  it('la scansione ha un pulsante "Ferma" che annulla', async () => {
    let reject: (e: unknown) => void = () => {}
    const { w, mocks } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }), {
      buildPlan: vi.fn(() => new Promise<Plan>((_, rej) => (reject = rej))),
    })
    void w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('Preparazione dell’anteprima')
    await w.get('[data-test="stop"]').trigger('click')
    expect(mocks.cancelOperation).toHaveBeenCalled()
    reject({ code: 'cancelled', detail: null })
    await flushPromises()
    expect(w.text()).toContain('Premi Anteprima')
    expect(w.find('[role="alert"]').exists()).toBe(false)
    w.unmount()
  })

  it('le impostazioni si aprono, cambiano la lingua dei nomi delle cartelle e segnano l’anteprima superata', async () => {
    const { w, session } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
    await w.get('[data-test="preview"]').trigger('click')
    await flushPromises()
    await button(w, 'Impostazioni')!.trigger('click')
    const dialog = w.get('dialog[aria-labelledby]').element as HTMLDialogElement
    expect(dialog.open).toBe(true)
    // Il secondo gruppo di lingue del dialog è quello dei nomi delle cartelle.
    const groups = w.get('dialog').findAll('fieldset')
    const folderLang = groups[groups.length - 1]!
    await folderLang.findAll('input')[1]!.setValue(true)
    await flushPromises()
    expect(session.options.value.folder_lang).toBe('Cs')
    expect(session.stale.value).toBe(true)
    w.unmount()
  })

  it('cambiare lingua dal pannello aggiorna subito i testi e tutto il resto', async () => {
    const { w } = await mountApp()
    const radios = w.get('aside').findAll('input[type="radio"]')
    const cs = radios.find((r) => r.attributes('aria-label') === 'Čeština')!
    await cs.setValue(true)
    await flushPromises()
    expect(w.text()).toContain('Přetáhněte sem složku')
    expect(w.get('footer').text()).toContain('Začněte výběrem složky.')
    w.unmount()
  })

  describe('dopo un riavvio (R9.2)', () => {
    const summary = { op_id: 'op-0', created_at: 1, mode: 'Move' as const, ops: 12, undone: false }

    function restarted() {
      let pending: typeof summary | null = summary
      return {
        lastManifest: vi.fn(async () => pending),
        undoLast: vi.fn(async (_ch: unknown) => {
          pending = null
          return undoReport()
        }),
      }
    }

    it('l’ultima operazione si può annullare anche senza aver appena eseguito nulla', async () => {
      const { w } = await mountApp(settings(), restarted())
      const notice = w.get('[data-test="undo-available"]')
      expect(notice.text()).toContain('L’ultima operazione (12 file) si può ancora annullare.')
      expect(notice.get('[data-test="undo"]').text()).toBe('Annulla operazione')
      w.unmount()
    })

    it('chiede conferma, annulla, mostra l’esito e poi si può chiudere', async () => {
      const over = restarted()
      const { w } = await mountApp(settings(), over)
      await w.get('[data-test="undo-available"] [data-test="undo"]').trigger('click')
      const dialog = w.get('[data-test="undo-available"] dialog').element as HTMLDialogElement
      expect(dialog.open).toBe(true)
      expect(over.undoLast).not.toHaveBeenCalled() // niente senza conferma
      await w.get('[data-test="undo-available"] dialog [data-test="confirm"]').trigger('click')
      await flushPromises()
      expect(over.undoLast).toHaveBeenCalledTimes(1)
      expect(w.find('[data-test="undo-available"]').exists()).toBe(false)
      const result = w.get('[data-test="undo-result"]')
      expect(result.text()).toContain('Operazione annullata: 3 file ripristinati.')
      await result.get('button').trigger('click')
      expect(w.find('[data-test="undo-result"]').exists()).toBe(false)
      w.unmount()
    })

    it('senza operazioni annullabili l’avviso non c’è', async () => {
      const { w } = await mountApp(settings(), { lastManifest: vi.fn(async () => null) })
      expect(w.find('[data-test="undo-available"]').exists()).toBe(false)
      w.unmount()
    })

    it('nel riepilogo non compare due volte: c’è solo il pulsante del riepilogo', async () => {
      const { w } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }))
      await w.get('[data-test="preview"]').trigger('click')
      await flushPromises()
      await w.get('[data-test="organize"]').trigger('click')
      await flushPromises()
      expect(w.findAll('[data-test="undo"]')).toHaveLength(1)
      expect(w.find('[data-test="undo-available"]').exists()).toBe(false)
      w.unmount()
    })

    it('durante una scansione o un’esecuzione l’avviso è nascosto', async () => {
      let release: (p: Plan) => void = () => {}
      const { w } = await mountApp(settings({ last_folder: path('/Users/leon/Foto') }), {
        ...restarted(),
        buildPlan: vi.fn(() => new Promise<Plan>((r) => (release = r))),
      })
      expect(w.find('[data-test="undo-available"]').exists()).toBe(true)
      void w.get('[data-test="preview"]').trigger('click')
      await flushPromises()
      expect(w.find('[data-test="undo-available"]').exists()).toBe(false)
      release({} as Plan)
      w.unmount()
    })
  })
})
