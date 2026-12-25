//! Buyout models as tested code, with export to Excel.
//!
//! ```
//! let deal = dealmodel::deal::Deal::from_toml(dealmodel::EXAMPLE)?;
//! let report = dealmodel::report::report(&deal)?;
//! assert!(report.irr > 0.15);
//! # anyhow::Ok(())
//! ```

pub mod deal;
pub mod excel;
pub mod graph;
pub mod lbo;
pub mod report;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// A made-up deal to start from.
pub const EXAMPLE: &str = include_str!("../examples/nordic-industrial.toml");
