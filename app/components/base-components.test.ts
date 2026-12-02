import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { describe, expect, it } from 'vitest'
import BaseButton from './BaseButton.vue'
import BaseCheckbox from './BaseCheckbox.vue'
import BaseField from './BaseField.vue'
import BaseRadioGroup from './BaseRadioGroup.vue'
import BaseSelect from './BaseSelect.vue'
import ConfirmDialog from './ConfirmDialog.vue'
import ErrorBanner from './ErrorBanner.vue'
import ProgressBar from './ProgressBar.vue'

describe('BaseButton', () => {
  it('è un vero <button> di tipo "button" per default (raggiungibile da tastiera)', () => {
    const w = mount(BaseButton, { slots: { default: 'Organizza' } })
    expect(w.element.tagName).toBe('BUTTON')
    expect(w.attributes('type')).toBe('button')
    expect(w.text()).toBe('Organizza')
  })

  it('emette click', async () => {
    const w = mount(BaseButton)
    await w.trigger('click')
    expect(w.emitted('click')).toHaveLength(1)
  })

  it('da disabilitato non emette click', async () => {
    const w = mount(BaseButton, { props: { disabled: true } })
    await w.trigger('click')
    expect(w.emitted('click')).toBeUndefined()
    expect(w.attributes('disabled')).toBeDefined()
  })

  it('la variante primaria usa il colore d’accento, le altre no', () => {
    const primary = mount(BaseButton, { props: { variant: 'primary' } })
    const secondary = mount(BaseButton)
    expect(primary.classes()).toContain('bg-accent')
    expect(secondary.classes()).not.toContain('bg-accent')
  })

  it('il tipo submit si può scegliere', () => {
    expect(mount(BaseButton, { props: { type: 'submit' } }).attributes('type')).toBe('submit')
  })
})

describe('BaseField', () => {
  it('collega etichetta e campo', () => {
    const w = mount(BaseField, { props: { modelValue: '', label: 'Anno' } })
    const id = w.get('input').attributes('id')
    expect(id).toBeTruthy()
    expect(w.get('label').attributes('for')).toBe(id)
    expect(w.get('label').text()).toBe('Anno')
  })

  it('aggiorna il valore con v-model', async () => {
    const w = mount(BaseField, { props: { modelValue: '', label: 'Anno' } })
    await w.get('input').setValue('2024')
    expect(w.emitted('update:modelValue')?.[0]).toEqual(['2024'])
  })

  it('l’errore è annunciato: aria-invalid e aria-describedby', () => {
    const w = mount(BaseField, {
      props: { modelValue: 'x', label: 'Anno', error: 'Anno non valido', hint: '4 cifre' },
    })
    const input = w.get('input')
    expect(input.attributes('aria-invalid')).toBe('true')
    const ids = input.attributes('aria-describedby')!.split(' ')
    expect(ids).toHaveLength(2)
    expect(w.get(`#${CSS.escape(ids[0]!)}`).text()).toBe('Anno non valido')
    expect(w.get(`#${CSS.escape(ids[1]!)}`).text()).toBe('4 cifre')
    expect(input.classes()).toContain('border-err')
  })

  it('senza errore non ha aria-invalid', () => {
    const w = mount(BaseField, { props: { modelValue: '', label: 'Anno' } })
    expect(w.get('input').attributes('aria-invalid')).toBeUndefined()
    expect(w.get('input').attributes('aria-describedby')).toBeUndefined()
  })

  it('da disabilitato il campo è disabilitato', () => {
    const w = mount(BaseField, { props: { modelValue: '', label: 'Anno', disabled: true } })
    expect(w.get('input').attributes('disabled')).toBeDefined()
  })
})

