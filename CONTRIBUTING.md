# Contributing to dealmodel

A buyout model as tested code, with export to Excel. Rust engine in `src`, React page in `web`, example deals in
`examples`. The page runs the engine in the browser, so there is no server. Read `docs/model.md` before changing a
formula and `docs/architecture.md` before changing how formulas are kept.

## Commands

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cargo test --test excel -- --ignored           # needs LibreOffice, compares every cell of 40 workbooks
cargo run -- run examples/nordic-industrial.toml

# The page. The wasm-bindgen program must have the same version as the library.
cargo install wasm-bindgen-cli --locked --version "$(cargo pkgid wasm-bindgen | cut -d@ -f2)"
cd web && npm ci && npm run engine             # again after every change in src
npm run dev
npm run lint && npm test && npm run build
```

## Terms

- **Closing**: the day the buyer takes over. Year 0 of the model.
- **Price**: the enterprise value paid, as a multiple of EBITDA of the last twelve months.
- **Turns**: an amount of debt as a multiple of EBITDA.
- **Tranche**: one loan, bond or PIK note with its own terms.
- **Sweep**: the share of the cash left over each year that repays loans early.
- **Revolver**: a credit line that pays for a shortfall of cash.
- **PIK**: interest that is added to the debt and not paid in cash.
- **Line**: one row of the model, with a formula for each year or for the whole deal.
- **Step**: one of the eight rounds that settle the interest of a year.

## Rules

- A number is calculated in one place, as a formula in `src/lbo.rs`. The page, the command line and the workbook only show
  it.
- A formula never depends on the value of an assumption, only on the number of years and the tranches. Otherwise the
  workbook goes wrong when someone changes a blue number.
- No circular references, and no typed-in numbers in a calculated cell.
- Every change of the model also changes the second implementation in `tests/model.rs`. Write that one from the
  description in `docs/model.md`, without looking at the first.
- Amounts are floating point numbers, because Excel uses the same ones. Checks allow a tiny difference
  from rounding.
- Made-up companies or public data only.
