<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="dealmodel" height="72">
  </picture>
</p>

<h3 align="center">Change the price or the debt of a buyout, and see the return move.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/dealmodel/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/dealmodel/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-1d7a55" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="https://www.cesarsotovalero.net/dealmodel/"><b>Try it in the browser</b></a> &nbsp;|&nbsp;
  <a href="#quick-start">Quick start</a> &nbsp;|&nbsp;
  <a href="docs/model.md">The model</a> &nbsp;|&nbsp;
  <a href="docs/architecture.md">Architecture</a>
</p>

Most buyouts are priced in a spreadsheet, and a spreadsheet has no tests. dealmodel is a leveraged buyout (LBO) model
written as code: an engine in Rust with tests, a page that runs it in your browser, and an export to Excel in which every
calculated cell is a working formula.

![The return, and the value of the company split between the buyer and the lenders for each year](docs/images/page.png)

- **It always adds up.** Three statements for each year, and a balance sheet that balances for any deal. If a check
  fails, you get no result.
- **It goes back to Excel.** Change a blue number in the workbook, and the rest follows. No macros and no circular
  references.
- **It knows debt.** Loans with a cash sweep, bonds, PIK notes, a revolver, interest on the average debt, and the limit
  on deductible interest.
- **It is private.** The page has no server. What you type stays in your browser.

## Why trust it

| Question | How it is tested, on every change |
| --- | --- |
| Does it add up? | 3,000 generated deals, also with shrinking companies and too much debt |
| Is the model right? | A second implementation that shares no formula with the first reaches the same cash, debt and return for each of those deals. Small cases are solved [with a pencil](docs/model.md#found-with-a-pencil) |
| Is the workbook right? | LibreOffice calculates 40 workbooks from scratch, and all of about 25,000 numbers match the engine |

## Quick start

You need [Rust](https://rustup.rs) 1.100.

```sh
cargo install --git https://github.com/cesarsotovalero/dealmodel
dealmodel example > deal.toml     # a made-up company, to change
dealmodel run deal.toml           # the return, where it comes from, and a table by price and debt
dealmodel excel deal.toml         # writes deal.xlsx
```

`dealmodel run deal.toml --json` prints every line of the model for other programs.

A deal is a text file, so two versions of it can be compared like code:

```diff
 [terms]
-entry_multiple = 9.5         # enterprise value / EBITDA
+entry_multiple = 10.0        # enterprise value / EBITDA
 exit_multiple = 9.5
```

To run the page on your computer, see [Contributing](CONTRIBUTING.md#commands).

## From a formula to Excel

A line of the model is one formula in Rust. The engine calculates it, and the export writes the same formula to the
workbook, so the two can't differ.

| In the model | In Excel |
| --- | --- |
| `revenue.at(before) * (growth.at(y) + 1.0)` | `=B6*(Inputs!C38+1)` |
| `irr.pick(exit_year)` | `=INDEX(Returns!$B$12:$I$12,1,Inputs!$B$18+1)` |

Units are types. Adding an amount to a percentage does not compile.

```mermaid
flowchart LR
    deal["Deal<br/>price, debt, plan"] --> formulas["One set of formulas"]
    formulas --> engine["Rust engine"]
    formulas --> excel["Excel workbook"]
    engine --> page["Page in the browser"]
    engine --> cli["Command line"]
    excel -. "calculated again<br/>by LibreOffice" .-> same{"Same<br/>numbers?"}
    engine -.-> same
    second["Second implementation"] -.-> same
```

## How a buyout makes money

The buyer pays with a little equity and a lot of debt. Each year, the cash of the company pays interest and repays debt. At
the exit the lenders come first, and the rest belongs to the buyer.

```mermaid
flowchart LR
    equity["Equity of the buyer"] --> company["Company"]
    lenders["Lenders"] --> company
    company -- "interest, repayments" --> lenders
    company --> exit["Sale at the exit"]
    exit -- "first: remaining debt" --> lenders
    exit -- "then: the rest" --> buyer["Buyer"]
```

In the example, the buyer pays 9.5 times EBITDA with 4.5 times in debt, and sells after five years at the same multiple.
The money grows by 16.5% a year, to 2.1 times what was paid in. Growth of the company gives 1,473 million kronor of the
gain and less debt gives 933 million, before 109 million of costs.

## Limits

- One plan at a time, in years and not in quarters.
- No interest on cash, no fee on the unused revolver, and fixed rates. [The full list](docs/model.md#what-it-leaves-out).
- Up to ten years and eight tranches of debt. To add a tranche or a year, export the workbook again.
- The workbook is tested with LibreOffice and uses only basic functions. It has not been opened in every version of Excel.

Next: a check of existing Excel models for typed-in numbers and broken formulas, a merger model, and public takeovers
calculated again from their announced terms.

## Disclaimer

For research and education. Not investment advice. A personal project, built only from public knowledge and made-up
companies. It is not affiliated with or endorsed by any employer or company.

[MIT licence](LICENSE)
