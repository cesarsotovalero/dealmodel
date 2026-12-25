mod common;

use common::{deals, extreme_deals};
use dealmodel::{
    EXAMPLE,
    deal::{Company, Deal, Kind},
    lbo::{Model, model},
    report::report,
};
use proptest::prelude::*;

/// The same buyout written a second time, as a plain loop that repeats each year until the interest
/// stands still. It shares no formula with the model.
struct Second {
    irr: f64,
    equity: f64,
    cash: Vec<f64>,
    revolver: Vec<f64>,
    /// By tranche, then by year.
    debt: Vec<Vec<f64>>,
}

fn second(d: &Deal) -> Second {
    let Company { ebitda, .. } = d.company;
    let price = ebitda * d.terms.entry_multiple;
    let raised: Vec<f64> = d.debt.iter().map(|t| t.turns * ebitda).collect();
    let costs = raised.iter().sum::<f64>() * d.terms.financing_costs;
    let equity =
        price * (1.0 + d.terms.deal_costs) + costs + d.terms.minimum_cash - raised.iter().sum::<f64>();

    let minimum = d.terms.minimum_cash;
    let (mut cash, mut drawn, mut owed, mut costs_left) = (vec![minimum], vec![0.0], vec![], costs);
    owed.extend(raised.iter().map(|r| vec![*r]));
    let mut revenue = d.company.revenue;
    let mut profits = vec![];
    for (growth, margin) in d.plan.growth.iter().zip(&d.plan.ebitda_margin) {
        let tied = (d.company.receivables + d.company.inventories - d.company.payables) / d.company.revenue;
        let more_tied = tied * revenue * growth;
        revenue *= 1.0 + growth;
        let profit = revenue * margin;
        profits.push(profit);
        let spread = costs_left.min(costs / d.terms.financing_costs_years as f64);
        costs_left -= spread;
        let was: Vec<f64> = owed.iter().map(|o| *o.last().unwrap()).collect();
        let (cash_was, drawn_was) = (*cash.last().unwrap(), *drawn.last().unwrap());
        let added: f64 =
            d.debt.iter().zip(&was).filter(|(t, _)| t.kind == Kind::Pik).map(|(t, w)| t.rate * w).sum();

        let mut interest = 0.0;
        let mut end = (was.clone(), drawn_was, cash_was);
        for _ in 0..200 {
            let deductible = f64::min(interest + added + spread, d.tax.interest_cap * profit);
            let taxable = f64::max(0.0, profit - revenue * d.plan.depreciation - deductible);
            let mut purse = cash_was + profit
                - more_tied
                - revenue * d.plan.capex
                - interest
                - d.tax.rate * taxable
                - minimum;
            let mut now = was.clone();
            for (i, t) in d.debt.iter().enumerate() {
                match t.kind {
                    Kind::Loan => {
                        let due = f64::min(now[i], raised[i] * t.repay);
                        now[i] -= due;
                        purse -= due;
                    }
                    Kind::Pik => now[i] *= 1.0 + t.rate,
                    Kind::Bond => {}
                }
            }
            let mut revolver = drawn_was;
            if purse < 0.0 {
                let draw = f64::min(-purse, d.revolver.limit - revolver);
                revolver += draw;
                purse += draw;
            } else {
                let back = f64::min(purse, revolver);
                revolver -= back;
                purse -= back;
                let mut early = purse * d.terms.sweep;
                for (i, _) in d.debt.iter().enumerate().filter(|(_, t)| t.kind == Kind::Loan) {
                    let pay = f64::min(early, now[i]);
                    now[i] -= pay;
                    early -= pay;
                    purse -= pay;
                }
            }
            interest = d.revolver.rate * (drawn_was + revolver) / 2.0;
            for (i, t) in d.debt.iter().enumerate().filter(|(_, t)| t.kind != Kind::Pik) {
                interest += t.rate * (was[i] + now[i]) / 2.0;
            }
            end = (now, revolver, purse + minimum);
        }
        owed.iter_mut().zip(end.0).for_each(|(o, now)| o.push(now));
        drawn.push(end.1);
        cash.push(end.2);
    }
    let year = d.terms.exit_year;
    let net = owed.iter().map(|o| o[year]).sum::<f64>() + drawn[year] - cash[year];
    let back = f64::max(0.0, profits[year - 1] * d.terms.exit_multiple - net);
    Second { irr: (back / equity).powf(1.0 / year as f64) - 1.0, equity, cash, revolver: drawn, debt: owed }
}

