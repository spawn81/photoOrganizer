import { onScopeDispose, ref, watch, type Ref } from 'vue'

/**
 * Copia di un testo che si aggiorna al massimo ogni `intervalMs`. Serve alle regioni
 * `aria-live`: l'avanzamento cambia 20 volte al secondo, ma un lettore di schermo non
 * deve essere inondato (design 8.7: annunci a 1 al secondo).
 * Il primo valore e quello finale passano sempre.
 */
export function useThrottledText(source: Ref<string>, intervalMs = 1000) {
  const text = ref(source.value)
  let last = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  function flush() {
    timer = undefined
    text.value = source.value
    last = Date.now()
  }

  watch(source, () => {
    const wait = last + intervalMs - Date.now()
    if (wait <= 0) {
      flush()
    } else if (timer === undefined) {
      timer = setTimeout(flush, wait)
    }
  })

  onScopeDispose(() => {
    if (timer !== undefined) clearTimeout(timer)
  })
  return text
}
