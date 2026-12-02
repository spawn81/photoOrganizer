/** Formatta un intero con i separatori della lingua indicata. */
export function formatCount(value: number, locale: string): string {
  return new Intl.NumberFormat(locale).format(value)
}
