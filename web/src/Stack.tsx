import { type PointerEvent, useRef, useState } from 'react'
import type { Deal, Report } from './engine'
import { round, turns } from './engine'
import { amount, multiple, percent, step } from './format'

interface Props {
  deal: Deal
  report: Report
  onTerms: (price: number, debt: number) => void
  onExit: (year: number) => void
}

interface Drag {
  handle: 'price' | 'debt'
  y: number
  price: number
  debt: number
  /** The scale stands still while a hand is on it. */
  top: number
}

/** From the first loan, which is repaid first, to the last one. */
export const shade = (index: number, count: number) =>
  `color-mix(in oklch, var(--junior) ${count < 2 ? 0 : Math.round((index / (count - 1)) * 100)}%, var(--senior))`

/** What the company is worth each year, split between its lenders and its owner. */
export function Stack({ deal, report, onTerms, onExit }: Props) {
  const [drag, setDrag] = useState<Drag | null>(null)
  const plot = useRef<HTMLDivElement>(null)

  const debts = report.debt.filter((debt) => debt.balance.some((balance) => balance > 0.05))
  const columns = report.years.map((year, i) => {
    const equity = i === 0 ? report.equity : (report.equity_by_year[i] ?? 0)
    const owed = debts.reduce((sum, debt) => sum + debt.balance[i]!, 0)
    return { year, equity, owed, irr: report.irr_by_year[i] }
  })
  const highest = Math.max(...columns.map((column) => column.equity + column.owed))
  const top = drag?.top ?? highest * 1.06
  const line = step(top)
  const lines = Array.from({ length: Math.floor(top / line) + 1 }, (_, i) => i * line)
  const height = (value: number) => `${(value / top) * 100}%`

  const grab = (handle: Drag['handle']) => (event: PointerEvent<HTMLDivElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId)
    setDrag({ handle, y: event.clientY, price: deal.terms.entry_multiple, debt: turns(deal), top })
  }
  const move = (event: PointerEvent) => {
    if (!drag || !plot.current) return
    const up = ((drag.y - event.clientY) / plot.current.clientHeight) * drag.top
    const { deal_costs, financing_costs } = deal.terms
    const by = (share: number) => up / deal.company.ebitda / share
    const price = drag.handle === 'price' ? drag.price + by(1 + deal_costs) : drag.price
    const debt = drag.handle === 'debt' ? drag.debt - by(1 - financing_costs) : drag.debt
    onTerms(round(Math.max(price, 0.5), 1), round(Math.max(debt, 0), 1))
  }
  const handle = (kind: Drag['handle'], at: number, text: string) => (
    <div
      className="handle"
      aria-hidden="true"
      style={{ bottom: height(at) }}
      onPointerDown={grab(kind)}
      onPointerMove={move}
      onPointerUp={() => setDrag(null)}
      onPointerCancel={() => setDrag(null)}
    >
      <span>{text}</span>
    </div>
  )

  return (
    <figure className={drag ? 'stack dragging' : 'stack'}>
      <figcaption>
        <b>Who owns the value of the company</b>, in {deal.currency}. Drag the lines on the first column to change the
        price or the debt. Pick a year to sell.
      </figcaption>
      <ul className="legend">
        <li>
          <i style={{ background: 'var(--equity)' }} />
          Equity of the buyer
        </li>
        {debts.map((debt, i) => (
          <li key={i}>
            <i style={{ background: shade(i, debts.length) }} />
            {debt.name}
          </li>
        ))}
      </ul>
      <div className="plot" ref={plot} aria-hidden="true">
        {lines.map((value) => (
          <div key={value} className="rule" style={{ bottom: height(value) }}>
            <span>{amount(value)}</span>
          </div>
        ))}
        <div className="columns">
          {columns.map(({ year, equity, owed }, i) => {
            let from = equity
            const label = (value: number) => value / top > 0.07 && (i === 0 || i === deal.terms.exit_year)
            return (
              <div key={year} className={i > deal.terms.exit_year ? 'column later' : 'column'}>
                <div className="part" style={{ height: height(equity), background: 'var(--equity)' }}>
                  {label(equity) && <b>{amount(equity)}</b>}
                </div>
                {debts
                  .map((debt, index) => ({ ...debt, index }))
                  .reverse()
                  .map(({ balance, index }) => {
                    const bottom = from
                    from += balance[i]!
                    if (balance[i]! < 0.05) return null
                    const background = shade(index, debts.length)
                    return (
                      <div key={index} className="part" style={{ bottom: height(bottom), height: height(balance[i]!), background }} />
                    )
                  })}
                <div className="tip">
                  <b>{amount(equity)}</b> equity
                  {debts.map((debt, index) => (
                    <span key={index}>
                      <b>{amount(debt.balance[i]!)}</b> {debt.name}
                    </span>
                  ))}
                  <span>
                    <b>{multiple(report.leverage[i] ?? 0)}</b> net debt / EBITDA
                  </span>
                </div>
                {i === 0 && handle('debt', equity, `Debt ${multiple(turns(deal))}`)}
                {i === 0 && handle('price', equity + owed, `Price ${multiple(deal.terms.entry_multiple)}`)}
              </div>
            )
          })}
        </div>
      </div>
      <fieldset className="years">
        <legend className="hidden">Sell at the end of</legend>
        {columns.map(({ year, irr }, i) =>
          i === 0 ? (
            <div key={year}>
              <span className="year">{year}</span>
              <small>Closing</small>
            </div>
          ) : (
            <label key={year}>
              <input type="radio" name="exit" checked={i === deal.terms.exit_year} onChange={() => onExit(i)} />
              <span className="year">{year}</span>
              <small>
                {percent(irr ?? 0)}
                <span className="hidden"> a year if sold then</span>
              </small>
            </label>
          ),
        )}
      </fieldset>
    </figure>
  )
}
