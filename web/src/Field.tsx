import { type CSSProperties, useState } from 'react'
import { round } from './engine'

interface Props {
  label: string
  value: number
  onChange: (value: number) => void
  /** Shown after the number. Percentages are typed as 6 and kept as 0.06. */
  unit?: '%' | 'x' | 'years'
  step?: number
  /** Only for screen readers, because the text around the field already says it. */
  hideLabel?: boolean
  note?: string
}

export function NumberInput({ label, value, onChange, unit, step = 1 }: Omit<Props, 'hideLabel' | 'note'>) {
  const scale = unit === '%' ? 100 : 1
  const shown = String(round(value * scale, 4))
  // What is being typed, such as "1." or nothing at all, until the field is left.
  const [typed, setTyped] = useState<string | null>(null)
  const text = typed ?? shown
  return (
    <span className="number">
      <input
        type="number"
        aria-label={unit === 'x' ? `${label}, multiple of EBITDA` : unit ? `${label}, ${unit}` : label}
        step={step}
        value={text}
        style={{ '--length': `${text.length + 0.5}ch` } as CSSProperties}
        onChange={(event) => {
          setTyped(event.target.value)
          if (event.target.value !== '' && event.target.validity.badInput === false) {
            const number = Number(event.target.value) / scale
            onChange(unit === 'years' ? Math.round(number) : round(number, 8))
          }
        }}
        onBlur={() => setTyped(null)}
      />
      {unit && <span aria-hidden="true">{unit === 'years' ? ' years' : unit}</span>}
    </span>
  )
}

export function Field({ hideLabel, note, ...props }: Props) {
  return (
    <div className="field">
      {!hideLabel && (
        <span className="name">
          {props.label}
          {note && <small>{note}</small>}
        </span>
      )}
      <NumberInput {...props} />
    </div>
  )
}
