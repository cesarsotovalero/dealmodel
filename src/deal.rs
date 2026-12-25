//! What a user says about a deal. Everything else is calculated.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// Amounts are in the unit of `currency`, such as millions of kronor. Shares and rates are
/// fractions, so 0.06 is 6%.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deal {
    pub name: String,
    pub currency: String,
    /// The deal closes on the last day of this year.
    pub closing_year: u16,
    pub company: Company,
    pub plan: Plan,
    pub terms: Terms,
    pub tax: Tax,
    pub revolver: Revolver,
    #[serde(default)]
    pub debt: Vec<Tranche>,
}

/// The last twelve months, and the balance sheet on the day of the closing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    pub revenue: f64,
    pub ebitda: f64,
    pub cash: f64,
    pub receivables: f64,
    pub inventories: f64,
    pub fixed_assets: f64,
    pub payables: f64,
    pub debt: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// One value for each year after the closing.
    pub growth: Vec<f64>,
    pub ebitda_margin: Vec<f64>,
    /// Shares of revenue.
    pub depreciation: f64,
    pub capex: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// Enterprise value as a multiple of EBITDA.
    pub entry_multiple: f64,
    pub exit_multiple: f64,
    /// Years after the closing.
    pub exit_year: usize,
    /// Share of the enterprise value.
    pub deal_costs: f64,
    /// Share of the debt that is raised.
    pub financing_costs: f64,
    pub financing_costs_years: usize,
    pub minimum_cash: f64,
    /// Share of the cash left over each year that repays loans early.
    pub sweep: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tax {
    pub rate: f64,
    /// Interest is deductible up to this share of EBITDA.
    pub interest_cap: f64,
}

/// A credit line that is unused at the closing and pays for any shortfall of cash.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revolver {
    pub limit: f64,
    pub rate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Pays interest in cash, is repaid by schedule and takes the cash sweep, in the order of the file.
    Loan,
    /// Pays interest in cash and is repaid at the exit.
    Bond,
    /// Adds its interest to the debt and is repaid at the exit.
    Pik,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tranche {
    pub name: String,
    pub kind: Kind,
    /// Size as a multiple of EBITDA.
    pub turns: f64,
    pub rate: f64,
    /// Share of the original loan that is repaid each year.
    #[serde(default)]
    pub repay: f64,
}

pub const MAX_YEARS: usize = 10;
const MAX_TRANCHES: usize = 8;

impl Deal {
    pub fn from_toml(text: &str) -> Result<Self> {
        let deal: Self = toml::from_str(text)?;
        deal.check()?;
        Ok(deal)
    }

    pub fn years(&self) -> usize {
        self.plan.growth.len()
    }

    /// The debt that is raised, as a multiple of EBITDA.
    pub fn turns(&self) -> f64 {
        self.debt.iter().map(|tranche| tranche.turns).sum()
    }

    /// The same deal with another price and another amount of debt, in the same mix. A deal without
    /// debt gets it as its first tranche.
    pub fn with(&self, entry_multiple: f64, turns: f64) -> Self {
        let mut deal = self.clone();
        deal.terms.entry_multiple = entry_multiple;
        let now = self.turns();
        if now > 0.0 {
            deal.debt.iter_mut().for_each(|tranche| tranche.turns *= turns / now);
        } else if turns > 0.0 {
            match deal.debt.first_mut() {
                Some(tranche) => tranche.turns = turns,
                None => deal.debt.push(Tranche {
                    name: "Term loan".into(),
                    kind: Kind::Loan,
                    turns,
                    rate: 0.07,
                    repay: 0.0,
                }),
            }
        }
        deal
    }

