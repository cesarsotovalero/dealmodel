import init, * as wasm from './engine/dealmodel'

export type Kind = 'loan' | 'bond' | 'pik'

export interface Tranche {
  name: string
  kind: Kind
  turns: number
  rate: number
  repay: number
}

export interface Deal {
  name: string
  currency: string
  closing_year: number
  company: Record<
    'revenue' | 'ebitda' | 'cash' | 'receivables' | 'inventories' | 'fixed_assets' | 'payables' | 'debt',
    number
  >
  plan: { growth: number[]; ebitda_margin: number[]; depreciation: number; capex: number }
  terms: Record<
    | 'entry_multiple'
    | 'exit_multiple'
    | 'exit_year'
    | 'deal_costs'
    | 'financing_costs'
    | 'financing_costs_years'
    | 'minimum_cash'
    | 'sweep',
    number
  >
  tax: { rate: number; interest_cap: number }
  revolver: { limit: number; rate: number }
  debt: Tranche[]
}

type Values = (number | null)[]

export interface Line {
  name: string
  format: 'amount' | 'percent' | 'multiple' | 'year' | 'check'
  strong: boolean
  note: string
  values: Values
}

export interface Report {
  years: number[]
  irr: number
  multiple: number
  price: number
  equity: number
  exit_equity: number
  equity_by_year: Values
  sources: { name: string; amount: number }[]
  uses: { name: string; amount: number }[]
  bridge: { name: string; amount: number }[]
  debt: { name: string; balance: number[] }[]
  leverage: Values
  cover: Values
  irr_by_year: Values
  short_of_cash: number | null
  grid: { prices: number[]; turns: number[]; irr: Values[] }
  sheets: { name: string; rows: (Line | { heading: string })[] }[]
}

export const start = init
export const example = (): Deal => JSON.parse(wasm.example())
/** Throws an error with a message for the reader when the deal is not possible. */
export const report = (deal: Deal): Report => JSON.parse(wasm.report(JSON.stringify(deal)))
export const workbook = (deal: Deal) => wasm.workbook(JSON.stringify(deal))
/** The deal with another price and amount of debt, as multiples of EBITDA. */
export const withTerms = (deal: Deal, price: number, debt: number): Deal =>
  JSON.parse(wasm.with_terms(JSON.stringify(deal), price, debt))

/** The debt that is raised, as a multiple of EBITDA. */
export const turns = (deal: Deal) => round(deal.debt.reduce((sum, tranche) => sum + tranche.turns, 0), 4)

/** Drops the noise of binary fractions, such as 0.30000000000000004. */
export const round = (value: number, digits: number) => Number(value.toFixed(digits))
