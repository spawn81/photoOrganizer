import { effectScope, nextTick } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { FolderInfo, PathRepr, Plan, Settings } from '../bindings'
import type { Api, ChannelFactory } from './useApi'
import {
  SAVE_DEBOUNCE_MS,
  createSettings,
  fromLang,
  fromThemePref,
  optionsFromSettings,
  settingsFromState,
  toLang,
  toThemePref,
} from './useSettings'
import { createSession, defaultOptions } from './useSession'
import { resetLangForTests, useT } from './useT'
import { resetThemeForTests, useTheme } from './useTheme'

const path = (text: string): PathRepr => ({ text, raw: null })
const folder = (text: string): FolderInfo => ({ path: path(text), name: text.split('/').pop()! })

const baseSettings = (over: Partial<Settings> = {}): Settings => ({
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

const makeChannel: ChannelFactory = <T>(onMessage: (m: T) => void) =>
  ({ send: onMessage }) as unknown as ReturnType<ChannelFactory>

function setup(initial: Settings = baseSettings(), over: Record<string, unknown> = {}) {
  const mocks = {
    loadSettings: vi.fn(async (_locale: string) => initial),
    saveSettings: vi.fn(async (s: Settings) => s),
    validateFolder: vi.fn(async (p: PathRepr) => folder(p.text)),
    pickFolder: vi.fn(async () => folder('/foto') as FolderInfo | null),
    buildPlan: vi.fn(async (..._a: unknown[]): Promise<Plan> => ({
      id: 1,
      source: path('/foto'),
      dest: path('/foto'),
      options: defaultOptions(),
      counts: {
        total: 1,
        ok: 1,
        conflict: 0,
        duplicate: 0,
        no_date: 0,
        ignored: 0,
        already_in_place: 0,
        excluded: 0,
        will_run: 1,
      },
    })),
    ...over,
  }
  const api = mocks as unknown as Api
  const session = createSession({ api, makeChannel })
  const scope = effectScope()
  const store = scope.run(() => createSettings({ api, session, locale: () => 'cs-CZ' }))!
  return { mocks, session, store, scope }
}

describe('conversioni', () => {
  it('lingua e tema vanno e vengono senza perdite', () => {
    expect(toLang('Cs')).toBe('cs')
    expect(toLang('It')).toBe('it')
    expect(fromLang(toLang('Cs'))).toBe('Cs')
    expect(fromThemePref('dark')).toBe('Dark')
    expect(toThemePref('Light')).toBe('light')
    expect(toThemePref('System')).toBe('system')
    for (const t of ['Light', 'Dark', 'System'] as const) {
      expect(fromThemePref(toThemePref(t))).toBe(t)
    }
  })

  it('optionsFromSettings applica le impostazioni senza toccare anno, mese e tipo di sessione', () => {
    const current = defaultOptions()
    current.filters.year = 2024
    current.filters.month = 3
    current.filters.kind = 'Videos'
    const o = optionsFromSettings(
      baseSettings({
        layout: 'YearYmd',
        mode: 'Copy',
        recursive: true,
        conflict: 'Skip',
        mtime_fallback: false,
        folder_lang: 'Cs',
        image_exts: ['heic'],
        video_exts: [],
      }),
      current,
    )
    expect(o).toMatchObject({
      layout: 'YearYmd',
      mode: 'Copy',
      recursive: true,
      conflict: 'Skip',
      mtime_fallback: false,
      folder_lang: 'Cs',
    })
    expect(o.filters).toMatchObject({
      year: 2024,
      month: 3,
      kind: 'Videos',
      image_exts: ['heic'],
      video_exts: [],
    })
  })

  it('settingsFromState è l’inverso per i campi condivisi e conserva tema e lingua', () => {
    const base = baseSettings({ theme: 'Dark', ui_lang: 'Cs' })
    const options = optionsFromSettings(
      baseSettings({ layout: 'YearYm', mode: 'Copy' }),
      defaultOptions(),
    )
    const s = settingsFromState(base, { options, lastFolder: path('/foto') })
    expect(s).toMatchObject({ theme: 'Dark', ui_lang: 'Cs', layout: 'YearYm', mode: 'Copy' })
    expect(s.last_folder).toEqual(path('/foto'))
  })
})

describe('createSettings', () => {
  beforeEach(() => {
    resetLangForTests()
    resetThemeForTests()
    vi.useFakeTimers()
  })
  afterEach(() => vi.useRealTimers())

  it('all’avvio chiede le impostazioni passando il locale del sistema', async () => {
    const { mocks, store } = setup()
    await store.load()
    expect(mocks.loadSettings).toHaveBeenCalledWith('cs-CZ')
    expect(store.loaded.value).toBe(true)
  })

  it('le applica: lingua, tema e opzioni', async () => {
    const { session, store } = setup(
      baseSettings({
        ui_lang: 'Cs',
        theme: 'Dark',
        layout: 'YearMonthNamed',
        mode: 'Copy',
        folder_lang: 'Cs',
      }),
    )
    await store.load()
    expect(useT().lang.value).toBe('cs')
    expect(useTheme().pref.value).toBe('dark')
    expect(session.options.value).toMatchObject({
      layout: 'YearMonthNamed',
      mode: 'Copy',
      folder_lang: 'Cs',
    })
  })

  it('riapre l’ultima cartella usata, se esiste ancora', async () => {
    const { session, store, mocks } = setup(baseSettings({ last_folder: path('/Users/leon/Foto') }))
    await store.load()
    expect(mocks.validateFolder).toHaveBeenCalledWith(path('/Users/leon/Foto'))
    expect(session.phase.value).toBe('idle')
    expect(session.source.value?.path.text).toBe('/Users/leon/Foto')
  })

  it('se l’ultima cartella non c’è più resta lo stato vuoto, senza errori', async () => {
    const { session, store } = setup(baseSettings({ last_folder: path('/sparita') }), {
      validateFolder: vi.fn(async () => {
        throw { code: 'io', detail: 'No such file' }
      }),
    })
    await store.load()
    expect(session.phase.value).toBe('empty')
    expect(session.error.value).toBeNull()
  })

  it('se la lettura fallisce l’app parte con i predefiniti e lo segnala', async () => {
    const { store, session } = setup(baseSettings(), {
      loadSettings: vi.fn(async () => {
        throw new Error('IPC')
      }),
    })
    await store.load()
    expect(store.loaded.value).toBe(true)
    expect(store.saveError.value?.code).toBe('internal')
    expect(session.phase.value).toBe('empty')
  })

  describe('salvataggio', () => {
    it('una modifica alle opzioni viene salvata dopo una breve attesa, una sola volta', async () => {
      const { session, store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      session.updateOptions({ ...session.options.value, layout: 'YearYmd' })
      await nextTick()
      session.updateOptions({ ...session.options.value, mode: 'Copy' })
      await nextTick()
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS - 1)
      expect(mocks.saveSettings).not.toHaveBeenCalled()
      vi.advanceTimersByTime(2)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledTimes(1))
      expect(mocks.saveSettings.mock.calls[0]![0]).toMatchObject({
        layout: 'YearYmd',
        mode: 'Copy',
      })
    })

    it('non salva nulla prima di aver letto (non sovrascrive ciò che non conosce)', async () => {
      const { session, mocks } = setup()
      session.updateOptions({ ...session.options.value, layout: 'YearYmd' })
      await nextTick()
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS * 2)
      expect(mocks.saveSettings).not.toHaveBeenCalled()
    })

    it('la cartella scelta diventa "ultima cartella"', async () => {
      const { session, store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      await session.pickSource('Scegli')
      await nextTick()
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled())
      expect(mocks.saveSettings.mock.calls.at(-1)![0].last_folder).toEqual(path('/foto'))
    })

    it('un errore di salvataggio si registra e non interrompe nulla', async () => {
      const { session, store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockRejectedValueOnce({ code: 'io', detail: 'disco pieno' })
      session.updateOptions({ ...session.options.value, recursive: true })
      await nextTick()
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(store.saveError.value?.code).toBe('io'))
      expect(session.error.value).toBeNull()
    })

    it('saveNow scrive subito', async () => {
      const { store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      await store.saveNow()
      expect(mocks.saveSettings).toHaveBeenCalledTimes(1)
    })
  })

  describe('modifiche dall’interfaccia', () => {
    it('la lingua cambia subito e viene salvata', async () => {
      const { store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      store.setUiLang('cs')
      expect(useT().lang.value).toBe('cs')
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled())
      expect(mocks.saveSettings.mock.calls[0]![0].ui_lang).toBe('Cs')
    })

    it('cambiare la lingua dell’interfaccia non cambia i nomi delle cartelle (R13.3)', async () => {
      const { store, mocks, session } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      store.setUiLang('cs')
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled())
      expect(mocks.saveSettings.mock.calls[0]![0].folder_lang).toBe('It')
      expect(session.options.value.folder_lang).toBe('It')
    })

    it('il tema cambia subito e viene salvato', async () => {
      const { store, mocks } = setup()
      await store.load()
      mocks.saveSettings.mockClear()
      store.setTheme('dark')
      expect(useTheme().pref.value).toBe('dark')
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled())
      expect(mocks.saveSettings.mock.calls[0]![0].theme).toBe('Dark')
    })

    it('cambiare la lingua dei nomi delle cartelle rende l’anteprima non aggiornata (R13.4)', async () => {
      const { store, session, mocks } = setup()
      await store.load()
      await session.pickSource('x')
      await session.buildPreview()
      expect(session.stale.value).toBe(false)
      mocks.saveSettings.mockClear()
      store.setFolderLang('Cs')
      expect(session.stale.value).toBe(true)
      expect(session.options.value.folder_lang).toBe('Cs')
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS + 1)
      await vi.waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled())
      expect(mocks.saveSettings.mock.calls.at(-1)![0].folder_lang).toBe('Cs')
    })

    it('prima del caricamento le modifiche dall’interfaccia non fanno nulla', () => {
      const { store, mocks } = setup()
      store.setTheme('dark')
      vi.advanceTimersByTime(SAVE_DEBOUNCE_MS * 2)
      expect(mocks.saveSettings).not.toHaveBeenCalled()
    })
  })
})
