import type { FolderLang, Layout } from '../bindings'
import { catalogs } from '../composables/useT'

/**
 * Estensioni da testo libero: separate da virgola, punto e virgola o spazio, senza punto
 * iniziale, minuscole, senza duplicati. Stesse regole di `clean_extensions` in Rust.
 */
export function parseExtensions(text: string): string[] {
  const out: string[] = []
  for (const raw of text.split(/[\s,;]+/)) {
    const e = raw.trim().replace(/^\.+/, '').toLowerCase()
    if (e && e.length <= 10 && /^[a-z0-9]+$/.test(e) && !out.includes(e)) out.push(e)
  }
  return out
}

export function formatExtensions(list: readonly string[]): string {
  return list.join(', ')
}

export type YearResult = { valid: true; value: number | null } | { valid: false }

/** Anno del filtro: vuoto = tutti, altrimenti 4 cifre tra 1900 e 2100. */
export function parseYear(text: string): YearResult {
  const t = text.trim()
  if (t === '') return { valid: true, value: null }
  if (!/^\d{4}$/.test(t)) return { valid: false }
  const n = Number(t)
  return n >= 1900 && n <= 2100 ? { valid: true, value: n } : { valid: false }
}

/** Data d'esempio per mostrare come diventerà ogni struttura. */
const SAMPLE = { year: 2024, month: 3, day: 15 }

/** Percorso d'esempio di una struttura, uguale a quello che produce `layout::dest_rel` in Rust. */
export function layoutExample(layout: Layout, lang: FolderLang): string {
  const { year: y, month: m, day: d } = SAMPLE
  const mm = String(m).padStart(2, '0')
  const dd = String(d).padStart(2, '0')
  const monthName = catalogs[lang === 'Cs' ? 'cs' : 'it'][`month.${m}`]
  switch (layout) {
    case 'YearMonth':
      return `${y}/${mm}`
    case 'YearMonthNamed':
      return `${y}/${mm} - ${monthName}`
    case 'YearYm':
      return `${y}/${y}-${mm}`
    case 'YearYmd':
      return `${y}/${y}-${mm}-${dd}`
  }
}
