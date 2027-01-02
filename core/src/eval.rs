//! A claim and the frozen rows in, a verdict out. Three answers: true, false, and unproven, when the rows cannot decide (a
//! missing row, an extract that is not whole, a column rounded before the cut). Values are compared as they are and
//! rounded only to be compared with what is printed.
use crate::model::*;
use crate::order::Ordered;
use crate::rows::{Places, Ready, Row, Rows, cell_is, exact, is_search, matches, number, spelt, text};
use crate::value::{AffineRat, Exact, Interval, Rat, Tri, all, any};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value as Json;
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    True,
    False,
    Unproven,
}
impl From<Tri> for Verdict {
    fn from(t: Tri) -> Self {
        match t {
            None => Self::Unproven,
            Some(true) => Self::True,
            Some(false) => Self::False,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Evaluation {
    pub verdict: Verdict,
    /// What the data give: "24", "position 9 of 217".
    pub result: String,
    /// What decides it: the entities counted, the counterexamples, the ones near the cut.
    pub evidence: Vec<String>,
    /// Why a claim is refused or unproven.
    pub reasons: Vec<String>,
}
impl Evaluation {
    pub(crate) fn new(
        verdict: impl Into<Verdict>,
        result: impl Into<String>,
        evidence: Vec<String>,
        reasons: Vec<String>,
    ) -> Self {
        Self { verdict: verdict.into(), result: result.into(), evidence, reasons }
    }
    fn blocked(why: impl Into<String>) -> Self {
        Self::new(None, "not proven", vec![], vec![why.into()])
    }
    fn refused(reasons: Vec<String>) -> Self {
        Self::new(Some(false), "refused", vec![], reasons)
    }
}

#[derive(Clone)]
pub struct Stored {
    pub value: Rat,
    pub decimals: u32,
}
/// What the rows give for a measure: a number (optionally carrying correlated affine form), names, a day, or why not.
#[derive(Clone)]
pub enum Found {
    Number(Interval, Option<Box<AffineRat>>, Option<Stored>),
    Names(Vec<String>),
    Day(String),
    Nothing(String),
}
impl Found {
    pub fn exact(x: Rat) -> Self {
        Self::Number(Interval::point(x.clone()), Some(Box::new(AffineRat::constant(x))), None)
    }
    pub fn number(range: Interval, affine: Option<AffineRat>, stored: Option<Stored>) -> Self {
        Self::Number(range, affine.map(Box::new), stored)
    }
    pub fn range(&self) -> Option<Interval> {
        if let Self::Number(i, _, _) = self { Some(i.clone()) } else { None }
    }
    /// This less another, tight when both share what they were read from.
    pub fn minus(&self, other: &Self) -> Option<Interval> {
        let (x, y) = (self.range()?, other.range()?);
        Some(self.affine().zip(other.affine()).map_or_else(|| x.minus(&y), |(a, b)| a.sub(b).to_interval()))
    }
    pub fn affine(&self) -> Option<&AffineRat> {
        if let Self::Number(_, a, _) = self { a.as_deref() } else { None }
    }
    /// Rounded to the printed decimals: a column frozen at those decimals is already the printed value.
    pub fn printed(&self, decimals: Option<u32>) -> Option<Interval> {
        let Self::Number(i, _, stored) = self else { return None };
        Some(match (decimals, stored) {
            (None, _) => i.clone(),
            (Some(d), Some(s)) if s.decimals == d => Interval::point(s.value.clone()),
            (Some(d), _) => i.round(d),
        })
    }
}
/// Why a value is not read: the words end with this.
pub const NOT_A_NUMBER: &str = "is not a number";
/// An entity of a set.
#[derive(Clone)]
pub struct Member {
    pub key: String,
    pub name: String,
}
/// The entities of a set, and the ones that the data lack.
#[derive(Clone)]
pub struct Members {
    pub list: Vec<Member>,
    pub lacking: Vec<(String, String)>,
    pub problem: Option<String>,
}
impl Members {
    pub fn lacking_names(&self) -> Vec<String> {
        self.lacking.iter().map(|(_, name)| name.clone()).collect()
    }
}
#[derive(Clone)]
pub enum TableRows<'a> {
    Borrowed(&'a [Row]),
    Joined(Arc<Result<Vec<Row>, String>>),
}
impl std::ops::Deref for TableRows<'_> {
    type Target = [Row];
    fn deref(&self) -> &[Row] {
        match self {
            Self::Borrowed(r) => r,
            Self::Joined(v) => v.as_ref().as_ref().map_or(&[], Vec::as_slice),
        }
    }
}
/// The rows of a table by the value of a column.
pub struct GroupedTable<'a> {
    pub table: TableRows<'a>,
    by_key: Arc<Places>,
}
impl GroupedTable<'_> {
    pub fn at(&self, key: &str) -> Vec<&Row> {
        self.by_key.get(key).map(|idxs| idxs.iter().map(|&i| &self.table[i]).collect()).unwrap_or_default()
    }
}
pub(crate) const LIST: usize = 12;
pub(crate) fn list<S: AsRef<str>>(names: &[S]) -> String {
    list_of(names, names.len())
}
/// The first of a list of `all`.
pub(crate) fn list_of<S: AsRef<str>>(names: &[S], all: usize) -> String {
    let shown = names.iter().take(LIST).map(AsRef::as_ref).collect::<Vec<&str>>().join(", ");
    if all > LIST { format!("{shown} and {} more", all - LIST) } else { shown }
}
fn show(x: &Exact, decimals: Option<u32>) -> String {
    match x {
        Exact::Fin(r) => match decimals {
            Some(d) => r.format_fixed(d),
            None => r.format_short(4),
        },
        Exact::NegInf => "-inf".into(),
        Exact::PosInf => "inf".into(),
    }
}
pub(crate) fn span(i: &Interval, d: Option<u32>) -> String {
    if i.is_point() {
        show(&i.lo, d)
    } else if i.lo == Exact::NegInf && i.hi == Exact::PosInf {
        "any value".into()
    } else if i.lo == Exact::NegInf {
        format!("at most {}", show(&i.hi, d))
    } else if i.hi == Exact::PosInf {
        format!("at least {}", show(&i.lo, d))
    } else {
        format!("between {} and {}", show(&i.lo, d), show(&i.hi, d))
    }
}
fn exact_interval_key(i: &Interval) -> String {
    let fmt = |e: &Exact| match e {
        Exact::NegInf => "-inf".to_owned(),
        Exact::PosInf => "+inf".to_owned(),
        Exact::Fin(r) => r.to_exact_string(),
    };
    format!("{}..{}", fmt(&i.lo), fmt(&i.hi))
}
fn json(f: &Filter) -> String {
    serde_json::to_string(f).unwrap_or_default()
}
fn hundred(unit: &str) -> Rat {
    if unit == "%" { Rat::from_u64(100) } else { Rat::one() }
}

/// One value of some rows: how the measure turns them into a number or a name.
/// Whether a cell is between two others, both included: as numbers when they are, else as words (a day is one).
/// How far apart two amounts are, in percent of the second. Tight: the first over the second, less one.
fn apart(delta: &Interval, first: &Interval, second: &Interval, less: bool) -> Result<Interval, &'static str> {
    if second.lo <= Exact::Fin(Rat::zero()) {
        return Err("a percent above or below is of a value above zero");
    }
    let h100 = Rat::from_u64(100);
    if second.is_point() {
        return delta.over(second).map(|r| r.scale(&h100)).ok_or("the denominator may be zero");
    }
    let r = first.over(second).ok_or("the denominator may be zero")?;
    let one = Interval::point(Rat::one());
    Ok((if less { one.minus(&r) } else { r.minus(&one) }).scale(&h100))
}
/// A verdict that also needs the direction said: the number may be right and the word wrong.
fn directed(mut e: Evaluation, proved: Tri) -> Evaluation {
    match proved {
        Some(false) => {
            e.verdict = Verdict::False;
            e.reasons.clear()
        }
        None if e.verdict == Verdict::True => {
            e.verdict = Verdict::Unproven;
            e.reasons.push("the data give a range that does not decide it".into())
        }
        _ => {}
    }
    e
}
/// Whether two names are the same, or not, as said. A tie is the same only as a tie of the same names.
fn same_names(a: &Found, b: &Found, is: Relation) -> Tri {
    let (Found::Names(a), Found::Names(b)) = (a, b) else { return None };
    match is {
        Relation::Equal => Some(a == b),
        Relation::Different => Some(a != b),
        Relation::Greater | Relation::Less => None,
    }
}
fn value_of(m: &Measure, rows: &[&Row]) -> Found {
    let own: Vec<&Row> = rows.iter().copied().filter(|r| matches(r, m.only.as_ref())).collect();
    let partial = |p: &Partial| Found::Nothing(format!("the extract is partial ({})", p.because));
    if let Some(Leader { by, of }) = &m.leader {
        if own.is_empty() {
            return Found::Nothing("no row".into());
        }
        if let Some(p) = &m.partial
            && p.top_by.as_ref() != Some(by)
        {
            return partial(p);
        }
        let Some(votes) = own.iter().map(|r| r.get(by).and_then(exact)).collect::<Option<Vec<Rat>>>() else {
            return Found::Nothing(format!("{by} is empty"));
        };
        let Some(top) = votes.iter().max().cloned() else {
            return Found::Nothing("no row".into());
        };
        return Found::Names(
            own.iter()
                .zip(&votes)
                .filter(|(_, v)| **v == top)
                .map(|(r, _)| r.get(of).map(text).unwrap_or_default())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        );
    }
    let n = Rat::from_u64(own.len() as u64);
    if let Some(c) = &m.distinct {
        let Some(all) = own.iter().map(|r| r.get(c).filter(|v| !v.is_null()).map(same_text)).collect::<Option<BTreeSet<_>>>()
        else {
            return Found::Nothing(format!("{c} is empty in a row"));
        };
        if !own.is_empty() || m.partial.is_some() {
            let n = Exact::Fin(Rat::from_u64(all.len() as u64));
            let hi = if m.partial.is_some() { Exact::PosInf } else { n.clone() };
            return Found::Number(Interval { lo: n, hi }, None, None);
        }
    }
    if m.rows && m.partial.is_some() {
        return Found::Number(Interval { lo: Exact::Fin(n), hi: Exact::PosInf }, None, None);
    }
    if own.is_empty() {
        return match (&m.absent, &m.partial) {
            (Some(_), None) => Found::exact(Rat::zero()),
            (_, Some(p)) => Found::Nothing(format!("the row is not in the extract ({})", p.because)),
            _ => Found::Nothing("no row".into()),
        };
    }
    if m.rows {
        return Found::exact(n);
    }
    if let Some(c) = &m.column {
        if own.len() > 1 {
            return Found::Nothing(format!("{} rows where one is expected", own.len()));
        }
        let Some(v) = own[0].get(c).filter(|v| !v.is_null()) else { return Found::Nothing(format!("{c} is empty")) };
        if m.unit == "text" {
            return Found::Names(vec![text(v)]);
        }
        if m.unit == "date" {
            let day = text(v);
            return match crate::day::problem(&day) {
                Some(why) => Found::Nothing(format!("{c}: {why}")),
                None => Found::Day(day),
            };
        }
        let Some(x) = exact(v) else { return Found::Nothing(format!("{c} {NOT_A_NUMBER}")) };
        return match m.rounded {
            None => Found::exact(x),
            Some(decimals) => {
                let half = Rat::half_ulp(decimals);
                Found::Number(
                    Interval { lo: Exact::Fin(x.sub(&half)), hi: Exact::Fin(x.add(&half)) },
                    None,
                    Some(Stored { value: x, decimals }),
                )
            }
        };
    }
    if let Some(p) = &m.partial {
        return partial(p);
    }
    let sum = |columns: &[String]| -> Option<Rat> {
        let mut acc = Rat::zero();
        for c in columns {
            for r in &own {
                acc = acc.add(&r.get(c).and_then(exact)?);
            }
        }
        Some(acc)
    };
    if let Some(c) = &m.sum {
        return sum(std::slice::from_ref(c)).map_or_else(|| Found::Nothing(format!("{c} is empty in a row")), Found::exact);
    }
    let Some((of, to)) = &m.ratio else { return Found::Nothing("the measure says nothing".into()) };
    match (sum(of.list()), sum(to.list())) {
        (Some(_), Some(b)) if b.is_zero() => Found::Nothing("the denominator is zero".into()),
        (Some(a), Some(b)) => match hundred(&m.unit).mul(&a).div(&b) {
            Some(q) => Found::exact(q),
            None => Found::Nothing("the denominator is zero".into()),
        },
        _ => Found::Nothing("an empty cell in the ratio".into()),
    }
}

