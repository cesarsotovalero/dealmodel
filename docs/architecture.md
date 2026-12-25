# Architecture

```mermaid
flowchart LR
    file["Deal<br/>TOML file or web form"] --> check["Checks of the input<br/>deal.rs"]
    check --> build["The buyout as formulas<br/>lbo.rs"]
    build --> graph[("Graph of formulas<br/>graph.rs")]
    graph --> solve["Values"]
    graph --> excel["Excel workbook<br/>excel.rs"]
    solve --> excel
    solve --> report["Report<br/>report.rs"]
    report --> cli["Command line<br/>main.rs"]
    report --> wasm["WebAssembly<br/>wasm.rs"]
    wasm --> page["Page in the browser<br/>web"]
    excel --> cli
    excel --> wasm
```

| File | What it does |
| --- | --- |
| `src/deal.rs` | What a user says about a deal, and the limits of each number |
| `src/graph.rs` | Lines, formulas with units, and the calculation of every cell |
| `src/lbo.rs` | The model itself: every line and formula of the buyout |
| `src/excel.rs` | Writes each formula as an Excel formula |
| `src/report.rs` | The results that people see, and the table of returns by price and debt |
| `src/wasm.rs` | Four functions for the browser |
| `tests/model.rs` | Generated deals, the second implementation, the example found with a pencil |
| `tests/excel.rs` | LibreOffice calculates 40 workbooks again |
| `web/src` | The page. It has no formula of its own, apart from sums for the chart |

## Decisions

### One set of formulas for the engine and for Excel

`lbo.rs` does not calculate. It builds a graph in which every cell has a formula, such as

```rust
g.set(revenue, y, revenue.at(before) * (growth.at(y) + 1.0));
```

The engine calculates that graph, and the export writes the same formula as `=B6*(Inputs!C38+1)`. The two can't drift
apart, and a new line in the model is a new line in the workbook.

### Units are types

An amount is a `Formula<Money>` and a percentage is a `Formula<Ratio>`. Rust accepts amount plus amount, amount times ratio
and amount divided by amount. Adding an amount to a percentage does not compile, so a whole kind of spreadsheet error
can't happen.

### No circular references

Interest depends on the average debt, the average debt depends on the repayments, and the repayments depend on the
interest. Spreadsheets often solve this by letting Excel iterate, which hides the loop and can fill a model with errors
that do not go away. Here the loop is written out as eight steps on a sheet of their own, *Interest*. Each step removes
at least 87.5% of the error that is left, and the *Checks* sheet compares the result with the interest on the average
debt. See [the model](model.md#interest-on-the-average-debt).

### Checks that calculate a second way

The balance sheet is not balanced by a line that takes up the difference. Cash comes from the cash flow statement, debt
from the debt schedule and equity from the income statement, so a mistake in any of them shows up as a difference. If a
check fails, the program refuses to give a result.

### The browser runs the engine

The engine is compiled to WebAssembly, about 450 kB compressed. The page needs no server, what a user types stays in the
browser, and any host of plain files can serve it. One change of the price calculates the model 50 times, for the
result and for the table around it, in about 15 milliseconds. A changed deal is kept in the address after the `#`,
which browsers do not send to the server.

### Floating point numbers

Amounts are `f64` and not decimals. Excel calculates with the same numbers, so both give the same result, and a model of
the future needs no exact öre.

## How it is tested

| Question | Answer |
| --- | --- |
| Do the statements add up for any deal? | 3,000 generated deals on every run, also with shrinking companies, too much debt and empty revolvers |
| Is the model itself right? | A second implementation as a plain loop, which shares no formula with the first, reaches the same cash, debt and return for each of those deals. Three small cases are solved [with a pencil](model.md#found-with-a-pencil) |
| Are the Excel formulas right? | LibreOffice calculates 40 workbooks from scratch, and each of about 25,000 cells matches the engine |
| Does the workbook stay right when someone edits it? | The formulas are the same for two deals with different assumptions |
