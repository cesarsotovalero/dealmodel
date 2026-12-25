//! LibreOffice calculates the workbooks again, and must reach the same numbers as the engine.

mod common;

use calamine::{Data, Reader, Xlsx, open_workbook};
use dealmodel::{
    EXAMPLE,
    deal::Deal,
    excel::workbook,
    graph::{Row, Sheet},
    lbo::model,
};
use proptest::{prelude::*, strategy::ValueTree, test_runner::TestRunner};
use std::{fs, process::Command};

/// LibreOffice trusts the numbers in a workbook unless this setting says always.
const ALWAYS_CALCULATE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="OOXMLRecalcMode" oor:op="fuse"><value>0</value></prop></item>
</oor:items>"#;

#[test]
#[ignore = "needs LibreOffice"]
fn libreoffice_reaches_the_same_numbers() {
    let folder = tempfile::tempdir().unwrap();
    let path = |name: &str| folder.path().join(name);
    fs::create_dir_all(path("profile/user")).unwrap();
    fs::write(path("profile/user/registrymodifications.xcu"), ALWAYS_CALCULATE).unwrap();

    let mut deals = vec![Deal::from_toml(EXAMPLE).unwrap()];
    let mut runner = TestRunner::deterministic();
    while deals.len() < 40 {
        let deal = common::deals().prop_filter("possible", |d| d.check().is_ok()).new_tree(&mut runner);
        deals.extend(deal.map(|tree| tree.current()));
    }
    let names: Vec<_> = (0..deals.len()).map(|i| format!("{i}.xlsx")).collect();
    for (deal, name) in deals.iter().zip(&names) {
        // The numbers stored in the file are wrong on purpose, so that only a real calculation passes.
        let mut stale = model(deal);
        stale.values.0.iter_mut().flatten().flatten().for_each(|value| *value = -1.0);
        fs::write(path(name), workbook(deal, &stale).unwrap()).unwrap();
    }
    let done = Command::new("soffice")
        .arg(format!("-env:UserInstallation=file://{}", path("profile").display()))
        .args(["--headless", "--convert-to", "xlsx", "--outdir", "calculated"])
        .args(&names)
        .current_dir(folder.path())
        .output()
        .expect("soffice starts");
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));

    let mut compared = 0;
    for (deal, name) in deals.iter().zip(&names) {
        let m = model(deal);
        let mut book: Xlsx<_> = open_workbook(path("calculated").join(name)).unwrap();
        for sheet in Sheet::ALL {
            let cells = book.worksheet_range(&sheet.name()).unwrap();
            let rows = m.graph.rows.iter().filter(|(on, _)| *on == sheet);
            for (row, (_, content)) in (4..).zip(rows) {
                let Row::Line(id) = content else { continue };
                for (column, value) in (1..).zip(&m.values.0[*id]) {
                    let Some(value) = value else { continue };
                    let place =
                        format!("{name} {} {}, column {column}", sheet.name(), m.graph.lines[*id].name);
                    match cells.get_value((row, column)) {
                        Some(Data::Float(found)) => {
                            let allowed = 1e-9 * value.abs().max(deal.company.revenue);
                            assert!(
                                (found - value).abs() <= allowed,
                                "{place}: {found}, and the engine {value}"
                            );
                        }
                        Some(Data::String(text)) => {
                            assert!(text == "n/a" && value.is_nan(), "{place}: {text}")
                        }
                        other => panic!("{place}: {other:?}, and the engine {value}"),
                    }
                    compared += 1;
                }
            }
        }
    }
    println!("{compared} cells in {} workbooks are the same", deals.len());
}