fn row(m: &Model, name: &str) -> Vec<f64> {
    let line = m.graph.lines.iter().position(|line| line.name == name).expect(name);
    m.values.0[line].iter().map(|value| value.unwrap_or(0.0)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 100_000, ..ProptestConfig::with_cases(3000) })]

    #[test]
    fn every_deal_adds_up_and_matches_the_second_implementation(deal in deals()) {
        prop_assume!(deal.check().is_ok());
        let m = model(&deal);
        prop_assert_eq!(m.values.of(m.lines.model_ok), 1.0);

        let other = second(&deal);
        let size = deal.company.revenue + m.values.of(m.lines.price);
        let near = |a: f64, b: f64| (a - b).abs() <= size * 1e-7;
        let v = &m.values;
        prop_assert!(near(v.of(m.lines.equity), other.equity));
        for year in 0..=deal.years() {
            let cash = v.at(m.lines.cash, year);
            let drawn = v.at(m.lines.revolver, year);
            prop_assert!(near(cash, other.cash[year]), "cash in {}: {} and {}", year, cash, other.cash[year]);
            prop_assert!(near(drawn, other.revolver[year]));
            for ((_, line), balance) in m.lines.debt.iter().zip(&other.debt) {
                prop_assert!(near(v.at(*line, year), balance[year]));
                prop_assert!(v.at(*line, year) >= -size * 1e-12, "a loan is repaid more than once");
            }
            // The revolver is used only when needed, and money is missing only when it is used up.
            let limit = deal.revolver.limit;
            prop_assert!(drawn >= 0.0 && drawn <= limit * (1.0 + 1e-12));
            prop_assert!(near(drawn, 0.0) || cash <= deal.terms.minimum_cash + size * 1e-7);
            prop_assert!(near(drawn, limit) || cash >= deal.terms.minimum_cash - size * 1e-7);
        }
        // Near a total loss the yearly return is steep, so there the equity is compared instead.
        let back = |irr: f64| (irr + 1.0).powi(deal.terms.exit_year as i32) * other.equity;
        prop_assert!(near(back(v.of(m.lines.irr)), back(other.irr)));
    }

    #[test]
    fn extreme_deals_add_up_too(deal in extreme_deals()) {
        prop_assume!(deal.check().is_ok());
        let m = model(&deal);
        prop_assert_eq!(m.values.of(m.lines.model_ok), 1.0, "{:?}", deal);
    }

    #[test]
    fn a_higher_price_lowers_the_return_and_a_higher_exit_raises_it(deal in deals(), more in 0.1..5.0) {
        let mut dearer = deal.clone();
        dearer.terms.entry_multiple += more;
        let mut better = deal.clone();
        better.terms.exit_multiple += more;
        prop_assume!([&deal, &dearer, &better].iter().all(|deal| deal.check().is_ok()));
        let irr = |deal: &Deal| { let m = model(deal); m.values.of(m.lines.irr) };
        prop_assert!(irr(&dearer) <= irr(&deal));
        prop_assert!(irr(&better) >= irr(&deal));
    }
}

/// Costs, taxes and growth are zero, so that the answer can be found with a pencil. See docs/model.md.
fn pencil() -> Deal {
    Deal::from_toml(
        r#"
        name = "Pencil"
        currency = "SEK"
        closing_year = 2026
        company = { revenue = 1000.0, ebitda = 100.0, cash = 0.0, receivables = 0.0, inventories = 0.0, fixed_assets = 0.0, payables = 0.0, debt = 0.0 }
        plan = { growth = [0.0], ebitda_margin = [0.1], depreciation = 0.0, capex = 0.0 }
        terms = { entry_multiple = 10.0, exit_multiple = 10.0, exit_year = 1, deal_costs = 0.0, financing_costs = 0.0, financing_costs_years = 1, minimum_cash = 0.0, sweep = 1.0 }
        tax = { rate = 0.0, interest_cap = 1.0 }
        revolver = { limit = 0.0, rate = 0.0 }
        debt = [{ name = "Loan", kind = "loan", turns = 5.0, rate = 0.1 }]
        "#,
    )
    .unwrap()
}

