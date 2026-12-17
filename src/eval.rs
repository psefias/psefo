//! A claim and the frozen rows in, a verdict out. Three answers: true, false, and unproven, when the rows cannot decide (a
//! missing row, an extract that is not whole, a column rounded before the cut). Values are compared as they are and
//! rounded only to be compared with what is printed.
use crate::model::*;
use crate::rows::{Row, Rows, cell_is, matches, number, text};
use crate::value::{Interval, Tri, all, any, round, same};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value as Json;
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
    rc::Rc,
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
    fn new(verdict: impl Into<Verdict>, result: impl Into<String>, evidence: Vec<String>, reasons: Vec<String>) -> Self {
        Self { verdict: verdict.into(), result: result.into(), evidence, reasons }
    }
    fn blocked(why: impl Into<String>) -> Self {
        Self::new(None, "not proven", vec![], vec![why.into()])
    }
    fn refused(reasons: Vec<String>) -> Self {
        Self::new(Some(false), "refused", vec![], reasons)
    }
}

#[derive(Clone, Copy)]
struct Stored {
    value: f64,
    decimals: u32,
}
/// What the rows give for a measure: a number, the names at the top, or why not.
enum Found {
    Number(Interval, Option<Stored>),
    Names(Vec<String>),
    Day(String),
    Nothing(String),
}
impl Found {
    fn exact(x: f64) -> Self {
        Self::Number(Interval::point(x), None)
    }
    fn range(&self) -> Option<Interval> {
        if let Self::Number(i, _) = self { Some(*i) } else { None }
    }
    /// Rounded to the printed decimals: a column frozen at those decimals is already the printed value.
    fn printed(&self, decimals: Option<u32>) -> Option<Interval> {
        let Self::Number(i, stored) = self else { return None };
        Some(match (decimals, stored) {
            (None, _) => *i,
            (Some(d), Some(s)) if s.decimals == d => Interval::point(s.value),
            (Some(d), _) => i.round(d),
        })
    }
}
struct Member<'a> {
    key: String,
    name: String,
    rows: Vec<&'a Row>,
}
struct Members<'a> {
    list: Vec<Member<'a>>,
    lacking: Vec<String>,
    problem: Option<String>,
}
type Groups<'a> = HashMap<(String, String), Rc<HashMap<String, Vec<&'a Row>>>>;

const LIST: usize = 12;
fn list<S: AsRef<str>>(names: &[S]) -> String {
    let shown = names.iter().take(LIST).map(AsRef::as_ref).collect::<Vec<&str>>().join(", ");
    if names.len() > LIST { format!("{shown} and {} more", names.len() - LIST) } else { shown }
}
fn show(x: f64, decimals: Option<u32>) -> String {
    match decimals {
        Some(d) => format!("{:.*}", d as usize, round(x, d)),
        None => Num(round(x, 4)).to_string(),
    }
}
fn span(i: Interval, d: Option<u32>) -> String {
    if i.is_point() {
        show(i.lo, d)
    } else if i.lo == f64::NEG_INFINITY && i.hi == f64::INFINITY {
        "any value".into()
    } else if i.lo == f64::NEG_INFINITY {
        format!("at most {}", show(i.hi, d))
    } else if i.hi == f64::INFINITY {
        format!("at least {}", show(i.lo, d))
    } else {
        format!("between {} and {}", show(i.lo, d), show(i.hi, d))
    }
}
fn json(f: &Filter) -> String {
    serde_json::to_string(f).unwrap_or_default()
}
fn hundred(unit: &str) -> f64 {
    if unit == "%" { 100.0 } else { 1.0 }
}

