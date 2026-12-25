//! A model as a graph of formulas. The same formulas are calculated here and written to Excel.
//!
//! Every formula has a unit. An amount can be added to an amount and multiplied by a ratio, and
//! adding an amount to a percentage does not compile.

use std::{
    cell::RefCell,
    marker::PhantomData,
    ops::{Add, Div, Mul, Neg, Sub},
    rc::Rc,
};

#[derive(Clone, Copy, Debug)]
pub struct Money;
/// Percentages, multiples, years and other plain numbers.
#[derive(Clone, Copy, Debug)]
pub struct Ratio;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sheet {
    Summary,
    Inputs,
    Closing,
    Statements,
    Debt,
    Interest,
    Returns,
    Checks,
}

impl Sheet {
    pub const ALL: [Self; 8] = [
        Self::Summary,
        Self::Inputs,
        Self::Closing,
        Self::Statements,
        Self::Debt,
        Self::Interest,
        Self::Returns,
        Self::Checks,
    ];

    pub fn name(self) -> String {
        format!("{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Amount,
    Percent,
    Multiple,
    Year,
    /// 1 when a check passes and 0 when it fails.
    Check,
}

#[derive(Debug)]
pub enum Expr {
    Number(f64),
    Cell {
        line: usize,
        year: usize,
    },
    /// The cell of a line in the year that a formula gives.
    Pick {
        line: usize,
        year: Rc<Expr>,
    },
    /// The lowest value of a line.
    Lowest {
        line: usize,
    },
    Neg(Rc<Expr>),
    Binary(Op, Rc<Expr>, Rc<Expr>),
    Min(Rc<Expr>, Rc<Expr>),
    Max(Rc<Expr>, Rc<Expr>),
    Abs(Rc<Expr>),
    /// Division that has no answer when the divisor is zero.
    Share(Rc<Expr>, Rc<Expr>),
    /// 1 when the first is not larger than the second, otherwise 0.
    AtMost(Rc<Expr>, Rc<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

/// A formula with a unit.
#[derive(Debug)]
pub struct Formula<U>(Rc<Expr>, PhantomData<U>);

impl<U> Clone for Formula<U> {
    fn clone(&self) -> Self {
        of(self.0.clone())
    }
}

fn of<U>(expr: Rc<Expr>) -> Formula<U> {
    Formula(expr, PhantomData)
}

fn new<U>(expr: Expr) -> Formula<U> {
    of(Rc::new(expr))
}

/// A line of a sheet with a value for each year. Year 0 is the closing of the deal.
#[derive(Clone, Copy, Debug)]
pub struct Series<U>(pub usize, PhantomData<U>);

/// A line of a sheet with one value.
#[derive(Clone, Copy, Debug)]
pub struct Scalar<U>(pub usize, PhantomData<U>);

impl<U> Series<U> {
    pub fn at(self, year: usize) -> Formula<U> {
        new(Expr::Cell { line: self.0, year })
    }

    pub fn pick(self, year: Scalar<Ratio>) -> Formula<U> {
        new(Expr::Pick { line: self.0, year: Formula::from(year).0 })
    }

    pub fn lowest(self) -> Formula<U> {
        new(Expr::Lowest { line: self.0 })
    }
}

impl<U> From<Scalar<U>> for Formula<U> {
    fn from(scalar: Scalar<U>) -> Self {
        new(Expr::Cell { line: scalar.0, year: 0 })
    }
}

impl From<f64> for Formula<Ratio> {
    fn from(number: f64) -> Self {
        new(Expr::Number(number))
    }
}

/// Zero has every unit.
pub fn zero<U>() -> Formula<U> {
    new(Expr::Number(0.0))
}

impl<U> Formula<U> {
    fn binary<V, W>(self, op: Op, other: Formula<V>) -> Formula<W> {
        // a + (-b) reads better as a - b, and is the same number.
        match (op, &*other.0) {
            (Op::Add, Expr::Neg(inner)) => new(Expr::Binary(Op::Sub, self.0, inner.clone())),
            (Op::Sub, Expr::Neg(inner)) => new(Expr::Binary(Op::Add, self.0, inner.clone())),
            _ => new(Expr::Binary(op, self.0, other.0)),
        }
    }

    pub fn min(self, other: impl Into<Self>) -> Self {
        new(Expr::Min(self.0, other.into().0))
    }

    pub fn max(self, other: impl Into<Self>) -> Self {
        new(Expr::Max(self.0, other.into().0))
    }

    pub fn abs(self) -> Self {
        new(Expr::Abs(self.0))
    }

    pub fn at_most(self, other: impl Into<Self>) -> Formula<Ratio> {
        new(Expr::AtMost(self.0, other.into().0))
    }
}

impl Formula<Money> {
    /// The ratio to another amount, or no value when that amount is zero.
    pub fn share_of(self, other: impl Into<Self>) -> Formula<Ratio> {
        new(Expr::Share(self.0, other.into().0))
    }
}

impl Formula<Ratio> {
    pub fn pow(self, exponent: impl Into<Self>) -> Self {
        self.binary(Op::Pow, exponent.into())
    }
}

/// The sum of formulas, and zero when there are none.
pub fn total<U>(formulas: impl IntoIterator<Item = Formula<U>>) -> Formula<U> {
    formulas.into_iter().reduce(|a, b| a + b).unwrap_or_else(zero)
}

impl<U> Neg for Formula<U> {
    type Output = Self;
    fn neg(self) -> Self {
        new(Expr::Neg(self.0))
    }
}

macro_rules! operators {
    ($($left:ident $right:ident),*) => {$(
        impl<U> Add<$right<U>> for $left<U> {
            type Output = Formula<U>;
            fn add(self, other: $right<U>) -> Formula<U> {
                Formula::from(self).binary(Op::Add, Formula::from(other))
            }
        }
        impl<U> Sub<$right<U>> for $left<U> {
            type Output = Formula<U>;
            fn sub(self, other: $right<U>) -> Formula<U> {
                Formula::from(self).binary(Op::Sub, Formula::from(other))
            }
        }
        impl<U> Mul<$right<Ratio>> for $left<U> {
            type Output = Formula<U>;
            fn mul(self, other: $right<Ratio>) -> Formula<U> {
                Formula::from(self).binary(Op::Mul, Formula::from(other))
            }
        }
        impl<U> Div<$right<Ratio>> for $left<U> {
            type Output = Formula<U>;
            fn div(self, other: $right<Ratio>) -> Formula<U> {
                Formula::from(self).binary(Op::Div, Formula::from(other))
            }
        }
        impl Div<$right<Money>> for $left<Money> {
            type Output = Formula<Ratio>;
            fn div(self, other: $right<Money>) -> Formula<Ratio> {
                Formula::from(self).binary(Op::Div, Formula::from(other))
            }
        }
    )*};
}
operators!(Formula Formula, Formula Scalar, Scalar Formula, Scalar Scalar);

/// Plain numbers are ratios.
macro_rules! operators_with_numbers {
    ($($left:ident),*) => {$(
        impl Add<f64> for $left<Ratio> {
            type Output = Formula<Ratio>;
            fn add(self, other: f64) -> Formula<Ratio> {
                Formula::from(self).binary(Op::Add, Formula::<Ratio>::from(other))
            }
        }
        impl Sub<f64> for $left<Ratio> {
            type Output = Formula<Ratio>;
            fn sub(self, other: f64) -> Formula<Ratio> {
                Formula::from(self).binary(Op::Sub, Formula::<Ratio>::from(other))
            }
        }
        impl<U> Mul<f64> for $left<U> {
            type Output = Formula<U>;
            fn mul(self, other: f64) -> Formula<U> {
                Formula::from(self).binary(Op::Mul, Formula::<Ratio>::from(other))
            }
        }
        impl<U> Div<f64> for $left<U> {
            type Output = Formula<U>;
            fn div(self, other: f64) -> Formula<U> {
                Formula::from(self).binary(Op::Div, Formula::<Ratio>::from(other))
            }
        }
    )*};
}
operators_with_numbers!(Formula, Scalar);

pub struct Line {
    pub name: String,
    pub sheet: Sheet,
    pub format: Format,
    /// An assumption of the user, and not a calculation.
    pub input: bool,
    pub scalar: bool,
    /// A result that stands out from the lines that lead to it.
    pub strong: bool,
    pub note: &'static str,
    pub cells: Vec<Option<Rc<Expr>>>,
}

pub enum Row {
    Heading(String),
    Line(usize),
}

pub struct Graph {
    /// Years after the closing.
    pub years: usize,
    pub lines: Vec<Line>,
    pub rows: Vec<(Sheet, Row)>,
    /// The line with the calendar year of year 0.
    pub closing_year: usize,
    sheet: Sheet,
}

impl Graph {
    pub fn new(years: usize) -> Self {
        Self { years, lines: vec![], rows: vec![], closing_year: 0, sheet: Sheet::Inputs }
    }

    /// The sheet that gets the next lines.
    pub fn open(&mut self, sheet: Sheet) {
        self.sheet = sheet;
    }

    pub fn heading(&mut self, text: &str) {
        self.rows.push((self.sheet, Row::Heading(text.into())));
    }

    fn push(&mut self, name: String, format: Format, scalar: bool) -> usize {
        let cells = if scalar { 1 } else { self.years + 1 };
        self.lines.push(Line {
            name,
            sheet: self.sheet,
            format,
            input: false,
            scalar,
            strong: false,
            note: "",
            cells: vec![None; cells],
        });
        let line = self.lines.len() - 1;
        self.rows.push((self.sheet, Row::Line(line)));
        line
    }

    /// A line that is empty until each year is set, so that lines can stand in the order of a report.
    pub fn series<U>(&mut self, name: impl Into<String>, format: Format) -> Series<U> {
        Series(self.push(name.into(), format, false), PhantomData)
    }

    pub fn set<U>(&mut self, series: Series<U>, year: usize, formula: Formula<U>) {
        let cell = &mut self.lines[series.0].cells[year];
        assert!(cell.is_none(), "a formula is set twice");
        *cell = Some(formula.0);
    }

    pub fn scalar<U>(
        &mut self,
        name: impl Into<String>,
        format: Format,
        value: impl Into<Formula<U>>,
    ) -> Scalar<U> {
        let line = self.push(name.into(), format, true);
        self.lines[line].cells[0] = Some(value.into().0);
        Scalar(line, PhantomData)
    }

    pub fn input<U>(&mut self, name: impl Into<String>, format: Format, value: f64) -> Scalar<U> {
        let line = self.push(name.into(), format, true);
        self.lines[line].cells[0] = Some(Rc::new(Expr::Number(value)));
        self.lines[line].input = true;
        Scalar(line, PhantomData)
    }

    /// An assumption for each year after the closing.
    pub fn input_series<U>(&mut self, name: &str, format: Format, values: &[f64]) -> Series<U> {
        let line = self.push(name.into(), format, false);
        for (year, value) in (1..).zip(values) {
            self.lines[line].cells[year] = Some(Rc::new(Expr::Number(*value)));
        }
        self.lines[line].input = true;
        Series(line, PhantomData)
    }

    /// Explains the line that was added last.
    pub fn note(&mut self, note: &'static str) {
        self.lines.last_mut().expect("a line").note = note;
    }

    /// Makes the line that was added last stand out.
    pub fn strong(&mut self) {
        self.lines.last_mut().expect("a line").strong = true;
    }

    /// Calculates every cell, each after the cells that it needs.
    pub fn solve(&self) -> Values {
        let cells = self.lines.iter().map(|line| vec![State::Todo; line.cells.len()]).collect();
        let solver = Solver { graph: self, cells: RefCell::new(cells) };
        Values(
            self.lines
                .iter()
                .enumerate()
                .map(|(line, l)| {
                    (0..l.cells.len())
                        .map(|year| l.cells[year].as_ref().map(|_| solver.cell(line, year)))
                        .collect()
                })
                .collect(),
        )
    }
}

/// The value of each cell, by line and year. Empty cells have none.
pub struct Values(pub Vec<Vec<Option<f64>>>);

impl Values {
    pub fn at<U>(&self, series: Series<U>, year: usize) -> f64 {
        self.0[series.0][year].expect("the cell has a formula")
    }

    pub fn of<U>(&self, scalar: Scalar<U>) -> f64 {
        self.0[scalar.0][0].expect("the cell has a formula")
    }

    pub fn row<U>(&self, series: Series<U>) -> Vec<Option<f64>> {
        self.0[series.0].clone()
    }
}

#[derive(Clone, Copy)]
enum State {
    Todo,
    Busy,
    Done(f64),
}

struct Solver<'a> {
    graph: &'a Graph,
    cells: RefCell<Vec<Vec<State>>>,
}

impl Solver<'_> {
    fn cell(&self, line: usize, year: usize) -> f64 {
        let state = self.cells.borrow()[line][year];
        match state {
            State::Done(value) => value,
            State::Busy => panic!("{} in year {year} depends on itself", self.graph.lines[line].name),
            State::Todo => {
                self.cells.borrow_mut()[line][year] = State::Busy;
                let expr = self.graph.lines[line].cells[year].as_ref();
                let expr =
                    expr.unwrap_or_else(|| panic!("{} has no year {year}", self.graph.lines[line].name));
                let value = self.value(expr) + 0.0; // turns -0 into 0
                self.cells.borrow_mut()[line][year] = State::Done(value);
                value
            }
        }
    }

    fn value(&self, expr: &Expr) -> f64 {
        match expr {
            Expr::Number(number) => *number,
            Expr::Cell { line, year } => self.cell(*line, *year),
            Expr::Pick { line, year } => self.cell(*line, self.value(year) as usize),
            Expr::Lowest { line } => {
                let cells = &self.graph.lines[*line].cells;
                let filled = (0..cells.len()).filter(|year| cells[*year].is_some());
                filled.map(|year| self.cell(*line, year)).fold(f64::INFINITY, f64::min)
            }
            Expr::Neg(a) => -self.value(a),
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.value(a), self.value(b));
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div => a / b,
                    Op::Pow => a.powf(b),
                }
            }
            Expr::Min(a, b) => self.value(a).min(self.value(b)),
            Expr::Max(a, b) => self.value(a).max(self.value(b)),
            Expr::Abs(a) => self.value(a).abs(),
            Expr::Share(a, b) => match self.value(b) {
                0.0 => f64::NAN,
                b => self.value(a) / b,
            },
            Expr::AtMost(a, b) => f64::from(u8::from(self.value(a) <= self.value(b))),
        }
    }
}
