//! The buyout: how the price is paid, three statements for each year, the debt and the return.
//!
//! Income and money that comes in are positive. Costs and money that goes out are negative, so
//! that every subtotal is a sum.

use crate::{
    deal::{Deal, Kind},
    graph::{Format::*, Formula, Graph, Money, Ratio, Scalar, Series, Sheet, Values, total, zero},
};

/// Interest depends on the repayments of the year, and the repayments depend on the interest. Each
/// pass calculates one from the other. The error shrinks by more than 87% per pass, because the
/// highest rate allowed is 25% and half of it applies to a change in the average debt.
const PASSES: usize = 8;

/// Differences up to this share of the price and the revenue of the year are rounding. Total assets
/// would not do, because they can pass zero.
const TOLERANCE: f64 = 1e-6;

struct Debt {
    name: String,
    kind: Kind,
    raised: Scalar<Money>,
    rate: Scalar<Ratio>,
    repay: Option<Scalar<Ratio>>,
    opening: Series<Money>,
    interest_added: Option<Series<Money>>,
    scheduled: Option<Series<Money>>,
    swept: Option<Series<Money>>,
    closing: Series<Money>,
}

pub struct Model {
    pub graph: Graph,
    pub values: Values,
    pub lines: Lines,
}

/// The lines that the report and the tests read.
pub struct Lines {
    pub debt: Vec<(String, Series<Money>)>,
    pub cash: Series<Money>,
    pub revolver: Series<Money>,
    pub net_debt: Series<Money>,
    pub leverage: Series<Ratio>,
    pub cover: Series<Ratio>,
    pub shortfall: Series<Money>,
    /// Differences up to here are rounding.
    pub allowed: Series<Money>,
    pub irr_by_year: Series<Ratio>,
    pub equity_by_year: Series<Money>,
    pub model_ok: Scalar<Ratio>,
    pub price: Scalar<Money>,
    pub equity: Scalar<Money>,
    pub exit_equity: Scalar<Money>,
    pub multiple: Scalar<Ratio>,
    pub irr: Scalar<Ratio>,
    pub sources: Vec<Scalar<Money>>,
    pub uses: Vec<Scalar<Money>>,
    pub bridge: Vec<Scalar<Money>>,
}

