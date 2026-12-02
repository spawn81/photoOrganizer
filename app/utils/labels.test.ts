import { describe, expect, it } from 'vitest'
import { catalogs } from '../composables/useT'
import { ALL_STATUSES, sourceKey, statusKey } from './labels'

describe('etichette', () => {
  it('ogni stato e ogni fonte ha un testo in italiano e in ceco', () => {
    for (const lang of ['it', 'cs'] as const) {
      for (const s of ALL_STATUSES)
        expect(catalogs[lang][statusKey(s)], `${lang} ${s}`).toBeTruthy()
      for (const src of ['Exif', 'VideoMeta', 'FileName', 'Modified'] as const) {
        expect(catalogs[lang][sourceKey(src)], `${lang} ${src}`).toBeTruthy()
      }
    }
  })

  it('l’elenco degli stati coincide con quello di Rust', async () => {
    const { readFileSync } = await import('node:fs')
    const { resolve } = await import('node:path')
    const model = readFileSync(
      resolve(__dirname, '../../src-tauri/crates/photo_core/src/model.rs'),
      'utf8',
    )
    const body = /pub enum PlanStatus \{([^}]*)\}/.exec(model)![1]!
    const variants = [...body.matchAll(/^\s*([A-Z][A-Za-z]+),?\s*$/gm)].map((m) => m[1])
    expect([...ALL_STATUSES].sort()).toEqual([...variants].sort())
  })

  it('stati diversi hanno chiavi diverse', () => {
    expect(new Set(ALL_STATUSES.map(statusKey)).size).toBe(ALL_STATUSES.length)
  })
})
