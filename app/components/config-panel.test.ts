import { mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it } from 'vitest'
import { resetLangForTests, useT } from '../composables/useT'
import { defaultOptions } from '../composables/useSession'
import { formatExtensions, layoutExample, parseExtensions, parseYear } from '../utils/config'
import ConfigPanel from './ConfigPanel.vue'
import FilterGroup from './FilterGroup.vue'
import LayoutPicker from './LayoutPicker.vue'

describe('parseExtensions', () => {
  it('pulisce come fa Rust: minuscole, senza punto, senza duplicati', () => {
    expect(parseExtensions(' .JPG, jpg ; Png  webp')).toEqual(['jpg', 'png', 'webp'])
  })

  it('scarta i valori non validi', () => {
    expect(parseExtensions('a/b, , ., molto_lunga_estensione, x y')).toEqual(['x', 'y'])
    expect(parseExtensions('')).toEqual([])
  })

  it('andata e ritorno con formatExtensions', () => {
    expect(formatExtensions(['jpg', 'png'])).toBe('jpg, png')
    expect(parseExtensions(formatExtensions(['jpg', 'png']))).toEqual(['jpg', 'png'])
  })
})

describe('parseYear', () => {
  it('vuoto = tutti gli anni', () => {
    expect(parseYear('')).toEqual({ valid: true, value: null })
    expect(parseYear('   ')).toEqual({ valid: true, value: null })
  })

  it('accetta solo 4 cifre in un intervallo plausibile', () => {
    expect(parseYear('2024')).toEqual({ valid: true, value: 2024 })
    for (const bad of ['24', '20244', 'abcd', '1899', '2101', '2O24', '20 4']) {
      expect(parseYear(bad).valid, bad).toBe(false)
    }
  })
})

describe('layoutExample (uguale a layout::dest_rel di Rust)', () => {
  it('italiano', () => {
    expect(layoutExample('YearMonth', 'It')).toBe('2024/03')
    expect(layoutExample('YearMonthNamed', 'It')).toBe('2024/03 - marzo')
    expect(layoutExample('YearYm', 'It')).toBe('2024/2024-03')
    expect(layoutExample('YearYmd', 'It')).toBe('2024/2024-03-15')
  })

  it('ceco: cambia solo il nome del mese', () => {
    expect(layoutExample('YearMonthNamed', 'Cs')).toBe('2024/03 - březen')
    expect(layoutExample('YearMonth', 'Cs')).toBe('2024/03')
  })
})

describe('FilterGroup', () => {
  beforeEach(resetLangForTests)

  const filters = () => defaultOptions().filters

  it('mostra anno, mese, tipo e i due elenchi di estensioni', () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    const labels = w.findAll('label').map((l) => l.text())
    expect(labels).toEqual([
      'Anno',
      'Mese',
      'Tipo di file',
      'Estensioni immagini',
      'Estensioni video',
    ])
    expect((w.findAll('input')[1]!.element as HTMLInputElement).value).toBe('jpg, jpeg, png')
  })

  it('l’anno valido aggiorna il filtro, vuoto lo toglie', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    await w.findAll('input')[0]!.setValue('2024')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([{ ...filters(), year: 2024 }])
    await w.findAll('input')[0]!.setValue('')
    expect(w.emitted('update:modelValue')?.[1]).toEqual([{ ...filters(), year: null }])
  })

  it('un anno non valido mostra l’errore e non cambia il filtro', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    await w.findAll('input')[0]!.setValue('20')
    expect(w.text()).toContain('Inserisci un anno di 4 cifre')
    expect(w.findAll('input')[0]!.attributes('aria-invalid')).toBe('true')
    expect(w.emitted('update:modelValue')).toBeUndefined()
  })

  it('il mese "Tutti" è null e gli altri sono numeri, con i nomi nella lingua scelta', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    const months = w.findAll('select')[0]!
    const labels = months.findAll('option').map((o) => o.text())
    expect(labels[0]).toBe('Tutti')
    expect(labels[3]).toBe('marzo')
    expect(labels).toHaveLength(13)
    await months.setValue('3')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([{ ...filters(), month: 3 }])
    await months.setValue('0')
    expect(w.emitted('update:modelValue')?.[1]).toEqual([{ ...filters(), month: null }])

    useT().setLang('cs')
    const cs = mount(FilterGroup, { props: { modelValue: filters() } })
    expect(cs.findAll('select')[0]!.findAll('option')[3]!.text()).toBe('březen')
  })

  it('il tipo di file emette il valore tipizzato', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    await w.findAll('select')[1]!.setValue('2')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([{ ...filters(), kind: 'Videos' }])
  })

  it('le estensioni digitate diventano un elenco pulito, senza riformattare il testo', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    const input = w.findAll('input')[1]!
    await input.setValue('.JPG, webp ')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([
      { ...filters(), image_exts: ['jpg', 'webp'] },
    ])
    expect((input.element as HTMLInputElement).value).toBe('.JPG, webp ')
  })

  it('un cambio dall’esterno (impostazioni caricate) aggiorna i campi', async () => {
    const w = mount(FilterGroup, { props: { modelValue: filters() } })
    await w.setProps({ modelValue: { ...filters(), year: 2022, image_exts: ['heic'] } })
    expect((w.findAll('input')[0]!.element as HTMLInputElement).value).toBe('2022')
    expect((w.findAll('input')[1]!.element as HTMLInputElement).value).toBe('heic')
  })

  it('disabilitato blocca tutti i campi', () => {
    const w = mount(FilterGroup, { props: { modelValue: filters(), disabled: true } })
    for (const el of [...w.findAll('input'), ...w.findAll('select')]) {
      expect(el.attributes('disabled')).toBeDefined()
    }
  })
})

