import '@fontsource-variable/familjen-grotesk'
import './style.css'
import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { Assumptions } from './Assumptions'
import { Bridge } from './Bridge'
import { type Deal, type Report, example, report as calculate, start, turns, withTerms, workbook } from './engine'
import { NumberInput } from './Field'
import { multiple, percent } from './format'
import { Grid } from './Grid'
import { Sheets } from './Sheets'
import { Stack } from './Stack'

const REPOSITORY = 'https://github.com/cesarsotovalero/dealmodel'

interface State {
  deal: Deal
  /** The last deal that was possible. It stays on the page while an impossible one is corrected. */
  report: Report
  error: string | null
}

const message = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** A changed deal is part of the address, so that it survives a reload and can be shared as a link. */
function initial(): State {
  const fresh = example()
  if (location.hash.length > 1) {
    try {
      const deal: Deal = JSON.parse(decodeURIComponent(location.hash.slice(1)))
      return { deal, report: calculate(deal), error: null }
    } catch (error) {
      return { deal: fresh, report: calculate(fresh), error: `The deal in this link can't be read: ${message(error)}` }
    }
  }
  return { deal: fresh, report: calculate(fresh), error: null }
}

function download(deal: Deal) {
  const type = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
  const url = URL.createObjectURL(new Blob([workbook(deal) as Uint8Array<ArrayBuffer>], { type }))
  const link = Object.assign(document.createElement('a'), { href: url, download: `${deal.name || 'deal'}.xlsx` })
  link.click()
  URL.revokeObjectURL(url)
}

function App() {
  const [{ deal, report, error }, setState] = useState(initial)
  const change = (deal: Deal) =>
    setState((now) => {
      try {
        return { deal, report: calculate(deal), error: null }
      } catch (error) {
        return { deal, report: now.report, error: message(error) }
      }
    })
  const setTerms = (price: number, debt: number) => change(withTerms(deal, price, debt))
  const setExit = (exit_year: number) => change({ ...deal, terms: { ...deal.terms, exit_year } })

  useEffect(() => {
    if (error) return
    const changed = JSON.stringify(deal) !== JSON.stringify(example())
    // Browsers limit how often the address may change.
    const wait = setTimeout(() => {
      history.replaceState(null, '', changed ? `#${encodeURIComponent(JSON.stringify(deal))}` : location.pathname)
    }, 400)
    return () => clearTimeout(wait)
  }, [deal, error])

  const { terms } = deal
  return (
    <>
      <header className="top">
        <span className="brand">
          <img src="./mark.svg" alt="" width="30" height="30" />
          dealmodel
        </span>
        <button type="button" className="main" disabled={error !== null} onClick={() => download(deal)}>
          Download Excel
        </button>
        <a href={REPOSITORY}>Code</a>
      </header>
      <main>
        <h1>
          Buy {deal.name || 'the company'} at{' '}
          <NumberInput label="Price" unit="x" step={0.5} value={terms.entry_multiple} onChange={(price) => setTerms(price, turns(deal))} />{' '}
          EBITDA with{' '}
          <NumberInput label="Debt" unit="x" step={0.5} value={turns(deal)} onChange={(debt) => setTerms(terms.entry_multiple, debt)} />{' '}
          in debt. Sell after{' '}
          <NumberInput label="Sell after" unit="years" value={terms.exit_year} onChange={setExit} /> at{' '}
          <NumberInput
            label="Exit multiple"
            unit="x"
            step={0.5}
            value={terms.exit_multiple}
            onChange={(exit_multiple) => change({ ...deal, terms: { ...terms, exit_multiple } })}
          />
          .
        </h1>
        {error ? (
          <p className="answer error" role="alert">
            {error[0]?.toUpperCase() + error.slice(1)}.
          </p>
        ) : (
          <p className="answer" aria-live="polite">
            <b>{percent(report.irr)} a year</b>, or {multiple(report.multiple)} the money.
            {report.short_of_cash && (
              <span className="warning">
                The company runs out of cash in {report.short_of_cash}, and the revolver does not cover it.
              </span>
            )}
          </p>
        )}

        <div className={error ? 'results stale' : 'results'}>
          <Stack deal={deal} report={report} onTerms={setTerms} onExit={setExit} />
          <div className="pair">
            <section>
              <h2>Another price, another amount of debt</h2>
              <p className="quiet">
                Yearly return. Pick a cell to change the deal. A dash is a deal that is all debt or runs out of cash.
              </p>
              <Grid grid={report.grid} price={terms.entry_multiple} debt={turns(deal)} onTerms={setTerms} />
            </section>
            <section>
              <h2>Where the gain comes from</h2>
              <p className="quiet">In {deal.currency}.</p>
              <Bridge report={report} />
            </section>
          </div>
        </div>

        <section>
          <div className="title">
            <h2>Assumptions</h2>
            <button type="button" onClick={() => change(example())}>
              Back to the example
            </button>
          </div>
          <Assumptions deal={deal} onChange={change} />
        </section>

        <section className={error ? 'stale' : undefined}>
          <h2>The whole model</h2>
          <p className="quiet">
            In {deal.currency}. The Excel file has the same sheets, and every number in it is a working formula.
          </p>
          <Sheets report={report} />
        </section>
      </main>
      <footer>
        The first deal is made up. Everything is calculated in your browser, and nothing you type leaves it. For research
        and education, and not investment advice.
      </footer>
    </>
  )
}

await start()
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
