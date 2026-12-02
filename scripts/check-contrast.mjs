#!/usr/bin/env node
// Verifica i contrasti WCAG AA dei token dei due temi in app/assets/css/main.css.
// Uso: node scripts/check-contrast.mjs   (esce con codice 1 se una coppia non passa)

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const CSS_PATH = fileURLToPath(new URL('../app/assets/css/main.css', import.meta.url))

/** Coppie da verificare: [primo piano, sfondo, soglia minima, descrizione]. */
export const PAIRS = [
  ['text', 'bg', 4.5, 'testo su sfondo'],
  ['text', 'surface', 4.5, 'testo su superficie'],
  ['text', 'surface-2', 4.5, 'testo su superficie secondaria'],
  ['text-2', 'bg', 4.5, 'testo secondario su sfondo'],
  ['text-2', 'surface', 4.5, 'testo secondario su superficie'],
  ['text-2', 'surface-2', 4.5, 'testo secondario su superficie secondaria'],
  ['accent-text', 'accent', 4.5, 'testo del pulsante primario'],
  ['accent-text', 'accent-hover', 4.5, 'testo del pulsante primario al passaggio'],
  ['accent', 'surface', 4.5, 'accento usato come testo su superficie'],
  ['text', 'accent-soft', 4.5, 'testo su riga selezionata'],
  ['ok', 'surface', 4.5, 'stato ok (testo)'],
  ['warn', 'surface', 4.5, 'stato attenzione (testo)'],
  ['err', 'surface', 4.5, 'stato errore (testo)'],
  ['ok', 'surface-2', 4.5, 'stato ok su superficie secondaria'],
  ['warn', 'surface-2', 4.5, 'stato attenzione su superficie secondaria'],
  ['err', 'surface-2', 4.5, 'stato errore su superficie secondaria'],
  // Componenti non testuali (WCAG 1.4.11): almeno 3:1.
  ['focus', 'bg', 3, 'indicatore di focus su sfondo'],
  ['focus', 'surface', 3, 'indicatore di focus su superficie'],
  ['control', 'surface', 3, 'bordo dei controlli su superficie'],
  ['control', 'bg', 3, 'bordo dei controlli su sfondo'],
]

/** Estrae le variabili `--nome: #rrggbb` di un blocco con il selettore indicato. */
export function readTheme(css, selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const block = new RegExp(`${escaped}\\s*\\{([^}]*)\\}`).exec(css)
  if (!block) throw new Error(`Blocco non trovato: ${selector}`)
  const vars = {}
  for (const m of block[1].matchAll(/--([a-z0-9-]+)\s*:\s*(#[0-9a-fA-F]{6})\s*;/g)) {
    vars[m[1]] = m[2]
  }
  return vars
}

function luminance(hex) {
  const channel = (i) => {
    const v = parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(0) + 0.7152 * channel(1) + 0.0722 * channel(2)
}

export function contrast(a, b) {
  const [l1, l2] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (l1 + 0.05) / (l2 + 0.05)
}

/** Restituisce l'elenco dei risultati; `ok` è falso se una coppia non raggiunge la soglia. */
export function checkTheme(name, vars) {
  return PAIRS.map(([fg, bg, min, label]) => {
    if (!vars[fg] || !vars[bg]) {
      return { theme: name, fg, bg, min, label, ratio: 0, ok: false, missing: true }
    }
    const ratio = contrast(vars[fg], vars[bg])
    return { theme: name, fg, bg, min, label, ratio, ok: ratio >= min }
  })
}

export function checkAll(css = readFileSync(CSS_PATH, 'utf8')) {
  const light = readTheme(css, ":root,\n:root[data-theme='light']")
  const dark = readTheme(css, ":root[data-theme='dark']")
  return [...checkTheme('chiaro', light), ...checkTheme('scuro', dark)]
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const results = checkAll()
  let failed = 0
  for (const r of results) {
    const mark = r.ok ? 'ok ' : 'NO '
    if (!r.ok) failed++
    console.log(
      `${mark} ${r.theme.padEnd(6)} ${r.fg} su ${r.bg}: ${r.ratio.toFixed(2)}:1 (min ${r.min}) ${r.label}`,
    )
  }
  if (failed) {
    console.error(`\n${failed} coppie sotto la soglia.`)
    process.exit(1)
  }
  console.log(`\nTutte le ${results.length} coppie rispettano la soglia.`)
}
