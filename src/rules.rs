//! The rules a claim is refused by before anything is computed, as a type checker refuses a program: an unknown name, a
//! universe of unknown size, two sides in different units, bases or periods, a change that does not go forward in time.
use crate::lexer::Problem;
use crate::model::*;
use crate::value::Rat;
use indexmap::{IndexMap, IndexSet};

/// Upper bound on rolling-window size (`over N col`) to guarantee polynomial evaluation time.
pub const MAX_WINDOW: u64 = 10_000;
/// Upper bound on decimal precision for `decimals` and `rounded` declarations.
pub const MAX_DECIMALS: u32 = 15;

fn period_not_before(a: &str, b: &str) -> bool {
    match (Rat::parse_decimal(a), Rat::parse_decimal(b)) {
        (Some(ra), Some(rb)) => ra >= rb,
        _ => a >= b,
    }
}

/// One static semantic diagnostic with its stable error code and human-readable message.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
}

/// Why a definition is not valid by itself; none when it is.
pub fn invalid(body: &Body) -> Option<String> {
    let date = |s: &str, from: usize| {
        let p: Vec<&str> = s.split('-').collect();
        (from..=3).contains(&p.len())
            && p.iter().enumerate().all(|(i, x)| x.len() == if i == 0 { 4 } else { 2 } && x.bytes().all(|b| b.is_ascii_digit()))
    };
    let names = |n: &Names| n.values().any(String::is_empty).then(|| "a name is empty".to_owned());
    match body {
        Body::Period(p) => {
            if !p.covers.splitn(2, '/').all(|d| date(d, 1)) {
                return Some(format!("\"{}\" is not a year, a month, a day or a range of them", p.covers));
            }
            if p.data_as_of.as_ref().is_some_and(|d| !date(d, 3)) {
                return Some("\"data_as_of\" takes a whole date: 2026-11-18".into());
            }
            names(&p.name)
        }
        Body::Universe(u) => {
            if u.size == 0 || u.sizes.values().flat_map(IndexMap::values).any(|n| *n == 0) {
                Some("a universe has at least one entity".into())
            } else if u.joins.iter().any(|j| j.table.is_empty() || j.on_left.is_empty() || j.on_right.is_empty()) {
                Some("a join requires a table and both key columns".into())
            } else {
                names(&u.name)
            }
        }
        Body::Measure(m) => {
            if m.joins.iter().any(|j| j.table.is_empty() || j.on_left.is_empty() || j.on_right.is_empty()) {
                return Some("a join requires a table and both key columns".into());
            }
            if m.unit.is_empty() {
                return Some("a measure needs its unit".into());
            }
            if m.leader.is_some() != (m.unit == "text" && m.column.is_none()) {
                return Some("a leader has unit \"text\"".into());
            }
            if m.leader.is_some() && m.base.is_none() {
                return Some("who leads is counted in some votes: say which, base \"valid votes\"".into());
            }
            if m.unit == "date" && (m.column.is_none() || m.rounded.is_some()) {
                return Some("a date is a column, as it is: value COLUMN unit \"date\"".into());
            }
            if m.rounded.is_some() && m.column.is_none() {
                return Some("\"rounded\" is for a column".into());
            }
            if m.rounded.is_some_and(|d| d > MAX_DECIMALS) {
                return Some(format!("\"rounded\" must be at most {MAX_DECIMALS}"));
            }
            names(&m.name)
        }
        Body::Term(t) => names(&t.name),
        Body::Kind(_) | Body::Relation(_) | Body::Thing(_) => crate::thing::invalid(body),
        Body::Rule(r) => crate::reason::invalid(r),
        Body::Entry(e) if e.kind == Kind::Gap && e.reason.as_deref().is_none_or(|r| r.trim().is_empty()) => {
            Some("a gap says what is missing".into())
        }
        Body::Record(r) if r.prints.keys().any(|k| !["written", "claim", "measures", "data"].contains(&k.as_str())) => {
            Some("a print is of the claim as written, the claim, the measures or the data".into())
        }
        Body::Dataset(d) if d.rows == 0 => Some("a frozen table has at least one row".into()),
        Body::Dataset(d) => d.public.iter().find_map(|p| {
            let mut words = p.institution.values().chain(p.survey.values()).chain(&p.table);
            if words.clone().any(|w| w.trim().is_empty()) {
                return Some("a public source has an empty name".into());
            }
            if let Some((from, to)) = p.covers.split_once('/')
                && from > to
            {
                return Some(format!("a public source covers {from} to {to}, which goes back in time"));
            }
            words.find_map(|w| file_name(w)).map(|f| format!("a public source shows the reader a file: \"{f}\""))
        }),
        _ => None,
    }
}

/// The name of a file or of an internal table inside words a reader sees: "ufs_receita", "loans.jsonl". What is between
/// braces is the id of a claim.
pub fn file_name(words: &str) -> Option<&str> {
    let mut inside = false;
    words
        .split(|c: char| {
            inside = c == '{' || inside && c != '}';
            inside || c == '}' || !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
        })
        .map(|w| w.trim_matches('.'))
        .find(|w| {
            w.trim_matches('_').contains('_')
                || [".jsonl", ".json", ".csv", ".parquet", ".sql", ".psefo"].iter().any(|x| w.to_lowercase().ends_with(x))
        })
}

