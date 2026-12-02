/** Larghezze minime e iniziali delle colonne della tabella, in pixel. */
export interface ColumnDef {
  key: 'include' | 'name' | 'date' | 'source' | 'dest' | 'status'
  min: number
  initial: number
  /** Se vero la colonna non si ridimensiona (la casella di inclusione). */
  fixed?: boolean
}

export const COLUMNS: readonly ColumnDef[] = [
  { key: 'include', min: 36, initial: 36, fixed: true },
  { key: 'name', min: 120, initial: 240 },
  { key: 'date', min: 84, initial: 100 },
  { key: 'source', min: 90, initial: 130 },
  { key: 'dest', min: 120, initial: 260 },
  { key: 'status', min: 100, initial: 130 },
]

export function clampWidth(def: ColumnDef, width: number): number {
  if (def.fixed) return def.initial
  return Math.max(def.min, Math.round(width))
}
