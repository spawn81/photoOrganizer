import { describe, expect, it, vi } from 'vitest'
import type {
  ExecEvent,
  ExecResult,
  FolderInfo,
  ManifestSummary,
  PathRepr,
  Plan,
  PlanCounts,
  PlanEvent,
  UndoReport,
} from '../bindings'
import { createSession } from './useSession'
import type { Api, ChannelFactory } from './useApi'

const path = (text: string): PathRepr => ({ text, raw: null })
const folder = (text: string): FolderInfo => ({ path: path(text), name: text.split('/').pop()! })

const counts = (over: Partial<PlanCounts> = {}): PlanCounts => ({
  total: 5,
  ok: 3,
  conflict: 1,
  duplicate: 1,
  no_date: 0,
  ignored: 0,
  already_in_place: 0,
  excluded: 0,
  will_run: 4,
  ...over,
})

const planOf = (c: PlanCounts = counts()): Plan => ({
  id: 7,
  source: path('/foto'),
  dest: path('/foto'),
  options: {} as Plan['options'],
  counts: c,
})

const execResult = (over: Partial<ExecResult['report']> = {}): ExecResult => ({
  report: {
    op_id: 'op-1',
    moved: 4,
    copied: 0,
    skipped: 0,
    duplicates: 1,
    errors: [],
    cancelled: false,
    ...over,
  },
  undoable: true,
  manifest_error: null,
})

const summary: ManifestSummary = {
  op_id: 'op-1',
  created_at: 1,
  mode: 'Move',
  ops: 4,
  undone: false,
}

const undoReport = (over: Partial<UndoReport> = {}): UndoReport => ({
  op_id: 'op-1',
  restored: 4,
  removed_copies: 0,
  already_restored: 0,
  removed_dirs: 2,
  errors: [],
  cancelled: false,
  ...over,
})

/** Canale finto: i comandi finti emettono eventi chiamando `send`. */
interface FakeChannel<T> {
  send: (m: T) => void
}
const makeChannel: ChannelFactory = <T>(onMessage: (m: T) => void) =>
  ({ send: onMessage }) as unknown as ReturnType<ChannelFactory>

function fakeApi(over: Partial<Record<keyof Api, unknown>> = {}) {
  const base = {
    pickFolder: vi.fn(async () => folder('/foto') as FolderInfo | null),
    validateFolder: vi.fn(async (p: PathRepr) => folder(p.text)),
    buildPlan: vi.fn(async (..._args: unknown[]) => planOf()),
    executePlan: vi.fn(async (..._args: unknown[]) => execResult()),
    cancelOperation: vi.fn(async () => true),
    undoLast: vi.fn(async (..._args: unknown[]) => undoReport()),
    lastManifest: vi.fn(async () => summary as ManifestSummary | null),
    openFolder: vi.fn(async (..._args: unknown[]) => null),
  }
  // Gli override sostituiscono i comandi finti; il tipo resta quello dei `vi.fn` di base.
  const mocks = { ...base, ...(over as object) } as typeof base
  return { api: mocks as unknown as Api, mocks }
}

function session(over: Partial<Record<keyof Api, unknown>> = {}) {
  const { api, mocks } = fakeApi(over)
  return { s: createSession({ api, makeChannel }), api: mocks }
}

async function ready(over: Partial<Record<keyof Api, unknown>> = {}) {
  const r = session(over)
  await r.s.pickSource('Scegli')
  await r.s.buildPreview()
  return r
}

