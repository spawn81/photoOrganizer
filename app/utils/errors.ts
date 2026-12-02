import type { ItemError } from '../bindings'

type Translate = (key: string, params?: Record<string, string | number>) => string

/** Testo per un codice di errore; se il codice è nuovo e senza traduzione, un messaggio generico. */
export function errorText(t: Translate, code: string): string {
  return t(`error.${code}`) || t('error.unknown')
}

/** Righe dell'elenco errori da incollare altrove: `nome<TAB>motivo (dettaglio tecnico)`. */
export function errorsToText(errors: readonly ItemError[], t: Translate): string {
  return errors
    .map((e) => {
      const reason = errorText(t, e.code)
      return `${e.name}\t${reason}${e.detail ? ` (${e.detail})` : ''}`
    })
    .join('\n')
}

/** Quante righe di errore si disegnano: oltre, si mostra solo il conteggio. */
export const MAX_ERROR_ROWS = 500