    pub fn check(&self) -> Result<()> {
        let years = self.years();
        ensure!((1..=MAX_YEARS).contains(&years), "the plan needs growth for 1 to {MAX_YEARS} years");
        let margins = self.plan.ebitda_margin.len();
        ensure!(margins == years, "the plan has growth for {years} years and an EBITDA margin for {margins}");
        ensure!((1900..=2200).contains(&self.closing_year), "the closing must be in a year such as 2026");

        let (c, t) = (&self.company, &self.terms);
        number("the revenue", c.revenue, 0.001..=MAX)?;
        number("the EBITDA", c.ebitda, 0.001..=c.revenue)?;
        for (name, amount) in [
            ("the cash of the company", c.cash),
            ("the receivables", c.receivables),
            ("the inventories", c.inventories),
            ("the fixed assets", c.fixed_assets),
            ("the payables", c.payables),
            ("the existing debt", c.debt),
            ("the minimum cash", t.minimum_cash),
            ("the limit of the revolver", self.revolver.limit),
        ] {
            number(name, amount, 0.0..=MAX)?;
        }

        for (growth, margin) in self.plan.growth.iter().zip(&self.plan.ebitda_margin) {
            share("the revenue growth", *growth, -0.9..=5.0)?;
            share("the EBITDA margin", *margin, 0.001..=1.0)?;
        }
        share("the depreciation", self.plan.depreciation, 0.0..=1.0)?;
        share("the capital expenditure", self.plan.capex, 0.0..=1.0)?;

        number("the price", t.entry_multiple, 0.1..=100.0)?;
        number("the exit multiple", t.exit_multiple, 0.0..=100.0)?;
        ensure!(
            (1..=years).contains(&t.exit_year),
            "the exit must be after 1 to {years} years, as in the plan"
        );
        share("the share for deal costs", t.deal_costs, 0.0..=0.5)?;
        share("the share for financing costs", t.financing_costs, 0.0..=0.5)?;
        ensure!((1..=30).contains(&t.financing_costs_years), "financing costs are spread over 1 to 30 years");
        share("the cash sweep", t.sweep, 0.0..=1.0)?;
        share("the tax rate", self.tax.rate, 0.0..=0.9)?;
        share("the deductible interest", self.tax.interest_cap, 0.0..=1.0)?;
        share("the interest of the revolver", self.revolver.rate, RATES)?;

        ensure!(self.debt.len() <= MAX_TRANCHES, "a deal can have up to {MAX_TRANCHES} tranches of debt");
        for tranche in &self.debt {
            let name = &tranche.name;
            ensure!(!name.trim().is_empty(), "every tranche of debt needs a name");
            number(&format!("the size of {name}"), tranche.turns, 0.0..=100.0)?;
            share(&format!("the interest of {name}"), tranche.rate, RATES)?;
            share(&format!("the yearly repayment of {name}"), tranche.repay, 0.0..=1.0)?;
            ensure!(
                tranche.kind == Kind::Loan || tranche.repay == 0.0,
                "{name} is repaid at the exit, so it can't have a yearly repayment"
            );
        }

        let price = c.ebitda * t.entry_multiple;
        ensure!(
            price > c.debt - c.cash,
            "the price of {price:.1} does not cover the net debt of the company"
        );
        ensure!(
            self.equity() > 0.0,
            "the debt pays for the whole deal, so there is no equity to earn a return on. Lower the debt"
        );
        Ok(())
    }

    /// What the owner pays in. The model calculates it again, line by line.
    fn equity(&self) -> f64 {
        let (c, t) = (&self.company, &self.terms);
        let price = c.ebitda * t.entry_multiple;
        price * (1.0 + t.deal_costs) + t.minimum_cash - c.ebitda * self.turns() * (1.0 - t.financing_costs)
    }
}

const MAX: f64 = 1e12;
/// The interest settles within the passes of the model for any rate up to here.
const RATES: RangeInclusive<f64> = 0.0..=0.25;

/// Not a number is outside every range.
fn number(name: &str, value: f64, range: RangeInclusive<f64>) -> Result<()> {
    let (low, high) = (range.start(), range.end());
    ensure!(range.contains(&value), "{name} is {value}, and must be from {low} to {high}");
    Ok(())
}

fn share(name: &str, value: f64, range: RangeInclusive<f64>) -> Result<()> {
    let percent = |share: f64| (share * 1e6).round() / 1e4;
    let (low, high) = (percent(*range.start()), percent(*range.end()));
    ensure!(range.contains(&value), "{name} is {}%, and must be from {low}% to {high}%", percent(value));
    Ok(())
}