describe('scelta della cartella', () => {
  it('parte vuota; scegliere una cartella porta a "idle"', async () => {
    const { s } = session()
    expect(s.phase.value).toBe('empty')
    await s.pickSource('Scegli')
    expect(s.phase.value).toBe('idle')
    expect(s.source.value?.name).toBe('foto')
  })

  it('il titolo del dialog arriva già tradotto', async () => {
    const { s, api } = session()
    await s.pickSource('Scegli la cartella delle foto')
    expect(api.pickFolder).toHaveBeenCalledWith('Scegli la cartella delle foto')
  })

  it('annullare il dialog non cambia nulla e non è un errore', async () => {
    const { s } = session({ pickFolder: vi.fn(async () => null) })
    await s.pickSource('x')
    expect(s.phase.value).toBe('empty')
    expect(s.error.value).toBeNull()
  })

  it('una cartella rilasciata viene validata da Rust', async () => {
    const { s, api } = session()
    await s.dropSource(path('/Users/leon/Foto'))
    expect(api.validateFolder).toHaveBeenCalledWith(path('/Users/leon/Foto'))
    expect(s.phase.value).toBe('idle')
  })

  it('una cartella vietata mostra l’errore e si può chiudere', async () => {
    const { s } = session({
      validateFolder: vi.fn(async () => {
        throw { code: 'forbidden_folder', detail: null }
      }),
    })
    await s.dropSource(path('/'))
    expect(s.phase.value).toBe('error')
    expect(s.error.value?.code).toBe('forbidden_folder')
    s.dismissError()
    expect(s.phase.value).toBe('empty')
    expect(s.error.value).toBeNull()
  })

  it('una nuova cartella azzera anteprima e risultati', async () => {
    const { s } = await ready()
    expect(s.plan.value).not.toBeNull()
    s.setSource(folder('/altra'))
    expect(s.plan.value).toBeNull()
    expect(s.counts.value).toBeNull()
    expect(s.phase.value).toBe('idle')
  })
})

describe('anteprima', () => {
  it('passa per "scanning" e arriva a "ready" con i conteggi', async () => {
    const seen: string[] = []
    const { s } = session({
      buildPlan: vi.fn(async (_s, _d, _o, ch: FakeChannel<PlanEvent>) => {
        seen.push(s.phase.value)
        ch.send({ Scanning: { found: 120 } })
        expect(s.scanFound.value).toBe(120)
        expect(s.stage.value).toBe('scan')
        ch.send({ Planning: { done: 50, total: 120 } })
        expect(s.planProgress.value).toEqual({ done: 50, total: 120 })
        expect(s.stage.value).toBe('plan')
        ch.send('Resolving')
        expect(s.stage.value).toBe('resolve')
        return planOf()
      }),
    })
    await s.pickSource('x')
    await s.buildPreview()
    expect(seen).toEqual(['scanning'])
    expect(s.phase.value).toBe('ready')
    expect(s.counts.value?.ok).toBe(3)
    expect(s.stale.value).toBe(false)
    expect(s.stage.value).toBeNull()
  })

  it('invia sorgente, destinazione (null se uguale) e opzioni', async () => {
    const { s, api } = session()
    await s.pickSource('x')
    await s.buildPreview()
    const call = api.buildPlan.mock.calls[0]!
    expect(call[0]).toEqual(path('/foto'))
    expect(call[1]).toBeNull()
    expect(call[2]).toEqual(s.options.value)
  })

  it('con una destinazione scelta la invia', async () => {
    const { s, api } = session()
    await s.pickSource('x')
    s.dest.value = folder('/destinazione')
    await s.buildPreview()
    expect(api.buildPlan.mock.calls[0]![1]).toEqual(path('/destinazione'))
  })

  it('senza cartella non fa nulla', async () => {
    const { s, api } = session()
    await s.buildPreview()
    expect(api.buildPlan).not.toHaveBeenCalled()
    expect(s.phase.value).toBe('empty')
  })

  it('annullare la scansione torna indietro senza errore', async () => {
    const { s } = session({
      buildPlan: vi.fn(async () => {
        throw { code: 'cancelled', detail: null }
      }),
    })
    await s.pickSource('x')
    await s.buildPreview()
    expect(s.phase.value).toBe('idle')
    expect(s.error.value).toBeNull()
  })

  it('un errore mostra il banner e "chiudi" riporta alla fase precedente', async () => {
    const { s } = session({
      buildPlan: vi.fn(async () => {
        throw { code: 'permission_denied', detail: 'x' }
      }),
    })
    await s.pickSource('x')
    await s.buildPreview()
    expect(s.phase.value).toBe('error')
    expect(s.error.value?.code).toBe('permission_denied')
    s.dismissError()
    expect(s.phase.value).toBe('idle')
  })

  it('un errore non cieco: un valore non-AppError diventa "internal"', async () => {
    const { s } = session({
      buildPlan: vi.fn(async () => {
        throw new Error('IPC rotto')
      }),
    })
    await s.pickSource('x')
    await s.buildPreview()
    expect(s.error.value).toEqual({ code: 'internal', detail: 'IPC rotto' })
  })
})