describe('LayoutPicker', () => {
  beforeEach(resetLangForTests)

  it('mostra le 4 strutture con il percorso d’esempio', () => {
    const w = mount(LayoutPicker, { props: { modelValue: 'YearMonth', folderLang: 'It' } })
    const text = w.text()
    for (const sample of ['2024/03', '2024/03 - marzo', '2024/2024-03', '2024/2024-03-15']) {
      expect(text).toContain(sample)
    }
    expect(w.findAll('input[type="radio"]')).toHaveLength(4)
  })

  it('l’esempio segue la lingua dei nomi delle cartelle, non quella dell’interfaccia', () => {
    const w = mount(LayoutPicker, { props: { modelValue: 'YearMonth', folderLang: 'Cs' } })
    expect(w.text()).toContain('2024/03 - březen')
    expect(w.text()).toContain('Esempio:') // testo dell'interfaccia ancora in italiano
  })

  it('emette la struttura scelta', async () => {
    const w = mount(LayoutPicker, { props: { modelValue: 'YearMonth', folderLang: 'It' } })
    await w.findAll('input')[3]!.setValue(true)
    expect(w.emitted('update:modelValue')?.[0]).toEqual(['YearYmd'])
  })
})

describe('ConfigPanel', () => {
  beforeEach(resetLangForTests)

  const folder = { path: { text: '/Users/leon/Foto', raw: null }, name: 'Foto' }
  const make = (over: Record<string, unknown> = {}) =>
    mount(ConfigPanel, {
      props: { source: null, dest: null, modelValue: defaultOptions(), lang: 'it', ...over },
    })

  it('ha le sezioni previste e i testi nella lingua scelta', () => {
    const w = make()
    for (const text of [
      'Cartella',
      'Filtri',
      'Struttura delle cartelle',
      'Modalità',
      'Se il file esiste già',
    ]) {
      expect(w.text()).toContain(text)
    }
    expect(w.text()).toContain('Nessuna cartella')
    expect(w.text()).toContain('Come la sorgente')
  })

  it('il pulsante della cartella dice "Scegli" o "Cambia" secondo lo stato', () => {
    expect(make().text()).toContain('Scegli cartella…')
    const w = make({ source: folder })
    expect(w.text()).toContain('Cambia')
    expect(w.text()).toContain('/Users/leon/Foto')
  })

  it('emette pickSource, pickDest, resetDest e openSettings', async () => {
    const w = make({ source: folder, dest: folder })
    const byText = (s: string) => w.findAll('button').find((b) => b.text() === s)!
    await byText('Cambia').trigger('click')
    await byText('Scegli destinazione…').trigger('click')
    await byText('Usa la sorgente').trigger('click')
    await byText('Impostazioni').trigger('click')
    expect(w.emitted('pickSource')).toHaveLength(1)
    expect(w.emitted('pickDest')).toHaveLength(1)
    expect(w.emitted('resetDest')).toHaveLength(1)
    expect(w.emitted('openSettings')).toHaveLength(1)
  })

  it('modificare un’opzione emette tutte le opzioni con quella cambiata', async () => {
    const w = make()
    const copy = w
      .findAll('input[type="radio"]')
      .find((r) => r.element.parentElement?.textContent?.includes('Copia'))!
    await copy.setValue(true)
    const [emitted] = w.emitted('update:modelValue')![0] as [ReturnType<typeof defaultOptions>]
    expect(emitted.mode).toBe('Copy')
    expect(emitted.layout).toBe('YearMonth')
  })

  it('"Includi sottocartelle" e la data di modifica sono caselle', async () => {
    const w = make()
    const boxes = w.findAll('input[type="checkbox"]')
    expect(boxes).toHaveLength(2)
    await boxes[0]!.setValue(true)
    const [emitted] = w.emitted('update:modelValue')![0] as [ReturnType<typeof defaultOptions>]
    expect(emitted.recursive).toBe(true)
  })

  it('il selettore di lingua emette la nuova lingua', async () => {
    const w = make()
    await w
      .findAll('input[type="radio"]')
      .find((r) => r.attributes('aria-label') === 'Čeština')!
      .setValue(true)
    expect(w.emitted('update:lang')?.[0]).toEqual(['cs'])
  })

  it('durante un’operazione tutta la configurazione è disabilitata (R8.5)', () => {
    const w = make({ disabled: true, source: folder })
    const controls = [...w.findAll('input'), ...w.findAll('select')]
    expect(controls.length).toBeGreaterThan(10)
    // Il selettore di lingua e il pulsante Impostazioni restano usabili.
    const blocked = controls.filter(
      (c) => c.attributes('type') !== 'radio' || c.attributes('aria-label') === undefined,
    )
    for (const c of blocked) {
      const inDisabledFieldset = c.element.closest('fieldset[disabled]') !== null
      expect(c.attributes('disabled') !== undefined || inDisabledFieldset, c.html()).toBe(true)
    }
  })

  it('con la lingua ceca i testi cambiano', () => {
    useT().setLang('cs')
    const w = make({ lang: 'cs' })
    expect(w.text()).toContain('Filtry')
    expect(w.text()).toContain('Režim')
  })
})