/// What a claim reads of its vocabulary.
#[derive(Default, Debug)]
pub struct Use {
    pub measures: IndexSet<String>,
    pub universes: IndexSet<String>,
    pub terms: IndexSet<String>,
    pub numbers: IndexSet<String>,
}
impl Use {
    /// What another claim reads too.
    pub(crate) fn add(&mut self, other: Self) {
        self.measures.extend(other.measures);
        self.universes.extend(other.universes);
        self.terms.extend(other.terms);
        self.numbers.extend(other.numbers)
    }
    pub fn of(claim: &Claim, terms: &IndexMap<String, Term>) -> Self {
        let mut u = Self::default();
        if let Some(s) = claim.set() {
            u.universes.insert(s.over.clone());
            for c in &s.subset {
                u.condition(c, terms);
            }
        }
        for c in claim.conditions() {
            u.condition(c, terms)
        }
        if let Some(b) = claim.limits() {
            u.bounds(b, terms)
        }
        for q in claim.quantities() {
            u.quantity(q, terms)
        }
        match claim {
            Claim::Rank { by: By::Value(s), .. } => u.scalar(s),
            Claim::Rank { by: By::Change { from, to }, .. } => {
                u.scalar(from);
                u.scalar(to)
            }
            Claim::Movement { movement, .. } => u.scalar(&movement.scalar),
            Claim::CompareMovements { left, right, .. } => {
                u.scalar(&left.scalar);
                u.scalar(&right.scalar);
            }
            _ => {}
        }
        u
    }
    /// Expand derived measure references transitively.
    pub fn expand_derived(&mut self, measures: &IndexMap<String, Measure>) {
        let mut queue: Vec<String> = self.measures.iter().cloned().collect();
        while let Some(name) = queue.pop() {
            if let Some(d) = measures.get(&name).and_then(|m| m.derived.as_ref()) {
                for dep in [&d.left.scalar.measure, &d.right.scalar.measure] {
                    if self.measures.insert(dep.clone()) {
                        queue.push(dep.clone());
                    }
                }
            }
        }
    }
    /// What a table of a book reads.
    pub fn of_table(t: &Table, terms: &IndexMap<String, Term>) -> Self {
        let mut u = Self::default();
        if t.written.is_some() {
            return u;
        }
        u.universes.insert(t.over.clone());
        for c in t.subset.iter().chain(t.totals.iter().flat_map(|x| &x.subset)) {
            u.condition(c, terms)
        }
        if let Some(top) = &t.top {
            u.scalar(&top.by)
        }
        if let Some(order) = &t.order {
            u.scalar(&order.by)
        }
        for c in &t.columns {
            if let Shown::Measure(s) = &c.shows {
                u.scalar(s)
            }
        }
        u
    }
    /// What a dossier of a book reads.
    pub fn of_dossier(d: &Dossier, terms: &IndexMap<String, Term>) -> Self {
        let mut u = Self::default();
        u.universes.insert(d.over.clone());
        for c in &d.subset {
            u.condition(c, terms)
        }
        if let Some(top) = &d.top {
            u.scalar(&top.by)
        }
        if let Some(order) = &d.order {
            u.scalar(&order.by)
        }
        for c in &d.fields {
            if let Shown::Measure(s) = &c.shows {
                u.scalar(s)
            }
        }
        for f in &d.figures {
            f.scalars().for_each(|s| u.scalar(s));
        }
        u
    }
    /// What a figure of a book reads.
    pub fn of_figure(f: &Figure) -> Self {
        let mut u = Self::default();
        f.scalars().for_each(|s| u.scalar(s));
        u
    }
    fn scalar(&mut self, s: &Scalar) {
        self.measures.insert(s.measure.clone());
    }
    fn quantity(&mut self, q: &Quantity, terms: &IndexMap<String, Term>) {
        self.scalar(&q.scalar);
        if let Some(o) = &q.over {
            self.universes.insert(o.clone());
        }
        for c in &q.subset {
            self.condition(c, terms);
        }
        if let Some(Summary::WeightedMean(w)) = &q.summary {
            self.scalar(w)
        }
        if let Some(t) = &q.top {
            self.scalar(&t.by)
        }
    }
    fn bounds(&mut self, b: &Bounds, terms: &IndexMap<String, Term>) {
        for (_, o) in b.given() {
            match o {
                Operand::Quantity(q) => self.quantity(q, terms),
                Operand::ValueOf { number } => {
                    self.numbers.insert(number.clone());
                }
                _ => {}
            }
        }
    }
    fn condition(&mut self, c: &Condition, terms: &IndexMap<String, Term>) {
        match c {
            Condition::Not { not } => self.condition(not, terms),
            Condition::And { and } => {
                for b in and {
                    self.condition(b, terms);
                }
            }
            Condition::Or { or } => {
                for b in or {
                    self.condition(b, terms);
                }
            }
            Condition::Term { term } => {
                if self.terms.insert(term.clone()) {
                    for c in terms.get(term).map_or(&[][..], |t| &t.conditions) {
                        self.condition(c, terms)
                    }
                }
            }
            Condition::Row { row } => {
                for m in row {
                    m.scalars().for_each(|s| self.scalar(s));
                    self.bounds(&m.bounds, terms)
                }
            }
            Condition::Previous { scalar, bounds, .. } => {
                self.scalar(scalar);
                self.bounds(bounds, terms);
            }
            Condition::Change { from, to, bounds, .. } => {
                self.scalar(from);
                self.scalar(to);
                self.bounds(bounds, terms)
            }
            Condition::Measured(m) => {
                m.scalars().for_each(|s| self.scalar(s));
                self.bounds(&m.bounds, terms)
            }
        }
    }
}