/// Builds and calculates the model. The deal must have passed its check.
pub fn model(deal: &Deal) -> Model {
    let n = deal.years();
    let mut graph = Graph::new(n);
    let g = &mut graph;

    // Assumptions
    g.open(Sheet::Inputs);
    g.heading("Company at the closing");
    g.closing_year = g.input::<Ratio>("Closing at the end of", Year, deal.closing_year.into()).0;
    let c = &deal.company;
    let revenue_0 = g.input::<Money>("Revenue", Amount, c.revenue);
    g.note("Last twelve months");
    let ebitda_0 = g.input::<Money>("EBITDA", Amount, c.ebitda);
    g.note("Last twelve months, before one-off items");
    let cash_0 = g.input::<Money>("Cash", Amount, c.cash);
    let receivables_0 = g.input::<Money>("Receivables", Amount, c.receivables);
    let inventories_0 = g.input::<Money>("Inventories", Amount, c.inventories);
    let fixed_assets_0 = g.input::<Money>("Fixed assets", Amount, c.fixed_assets);
    let payables_0 = g.input::<Money>("Payables", Amount, c.payables);
    let debt_0 = g.input::<Money>("Existing debt", Amount, c.debt);
    g.note("Repaid at the closing");

    g.heading("Terms");
    let t = &deal.terms;
    let entry_multiple = g.input::<Ratio>("Price", Multiple, t.entry_multiple);
    g.note("Enterprise value / EBITDA");
    let exit_multiple = g.input::<Ratio>("Exit multiple", Multiple, t.exit_multiple);
    g.note("Enterprise value / EBITDA");
    let exit_year = g.input::<Ratio>("Exit after", Year, t.exit_year as f64);
    g.note("Years, and not more than the plan has");
    let deal_costs_share = g.input::<Ratio>("Deal costs", Percent, t.deal_costs);
    g.note("Share of the enterprise value");
    let financing_costs_share = g.input::<Ratio>("Financing costs", Percent, t.financing_costs);
    g.note("Share of the debt raised");
    let financing_costs_years =
        g.input::<Ratio>("Financing costs spread over", Year, t.financing_costs_years as f64);
    g.note("Years");
    let minimum_cash = g.input::<Money>("Minimum cash", Amount, t.minimum_cash);
    let sweep_share = g.input::<Ratio>("Cash sweep", Percent, t.sweep);
    g.note("Share of the cash left over that repays loans early");
    let tax_rate = g.input::<Ratio>("Tax rate", Percent, deal.tax.rate);
    let interest_cap = g.input::<Ratio>("Deductible interest", Percent, deal.tax.interest_cap);
    g.note("Highest share of EBITDA");

    g.heading("Debt");
    let limit = g.input::<Money>("Revolver, limit", Amount, deal.revolver.limit);
    let revolver_rate = g.input::<Ratio>("Revolver, interest", Percent, deal.revolver.rate);
    let terms: Vec<_> = deal
        .debt
        .iter()
        .map(|d| {
            let turns = g.input::<Ratio>(format!("{}, size", d.name), Multiple, d.turns);
            g.note("Multiple of EBITDA");
            let rate = g.input::<Ratio>(format!("{}, interest", d.name), Percent, d.rate);
            let repay = (d.kind == Kind::Loan).then(|| {
                let repay = g.input::<Ratio>(format!("{}, yearly repayment", d.name), Percent, d.repay);
                g.note("Share of the original loan");
                repay
            });
            (turns, rate, repay)
        })
        .collect();

    g.heading("Plan");
    let growth = g.input_series::<Ratio>("Revenue growth", Percent, &deal.plan.growth);
    let margin = g.input_series::<Ratio>("EBITDA margin", Percent, &deal.plan.ebitda_margin);
    let depreciation_share =
        g.input::<Ratio>("Depreciation and amortisation", Percent, deal.plan.depreciation);
    g.note("Share of revenue");
    let capex_share = g.input::<Ratio>("Capital expenditure", Percent, deal.plan.capex);
    g.note("Share of revenue");

    g.open(Sheet::Closing);
    g.heading("Uses of money");
    let price = g.scalar::<Money>("Enterprise value", Amount, ebitda_0 * entry_multiple);
    let paid = g.scalar::<Money>("Paid to the sellers", Amount, price - debt_0 + cash_0);
    g.note("Enterprise value less existing debt, plus cash");
    let repaid = g.scalar::<Money>("Existing debt repaid", Amount, debt_0);
    let deal_costs = g.scalar::<Money>("Deal costs", Amount, price * deal_costs_share);
    // The size of each tranche is needed here, and shown among the sources.
    let raised_total = total(terms.iter().map(|(turns, ..)| ebitda_0 * *turns));
    let financing_costs = g.scalar::<Money>("Financing costs", Amount, raised_total * financing_costs_share);
    let cash_left = g.scalar::<Money>("Cash left in the company", Amount, minimum_cash);
    let uses = vec![paid, repaid, deal_costs, financing_costs, cash_left];
    let uses_total = g.scalar::<Money>("Total uses", Amount, total(uses.iter().map(|u| (*u).into())));
    g.strong();

    g.heading("Sources of money");
    let raised: Vec<_> = (deal.debt.iter().zip(&terms))
        .map(|(d, (turns, ..))| g.scalar::<Money>(&*d.name, Amount, ebitda_0 * *turns))
        .collect();
    let cash_found = g.scalar::<Money>("Cash of the company", Amount, cash_0);
    let others = total(raised.iter().chain([&cash_found]).map(|s| (*s).into()));
    let equity_in = g.scalar::<Money>("Equity of the buyer", Amount, uses_total - others);
    g.note("What the other sources do not pay for");
    let sources: Vec<_> = raised.iter().copied().chain([cash_found, equity_in]).collect();

    // Statements, in the order in which they are read
    g.open(Sheet::Statements);
    g.heading("Income statement");
    let revenue = g.series::<Money>("Revenue", Amount);
    let ebitda = g.series::<Money>("EBITDA", Amount);
    g.strong();
    let depreciation = g.series::<Money>("Depreciation and amortisation", Amount);
    let ebit = g.series::<Money>("Operating profit", Amount);
    g.strong();
    let interest_paid = g.series::<Money>("Interest paid", Amount);
    let interest_added = g.series::<Money>("Interest added to the debt", Amount);
    let costs_spread = g.series::<Money>("Financing costs, spread", Amount);
    let before_tax = g.series::<Money>("Profit before tax", Amount);
    g.strong();
    let tax = g.series::<Money>("Tax", Amount);
    let profit = g.series::<Money>("Net profit", Amount);
    g.strong();

    g.heading("Cash flow");
    let from_profit = g.series::<Money>("Net profit", Amount);
    let add_depreciation = g.series::<Money>("Depreciation and amortisation", Amount);
    let add_interest = g.series::<Money>("Interest added to the debt", Amount);
    let add_costs = g.series::<Money>("Financing costs, spread", Amount);
    let working_capital = g.series::<Money>("Change in working capital", Amount);
    let operating = g.series::<Money>("Cash from operations", Amount);
    g.strong();
    let capex = g.series::<Money>("Capital expenditure", Amount);
    let from_revolver = g.series::<Money>("Revolver, drawn or repaid", Amount);
    let to_loans = g.series::<Money>("Loans repaid", Amount);
    let cash_change = g.series::<Money>("Change in cash", Amount);
    g.strong();

    g.heading("Balance sheet");
    let cash = g.series::<Money>("Cash", Amount);
    let receivables = g.series::<Money>("Receivables", Amount);
    let inventories = g.series::<Money>("Inventories", Amount);
    let fixed_assets = g.series::<Money>("Fixed assets", Amount);
    let goodwill = g.series::<Money>("Goodwill", Amount);
    let costs_left = g.series::<Money>("Financing costs, not yet spread", Amount);
    let assets = g.series::<Money>("Total assets", Amount);
    g.strong();
    let payables = g.series::<Money>("Payables", Amount);
    let owed_revolver = g.series::<Money>("Revolver", Amount);
    let owed: Vec<_> = deal.debt.iter().map(|d| g.series::<Money>(&*d.name, Amount)).collect();
    let equity = g.series::<Money>("Equity", Amount);
    let claims = g.series::<Money>("Total equity and liabilities", Amount);
    g.strong();

    g.open(Sheet::Debt);
    g.heading("Cash for the lenders");
    let free = g.series::<Money>("Cash above the minimum, before interest and tax", Amount);
    let after_interest = g.series::<Money>("After interest and tax", Amount);
    g.heading("Revolver");
    let revolver_opening = g.series::<Money>("Opening", Amount);
    let revolver_change = g.series::<Money>("Drawn or repaid", Amount);
    let revolver = g.series::<Money>("Closing", Amount);
    let sweep = g.series::<Money>("Cash that repays loans early", Amount);
    let debts: Vec<Debt> = (deal.debt.iter().zip(&terms).zip(&raised))
        .map(|((d, (_, rate, repay)), raised)| {
            g.heading(&d.name);
            let loan = d.kind == Kind::Loan;
            Debt {
                name: d.name.clone(),
                kind: d.kind,
                raised: *raised,
                rate: *rate,
                repay: *repay,
                opening: g.series("Opening", Amount),
                interest_added: (d.kind == Kind::Pik).then(|| g.series("Interest added", Amount)),
                scheduled: loan.then(|| g.series("Repaid by schedule", Amount)),
                swept: loan.then(|| g.series("Repaid early", Amount)),
                closing: g.series("Closing", Amount),
            }
        })
        .collect();
    g.heading("Load on the company");
    let debt_total = g.series::<Money>("Total debt", Amount);
    g.strong();
    let net_debt = g.series::<Money>("Net debt", Amount);
    g.strong();
    let leverage = g.series::<Ratio>("Net debt / EBITDA", Multiple);
    let cover = g.series::<Ratio>("EBITDA / interest paid", Multiple);
    let shortfall = g.series::<Money>("Cash missing to stay at the minimum", Amount);

    g.open(Sheet::Interest);
    g.heading("Interest on the average debt of the year, found in steps");
    let start = g.series::<Money>("Start: interest if nothing is repaid", Amount);
    let passes: Vec<_> = (1..=PASSES)
        .map(|pass| {
            (
                g.series::<Money>(format!("Step {pass}: cash after interest and tax"), Amount),
                g.series::<Money>(format!("Step {pass}: revolver, drawn or repaid"), Amount),
                g.series::<Money>(format!("Step {pass}: interest"), Amount),
            )
        })
        .collect();

    // Formulas, year by year
    g.set(revenue, 0, revenue_0.into());
    g.set(ebitda, 0, ebitda_0.into());
    g.set(cash, 0, cash_left.into());
    g.set(receivables, 0, receivables_0.into());
    g.set(inventories, 0, inventories_0.into());
    g.set(fixed_assets, 0, fixed_assets_0.into());
    let net_assets = cash_0 + receivables_0 + inventories_0 + fixed_assets_0 - payables_0 - debt_0;
    g.set(goodwill, 0, paid - net_assets);
    g.set(costs_left, 0, financing_costs.into());
    g.set(payables, 0, payables_0.into());
    g.set(revolver, 0, zero());
    g.set(equity, 0, equity_in - deal_costs);
    for d in &debts {
        g.set(d.closing, 0, d.raised.into());
    }

    let loans: Vec<_> = debts.iter().filter(|d| d.kind == Kind::Loan).collect();
    for y in 1..=n {
        let before = y - 1;

        g.set(revenue, y, revenue.at(before) * (growth.at(y) + 1.0));
        g.set(ebitda, y, revenue.at(y) * margin.at(y));
        g.set(depreciation, y, -(revenue.at(y) * depreciation_share));
        g.set(ebit, y, ebitda.at(y) + depreciation.at(y));
        let added = total(debts.iter().filter_map(|d| d.interest_added).map(|added| added.at(y)));
        g.set(interest_added, y, -added);
        g.set(costs_spread, y, -costs_left.at(before).min(financing_costs / financing_costs_years));

        // Working capital keeps its share of revenue.
        for part in [receivables, inventories, payables] {
            g.set(part, y, part.at(before) * (revenue.at(y) / revenue.at(before)));
        }
        let tied = |y| receivables.at(y) + inventories.at(y) - payables.at(y);
        g.set(working_capital, y, tied(before) - tied(y));
        g.set(capex, y, -(revenue.at(y) * capex_share));

        // The same formula gives the tax in each step and in the income statement.
        let tax_on = |interest: Formula<Money>| {
            let cost = interest - interest_added.at(y) - costs_spread.at(y);
            -((ebit.at(y) - cost.min(ebitda.at(y) * interest_cap)).max(zero()) * tax_rate)
        };
        let revolver_after =
            |left: Formula<Money>| (-left).min(limit - revolver_opening.at(y)).max(-revolver_opening.at(y));
        let sweep_after =
            |left: Formula<Money>, change: Formula<Money>| (left + change).max(zero()) * sweep_share;
        let open_to_sweep = |d: &Debt| d.opening.at(y) + d.scheduled.expect("a loan").at(y);
        // The first loan takes what it can, and the next one takes from the rest.
        let swept_from = |i: usize, sweep: Formula<Money>| {
            let taken = loans[..i].iter().map(|d| open_to_sweep(d));
            let rest = taken.fold(sweep, |rest, taken| rest - taken);
            (if i == 0 { rest } else { rest.max(zero()) }).min(open_to_sweep(loans[i]))
        };

        g.set(revolver_opening, y, revolver.at(before));
        for d in &debts {
            g.set(d.opening, y, d.closing.at(before));
            if let Some(added) = d.interest_added {
                g.set(added, y, d.opening.at(y) * d.rate);
            }
            if let (Some(scheduled), Some(repay)) = (d.scheduled, d.repay) {
                g.set(scheduled, y, -(d.raised * repay).min(d.opening.at(y)));
            }
        }
        let scheduled = total(loans.iter().map(|d| d.scheduled.expect("a loan").at(y)));
        g.set(
            free,
            y,
            cash.at(before) - minimum_cash
                + ebitda.at(y)
                + working_capital.at(y)
                + capex.at(y)
                + scheduled.clone(),
        );

        // Interest on the average of the opening and the closing debt.
        let paying: Vec<_> = debts.iter().filter(|d| d.kind != Kind::Pik).collect();
        let at_opening = total(
            [revolver_opening.at(y) * revolver_rate]
                .into_iter()
                .chain(paying.iter().map(|d| d.opening.at(y) * d.rate)),
        );
        g.set(start, y, at_opening);
        let mut interest = start;
        for (left, change, next) in &passes {
            g.set(*left, y, free.at(y) - interest.at(y) + tax_on(interest.at(y)));
            g.set(*change, y, revolver_after(left.at(y)));
            let less = total(loans.iter().enumerate().map(|(i, d)| {
                let swept = swept_from(i, sweep_after(left.at(y), change.at(y)));
                (d.scheduled.expect("a loan").at(y) - swept) / 2.0 * d.rate
            }));
            g.set(*next, y, start.at(y) + change.at(y) / 2.0 * revolver_rate + less);
            interest = *next;
        }

        g.set(interest_paid, y, -interest.at(y));
        g.set(before_tax, y, ebit.at(y) + interest_paid.at(y) + interest_added.at(y) + costs_spread.at(y));
        g.set(tax, y, tax_on(interest.at(y)));
        g.set(profit, y, before_tax.at(y) + tax.at(y));

        g.set(after_interest, y, free.at(y) + interest_paid.at(y) + tax.at(y));
        g.set(revolver_change, y, revolver_after(after_interest.at(y)));
        g.set(revolver, y, revolver_opening.at(y) + revolver_change.at(y));
        g.set(sweep, y, sweep_after(after_interest.at(y), revolver_change.at(y)));
        for (i, d) in loans.iter().enumerate() {
            g.set(d.swept.expect("a loan"), y, -swept_from(i, sweep.at(y)));
        }
        for d in &debts {
            let changes = [d.interest_added, d.scheduled, d.swept].into_iter().flatten();
            g.set(d.closing, y, total([d.opening.at(y)].into_iter().chain(changes.map(|c| c.at(y)))));
        }

        g.set(from_profit, y, profit.at(y));
        g.set(add_depreciation, y, -depreciation.at(y));
        g.set(add_interest, y, -interest_added.at(y));
        g.set(add_costs, y, -costs_spread.at(y));
        let adjustments = [add_depreciation, add_interest, add_costs, working_capital];
        g.set(operating, y, total([from_profit].into_iter().chain(adjustments).map(|line| line.at(y))));
        g.set(from_revolver, y, revolver_change.at(y));
        let repayments = loans.iter().flat_map(|d| [d.scheduled, d.swept]).flatten();
        g.set(to_loans, y, total(repayments.map(|line| line.at(y))));
        g.set(cash_change, y, operating.at(y) + capex.at(y) + from_revolver.at(y) + to_loans.at(y));

        g.set(cash, y, cash.at(before) + cash_change.at(y));
        g.set(fixed_assets, y, fixed_assets.at(before) - capex.at(y) + depreciation.at(y));
        g.set(goodwill, y, goodwill.at(before));
        g.set(costs_left, y, costs_left.at(before) + costs_spread.at(y));
        g.set(equity, y, equity.at(before) + profit.at(y));

        g.set(cover, y, ebitda.at(y).share_of(interest.at(y)));
        g.set(shortfall, y, (minimum_cash - cash.at(y)).max(zero()));
    }
    for y in 0..=n {
        let parts = [cash, receivables, inventories, fixed_assets, goodwill, costs_left];
        g.set(assets, y, total(parts.map(|part| part.at(y))));
        g.set(owed_revolver, y, revolver.at(y));
        for (line, d) in owed.iter().zip(&debts) {
            g.set(*line, y, d.closing.at(y));
        }
        let parts = [payables, owed_revolver].into_iter().chain(owed.iter().copied()).chain([equity]);
        g.set(claims, y, total(parts.map(|part| part.at(y))));
        g.set(
            debt_total,
            y,
            total([revolver].into_iter().chain(debts.iter().map(|d| d.closing)).map(|d| d.at(y))),
        );
        g.set(net_debt, y, debt_total.at(y) - cash.at(y));
        g.set(leverage, y, net_debt.at(y) / ebitda.at(y));
    }

    // The exit
    g.open(Sheet::Returns);
    g.heading("If the company is sold at the end of the year");
    let years_held = g.series::<Ratio>("Years held", Year);
    let exit_ebitda = g.series::<Money>("EBITDA", Amount);
    let exit_value = g.series::<Money>("Enterprise value", Amount);
    let exit_debt = g.series::<Money>("Net debt", Amount);
    let exit_equity = g.series::<Money>("Equity", Amount);
    g.strong();
    let multiple = g.series::<Ratio>("Money back / money in", Multiple);
    let irr = g.series::<Ratio>("Yearly return (IRR)", Percent);
    g.strong();
    g.heading("Yearly return with another exit multiple");
    let at_other_multiples: Vec<_> = [-2.0, -1.0, 0.0, 1.0, 2.0]
        .into_iter()
        .map(|step| {
            let name = match step {
                0.0 => "Exit multiple as planned".into(),
                step => format!("Exit multiple {step:+.1}x").replace('-', "−"),
            };
            (step, g.series::<Ratio>(name, Percent))
        })
        .collect();
    for y in 1..=n {
        g.set(years_held, y, Formula::from(y as f64));
        g.set(exit_ebitda, y, ebitda.at(y));
        g.set(exit_value, y, exit_ebitda.at(y) * exit_multiple);
        g.set(exit_debt, y, net_debt.at(y));
        // Lenders come first, and the owner can't lose more than the equity.
        g.set(exit_equity, y, (exit_value.at(y) - exit_debt.at(y)).max(zero()));
        g.set(multiple, y, exit_equity.at(y) / equity_in);
        let yearly =
            |multiple: Formula<Ratio>| multiple.pow(Formula::<Ratio>::from(1.0) / years_held.at(y)) - 1.0;
        g.set(irr, y, yearly(multiple.at(y)));
        for (step, line) in &at_other_multiples {
            // The multiple of a company can't go below zero.
            let value = exit_ebitda.at(y) * (exit_multiple + *step).max(0.0);
            g.set(*line, y, yearly((value - exit_debt.at(y)).max(zero()) / equity_in));
        }
    }

    g.open(Sheet::Summary);
    g.heading("Return");
    let equity_out = g.scalar::<Money>("Equity at the exit", Amount, exit_equity.pick(exit_year));
    let multiple_out = g.scalar::<Ratio>("Money back / money in", Multiple, multiple.pick(exit_year));
    let irr_out = g.scalar::<Ratio>("Yearly return (IRR)", Percent, irr.pick(exit_year));
    g.strong();

    g.heading("Where the gain comes from");
    let grown = exit_ebitda.pick(exit_year) - ebitda_0;
    let growth_part = g.scalar::<Money>("Growth of EBITDA", Amount, grown * entry_multiple);
    g.note("At the multiple of the price");
    let repriced = exit_ebitda.pick(exit_year) * (exit_multiple - entry_multiple);
    let multiple_part = g.scalar::<Money>("Change of the multiple", Amount, repriced);
    g.note("On the EBITDA of the exit");
    let debt_part = g.scalar::<Money>("Less net debt", Amount, net_debt.at(0) - exit_debt.pick(exit_year));
    let costs_part = g.scalar::<Money>("Costs of the deal", Amount, -(deal_costs + financing_costs));
    let lost = (exit_debt.pick(exit_year) - exit_value.pick(exit_year)).max(zero());
    let lenders_part = g.scalar::<Money>("Loss of the lenders", Amount, lost);
    g.note("Debt that the exit does not cover");
    let bridge = vec![growth_part, multiple_part, debt_part, costs_part, lenders_part];
    let gain = g.scalar::<Money>("Gain", Amount, total(bridge.iter().map(|part| (*part).into())));
    g.strong();

    // The checks calculate each number a second way.
    g.open(Sheet::Checks);
    g.heading("Differences, which must be zero");
    let balance = g.series::<Money>("Total assets less total equity and liabilities", Amount);
    let cash_twice =
        g.series::<Money>("Cash in the balance sheet less cash after paying the lenders", Amount);
    let interest_twice = g.series::<Money>("Interest paid less interest on the average debt", Amount);
    let gain_twice = g.series::<Money>("Gain in the summary less gain from the equity", Amount);
    let allowed = g.series::<Money>("Largest difference from rounding", Amount);
    g.heading("Result");
    let ok = g.series::<Ratio>("All differences are zero", Check);
    for y in 0..=n {
        g.set(balance, y, assets.at(y) - claims.at(y));
        g.set(allowed, y, (revenue.at(y) + price) * TOLERANCE);
        let mut differences = vec![balance.at(y)];
        if y > 0 {
            let kept = after_interest.at(y)
                + revolver_change.at(y)
                + minimum_cash
                + total(loans.iter().map(|d| d.swept.expect("a loan").at(y)));
            g.set(cash_twice, y, cash.at(y) - kept);
            let average =
                |line: Series<Money>, rate: Scalar<Ratio>| (line.at(y - 1) + line.at(y)) / 2.0 * rate;
            let paying = debts.iter().filter(|d| d.kind != Kind::Pik).map(|d| average(d.closing, d.rate));
            let expected = total([average(revolver, revolver_rate)].into_iter().chain(paying));
            g.set(interest_twice, y, -interest_paid.at(y) - expected);
            differences.extend([cash_twice.at(y), interest_twice.at(y)]);
        } else {
            g.set(gain_twice, y, gain - (equity_out - equity_in));
            differences.push(gain_twice.at(y));
        }
        g.set(ok, y, total(differences.into_iter().map(Formula::abs)).at_most(allowed.at(y)));
    }
    g.open(Sheet::Summary);
    g.heading("Checks");
    let model_ok = g.scalar::<Ratio>("The model adds up", Check, ok.lowest());
    let missing = total((1..=n).map(|y| shortfall.at(y)));
    g.scalar::<Ratio>("Cash never falls below the minimum", Check, missing.at_most(allowed.at(0)));

    let values = g.solve();
    let lines = Lines {
        debt: debts.iter().map(|d| (d.name.clone(), d.closing)).collect(),
        cash,
        revolver,
        net_debt,
        leverage,
        cover,
        shortfall,
        allowed,
        irr_by_year: irr,
        equity_by_year: exit_equity,
        model_ok,
        price,
        equity: equity_in,
        exit_equity: equity_out,
        multiple: multiple_out,
        irr: irr_out,
        sources,
        uses,
        bridge,
    };
    Model { graph, values, lines }
}
