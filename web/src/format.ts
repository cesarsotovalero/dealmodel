import type { Line } from './engine'

const digits = (count: number) =>
  new Intl.NumberFormat('en', { minimumFractionDigits: count, maximumFractionDigits: count, signDisplay: 'negative' })
const whole = digits(0)
const one = digits(1)
const two = digits(2)

const minus = (text: string) => text.replace('-', '−')

export const amount = (value: number) => minus(whole.format(value))
export const signed = (value: number) => (whole.format(value) === '0' ? '0' : (value > 0 ? '+' : '') + amount(value))
export const percent = (value: number) => `${minus(one.format(value * 100))}%`
export const multiple = (value: number) => `${minus(one.format(value))}x`

export function cell(value: number | null | undefined, format: Line['format']): string {
  if (value === null || value === undefined) return ''
  switch (format) {
    case 'amount':
      return minus(one.format(value))
    case 'percent':
      return percent(value)
    case 'multiple':
      return `${minus(two.format(value))}x`
    case 'year':
      return String(value)
    case 'check':
      return value === 1 ? 'Yes' : 'No'
  }
}

/** A round step that gives an axis four to eight lines up to the highest value. */
export function step(highest: number): number {
  const rough = highest / 5
  const power = 10 ** Math.floor(Math.log10(rough))
  return power * ([1, 2, 5, 10].find((times) => times * power >= rough) ?? 10)
}