/// One value of some rows: how the measure turns them into a number or a name.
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
        let Some(votes) = own.iter().map(|r| r.get(by).and_then(number)).collect::<Option<Vec<f64>>>() else {
            return Found::Nothing(format!("{by} is empty"));
        };
        let top = votes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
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
    let n = own.len() as f64;
    if m.rows && m.partial.is_some() {
        return Found::Number(Interval { lo: n, hi: f64::INFINITY }, None);
    }
    if own.is_empty() {
        return match (&m.absent, &m.partial) {
            (Some(_), None) => Found::exact(0.0),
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
        let Some(x) = number(v) else { return Found::Nothing(format!("{c} is not a number")) };
        return match m.rounded {
            None => Found::exact(x),
            Some(decimals) => {
                let half = 0.5 * 10f64.powi(-(decimals as i32));
                Found::Number(Interval { lo: x - half, hi: x + half }, Some(Stored { value: x, decimals }))
            }
        };
    }
    if let Some(p) = &m.partial {
        return partial(p);
    }
    let sum =
        |columns: &[String]| columns.iter().flat_map(|c| own.iter().map(move |r| r.get(c).and_then(number))).sum::<Option<f64>>();
    if let Some(c) = &m.sum {
        return sum(std::slice::from_ref(c)).map_or_else(|| Found::Nothing(format!("{c} is empty in a row")), Found::exact);
    }
    let Some((of, to)) = &m.ratio else { return Found::Nothing("the measure says nothing".into()) };
    match (sum(of.list()), sum(to.list())) {
        (Some(_), Some(0.0)) => Found::Nothing("the denominator is zero".into()),
        (Some(a), Some(b)) => Found::exact(hundred(&m.unit) * a / b),
        _ => Found::Nothing("an empty cell in the ratio".into()),
    }
}

/// Evaluates the claims of one text. It keeps the rows grouped by entity, so many claims share the work.
pub struct Evaluator<'a> {
    v: &'a Vocabulary,
    entries: &'a IndexMap<String, Entry>,
    rows: &'a dyn Rows,
    groups: RefCell<Groups<'a>>,
}
impl<'a> Evaluator<'a> {
    pub fn new(v: &'a Vocabulary, entries: &'a IndexMap<String, Entry>, rows: &'a dyn Rows) -> Self {
        Self { v, entries, rows, groups: RefCell::default() }
    }

    /// A claim the rules refuse is false: it is not evaluated.
    pub fn evaluate(&self, entry: &Entry) -> Evaluation {
        let refused = crate::rules::problems(self.v, self.entries, entry);
        match &entry.claim {
            Some(claim) if refused.is_empty() => self.run(entry, claim),
            _ => Evaluation::refused(refused),
        }
    }

