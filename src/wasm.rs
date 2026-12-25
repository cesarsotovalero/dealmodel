//! What the web page calls. Deals and reports travel as JSON.

use crate::{deal::Deal, excel, lbo, report};
use wasm_bindgen::prelude::*;

fn error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

fn read(deal: &str) -> Result<Deal, JsError> {
    let deal: Deal = serde_json::from_str(deal).map_err(error)?;
    deal.check().map_err(error)?;
    Ok(deal)
}

#[wasm_bindgen]
pub fn example() -> Result<String, JsError> {
    let deal = Deal::from_toml(crate::EXAMPLE).map_err(error)?;
    serde_json::to_string(&deal).map_err(error)
}

#[wasm_bindgen]
pub fn report(deal: &str) -> Result<String, JsError> {
    let report = report::report(&read(deal)?).map_err(error)?;
    serde_json::to_string(&report).map_err(error)
}

#[wasm_bindgen]
pub fn workbook(deal: &str) -> Result<Vec<u8>, JsError> {
    let deal = read(deal)?;
    excel::workbook(&deal, &lbo::model(&deal)).map_err(error)
}

/// The deal with another price and another amount of debt, both as multiples of EBITDA.
#[wasm_bindgen]
pub fn with_terms(deal: &str, price: f64, debt: f64) -> Result<String, JsError> {
    let deal: Deal = serde_json::from_str(deal).map_err(error)?;
    serde_json::to_string(&deal.with(price, debt)).map_err(error)
}
