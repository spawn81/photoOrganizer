#!/usr/bin/env node
// Verifica il budget di peso del frontend generato (.output/public/_nuxt).
// Uso: node scripts/check-bundle.mjs   (esce con 1 se un budget è superato)

import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { gzipSync } from 'node:zlib'

/** Budget in byte compressi con gzip (design 1.3). */
export const BUDGETS = { js: 150 * 1024, css: 30 * 1024 }

/** Somma dei byte compressi dei file con l'estensione indicata. */
export function gzipTotal(dir, ext) {
  let total = 0
  for (const name of readdirSync(dir)) {
    if (!name.endsWith(`.${ext}`)) continue
    total += gzipSync(readFileSync(join(dir, name))).length
  }
  return total
}

/** Esito per ogni budget: `{ kind, size, budget, ok }`. */
export function evaluate(sizes, budgets = BUDGETS) {
  return Object.entries(budgets).map(([kind, budget]) => ({
    kind,
    size: sizes[kind] ?? 0,
    budget,
    ok: (sizes[kind] ?? 0) <= budget,
  }))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = fileURLToPath(new URL('../.output/public/_nuxt', import.meta.url))
  let results
  try {
    results = evaluate({ js: gzipTotal(dir, 'js'), css: gzipTotal(dir, 'css') })
  } catch (e) {
    console.error(`Impossibile leggere ${dir}: esegui prima "pnpm generate". (${e.message})`)
    process.exit(2)
  }
  const kb = (n) => (n / 1024).toFixed(1)
  for (const r of results) {
    console.log(
      `${r.ok ? 'ok ' : 'NO '} ${r.kind.toUpperCase().padEnd(3)} ${kb(r.size)} kB gzip (budget ${kb(r.budget)} kB)`,
    )
  }
  if (results.some((r) => !r.ok)) {
    console.error('\nBudget di peso superato.')
    process.exit(1)
  }
}
