import { nextTick } from 'vue'
import { beforeEach, describe, expect, it } from 'vitest'
import { resetThemeForTests, resolveTheme, useTheme } from './useTheme'

/** `Window` finto con una `matchMedia` controllabile. */
function fakeWindow(initialDark: boolean) {
  const listeners: Array<(e: { matches: boolean }) => void> = []
  const query = {
    matches: initialDark,
    addEventListener: (_: string, fn: (e: { matches: boolean }) => void) => listeners.push(fn),
  }
  const win = {
    matchMedia: () => query,
    document: { documentElement: { dataset: {} as Record<string, string> } },
  } as unknown as Window
  return {
    win,
    theme: () => (win.document.documentElement.dataset as Record<string, string>).theme,
    emit: (matches: boolean) => listeners.forEach((fn) => fn({ matches })),
  }
}

describe('resolveTheme', () => {
  it('la scelta esplicita vince sul sistema', () => {
    expect(resolveTheme('light', true)).toBe('light')
    expect(resolveTheme('dark', false)).toBe('dark')
  })

  it('"sistema" segue la preferenza del sistema', () => {
    expect(resolveTheme('system', true)).toBe('dark')
    expect(resolveTheme('system', false)).toBe('light')
  })
})

describe('useTheme', () => {
  beforeEach(resetThemeForTests)

  it('all’avvio applica il tema del sistema', async () => {
    const w = fakeWindow(true)
    useTheme().start(w.win)
    await nextTick()
    expect(w.theme()).toBe('dark')
  })

  it('segue i cambi del sistema solo se la scelta è "sistema"', async () => {
    const w = fakeWindow(false)
    const t = useTheme()
    t.start(w.win)
    await nextTick()
    expect(w.theme()).toBe('light')
    w.emit(true)
    await nextTick()
    expect(w.theme()).toBe('dark')

    t.setTheme('light')
    await nextTick()
    w.emit(true)
    await nextTick()
    expect(w.theme()).toBe('light')
  })

  it('setTheme cambia subito il tema applicato', async () => {
    const w = fakeWindow(false)
    const t = useTheme()
    t.start(w.win)
    t.setTheme('dark')
    await nextTick()
    expect(w.theme()).toBe('dark')
    expect(t.pref.value).toBe('dark')
    expect(t.resolved.value).toBe('dark')
  })

  it('start è idempotente', async () => {
    const w = fakeWindow(false)
    const t = useTheme()
    t.start(w.win)
    t.start(w.win)
    t.setTheme('dark')
    await nextTick()
    expect(w.theme()).toBe('dark')
  })
})