#[test]
fn matches_the_answer_found_with_a_pencil() {
    // Repaid x with interest 10% * (500 - x / 2), so x = 100 - 50 + 0.05 x = 50 / 0.95.
    let m = model(&pencil());
    let x = 50.0 / 0.95;
    assert!((row(&m, "Loans repaid")[1] + x).abs() < 1e-6);
    assert!((m.values.of(m.lines.irr) - x / 500.0).abs() < 1e-9);

    // With 25% tax, x = 0.75 * (100 - 50 + 0.05 x) = 37.5 / 0.9625.
    let mut taxed = pencil();
    taxed.tax.rate = 0.25;
    let m = model(&taxed);
    assert!((row(&m, "Loans repaid")[1] + 37.5 / 0.9625).abs() < 1e-6);

    // If only 30 of the interest is deductible, the tax is 17.5, so x = 100 - 50 + 0.05 x - 17.5.
    taxed.tax.interest_cap = 0.3;
    let m = model(&taxed);
    assert!((row(&m, "Loans repaid")[1] + 32.5 / 0.95).abs() < 1e-6);
    assert!((row(&m, "Tax")[1] + 17.5).abs() < 1e-9);
}

#[test]
fn the_example_has_a_full_report() {
    let deal = Deal::from_toml(EXAMPLE).unwrap();
    let r = report(&deal).unwrap();
    assert!((r.irr - 0.1648).abs() < 1e-4, "{}", r.irr);
    let gain: f64 = r.bridge.iter().map(|part| part.amount).sum();
    assert!((gain - (r.exit_equity - r.equity)).abs() < 1e-6);
    let total = |parts: &[dealmodel::report::Named]| parts.iter().map(|part| part.amount).sum::<f64>();
    assert!((total(&r.sources) - total(&r.uses)).abs() < 1e-6);
    // The middle of the grid is the deal itself.
    assert!((r.grid.irr[3][3].unwrap() - r.irr).abs() < 1e-12);
    assert_eq!(r.short_of_cash, None);
}

#[test]
fn a_deal_without_debt_can_get_some() {
    let mut deal = Deal::from_toml(EXAMPLE).unwrap();
    deal.debt.clear();
    let r = report(&deal).unwrap();
    // No debt, half a turn and so on, up to one and a half.
    assert_eq!(r.grid.turns, [0.0, 0.5, 1.0, 1.5]);
    assert!((r.grid.irr[0][3].unwrap() - r.irr).abs() < 1e-12);
    assert!(r.grid.irr[3][3].unwrap() > r.irr);
    assert_eq!(r.cover[1].filter(|cover| !cover.is_nan()), None);
}

#[test]
fn says_when_the_money_runs_out() {
    let mut deal = Deal::from_toml(EXAMPLE).unwrap();
    deal.plan.ebitda_margin.fill(0.05);
    let r = report(&deal).unwrap();
    assert_eq!(r.short_of_cash, Some(2028));
    // The table shows no return for a deal that fails on the way, and one for a deal with less debt.
    assert_eq!(r.grid.irr[3][3], None);
    assert!(report(&deal.with(9.5, 1.0)).unwrap().grid.irr[2][3].is_some());
}

#[test]
fn refuses_deals_that_make_no_sense() {
    let wrong = |change: fn(&mut Deal)| {
        let mut deal = Deal::from_toml(EXAMPLE).unwrap();
        change(&mut deal);
        report(&deal).err().expect("an error").to_string()
    };
    assert!(wrong(|d| d.debt[1].turns = 20.0).contains("no equity"));
    assert!(wrong(|d| d.debt[2].repay = 0.1).contains("repaid at the exit"));
    assert!(wrong(|d| d.debt[0].rate = f64::NAN).contains("the interest of Term loan A"));
    assert!(wrong(|d| d.terms.exit_year = 8).contains("1 to 7 years"));
    assert!(wrong(|d| d.plan.growth.truncate(3)).contains("EBITDA margin for 7"));
    assert_eq!(wrong(|d| d.tax.rate = 0.95), "the tax rate is 95%, and must be from 0% to 90%");
    assert!(wrong(|d| d.company.debt = 9000.0).contains("net debt"));
    assert!(Deal::from_toml(&EXAMPLE.replace("sweep", "sweeep")).is_err());
}

/// So a workbook in which someone changes an assumption gives the same result as the engine does.
#[test]
fn formulas_do_not_depend_on_the_assumptions() {
    let formulas = |deal: &Deal| -> Vec<String> {
        let lines = model(deal).graph.lines;
        lines.iter().filter(|line| !line.input).map(|line| format!("{:?}", line.cells)).collect()
    };
    let deal = Deal::from_toml(EXAMPLE).unwrap();
    let mut other = deal.with(12.0, 6.0);
    other.company.ebitda = 500.0;
    other.plan.growth.fill(-0.1);
    other.terms.exit_year = 3;
    other.terms.sweep = 0.0;
    other.tax.interest_cap = 0.0;
    other.revolver.limit = 0.0;
    assert_eq!(formulas(&deal), formulas(&other));
}