describe('BaseSelect', () => {
  const options = [
    { value: null, label: 'Tutti' },
    { value: 1, label: 'gennaio' },
    { value: 2, label: 'febbraio' },
  ]

  it('collega etichetta e menu e seleziona il valore corrente', () => {
    const w = mount(BaseSelect, { props: { modelValue: 1, label: 'Mese', options } })
    expect(w.get('label').attributes('for')).toBe(w.get('select').attributes('id'))
    const selected = w.findAll('option').find((o) => (o.element as HTMLOptionElement).selected)
    expect(selected?.text()).toBe('gennaio')
  })

  it('restituisce il valore tipizzato, anche null e numeri', async () => {
    const w = mount(BaseSelect, { props: { modelValue: 1, label: 'Mese', options } })
    await w.get('select').setValue('2')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([2])
    await w.get('select').setValue('0')
    expect(w.emitted('update:modelValue')?.[1]).toEqual([null])
  })

  it('è un <select> nativo', () => {
    const w = mount(BaseSelect, { props: { modelValue: null, label: 'Mese', options } })
    expect(w.get('select').element.tagName).toBe('SELECT')
    expect(w.findAll('option')).toHaveLength(3)
  })
})

describe('BaseCheckbox', () => {
  it('collega etichetta e casella e emette un booleano', async () => {
    const w = mount(BaseCheckbox, { props: { modelValue: false, label: 'Includi sottocartelle' } })
    const box = w.get('input')
    expect(w.get('label').attributes('for')).toBe(box.attributes('id'))
    await box.setValue(true)
    expect(w.emitted('update:modelValue')?.[0]).toEqual([true])
  })

  it('la descrizione è collegata al campo', () => {
    const w = mount(BaseCheckbox, {
      props: { modelValue: true, label: 'A', description: 'Spiegazione' },
    })
    const described = w.get('input').attributes('aria-describedby')!
    expect(w.get(`#${CSS.escape(described)}`).text()).toBe('Spiegazione')
    expect((w.get('input').element as HTMLInputElement).checked).toBe(true)
  })
})

describe('BaseRadioGroup', () => {
  const options = [
    { value: 'Move', label: 'Sposta' },
    { value: 'Copy', label: 'Copia', description: 'Lascia gli originali' },
  ]

  it('è un fieldset con legenda e radio che condividono il nome', () => {
    const w = mount(BaseRadioGroup, { props: { modelValue: 'Move', legend: 'Modalità', options } })
    expect(w.element.tagName).toBe('FIELDSET')
    expect(w.get('legend').text()).toBe('Modalità')
    const names = new Set(w.findAll('input').map((i) => i.attributes('name')))
    expect(names.size).toBe(1)
  })

  it('segna quello corrente e emette la scelta', async () => {
    const w = mount(BaseRadioGroup, { props: { modelValue: 'Move', legend: 'Modalità', options } })
    const radios = w.findAll('input')
    expect((radios[0]!.element as HTMLInputElement).checked).toBe(true)
    await radios[1]!.setValue(true)
    expect(w.emitted('update:modelValue')?.[0]).toEqual(['Copy'])
  })

  it('la descrizione è collegata alla scelta', () => {
    const w = mount(BaseRadioGroup, { props: { modelValue: 'Move', legend: 'M', options } })
    const id = w.findAll('input')[1]!.attributes('aria-describedby')!
    expect(w.get(`#${CSS.escape(id)}`).text()).toBe('Lascia gli originali')
  })

  it('da disabilitato disabilita tutto il gruppo', () => {
    const w = mount(BaseRadioGroup, {
      props: { modelValue: 'Move', legend: 'M', options, disabled: true },
    })
    expect(w.get('fieldset').attributes('disabled')).toBeDefined()
  })
})

describe('ProgressBar', () => {
  it('espone i valori a chi usa un lettore di schermo', () => {
    const w = mount(ProgressBar, { props: { done: 25, total: 100, label: 'Avanzamento' } })
    const bar = w.get('[role="progressbar"]')
    expect(bar.attributes('aria-label')).toBe('Avanzamento')
    expect(bar.attributes('aria-valuenow')).toBe('25')
    expect(bar.attributes('aria-valuemax')).toBe('100')
    expect(w.text()).toContain('25%')
  })

  it('con totale zero non produce NaN', () => {
    const w = mount(ProgressBar, { props: { done: 0, total: 0, label: 'x' } })
    expect(w.text()).toContain('0%')
    expect(w.html()).not.toContain('NaN')
  })

  it('non supera il 100%', () => {
    const w = mount(ProgressBar, { props: { done: 150, total: 100, label: 'x' } })
    expect(w.text()).toContain('100%')
  })

  it('indeterminato: nessun valore corrente né percentuale', () => {
    const w = mount(ProgressBar, { props: { done: 0, total: 0, label: 'x', indeterminate: true } })
    expect(w.get('[role="progressbar"]').attributes('aria-valuenow')).toBeUndefined()
    expect(w.text()).not.toContain('%')
  })
})

