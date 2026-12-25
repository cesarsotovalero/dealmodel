<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="dealmodel" height="72">
  </picture>
</p>

<h3 align="center">Change the price or the debt of a buyout, and see the return move.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/dealmodel/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/dealmodel/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/generated%20deals%20tested-3%2C000-5b2560" alt="3,000 generated deals tested">
  <img src="https://img.shields.io/badge/workbook%20cells%20checked-25%2C000-5b2560" alt="25,000 workbook cells checked">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-5b2560" alt="MIT licence"></a>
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

## One change, from price to return

A buyer pays 9.5 times EBITDA for a made-up Swedish company, borrows 4.5 times, and sells after five years at 9.5 times. A
rival bids, and the price goes up to 10.0 times. What does that cost?

| SEK million | Price 9.5x | Price 10.0x |
| --- | ---: | ---: |
| Price of the company | 3,420 | 3,600 |
| Equity of the buyer, 2026 | 2,009 | 2,193 |
| Equity at the exit, 2031 | 4,307 | 4,307 |
| Money back / money in | 2.14x | 1.96x |
| **Yearly return (IRR)** | **16.5%** | **14.5%** |

Two percentage points a year. The lenders lend the same, so the buyer pays the whole difference, and the company is worth
no more at the exit.

![At a price of 10.0x: the return for other prices and amounts of debt, and where the gain comes from](docs/images/change.png)

The table on the left shows the way back. At 10.0x, the buyer needs 6.0x of debt instead of 4.5x to reach 16.5% again. The
bars on the right show where the money is lost: buying at 10.0x and selling at 9.5x costs 258 million kronor.

In the page, you drag the price. In the workbook, you type 10 in one blue cell. Both give the same numbers.

## Why trust it

| Question | How it is tested, on every change |
| --- | --- |
| Does it add up? | 3,000 generated deals, also with shrinking companies and too much debt. If the balance sheet does not balance, you get no result |
| Is the model right? | A second implementation that shares no formula with the first reaches the same cash, debt and return for each of those deals. Small cases are solved [with a pencil](docs/model.md#found-with-a-pencil) |
| Is the workbook right? | LibreOffice calculates 40 workbooks from scratch, and all of about 25,000 numbers match the engine |

## What you can use it for

- **Find the price you can pay.** Pick the return you need, and read the price and the debt from the table.
- **Check your own spreadsheet.** Enter the same deal, and compare the statements line by line.
- **Hand over a workbook that others can follow.** It has no macros, no circular references and no typed-in results.
- **Keep deals under version control.** A deal is a text file, so you see who changed which assumption.
- **Learn how a buyout works.** Loans with a cash sweep, bonds, PIK notes, a revolver, interest on the average debt and
  the limit on deductible interest are all [explained](docs/model.md).

## Quick start

### In the browser

Open the [page](https://www.cesarsotovalero.net/dealmodel/). There is nothing to install and no server, so what you type
stays in your browser.

### On the command line

You need [Rust](https://rustup.rs) 1.100.

```sh
cargo install --git https://github.com/cesarsotovalero/dealmodel
dealmodel example > deal.toml     # a made-up company, to change
dealmodel run deal.toml
```

| Command | What you get |
| --- | --- |
| `dealmodel example` | An example deal with comments, to save and change |
| `dealmodel run deal.toml` | The return, where it comes from, and a table by price and debt |
| `dealmodel run deal.toml --json` | Every line of the model, for other programs |
| `dealmodel excel deal.toml` | `deal.xlsx`, a workbook with working formulas |

### Compare two versions of a deal

```diff
 [terms]
-entry_multiple = 9.5         # enterprise value / EBITDA
+entry_multiple = 10.0        # enterprise value / EBITDA
 exit_multiple = 9.5
```

To run the page on your computer, see [Contributing](CONTRIBUTING.md#commands).

## How it works

### The deal

The buyer pays with equity and a lot of debt. Each year, the cash of the company pays interest and repays debt. At the
exit the lenders come first, and the rest belongs to the buyer.

```mermaid
flowchart LR
    equity["Equity of the buyer"] --> company["Company"]
    lenders["Lenders"] --> company
    company -- "interest, repayments" --> lenders
    company --> exit["Sale at the exit"]
    exit -- "first: remaining debt" --> lenders
    exit -- "then: the rest" --> buyer["Buyer"]
```

### The code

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

| Read more | |
| --- | --- |
| [The model](docs/model.md) | Every assumption, the order of payments, the checks, and what is left out |
| [Architecture](docs/architecture.md) | Modules, design decisions, how it is tested |
| [Contributing](CONTRIBUTING.md) | Terms, commands, rules |
| [Example deal](examples/nordic-industrial.toml) | The deal of this page, as a file |

## Limits

- One plan at a time, in years and not in quarters.
- No interest on cash, no fee on the unused revolver, and fixed rates. [The full list](docs/model.md#what-it-leaves-out).
- Up to ten years and eight tranches of debt. To add a tranche or a year, export the workbook again.
- The workbook is tested with LibreOffice and uses only basic functions. It has not been opened in every version of Excel.

Next: a check of existing Excel models for typed-in numbers and broken formulas, a merger model, and public takeovers
calculated again from their announced terms.

## Cite

GitHub shows the citation under *Cite this repository*. It comes from [CITATION.cff](CITATION.cff).

## Disclaimer

For research and education. Not investment advice. A personal project, built only from public knowledge and made-up
companies. It is not affiliated with or endorsed by any employer or company.

## Licence

[MIT](LICENSE)