    fn of(&self, s: &Scalar) -> &'a Measure {
        &self.v.measures[&s.measure]
    }
    fn universe(&self, name: &str) -> &'a Universe {
        &self.v.universes[name]
    }
    /// The rows of a dataset by the key of a universe.
    fn grouped(&self, data: &str, column: &str) -> Rc<HashMap<String, Vec<&'a Row>>> {
        let id = (data.to_owned(), column.to_owned());
        if let Some(g) = self.groups.borrow().get(&id) {
            return g.clone();
        }
        let mut g: HashMap<String, Vec<&'a Row>> = HashMap::new();
        for r in self.rows.rows(data) {
            if let Some(k) = r.get(column).filter(|k| !k.is_null()) {
                g.entry(text(k)).or_default().push(r)
            }
        }
        let g = Rc::new(g);
        self.groups.borrow_mut().insert(id, g.clone());
        g
    }
    /// The entities of a universe inside a scope, and what is wrong with their number.
    fn members(&self, name: &str, scope: Option<&Filter>) -> Members<'a> {
        let u = self.universe(name);
        let mut found: IndexMap<String, Member<'a>> = IndexMap::new();
        for r in self.rows.rows(&u.data) {
            if !matches(r, u.only.as_ref()) || !matches(r, scope) {
                continue;
            }
            let key = r.get(&u.key).map(text).unwrap_or_default();
            let name = || u.label.as_ref().and_then(|l| r.get(l)).filter(|v| !v.is_null()).map_or_else(|| key.clone(), text);
            found.entry(key.clone()).or_insert_with(|| Member { name: name(), key: key.clone(), rows: vec![] }).rows.push(r);
        }
        let lacks: Vec<&Lack> = u
            .lacks
            .iter()
            .filter(|l| {
                scope.is_none_or(|s| {
                    s.iter().all(|(c, v)| l.scope.as_ref().and_then(|i| i.get(c)).is_none_or(|x| cell_is(Some(x), v)))
                })
            })
            .collect();
        let lacking: Vec<String> = lacks.iter().filter(|l| !found.contains_key(&text(&l.key))).map(|l| l.name.clone()).collect();
        let expected = u.expected(scope).unwrap_or(0) as usize;
        let problem = (found.len() + lacking.len() != expected).then(|| {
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
    fn outside(&self, s: &Scalar, at: Option<&Filter>) -> Option<String> {
        let m = self.of(s);
        let column = m.period.each()?;
        let v = [s.only.as_ref(), at, m.only.as_ref()].into_iter().flatten().find_map(|f| f.get(column))?;
        (!self.grouped(&m.data, column).contains_key(&text(v))).then(|| format!("{} does not reach {column} {}", m.data, text(v)))
    }
    /// A measure at one entity.
    fn at(&self, s: &Scalar, universe: &str, key: &str) -> Found {
        let (u, m) = (self.universe(universe), self.of(s));
        if let Some(why) = self.outside(s, None) {
            return Found::Nothing(why);
        }
        let g = self.grouped(&m.data, u.key_in(&m.data));
        let rows = g.get(key).map_or(&[][..], Vec::as_slice);
        if s.only.is_none() {
            return value_of(m, rows);
        }
        value_of(m, &rows.iter().copied().filter(|r| matches(r, s.only.as_ref())).collect::<Vec<_>>())
    }
    fn quantity(&self, q: &Quantity) -> Found {
        let m = self.of(&q.scalar);
        if let Some(why) = self.outside(&q.scalar, q.at.as_ref()) {
            return Found::Nothing(why);
        }
        let rows = self.rows.rows(&m.data).iter().filter(|r| matches(r, q.scalar.only.as_ref()) && matches(r, m.only.as_ref()));
        if let Some(at) = &q.at {
            let own: Vec<&Row> = rows.filter(|r| matches(r, Some(at))).collect();
            // a place is one row of the data, unless the measure adds up the rows of that place by construction
            if own.len() > 1 && m.leader.is_none() && !m.rows && m.sum.is_none() {
                return Found::Nothing(format!("{} rows match {}: name one place, or add a universe", own.len(), json(at)));
            }
            return value_of(m, &own);
        }
        let over = q.over.as_deref().unwrap_or_default();
        let mut x = self.members(over, q.scope.as_ref());
        if let Some(p) = x.problem {
            return Found::Nothing(p);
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
            return Found::Nothing(format!("missing {}", list(&x.lacking)));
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
        value_of(m, &own)
    }
    /// Leaves the first n: the cut has to be clear, a tie across it has no top n.
    fn keep_top(&self, x: &mut Members<'a>, top: &Top, over: &str) -> Result<(), String> {
        let n = top.n as usize;
        let mut open = std::mem::take(&mut x.lacking);
        let mut all = vec![];
        for m in std::mem::take(&mut x.list) {
            match self.at(&top.by, over, &m.key).range() {
                Some(v) => all.push((v, m)),
                None => open.push(m.name),
            }
        }
        if !open.is_empty() {
            return Err(format!("no {} for {}: the top {n} is open", top.by.measure, list(&open)));
        }
        all.sort_by(|a, b| b.0.lo.total_cmp(&a.0.lo));
        if let (Some(last), Some(next)) = (all.get(n - 1), all.get(n)) {
            let least = all[..n].iter().map(|a| a.0.lo).fold(f64::INFINITY, f64::min);
            let most = all[n..].iter().map(|a| a.0.hi).fold(f64::NEG_INFINITY, f64::max);
            if Interval::point(least).greater(Interval::point(most)) != Some(true) {
                return Err(format!(
                    "{} and {} are not told apart by {}: the top {n} is open",
                    last.1.name, next.1.name, top.by.measure
                ));
            }
        }
        x.list = all.into_iter().take(n).map(|a| a.1).collect();
        Ok(())
    }
    /// The entities without a value widen the answer: they may fall anywhere.
    fn summary(&self, s: &Summary, scalar: &Scalar, over: &str, x: &Members) -> Found {
        let (mut values, mut missing) = (vec![], x.lacking.clone());
        for m in &x.list {
            match self.at(scalar, over, &m.key).range() {
                Some(v) => values.push((v, m)),
                None => missing.push(m.name.clone()),
            }
        }
        let n = values.len() + missing.len();
        let quantile = |p: f64| {
            let side = |pick: fn(&Interval) -> f64, unknown: f64| {
                let mut v: Vec<f64> = values.iter().map(|(i, _)| pick(i)).chain(missing.iter().map(|_| unknown)).collect();
                v.sort_by(f64::total_cmp);
                let at = (n - 1) as f64 * p / 100.0;
                let (below, part) = (v[at.floor() as usize], at.fract());
                if part == 0.0 {
                    below
                } else {
                    let above = v[at.ceil() as usize];
                    if below.is_infinite() { below } else { below + (above - below) * part }
                }
            };
            Found::Number(Interval { lo: side(|i| i.lo, f64::NEG_INFINITY), hi: side(|i| i.hi, f64::INFINITY) }, None)
        };
        if n == 0 {
            return Found::Nothing("nobody to summarize".into());
        }
        let weights: Vec<f64> = match s {
            Summary::Median => return quantile(50.0),
            Summary::Percentile(p) => return quantile(p.0),
            _ if !missing.is_empty() => return Found::Nothing(format!("no value for {}", list(&missing))),
            Summary::Mean => vec![1.0; n],
            Summary::WeightedMean(w) => {
                let mut out = vec![];
                for (_, m) in &values {
                    match self.at(w, over, &m.key).range().filter(|w| w.is_point()) {
                        Some(w) if w.lo >= 0.0 => out.push(w.lo),
                        Some(_) => return Found::Nothing(format!("the weight of {} is negative", m.name)),
                        None => return Found::Nothing(format!("no exact weight for {}", m.name)),
                    }
                }
                out
            }
        };
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            return Found::Nothing("the weights add up to zero".into());
        }
        let mean = |pick: fn(&Interval) -> f64| values.iter().zip(&weights).map(|((v, _), w)| pick(v) * w).sum::<f64>() / total;
        Found::Number(Interval { lo: mean(|i| i.lo), hi: mean(|i| i.hi) }, None)
    }
    fn operand(&self, o: &Operand, unit: &str) -> Option<Interval> {
        match o {
            Operand::Number(n) => Some(Interval::point(n.0)),
            Operand::Ratio { ratio: (a, b) } => Some(Interval::point(hundred(unit) * a.0 / b.0)),
            Operand::ValueOf { number } => self.entries.get(number).and_then(Entry::number).map(Interval::point),
            Operand::Quantity(q) => self.quantity(q).range(),
        }
    }
    fn bounded(&self, x: Interval, b: &Bounds, unit: &str) -> Tri {
        all(b.given().map(|(s, o)| {
            let y = self.operand(o, unit)?;
            match s {
                Sign::Gt => x.greater(y),
                Sign::Gte => x.at_least(y),
                Sign::Lt => y.greater(x),
                Sign::Lte => y.at_least(x),
                Sign::Equals => x.equal(y),
            }
        }))
    }
    fn on_value(&self, c: &Measured, v: &Found) -> Tri {
        if !c.named() {
            return self.bounded(v.printed(c.decimals)?, &c.bounds, &self.of(&c.scalar).unit);
        }
        let Found::Names(names) = v else { return None };
        Some(
            c.is.as_ref().is_none_or(|is| names.len() == 1 && is.list().contains(&names[0]))
                && c.among.as_ref().is_none_or(|a| names.contains(a))
                && (!c.tied || names.len() > 1),
        )
    }
    fn condition(&self, c: &Condition, universe: &str, key: &str) -> Tri {
        match c {
            Condition::Not { not } => self.condition(not, universe, key).map(|t| !t),
            Condition::Term { term } => all(self.v.terms[term].conditions.iter().map(|c| self.condition(c, universe, key))),
            Condition::Row { row } => {
                let (first, u) = (self.of(&row[0].scalar), self.universe(universe));
                let g = self.grouped(&first.data, u.key_in(&first.data));
                let rows = g.get(key).map_or(&[][..], Vec::as_slice);
                if rows.is_empty() && first.partial.is_none() {
                    return first.absent.is_some().then_some(false);
                }
                let seen = any(rows.iter().map(|r| {
                    if row.iter().any(|x| !matches(r, x.scalar.only.as_ref()) || !matches(r, self.of(&x.scalar).only.as_ref())) {
                        return Some(false);
                    }
                    all(row.iter().map(|x| self.on_value(x, &value_of(self.of(&x.scalar), &[*r]))))
                }));
                // a partial extract shows a row that meets the condition; that none meets it, it cannot show
                if seen == Some(true) || first.partial.is_none() { seen } else { None }
            }
            Condition::Change { from, to, bounds, decimals } => {
                self.bounded(self.change(from, to, universe, key, *decimals)?, bounds, &self.of(from).unit)
            }
            Condition::Measured(m) => self.on_value(m, &self.at(&m.scalar, universe, key)),
        }
    }
    /// The difference between two periods at one entity; with decimals, between the two printed values.
    fn change(&self, from: &Scalar, to: &Scalar, universe: &str, key: &str, decimals: Option<u32>) -> Option<Interval> {
        Some(self.at(to, universe, key).printed(decimals)?.minus(self.at(from, universe, key).printed(decimals)?))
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
        let shown = stored.filter(|s| entry.decimals.is_none_or(|d| d == s.decimals)).map_or(x, |s| Interval::point(s.value));
        let t = all([
            bounds.map_or(Some(true), |b| self.bounded(x, b, unit)),
            entry.number().map_or(Some(true), |v| match entry.decimals {
                None => shown.equal(Interval::point(v)),
                Some(d) => shown.round(d).equal(Interval::point(round(v, d))),
            }),
        ]);
        let whole = |x: f64| x.fract() == 0.0 || x.is_infinite();
        let places = entry.decimals.or((whole(x.lo) && whole(x.hi)).then_some(0));
        let reasons = if t.is_none() { vec!["the data give a range that does not decide it".into()] } else { vec![] };
        Evaluation::new(
            t,
            format!("{}{}", span(stored.map_or(x, |s| Interval::point(s.value)), places), if unit == "%" { "%" } else { "" }),
            evidence,
            reasons,
        )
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
                Found::Number(x, stored) => self.answer(entry, x, &self.of(&of.scalar).unit, is.as_ref(), stored, vec![]),
                v => need(of, &v),
            },
            Claim::Compare { left, right, is, decimals } => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                let Some(x) = a.printed(*decimals) else { return need(left, &a) };
                let Some(y) = b.printed(*decimals) else { return need(right, &b) };
                let t = match is {
                    Relation::Equal => x.equal(y),
                    Relation::Greater => x.greater(y),
                    Relation::Less => y.greater(x),
                };
                Evaluation::new(
                    t,
                    format!("{} against {}", span(x, *decimals), span(y, *decimals)),
                    vec![],
                    if t.is_none() { vec!["the two ranges overlap".into()] } else { vec![] },
                )
            }
            Claim::Difference { left, right, is } => {
                let (a, b) = (self.quantity(left), self.quantity(right));
                let Some(x) = a.range() else { return need(left, &a) };
                let Some(y) = b.range() else { return need(right, &b) };
                let mut evidence = vec![format!("{} against {}", span(x, None), span(y, None))];
                let larger = x.greater(y);
                if larger == Some(false) {
                    evidence
                        .push(if x.equal(y) == Some(true) { "the two are equal" } else { "the second side is the larger" }.into())
                }
                let mut e = self.answer(entry, x.minus(y), &self.of(&left.scalar).unit, is.as_ref(), None, evidence);
                // "fewer than 1 000 more" still says that there is more
                match larger {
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
            Claim::Change { from: p, to: q, is, .. }
            | Claim::Times { right: p, left: q, is }
            | Claim::Share { whole: p, part: q, is } => {
                let (a, b) = (self.quantity(p), self.quantity(q));
                let Some(x) = a.range() else { return need(p, &a) };
                let Some(y) = b.range() else { return need(q, &b) };
                let evidence = vec![format!(
                    "{} {} {}",
                    span(y, None),
                    if matches!(claim, Claim::Change { .. }) { "after" } else { "against" },
                    span(x, None)
                )];
                let answer = |x, unit: &str, evidence| self.answer(entry, x, unit, is.as_ref(), None, evidence);
                if let Claim::Change { unit: ChangeAs::Points, .. } = claim {
                    return answer(y.minus(x), &self.of(&p.scalar).unit, evidence);
                }
                let Some(r) = y.over(x) else { return Evaluation::blocked("the denominator is not positive") };
                match claim {
                    Claim::Share { .. } if r.lo > 1.0 && !same(r.lo, 1.0) => {
                        Evaluation { evidence, ..Evaluation::refused(vec!["share: the part is larger than the whole".into()]) }
                    }
                    Claim::Share { .. } => answer(r.scale(100.0), "%", evidence),
                    Claim::Change { unit: ChangeAs::Percent, .. } => {
                        answer(r.minus(Interval::point(1.0)).scale(100.0), "%", evidence)
                    }
                    _ => answer(r, "x", evidence),
                }
            }
            Claim::Count { set, conditions, .. }
            | Claim::Every { set, conditions }
            | Claim::Some { set, conditions }
            | Claim::None { set, conditions }
            | Claim::Most { set, conditions }
            | Claim::Only { set, conditions, .. } => self.over(entry, claim, set, conditions),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn rank(
        &self,
        set: &Set,
        by: &By,
        order: Order,
        who: &Json,
        position: u64,
        ties: &[Json],
        decimals: Option<u32>,
    ) -> Evaluation {
        let x = self.members(&set.over, set.scope.as_ref());
        if let Some(p) = x.problem {
            return Evaluation::new(None, "incomplete universe", vec![], vec![p]);
        }
        let total = x.list.len() + x.lacking.len();
        let key = text(who);
        let Some(me) = x.list.iter().find(|m| m.key == key) else {
            return Evaluation::refused(vec![format!("{key} is not in the universe \"{}\"", set.over)]);
        };
        let value = |m: &Member| match by {
            By::Change { from, to } => self.change(from, to, &set.over, &m.key, decimals),
            By::Value(s) => self.at(s, &set.over, &m.key).printed(decimals),
        };
        let Some(mine) = value(me) else { return Evaluation::blocked(format!("no value for {}", me.name)) };
        let (mut better, mut tied, mut open) = (vec![], vec![], x.lacking);
        for m in x.list.iter().filter(|m| m.key != key) {
            let Some(v) = value(m) else {
                open.push(m.name.clone());
                continue;
            };
            match if order == Order::Highest { v.greater(mine) } else { mine.greater(v) } {
                None => open.push(m.name.clone()),
                Some(true) => better.push((m, v)),
                // ranges that may be equal: the tie is open
                Some(false) => match v.equal(mine) {
                    Some(true) => tied.push(m),
                    None => open.push(m.name.clone()),
                    _ => {}
                },
            }
        }
        better.sort_by(|a, b| {
            let o = a.1.lo.total_cmp(&b.1.lo);
            if order == Order::Highest { o.reverse() } else { o }
        });
        let at = better.len() as u64 + 1;
        let wrong_tie =
            open.is_empty() && tied.iter().map(|m| m.key.clone()).collect::<BTreeSet<_>>() != ties.iter().map(text).collect();
        let t = if at > position {
            Some(false)
        } else if !open.is_empty() {
            None
        } else {
            Some(at == position && !wrong_tie)
        };
        let mut evidence = vec![];
        if !better.is_empty() {
            evidence.push(format!(
                "before it: {}",
                list(&better.iter().map(|(m, v)| format!("{} ({})", m.name, span(*v, None))).collect::<Vec<_>>())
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
                span(mine, None)
            ),
            evidence,
            reasons,
        )
    }
    /// The claims that go through the entities of a universe and sort them: yes, no, not decided.
    fn over(&self, entry: &Entry, claim: &Claim, set: &Set, conditions: &[Condition]) -> Evaluation {
        let x = self.members(&set.over, set.scope.as_ref());
        if let Some(p) = x.problem {
            return Evaluation::new(None, "incomplete universe", vec![], vec![p]);
        }
        let total = x.list.len() + x.lacking.len();
        let (mut yes, mut no, mut open) = (vec![], vec![], x.lacking);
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
                let n = Interval { lo: yes.len() as f64, hi: (yes.len() + open.len()) as f64 };
                let percent = *unit == Some(CountAs::Percent);
                let mut e = if percent {
                    self.answer(entry, n.scale(100.0 / total as f64), "%", is.as_ref(), None, sides)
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
                let strangers: Vec<&String> = want.iter().filter(|k| !x.list.iter().any(|m| m.key == **k)).collect();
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
            let cuts: Vec<f64> = c
                .bounds
                .given()
                .filter_map(|(s, o)| match o {
                    Operand::Number(n) if s != Sign::Equals => Some(n.0),
                    _ => None,
                })
                .collect();
            if c.decimals.is_some() || cuts.is_empty() || self.of(&c.scalar).unit != "%" {
                continue;
            }
            for m in members {
                let Some(v) = self.at(&c.scalar, universe, &m.key).range().filter(|v| v.is_point()) else { continue };
                for cut in &cuts {
                    if !same(v.lo, *cut) && round(v.lo, 1) == *cut {
                        out.push(format!("{} ({}%)", m.name, show(v.lo, Some(2))))
                    }
                }
            }
        }
        (!out.is_empty()).then(|| format!("at the cut: {}", list(&out)))
    }
}
