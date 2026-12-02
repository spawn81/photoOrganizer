import type { PathRepr } from '../bindings'

export type DropVerdict = { kind: 'ok'; path: PathRepr } | { kind: 'reject' }

/**
 * Un rilascio vale solo se contiene un solo elemento (R1.2, R1.3). Che sia davvero una
 * cartella lo decide Rust (`validate_folder`): qui non si guarda il disco.
 */
export function classifyDrop(paths: readonly string[] | undefined): DropVerdict {
  if (!paths || paths.length !== 1 || !paths[0]) return { kind: 'reject' }
  return { kind: 'ok', path: { text: paths[0], raw: null } }
}
