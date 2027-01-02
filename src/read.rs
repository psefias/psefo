//! What a table, a dossier and a figure of a book show, read from the frozen rows by the core. No verdict is given here.
use crate::model::*;
use crate::rows::{Row, exact, matches, text};
use crate::value::{Exact, Interval, Rat};
use indexmap::IndexMap;
use psefo_core::eval::{Evaluator, Found, Member, Members, NOT_A_NUMBER};
use serde::Serialize;
use serde_json::Value as Json;
use std::collections::BTreeSet;

/// Exact five-number summary for a box plot group (`as box`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BoxStats {
    pub min: String,
    pub q1: String,
    pub median: String,
    pub q3: String,
    pub max: String,
    pub count: usize,
}
/// A cell as it is read: digits with a decimal point, for each language to write in its own way.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Cell {
    Number(String),
    Words(String),
    Missing(String),
    Box(BoxStats),
    /// A claim of the psefo, printed as the text prints it.
    Claim(String),
    /// Words in each language, with the slots of a text.
    Said(Names),
}
const NO_ONE_VALUE: &str = "no one number has the decimals that the column asks for";
impl Cell {
    /// Why a cell prints empty although the data have a value for it: the reader loses it. A cell that the data leave empty is
    /// not one of these.
    pub fn lost(&self) -> Option<&str> {
        match self {
            Self::Missing(why) if why.ends_with(NOT_A_NUMBER) || why.ends_with(NO_ONE_VALUE) => Some(why),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TableRow {
    pub key: String,
    pub name: String,
    pub cells: Vec<Cell>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub total: bool,
}
/// One entity profile instantiated from a `dossier` block.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DossierItem {
    pub key: String,
    pub name: String,
    pub fields: Vec<Cell>,
    /// The median of the entities of the dossier, for each field that has it beside; none for the others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Option<Cell>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Vec<Point>>,
}
/// A point of a figure: the words of its columns as the data have them, and its value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Point {
    /// Which measure it is of, in a figure that shows several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
    pub value: Cell,
}
/// What the core measures, for the blocks of a book that show more than one value.
pub struct Shows<'e, 'a>(&'e Evaluator<'a>);
impl<'a> std::ops::Deref for Shows<'_, 'a> {
    type Target = Evaluator<'a>;
    fn deref(&self) -> &Evaluator<'a> {
        self.0
    }
}
impl<'e, 'a> Shows<'e, 'a> {
    pub fn new(evaluator: &'e Evaluator<'a>) -> Self {
        Self(evaluator)
    }
    fn order_members(&self, x: &mut Members, order: &TableOrder, over: &str) {
        let mut keyed: Vec<(Option<Exact>, usize, Member)> = x
            .list
            .drain(..)
            .enumerate()
            .map(|(idx, m)| {
                let val = self.at(&order.by, over, &m.key).range().map(|i| i.lo);
                (val, idx, m)
            })
            .collect();
        keyed.sort_by(|a, b| match (&a.0, &b.0) {
            (Some(va), Some(vb)) => {
                let cmp = if order.asc { va.cmp(vb) } else { vb.cmp(va) };
                cmp.then_with(|| a.1.cmp(&b.1))
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.1.cmp(&b.1),
        });
        x.list = keyed.into_iter().map(|(_, _, m)| m).collect();
    }
    /// The rows of a table, read from the frozen rows. A cell without a value says why; a table that cannot be read is refused.
    pub fn read_table(&self, t: &Table) -> Result<Vec<TableRow>, String> {
        if let Some(w) = &t.written {
            let cells = |r: &WrittenRow| {
                let one = |c: &WrittenCell| match c {
                    WrittenCell::Claim(id) => Cell::Claim(id.clone()),
                    WrittenCell::Said(n) => Cell::Said(n.clone()),
                };
                r.cells.iter().map(one).collect()
            };
            let row = |(i, r): (usize, &WrittenRow)| TableRow {
                key: (i + 1).to_string(),
                name: String::new(),
                cells: cells(r),
                total: false,
            };
            return Ok(w.rows.iter().enumerate().map(row).collect());
        }
        let u = self.universe(&t.over);
        let mut x = self.members(&t.over, t.scope.as_ref());
        if let Some(p) = x.problem {
            return Err(p);
        }
        self.apply_qualifiers(&mut x, &t.over, &t.except, &t.subset)?;
        if let Some(top) = &t.top {
            self.keep_top(&mut x, top, &t.over)?
        } else if let Some(order) = &t.order {
            self.order_members(&mut x, order, &t.over);
        }
        for first in t.lookup.iter().flatten().map(text) {
            if !x.list.iter().any(|m| m.key == first) && !x.lacking.iter().any(|(k, _)| *k == first) {
                return Err(format!("\"{first}\" comes first and is not one of its {}", t.over));
            }
        }
        for hi in t.highlight.iter().map(text) {
            if !x.list.iter().any(|m| m.key == hi) && !x.lacking.iter().any(|(k, _)| *k == hi) {
                return Err(format!("\"{hi}\" is highlighted and is not one of its {}", t.over));
            }
        }
        let own = self.grouped(&u.data, &u.joins, &u.key)?;
        for c in &t.columns {
            if let Shown::Words(w) = &c.shows
                && !own.table.iter().any(|r| r.contains_key(w))
            {
                return Err(format!("{} has no column \"{w}\"", u.data));
            }
        }
        let mut out = vec![];
        for m in &x.list {
            let rows: Vec<&Row> =
                own.at(&m.key).into_iter().filter(|r| matches(r, u.only.as_ref()) && matches(r, t.scope.as_ref())).collect();
            let cells = t.columns.iter().map(|c| self.table_cell(&t.over, c, m, &rows)).collect::<Result<_, String>>()?;
            out.push(TableRow { key: m.key.clone(), name: m.name.clone(), cells, total: false });
        }
        for (key, name) in &x.lacking {
            let why = || u.lacks.iter().find(|l| text(&l.key) == *key).map(|l| l.because.clone()).unwrap_or_default();
            let cells = t
                .columns
                .iter()
                .map(|c| match &c.shows {
                    Shown::Words(w) if Some(w) == u.label.as_ref() => Cell::Words(name.clone()),
                    Shown::Words(w) if *w == u.key => Cell::Words(key.clone()),
                    _ => Cell::Missing(why()),
                })
                .collect();
            out.push(TableRow { key: key.clone(), name: name.clone(), cells, total: false });
        }
        for (i, other) in t.totals.iter().enumerate() {
            let set = Table {
                scope: other.scope.clone(),
                except: other.except.clone(),
                subset: other.subset.clone(),
                top: None,
                ..t.clone()
            };
            let mut x = self.members(&t.over, other.scope.as_ref());
            if let Some(p) = x.problem {
                return Err(p);
            }
            self.apply_qualifiers(&mut x, &t.over, &other.except, &other.subset)?;
            if x.list.is_empty() {
                return Err(format!("total {} of the table is of nobody", i + 1));
            }
            let cells = self.total_cells(&set, &x)?;
            out.push(TableRow { key: format!("__total_{}__", i + 1), name: String::new(), cells, total: true });
        }
        if !t.total.is_empty() {
            let cells = self.total_cells(t, &x)?;
            out.push(TableRow { key: "__total__".into(), name: String::new(), cells, total: true });
        }
        Ok(out)
    }
    /// The total of each column over the rows of a table.
    fn total_cells(&self, t: &Table, x: &Members) -> Result<Vec<Cell>, String> {
        t.columns
            .iter()
            .map(|c| match &c.shows {
                Shown::Words(_) => Ok(Cell::Words(String::new())),
                Shown::Measure(s) => {
                    let m_def = self.of(s);
                    let found = if m_def.column.is_some()
                        && !matches!(m_def.unit.as_str(), "%" | "text" | "date")
                        && m_def.derived.is_none()
                    {
                        // For per-entity `value` count/amount columns, sum the exact entity values of the table rows.
                        let mut sum = Interval::point(Rat::zero());
                        let mut missing_why = None;
                        for m in &x.list {
                            match self.at(s, &t.over, &m.key).range() {
                                Some(i) => sum = sum.plus(&i),
                                None => {
                                    missing_why = Some(format!("missing {} for {}", s.measure, m.name));
                                    break;
                                }
                            }
                        }
                        if let Some(why) = missing_why {
                            Found::Nothing(why)
                        } else if !x.lacking.is_empty() {
                            Found::Nothing(format!("missing {} entities", x.lacking.len()))
                        } else {
                            Found::number(sum, None, None)
                        }
                    } else {
                        let q = Quantity {
                            summary: None,
                            scalar: s.clone(),
                            at: None,
                            over: Some(t.over.clone()),
                            scope: t.scope.clone(),
                            except: t.except.clone(),
                            subset: t.subset.clone(),
                            top: t.top.clone(),
                        };
                        self.quantity(&q)
                    };
                    let decimals = c.decimals.or(m_def.rounded);
                    self.format_table_value(&found, s, "total", decimals)
                }
            })
            .collect()
    }
    /// The entity profiles of a dossier, read from the frozen rows.
    pub fn read_dossier(&self, d: &Dossier) -> Result<Vec<DossierItem>, String> {
        let u = self.universe(&d.over);
        let mut x = self.members(&d.over, d.scope.as_ref());
        if let Some(p) = x.problem {
            return Err(p);
        }
        self.apply_qualifiers(&mut x, &d.over, &d.except, &d.subset)?;
        if let Some(top) = &d.top {
            self.keep_top(&mut x, top, &d.over)?
        } else if let Some(order) = &d.order {
            self.order_members(&mut x, order, &d.over);
        }
        for first in d.first.iter().map(text) {
            if !x.list.iter().any(|m| m.key == first) && !x.lacking.iter().any(|(k, _)| *k == first) {
                return Err(format!("\"{first}\" comes first and is not one of its {}", d.over));
            }
        }
        let own = self.grouped(&u.data, &u.joins, &u.key)?;
        for c in &d.fields {
            if let Shown::Words(w) = &c.shows
                && !own.table.iter().any(|r| r.contains_key(w))
            {
                return Err(format!("{} has no column \"{w}\"", u.data));
            }
        }
        let median = |c: &TableColumn| match &c.shows {
            Shown::Measure(s) if c.beside.is_some() => {
                let found = self.summary(&Summary::Median, s, &d.over, &x);
                self.format_table_value(&found, s, "the median", c.decimals.or(self.of(s).rounded)).map(Some)
            }
            _ => Ok(None),
        };
        let beside = match d.fields.iter().any(|c| c.beside.is_some()) && !x.list.is_empty() {
            true => d.fields.iter().map(median).collect::<Result<Vec<_>, String>>()?,
            false => vec![],
        };
        let mut out = vec![];
        for m in &x.list {
            let rows: Vec<&Row> =
                own.at(&m.key).into_iter().filter(|r| matches(r, u.only.as_ref()) && matches(r, d.scope.as_ref())).collect();
            let fields = d.fields.iter().map(|c| self.table_cell(&d.over, c, m, &rows)).collect::<Result<_, String>>()?;
            let mut figs = Vec::with_capacity(d.figures.len());
            for f in &d.figures {
                let mut pts = vec![];
                for s in f.scalars() {
                    let key_col = u.key_in(&self.of(s).data);
                    pts.extend(self.points_filtered(f, s, Some((key_col, m.key.as_str())))?);
                }
                figs.push(pts);
            }
            out.push(DossierItem { key: m.key.clone(), name: m.name.clone(), fields, beside: beside.clone(), figures: figs });
        }
        for (key, name) in &x.lacking {
            let why = || u.lacks.iter().find(|l| text(&l.key) == *key).map(|l| l.because.clone()).unwrap_or_default();
            let fields = d
                .fields
                .iter()
                .map(|c| match &c.shows {
                    Shown::Words(w) if Some(w) == u.label.as_ref() => Cell::Words(name.clone()),
                    Shown::Words(w) if *w == u.key => Cell::Words(key.clone()),
                    _ => Cell::Missing(why()),
                })
                .collect();
            out.push(DossierItem { key: key.clone(), name: name.clone(), fields, beside: beside.clone(), figures: vec![] });
        }
        Ok(out)
    }
    /// The points of a figure, in the order of the data, read from the frozen rows. A point without a value says why.
    pub fn read_figure(&self, f: &Figure) -> Result<Vec<Point>, String> {
        let mut out = vec![];
        for s in f.scalars() {
            out.extend(self.points_filtered(f, s, None)?)
        }
        Ok(out)
    }
    fn points_filtered(&self, f: &Figure, shown: &Scalar, entity: Option<(&str, &str)>) -> Result<Vec<Point>, String> {
        let own = self.of(shown);
        // a measure made of others has a point wherever the first measure of its definition has rows
        let mut m = own;
        let mut parts = vec![shown.only.as_ref()];
        while let Some(d) = &m.derived {
            parts.push(d.left.scalar.only.as_ref());
            m = self.of(&d.left.scalar);
        }
        if own.derived.is_some() && f.drawn == Some(Drawn::Box) {
            return Err(format!("{} is made of other measures: a box is drawn from the rows of one", shown.measure));
        }
        if let Some(why) = self.outside(shown, None) {
            return Err(why);
        }
        let data = self.grouped(&m.data, &m.joins, &f.by)?;
        for c in std::iter::once(&f.by).chain(&f.over) {
            if !data.table.iter().any(|r| r.contains_key(c)) {
                return Err(format!("{} has no column \"{c}\"", m.data));
            }
        }
        let slope = f.drawn == Some(Drawn::Slope);
        let endpoints = (f.from.as_ref().map(text), f.to.as_ref().map(text));
        let mut points: IndexMap<(String, Option<String>), Vec<&Row>> = IndexMap::new();
        for r in data.table.iter().map(|r| -> &Row { r }) {
            if let Some((col, key)) = entity
                && r.get(col).is_none_or(|v| text(v) != key)
            {
                continue;
            }
            if !matches(r, m.only.as_ref()) || !parts.iter().all(|p| matches(r, *p)) {
                continue;
            }
            let Some(by) = r.get(&f.by).filter(|v| !v.is_null()) else { continue };
            // the points asked for are of the axis of time when there is one, else of what the figure is by
            if f.over.is_none() && !from_to(by, f.from.as_ref(), f.to.as_ref()) {
                continue;
            }
            let over = match &f.over {
                None => None,
                Some(c) => match r.get(c).filter(|v| !v.is_null()) {
                    Some(v) if slope => {
                        let s = text(v);
                        if endpoints.0.as_deref() == Some(s.as_str()) || endpoints.1.as_deref() == Some(s.as_str()) {
                            Some(s)
                        } else {
                            continue;
                        }
                    }
                    Some(v) if from_to(v, f.from.as_ref(), f.to.as_ref()) => Some(text(v)),
                    _ => continue,
                },
            };
            points.entry((text(by), over)).or_default().push(r)
        }
        if points.is_empty() {
            return Err(format!("no row of {} is in the figure", m.data));
        }
        let fmt_rat = |x: &Rat| own.rounded.map_or_else(|| x.format_short(15), |d| x.format_fixed(d));
        Ok(points
            .into_iter()
            .map(|((by, over), rows)| {
                let value = if f.drawn == Some(Drawn::Box) {
                    let mut vals: Vec<Rat> = rows
                        .iter()
                        .filter_map(|r| match self.value_of(m, &[*r]) {
                            Found::Number(i, _, _) if i.is_point() => match i.lo {
                                Exact::Fin(x) => Some(x),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect();
                    if vals.is_empty() {
                        Cell::Missing(format!("{} has no numeric rows in group \"{by}\"", shown.measure))
                    } else {
                        vals.sort();
                        let q = |p: u64| Self::exact_quartile(&vals, p);
                        Cell::Box(BoxStats {
                            min: fmt_rat(&vals[0]),
                            q1: fmt_rat(&q(25)),
                            median: fmt_rat(&q(50)),
                            q3: fmt_rat(&q(75)),
                            max: fmt_rat(&vals[vals.len() - 1]),
                            count: vals.len(),
                        })
                    }
                } else {
                    let found = if own.derived.is_some() {
                        let columns = std::iter::once(&f.by).chain(&f.over).map(String::as_str).chain(entity.map(|(c, _)| c));
                        let at: Filter = columns.filter_map(|c| rows[0].get(c).map(|v| (c.to_owned(), v.clone()))).collect();
                        self.quantity(&Quantity {
                            summary: None,
                            scalar: shown.clone(),
                            at: Some(at),
                            over: None,
                            scope: None,
                            except: vec![],
                            subset: vec![],
                            top: None,
                        })
                    } else {
                        self.value_of(m, &rows)
                    };
                    match &found {
                        Found::Names(names) => Cell::Words(names.join(", ")),
                        Found::Day(d) => Cell::Words(d.clone()),
                        Found::Nothing(why) => Cell::Missing(why.clone()),
                        Found::Number(..) => match found.printed(own.rounded).filter(Interval::is_point).map(|i| i.lo) {
                            Some(Exact::Fin(x)) => Cell::Number(fmt_rat(&x)),
                            _ => Cell::Missing(format!("{} has no one value there", shown.measure)),
                        },
                    }
                };
                Point { measure: (!f.others.is_empty()).then(|| shown.measure.clone()), by, over, value }
            })
            .collect())
    }
    fn format_table_value(&self, found: &Found, s: &Scalar, who: &str, decimals: Option<u32>) -> Result<Cell, String> {
        Ok(match found {
            Found::Names(names) => Cell::Words(names.join(", ")),
            Found::Day(d) => Cell::Words(d.clone()),
            Found::Nothing(why) => Cell::Missing(why.clone()),
            Found::Number(..) => match found.printed(decimals).filter(Interval::is_point).map(|i| i.lo) {
                Some(Exact::Fin(x)) => match decimals {
                    Some(d) => Cell::Number(x.format_fixed(d)),
                    None if x == x.round(0) => Cell::Number(x.format_fixed(0)),
                    None => {
                        return Err(format!("{} of {who} is not whole: say how many decimals the column has", s.measure));
                    }
                },
                _ => Cell::Missing(match (self.of(s).rounded, decimals) {
                    (Some(own), Some(d)) if d < own => format!(
                        "{}, frozen with {own} decimals, is there at the edge of two values of {d}: {NO_ONE_VALUE}",
                        s.measure
                    ),
                    (Some(own), _) => format!("{} was frozen with {own} decimals: {NO_ONE_VALUE}", s.measure),
                    _ => format!("{} comes from rounded values: {NO_ONE_VALUE}", s.measure),
                }),
            },
        })
    }
    fn table_cell(&self, over: &str, c: &TableColumn, m: &Member, rows: &[&Row]) -> Result<Cell, String> {
        let s = match &c.shows {
            Shown::Words(w) => {
                let found: BTreeSet<String> = rows.iter().filter_map(|r| r.get(w)).filter(|v| !v.is_null()).map(text).collect();
                return match found.len() {
                    0 => Ok(Cell::Missing(format!("no {w}"))),
                    1 => Ok(Cell::Words(found.into_iter().next().unwrap_or_default())),
                    n => Err(format!("{} has {n} different {w}", m.name)),
                };
            }
            Shown::Measure(s) => s,
        };
        let found = self.at(s, over, &m.key);
        let decimals = c.decimals.or(self.of(s).rounded);
        self.format_table_value(&found, s, &m.name, decimals)
    }
    /// Exact linear-interpolated percentile (0..=100) over sorted exact rationals.
    fn exact_quartile(sorted: &[Rat], pct: u64) -> Rat {
        let n = sorted.len();
        if n == 1 {
            return sorted[0].clone();
        }
        let scaled = (n as u64 - 1) * pct;
        let lo = (scaled / 100) as usize;
        let rem = scaled % 100;
        if rem == 0 || lo + 1 >= n {
            sorted[lo].clone()
        } else {
            let diff = sorted[lo + 1].sub(&sorted[lo]);
            let frac = Rat::from_u64(rem).div(&Rat::from_u64(100)).unwrap_or_else(Rat::zero);
            sorted[lo].add(&diff.mul(&frac))
        }
    }
}

fn from_to(v: &Json, from: Option<&Json>, to: Option<&Json>) -> bool {
    let side = |limit: &Json| match (exact(v), exact(limit)) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ => text(v).cmp(&text(limit)),
    };
    from.is_none_or(|x| side(x).is_ge()) && to.is_none_or(|x| side(x).is_le())
}
