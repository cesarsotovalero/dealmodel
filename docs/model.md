# The model

What each part of the model assumes. Costs and money that goes out are negative, so every subtotal is a sum.

## The closing

The buyer pays the enterprise value, which is the price as a multiple of EBITDA of the last twelve months. The sellers get
that amount less the existing debt, plus the cash in the company.

| Uses | Sources |
| --- | --- |
| Paid to the sellers | Each tranche of debt, as a multiple of EBITDA |
| Existing debt repaid | Cash of the company |
| Deal costs, a share of the enterprise value | Equity of the buyer, which pays for the rest |
| Financing costs, a share of the debt raised | |
| Cash left in the company, the minimum cash | |

- **Goodwill** is what the sellers get less the net assets of the company. Existing goodwill can stay in fixed assets,
  because the sum is the same. There is no further allocation of the price, and goodwill is neither written down nor
  deducted from tax.
- **Deal costs** reduce equity on the first day.
- **Financing costs** are an asset that becomes a cost in equal parts over the years you choose.

## The plan

- Revenue grows by the rate of each year. EBITDA is a share of revenue.
- Depreciation and capital expenditure are shares of revenue. Nothing stops depreciation when fixed assets reach zero.
- Receivables, inventories and payables keep their share of revenue, so growth ties up cash.

## Tax

Tax is the rate times operating profit less deductible interest, and never below zero. Interest here is everything that
the debt costs: paid interest, interest added to the debt, and the spread financing costs.

Interest is deductible up to a share of EBITDA. The example uses the Swedish main rule of
[30% of taxable EBITDA](https://www.forvismazars.com/se/sv/insikter/nyheter-artiklar/artiklar-fraan-forvis-mazars-nyhetsbrev/bolagsdeklarationen-foer-2025-vad-gaeller-foer-n9)
and the corporate tax rate of 20.6%. Set the share to 100% to leave the limit out. The model uses EBITDA as
reported in place of taxable EBITDA. It does not carry losses or unused interest forward, which can make the tax too high.

## Debt

Each year, in this order:

```mermaid
flowchart TB
    start["Cash above the minimum<br/>+ EBITDA<br/>− working capital, investments"] --> scheduled["Scheduled repayments"]
    scheduled --> interest["Interest and tax"]
    interest --> enough{"Is there<br/>cash left?"}
    enough -- no --> draw["Draw on the revolver,<br/>up to its limit"]
    enough -- yes --> revolver["Repay the revolver"]
    revolver --> sweep["Sweep: repay loans early,<br/>the first in the list first"]
    sweep --> keep["Keep the rest as cash"]
```

| Kind | Interest | Repayment |
| --- | --- | --- |
| `loan` | Paid each year on the average debt | By schedule, as a share of the original loan, and by the sweep |
| `bond` | Paid each year on the average debt | At the exit |
| `pik` | Added to the debt once a year, on the opening debt | At the exit |

The revolver is unused at the closing. If it reaches its limit and cash is still missing, cash falls below the minimum. The
model says in which year, and leaves the deal out of the table of returns.

### Interest on the average debt

Interest is paid on the average of the opening and the closing debt. The closing debt depends on what is left after
interest, so each of the two needs the other. The model starts with the interest if nothing is repaid, calculates the
repayments, calculates the interest again, and does that eight times.

One krona more interest lowers the repayments by at most one krona, which raises the average debt by half a krona. At the
highest rate allowed, 25%, that is 0.125 krona of interest. So every step leaves at most 12.5% of the error, and eight
steps leave less than a ten-millionth.

## Return

- **Exit**: EBITDA of the exit year times the exit multiple, less net debt. It can't go below zero.
- **Money back / money in**: equity at the exit divided by equity paid in, often called MOIC.
- **Yearly return**: that multiple to the power of one over the years held, less one. Money moves only on the first and
  the last day, so this is the internal rate of return (IRR).

### Where the gain comes from

| Part | Formula |
| --- | --- |
| Growth of EBITDA | Change in EBITDA × entry multiple |
| Change of the multiple | Change in the multiple × EBITDA at the exit |
| Less net debt | Net debt after the closing less net debt at the exit |
| Costs of the deal | Deal costs and financing costs, negative |
| Loss of the lenders | Debt that the exit does not cover, almost always zero |

When both EBITDA and the multiple change, a part of the gain comes from the two together. It counts as a change of the
multiple here. Other models split it in another way.

## Checks

| Check | One way | The other way |
| --- | --- | --- |
| Balance | Total assets | Equity and liabilities |
| Cash | From the cash flow statement | From the order of payments to the lenders |
| Interest | The last of the eight steps | Rate × average of opening and closing debt |
| Gain | Sum of its five parts | Equity at the exit less equity paid in |

They allow a difference of a millionth of the price plus the revenue of the year.

## Found with a pencil

A company with EBITDA of 100 and no growth, costs or tax is bought for 1,000 with a loan of 500 at 10%, and sold after a
year for 1,000. All cash left over, *x*, repays the loan:

> x = 100 − 10% × (500 − x / 2) = 50 + 0.05 x, so x = 50 / 0.95 = 52.63

The debt falls to 447.37, the equity grows from 500 to 552.63, and the return is 10.53%.

With 25% tax, x = 75% × (50 + 0.05 x), which is 38.96. If only 30 of the interest is deductible, tax is 17.50 and
x = 32.50 / 0.95 = 34.21. The model reaches these numbers in `tests/model.rs`.

## What it leaves out

- Interest on cash, fees on the unused revolver, and floating rates.
- Losses and unused interest carried forward, and deferred tax.
- Dividends or new money between the closing and the exit.
- Shares for the management, and the costs of the exit.
- Quarters. Every flow happens within a year, and the closing is on its last day.
