import type { Report } from './engine'
import { amount, signed } from './format'

/** From the equity paid in to the equity at the exit, one part of the gain at a time. */
export function Bridge({ report }: { report: Report }) {
  let level = report.equity
  const steps = report.bridge.map(({ name, amount: change }) => {
    const from = level
    level += change
    return { name, change, low: Math.min(from, level), high: Math.max(from, level) }
  })
  const highest = Math.max(report.equity, report.exit_equity, ...steps.map((step) => step.high))
  const lowest = Math.min(0, ...steps.map((step) => step.low))
  const span = highest - lowest
  const row = (name: string, value: string, low: number, high: number, whole = false) => (
    <tr key={name} className={whole ? 'whole' : undefined}>
      <th scope="row">{name}</th>
      <td className="bar" aria-hidden="true">
        <i style={{ left: `${((low - lowest) / span) * 100}%`, width: `${((high - low) / span) * 100}%` }} />
      </td>
      <td>{value}</td>
    </tr>
  )
  return (
    <table className="bridge">
      <tbody>
        {row('Equity paid in', amount(report.equity), 0, report.equity, true)}
        {steps
          .filter((step) => Math.abs(step.change) >= 0.5 || step.name !== 'Loss of the lenders')
          .map((step) => row(step.name, signed(step.change), step.low, step.high))}
        {row('Equity at the exit', amount(report.exit_equity), 0, report.exit_equity, true)}
      </tbody>
    </table>
  )
}
