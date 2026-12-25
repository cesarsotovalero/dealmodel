import { useState } from 'react'
import type { Report } from './engine'
import { cell } from './format'

/** The same sheets as in the workbook. */
export function Sheets({ report }: { report: Report }) {
  const sheets = report.sheets.filter((sheet) => !['Summary', 'Inputs'].includes(sheet.name))
  const [open, setOpen] = useState('Statements')
  const sheet = sheets.find((sheet) => sheet.name === open)!
  const byYear = sheet.rows.some((row) => 'values' in row && row.values.length > 1)
  return (
    <>
      <div className="tabs" role="group" aria-label="Sheet">
        {sheets.map(({ name }) => (
          <button key={name} type="button" aria-pressed={name === open} onClick={() => setOpen(name)}>
            {name}
          </button>
        ))}
      </div>
      <div className="scroll sheet" tabIndex={0} role="region" aria-label={open}>
        <table className={byYear ? undefined : 'short'}>
          <thead>
            <tr>
              <th scope="col">
                <span className="hidden">Line</span>
              </th>
              {byYear ? report.years.map((year) => <th key={year} scope="col">{year}</th>) : <th />}
            </tr>
          </thead>
          <tbody>
            {sheet.rows.map((row, i) =>
              'heading' in row ? (
                <tr key={i} className="heading">
                  <th scope="rowgroup" colSpan={byYear ? report.years.length + 1 : 2}>
                    {row.heading}
                  </th>
                </tr>
              ) : (
                <tr key={i} className={row.strong ? 'strong' : undefined}>
                  <th scope="row">
                    {row.name}
                    {row.note && <small>{row.note}</small>}
                  </th>
                  {row.values.map((value, year) => (
                    <td key={year}>{cell(value, row.format)}</td>
                  ))}
                </tr>
              ),
            )}
          </tbody>
        </table>
      </div>
    </>
  )
}
