import { computed, readonly, ref, watchEffect } from 'vue'

export type ThemePref = 'light' | 'dark' | 'system'
export type ResolvedTheme = 'light' | 'dark'

const pref = ref<ThemePref>('system')
const systemDark = ref(false)
let started = false

/** Tema effettivo: la scelta esplicita, oppure quella del sistema. */
export function resolveTheme(choice: ThemePref, prefersDark: boolean): ResolvedTheme {
  if (choice === 'system') return prefersDark ? 'dark' : 'light'
  return choice
}

/**
 * Tema chiaro, scuro o del sistema. Imposta `data-theme` su `<html>`: i due temi sono
 * blocchi di variabili CSS distinti (vedi `main.css`), non uno l'inversione dell'altro.
 */
export function useTheme() {
  const resolved = computed(() => resolveTheme(pref.value, systemDark.value))

  /** Da chiamare una volta all'avvio (plugin client). */
  function start(win: Window = window) {
    if (started) return
    started = true
    const query = win.matchMedia('(prefers-color-scheme: dark)')
    systemDark.value = query.matches
    query.addEventListener('change', (e) => {
      systemDark.value = e.matches
    })
    watchEffect(() => {
      win.document.documentElement.dataset.theme = resolved.value
    })
  }

  function setTheme(choice: ThemePref) {
    pref.value = choice
  }

  return { pref: readonly(pref), resolved, setTheme, start }
}

/** Solo per i test: riporta lo stato iniziale. */
export function resetThemeForTests() {
  pref.value = 'system'
  systemDark.value = false
  started = false
}
