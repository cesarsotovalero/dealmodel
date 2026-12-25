//! Writes a model to Excel. Every calculated cell is a formula, next to the value it had here.

use crate::{
    deal::Deal,
    graph::{Expr, Format, Graph, Line, Op, Row, Sheet},
    lbo::Model,
};
use rust_xlsxwriter::{self as xlsx, Color, FormatBorder, Workbook, Worksheet, XlsxError};

/// Rows above the first line: the name of the deal, the unit, an empty row and the years.
const TOP: u32 = 4;
const INPUT_BLUE: u32 = 0x1F_4FD8;

/// The place of each line in the workbook.
struct Layout<'a> {
    graph: &'a Graph,
    rows: Vec<u32>,
}

pub fn workbook(deal: &Deal, model: &Model) -> Result<Vec<u8>, XlsxError> {
    let graph = &model.graph;
    let layout = Layout::new(graph);
    let mut book = Workbook::new();
    for sheet in Sheet::ALL {
        let page = book.add_worksheet().set_name(sheet.name())?;
        let lines = || graph.lines.iter().filter(|line| line.sheet == sheet);
        let by_year = lines().any(|line| !line.scalar);
        top(page, deal, &layout, sheet, by_year)?;

        let heading = xlsx::Format::new().set_bold().set_border_bottom(FormatBorder::Thin);
        let columns = if by_year { graph.years as u16 + 1 } else { 1 };
        let rows = graph.rows.iter().filter(|(on, _)| *on == sheet).map(|(_, row)| row);
        for (row, content) in (TOP..).zip(rows) {
            match content {
                Row::Heading(text) => {
                    page.set_row_height(row, 26)?;
                    page.write_with_format(row, 0, text, &heading)?;
                    for column in 1..=columns {
                        page.write_blank(row, column, &heading)?;
                    }
                }
                Row::Line(id) => write_line(page, &layout, *id, row, &model.values.0[*id])?,
            }
        }
    }
    book.save_to_buffer()
}

fn top(
    page: &mut Worksheet,
    deal: &Deal,
    layout: &Layout,
    sheet: Sheet,
    by_year: bool,
) -> Result<(), XlsxError> {
    page.write_with_format(0, 0, &deal.name, &xlsx::Format::new().set_bold().set_font_size(14))?;
    page.write(1, 0, format!("{}, amounts in {}", sheet.name(), deal.currency))?;
    page.set_column_width(0, 48)?;
    page.set_column_range_width(1, layout.graph.years as u16 + 1, 12)?;
    page.set_screen_gridlines(false).set_landscape().set_print_fit_to_pages(1, 1);
    if sheet == Sheet::Inputs {
        let blue = xlsx::Format::new().set_font_color(Color::RGB(INPUT_BLUE));
        page.write_with_format(
            2,
            0,
            "Blue numbers are assumptions. Change them, and the rest follows.",
            &blue,
        )?;
    }
    if by_year {
        page.set_freeze_panes(TOP, 1)?;
        let format = xlsx::Format::new().set_bold().set_num_format("0");
        let first = layout.cell(layout.graph.closing_year, 0, sheet);
        let year = layout.graph.lines[layout.graph.closing_year].cells[0].as_deref();
        let Some(Expr::Number(year)) = year else { unreachable!("the closing year is an input") };
        for after in 0..=layout.graph.years as u16 {
            let formula = xlsx::Formula::new(format!("={first}+{after}"));
            let result = (year + f64::from(after)).to_string();
            page.write_with_format(TOP - 1, after + 1, formula.set_result(result), &format)?;
        }
    }
    Ok(())
}

fn write_line(
    page: &mut Worksheet,
    layout: &Layout,
    id: usize,
    row: u32,
    values: &[Option<f64>],
) -> Result<(), XlsxError> {
    let line = &layout.graph.lines[id];
    let name = xlsx::Format::new();
    page.write_with_format(row, 0, &line.name, &if line.strong { name.set_bold() } else { name })?;
    let format = cell_format(line);
    for ((column, cell), value) in (1..).zip(&line.cells).zip(values) {
        let (Some(expr), Some(value)) = (cell, value) else { continue };
        if let (true, Expr::Number(number)) = (line.input, &**expr) {
            page.write_with_format(row, column, *number, &format)?;
            continue;
        }
        let formula = xlsx::Formula::new(format!("={}", layout.formula(expr, line.sheet)));
        let result = if value.is_nan() { "n/a".into() } else { value.to_string() };
        page.write_with_format(row, column, formula.set_result(result), &format)?;
    }
    if !line.note.is_empty() {
        let quiet = xlsx::Format::new().set_font_color(Color::Gray).set_indent(1);
        page.write_with_format(row, line.cells.len() as u16 + 1, line.note, &quiet)?;
    }
    Ok(())
}