describe('ErrorBanner', () => {
  it('è un avviso annunciato (role=alert) con il messaggio selezionabile', () => {
    const w = mount(ErrorBanner, { props: { message: 'Cartella non valida' } })
    expect(w.attributes('role')).toBe('alert')
    expect(w.text()).toContain('Cartella non valida')
    expect(w.find('[data-selectable]').exists()).toBe(true)
  })

  it('l’azione compare solo se ha un’etichetta e emette "action"', async () => {
    expect(
      mount(ErrorBanner, { props: { message: 'x' } })
        .find('button')
        .exists(),
    ).toBe(false)
    const w = mount(ErrorBanner, { props: { message: 'x', actionLabel: 'Riprova' } })
    await w.get('button').trigger('click')
    expect(w.emitted('action')).toHaveLength(1)
  })
})

describe('ConfirmDialog', () => {
  const props = { title: 'Annullare?', confirmLabel: 'Annulla operazione', cancelLabel: 'Indietro' }

  function dialogOf(w: ReturnType<typeof mount>) {
    return w.get('dialog').element as HTMLDialogElement
  }

  it('si apre e si chiude con la proprietà open', async () => {
    const w = mount(ConfirmDialog, { props: { ...props, open: false }, attachTo: document.body })
    expect(dialogOf(w).open).toBe(false)
    await w.setProps({ open: true })
    await nextTick()
    expect(dialogOf(w).open).toBe(true)
    await w.setProps({ open: false })
    await nextTick()
    expect(dialogOf(w).open).toBe(false)
    w.unmount()
  })

  it('è etichettato dal titolo', () => {
    const w = mount(ConfirmDialog, { props: { ...props, open: false }, attachTo: document.body })
    const labelledby = w.get('dialog').attributes('aria-labelledby')!
    expect(w.get(`#${CSS.escape(labelledby)}`).text()).toBe('Annullare?')
    w.unmount()
  })

  it('emette conferma e annulla dai pulsanti', async () => {
    const w = mount(ConfirmDialog, { props: { ...props, open: true }, attachTo: document.body })
    await w.get('[data-test="confirm"]').trigger('click')
    await w.get('[data-test="cancel"]').trigger('click')
    expect(w.emitted('confirm')).toHaveLength(1)
    expect(w.emitted('cancel')).toHaveLength(1)
    w.unmount()
  })

  it('Esc (evento cancel) emette "cancel" senza chiudere da solo', async () => {
    const w = mount(ConfirmDialog, { props: { ...props, open: true }, attachTo: document.body })
    const event = new Event('cancel', { cancelable: true })
    dialogOf(w).dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(dialogOf(w).open).toBe(true) // decide il genitore
    w.unmount()
  })

  it('azione distruttiva: il focus iniziale è su "annulla", non su "conferma"', () => {
    const danger = mount(ConfirmDialog, {
      props: { ...props, open: false, danger: true },
      attachTo: document.body,
    })
    expect(danger.get('[data-test="cancel"]').attributes('autofocus')).toBeDefined()
    expect(danger.get('[data-test="confirm"]').attributes('autofocus')).toBeUndefined()
    expect(danger.get('[data-test="confirm"]').classes()).toContain('text-err')
    danger.unmount()

    const normal = mount(ConfirmDialog, {
      props: { ...props, open: false },
      attachTo: document.body,
    })
    expect(normal.get('[data-test="confirm"]').attributes('autofocus')).toBeDefined()
    expect(normal.get('[data-test="cancel"]').attributes('autofocus')).toBeUndefined()
    normal.unmount()
  })
})
