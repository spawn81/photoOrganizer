import { readonly, ref, watchEffect } from 'vue'
import cs from '../i18n/cs.json'
import it from '../i18n/it.json'

export type Lang = 'it' | 'cs'
export const LANGS: readonly Lang[] = ['it', 'cs']
export type Catalog = Record<string, string>
export type Params = Record<string, string | number>

type Tree = { [key: string]: string | Tree }

/** `{ a: { b: "x" } }` → `{ "a.b": "x" }`. */
export function flatten(tree: Tree, prefix = ''): Catalog {
  const out: Catalog = {}
  for (const [key, value] of Object.entries(tree)) {
    const path = prefix ? `${prefix}.${key}` : key
    if (typeof value === 'string') out[path] = value
    else Object.assign(out, flatten(value, path))
  }
  return out
}

export const catalogs: Record<Lang, Catalog> = {
  it: flatten(it as Tree),
  cs: flatten(cs as Tree),
}

/** Categorie di plurale richieste da ogni lingua (CLDR). */
export const PLURAL_CATEGORIES: Record<Lang, readonly Intl.LDMLPluralRule[]> = {
  it: ['one', 'other'],
  cs: ['one', 'few', 'many', 'other'],
}

export interface TranslateOptions {
  /** Chiamata quando una chiave manca nella lingua richiesta e si ripiega sull'italiano. */
  onMissing?: (key: string, lang: Lang) => void
  /** Solo per lo sviluppo: se la chiave manca ovunque restituisce la chiave invece di "". */
  showKeys?: boolean
  catalogs?: Record<Lang, Catalog>
}

function lookup(catalog: Catalog, key: string, lang: Lang, count: number | undefined) {
  if (count !== undefined) {
    const category = new Intl.PluralRules(lang).select(count)
    return catalog[`${key}.${category}`] ?? catalog[`${key}.other`] ?? catalog[key]
  }
  return catalog[key]
}

/**
 * Traduce una chiave. Con `params.count` sceglie la forma di plurale della lingua
 * (`chiave.one`, `.few`, `.many`, `.other`). Se la chiave manca nella lingua scelta usa
 * l'italiano; non restituisce mai una chiave grezza, salvo `showKeys`.
 */
export function translate(
  lang: Lang,
  key: string,
  params?: Params,
  options: TranslateOptions = {},
): string {
  const source = options.catalogs ?? catalogs
  const count = typeof params?.count === 'number' ? params.count : undefined
  let text = lookup(source[lang], key, lang, count)
  if (text === undefined) {
    options.onMissing?.(key, lang)
    text = lookup(source.it, key, 'it', count)
  }
  if (text === undefined) return options.showKeys ? key : ''
  return interpolate(text, lang, params)
}

function interpolate(text: string, lang: Lang, params?: Params): string {
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (_, name: string) => {
    const value = params[name]
    if (value === undefined) return ''
    return typeof value === 'number' ? formatNumber(value, lang) : value
  })
}

export function formatNumber(value: number, lang: Lang): string {
  return new Intl.NumberFormat(lang).format(value)
}

/** Data di calendario (senza fuso) come "15/03/2024" o "15. 03. 2024". */
export function formatCivilDate(
  date: { year: number; month: number; day: number },
  lang: Lang,
): string {
  const utc = new Date(Date.UTC(date.year, date.month - 1, date.day))
  return new Intl.DateTimeFormat(lang, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    timeZone: 'UTC',
  }).format(utc)
}

/** Lingua dell'interfaccia dal locale del sistema (`cs-CZ` → `cs`); altrimenti italiano. */
export function langFromLocale(locale: string | undefined): Lang {
  const primary = (locale ?? '').split(/[-_]/)[0]?.toLowerCase()
  return primary === 'cs' ? 'cs' : 'it'
}

const lang = ref<Lang>('it')
const warned = new Set<string>()

function warnOnce(key: string, l: Lang) {
  const id = `${l}:${key}`
  if (warned.has(id)) return
  warned.add(id)
  console.warn(`[i18n] manca la traduzione "${key}" per "${l}": uso l'italiano`)
}

export function useT() {
  function t(key: string, params?: Params): string {
    return translate(lang.value, key, params, { onMissing: warnOnce })
  }

  return {
    lang: readonly(lang),
    t,
    n: (value: number) => formatNumber(value, lang.value),
    date: (d: { year: number; month: number; day: number }) => formatCivilDate(d, lang.value),
    setLang(next: Lang) {
      lang.value = next
    },
    /** Tiene `<html lang>` allineato alla lingua scelta (plugin client). */
    start(win: Window = window) {
      watchEffect(() => {
        win.document.documentElement.lang = lang.value
      })
    },
  }
}

/** Solo per i test. */
export function resetLangForTests() {
  lang.value = 'it'
  warned.clear()
}