/// Where a measure is read: at a place, over a universe, or at each entity of the set the claim is about.
#[derive(Clone, Copy)]
struct Site<'b> {
    scalar: &'b Scalar,
    at: Option<&'b Filter>,
    over: Option<&'b str>,
}
impl<'b> Site<'b> {
    fn of(q: &'b Quantity) -> Self {
        Self { scalar: &q.scalar, at: q.at.as_ref(), over: q.over.as_deref() }
    }
    fn each(scalar: &'b Scalar, over: Option<&'b str>) -> Self {
        Self { scalar, at: None, over }
    }
}
/// The time a value speaks of.
#[derive(PartialEq)]
enum Time {
    Fixed { covers: String, as_of: Option<String> },
    Each(String),
}

struct Check<'a> {
    set: Option<&'a str>,
    v: &'a Vocabulary,
    out: IndexSet<Diagnostic>,
}
impl<'a> Check<'a> {
    fn bad(&mut self, code: &'static str, message: String) {
        self.out.insert(Diagnostic { code, message });
    }
    fn measure(&self, s: &Scalar) -> &Measure {
        &self.v.measures[&s.measure]
    }
    /// The time of a value; the reason when it is a series and nobody said which point of it.
    fn time(&self, s: Site) -> Result<Time, String> {
        let mut m = self.measure(s.scalar);
        let mut seen = IndexSet::new();
        while let When::Named(p) = &m.period {
            if !p.is_empty() {
                let p = self.v.periods.get(p).ok_or_else(|| format!("unknown period \"{p}\""))?;
                return Ok(Time::Fixed { covers: p.covers.clone(), as_of: p.data_as_of.clone() });
            }
            let Some(d) = &m.derived else {
                return Err(format!("measure \"{}\": unknown period \"\"", s.scalar.measure));
            };
            if !seen.insert(d.left.scalar.measure.as_str()) {
                return Err(format!("measure \"{}\": derived measure cycle", s.scalar.measure));
            }
            let Some(next) = self.v.measures.get(&d.left.scalar.measure) else {
                return Err(format!("unknown measure \"{}\"", d.left.scalar.measure));
            };
            m = next;
        }
        let When::Each { each: column } = &m.period else {
            return Err(format!("measure \"{}\": unknown period", s.scalar.measure));
        };
        match [s.scalar.only.as_ref(), s.at, m.only.as_ref()].into_iter().flatten().find_map(|f| f.get(column)) {
            Some(v) if !v.is_array() => Ok(Time::Fixed { covers: crate::rows::text(v), as_of: None }),
            None if s.over.is_some_and(|o| self.v.universes[o].key_in(&m.data) == column) => Ok(Time::Each(column.clone())),
            _ => Err(format!("{} has one value for each {column}: say which, {0} for {column} …", s.scalar.measure)),
        }
    }
    fn timed(&mut self, s: Site) {
        if let Err(why) = self.time(s) {
            self.bad("E208", why)
        }
    }
    fn pair(&mut self, left: Site, right: Site, what: &str, period_too: bool) {
        let (a, b) = (left.scalar, right.scalar);
        let (x, y) = (self.measure(a).clone(), self.measure(b).clone());
        if x.unit != y.unit {
            self.bad("E201", format!("{what}: different units, {} in {} and {} in {}", a.measure, x.unit, b.measure, y.unit))
        }
        let base = |m: &Measure| m.base.clone().unwrap_or_else(|| "none".into());
        if x.base != y.base {
            self.bad(
                "E201",
                format!("{what}: different bases, {} over \"{}\" and {} over \"{}\"", a.measure, base(&x), b.measure, base(&y)),
            )
        }
        let (Ok(p), Ok(q)) = (self.time(left), self.time(right)) else { return };
        if period_too && p != q {
            let say = |m: &Measure, t: &Time| match (&m.period, t) {
                (When::Named(p), _) => p.clone(),
                (_, Time::Fixed { covers, .. }) => covers.clone(),
                (_, Time::Each(c)) => format!("each {c}"),
            };
            self.bad(
                "E202",
                format!("{what}: different periods, {} in {} and {} in {}", a.measure, say(&x, &p), b.measure, say(&y, &q)),
            )
        }
    }
    fn forward(&mut self, a: Site, b: Site, what: &str) {
        self.pair(a, b, what, false);
        let (Ok(Time::Fixed { covers: x, .. }), Ok(Time::Fixed { covers: y, .. })) = (self.time(a), self.time(b)) else { return };
        if period_not_before(&x, &y) {
            self.bad("E202", format!("{what}: \"from\" ({x}) must come before \"to\" ({y})"))
        }
    }
    fn numeric(&mut self, s: &Scalar, what: &str) {
        match self.measure(s).unit.as_str() {
            "text" => self.bad("E209", format!("{what}: {} is a name, not a number", s.measure)),
            "date" => self.bad("E209", format!("{what}: {} is a date, not a number", s.measure)),
            _ => {}
        }
    }
    /// Whether every side is a text; the ones that are not are refused.
    fn texts(&mut self, sides: [&Scalar; 2], what: &str) -> bool {
        let numbers: Vec<_> = sides.into_iter().filter(|s| self.measure(s).unit != "text").collect();
        for s in &numbers {
            self.bad("E209", format!("{what}: {} {NOT_A_NAME}", s.measure))
        }
        numbers.is_empty()
    }
    fn scoped(&mut self, over: &str, scope: Option<&Filter>) {
        if self.v.universes[over].expected(scope).is_none() {
            self.bad(
                "E208",
                format!(
                    "universe \"{over}\"{}: its expected size is not declared (sizes)",
                    scope.map(|f| format!(" in {}", serde_json::to_string(f).unwrap_or_default())).unwrap_or_default()
                ),
            )
        }
    }
    fn quantity(&mut self, q: &Quantity, what: &str) {
        self.place(q, what);
        self.numeric(&q.scalar, what)
    }
    /// Where a quantity is read, whatever its unit.
    fn place(&mut self, q: &Quantity, what: &str) {
        if let Some(o) = &q.over {
            self.scoped(o, q.scope.as_ref());
            let prev_set = self.set;
            self.set = self.v.universes.get_key_value(o).map(|(k, _)| k.as_str());
            for c in &q.subset {
                self.condition(c);
            }
            self.set = prev_set;
            if let (Some(t), Some(size)) = (&q.top, self.v.universes[o].expected(q.scope.as_ref()))
                && q.subset.is_empty()
                && t.n >= size.saturating_sub(q.except.len() as u64)
            {
                let eff = size.saturating_sub(q.except.len() as u64);
                self.bad(
                    "E208",
                    format!("{what}: the {} {} of {eff} {o} is all of them", if t.bottom { "bottom" } else { "top" }, t.n),
                )
            }
        }
        if let Some(Summary::WeightedMean(w)) = &q.summary {
            self.numeric(w, "a weight");
            self.timed(Site::each(w, q.over.as_deref()))
        }
        if let Some(Summary::Percentile(p)) = &q.summary
            && (!p.0.is_finite() || !(0.0..=100.0).contains(&p.0))
        {
            self.bad("E401", format!("{what}: percentile must be between 0 and 100"));
        }
        if let Some(t) = &q.top {
            if t.n == 0 {
                self.bad("E401", format!("{what}: the {} 0 is nobody", if t.bottom { "bottom" } else { "top" }));
            }
            self.numeric(&t.by, "the top");
            self.timed(Site::each(&t.by, q.over.as_deref()))
        }
        self.timed(Site::of(q))
    }
    fn bounds(&mut self, b: &Bounds, left: Option<Site>, what: &str) {
        for (_, o) in b.given() {
            if let Operand::Quantity(q) = o {
                self.quantity(q, what);
                if let Some(l) = left {
                    self.pair(l, Site::of(q), what, true)
                }
            }
        }
        let n = |o: &Option<Operand>| match o {
            Some(Operand::Number(n)) => crate::value::Rat::from_f64(n.0),
            Some(Operand::Exact { exact }) => crate::value::Rat::parse_decimal(exact),
            _ => None,
        };
        let low = [n(&b.gt), n(&b.gte)].into_iter().flatten().max();
        let high = [n(&b.lt), n(&b.lte)].into_iter().flatten().min();
        if let (Some(l), Some(h)) = (low, high)
            && l > h
        {
            self.bad("E205", format!("{what}: the bounds are empty"))
        }
    }
    fn condition(&mut self, c: &Condition) {
        let mut visiting = IndexSet::new();
        self.condition_inner(c, &mut visiting);
    }
    fn condition_inner(&mut self, c: &Condition, visiting: &mut IndexSet<&'a str>) {
        match c {
            Condition::Not { not } => self.condition_inner(not, visiting),
            Condition::And { and } => {
                for b in and {
                    self.condition_inner(b, visiting);
                }
            }
            Condition::Or { or } => {
                for b in or {
                    self.condition_inner(b, visiting);
                }
            }
            Condition::Term { term } => {
                let Some((k, t)) = self.v.terms.get_key_value(term) else { return };
                if !visiting.insert(k.as_str()) {
                    self.bad("E209", format!("term \"{term}\": cyclic term definition"));
                    return;
                }
                for c in &t.conditions {
                    self.condition_inner(c, visiting)
                }
                visiting.shift_remove(k.as_str());
            }
            Condition::Row { row } => {
                if row.is_empty() {
                    self.bad("E210", "row: a row condition needs at least one measure".into());
                    return;
                }
                if row
                    .iter()
                    .flat_map(Measured::scalars)
                    .map(|s| {
                        let m = self.measure(s);
                        (&m.data, &m.joins)
                    })
                    .collect::<IndexSet<_>>()
                    .len()
                    > 1
                {
                    self.bad("E209", "row: every condition of one row reads the same data".into())
                }
                for r in row {
                    for s in r.scalars() {
                        if self.measure(s).column.is_none() {
                            self.bad("E209", format!("row: {} must be a column", s.measure))
                        }
                    }
                    self.measured(r)
                }
            }
            Condition::Previous { scalar, bounds, percent, .. } => {
                self.numeric(scalar, "movement");
                if *percent && self.measure(scalar).unit == "%" {
                    self.bad("E207", format!("movement: {} is in \"%\": use \"points\"", scalar.measure));
                }
                self.bounds(bounds, None, "movement");
            }
            Condition::Change { from, to, bounds, .. } => {
                let (a, b) = (Site::each(from, self.set), Site::each(to, self.set));
                self.timed(a);
                self.timed(b);
                self.forward(a, b, "change");
                self.numeric(from, "change");
                self.bounds(bounds, None, "change")
            }
            Condition::Measured(m) => self.measured(m),
        }
    }
    fn measured(&mut self, m: &Measured) {
        let here = Site::each(&m.scalar, self.set);
        self.timed(here);
        if let Some(a) = &m.against {
            if !m.bounds.is_empty() || m.named() || m.decimals.is_some() {
                self.bad("E210", format!("{}: another measure stands alone in its condition", m.scalar.measure))
            } else if !matches!(a.is, Relation::Equal | Relation::Different) {
                self.bad("E209", format!("{}: two texts are equal or different, with no order", m.scalar.measure))
            } else if self.texts([&m.scalar, &a.scalar], "condition") {
                let there = Site::each(&a.scalar, self.set);
                self.timed(there);
                self.pair(here, there, "condition", true)
            }
            return;
        }
        if m.bounds.is_empty() != m.named() {
            self.bad("E210", format!("{}: a condition has bounds or a name", m.scalar.measure));
            return;
        }
        if m.named() {
            if self.measure(&m.scalar).unit != "text" {
                self.bad("E209", format!("{}: is, among and tied are for names, and its unit is not \"text\"", m.scalar.measure))
            }
        } else {
            self.numeric(&m.scalar, "condition");
            self.bounds(&m.bounds, Some(here), "condition")
        }
    }
}
/// What the measure of a name lacks.
const NOT_A_NAME: &str = "is not a name: its unit is not \"text\"";
/// A limit no possible value could miss states nothing ("at least 0%"): amounts and ratios start at 0, a part ends at 100%.
fn vacuous(b: &Bounds, top: Option<f64>) -> bool {
    b.given().all(|(s, o)| {
        let Operand::Number(Num(x)) = o else { return false };
        match s {
            Sign::Gte => *x <= 0.0,
            Sign::Gt => *x < 0.0,
            Sign::Lte => top.is_some_and(|t| *x >= t),
            Sign::Lt => top.is_some_and(|t| *x > t),
            Sign::Equals => false,
        }
    })
}

