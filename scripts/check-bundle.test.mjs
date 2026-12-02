// @vitest-environment node
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { describe, expect, it } from 'vitest'
import { BUDGETS, evaluate, gzipTotal } from './check-bundle.mjs'

describe('budget di peso', () => {
  it('somma i byte compressi solo dei file dell’estensione richiesta', () => {
    const dir = mkdtempSync(join(tmpdir(), 'bundle-'))
    const a = 'a'.repeat(5000)
    const b = 'b'.repeat(7000)
    writeFileSync(join(dir, 'x.js'), a)
    writeFileSync(join(dir, 'y.js'), b)
    writeFileSync(join(dir, 'z.css'), a)
    writeFileSync(join(dir, 'nota.txt'), a)
    expect(gzipTotal(dir, 'js')).toBe(gzipSync(a).length + gzipSync(b).length)
    expect(gzipTotal(dir, 'css')).toBe(gzipSync(a).length)
    expect(gzipTotal(dir, 'map')).toBe(0)
  })

  it('segnala il superamento e non l’uguaglianza', () => {
    const r = evaluate({ js: BUDGETS.js, css: BUDGETS.css + 1 })
    expect(r.find((x) => x.kind === 'js').ok).toBe(true)
    expect(r.find((x) => x.kind === 'css').ok).toBe(false)
  })

  it('i budget sono quelli del design', () => {
    expect(BUDGETS).toEqual({ js: 150 * 1024, css: 30 * 1024 })
  })
})
