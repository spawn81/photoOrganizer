import type { DestFolder } from '../bindings'

export interface TreeRow {
  /** Percorso completo (es. `2024/03`), chiave stabile. */
  path: string
  /** Ultima componente (es. `03 - marzo`). */
  name: string
  depth: number
  /** File in questa cartella e in tutte le sottocartelle. */
  count: number
}

/**
 * Da un elenco di cartelle "foglia" con i conteggi costruisce le righe di un albero
 * ordinato, con le cartelle intermedie (es. l'anno) e i totali sommati.
 */
export function buildTree(folders: readonly DestFolder[]): TreeRow[] {
  const totals = new Map<string, number>()
  for (const f of folders) {
    const parts = f.path.split('/')
    for (let i = 1; i <= parts.length; i++) {
      const key = parts.slice(0, i).join('/')
      totals.set(key, (totals.get(key) ?? 0) + f.count)
    }
  }
  return [...totals.keys()]
    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
    .map((path) => {
      const parts = path.split('/')
      return {
        path,
        name: parts[parts.length - 1]!,
        depth: parts.length - 1,
        count: totals.get(path)!,
      }
    })
}