/// Whether the printed number and every upper limit stay at or under a top.
fn below(e: &Entry, is: Option<&Bounds>, top: f64) -> bool {
    e.number().is_none_or(|n| n <= top)
        && !is.into_iter().flat_map(Bounds::given).any(|(_, o)| matches!(o, Operand::Number(n) if n.0 > top))
}

/// Why a claim is refused as structured diagnostics (`code` + `message`); empty when it may be evaluated.
pub fn diagnose(v: &Vocabulary, entries: &IndexMap<String, Entry>, entry: &Entry) -> Vec<Diagnostic> {
    let Some(claim) = &entry.claim else { return vec![Diagnostic { code: "E210", message: "no claim".into() }] };
    let mut k = Check { set: claim.set().map(|s| s.over.as_str()), v, out: IndexSet::new() };
    let mut used = Use::of(claim, &v.terms);
    used.expand_derived(&v.measures);
    for m in &used.measures {
        match v.measures.get(m) {
            None => k.bad("E203", format!("unknown measure \"{m}\"")),
            Some(x) => {
                if let Some(p) = x.period.named()
                    && !(x.derived.is_some() && p.is_empty())
                    && !v.periods.contains_key(p)
                {
                    k.bad("E203", format!("measure \"{m}\": unknown period \"{p}\""))
                }
                if x.rounded.is_some_and(|d| d > MAX_DECIMALS) {
                    k.bad("E401", format!("measure \"{m}\": rounded must be at most {MAX_DECIMALS}"))
                }
                if x.unit == "%" && x.base.is_none() {
                    k.bad("E201", format!("measure \"{m}\": a percentage needs its base"))
                }
                if let Some(d) = &x.derived {
                    for part in [&d.left, &d.right] {
                        if let Some((n, col)) = &part.over
                            && (*n == 0 || *n > MAX_WINDOW)
                        {
                            k.bad("E401", format!("measure \"{m}\": window over {col} must be between 1 and {MAX_WINDOW}"))
                        }
                    }
                    fn has_cycle<'m>(
                        start: &'m str,
                        cur: &'m str,
                        measures: &'m IndexMap<String, Measure>,
                        stack: &mut IndexSet<&'m str>,
                    ) -> bool {
                        let Some(d) = measures.get(cur).and_then(|m| m.derived.as_ref()) else {
                            return false;
                        };
                        for dep in [d.left.scalar.measure.as_str(), d.right.scalar.measure.as_str()] {
                            if dep == start {
                                return true;
                            }
                            if stack.insert(dep) && has_cycle(start, dep, measures, stack) {
                                return true;
                            }
                        }
                        false
                    }
                    let mut stack = IndexSet::new();
                    if d.left.scalar.measure == *m || d.right.scalar.measure == *m || has_cycle(m, m, &v.measures, &mut stack) {
                        k.bad("E209", format!("measure \"{m}\": derived measure cycle cannot reference itself"))
                    }
                }
            }
        }
    }
    for u in &used.universes {
        if !v.universes.contains_key(u) {
            k.bad("E203", format!("unknown universe \"{u}\""))
        }
    }
    for t in &used.terms {
        if !v.terms.contains_key(t) {
            k.bad("E203", format!("unknown term \"{t}\""))
        }
    }
    for n in &used.numbers {
        if entries.get(n).and_then(Entry::number).is_none() {
            k.bad("E203", format!("\"{n}\" is not a number of the text"))
        }
    }
    if entry.decimals.is_some_and(|d| d > MAX_DECIMALS) {
        k.bad("E401", format!("decimals must be at most {MAX_DECIMALS}"))
    }
    if !k.out.is_empty() {
        return k.out.into_iter().collect();
    }

    if let (Some(b), None) = (claim.limits(), &entry.value) {
        let m = |q: &Quantity| &v.measures[&q.scalar.measure];
        let top = match claim {
            Claim::Value { of, .. } => (m(of).ratio.is_some() || m(of).rows).then_some(None),
            Claim::Count { set, unit, .. } => Some(if *unit == Some(CountAs::Percent) {
                Some(100.0)
            } else {
                v.universes[&set.over].expected(set.scope.as_ref()).map(|n| n as f64)
            }),
            Claim::Share { .. } => Some(Some(100.0)),
            Claim::Times { .. } | Claim::Difference { .. } => Some(None),
            _ => None,
        };
        if top.is_some_and(|t| vacuous(b, t)) {
            k.bad("E205", format!("{}: no possible value would make the limit false", claim.op()))
        }
    }
    if let Some(s) = claim.set() {
        k.scoped(&s.over, s.scope.as_ref());
        for c in &s.subset {
            k.condition(c);
        }
    }
    for c in claim.conditions() {
        k.condition(c)
    }

    let gives = matches!(
        claim,
        Claim::Value { .. }
            | Claim::Count { .. }
            | Claim::Change { .. }
            | Claim::Times { .. }
            | Claim::Difference { .. }
            | Claim::Share { .. }
            | Claim::Movement { .. }
    );
    let named = matches!(claim, Claim::Value { text: Some(_), .. });
    if entry.kind == Kind::Number && !gives {
        k.bad("E210", format!("\"{}\" states a fact, not a number", claim.op()))
    }
    if entry.kind == Kind::Number && entry.number().is_none() {
        k.bad("E210", "a number needs its printed value".into())
    }
    if entry.kind == Kind::Label && !matches!(claim, Claim::Value { .. }) {
        k.bad("E210", "\"prints\" goes with the value of one measure".into())
    }
    if entry.kind == Kind::Label && entry.value.as_ref().and_then(|v| v.as_str()).is_none_or(|s| s.chars().any(char::is_numeric))
    {
        k.bad("E210", "a printed name is a text without digits".into())
    }
    if entry.kind == Kind::Fact && gives && claim.limits().is_none() && !named {
        k.bad("E210", format!("incomplete claim: \"{}\" in a fact needs the limits it states", claim.op()))
    }
    if entry.kind != Kind::Fact && named {
        k.bad("E210", "a name after \"is\" states a fact: it has no printed number".into())
    }
    match claim {
        Claim::Value { of, is, .. } => {
            let is_text = k.measure(&of.scalar).unit == "text";
            if (entry.kind == Kind::Label || named) != is_text {
                k.bad("E209", format!("value: {} {}", of.scalar.measure, if is_text { "is a name" } else { NOT_A_NAME }))
            }
            let is_date = k.measure(&of.scalar).unit == "date";
            if (entry.kind == Kind::Date) != is_date {
                k.bad(
                    "E209",
                    format!(
                        "value: {} {}",
                        of.scalar.measure,
                        if is_date { "is a date: is 2026-11-18" } else { "is not a date: its unit is not \"date\"" }
                    ),
                )
            } else if is_date {
                if of.over.is_some() {
                    k.bad("E209", "a date is read at one place, not over a set".into())
                } else {
                    k.timed(Site::of(of))
                }
            } else if !is_text {
                k.quantity(of, "value")
            } else if let (None, Err(why)) = (&of.over, k.time(Site::of(of))) {
                k.bad("E208", why)
            } else if let Some(o) = &of.over {
                k.scoped(o, of.scope.as_ref());
                k.timed(Site::of(of));
                if of.summary.is_some() {
                    k.bad("E209", "a name has no mean nor median".into())
                }
            }
            if let Some(b) = is {
                k.bounds(b, Some(Site::of(of)), "value")
            }
        }
        Claim::Count { is: Some(b), .. } => k.bounds(b, None, "count"),
        Claim::Rank { by, ties, who, .. } => {
            match by {
                By::Change { from, to } => {
                    let (a, b) = (Site::each(from, k.set), Site::each(to, k.set));
                    k.timed(a);
                    k.timed(b);
                    k.forward(a, b, "rank");
                    k.numeric(from, "rank")
                }
                By::Value(s) => {
                    k.timed(Site::each(s, k.set));
                    k.numeric(s, "rank")
                }
            }
            if ties.contains(who) {
                k.bad("E210", "rank: \"tied_with\" lists the others, not the one ranked".into())
            }
        }
        Claim::Compare { left, right, is, decimals }
            if *is == Relation::Different
                || *is == Relation::Equal && [left, right].iter().any(|q| k.measure(&q.scalar).unit == "text") =>
        {
            if k.texts([&left.scalar, &right.scalar], "compare") {
                k.place(left, "compare");
                k.place(right, "compare");
                k.pair(Site::of(left), Site::of(right), "compare", true);
                if left.summary.is_some() || right.summary.is_some() {
                    k.bad("E209", "a name has no mean nor median".into())
                }
                if decimals.is_some() {
                    k.bad("E209", "compare: a name has no decimals".into())
                }
            }
        }
        Claim::Compare { left, right, .. } => {
            k.quantity(left, "compare");
            k.quantity(right, "compare");
            k.pair(Site::of(left), Site::of(right), "compare", true)
        }
        Claim::Times { left, right, is } => {
            k.quantity(left, "times");
            k.quantity(right, "times");
            k.pair(Site::of(left), Site::of(right), "times", true);
            if let Some(b) = is {
                k.bounds(b, None, "times")
            }
        }
        Claim::Difference { left, right, less, unit, is } => {
            let what = if *less { "less_than" } else { "more_than" };
            k.quantity(left, what);
            k.quantity(right, what);
            k.pair(Site::of(left), Site::of(right), what, true);
            if k.measure(&left.scalar).unit == "%" {
                k.bad("E201", format!("{what}: it is for amounts, not for shares"))
            }
            if *less && *unit == Some(CountAs::Percent) && !below(entry, is.as_ref(), 100.0) {
                k.bad("E205", "less_than: nothing is more than 100% below another".into())
            }
            // the tree may come from a program, not from a text
            let low = |o: &Operand| matches!(o, Operand::Number(n) if n.0 <= 0.0);
            if entry.number().is_some_and(|n| n <= 0.0) || is.iter().flat_map(Bounds::given).any(|(_, o)| low(o)) {
                k.bad("E205", format!("{what}: the word says which side is the larger, with a number above 0"))
            }
            if let Some(b) = is {
                k.bounds(b, None, what)
            }
        }
        Claim::Change { from, to, direction, unit, is } => {
            let low = |o: &Operand| matches!(o, Operand::Number(n) if n.0 <= 0.0);
            match direction {
                None => {}
                Some(Direction::Change) => k.bad("E210", "change: a direction is a rise or a fall; without one, say none".into()),
                Some(_) if *unit == ChangeAs::Times => {
                    k.bad("E104", "change: a rise or a fall is in points or in percent".into())
                }
                Some(_) if entry.number().is_some_and(|n| n <= 0.0) || is.iter().flat_map(Bounds::given).any(|(_, o)| low(o)) => {
                    k.bad("E205", "change: \"rise\" and \"fall\" say the direction, with a number above 0".into())
                }
                Some(_) => {}
            }
            k.quantity(from, "change");
            k.quantity(to, "change");
            k.forward(Site::of(from), Site::of(to), "change");
            if *unit == ChangeAs::Percent && k.measure(&from.scalar).unit == "%" {
                k.bad("E207", format!("change: {} is in \"%\": use \"points\"", from.scalar.measure));
            }
            if let Some(b) = is {
                k.bounds(b, None, "change")
            }
        }
        Claim::Share { part, whole, is } => {
            k.quantity(part, "share");
            k.quantity(whole, "share");
            if part.summary.is_some() || whole.summary.is_some() {
                k.bad("E206", "share: a mean or a median is not a part of anything".into())
            }
            let m = k.measure(&part.scalar).clone();
            if part.scalar.measure != whole.scalar.measure {
                k.bad("E206", "share: the part and the whole are the same measure".into())
            } else if m.ratio.is_some() || (m.column.is_some() && m.unit == "%") {
                k.bad("E206", format!("share: {} is already a ratio", part.scalar.measure))
            }
            if let Some(b) = is {
                k.bounds(b, None, "share")
            }
        }
        Claim::Movement { movement, unit, is } => {
            k.numeric(&movement.scalar, "movement");
            if *unit == MoveUnit::Percent && k.measure(&movement.scalar).unit == "%" {
                k.bad("E207", format!("movement: {} is in \"%\": use \"points\"", movement.scalar.measure));
            }
            if let (Some((_, fv)), Some((_, tv))) = (movement.from.first(), movement.to.first()) {
                let (a, b) = (crate::rows::text(fv), crate::rows::text(tv));
                if period_not_before(&a, &b) {
                    k.bad("E202", format!("movement: \"from\" ({a}) must come before \"to\" ({b})"));
                }
            }
            if let Some(b) = is {
                k.bounds(b, None, "movement");
            }
        }
        Claim::CompareMovements { left, right, is, .. } => {
            if *is == Relation::Different {
                k.bad("E209", "movement: \"different\" is of two texts".into())
            }
            k.numeric(&left.scalar, "movement");
            k.numeric(&right.scalar, "movement");
            for mv in [left, right] {
                if let (Some((_, fv)), Some((_, tv))) = (mv.from.first(), mv.to.first()) {
                    let (a, b) = (crate::rows::text(fv), crate::rows::text(tv));
                    if period_not_before(&a, &b) {
                        k.bad("E202", format!("movement: \"from\" ({a}) must come before \"to\" ({b})"));
                    }
                }
            }
            let ls = Site::each(&left.scalar, None);
            let rs = Site::each(&right.scalar, None);
            k.pair(ls, rs, "movement", false);
        }
        Claim::Quote { text, doc, text_sha256, said_by, translated, .. } => {
            let valid_sha = |s: &str| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if text.trim().is_empty() {
                k.bad("E103", "quote: quoted text cannot be empty".into());
            }
            if said_by.iter().chain(translated.values()).any(|s| s.trim().is_empty()) {
                k.bad("E103", "quote: who said it and its translations cannot be empty".into());
            }
            if doc.trim().is_empty() {
                k.bad("E103", "quote: archived document id cannot be empty".into());
            }
            if !valid_sha(text_sha256) {
                k.bad("E003", "quote: text_sha256 must be 64 lowercase hex characters".into());
            }
        }
        Claim::Absence { target, searches, .. } => {
            let valid_sha = |s: &str| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if target.trim().is_empty() {
                k.bad("E103", "absence: absent target cannot be empty".into());
            }
            if searches.is_empty() {
                k.bad("E103", "absence: at least one searched record is required".into());
            }
            for s in searches {
                if s.query.trim().is_empty() {
                    k.bad("E103", "absence: searched query cannot be empty".into());
                }
                if !(s.url.starts_with("https://") || s.url.starts_with("http://")) {
                    k.bad("E003", format!("absence: invalid search URL {:?}", s.url));
                }
                if !valid_sha(&s.sha256) {
                    k.bad("E003", "absence: search sha256 must be 64 lowercase hex characters".into());
                }
            }
        }
        Claim::Reference { citation, doi, url, snapshot_sha256, .. } => {
            let valid_sha = |s: &str| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if citation.trim().is_empty() {
                k.bad("E103", "reference: citation cannot be empty".into());
            }
            if doi.as_deref().is_none_or(|d| d.trim().is_empty()) && url.as_deref().is_none_or(|u| u.trim().is_empty()) {
                k.bad("E103", "reference: must provide a non-empty doi or url".into());
            }
            if let Some(u) = url
                && !(u.starts_with("https://") || u.starts_with("http://"))
            {
                k.bad("E003", format!("reference: invalid URL {u:?}"));
            }
            if !valid_sha(snapshot_sha256) {
                k.bad("E003", "reference: snapshot_sha256 must be 64 lowercase hex characters".into());
            }
        }
        Claim::Adjudication { subject, coders, verdicts, decision, agreed, total, min_agreement, .. } => {
            if subject.trim().is_empty() {
                k.bad("E103", "adjudication: subject cannot be empty".into());
            }
            if coders.len() < 2 {
                k.bad("E103", "adjudication: at least two coders are required".into());
            }
            let uniq: IndexSet<&str> = coders.iter().map(String::as_str).collect();
            if uniq.len() != coders.len() {
                k.bad("E204", "adjudication: duplicate coder name".into());
            }
            if decision.trim().is_empty() {
                k.bad("E103", "adjudication: decision cannot be empty".into());
            }
            if !verdicts.is_empty() && verdicts.len() != coders.len() {
                k.bad("E212", format!("adjudication: {} verdicts given for {} coders", verdicts.len(), coders.len()));
            }
            if let (Some(a), Some(t)) = (agreed, total)
                && (*t == 0 || *a > *t)
            {
                k.bad("E401", format!("adjudication: agreed {a} of {t} is out of range"));
            }
            if let Some(m) = min_agreement
                && !(0.0..=100.0).contains(&m.0)
            {
                k.bad("E401", "adjudication: min_agreement must be between 0 and 100".into());
            }
        }
        _ => {}
    }
    k.out.into_iter().collect()
}