describe('anteprima non aggiornata (R6.5)', () => {
  it('cambiare le opzioni dopo l’anteprima la rende non aggiornata e blocca "Organizza"', async () => {
    const { s } = await ready()
    expect(s.canOrganize.value).toBe(true)
    s.updateOptions({ ...s.options.value, layout: 'YearYmd' })
    expect(s.stale.value).toBe(true)
    expect(s.canOrganize.value).toBe(false)
    expect(s.phase.value).toBe('ready')
  })

  it('anche cambiare o azzerare la destinazione', async () => {
    const a = await ready()
    await a.s.pickDest('Dest')
    expect(a.s.stale.value).toBe(true)
    const b = await ready()
    b.s.resetDest()
    expect(b.s.stale.value).toBe(true)
  })

  it('rigenerare l’anteprima la riporta aggiornata', async () => {
    const { s } = await ready()
    s.updateOptions({ ...s.options.value, recursive: true })
    await s.buildPreview()
    expect(s.stale.value).toBe(false)
    expect(s.canOrganize.value).toBe(true)
  })

  it('prima dell’anteprima cambiare le opzioni non segna nulla', async () => {
    const { s } = session()
    await s.pickSource('x')
    s.updateOptions({ ...s.options.value, recursive: true })
    expect(s.stale.value).toBe(false)
  })

  it('senza righe da eseguire non si può organizzare', async () => {
    const { s } = await ready({
      buildPlan: vi.fn(async () => planOf(counts({ will_run: 0, ok: 0, conflict: 0 }))),
    })
    expect(s.canOrganize.value).toBe(false)
  })

  it('le esclusioni aggiornano i conteggi e il pulsante', async () => {
    const { s } = await ready()
    s.setCounts(counts({ will_run: 0, excluded: 4 }))
    expect(s.willRun.value).toBe(0)
    expect(s.canOrganize.value).toBe(false)
  })
})

describe('esecuzione', () => {
  it('mostra l’avanzamento, conta gli errori in diretta e finisce in "done"', async () => {
    const phases: string[] = []
    const { s } = await ready({
      executePlan: vi.fn(async (_id: number, ch: FakeChannel<ExecEvent>) => {
        phases.push(s.phase.value)
        ch.send({
          Progress: {
            done: 2,
            total: 4,
            moved: 2,
            copied: 0,
            skipped: 0,
            duplicates: 0,
            errors: 0,
            current: 'a.jpg',
          },
        })
        expect(s.progress.value?.done).toBe(2)
        ch.send({ ItemError: { id: 1, name: 'b.jpg', code: 'in_use', detail: null } })
        expect(s.liveErrors.value).toBe(1)
        return execResult({ errors: [{ id: 1, name: 'b.jpg', code: 'in_use', detail: null }] })
      }),
    })
    await s.execute()
    expect(phases).toEqual(['running'])
    expect(s.phase.value).toBe('done')
    expect(s.result.value?.report.moved).toBe(4)
  })

  it('usa l’id del piano e poi lo scarta (non descrive più il disco)', async () => {
    const { s, api } = await ready()
    await s.execute()
    expect(api.executePlan.mock.calls[0]![0]).toBe(7)
    expect(s.plan.value).toBeNull()
    expect(s.counts.value).toBeNull()
  })

  it('dopo l’esecuzione rilegge l’operazione annullabile', async () => {
    const { s, api } = await ready()
    expect(s.undoable.value).toBeNull()
    await s.execute()
    expect(api.lastManifest).toHaveBeenCalled()
    expect(s.undoable.value?.op_id).toBe('op-1')
  })

  it('non parte se l’anteprima non è pronta o è non aggiornata', async () => {
    const { s, api } = await ready()
    s.markStale()
    await s.execute()
    expect(api.executePlan).not.toHaveBeenCalled()
    expect(s.phase.value).toBe('ready')
  })

  it('un errore riporta a "ready" con l’anteprima ancora valida', async () => {
    const { s } = await ready({
      executePlan: vi.fn(async () => {
        throw { code: 'busy', detail: null }
      }),
    })
    await s.execute()
    expect(s.phase.value).toBe('error')
    s.dismissError()
    expect(s.phase.value).toBe('ready')
    expect(s.plan.value).not.toBeNull()
  })

  it('annullare chiama cancel_operation', async () => {
    const { s, api } = await ready()
    await s.cancel()
    expect(api.cancelOperation).toHaveBeenCalledTimes(1)
  })

  it('un annullamento che non ha nulla da annullare non genera errori', async () => {
    const { s } = session({
      cancelOperation: vi.fn(async () => {
        throw new Error('nessuna operazione')
      }),
    })
    await expect(s.cancel()).resolves.toBeUndefined()
    expect(s.error.value).toBeNull()
  })
})

