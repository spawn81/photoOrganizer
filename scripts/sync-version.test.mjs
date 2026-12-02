// @vitest-environment node
import { describe, expect, it } from 'vitest'
import {
  findProblems,
  isValidVersion,
  readCargoVersion,
  readLockVersions,
  writeCargoVersion,
  writeLockVersions,
} from './sync-version.mjs'

const TOML = `[workspace]
members = ["crates/photo_core"]

[workspace.package]
version = "0.1.0"
edition = "2021"

[package]
name = "photo-organizer"
version.workspace = true
`

const LOCK = `[[package]]
name = "photo-organizer"
version = "0.1.0"
dependencies = ["x"]

[[package]]
name = "photo_core"
version = "0.1.0"
dependencies = ["y"]

[[package]]
name = "serde"
version = "1.0.229"
source = "registry+https://github.com/rust-lang/crates.io-index"
`

const CONF = JSON.stringify({ version: '../package.json' })

describe('versione', () => {
  it('accetta semver e prerelease, rifiuta il resto', () => {
    for (const v of ['0.1.0', '1.2.3', '1.0.0-rc.1']) expect(isValidVersion(v), v).toBe(true)
    for (const v of ['1.2', 'v1.2.3', '1.2.3.4', '', 'latest'])
      expect(isValidVersion(v), v).toBe(false)
  })

  it('legge e scrive la versione di [workspace.package] senza toccare altro', () => {
    expect(readCargoVersion(TOML)).toBe('0.1.0')
    const out = writeCargoVersion(TOML, '2.3.4')
    expect(readCargoVersion(out)).toBe('2.3.4')
    expect(out).toContain('version.workspace = true')
    expect(out).toContain('edition = "2021"')
  })

  it('Cargo.lock: aggiorna solo i crate del workspace, non le dipendenze', () => {
    expect(readLockVersions(LOCK)).toEqual({ 'photo-organizer': '0.1.0', photo_core: '0.1.0' })
    const out = writeLockVersions(LOCK, '2.3.4')
    expect(readLockVersions(out)).toEqual({ 'photo-organizer': '2.3.4', photo_core: '2.3.4' })
    expect(out).toContain('name = "serde"\nversion = "1.0.229"')
  })

  it('non rileva problemi se è tutto allineato', () => {
    expect(
      findProblems({ pkgVersion: '0.1.0', cargoToml: TOML, cargoLock: LOCK, tauriConf: CONF }),
    ).toEqual([])
  })

  it('rileva Cargo.toml, Cargo.lock e tauri.conf.json fuori allineamento', () => {
    const bumped = writeCargoVersion(TOML, '0.2.0')
    let p = findProblems({
      pkgVersion: '0.1.0',
      cargoToml: bumped,
      cargoLock: LOCK,
      tauriConf: CONF,
    })
    expect(p).toHaveLength(1)
    expect(p[0]).toMatch(/Cargo\.toml: 0\.2\.0/)

    p = findProblems({
      pkgVersion: '0.3.0',
      cargoToml: writeCargoVersion(TOML, '0.3.0'),
      cargoLock: LOCK,
      tauriConf: CONF,
    })
    expect(p.map((x) => x.match(/\(([^)]+)\)/)?.[1])).toEqual(['photo-organizer', 'photo_core'])

    p = findProblems({
      pkgVersion: '0.1.0',
      cargoToml: TOML,
      cargoLock: LOCK,
      tauriConf: JSON.stringify({ version: '0.1.0' }),
    })
    expect(p).toHaveLength(1)
    expect(p[0]).toMatch(/tauri\.conf\.json/)
  })

  it('una versione non valida in package.json è un problema', () => {
    const p = findProblems({ pkgVersion: 'abc', cargoToml: TOML, cargoLock: LOCK, tauriConf: CONF })
    expect(p[0]).toMatch(/non valida/)
  })
})
