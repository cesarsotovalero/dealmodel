//! Made-up deals of every kind, also ones that go wrong.

use dealmodel::deal::{Company, Deal, Kind, Plan, Revolver, Tax, Terms, Tranche};
use proptest::{collection::vec, prelude::*};

fn tranche() -> impl Strategy<Value = Tranche> {
    let kind = prop_oneof![3 => Just(Kind::Loan), 1 => Just(Kind::Bond), 1 => Just(Kind::Pik)];
    (kind, 0.0..4.0, 0.0..=0.25, 0.0..0.4).prop_map(|(kind, turns, rate, repay)| Tranche {
        name: "Tranche".into(),
        kind,
        turns,
        rate,
        repay: if kind == Kind::Loan { repay } else { 0.0 },
    })
}

prop_compose! {
    fn company()(
        revenue in 10.0..50_000.0,
        margin in 0.02..0.6,
        parts in [0.0..0.2, 0.0..0.3, 0.0..0.3, 0.0..2.0, 0.0..0.3, 0.0..0.5],
    ) -> Company {
        let [cash, receivables, inventories, fixed_assets, payables, debt] = parts.map(|share| share * revenue);
        Company { revenue, ebitda: revenue * margin, cash, receivables, inventories, fixed_assets, payables, debt }
    }
}

prop_compose! {
    pub fn deals()(
        company in company(),
        plan in vec((-0.4..0.5, 0.01..0.7), 1..=10),
        (depreciation, capex) in (0.0..0.2, 0.0..0.2),
        (entry_multiple, exit_multiple) in (2.0..20.0, 0.0..20.0),
        exit in any::<prop::sample::Index>(),
        (deal_costs, financing_costs, financing_costs_years) in (0.0..0.1, 0.0..0.1, 1_usize..12),
        minimum_cash in 0.0..0.1,
        sweep in prop_oneof![Just(1.0), Just(0.0), 0.0..1.0],
        (tax, interest_cap) in (0.0..0.5, prop_oneof![Just(0.3), 0.0..=1.0]),
        (limit, revolver_rate) in (0.0..0.3, 0.0..=0.25),
        debt in vec(tranche(), 0..5),
    ) -> Deal {
        let years = plan.len();
        let (growth, ebitda_margin) = plan.into_iter().unzip();
        let revenue = company.revenue;
        Deal {
            name: "Generated".into(),
            currency: "SEK million".into(),
            closing_year: 2026,
            company,
            plan: Plan { growth, ebitda_margin, depreciation, capex },
            terms: Terms {
                entry_multiple,
                exit_multiple,
                exit_year: exit.index(years) + 1,
                deal_costs,
                financing_costs,
                financing_costs_years,
                minimum_cash: minimum_cash * revenue,
                sweep,
            },
            tax: Tax { rate: tax, interest_cap },
            revolver: Revolver { limit: limit * revenue, rate: revolver_rate },
            debt,
        }
    }
}

prop_compose! {
    /// Deals at the far ends of what the input checks allow, sensible or not.
    pub fn extreme_deals()(
        deal in deals(),
        plan in vec((-0.9..=5.0, 0.001..=1.0), 1..=10),
        (depreciation, capex) in (0.0..=1.0, 0.0..=1.0),
        (entry_multiple, exit_multiple) in (0.1..=100.0, 0.0..=100.0),
        tax in 0.0..=0.9,
        turns in 0.0..=60.0,
        unit in prop_oneof![Just(1e-3), Just(1.0), Just(1e6)],
    ) -> Deal {
        let mut deal = deal.with(entry_multiple, turns);
        (deal.plan.growth, deal.plan.ebitda_margin) = plan.into_iter().unzip();
        (deal.plan.depreciation, deal.plan.capex) = (depreciation, capex);
        deal.terms.exit_multiple = exit_multiple;
        deal.terms.exit_year = deal.terms.exit_year.min(deal.years());
        deal.tax.rate = tax;
        let c = &mut deal.company;
        for amount in [
            &mut c.revenue, &mut c.ebitda, &mut c.cash, &mut c.receivables, &mut c.inventories, &mut c.fixed_assets,
            &mut c.payables, &mut c.debt, &mut deal.terms.minimum_cash, &mut deal.revolver.limit,
        ] {
            *amount *= unit;
        }
        deal
    }
}
