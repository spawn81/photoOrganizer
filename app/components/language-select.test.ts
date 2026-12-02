import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import LanguageSelect from './LanguageSelect.vue'

const names = { it: 'Italiano', cs: 'Čeština' } as const

function make(modelValue: 'it' | 'cs' = 'it') {
  return mount(LanguageSelect, { props: { modelValue, label: 'Lingua dell’interfaccia', names } })
}

describe('LanguageSelect', () => {
  it('è un gruppo di radio nativi con legenda accessibile', () => {
    const w = make()
    expect(w.element.tagName).toBe('FIELDSET')
    expect(w.get('legend').text()).toBe('Lingua dell’interfaccia')
    expect(w.get('legend').classes()).toContain('sr-only')
    const radios = w.findAll('input[type="radio"]')
    expect(radios).toHaveLength(2)
    expect(new Set(radios.map((r) => r.attributes('name'))).size).toBe(1)
  })

  it('ogni scelta ha il nome esteso come etichetta e mostra la sigla', () => {
    const w = make()
    const radios = w.findAll('input')
    expect(radios.map((r) => r.attributes('aria-label'))).toEqual(['Italiano', 'Čeština'])
    expect(w.findAll('label').map((l) => l.text())).toEqual(['IT', 'CS'])
    expect(w.findAll('label').map((l) => l.attributes('lang'))).toEqual(['it', 'cs'])
  })

  it('segna la lingua corrente', () => {
    const it = make('it').findAll('input')
    expect((it[0]!.element as HTMLInputElement).checked).toBe(true)
    const cs = make('cs').findAll('input')
    expect((cs[1]!.element as HTMLInputElement).checked).toBe(true)
  })

  it('emette la nuova lingua', async () => {
    const w = make('it')
    await w.findAll('input')[1]!.setValue(true)
    expect(w.emitted('update:modelValue')?.[0]).toEqual(['cs'])
  })
})
