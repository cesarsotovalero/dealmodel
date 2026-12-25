//! The results that the command line and the web page show.

use crate::{
    deal::Deal,
    graph::{Format, Row, Scalar, Sheet},
    lbo::{Model, model},
};
use anyhow::{Result, ensure};
use serde::Serialize;

#[derive(Serialize)]
pub struct Report {
    pub years: Vec<usize>,
    pub irr: f64,
    /// Money back / money in.
    pub multiple: f64,
    pub price: f64,
    pub equity: f64,
    pub exit_equity: f64,
    /// What the equity is worth if the company is sold at the end of each year.
    pub equity_by_year: Vec<Option<f64>>,
    pub sources: Vec<Named>,
    pub uses: Vec<Named>,
    /// The parts of the gain. They add up to the equity at the exit less the equity paid in.
    pub bridge: Vec<Named>,
    /// The balance of each tranche at the end of each year.
    pub debt: Vec<Balance>,
    pub leverage: Vec<Option<f64>>,
    pub cover: Vec<Option<f64>>,
    pub irr_by_year: Vec<Option<f64>>,
    /// The first year in which the company runs out of cash, if any.
    pub short_of_cash: Option<usize>,
    pub grid: Grid,
    pub sheets: Vec<Page>,
}

#[derive(Serialize)]
pub struct Named {
    pub name: String,
    pub amount: f64,
}

#[derive(Serialize)]
pub struct Balance {
    pub name: String,
    pub balance: Vec<Option<f64>>,
}

/// The yearly return for other prices and amounts of debt.
#[derive(Serialize)]
pub struct Grid {
    pub prices: Vec<f64>,
    pub turns: Vec<f64>,
    /// By amount of debt, then by price. Empty where the debt pays for the whole deal or the company
    /// runs out of cash.
    pub irr: Vec<Vec<Option<f64>>>,
}

#[derive(Serialize)]
pub struct Page {
    pub name: String,
    pub rows: Vec<Shown>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Shown {
    Heading { heading: String },
    Line { name: String, format: Format, strong: bool, note: &'static str, values: Vec<Option<f64>> },
}

pub fn report(deal: &Deal) -> Result<Report> {
    deal.check()?;
    let m = model(deal);
    // A check that fails is a mistake in the program, so no result is better than this one.
    ensure!(
        m.values.of(m.lines.model_ok) == 1.0,
        "the model does not add up for this deal. Please report it"
    );
    let named = |lines: &[Scalar<_>]| {
        let name = |line: &Scalar<_>| m.graph.lines[line.0].name.clone();
        lines.iter().map(|line| Named { name: name(line), amount: m.values.of(*line) }).collect()
    };
    let first = usize::from(deal.closing_year);
    let lines = &m.lines;
    let mut debt = vec![Balance { name: "Revolver".into(), balance: m.values.row(lines.revolver) }];
    debt.extend(
        lines.debt.iter().map(|(name, line)| Balance { name: name.clone(), balance: m.values.row(*line) }),
    );
    Ok(Report {
        years: (first..=first + deal.years()).collect(),
        irr: m.values.of(lines.irr),
        multiple: m.values.of(lines.multiple),
        price: m.values.of(lines.price),
        equity: m.values.of(lines.equity),
        exit_equity: m.values.of(lines.exit_equity),
        sources: named(&lines.sources),
        uses: named(&lines.uses),
        bridge: named(&lines.bridge),
        debt,
        leverage: m.values.row(lines.leverage),
        // Not a number becomes no value in JSON.
        cover: m.values.row(lines.cover),
        equity_by_year: m.values.row(lines.equity_by_year),
        irr_by_year: m.values.row(lines.irr_by_year),
        short_of_cash: short_of_cash(&m).map(|year| first + year),
        grid: grid(deal),
        sheets: Sheet::ALL.map(|sheet| page(&m, sheet)).into(),
    })
}

/// The first year after the closing in which cash is below the minimum, although the revolver is used up.
fn short_of_cash(m: &Model) -> Option<usize> {
    let missing = |year: &usize| m.values.at(m.lines.shortfall, *year) > m.values.at(m.lines.allowed, 0);
    (1..=m.graph.years).find(missing)
}

fn grid(deal: &Deal) -> Grid {
    let steps = |middle: f64, count: i32| -> Vec<f64> {
        (-count..=count).map(|step| middle + f64::from(step) * 0.5).filter(|x| *x >= 0.0).collect()
    };
    let (prices, turns) = (steps(deal.terms.entry_multiple, 3), steps(deal.turns(), 3));
    let irr = |price: f64, turns: f64| {
        let deal = deal.with(price, turns);
        deal.check().ok()?;
        let m = model(&deal);
        short_of_cash(&m).is_none().then(|| m.values.of(m.lines.irr))
    };
    let irr = turns.iter().map(|t| prices.iter().map(|p| irr(*p, *t)).collect()).collect();
    Grid { prices, turns, irr }
}

fn page(m: &Model, sheet: Sheet) -> Page {
    let rows = m.graph.rows.iter().filter(|(on, _)| *on == sheet);
    let rows = rows.map(|(_, row)| match row {
        Row::Heading(heading) => Shown::Heading { heading: heading.clone() },
        Row::Line(id) => {
            let line = &m.graph.lines[*id];
            let values = m.values.0[*id].clone();
            Shown::Line {
                name: line.name.clone(),
                format: line.format,
                strong: line.strong,
                note: line.note,
                values,
            }
        }
    });
    Page { name: sheet.name(), rows: rows.collect() }
}
