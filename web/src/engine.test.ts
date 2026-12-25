import { readFileSync } from 'node:fs'
import { beforeAll, expect, test } from 'vitest'
import { example, report, start, turns, withTerms, workbook } from './engine'
import { amount, cell, signed, step } from './format'

beforeAll(async () => {
  await start({ module_or_path: readFileSync(new URL('./engine/dealmodel_bg.wasm', import.meta.url)) })
})

test('the return moves when the price or the debt changes', () => {
  const deal = example()
  const now = report(deal).irr
  expect(now).toBeCloseTo(0.1648, 4)
  expect(report(withTerms(deal, 8, turns(deal))).irr).toBeGreaterThan(now)
  const more = withTerms(deal, deal.terms.entry_multiple, 5.5)
  expect(turns(more)).toBe(5.5)
  expect(report(more).irr).toBeGreaterThan(now)
})

test('an impossible deal is explained', () => {
  const deal = withTerms(example(), 5, 12)
  expect(() => report(deal)).toThrow('there is no equity')
})

test('the workbook is a zip file', () => {
  expect(new TextDecoder().decode(workbook(example()).slice(0, 2))).toBe('PK')
})

test('numbers read well', () => {
  expect(amount(-1234.5)).toBe('−1,235')
  expect(signed(12)).toBe('+12')
  expect(signed(-0.2)).toBe('0')
  expect(cell(null, 'amount')).toBe('')
  expect(cell(0.165, 'percent')).toBe('16.5%')
  expect(cell(9.5, 'multiple')).toBe('9.50x')
  expect(step(5700)).toBe(2000)
  expect(step(480)).toBe(100)
})