/// The text of a cell, for it to be counted once: 5 is 5.0.
fn same_text(v: &Json) -> String {
    let s = text(v);
    if v.is_f64() { s.strip_suffix(".0").map_or(s.clone(), str::to_owned) } else { s }
}
/// The value at a percentile of n values, which `value` gives in order.
pub(crate) fn quantile(n: usize, p: &Rat, value: impl Fn(usize) -> Exact) -> Exact {
    let at = Rat::from_u64((n - 1) as u64).mul(p).div(&Rat::from_u64(100)).unwrap_or_else(Rat::zero);
    let mut lo_idx = 0usize;
    let mut hi_idx = n - 1;
    while lo_idx < hi_idx {
        let mid = (lo_idx + hi_idx).div_ceil(2);
        if Rat::from_u64(mid as u64) <= at {
            lo_idx = mid;
        } else {
            hi_idx = mid - 1;
        }
    }
    let part = at.sub(&Rat::from_u64(lo_idx as u64));
    let below = value(lo_idx);
    if part.is_zero() {
        below
    } else {
        let above = value((lo_idx + 1).min(n - 1));
        match (&below, &above) {
            (Exact::Fin(a), Exact::Fin(b)) => Exact::Fin(a.add(&b.sub(a).mul(&part))),
            (Exact::NegInf, _) | (_, Exact::NegInf) => Exact::NegInf,
            _ => Exact::PosInf,
        }
    }
}

/// An entity: its key and its name.
pub type Named = (String, String);
/// A range, the value and decimals it was stored with, and its unit.
type Seen = (Interval, Option<(Rat, u32)>, String);

/// The values of a measure already read, by entity: an order is proved for each place with the values of everyone.
struct Column {
    of: Scalar,
    universe: String,
    read: HashMap<String, Found>,
}
/// How many are kept: a claim has few, and a book has thousands.
const COLUMNS: usize = 4;

/// Evaluates the claims of one text. It keeps the rows grouped by entity, so many claims share the work.
pub struct Evaluator<'a> {
    v: &'a Vocabulary,
    entries: &'a IndexMap<String, Entry>,
    rows: &'a dyn Rows,
    /// What is made once, when the rows do not bring it.
    own: Ready,
    values: RefCell<VecDeque<Column>>,
    syms: RefCell<HashMap<(String, usize), u64>>,
    /// The number that the last claim was compared with: what a question asks for.
    seen: RefCell<Option<Seen>>,
}
impl<'a> Evaluator<'a> {
    pub fn new(v: &'a Vocabulary, entries: &'a IndexMap<String, Entry>, rows: &'a dyn Rows) -> Self {
        Self {
            v,
            entries,
            rows,
            own: Ready::default(),
            values: RefCell::default(),
            syms: RefCell::default(),
            seen: RefCell::default(),
        }
    }
    fn cell_sym(&self, col: &str, row: &Row) -> u64 {
        let key = (col.to_owned(), (row as *const Row) as usize);
        let mut syms = self.syms.borrow_mut();
        let next_id = (syms.len() as u64) + 1;
        *syms.entry(key).or_insert(next_id)
    }
    pub fn value_of(&self, m: &Measure, rows: &[&Row]) -> Found {
        let own: Vec<&Row> = rows.iter().copied().filter(|r| matches(r, m.only.as_ref())).collect();
        if m.column.is_some()
            && !own.is_empty()
            && own.len() == 1
            && m.unit != "text"
            && m.unit != "date"
            && m.rounded.is_some()
            && let Some(c) = &m.column
            && let Some(v) = own[0].get(c).filter(|v| !v.is_null())
            && let Some(x) = exact(v)
            && let Some(decimals) = m.rounded
        {
            let half = Rat::half_ulp(decimals);
            let (lo, hi) = (x.sub(&half), x.add(&half));
            let sym_id = self.cell_sym(c, own[0]);
            let aff = AffineRat::from_bounds(sym_id, &lo, &hi);
            return Found::Number(
                Interval { lo: Exact::Fin(lo), hi: Exact::Fin(hi) },
                Some(Box::new(aff)),
                Some(Stored { value: x, decimals }),
            );
        }
        value_of(m, &own)
    }

