import {
  hasInjectionContext,
  inject,
  onScopeDispose,
  ref,
  shallowRef,
  watch,
  type InjectionKey,
} from 'vue'
import type { FolderLang, PathRepr, PlanOptions, Settings, Theme, UiLang } from '../bindings'
import { api as defaultApi, toAppError } from './useApi'
import type { Api } from './useApi'
import type { Session } from './useSession'
import { useSession } from './useSession'
import type { ThemePref } from './useTheme'
import { useTheme } from './useTheme'
import { useT, type Lang } from './useT'

/** Attesa dopo l'ultima modifica prima di scrivere le impostazioni su disco. */
export const SAVE_DEBOUNCE_MS = 300

// ----------------------------------------------------------- conversioni

export const toLang = (l: UiLang): Lang => (l === 'Cs' ? 'cs' : 'it')
export const fromLang = (l: Lang): UiLang => (l === 'cs' ? 'Cs' : 'It')
export const toThemePref = (t: Theme): ThemePref =>
  t === 'Light' ? 'light' : t === 'Dark' ? 'dark' : 'system'
export const fromThemePref = (t: ThemePref): Theme =>
  t === 'light' ? 'Light' : t === 'dark' ? 'Dark' : 'System'

/** Le opzioni del piano che derivano dalle impostazioni salvate; i filtri anno/mese/tipo restano di sessione. */
export function optionsFromSettings(s: Settings, current: PlanOptions): PlanOptions {
  return {
    ...current,
    filters: { ...current.filters, image_exts: s.image_exts, video_exts: s.video_exts },
    layout: s.layout,
    mode: s.mode,
    recursive: s.recursive,
    conflict: s.conflict,
    mtime_fallback: s.mtime_fallback,
    folder_lang: s.folder_lang,
  }
}

/** Impostazioni da salvare, a partire da quelle correnti e dallo stato della sessione. */
export function settingsFromState(
  base: Settings,
  state: { options: PlanOptions; lastFolder: PathRepr | null },
): Settings {
  const { options } = state
  return {
    ...base,
    layout: options.layout,
    mode: options.mode,
    recursive: options.recursive,
    conflict: options.conflict,
    mtime_fallback: options.mtime_fallback,
    folder_lang: options.folder_lang,
    image_exts: options.filters.image_exts,
    video_exts: options.filters.video_exts,
    last_folder: state.lastFolder,
  }
}

// ---------------------------------------------------------------- stato

export interface SettingsDeps {
  api: Pick<Api, 'loadSettings' | 'saveSettings'>
  session: Session
  /** Locale del sistema (`navigator.language`), usato solo al primo avvio. */
  locale: () => string
}

/**
 * Impostazioni persistenti (R12, R13). Rust ne è il proprietario: qui si leggono
 * all'avvio, si applicano (tema, lingua, opzioni, ultima cartella) e si salvano a ogni
 * modifica, con un breve ritardo per non scrivere a ogni tasto.
 */
export function createSettings(deps: SettingsDeps) {
  const { api, session } = deps
  const theme = useTheme()
  const i18n = useT()

  const settings = shallowRef<Settings | null>(null)
  const loaded = ref(false)
  const saveError = shallowRef<ReturnType<typeof toAppError> | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined

  function apply(s: Settings) {
    settings.value = s
    i18n.setLang(toLang(s.ui_lang))
    theme.setTheme(toThemePref(s.theme))
    session.options.value = optionsFromSettings(s, session.options.value)
  }

  /** Legge le impostazioni e le applica. Se Rust non risponde, l'app parte con i predefiniti. */
  async function load() {
    try {
      const s = await api.loadSettings(deps.locale())
      apply(s)
      if (s.last_folder) await session.restoreSource(s.last_folder)
    } catch (e) {
      saveError.value = toAppError(e)
    } finally {
      loaded.value = true
    }
  }

  async function flush() {
    timer = undefined
    const current = settings.value
    if (!current) return
    const toSave = settingsFromState(current, {
      options: session.options.value,
      lastFolder: session.source.value?.path ?? current.last_folder,
    })
    try {
      settings.value = await api.saveSettings(toSave)
      saveError.value = null
    } catch (e) {
      saveError.value = toAppError(e)
    }
  }

  function scheduleSave() {
    if (!loaded.value) return // non si sovrascrive ciò che non è ancora stato letto
    if (timer !== undefined) clearTimeout(timer)
    timer = setTimeout(() => void flush(), SAVE_DEBOUNCE_MS)
  }

  // Ogni modifica a opzioni o cartella scelta viene salvata.
  const stop = watch(
    [() => session.options.value, () => session.source.value?.path],
    scheduleSave,
    { deep: true },
  )
  onScopeDispose(() => {
    stop()
    if (timer !== undefined) clearTimeout(timer)
  })

  // ------------------------------------------------ modifiche dall'interfaccia

  function patch(p: Partial<Settings>) {
    if (!settings.value) return
    settings.value = { ...settings.value, ...p }
    scheduleSave()
  }

  function setUiLang(lang: Lang) {
    i18n.setLang(lang)
    patch({ ui_lang: fromLang(lang) })
  }

  function setTheme(pref: ThemePref) {
    theme.setTheme(pref)
    patch({ theme: fromThemePref(pref) })
  }

  /** Cambiare la lingua dei nomi delle cartelle rende l'anteprima non aggiornata (R13.4). */
  function setFolderLang(lang: FolderLang) {
    session.updateOptions({ ...session.options.value, folder_lang: lang })
    patch({ folder_lang: lang })
  }

  /** Scrive subito (alla chiusura dell'app o del dialog). */
  async function saveNow() {
    if (timer !== undefined) clearTimeout(timer)
    await flush()
  }

  return { settings, loaded, saveError, load, setUiLang, setTheme, setFolderLang, saveNow }
}

export type SettingsStore = ReturnType<typeof createSettings>

export const SettingsKey: InjectionKey<SettingsStore> = Symbol('settings')

let shared: SettingsStore | null = null

export function useSettings(): SettingsStore {
  if (hasInjectionContext()) {
    const provided = inject(SettingsKey, null)
    if (provided) return provided
  }
  shared ??= createSettings({
    api: defaultApi,
    session: useSession(),
    locale: () => (typeof navigator === 'undefined' ? '' : navigator.language),
  })
  return shared
}
