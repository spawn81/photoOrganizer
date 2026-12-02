import { describe, expect, it } from 'vitest'
import { formatCount } from './format'

describe('formatCount', () => {
  it('usa il separatore delle migliaia italiano', () => {
    expect(formatCount(12480, 'it')).toBe('12.480')
  })

  it('usa lo spazio come separatore in ceco', () => {
    expect(formatCount(12480, 'cs').replace(/\s/g, ' ')).toBe('12 480')
  })
})
