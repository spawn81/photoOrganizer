import { onScopeDispose, ref } from 'vue'
import { classifyDrop } from '../utils/drop'
import type { PathRepr } from '../bindings'

export interface DropHandlers {
  onFolder: (path: PathRepr) => void
  onReject: () => void
}

/**
 * Drag & drop di una cartella sulla finestra (R1.2). Usa l'evento nativo di Tauri, che
 * fornisce i percorsi; fuori da Tauri (anteprima nel browser) non fa nulla.
 */
export function useDropTarget(handlers: DropHandlers) {
  const active = ref(false)
  let unlisten: (() => void) | undefined

  async function start() {
    try {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview')
      unlisten = await getCurrentWebview().onDragDropEvent((event) => {
        const p = event.payload
        if (p.type === 'enter' || p.type === 'over') {
          active.value = true
        } else if (p.type === 'leave') {
          active.value = false
        } else if (p.type === 'drop') {
          active.value = false
          const verdict = classifyDrop(p.paths)
          if (verdict.kind === 'ok') handlers.onFolder(verdict.path)
          else handlers.onReject()
        }
      })
    } catch {
      // Non siamo dentro Tauri: nessun drag & drop nativo.
    }
  }

  onScopeDispose(() => unlisten?.())
  return { active, start }
}