describe('undo e nuova anteprima', () => {
  async function done() {
    const r = await ready()
    await r.s.execute()
    return r
  }

  it('annulla l’ultima operazione e non resta più annullabile', async () => {
    const { s, api } = await done()
    await s.undo()
    expect(api.undoLast).toHaveBeenCalledTimes(1)
    expect(s.undoResult.value?.restored).toBe(4)
    expect(s.undoable.value).toBeNull()
    expect(s.phase.value).toBe('done')
    expect(s.undoing.value).toBe(false)
  })

  it('non si può avviare due volte', async () => {
    let release: (v: UndoReport) => void = () => {}
    const { s, api } = await done()
    api.undoLast.mockImplementationOnce(
      () => new Promise<UndoReport>((resolve) => (release = resolve)),
    )
    const first = s.undo()
    await s.undo()
    expect(api.undoLast).toHaveBeenCalledTimes(1)
    release(undoReport())
    await first
  })

  it('un errore durante l’undo si segnala e si può chiudere', async () => {
    const { s, api } = await done()
    api.undoLast.mockRejectedValueOnce({ code: 'nothing_to_undo', detail: null })
    await s.undo()
    expect(s.error.value?.code).toBe('nothing_to_undo')
    expect(s.undoing.value).toBe(false)
    s.dismissError()
    expect(s.phase.value).toBe('done')
  })

  it('"Nuova anteprima" torna alla scelta delle opzioni sulla stessa cartella', async () => {
    const { s } = await done()
    s.newPreview()
    expect(s.phase.value).toBe('idle')
    expect(s.result.value).toBeNull()
    expect(s.source.value).not.toBeNull()
  })

  it('dal riepilogo si può rigenerare l’anteprima', async () => {
    const { s, api } = await done()
    await s.buildPreview()
    expect(api.buildPlan).toHaveBeenCalledTimes(2)
    expect(s.phase.value).toBe('ready')
  })

  it('all’avvio ritrova l’operazione annullabile dell’ultima sessione', async () => {
    const { s } = session()
    await s.init()
    expect(s.undoable.value?.op_id).toBe('op-1')
  })

  it('se non c’è nulla da annullare, init lascia undoable vuoto', async () => {
    const { s } = session({ lastManifest: vi.fn(async () => null) })
    await s.init()
    expect(s.undoable.value).toBeNull()
  })

  it('apre la cartella indicata', async () => {
    const { s, api } = await done()
    await s.openFolder('Dest')
    expect(api.openFolder).toHaveBeenCalledWith('Dest')
  })
})