    // ---- what a question reads (`ask`)
    pub fn vocabulary(&self) -> &'a Vocabulary {
        self.v
    }
    pub fn rows(&self) -> &'a dyn Rows {
        self.rows
    }
    /// A claim without its number, and the number that the data give in its place.
    pub fn measured_answer(&self, entry: &Entry, claim: &Claim) -> (Evaluation, Option<Seen>) {
        *self.seen.borrow_mut() = None;
        let e = self.run(entry, claim);
        (e, self.seen.take())
    }
    pub fn names_of(&self, q: &Quantity) -> Result<Vec<String>, String> {
        match self.quantity(q) {
            Found::Names(names) => Ok(names),
            Found::Nothing(why) => Err(why),
            _ => Err("no name".into()),
        }
    }
    pub fn day_of(&self, q: &Quantity) -> Result<String, String> {
        match self.quantity(q) {
            Found::Day(day) => Ok(day),
            Found::Nothing(why) => Err(why),
            _ => Err("no day".into()),
        }
    }
    /// The entities of a set, key and name, and the names of the ones the data lack.
    pub fn entities_of(&self, set: &Set) -> Result<(Vec<Named>, Vec<String>), String> {
        let mut x = self.members(&set.over, set.scope.as_ref());
        if let Some(p) = x.problem {
            return Err(p);
        }
        self.apply_qualifiers(&mut x, &set.over, &set.except, &set.subset)?;
        let lacking = x.lacking_names();
        Ok((x.list.into_iter().map(|m| (m.key, m.name)).collect(), lacking))
    }
    pub fn ranked_by(&self, by: &By, over: &str, key: &str, decimals: Option<u32>) -> Option<Interval> {
        match by {
            By::Change { from, to } => self.change(from, to, over, key, decimals),
            By::Value(s) => self.at(s, over, key).printed(decimals),
        }
    }
    pub fn meets(&self, conditions: &[Condition], over: &str, key: &str) -> Tri {
        all(conditions.iter().map(|c| self.condition(c, over, key)))
    }
    /// A key as the data write it: a number stays a number.
    pub fn key_value(&self, over: &str, key: &str) -> Json {
        let u = self.universe(over);
        let Ok(all) = self.grouped(&u.data, &u.joins, &u.key) else { return key.into() };
        if let Some(own) = all.at(key).first().and_then(|r| r.get(&u.key)) {
            return own.clone();
        }
        // an empty cell is in no group
        if key == "null" && all.table.iter().any(|r| r.get(&u.key).is_some_and(Json::is_null)) { Json::Null } else { key.into() }
    }

    /// A claim the rules refuse is false: it is not evaluated.
    pub fn evaluate(&self, entry: &Entry) -> Evaluation {
        let refused = crate::rules::problems(self.v, self.entries, entry);
        match &entry.claim {
            Some(claim) if refused.is_empty() => self.run(entry, claim),
            _ => Evaluation::refused(refused),
        }
    }

    /// Exact unrounded value + evidence signature for `recheck` (detects changes hidden by display rounding).
    pub fn exact_signature(&self, entry: &Entry, eval: &Evaluation) -> String {
        let h100 = Rat::from_u64(100);
        let one = Interval::point(Rat::one());
        let exact_str = match &entry.claim {
            Some(Claim::Value { of, .. }) => self.quantity(of).range().map(|i| exact_interval_key(&i)),
            Some(Claim::Difference { left, right, less, unit: Some(CountAs::Percent), .. }) => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                let (high, low) = if *less { (&b, &a) } else { (&a, &b) };
                match (high.minus(low), a.range(), b.range()) {
                    (Some(d), Some(x), Some(y)) => apart(&d, &x, &y, *less).ok().map(|r| exact_interval_key(&r)),
                    _ => None,
                }
            }
            Some(Claim::Difference { left, right, .. }) => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                match (a.affine(), b.affine(), a.range(), b.range()) {
                    (Some(ax), Some(by), _, _) => Some(exact_interval_key(&ax.sub(by).to_interval())),
                    (_, _, Some(x), Some(y)) => Some(exact_interval_key(&x.minus(&y))),
                    _ => None,
                }
            }
            Some(Claim::Times { left, right, .. }) => match (self.quantity(left).range(), self.quantity(right).range()) {
                (Some(x), Some(y)) => x.over(&y).map(|r| exact_interval_key(&r)),
                _ => None,
            },
            Some(Claim::Share { part, whole, .. }) => match (self.quantity(part).range(), self.quantity(whole).range()) {
                (Some(x), Some(y)) => x.over(&y).map(|r| exact_interval_key(&r.scale(&h100))),
                _ => None,
            },
            Some(Claim::Change { from, to, unit, .. }) => {
                let (a, b) = (self.quantity(from), self.quantity(to));
                match (a.range(), b.range()) {
                    (Some(x), Some(y)) => match unit {
                        ChangeAs::Points => Some(exact_interval_key(
                            &b.affine().zip(a.affine()).map_or_else(|| y.minus(&x), |(ay, ax)| ay.sub(ax).to_interval()),
                        )),
                        ChangeAs::Percent => y.over(&x).map(|r| exact_interval_key(&r.minus(&one).scale(&h100))),
                        ChangeAs::Times => y.over(&x).map(|r| exact_interval_key(&r)),
                    },
                    _ => None,
                }
            }
            _ => None,
        };
        format!(
            "{:?}|{}|{}|{}",
            eval.verdict,
            exact_str.unwrap_or_else(|| eval.result.clone()),
            eval.result,
            eval.evidence.join(";")
        )
    }

    pub fn of(&self, s: &Scalar) -> &'a Measure {
        &self.v.measures[&s.measure]
    }
    pub fn universe(&self, name: &str) -> &'a Universe {
        &self.v.universes[name]
    }
    fn ready(&self) -> &Ready {
        self.rows.ready().unwrap_or(&self.own)
    }
    /// The frozen (and optionally joined) rows of a dataset.
    fn table(&self, data: &str, joins: &[Join]) -> Result<TableRows<'a>, String> {
        if joins.is_empty() {
            return Ok(TableRows::Borrowed(self.rows.rows(data)));
        }
        let table = self.ready().table(self.rows, data, joins);
        if let Err(why) = table.as_ref() { Err(why.clone()) } else { Ok(TableRows::Joined(table)) }
    }
    /// The rows of a dataset indexed by column.
    pub fn grouped(&self, data: &str, joins: &[Join], column: &str) -> Result<GroupedTable<'a>, String> {
        let table = self.table(data, joins)?;
        let by_key = self.ready().places(&table, data, joins, column);
        Ok(GroupedTable { table, by_key })
    }
    /// The entities of a universe inside a scope, and what is wrong with their number.
    pub fn members(&self, name: &str, scope: Option<&Filter>) -> Members {
        let all = self.ready().set(name, scope.map(json).unwrap_or_default(), || self.members_read(name, scope));
        Arc::unwrap_or_clone(all)
    }
    fn members_read(&self, name: &str, scope: Option<&Filter>) -> Members {
        let u = self.universe(name);
        let table = match self.table(&u.data, &u.joins) {
            Ok(t) => t,
            Err(why) => return Members { list: vec![], lacking: vec![], problem: Some(why) },
        };
        // what is found is complete when nobody is missing where it is searched, and everyone there can be searched
        let within = searched(scope);
        if let Some(rest) = &within {
            let all = self.members(name, Some(rest).filter(|f| !f.is_empty()));
            if all.problem.is_some() {
                return Members { list: vec![], ..all };
            }
            let columns = || scope.into_iter().flatten().filter(|(_, v)| is_search(v)).map(|(c, _)| c);
            let here = table.iter().filter(|r| matches(r, u.only.as_ref()) && matches(r, Some(rest)));
            for (r, c) in here.flat_map(|r| columns().map(move |c| (r, c))) {
                if r.get(c).is_none_or(Json::is_null) {
                    let who = r.get(&u.key).map(text).unwrap_or_default();
                    let problem = Some(format!("{c} is empty for {who}: it cannot be searched"));
                    return Members { list: vec![], lacking: vec![], problem };
                }
            }
        }
        let mut found: IndexMap<String, Member> = IndexMap::new();
        for r in table.iter() {
            if !matches(r, u.only.as_ref()) || !matches(r, scope) {
                continue;
            }
            let key = r.get(&u.key).map(text).unwrap_or_default();
            let name = || u.label.as_ref().and_then(|l| r.get(l)).filter(|v| !v.is_null()).map_or_else(|| key.clone(), text);
            found.entry(key.clone()).or_insert_with(|| Member { name: name(), key: key.clone() });
        }
        let lacks: Vec<&Lack> = u
            .lacks
            .iter()
            .filter(|l| {
                scope.is_none_or(|s| {
                    s.iter().all(|(c, v)| match l.scope.as_ref().and_then(|i| i.get(c)) {
                        Some(x) => cell_is(Some(x), v),
                        None if u.label.as_ref() == Some(c) => cell_is(Some(&Json::from(l.name.as_str())), v),
                        None => true,
                    })
                })
            })
            .collect();
        let lacking: Vec<(String, String)> =
            lacks.iter().filter(|l| !found.contains_key(&text(&l.key))).map(|l| (text(&l.key), l.name.clone())).collect();
        if within.is_some() && found.is_empty() && lacking.is_empty() {
            // "all of them" would be so of nobody
            let problem =
                Some(format!("nobody in universe \"{name}\" has{}", scope.map(|s| format!(" {}", json(s))).unwrap_or_default()));
            return Members { list: vec![], lacking, problem };
        }
        let expected = u.expected(scope).unwrap_or(0);
        let actual = (found.len() + lacking.len()) as u64;
        let problem = (within.is_none() && actual != expected).then(|| {
            format!(
                "universe \"{name}\"{} has {} entities in {}, expected {expected}{}",
                scope.map(|s| format!(" in {}", json(s))).unwrap_or_default(),
                found.len(),
                u.data,
                if lacks.is_empty() { String::new() } else { format!(" ({} declared as lacking)", lacks.len()) }
            )
        });
        Members { list: found.into_values().collect(), lacking, problem }
    }
    /// A point the series does not reach has no value, not even the zero of a missing row.
    pub fn outside(&self, s: &Scalar, at: Option<&Filter>) -> Option<String> {
        let m = self.of(s);
        let column = m.period.each()?;
        let v = [s.only.as_ref(), at, m.only.as_ref()].into_iter().flatten().find_map(|f| f.get(column))?;
        match self.grouped(&m.data, &m.joins, column) {
            Ok(g) => (!g.by_key.contains_key(&text(v))).then(|| format!("{} does not reach {column} {}", m.data, text(v))),
            Err(why) => Some(why),
        }
    }
    /// A measure at one entity.
    pub fn at(&self, s: &Scalar, universe: &str, key: &str) -> Found {
        let same = |c: &Column| c.of == *s && c.universe == universe;
        if let Some(found) = self.values.borrow().iter().find(|c| same(c)).and_then(|c| c.read.get(key)) {
            return found.clone();
        }
        let found = self.at_depth(s, universe, key, 0);
        let mut all = self.values.borrow_mut();
        if !all.iter().any(same) {
            if all.len() == COLUMNS {
                all.pop_front();
            }
            all.push_back(Column { of: s.clone(), universe: universe.to_owned(), read: HashMap::new() })
        }
        if let Some(c) = all.iter_mut().find(|c| same(c)) {
            c.read.insert(key.to_owned(), found.clone());
        }
        found
    }
    fn at_depth(&self, s: &Scalar, universe: &str, key: &str, depth: usize) -> Found {
        const MAX_DERIVED_DEPTH: usize = 32;
        if depth > MAX_DERIVED_DEPTH {
            return Found::Nothing(format!("derived measure \"{}\" exceeded recursion limit", s.measure));
        }
        let (u, m) = (self.universe(universe), self.of(s));
        if let Some(d) = &m.derived {
            return self.eval_derived_at(m, d, s.only.as_ref(), universe, key, depth + 1);
        }
        if let Some(why) = self.outside(s, None) {
            return Found::Nothing(why);
        }
        let g = match self.grouped(&m.data, &m.joins, u.key_in(&m.data)) {
            Ok(g) => g,
            Err(why) => return Found::Nothing(why),
        };
        let rows = g.at(key);
        if s.only.is_none() {
            return self.value_of(m, &rows);
        }
        self.value_of(m, &rows.into_iter().filter(|r| matches(r, s.only.as_ref())).collect::<Vec<_>>())
    }
    fn combine_derived(m: &Measure, op: DerivedOp, left: Found, right: Found) -> Found {
        let (Some(a), Some(b)) = (left.range(), right.range()) else {
            return match (left, right) {
                (Found::Nothing(w), _) | (_, Found::Nothing(w)) => Found::Nothing(w),
                _ => Found::Nothing("derived measure needs numeric inputs".into()),
            };
        };
        let zero = Exact::Fin(Rat::zero());
        match op {
            DerivedOp::Minus => {
                let aff = left.affine().zip(right.affine()).map(|(ax, by)| ax.sub(by));
                let range = aff.as_ref().map_or_else(|| a.minus(&b), AffineRat::to_interval);
                Found::number(range, aff, None)
            }
            DerivedOp::Plus => {
                let aff = left.affine().zip(right.affine()).map(|(ax, by)| ax.add(by));
                let range = aff.as_ref().map_or_else(|| a.plus(&b), AffineRat::to_interval);
                Found::number(range, aff, None)
            }
            DerivedOp::ShareOf => {
                if a.lo < zero || b.lo <= zero {
                    return Found::Nothing("the denominator is not positive".into());
                }
                let aff = if b.is_point()
                    && let Some(d) = b.lo.as_fin().filter(|r| !r.is_zero())
                    && let Some(factor) = Rat::from_u64(100).div(d)
                {
                    left.affine().map(|ax| ax.scale(&factor))
                } else {
                    None
                };
                match aff {
                    Some(x) => Found::number(x.to_interval(), Some(x), None),
                    None => match a.over(&b) {
                        Some(r) => Found::number(r.scale(&Rat::from_u64(100)), None, None),
                        None => Found::Nothing("the denominator is not positive".into()),
                    },
                }
            }
            DerivedOp::Ratio => {
                let aff = if b.is_point()
                    && let Some(d) = b.lo.as_fin().filter(|r| !r.is_zero())
                    && let Some(factor) = hundred(&m.unit).div(d)
                {
                    left.affine().map(|ax| ax.scale(&factor))
                } else {
                    None
                };
                match aff {
                    Some(x) => Found::number(x.to_interval(), Some(x), None),
                    None => match a.over(&b) {
                        Some(r) => Found::number(r.scale(&hundred(&m.unit)), None, None),
                        None => Found::Nothing("the denominator may be zero".into()),
                    },
                }
            }
        }
    }
    fn eval_derived_part_at(&self, part: &DerivedPart, extra: Option<&Filter>, universe: &str, key: &str, depth: usize) -> Found {
        let mut only = part.scalar.only.clone().unwrap_or_default();
        if let Some(e) = extra {
            for (k, v) in e {
                only.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if let Some((n, col)) = &part.over {
            if *n == 0 || *n > crate::rules::MAX_WINDOW {
                return Found::Nothing(format!("window over {col} must be between 1 and {}", crate::rules::MAX_WINDOW));
            }
            // Rolling window over n consecutive points of `col` ending at `key` (or at `only[col]`).
            let cur_val = only
                .get(col)
                .cloned()
                .unwrap_or_else(|| if let Ok(i) = key.parse::<i64>() { Json::from(i) } else { Json::from(key) });
            let Some(cur_num) = number(&cur_val) else {
                return Found::Nothing(format!("cannot build window over non-numeric {col}"));
            };
            let mut total = Interval::point(Rat::zero());
            let mut total_aff = Some(AffineRat::constant(Rat::zero()));
            for offset in 0..*n {
                let pt = cur_num - offset as f64;
                let mut f = only.clone();
                f.insert(col.clone(), Num(pt).json());
                let u = self.universe(universe);
                let found = if u.key == *col {
                    f.shift_remove(col);
                    self.at_depth(
                        &Scalar { measure: part.scalar.measure.clone(), only: (!f.is_empty()).then_some(f) },
                        universe,
                        &Num(pt).to_string(),
                        depth,
                    )
                } else {
                    let s = Scalar { measure: part.scalar.measure.clone(), only: Some(f) };
                    self.at_depth(&s, universe, key, depth)
                };
                match found.range() {
                    Some(iv) => {
                        total = total.plus(&iv);
                        total_aff = total_aff.zip(found.affine()).map(|(a, b)| a.add(b));
                    }
                    None => return found,
                }
            }
            return Found::number(total_aff.as_ref().map_or(total, AffineRat::to_interval), total_aff, None);
        }
        let s = Scalar { measure: part.scalar.measure.clone(), only: (!only.is_empty()).then_some(only) };
        self.at_depth(&s, universe, key, depth)
    }
    fn eval_derived_at(
        &self,
        m: &Measure,
        d: &Derived,
        extra: Option<&Filter>,
        universe: &str,
        key: &str,
        depth: usize,
    ) -> Found {
        let a = self.eval_derived_part_at(&d.left, extra, universe, key, depth);
        let b = self.eval_derived_part_at(&d.right, extra, universe, key, depth);
        Self::combine_derived(m, d.op, a, b)
    }
    fn eval_derived_part_qty(&self, part: &DerivedPart, base: &Quantity, depth: usize) -> Found {
        let mut only = part.scalar.only.clone().unwrap_or_default();
        if let Some(o) = &base.scalar.only {
            for (k, v) in o {
                only.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if let Some((n, col)) = &part.over {
            if *n == 0 || *n > crate::rules::MAX_WINDOW {
                return Found::Nothing(format!("window over {col} must be between 1 and {}", crate::rules::MAX_WINDOW));
            }
            let cur_val = base.at.as_ref().and_then(|f| f.get(col)).or_else(|| only.get(col)).cloned();
            let Some(cur_num) = cur_val.as_ref().and_then(number) else {
                return Found::Nothing(format!("window over {col} needs a point for {col}"));
            };
            let mut total = Interval::point(Rat::zero());
            let mut total_aff = Some(AffineRat::constant(Rat::zero()));
            for offset in 0..*n {
                let pt = Num(cur_num - offset as f64).json();
                let mut q_only = only.clone();
                let q_at = if base.over.is_some() {
                    q_only.insert(col.clone(), pt);
                    base.at.clone()
                } else {
                    let mut at = base.at.clone().unwrap_or_default();
                    at.insert(col.clone(), pt);
                    Some(at)
                };
                let q = Quantity {
                    summary: None,
                    scalar: Scalar { measure: part.scalar.measure.clone(), only: (!q_only.is_empty()).then_some(q_only) },
                    at: q_at,
                    over: base.over.clone(),
                    scope: base.scope.clone(),
                    except: base.except.clone(),
                    subset: base.subset.clone(),
                    top: base.top.clone(),
                };
                let found = self.quantity_depth(&q, depth);
                match found.range() {
                    Some(iv) => {
                        total = total.plus(&iv);
                        total_aff = total_aff.zip(found.affine()).map(|(a, b)| a.add(b));
                    }
                    None => return Found::Nothing(format!("missing point in {n}-{col} window")),
                }
            }
            return Found::number(total_aff.as_ref().map_or(total, AffineRat::to_interval), total_aff, None);
        }
        let q = Quantity {
            summary: None,
            scalar: Scalar { measure: part.scalar.measure.clone(), only: (!only.is_empty()).then_some(only) },
            at: base.at.clone(),
            over: base.over.clone(),
            scope: base.scope.clone(),
            except: base.except.clone(),
            subset: base.subset.clone(),
            top: base.top.clone(),
        };
        self.quantity_depth(&q, depth)
    }
    pub fn apply_qualifiers(&self, x: &mut Members, over: &str, except: &[Json], subset: &[Condition]) -> Result<(), String> {
        if !except.is_empty() {
            let excl: HashSet<String> = except.iter().map(text).collect();
            // the size of the set counts each of them out
            let here = |k: &&String| x.list.iter().any(|m| m.key == **k) || x.lacking.iter().any(|(l, _)| l == *k);
            if let Some(k) = excl.iter().filter(|k| !here(k)).min() {
                return Err(format!("{k} is not in the set: it cannot be left out of it"));
            }
            x.list.retain(|m| !excl.contains(&m.key));
            x.lacking.retain(|(k, _)| !excl.contains(k));
        }
        if !subset.is_empty() {
            if !x.lacking.is_empty() {
                return Err(format!("missing {} for where filter", list(&x.lacking_names())));
            }
            let mut kept = vec![];
            let mut open = vec![];
            for m in std::mem::take(&mut x.list) {
                match all(subset.iter().map(|c| self.condition(c, over, &m.key))) {
                    Some(true) => kept.push(m),
                    Some(false) => {}
                    None => open.push(m.name),
                }
            }
            if !open.is_empty() {
                return Err(format!("where filter is not decided for {}", list(&open)));
            }
            x.list = kept;
        }
        Ok(())
    }
    pub fn quantity(&self, q: &Quantity) -> Found {
        self.quantity_depth(q, 0)
    }
    fn quantity_depth(&self, q: &Quantity, depth: usize) -> Found {
        const MAX_DERIVED_DEPTH: usize = 32;
        if depth > MAX_DERIVED_DEPTH {
            return Found::Nothing(format!("derived measure \"{}\" exceeded recursion limit", q.scalar.measure));
        }
        let m = self.of(&q.scalar);
        if let Some(d) = &m.derived
            && q.summary.is_none()
        {
            let a = self.eval_derived_part_qty(&d.left, q, depth + 1);
            let b = self.eval_derived_part_qty(&d.right, q, depth + 1);
            return Self::combine_derived(m, d.op, a, b);
        }
        if let Some(why) = self.outside(&q.scalar, q.at.as_ref()) {
            return Found::Nothing(why);
        }
        let table = match self.table(&m.data, &m.joins) {
            Ok(t) => t,
            Err(why) => return Found::Nothing(why),
        };
        let mine = |r: &&Row| matches(r, q.scalar.only.as_ref()) && matches(r, m.only.as_ref());
        if let Some(at) = &q.at {
            let here = |r: &&Row| mine(r) && matches(r, Some(at));
            // the rows that may be of the place, when a column of it tells which
            let some = at.iter().find_map(|(column, want)| Some((column, spelt(want)?)));
            let own: Vec<&Row> = match some {
                Some((column, texts)) => {
                    let places = self.ready().places(&table, &m.data, &m.joins, column);
                    let mut all: Vec<usize> = texts.iter().filter_map(|t| places.get(t)).flatten().copied().collect();
                    all.sort_unstable();
                    all.into_iter().map(|i| &table[i]).filter(here).collect()
                }
                None => table.iter().filter(here).collect(),
            };
            // a place is one row of the data, unless the measure adds up the rows of that place by construction
            if own.len() > 1 && m.leader.is_none() && !m.rows && m.sum.is_none() && m.distinct.is_none() {
                return Found::Nothing(format!("{} rows match {}: name one place, or add a universe", own.len(), json(at)));
            }
            return self.value_of(m, &own);
        }
        let rows = table.iter().filter(mine);
        let over = q.over.as_deref().unwrap_or_default();
        if let (Some(s), None) = (&q.summary, &q.top) {
            let set = Set { over: over.to_owned(), scope: q.scope.clone(), except: q.except.clone(), subset: q.subset.clone() };
            if let Some(x) = self.summary_in_order(s, &q.scalar, &set) {
                return Found::Number(x, None, None);
            }
        }
        let mut x = self.members(over, q.scope.as_ref());
        if let Some(p) = x.problem {
            return Found::Nothing(p);
        }
        if let Err(why) = self.apply_qualifiers(&mut x, over, &q.except, &q.subset) {
            return Found::Nothing(why);
        }
        if let Some(t) = &q.top
            && let Err(why) = self.keep_top(&mut x, t, over)
        {
            return Found::Nothing(why);
        }
        if let Some(s) = &q.summary {
            return self.summary(s, &q.scalar, over, &x);
        }
        if !x.lacking.is_empty() {
            return Found::Nothing(format!("missing {}", list(&x.lacking_names())));
        }
        let column = self.universe(over).key_in(&m.data);
        let keys: HashSet<&str> = x.list.iter().map(|m| m.key.as_str()).collect();
        let (mut own, mut present) = (vec![], HashSet::new());
        for r in rows {
            let k = r.get(column).map(text).unwrap_or_default();
            if keys.contains(k.as_str()) {
                own.push(r);
                present.insert(k);
            }
        }
        if m.absent.is_none() {
            let gone: Vec<&str> = x.list.iter().filter(|m| !present.contains(&m.key)).map(|m| m.name.as_str()).collect();
            if !gone.is_empty() {
                return Found::Nothing(format!(
                    "{} of {} without a row in {}: {}",
                    gone.len(),
                    x.list.len(),
                    m.data,
                    list(&gone)
                ));
            }
        }
        self.value_of(m, &own)
    }
    /// Leaves the first (or last) n: the cut has to be clear, a tie across it has no top/bottom n.
    pub fn keep_top(&self, x: &mut Members, top: &Top, over: &str) -> Result<(), String> {
        let Ok(n) = usize::try_from(top.n) else {
            return Err(format!("the top/bottom count {} is too large", top.n));
        };
        if n == 0 {
            return Err("the top/bottom count must be at least 1".into());
        }
        let which = if top.bottom { "bottom" } else { "top" };
        let mut open = x.lacking_names();
        x.lacking.clear();
        let mut all = vec![];
        for m in std::mem::take(&mut x.list) {
            match self.at(&top.by, over, &m.key).range() {
                Some(v) => all.push((v, m)),
                None => open.push(m.name),
            }
        }
        if !open.is_empty() {
            return Err(format!("no {} for {}: the {which} {n} is open", top.by.measure, list(&open)));
        }
        if all.len() < n {
            return Err(format!("only {} entities available for {which} {n}", all.len()));
        }
        if top.bottom {
            all.sort_by(|a, b| a.0.lo.cmp(&b.0.lo));
        } else {
            all.sort_by(|a, b| b.0.lo.cmp(&a.0.lo));
        }
        if let (Some(last), Some(next)) = (all.get(n - 1), all.get(n)) {
            let clear = if top.bottom {
                let most_in = all[..n].iter().map(|a| &a.0.hi).max().cloned().unwrap_or(Exact::NegInf);
                let least_out = all[n..].iter().map(|a| &a.0.lo).min().cloned().unwrap_or(Exact::PosInf);
                least_out > most_in
            } else {
                let least = all[..n].iter().map(|a| &a.0.lo).min().cloned().unwrap_or(Exact::PosInf);
                let most = all[n..].iter().map(|a| &a.0.hi).max().cloned().unwrap_or(Exact::NegInf);
                least > most
            };
            if !clear {
                return Err(format!(
                    "{} and {} are not told apart by {}: the {which} {n} is open",
                    last.1.name, next.1.name, top.by.measure
                ));
            }
        }
        x.list = all.into_iter().take(n).map(|a| a.1).collect();
        Ok(())
    }
    /// The entities without a value widen the answer: they may fall anywhere.
    pub fn summary(&self, s: &Summary, scalar: &Scalar, over: &str, x: &Members) -> Found {
        let (mut values, mut missing) = (vec![], x.lacking_names());
        for m in &x.list {
            let found = self.at(scalar, over, &m.key);
            match found.range() {
                Some(v) => values.push((v, found.affine().cloned(), m)),
                None => missing.push(m.name.clone()),
            }
        }
        let n = values.len() + missing.len();
        let at_part = |p: Rat| {
            let side = |pick: fn(&Interval) -> &Exact, unknown: Exact| -> Exact {
                let mut v: Vec<Exact> =
                    values.iter().map(|(i, _, _)| pick(i).clone()).chain(missing.iter().map(|_| unknown.clone())).collect();
                v.sort();
                quantile(n, &p, |i| v[i].clone())
            };
            Found::Number(Interval { lo: side(|i| &i.lo, Exact::NegInf), hi: side(|i| &i.hi, Exact::PosInf) }, None, None)
        };
        if n == 0 {
            return Found::Nothing("nobody to summarize".into());
        }
        let weights: Vec<Rat> = match s {
            Summary::Median => return at_part(Rat::from_u64(50)),
            Summary::Percentile(p) => {
                return at_part(Rat::from_f64(p.0).unwrap_or_else(Rat::zero));
            }
            Summary::Highest => {
                if values.is_empty() {
                    return Found::Nothing(format!("no value for {}", list(&missing)));
                }
                let lo = values.iter().map(|(i, _, _)| &i.lo).max().cloned().unwrap_or(Exact::NegInf);
                let hi = if missing.is_empty() {
                    values.iter().map(|(i, _, _)| &i.hi).max().cloned().unwrap_or(Exact::NegInf)
                } else {
                    Exact::PosInf
                };
                return Found::Number(Interval { lo, hi }, None, None);
            }
            Summary::Lowest => {
                if values.is_empty() {
                    return Found::Nothing(format!("no value for {}", list(&missing)));
                }
                let hi = values.iter().map(|(i, _, _)| &i.hi).min().cloned().unwrap_or(Exact::PosInf);
                let lo = if missing.is_empty() {
                    values.iter().map(|(i, _, _)| &i.lo).min().cloned().unwrap_or(Exact::PosInf)
                } else {
                    Exact::NegInf
                };
                return Found::Number(Interval { lo, hi }, None, None);
            }
            _ if !missing.is_empty() => return Found::Nothing(format!("no value for {}", list(&missing))),
            Summary::Mean => vec![Rat::one(); n],
            Summary::WeightedMean(w) => {
                let mut out = vec![];
                for (_, _, m) in &values {
                    match self.at(w, over, &m.key).range().filter(|w| w.is_point()) {
                        Some(w) => match w.lo.as_fin() {
                            Some(r) if !r.is_neg() => out.push(r.clone()),
                            Some(_) => return Found::Nothing(format!("the weight of {} is negative", m.name)),
                            None => return Found::Nothing(format!("no exact weight for {}", m.name)),
                        },
                        None => return Found::Nothing(format!("no exact weight for {}", m.name)),
                    }
                }
                out
            }
        };
        let total = weights.iter().fold(Rat::zero(), |acc, w| acc.add(w));
        if !total.is_pos() {
            return Found::Nothing("the weights add up to zero".into());
        }
        let inv_total = Rat::one().div(&total).unwrap();
        let mean = |pick: fn(&Interval) -> &Exact| -> Exact {
            let sum = values.iter().zip(&weights).fold(Exact::Fin(Rat::zero()), |acc, ((v, _, _), w)| acc.add(&pick(v).scale(w)));
            sum.scale(&inv_total)
        };
        let aff = values
            .iter()
            .zip(&weights)
            .try_fold(AffineRat::constant(Rat::zero()), |acc, ((_, a, _), w)| Some(acc.add(&a.as_ref()?.scale(w))))
            .map(|a| a.scale(&inv_total));
        Found::number(
            aff.as_ref().map_or_else(|| Interval { lo: mean(|i| &i.lo), hi: mean(|i| &i.hi) }, AffineRat::to_interval),
            aff,
            None,
        )
    }
    fn operand(&self, o: &Operand, unit: &str) -> Option<Interval> {
        match o {
            Operand::Number(n) => Rat::from_f64(n.0).map(Interval::point),
            Operand::Exact { exact } => Rat::parse_decimal(exact).map(Interval::point),
            Operand::Ratio { ratio: (a, b) } => {
                let ra = Rat::from_f64(a.0)?;
                let rb = Rat::from_f64(b.0)?;
                hundred(unit).mul(&ra).div(&rb).map(Interval::point)
            }
            Operand::ValueOf { number } => self.entries.get(number).and_then(Entry::exact_rat).map(Interval::point),
            Operand::Quantity(q) => self.quantity(q).range(),
        }
    }
    fn bounded(&self, x: &Interval, b: &Bounds, unit: &str) -> Tri {
        all(b.given().map(|(s, o)| {
            let y = self.operand(o, unit)?;
            match s {
                Sign::Gt => x.greater(&y),
                Sign::Gte => x.at_least(&y),
                Sign::Lt => y.greater(x),
                Sign::Lte => y.at_least(x),
                Sign::Equals => x.equal(&y),
            }
        }))
    }
    /// Whether a condition holds, with each measure as `read` finds it.
    fn on_value(&self, c: &Measured, read: impl Fn(&Scalar) -> Found) -> Tri {
        let v = &read(&c.scalar);
        if let Some(a) = &c.against {
            return same_names(v, &read(&a.scalar), a.is);
        }
        if !c.named() {
            return self.bounded(&v.printed(c.decimals)?, &c.bounds, &self.of(&c.scalar).unit);
        }
        let Found::Names(names) = v else { return None };
        Some(
            c.is.as_ref().is_none_or(|is| names.len() == 1 && is.list().contains(&names[0]))
                && c.among.as_ref().is_none_or(|a| names.contains(a))
                && (!c.tied || names.len() > 1),
        )
    }
    fn condition(&self, c: &Condition, universe: &str, key: &str) -> Tri {
        let mut visiting = HashSet::new();
        self.condition_inner(c, universe, key, &mut visiting)
    }
    fn condition_inner<'b>(&self, c: &'b Condition, universe: &str, key: &str, visiting: &mut HashSet<&'b str>) -> Tri
    where
        'a: 'b,
    {
        match c {
            Condition::Not { not } => self.condition_inner(not, universe, key, visiting).map(|t| !t),
            Condition::And { and } => all(and.iter().map(|c| self.condition_inner(c, universe, key, visiting))),
            Condition::Or { or } => any(or.iter().map(|c| self.condition_inner(c, universe, key, visiting))),
            Condition::Term { term } => {
                if !visiting.insert(term.as_str()) {
                    return None;
                }
                let res = all(self
                    .v
                    .terms
                    .get(term)
                    .map_or(&[][..], |t| &t.conditions)
                    .iter()
                    .map(|c| self.condition_inner(c, universe, key, visiting)));
                visiting.remove(term.as_str());
                res
            }
            Condition::Row { row } => {
                let Some(first_row) = row.first() else {
                    return Some(true);
                };
                let (first, u) = (self.of(&first_row.scalar), self.universe(universe));
                let g = match self.grouped(&first.data, &first.joins, u.key_in(&first.data)) {
                    Ok(g) => g,
                    Err(_) => return None,
                };
                let rows = g.at(key);
                if rows.is_empty() && first.partial.is_none() {
                    return first.absent.is_some().then_some(false);
                }
                let seen = any(rows.iter().map(|r| {
                    let outside = |s: &Scalar| !matches(r, s.only.as_ref()) || !matches(r, self.of(s).only.as_ref());
                    if row.iter().flat_map(Measured::scalars).any(outside) {
                        return Some(false);
                    }
                    all(row.iter().map(|x| self.on_value(x, |s| self.value_of(self.of(s), &[*r]))))
                }));
                // a partial extract shows a row that meets the condition; that none meets it, it cannot show
                if seen == Some(true) || first.partial.is_none() { seen } else { None }
            }
            Condition::Previous { direction, scalar, previous, bounds, percent, decimals } => {
                let u = self.universe(universe);
                let table = self.table(&u.data, &u.joins).ok()?;
                let mut pts: Vec<(Option<f64>, String)> = table
                    .iter()
                    .filter(|r| matches(r, u.only.as_ref()))
                    .filter_map(|r| r.get(previous).filter(|v| !v.is_null()))
                    .map(|v| (number(v), text(v)))
                    .collect();
                pts.sort_by(|a, b| match (a.0, b.0) {
                    (Some(x), Some(y)) => x.total_cmp(&y).then_with(|| a.1.cmp(&b.1)),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => a.1.cmp(&b.1),
                });
                pts.dedup_by(|a, b| a.1 == b.1);
                let pos = pts.iter().position(|(_, k)| k == key)?;
                if pos == 0 {
                    return None;
                }
                let prev_key = &pts[pos - 1].1;
                let a = self.at(scalar, universe, prev_key).printed(*decimals)?;
                let b = self.at(scalar, universe, key).printed(*decimals)?;
                let dir_ok = match direction {
                    Direction::Rise => b.greater(&a),
                    Direction::Fall => a.greater(&b),
                    Direction::Change => Some(true),
                };
                let delta = match direction {
                    Direction::Fall => a.minus(&b),
                    Direction::Rise | Direction::Change => b.minus(&a),
                };
                let mag_ok = if *percent {
                    let pct = delta.over(&a)?.scale(&Rat::from_u64(100));
                    self.bounded(&pct, bounds, "%")
                } else {
                    self.bounded(&delta, bounds, &self.of(scalar).unit)
                };
                all([dir_ok, mag_ok])
            }
            Condition::Change { from, to, bounds, decimals } => {
                self.bounded(&self.change(from, to, universe, key, *decimals)?, bounds, &self.of(from).unit)
            }
            Condition::Measured(m) => self.on_value(m, |s| self.at(s, universe, key)),
        }
    }
    /// Evaluate a movement's start and end quantities.
    fn movement_endpoints(&self, m: &Movement) -> (Found, Found) {
        let make = |pt: &Filter| {
            let mut at = m.scalar.only.clone().unwrap_or_default();
            for (k, v) in pt {
                at.insert(k.clone(), v.clone());
            }
            Quantity {
                summary: None,
                scalar: Scalar { measure: m.scalar.measure.clone(), only: None },
                at: Some(at),
                over: None,
                scope: None,
                except: vec![],
                subset: vec![],
                top: None,
            }
        };
        let (q_from, q_to) = (make(&m.from), make(&m.to));
        let eval_side = |q: &Quantity| {
            let meas = self.of(&q.scalar);
            if meas.derived.is_some() {
                return self.quantity(q);
            }
            if let Some(why) = self.outside(&q.scalar, q.at.as_ref()) {
                return Found::Nothing(why);
            }
            let table = match self.table(&meas.data, &meas.joins) {
                Ok(t) => t,
                Err(why) => return Found::Nothing(why),
            };
            let own: Vec<&Row> = table.iter().filter(|r| matches(r, meas.only.as_ref()) && matches(r, q.at.as_ref())).collect();
            self.value_of(meas, &own)
        };
        (eval_side(&q_from), eval_side(&q_to))
    }
    /// The difference between two periods at one entity; with decimals, between the two printed values.
    fn change(&self, from: &Scalar, to: &Scalar, universe: &str, key: &str, decimals: Option<u32>) -> Option<Interval> {
        Some(self.at(to, universe, key).printed(decimals)?.minus(&self.at(from, universe, key).printed(decimals)?))
    }

    /// The answer of an operator that gives a number: against the printed value, the bounds, or both.
    fn answer(
        &self,
        entry: &Entry,
        x: Interval,
        unit: &str,
        bounds: Option<&Bounds>,
        stored: Option<Stored>,
        evidence: Vec<String>,
    ) -> Evaluation {
        *self.seen.borrow_mut() = Some((x.clone(), stored.as_ref().map(|s| (s.value.clone(), s.decimals)), unit.to_owned()));
        let shown = stored
            .as_ref()
            .filter(|s| entry.decimals.is_some_and(|d| d == s.decimals))
            .map_or_else(|| x.clone(), |s| Interval::point(s.value.clone()));
        let t = all([
            bounds.map_or(Some(true), |b| self.bounded(&x, b, unit)),
            entry.exact_rat().map_or(Some(true), |v| match entry.decimals {
                None => shown.equal(&Interval::point(v)),
                Some(d) => shown.round(d).equal(&Interval::point(v.round(d))),
            }),
        ]);
        let places = entry.decimals.or((x.lo.is_integer() && x.hi.is_integer()).then_some(0));
        let reasons = if t.is_none() { vec!["the data give a range that does not decide it".into()] } else { vec![] };
        let shown_display = stored.map_or(x, |s| Interval::point(s.value));
        Evaluation::new(t, format!("{}{}", span(&shown_display, places), if unit == "%" { "%" } else { "" }), evidence, reasons)
    }
    fn run(&self, entry: &Entry, claim: &Claim) -> Evaluation {
        let need = |q: &Quantity, v: &Found| {
            let place =
                q.at.as_ref()
                    .map_or_else(|| format!("over {}", q.over.as_deref().unwrap_or_default()), |f| format!("at {}", json(f)));
            Evaluation::blocked(format!(
                "{} {place}: {}",
                q.scalar.measure,
                if let Found::Nothing(why) = v { why } else { "no value" }
            ))
        };
        match claim {
            Claim::Rank { set, by, order, who, position, ties, decimals } => {
                self.rank(set, by, *order, who, *position, ties, *decimals)
            }
            Claim::Value { of, is, text } => match self.quantity(of) {
                Found::Names(names) => {
                    let printed = entry.value.as_ref().and_then(Json::as_str).map(str::to_owned);
                    let want: Vec<String> = if entry.kind == Kind::Label {
                        printed.into_iter().collect()
                    } else {
                        text.as_ref().map_or(vec![], |t| t.list().to_vec())
                    };
                    Evaluation::new(
                        Some(names.len() == want.len() && want.iter().all(|w| names.contains(w))),
                        names.join(" = "),
                        if names.len() > 1 { vec!["a tie".into()] } else { vec![] },
                        vec![],
                    )
                }
                Found::Day(day) => {
                    Evaluation::new(Some(entry.value.as_ref().and_then(Json::as_str) == Some(&day)), day, vec![], vec![])
                }
                Found::Number(x, _, stored) => self.answer(entry, x, &self.of(&of.scalar).unit, is.as_ref(), stored, vec![]),
                v => need(of, &v),
            },
            Claim::Compare { left, right, is, decimals } => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                if self.of(&left.scalar).unit == "text" {
                    let Found::Names(x) = &a else { return need(left, &a) };
                    let Found::Names(y) = &b else { return need(right, &b) };
                    let shown = format!("{} against {}", x.join(" = "), y.join(" = "));
                    return Evaluation::new(same_names(&a, &b, *is), shown, vec![], vec![]);
                }
                let exact_diff_zero = a.affine().zip(b.affine()).is_some_and(|(ax, by)| {
                    let d = ax.sub(by).to_interval();
                    d.is_point() && d.lo == Exact::Fin(Rat::zero())
                });
                let Some(x) = a.printed(*decimals) else { return need(left, &a) };
                let Some(y) = b.printed(*decimals) else { return need(right, &b) };
                let t = if exact_diff_zero {
                    match is {
                        Relation::Equal => Some(true),
                        Relation::Greater | Relation::Less | Relation::Different => Some(false),
                    }
                } else {
                    match is {
                        Relation::Equal => x.equal(&y),
                        Relation::Different => x.equal(&y).map(|t| !t),
                        Relation::Greater => x.greater(&y),
                        Relation::Less => y.greater(&x),
                    }
                };
                Evaluation::new(
                    t,
                    format!("{} against {}", span(&x, *decimals), span(&y, *decimals)),
                    vec![],
                    if t.is_none() { vec!["the two ranges overlap".into()] } else { vec![] },
                )
            }
            Claim::Difference { left, right, less, unit, is } => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                let Some(x) = a.range() else { return need(left, &a) };
                let Some(y) = b.range() else { return need(right, &b) };
                let (high, low) = if *less { (&b, &a) } else { (&a, &b) };
                let Some(delta) = high.minus(low) else { return need(left, &a) };
                let zero_pt = Interval::point(Rat::zero());
                let mut evidence = vec![format!("{} against {}", span(&x, None), span(&y, None))];
                let larger = delta.greater(&zero_pt);
                if larger == Some(false) {
                    evidence.push(
                        if delta.equal(&zero_pt) == Some(true) {
                            "the two are equal"
                        } else if *less {
                            "the first side is the larger"
                        } else {
                            "the second side is the larger"
                        }
                        .into(),
                    )
                }
                let (value, unit) = if *unit == Some(CountAs::Percent) {
                    match apart(&delta, &x, &y, *less) {
                        Ok(r) => (r, "%"),
                        Err(why) => return Evaluation::blocked(why),
                    }
                } else {
                    (delta, self.of(&left.scalar).unit.as_str())
                };
                // "fewer than 1 000 more" still says that there is more
                directed(self.answer(entry, value, unit, is.as_ref(), None, evidence), larger)
            }
            Claim::Change { from: p, to: q, is, .. }
            | Claim::Times { right: p, left: q, is }
            | Claim::Share { whole: p, part: q, is } => {
                let (a, b) = (self.quantity(p), self.quantity(q));
                let Some(x) = a.range() else { return need(p, &a) };
                let Some(y) = b.range() else { return need(q, &b) };
                let evidence = vec![format!(
                    "{} {} {}",
                    span(&y, None),
                    if matches!(claim, Claim::Change { .. }) { "after" } else { "against" },
                    span(&x, None)
                )];
                // a fall is said without its sign: the value is turned, and the direction is proved apart
                let turned = matches!(claim, Claim::Change { direction: Some(Direction::Fall), .. });
                let directional = matches!(claim, Claim::Change { direction: Some(_), .. });
                let answer = |x: Interval, unit: &str, evidence| {
                    let x = if turned { Interval::point(Rat::zero()).minus(&x) } else { x };
                    self.answer(entry, x, unit, is.as_ref(), None, evidence)
                };
                let moved = if directional {
                    let (after, before) = if turned { (&a, &b) } else { (&b, &a) };
                    after.minus(before).and_then(|d| d.greater(&Interval::point(Rat::zero())))
                } else {
                    Some(true)
                };
                if let Claim::Change { unit: ChangeAs::Points, .. } = claim {
                    let delta = b.affine().zip(a.affine()).map_or_else(|| y.minus(&x), |(ay, ax)| ay.sub(ax).to_interval());
                    return directed(answer(delta, &self.of(&p.scalar).unit, evidence), moved);
                }
                let zero = Exact::Fin(Rat::zero());
                if matches!(claim, Claim::Share { .. }) && (y.lo < zero || x.lo <= zero) {
                    return Evaluation::blocked("the denominator is not positive");
                }
                let Some(r) = y.over(&x) else { return Evaluation::blocked("the denominator may be zero") };
                let one = Exact::Fin(Rat::one());
                let h100 = Rat::from_u64(100);
                match claim {
                    Claim::Share { .. } if r.lo > one => {
                        Evaluation { evidence, ..Evaluation::refused(vec!["share: the part is larger than the whole".into()]) }
                    }
                    Claim::Share { .. } => answer(r.scale(&h100), "%", evidence),
                    Claim::Change { unit: ChangeAs::Percent, .. } => {
                        if directional && x.lo <= zero {
                            return Evaluation::blocked("a rise or a fall in percent starts from a value above zero");
                        }
                        directed(answer(r.minus(&Interval::point(Rat::one())).scale(&h100), "%", evidence), moved)
                    }
                    _ => answer(r, "x", evidence),
                }
            }
            Claim::Movement { movement: m, unit, is } => {
                let (a, b) = self.movement_endpoints(m);
                let Some(x) = a.range() else {
                    return Evaluation::blocked(format!(
                        "{} at {}: {}",
                        m.scalar.measure,
                        json(&m.from),
                        if let Found::Nothing(w) = a { w } else { "no value".into() }
                    ));
                };
                let Some(y) = b.range() else {
                    return Evaluation::blocked(format!(
                        "{} at {}: {}",
                        m.scalar.measure,
                        json(&m.to),
                        if let Found::Nothing(w) = b { w } else { "no value".into() }
                    ));
                };
                let evidence = vec![format!("{} after {}", span(&y, None), span(&x, None))];
                let delta = match m.direction {
                    Direction::Fall => {
                        a.affine().zip(b.affine()).map_or_else(|| x.minus(&y), |(ax, by)| ax.sub(by).to_interval())
                    }
                    Direction::Rise | Direction::Change => {
                        b.affine().zip(a.affine()).map_or_else(|| y.minus(&x), |(by, ax)| by.sub(ax).to_interval())
                    }
                };
                let dir_ok = match m.direction {
                    Direction::Rise => b.affine().zip(a.affine()).map_or_else(
                        || y.greater(&x),
                        |(by, ax)| by.sub(ax).to_interval().greater(&Interval::point(Rat::zero())),
                    ),
                    Direction::Fall => a.affine().zip(b.affine()).map_or_else(
                        || x.greater(&y),
                        |(ax, by)| ax.sub(by).to_interval().greater(&Interval::point(Rat::zero())),
                    ),
                    Direction::Change => Some(true),
                };
                let (val, unit_str) = match unit {
                    MoveUnit::Percent => {
                        let Some(r) = delta.over(&x) else { return Evaluation::blocked("the denominator may be zero") };
                        (r.scale(&Rat::from_u64(100)), "%")
                    }
                    MoveUnit::Points => (delta, "points"),
                    MoveUnit::Units => (delta, self.of(&m.scalar).unit.as_str()),
                };
                let mut e = self.answer(entry, val, unit_str, is.as_ref(), None, evidence);
                match dir_ok {
                    Some(false) => {
                        e.verdict = Verdict::False;
                        e.reasons.clear();
                    }
                    None if e.verdict == Verdict::True => {
                        e.verdict = Verdict::Unproven;
                        e.reasons.push("the data give a range that does not decide the direction".into());
                    }
                    _ => {}
                }
                e
            }
            Claim::CompareMovements { left, right, is, decimals } => {
                let eval_one = |m: &Movement| -> Result<(Interval, Tri), Evaluation> {
                    let (a, b) = self.movement_endpoints(m);
                    let x = a
                        .printed(*decimals)
                        .ok_or_else(|| Evaluation::blocked(format!("{} at {}: no value", m.scalar.measure, json(&m.from))))?;
                    let y = b
                        .printed(*decimals)
                        .ok_or_else(|| Evaluation::blocked(format!("{} at {}: no value", m.scalar.measure, json(&m.to))))?;
                    let dir_ok = match m.direction {
                        Direction::Rise => y.greater(&x),
                        Direction::Fall => x.greater(&y),
                        Direction::Change => Some(true),
                    };
                    let delta = match m.direction {
                        Direction::Fall => x.minus(&y),
                        Direction::Rise | Direction::Change => y.minus(&x),
                    };
                    Ok((delta, dir_ok))
                };
                let (x, dir_l) = match eval_one(left) {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                let (y, dir_r) = match eval_one(right) {
                    Ok(v) => v,
                    Err(e) => return e,
                };
                let rel_ok = match is {
                    Relation::Equal => x.equal(&y),
                    Relation::Different => x.equal(&y).map(|t| !t),
                    Relation::Greater => x.greater(&y),
                    Relation::Less => y.greater(&x),
                };
                let t = all([dir_l, dir_r, rel_ok]);
                let reasons = if t.is_none() {
                    if rel_ok.is_none() {
                        vec!["the two ranges overlap".into()]
                    } else {
                        vec!["the data give a range that does not decide the direction".into()]
                    }
                } else {
                    vec![]
                };
                Evaluation::new(t, format!("{} against {}", span(&x, *decimals), span(&y, *decimals)), vec![], reasons)
            }
            Claim::Count { set, conditions, .. }
            | Claim::Every { set, conditions }
            | Claim::Some { set, conditions }
            | Claim::None { set, conditions }
            | Claim::Most { set, conditions }
            | Claim::Only { set, conditions, .. } => self.over(entry, claim, set, conditions),
            Claim::Quote { text, doc, text_sha256, normalize, offset, said_by, .. } => {
                let found = self.eval_quote(text, doc, text_sha256, *normalize, *offset);
                self.named(found, doc, said_by.as_deref())
            }
            Claim::Absence { target, searches, reason } => self.eval_absence(target, searches, reason.as_deref()),
            Claim::Reference { citation, doi, url, snapshot_sha256, accessed, doc } => self.eval_reference(
                citation,
                doi.as_deref(),
                url.as_deref(),
                snapshot_sha256,
                accessed.as_deref(),
                doc.as_deref(),
            ),
            Claim::Adjudication { subject, coders, verdicts, decision, adjudicator, at, agreed, total, min_agreement } => self
                .eval_adjudication(
                    subject,
                    coders,
                    verdicts,
                    decision,
                    adjudicator.as_deref(),
                    at.as_deref(),
                    *agreed,
                    *total,
                    *min_agreement,
                ),
        }
    }
    fn normalize_ws(s: &str) -> String {
        use unicode_normalization::UnicodeNormalization;
        let nfc: String = s.nfc().collect();
        nfc.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    fn eval_quote(&self, quote: &str, doc: &str, text_sha256: &str, normalize: bool, offset: Option<u64>) -> Evaluation {
        use unicode_normalization::UnicodeNormalization;
        let Some(raw) = self.rows.document(doc) else {
            return Evaluation::blocked(format!("archived document \"{doc}\" was not provided"));
        };
        let actual = crate::prints::sha256(raw.as_bytes());
        if actual != text_sha256 {
            return Evaluation::new(
                Verdict::False,
                "document sha256 mismatch",
                vec![format!("declared={text_sha256}"), format!("actual={actual}")],
                vec![format!("E402: document \"{doc}\" text_sha256 mismatch: declared {text_sha256}, got {actual}")],
            );
        }
        let (haystack, needle) = if normalize {
            (Self::normalize_ws(raw), Self::normalize_ws(quote))
        } else {
            (raw.nfc().collect::<String>(), quote.nfc().collect::<String>())
        };
        if let Some(want_off) = offset {
            let off = want_off as usize;
            let hay_chars: Vec<char> = haystack.chars().collect();
            let needle_chars: Vec<char> = needle.chars().collect();
            if off <= hay_chars.len()
                && off + needle_chars.len() <= hay_chars.len()
                && hay_chars[off..off + needle_chars.len()] == needle_chars[..]
            {
                return Evaluation::new(
                    Verdict::True,
                    format!("matched at offset {off}"),
                    vec![format!("doc={doc}"), format!("sha256={actual}"), format!("offset={off}")],
                    vec![],
                );
            }
            return Evaluation::new(
                Verdict::False,
                format!("quote mismatch at offset {off}"),
                vec![format!("doc={doc}"), format!("sha256={actual}")],
                vec![format!("quote does not match at character offset {off}")],
            );
        }
        if let Some(byte_idx) = haystack.find(&needle) {
            let char_off = haystack[..byte_idx].chars().count();
            Evaluation::new(
                Verdict::True,
                format!("matched at offset {char_off}"),
                vec![format!("doc={doc}"), format!("sha256={actual}"), format!("offset={char_off}")],
                vec![],
            )
        } else {
            Evaluation::new(
                Verdict::False,
                "quote not found",
                vec![format!("doc={doc}"), format!("sha256={actual}")],
                vec!["quoted text does not appear in the archived document".into()],
            )
        }
    }
    /// A speech has who said it: the words are in the archived text, and so is the name.
    fn named(&self, found: Evaluation, doc: &str, who: Option<&str>) -> Evaluation {
        let (Some(who), Some(raw), Verdict::True) = (who, self.rows.document(doc), found.verdict) else { return found };
        let low = |s: &str| Self::normalize_ws(s).to_lowercase();
        if low(raw).contains(&low(who)) {
            return found;
        }
        Evaluation::blocked(format!("the words are in \"{doc}\", which does not name {who}"))
    }
    fn eval_absence(&self, target: &str, searches: &[SearchLog], reason: Option<&str>) -> Evaluation {
        let needle = Self::normalize_ws(target).to_lowercase();
        let mut evidence = Vec::new();
        let mut verified_artifacts = 0usize;
        for s in searches {
            let doc_text = if let Some(doc_id) = &s.doc {
                match self.rows.document(doc_id) {
                    Some(t) => Some((doc_id.as_str(), t)),
                    None => {
                        return Evaluation::blocked(format!("archived search artifact \"{doc_id}\" was not provided"));
                    }
                }
            } else {
                self.rows.document(&s.url).map(|t| (s.url.as_str(), t))
            };
            if let Some((label, raw)) = doc_text {
                let actual = crate::prints::sha256(raw.as_bytes());
                if actual != s.sha256 {
                    return Evaluation::new(
                        Verdict::False,
                        "search artifact sha256 mismatch",
                        vec![format!("artifact={label}"), format!("declared={}", s.sha256), format!("actual={actual}")],
                        vec![format!("E402: search artifact \"{label}\" sha256 mismatch: declared {}, got {actual}", s.sha256)],
                    );
                }
                let hay = Self::normalize_ws(raw).to_lowercase();
                if let Some(byte_idx) = hay.find(&needle) {
                    let char_off = hay[..byte_idx].chars().count();
                    return Evaluation::new(
                        Verdict::False,
                        format!("contradicting match at offset {char_off}"),
                        vec![format!("artifact={label}"), format!("offset={char_off}")],
                        vec![format!("absent target {target:?} was found in archived search artifact \"{label}\"")],
                    );
                }
                verified_artifacts += 1;
                evidence.push(format!("verified {} ({}, {})", s.url, s.at, &actual[..12]));
            } else {
                evidence.push(format!("logged {} ({}, {})", s.url, s.at, &s.sha256[..12]));
            }
        }
        if let Some(r) = reason {
            evidence.push(format!("reason={r}"));
        }
        let result = if verified_artifacts == searches.len() {
            format!("0 contradicting matches across {} verified searches", searches.len())
        } else {
            format!("absence logged across {} searches ({} artifact-verified)", searches.len(), verified_artifacts)
        };
        Evaluation::new(Verdict::True, result, evidence, vec![])
    }
    fn eval_reference(
        &self,
        citation: &str,
        doi: Option<&str>,
        url: Option<&str>,
        snapshot_sha256: &str,
        accessed: Option<&str>,
        doc: Option<&str>,
    ) -> Evaluation {
        let doc_text = if let Some(doc_id) = doc {
            match self.rows.document(doc_id) {
                Some(t) => Some((doc_id, t)),
                None => return Evaluation::blocked(format!("archived snapshot \"{doc_id}\" was not provided")),
            }
        } else {
            url.and_then(|u| self.rows.document(u).map(|t| (u, t)))
                .or_else(|| doi.and_then(|d| self.rows.document(d).map(|t| (d, t))))
        };
        let mut evidence = vec![format!("citation={citation}")];
        if let Some(d) = doi {
            evidence.push(format!("doi={d}"));
        }
        if let Some(u) = url {
            evidence.push(format!("url={u}"));
        }
        if let Some(a) = accessed {
            evidence.push(format!("accessed={a}"));
        }
        if let Some((label, raw)) = doc_text {
            let actual = crate::prints::sha256(raw.as_bytes());
            if actual != snapshot_sha256 {
                return Evaluation::new(
                    Verdict::False,
                    "snapshot sha256 mismatch",
                    vec![format!("snapshot={label}"), format!("declared={snapshot_sha256}"), format!("actual={actual}")],
                    vec![format!(
                        "E402: reference snapshot \"{label}\" sha256 mismatch: declared {snapshot_sha256}, got {actual}"
                    )],
                );
            }
            evidence.push(format!("snapshot_verified={actual}"));
            return Evaluation::new(Verdict::True, format!("snapshot verified ({})", &actual[..12]), evidence, vec![]);
        }
        evidence.push(format!("snapshot_sha256={snapshot_sha256}"));
        let id = doi.or(url).unwrap_or(citation);
        Evaluation::new(Verdict::True, format!("reference recorded ({id})"), evidence, vec![])
    }
    #[allow(clippy::too_many_arguments)]
    fn eval_adjudication(
        &self,
        subject: &str,
        coders: &[String],
        verdicts: &[String],
        decision: &str,
        adjudicator: Option<&str>,
        at: Option<&str>,
        agreed: Option<u64>,
        total: Option<u64>,
        min_agreement: Option<Num>,
    ) -> Evaluation {
        let (num, den) = if let (Some(a), Some(t)) = (agreed, total) {
            (a, t)
        } else if !verdicts.is_empty() {
            let matching = verdicts.iter().filter(|v| v.as_str() == decision).count() as u64;
            (matching, coders.len() as u64)
        } else {
            (coders.len() as u64, coders.len() as u64)
        };
        let pct = Rat::from_u64(num).mul(&Rat::from_u64(100)).div(&Rat::from_u64(den)).unwrap_or_else(Rat::zero);
        let pct_str = pct.format_short(2);
        let mut evidence = vec![
            format!("subject={subject}"),
            format!("coders={}", coders.join(", ")),
            format!("agreement={num}/{den} ({pct_str}%)"),
        ];
        if let Some(b) = adjudicator {
            evidence.push(format!("adjudicator={b}"));
        }
        if let Some(a) = at {
            evidence.push(format!("at={a}"));
        }
        // Disagreement without an adjudicator fails unless agreement was unanimous.
        if num < den && adjudicator.is_none() {
            return Evaluation::new(
                Verdict::False,
                format!("unresolved disagreement ({num}/{den}, {pct_str}%)"),
                evidence,
                vec!["coders disagreed without a declared adjudicator (`by \"…\"`)".into()],
            );
        }
        if let Some(min_req) = min_agreement {
            let min_rat = Rat::parse_decimal(&min_req.to_string()).unwrap_or_else(Rat::zero);
            if pct < min_rat {
                return Evaluation::new(
                    Verdict::False,
                    format!("agreement {pct_str}% below minimum {min_req}%"),
                    evidence,
                    vec![format!("coder agreement {pct_str}% is below required minimum {min_req}%")],
                );
            }
        }
        let adj_note = adjudicator.map(|b| format!(", adjudicated by {b}")).unwrap_or_default();
        Evaluation::new(Verdict::True, format!("{decision} ({num}/{den} agreed, {pct_str}%{adj_note})"), evidence, vec![])
    }
    /// The set in order, when everyone in it has an exact value.
    pub fn in_order(&self, set: &Set, by: &By, decimals: Option<u32>) -> Arc<Option<Ordered>> {
        if !set.except.is_empty() || !set.subset.is_empty() {
            return Arc::new(None);
        }
        let scope = set.scope.as_ref().map(json).unwrap_or_default();
        let by_text = serde_json::to_string(&(by, decimals)).unwrap_or_default();
        self.ready().order((set.over.clone(), scope, by_text), || {
            let x = self.members(&set.over, set.scope.as_ref());
            if x.problem.is_some() || !x.lacking.is_empty() {
                return None;
            }
            Ordered::new(x.list, |m| self.ranked_by(by, &set.over, &m.key, decimals))
        })
    }
    pub(crate) fn summary_in_order(&self, s: &Summary, scalar: &Scalar, set: &Set) -> Option<Interval> {
        let in_order = || self.in_order(set, &By::Value(scalar.clone()), None);
        match s {
            Summary::Median => in_order().as_ref().as_ref()?.percentile(&Rat::from_u64(50)),
            Summary::Percentile(p) => in_order().as_ref().as_ref()?.percentile(&Rat::from_f64(p.0)?),
            Summary::Highest => in_order().as_ref().as_ref()?.end(Order::Highest),
            Summary::Lowest => in_order().as_ref().as_ref()?.end(Order::Lowest),
            Summary::Mean | Summary::WeightedMean(_) => None,
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rank(
        &self,
        set: &Set,
        by: &By,
        order: Order,
        who: &Json,
        position: u64,
        ties: &[Json],
        decimals: Option<u32>,
    ) -> Evaluation {
        let found = self.in_order(set, by, decimals);
        let found = found.as_ref().as_ref().and_then(|o| o.rank(order, &text(who), position, &ties.iter().map(text).collect()));
        found.unwrap_or_else(|| self.rank_through(set, by, order, who, position, ties, decimals))
    }
    /// The same, through each one of them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rank_through(
        &self,
        set: &Set,
        by: &By,
        order: Order,
        who: &Json,
        position: u64,
        ties: &[Json],
        decimals: Option<u32>,
    ) -> Evaluation {
        let mut x = self.members(&set.over, set.scope.as_ref());
        if let Some(p) = x.problem {
            return Evaluation::new(None, "incomplete universe", vec![], vec![p]);
        }
        if let Err(why) = self.apply_qualifiers(&mut x, &set.over, &set.except, &set.subset) {
            return Evaluation::blocked(why);
        }
        let total = x.list.len() + x.lacking.len();
        let key = text(who);
        let Some(me) = x.list.iter().find(|m| m.key == key) else {
            if let Some((_, name)) = x.lacking.iter().find(|(k, _)| *k == key) {
                return Evaluation::blocked(format!("missing {name}"));
            }
            return Evaluation::refused(vec![format!("{key} is not in the universe \"{}\"", set.over)]);
        };
        let value = |m: &Member| match by {
            By::Change { from, to } => self.change(from, to, &set.over, &m.key, decimals),
            By::Value(s) => self.at(s, &set.over, &m.key).printed(decimals),
        };
        let Some(mine) = value(me) else { return Evaluation::blocked(format!("no value for {}", me.name)) };
        let (mut better, mut tied, mut open) = (vec![], vec![], x.lacking_names());
        let mut before = open.len() as u64;
        let mut unsure: BTreeSet<&str> = x.lacking.iter().map(|(k, _)| k.as_str()).collect();
        for m in x.list.iter().filter(|m| m.key != key) {
            let Some(v) = value(m) else {
                open.push(m.name.clone());
                unsure.insert(&m.key);
                before += 1;
                continue;
            };
            match if order == Order::Highest { v.greater(&mine) } else { mine.greater(&v) } {
                None => {
                    open.push(m.name.clone());
                    unsure.insert(&m.key);
                    before += 1;
                }
                Some(true) => better.push((m, v)),
                // ranges that may be equal: the tie is open
                Some(false) => match v.equal(&mine) {
                    Some(true) => tied.push(m),
                    None => {
                        open.push(m.name.clone());
                        unsure.insert(&m.key);
                    }
                    _ => {}
                },
            }
        }
        better.sort_by(|a, b| {
            let o = a.1.lo.cmp(&b.1.lo);
            if order == Order::Highest { o.reverse() } else { o }
        });
        let at = better.len() as u64 + 1;
        let (said, found): (BTreeSet<String>, BTreeSet<String>) =
            (ties.iter().map(text).collect(), tied.iter().map(|m| m.key.clone()).collect());
        // a tie that is there and nobody said, or one that was said and cannot be
        let wrong_tie = found.difference(&said).next().is_some() || said.difference(&found).any(|k| !unsure.contains(k.as_str()));
        // `before`: the ones that may come before it. Who may only be tied with it does not change its position
        let t = if at > position || at + before < position || wrong_tie {
            Some(false)
        } else if !open.is_empty() {
            None
        } else {
            Some(at == position)
        };
        let mut evidence = vec![];
        if !better.is_empty() {
            evidence.push(format!(
                "before it: {}",
                list(&better.iter().map(|(m, v)| format!("{} ({})", m.name, span(v, None))).collect::<Vec<_>>())
            ))
        }
        if !tied.is_empty() {
            evidence.push(format!("tied with {}", list(&tied.iter().map(|m| &m.name).collect::<Vec<_>>())))
        }
        let reasons = if t.is_none() {
            vec![format!("no decisive value for {}", list(&open))]
        } else if wrong_tie && at == position {
            vec![if tied.is_empty() { "the declared tie is not in the data" } else { "the tie is not the one declared" }.into()]
        } else {
            vec![]
        };
        Evaluation::new(
            t,
            format!(
                "position {}{at} of {total}, {} with {}",
                if open.is_empty() { "" } else { "at least " },
                me.name,
                span(&mine, None)
            ),
            evidence,
            reasons,
        )
    }
    /// The claims that go through the entities of a universe and sort them: yes, no, not decided.
    fn over(&self, entry: &Entry, claim: &Claim, set: &Set, conditions: &[Condition]) -> Evaluation {
        let mut x = self.members(&set.over, set.scope.as_ref());
        if let Some(p) = x.problem {
            return Evaluation::new(None, "incomplete universe", vec![], vec![p]);
        }
        if let Err(why) = self.apply_qualifiers(&mut x, &set.over, &set.except, &set.subset) {
            return Evaluation::blocked(why);
        }
        let total = x.list.len() + x.lacking.len();
        let (mut yes, mut no, mut open) = (vec![], vec![], x.lacking_names());
        for m in &x.list {
            match all(conditions.iter().map(|c| self.condition(c, &set.over, &m.key))) {
                None => open.push(m.name.clone()),
                Some(true) => yes.push(m),
                Some(false) => no.push(m),
            }
        }
        let holds = format!("{} of {total}", yes.len());
        let names = |ms: &[&Member]| list(&ms.iter().map(|m| &m.name).collect::<Vec<_>>());
        let undecided =
            || if open.is_empty() { vec![] } else { vec![format!("not decided for {}: {}", open.len(), list(&open))] };
        let mut sides = vec![];
        if !yes.is_empty() && yes.len() <= no.len() {
            sides.push(format!("they are {}", names(&yes)))
        }
        if !no.is_empty() && no.len() < yes.len() {
            sides.push(format!("missing {}", names(&no)))
        }
        sides.extend(self.near_cut(conditions, &set.over, &x.list));
        // one example settles it one way; every entity decided settles it the other way
        let settled = |found: bool, then: bool| {
            if found {
                Some(then)
            } else if open.is_empty() {
                Some(!then)
            } else {
                None
            }
        };
        let because = |t: Tri| if t.is_none() { undecided() } else { vec![] };
        match claim {
            Claim::Count { unit, is, .. } => {
                let n = Interval {
                    lo: Exact::Fin(Rat::from_u64(yes.len() as u64)),
                    hi: Exact::Fin(Rat::from_u64((yes.len() + open.len()) as u64)),
                };
                let percent = *unit == Some(CountAs::Percent);
                if percent && total == 0 {
                    return Evaluation::blocked("no entities in the set");
                }
                let mut e = if percent {
                    let factor = Rat::from_u64(100).div(&Rat::from_u64(total as u64)).unwrap();
                    self.answer(entry, n.scale(&factor), "%", is.as_ref(), None, sides)
                } else {
                    self.answer(entry, n, "count", is.as_ref(), None, sides)
                };
                if percent {
                    e.result = format!("{} ({holds})", e.result)
                } else if !open.is_empty() {
                    e.result = format!("{} of {total}", e.result)
                }
                if e.verdict == Verdict::Unproven {
                    e.reasons = undecided()
                }
                e
            }
            // of nobody, "all" and "none" would be so of anything
            Claim::Every { .. } | Claim::None { .. } | Claim::Most { .. } if total == 0 => {
                Evaluation::new(None, holds, vec![], vec!["nobody is in the set: nothing is said of anyone".into()])
            }
            Claim::Every { .. } => {
                let t = settled(!no.is_empty(), false);
                Evaluation::new(
                    t,
                    holds,
                    if no.is_empty() { vec![] } else { vec![format!("missing {}", names(&no))] },
                    because(t),
                )
            }
            Claim::Some { .. } => {
                let t = settled(!yes.is_empty(), true);
                Evaluation::new(t, holds, sides, because(t))
            }
            Claim::None { .. } => {
                let t = settled(!yes.is_empty(), false);
                Evaluation::new(
                    t,
                    holds,
                    if yes.is_empty() { vec![] } else { vec![format!("they are {}", names(&yes))] },
                    because(t),
                )
            }
            Claim::Most { .. } => {
                let t = if yes.len() * 2 > total {
                    Some(true)
                } else if (yes.len() + open.len()) * 2 <= total {
                    Some(false)
                } else {
                    None
                };
                Evaluation::new(
                    t,
                    holds,
                    sides,
                    if t.is_some() && yes.len() * 2 == total { vec!["exactly half is not most".into()] } else { because(t) },
                )
            }
            Claim::Only { who, .. } => {
                let want: BTreeSet<String> = who.iter().map(text).collect();
                let lacking_keys: HashSet<&str> = x.lacking.iter().map(|(k, _)| k.as_str()).collect();
                let strangers: Vec<&String> =
                    want.iter().filter(|k| !x.list.iter().any(|m| m.key == **k) && !lacking_keys.contains(k.as_str())).collect();
                let others: Vec<&Member> = yes.iter().copied().filter(|m| !want.contains(&m.key)).collect();
                let out: Vec<&Member> = no.iter().copied().filter(|m| want.contains(&m.key)).collect();
                let mut evidence = vec![];
                if !others.is_empty() {
                    evidence.push(format!("also {}", names(&others)))
                }
                if !out.is_empty() {
                    evidence.push(format!("not {}", names(&out)))
                }
                if !strangers.is_empty() {
                    evidence.push(format!("not in the universe: {}", list(&strangers)))
                }
                let t = settled(!evidence.is_empty(), false);
                Evaluation::new(t, holds, evidence, because(t))
            }
            _ => Evaluation::blocked("unknown operator"),
        }
    }
    /// The entities whose value is on one side of a constant cut and prints on the other: 49.95%, printed 50.0%.
    fn near_cut(&self, conditions: &[Condition], universe: &str, members: &[Member]) -> Option<String> {
        let mut out = vec![];
        for c in conditions {
            let Condition::Measured(c) = c else { continue };
            let cuts: Vec<Rat> = c
                .bounds
                .given()
                .filter_map(|(s, o)| match o {
                    Operand::Number(n) if s != Sign::Equals => Rat::from_f64(n.0),
                    Operand::Exact { exact } if s != Sign::Equals => Rat::parse_decimal(exact),
                    _ => None,
                })
                .collect();
            if c.decimals.is_some() || cuts.is_empty() || self.of(&c.scalar).unit != "%" {
                continue;
            }
            for m in members {
                let Some(v) = self.at(&c.scalar, universe, &m.key).range().filter(|v| v.is_point()) else { continue };
                let Some(vr) = v.lo.as_fin() else { continue };
                for cut in &cuts {
                    if vr != cut && vr.round(1) == *cut {
                        out.push(format!("{} ({}%)", m.name, show(&v.lo, Some(2))))
                    }
                }
            }
        }
        (!out.is_empty()).then(|| format!("at the cut: {}", list(&out)))
    }
}
