// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { checkAll, checkTheme, contrast, readTheme } from './check-contrast.mjs'

const CSS = readFileSync(
  fileURLToPath(new URL('../app/assets/css/main.css', import.meta.url)),
  'utf8',
)
const LIGHT = ":root,\n:root[data-theme='light']"
const DARK = ":root[data-theme='dark']"

describe('calcolo del contrasto', () => {
  it('bianco e nero valgono 21:1, due colori uguali 1:1', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5)
    expect(contrast('#ffffff', '#000000')).toBeCloseTo(21, 5)
    expect(contrast('#777777', '#777777')).toBeCloseTo(1, 5)
  })

  it('grigio #767676 su bianco è il limite AA (4,54:1)', () => {
    expect(contrast('#767676', '#ffffff')).toBeCloseTo(4.54, 2)
  })
})

describe('token dei temi', () => {
  it('tutte le coppie rispettano la soglia in entrambi i temi', () => {
    const failures = checkAll(CSS).filter((r) => !r.ok)
    expect(failures).toEqual([])
  })

  it('il controllo fallisce davvero se un colore è troppo chiaro', () => {
    const light = readTheme(CSS, LIGHT)
    const rotto = { ...light, 'text-2': '#b5b2ab' }
    const failures = checkTheme('chiaro', rotto).filter((r) => !r.ok)
    expect(failures.length).toBeGreaterThan(0)
    expect(failures.every((f) => f.fg === 'text-2')).toBe(true)
  })

  it('una variabile mancante è un errore, non un passaggio silenzioso', () => {
    const light = readTheme(CSS, LIGHT)
    delete light.err
    const missing = checkTheme('chiaro', light).filter((r) => r.missing)
    expect(missing.length).toBeGreaterThan(0)
  })

  it('i due temi definiscono esattamente le stesse variabili', () => {
    const keys = (v) => Object.keys(v).sort()
    expect(keys(readTheme(CSS, DARK))).toEqual(keys(readTheme(CSS, LIGHT)))
  })

  it('un solo colore d’accento: i colori di stato non sono l’accento', () => {
    for (const sel of [LIGHT, DARK]) {
      const v = readTheme(CSS, sel)
      expect(new Set([v.accent, v.ok, v.warn, v.err]).size).toBe(4)
    }
  })
})

describe('regole di accessibilità nel CSS', () => {
  it('rispetta prefers-reduced-motion', () => {
    expect(CSS).toMatch(/@media \(prefers-reduced-motion: reduce\)/)
  })

  it('il focus da tastiera è sempre visibile', () => {
    expect(CSS).toMatch(/:focus-visible\s*\{[^}]*outline:\s*2px solid var\(--focus\)/)
  })

  it('niente ombre morbide generiche: l’unica ombra è quella dei dialog', () => {
    expect(CSS).toMatch(/--shadow-\*:\s*initial/)
    expect([...CSS.matchAll(/--shadow-([a-z-]+):/g)].map((m) => m[1])).toEqual(['dialog'])
  })

  it('niente CDN né risorse remote', () => {
    expect(CSS).not.toMatch(/https?:\/\//)
    expect(CSS).not.toMatch(/@import\s+url/)
  })
})
