use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use dealmodel::{
    EXAMPLE,
    deal::Deal,
    excel, lbo,
    report::{Named, Report, report},
};
use std::{fs, path::PathBuf};

/// Buyout models as tested code, with export to Excel.
#[derive(Parser)]
#[command(version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print an example deal, to save and change
    Example,
    /// Calculate a deal and print the result
    Run {
        deal: PathBuf,
        /// Print everything as JSON
        #[arg(long)]
        json: bool,
    },
    /// Write a deal to an Excel workbook with working formulas
    Excel {
        deal: PathBuf,
        /// The workbook to write. By default, next to the deal
        #[arg(long)]
        to: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    match Arguments::parse().command {
        Command::Example => print!("{EXAMPLE}"),
        Command::Run { deal, json } => {
            let deal = read(&deal)?;
            let report = report(&deal)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print(&deal, &report);
            }
        }
        Command::Excel { deal: path, to } => {
            let deal = read(&path)?;
            report(&deal)?; // refuses a model that does not add up
            let to = to.unwrap_or_else(|| path.with_extension("xlsx"));
            let workbook = excel::workbook(&deal, &lbo::model(&deal))?;
            fs::write(&to, workbook).with_context(|| format!("can't write {}", to.display()))?;
            println!("Wrote {}", to.display());
        }
    }
    Ok(())
}

fn read(path: &PathBuf) -> Result<Deal> {
    let text = fs::read_to_string(path).with_context(|| format!("can't read {}", path.display()))?;
    Deal::from_toml(&text).with_context(|| format!("{} is not a complete deal", path.display()))
}

fn print(deal: &Deal, r: &Report) {
    println!("{}, amounts in {}\n", deal.name, deal.currency);
    let exit = r.years[deal.terms.exit_year];
    println!("Yearly return (IRR)      {:>10.1}%", r.irr * 100.0);
    println!("Money back / money in    {:>10.2}x", r.multiple);
    println!("Equity paid in, {}     {:>10.1}", r.years[0], r.equity);
    println!("Equity at the exit, {exit} {:>10.1}", r.exit_equity);
    table("Sources", &r.sources);
    table("Uses", &r.uses);
    table("Where the gain comes from", &r.bridge);

    println!("\nReturn by price (across) and debt (down), as multiples of EBITDA.");
    println!("A dash is a deal that is all debt or runs out of cash.\n");
    print!("{:>8}", "");
    r.grid.prices.iter().for_each(|price| print!("{price:>8.1}"));
    println!();
    for (turns, row) in r.grid.turns.iter().zip(&r.grid.irr) {
        print!("{turns:>8.1}");
        for irr in row {
            print!("{:>8}", irr.map_or("-".into(), |irr| format!("{:.1}%", irr * 100.0)));
        }
        println!();
    }
    if let Some(year) = r.short_of_cash {
        println!("\nThe company runs out of cash in {year}: the revolver does not cover the shortfall.");
    }
}

fn table(title: &str, rows: &[Named]) {
    println!("\n{title}");
    rows.iter().for_each(|row| println!("  {:<30}{:>10.1}", row.name, row.amount));
    println!("  {:<30}{:>10.1}", "Total", rows.iter().map(|row| row.amount).sum::<f64>());
}