/// Why a claim is refused, one line each (`CODE: message`); empty when it may be evaluated.
pub fn problems(v: &Vocabulary, entries: &IndexMap<String, Entry>, entry: &Entry) -> Vec<String> {
    diagnose(v, entries, entry).into_iter().map(|d| format!("{}: {}", d.code, d.message)).collect()
}

/// Run static type checking across every claim block in a parsed document, returning positioned `Problem`s.
pub fn check_document(doc: &Document, outer: &Vocabulary) -> Vec<Problem> {
    let mut v = outer.clone();
    v.extend(&doc.vocabulary());
    let entries = doc.entries();
    let mut out = vec![];
    for b in &doc.blocks {
        match &b.body {
            Body::Entry(e) if e.claim.is_some() => {
                for d in diagnose(&v, &entries, e) {
                    out.push(Problem { code: d.code, line: b.line, column: 1, message: d.message });
                }
            }
            Body::Ask(e) => {
                let mut found: Vec<Problem> = vec![];
                for d in crate::ask::to_check(&v, e).iter().flat_map(|e| diagnose(&v, &entries, e)) {
                    if !found.iter().any(|p| p.message == d.message) {
                        found.push(Problem { code: d.code, line: b.line, column: 1, message: d.message });
                    }
                }
                out.extend(found);
            }
            Body::Psefo(p) => {
                for e in p.entries.values().filter(|e| e.claim.is_some()) {
                    for d in diagnose(&v, &entries, e) {
                        out.push(Problem { code: d.code, line: b.line, column: 1, message: d.message });
                    }
                }
            }
            _ => {}
        }
    }
    out
}
