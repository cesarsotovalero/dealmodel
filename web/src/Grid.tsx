import type { CSSProperties } from 'react'
import type { Report } from './engine'
import { multiple, percent } from './format'

interface Props {
  grid: Report['grid']
  price: number
  debt: number
  onTerms: (price: number, debt: number) => void
}

/** How much green a cell has. Zero and less has none, and 30% or more the most that dark text can stand on. */
const strength = (irr: number) => Math.min(Math.max(irr / 0.3, 0), 1) * 60

export function Grid({ grid, price, debt, onTerms }: Props) {
  return (
    <div className="scroll">
      <table className="grid">
        <thead>
          <tr>
            <td />
            <th scope="colgroup" colSpan={grid.prices.length}>
              Price / EBITDA
            </th>
          </tr>
          <tr>
            <th scope="col">Debt / EBITDA</th>
            {grid.prices.map((at) => (
              <th key={at} scope="col">
                {multiple(at)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {grid.turns.map((at, i) => (
            <tr key={at}>
              <th scope="row">{multiple(at)}</th>
              {grid.irr[i]!.map((irr, j) => {
                const here = at === debt && grid.prices[j] === price
                if (irr === null) return <td key={j}>–</td>
                return (
                  <td key={j}>
                    <button
                      type="button"
                      aria-pressed={here}
                      style={{ '--strength': `${strength(irr)}%` } as CSSProperties}
                      onClick={() => onTerms(grid.prices[j]!, at)}
                    >
                      {percent(irr)}
                    </button>
                  </td>
                )
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