fn cell_format(line: &Line) -> xlsx::Format {
    let format = xlsx::Format::new().set_align(xlsx::FormatAlign::Right).set_num_format(match line.format {
        Format::Amount => "#,##0.0",
        Format::Percent => "0.0%",
        Format::Multiple => "0.00\"x\"",
        Format::Year => "0",
        Format::Check => "[=1]\"Yes\";\"No\"",
    });
    let format = if line.strong { format.set_bold() } else { format };
    if line.input { format.set_font_color(Color::RGB(INPUT_BLUE)) } else { format }
}

/// How tightly the outermost part of a formula holds together.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Binding {
    Sum,
    Product,
    Power,
    Whole,
}

impl<'a> Layout<'a> {
    fn new(graph: &'a Graph) -> Self {
        let mut rows = vec![0; graph.lines.len()];
        for sheet in Sheet::ALL {
            let on_sheet = graph.rows.iter().filter(|(on, _)| *on == sheet);
            for (row, (_, content)) in (TOP..).zip(on_sheet) {
                if let Row::Line(id) = content {
                    rows[*id] = row;
                }
            }
        }
        Self { graph, rows }
    }

    /// The address of a cell, as written on the given sheet. Lines with one value have a fixed address.
    fn cell(&self, line: usize, year: usize, from: Sheet) -> String {
        let (sheet, scalar) = (self.graph.lines[line].sheet, self.graph.lines[line].scalar);
        let column = char::from(b'B' + year as u8);
        let row = self.rows[line] + 1;
        let prefix = if sheet == from { String::new() } else { format!("{}!", sheet.name()) };
        if scalar { format!("{prefix}${column}${row}") } else { format!("{prefix}{column}{row}") }
    }

    fn range(&self, line: usize, from: Sheet) -> String {
        let last = char::from(b'B' + self.graph.years as u8);
        let row = self.rows[line] + 1;
        let sheet = self.graph.lines[line].sheet;
        let prefix = if sheet == from { String::new() } else { format!("{}!", sheet.name()) };
        format!("{prefix}$B${row}:${last}${row}")
    }

    fn formula(&self, expr: &Expr, on: Sheet) -> String {
        self.write(expr, on).0
    }

    fn write(&self, expr: &Expr, on: Sheet) -> (String, Binding) {
        let inside = |expr: &Expr| self.formula(expr, on);
        let at_least = |expr: &Expr, needed: Binding| {
            let (text, binding) = self.write(expr, on);
            if binding < needed { format!("({text})") } else { text }
        };
        let whole = |text: String| (text, Binding::Whole);
        match expr {
            Expr::Number(number) => whole(number.to_string()),
            Expr::Cell { line, year } => whole(self.cell(*line, *year, on)),
            Expr::Pick { line, year } => {
                whole(format!("INDEX({},1,{}+1)", self.range(*line, on), inside(year)))
            }
            Expr::Lowest { line } => whole(format!("MIN({})", self.range(*line, on))),
            // A sign binds like a sum, so that it never follows another operator without brackets.
            Expr::Neg(a) => (format!("-{}", at_least(a, Binding::Product)), Binding::Sum),
            Expr::Binary(op, a, b) => {
                let (sign, left, right, binding) = match op {
                    Op::Add => ("+", Binding::Sum, Binding::Product, Binding::Sum),
                    Op::Sub => ("-", Binding::Sum, Binding::Product, Binding::Sum),
                    Op::Mul => ("*", Binding::Product, Binding::Power, Binding::Product),
                    Op::Div => ("/", Binding::Product, Binding::Power, Binding::Product),
                    Op::Pow => ("^", Binding::Whole, Binding::Whole, Binding::Power),
                };
                (format!("{}{sign}{}", at_least(a, left), at_least(b, right)), binding)
            }
            Expr::Min(a, b) => whole(format!("MIN({},{})", inside(a), inside(b))),
            Expr::Max(a, b) => whole(format!("MAX({},{})", inside(a), inside(b))),
            Expr::Abs(a) => whole(format!("ABS({})", inside(a))),
            Expr::Share(a, b) => {
                let (a, b) = (at_least(a, Binding::Product), at_least(b, Binding::Power));
                whole(format!("IF({b}=0,\"n/a\",{a}/{b})"))
            }
            Expr::AtMost(a, b) => whole(format!("IF({}<={},1,0)", inside(a), inside(b))),
        }
    }
}
