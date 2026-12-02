#!/usr/bin/env node
// Versione unica: la fonte è `version` in package.json.
//
//   node scripts/sync-version.mjs            allinea Cargo.toml e Cargo.lock
//   node scripts/sync-version.mjs --check    esce con 1 se qualcosa è fuori allineamento
//   node scripts/sync-version.mjs --set 1.2.3  imposta la versione ovunque
//
// tauri.conf.json non si modifica: il suo campo `version` punta a ../package.json.

import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const ROOT = new URL('../', import.meta.url)
const file = (p) => fileURLToPath(new URL(p, ROOT))

const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/

export function isValidVersion(v) {
  return SEMVER.test(v)
}

/** Versione in `[workspace.package]` di Cargo.toml. */
export function readCargoVersion(toml) {
  const m = /\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/.exec(toml)
  return m ? m[1] : null
}

export function writeCargoVersion(toml, version) {
  if (!readCargoVersion(toml)) throw new Error('[workspace.package] version non trovata')
  return toml.replace(/(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]+(")/, `$1${version}$2`)
}

/** Crate del workspace elencati in Cargo.lock (solo quelli senza `source`). */
export const WORKSPACE_CRATES = ['photo-organizer', 'photo_core']

export function readLockVersions(lock) {
  const out = {}
  for (const name of WORKSPACE_CRATES) {
    const m = new RegExp(
      `\\[\\[package\\]\\]\\nname = "${name}"\\nversion = "([^"]+)"\\n(?!source)`,
    ).exec(lock)
    out[name] = m ? m[1] : null
  }
  return out
}

export function writeLockVersions(lock, version) {
  let out = lock
  for (const name of WORKSPACE_CRATES) {
    out = out.replace(
      new RegExp(`(\\[\\[package\\]\\]\\nname = "${name}"\\nversion = ")[^"]+("\\n(?!source))`),
      `$1${version}$2`,
    )
  }
  return out
}

/** Problemi di allineamento; l'elenco è vuoto se è tutto coerente. */
export function findProblems({ pkgVersion, cargoToml, cargoLock, tauriConf }) {
  const problems = []
  if (!isValidVersion(pkgVersion))
    problems.push(`package.json: versione non valida "${pkgVersion}"`)
  const cargo = readCargoVersion(cargoToml)
  if (cargo !== pkgVersion) problems.push(`Cargo.toml: ${cargo} ≠ package.json ${pkgVersion}`)
  for (const [name, v] of Object.entries(readLockVersions(cargoLock))) {
    if (v !== pkgVersion) problems.push(`Cargo.lock (${name}): ${v} ≠ package.json ${pkgVersion}`)
  }
  const conf = JSON.parse(tauriConf)
  if (conf.version !== '../package.json') {
    problems.push(`tauri.conf.json: "version" deve essere "../package.json", è "${conf.version}"`)
  }
  return problems
}

function readState() {
  return {
    pkg: JSON.parse(readFileSync(file('package.json'), 'utf8')),
    cargoToml: readFileSync(file('src-tauri/Cargo.toml'), 'utf8'),
    cargoLock: readFileSync(file('src-tauri/Cargo.lock'), 'utf8'),
    tauriConf: readFileSync(file('src-tauri/tauri.conf.json'), 'utf8'),
  }
}

function main(argv) {
  const state = readState()
  const setIndex = argv.indexOf('--set')
  if (setIndex !== -1) {
    const v = argv[setIndex + 1]
    if (!v || !isValidVersion(v)) {
      console.error(`Versione non valida: "${v}". Esempio: 1.2.3`)
      process.exit(2)
    }
    state.pkg.version = v
    writeFileSync(file('package.json'), JSON.stringify(state.pkg, null, 2) + '\n')
  }
  const version = state.pkg.version

  if (argv.includes('--check')) {
    const problems = findProblems({
      pkgVersion: version,
      cargoToml: state.cargoToml,
      cargoLock: state.cargoLock,
      tauriConf: state.tauriConf,
    })
    if (problems.length) {
      console.error(problems.join('\n'))
      console.error('\nEsegui: pnpm version:sync')
      process.exit(1)
    }
    console.log(`Versione ${version} allineata.`)
    return
  }

  writeFileSync(file('src-tauri/Cargo.toml'), writeCargoVersion(state.cargoToml, version))
  writeFileSync(file('src-tauri/Cargo.lock'), writeLockVersions(state.cargoLock, version))
  console.log(`Versione ${version} scritta in Cargo.toml e Cargo.lock.`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2))
