import type { Deal, Kind, Tranche } from './engine'
import { Field, NumberInput } from './Field'

interface Props {
  deal: Deal
  onChange: (deal: Deal) => void
}

const COMPANY: [keyof Deal['company'], string, string?][] = [
  ['revenue', 'Revenue', 'Last twelve months'],
  ['ebitda', 'EBITDA', 'Last twelve months'],
  ['cash', 'Cash'],
  ['receivables', 'Receivables'],
  ['inventories', 'Inventories'],
  ['fixed_assets', 'Fixed assets'],
  ['payables', 'Payables'],
  ['debt', 'Existing debt', 'Repaid at the closing'],
]

const KINDS: Record<Kind, string> = {
  loan: 'Loan, repaid over time',
  bond: 'Bond, repaid at the exit',
  pik: 'PIK, interest is added',
}

const without = <T,>(list: T[], index: number) => list.filter((_, i) => i !== index)
const replaced = <T,>(list: T[], index: number, value: T) => list.map((old, i) => (i === index ? value : old))

export function Assumptions({ deal, onChange }: Props) {
  const { company, plan, terms, tax, revolver, debt } = deal
  const setTerms = (change: Partial<Deal['terms']>) => onChange({ ...deal, terms: { ...terms, ...change } })
  const setPlan = (change: Partial<Deal['plan']>) => onChange({ ...deal, plan: { ...plan, ...change } })
  const setTranche = (index: number, change: Partial<Tranche>) =>
    onChange({ ...deal, debt: replaced(debt, index, { ...debt[index]!, ...change }) })
  const years = plan.growth.length

  return (
    <div className="assumptions">
      <section>
        <h3>Company</h3>
        <label className="field">
          <span className="name">Name</span>
          <input value={deal.name} onChange={(event) => onChange({ ...deal, name: event.target.value })} />
        </label>
        <label className="field">
          <span className="name">Currency and unit</span>
          <input value={deal.currency} onChange={(event) => onChange({ ...deal, currency: event.target.value })} />
        </label>
        <Field
          label="Closing at the end of"
          value={deal.closing_year}
          onChange={(year) => onChange({ ...deal, closing_year: Math.round(year) })}
        />
        {COMPANY.map(([key, label, note]) => (
          <Field
            key={key}
            label={label}
            note={note}
            value={company[key]}
            onChange={(value) => onChange({ ...deal, company: { ...company, [key]: value } })}
          />
        ))}
      </section>

      <section>
        <h3>Terms, tax and revolver</h3>
        <Field label="Deal costs" note="Of the price" unit="%" step={0.1} value={terms.deal_costs} onChange={(deal_costs) => setTerms({ deal_costs })} />
        <Field label="Financing costs" note="Of the debt" unit="%" step={0.1} value={terms.financing_costs} onChange={(financing_costs) => setTerms({ financing_costs })} />
        <Field label="Financing costs spread over" unit="years" value={terms.financing_costs_years} onChange={(financing_costs_years) => setTerms({ financing_costs_years })} />
        <Field label="Minimum cash" step={10} value={terms.minimum_cash} onChange={(minimum_cash) => setTerms({ minimum_cash })} />
        <Field label="Cash sweep" note="Of the cash left over, repays loans early" unit="%" step={5} value={terms.sweep} onChange={(sweep) => setTerms({ sweep })} />
        <Field label="Tax rate" unit="%" step={0.1} value={tax.rate} onChange={(rate) => onChange({ ...deal, tax: { ...tax, rate } })} />
        <Field label="Deductible interest" note="Of EBITDA, at most" unit="%" step={5} value={tax.interest_cap} onChange={(interest_cap) => onChange({ ...deal, tax: { ...tax, interest_cap } })} />
        <Field label="Revolver, limit" note="Unused at the closing" step={10} value={revolver.limit} onChange={(limit) => onChange({ ...deal, revolver: { ...revolver, limit } })} />
        <Field label="Revolver, interest" unit="%" step={0.25} value={revolver.rate} onChange={(rate) => onChange({ ...deal, revolver: { ...revolver, rate } })} />
      </section>

      <section className="wide">
        <h3>Plan</h3>
        <div className="scroll">
          <table className="entry">
            <thead>
              <tr>
                <th />
                {plan.growth.map((_, i) => (
                  <th key={i} scope="col">
                    {deal.closing_year + i + 1}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {(['growth', 'ebitda_margin'] as const).map((key) => (
                <tr key={key}>
                  <th scope="row">{key === 'growth' ? 'Revenue growth' : 'EBITDA margin'}</th>
                  {plan[key].map((value, i) => (
                    <td key={i}>
                      <NumberInput
                        label={`${key === 'growth' ? 'Revenue growth' : 'EBITDA margin'} ${deal.closing_year + i + 1}`}
                        unit="%"
                        step={0.5}
                        value={value}
                        onChange={(changed) => setPlan({ [key]: replaced(plan[key], i, changed) })}
                      />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="actions">
          <button
            type="button"
            disabled={years >= 10}
            onClick={() =>
              setPlan({ growth: [...plan.growth, plan.growth.at(-1)!], ebitda_margin: [...plan.ebitda_margin, plan.ebitda_margin.at(-1)!] })
            }
          >
            Add a year
          </button>
          <button
            type="button"
            disabled={years <= 1}
            onClick={() =>
              onChange({
                ...deal,
                plan: { ...plan, growth: plan.growth.slice(0, -1), ebitda_margin: plan.ebitda_margin.slice(0, -1) },
                terms: { ...terms, exit_year: Math.min(terms.exit_year, years - 1) },
              })
            }
          >
            Remove the last year
          </button>
        </p>
        <Field label="Depreciation and amortisation" note="Of revenue" unit="%" step={0.1} value={plan.depreciation} onChange={(depreciation) => setPlan({ depreciation })} />
        <Field label="Capital expenditure" note="Of revenue" unit="%" step={0.1} value={plan.capex} onChange={(capex) => setPlan({ capex })} />
      </section>

      <section className="wide">
        <h3>Debt</h3>
        <p className="quiet">Loans take the cash sweep from the top down.</p>
        <div className="scroll">
          <table className="entry debt">
            <thead>
              <tr>
                <th scope="col">Name</th>
                <th scope="col">Kind</th>
                <th scope="col">Size</th>
                <th scope="col">Interest</th>
                <th scope="col">Yearly repayment</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {debt.map((tranche, i) => (
                <tr key={i}>
                  <td>
                    <input aria-label="Name" value={tranche.name} onChange={(event) => setTranche(i, { name: event.target.value })} />
                  </td>
                  <td>
                    <select
                      aria-label={`${tranche.name}, kind`}
                      value={tranche.kind}
                      onChange={(event) => {
                        const kind = event.target.value as Kind
                        setTranche(i, { kind, repay: kind === 'loan' ? tranche.repay : 0 })
                      }}
                    >
                      {Object.entries(KINDS).map(([kind, text]) => (
                        <option key={kind} value={kind}>
                          {text}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <NumberInput label={`${tranche.name}, size`} unit="x" step={0.25} value={tranche.turns} onChange={(turns) => setTranche(i, { turns })} />
                  </td>
                  <td>
                    <NumberInput label={`${tranche.name}, interest`} unit="%" step={0.25} value={tranche.rate} onChange={(rate) => setTranche(i, { rate })} />
                  </td>
                  <td>
                    {tranche.kind === 'loan' && (
                      <NumberInput label={`${tranche.name}, yearly repayment`} unit="%" value={tranche.repay} onChange={(repay) => setTranche(i, { repay })} />
                    )}
                  </td>
                  <td>
                    <button type="button" onClick={() => onChange({ ...deal, debt: without(debt, i) })}>
                      Remove<span className="hidden"> {tranche.name}</span>
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="actions">
          <button
            type="button"
            disabled={debt.length >= 8}
            onClick={() =>
              onChange({ ...deal, debt: [...debt, { name: `Loan ${debt.length + 1}`, kind: 'loan', turns: 0.5, rate: 0.07, repay: 0 }] })
            }
          >
            Add debt
          </button>
        </p>
      </section>
    </div>
  )
}
