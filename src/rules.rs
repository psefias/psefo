//! The rules a claim is refused by before anything is computed, as a type checker refuses a program: an unknown name, a
//! universe of unknown size, two sides in different units, bases or periods, a change that does not go forward in time.
use crate::model::*;
use indexmap::{IndexMap, IndexSet};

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
            } else {
                names(&u.name)
            }
        }
        Body::Measure(m) => {
            if m.unit.is_empty() {
                return Some("a measure needs its unit".into());
            }
            if m.leader.is_some() != (m.unit == "text" && m.column.is_none()) {
                return Some("a leader has unit \"text\"".into());
            }
            if m.leader.is_some() && m.base.is_none() {
                return Some("who leads is counted in some votes: say which, base \"valid votes\"".into());
            }
            if m.rounded.is_some() && m.column.is_none() {
                return Some("\"rounded\" is for a column".into());
            }
            names(&m.name)
        }
        Body::Term(t) => names(&t.name),
        Body::Record(r) if r.prints.keys().any(|k| !["written", "claim", "measures", "data"].contains(&k.as_str())) => {
            Some("a print is of the claim as written, the claim, the measures or the data".into())
        }
        Body::Dataset(d) if d.rows == 0 => Some("a frozen table has at least one row".into()),
        _ => None,
    }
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
    pub fn of(claim: &Claim, terms: &IndexMap<String, Term>) -> Self {
        let mut u = Self::default();
        if let Some(s) = claim.set() {
            u.universes.insert(s.over.clone());
        }
        for c in claim.conditions() {
            u.condition(c, terms)
        }
        if let Some(b) = claim.limits() {
            u.bounds(b)
        }
        for q in claim.quantities() {
            u.quantity(q)
        }
        match claim {
            Claim::Rank { by: By::Value(s), .. } => u.scalar(s),
            Claim::Rank { by: By::Change { from, to }, .. } => {
                u.scalar(from);
                u.scalar(to)
            }
            _ => {}
        }
        u
    }
    fn scalar(&mut self, s: &Scalar) {
        self.measures.insert(s.measure.clone());
    }
    fn quantity(&mut self, q: &Quantity) {
        self.scalar(&q.scalar);
        if let Some(o) = &q.over {
            self.universes.insert(o.clone());
        }
        if let Some(Summary::WeightedMean(w)) = &q.summary {
            self.scalar(w)
        }
        if let Some(t) = &q.top {
            self.scalar(&t.by)
        }
    }
    fn bounds(&mut self, b: &Bounds) {
        for (_, o) in b.given() {
            match o {
                Operand::Quantity(q) => self.quantity(q),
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
            Condition::Term { term } => {
                if self.terms.insert(term.clone()) {
                    for c in terms.get(term).map_or(&[][..], |t| &t.conditions) {
                        self.condition(c, terms)
                    }
                }
            }
            Condition::Row { row } => {
                for m in row {
                    self.scalar(&m.scalar);
                    self.bounds(&m.bounds)
                }
            }
            Condition::Change { from, to, bounds, .. } => {
                self.scalar(from);
                self.scalar(to);
                self.bounds(bounds)
            }
            Condition::Measured(m) => {
                self.scalar(&m.scalar);
                self.bounds(&m.bounds)
            }
        }
    }
}

struct Check<'a> {
    v: &'a Vocabulary,
    out: IndexSet<String>,
}
impl Check<'_> {
    fn bad(&mut self, message: String) {
        self.out.insert(message);
    }
    fn measure(&self, s: &Scalar) -> &Measure {
        &self.v.measures[&s.measure]
    }
    fn pair(&mut self, a: &Scalar, b: &Scalar, what: &str, period_too: bool) {
        let (x, y) = (self.measure(a).clone(), self.measure(b).clone());
        if x.unit != y.unit {
            self.bad(format!("{what}: different units, {} in {} and {} in {}", a.measure, x.unit, b.measure, y.unit))
        }
        let base = |m: &Measure| m.base.clone().unwrap_or_else(|| "none".into());
        if x.base != y.base {
            self.bad(format!(
                "{what}: different bases, {} over \"{}\" and {} over \"{}\"",
                a.measure,
                base(&x),
                b.measure,
                base(&y)
            ))
        }
        let same = {
            let (p, q) = (&self.v.periods[&x.period], &self.v.periods[&y.period]);
            p.covers == q.covers && p.data_as_of == q.data_as_of
        };
        if period_too && !same {
            self.bad(format!("{what}: different periods, {} in {} and {} in {}", a.measure, x.period, b.measure, y.period))
        }
    }
    fn forward(&mut self, a: &Scalar, b: &Scalar, what: &str) {
        self.pair(a, b, what, false);
        let covers = |s: &Scalar| self.v.periods[&self.measure(s).period].covers.clone();
        let (x, y) = (covers(a), covers(b));
        if x >= y {
            self.bad(format!("{what}: \"from\" ({x}) must come before \"to\" ({y})"))
        }
    }
    fn numeric(&mut self, s: &Scalar, what: &str) {
        if self.measure(s).unit == "text" {
            self.bad(format!("{what}: {} is a name, not a number", s.measure))
        }
    }
    fn scoped(&mut self, over: &str, scope: Option<&Filter>) {
        if self.v.universes[over].expected(scope).is_none() {
            self.bad(format!(
                "universe \"{over}\"{}: its expected size is not declared (sizes)",
                scope.map(|f| format!(" in {}", serde_json::to_string(f).unwrap_or_default())).unwrap_or_default()
            ))
        }
    }
    fn quantity(&mut self, q: &Quantity, what: &str) {
        if let Some(o) = &q.over {
            self.scoped(o, q.scope.as_ref());
            if let (Some(t), Some(size)) = (&q.top, self.v.universes[o].expected(q.scope.as_ref()))
                && t.n >= size
            {
                self.bad(format!("{what}: the top {} of {size} {o} is all of them", t.n))
            }
        }
        if let Some(Summary::WeightedMean(w)) = &q.summary {
            self.numeric(w, "a weight")
        }
        if let Some(t) = &q.top {
            self.numeric(&t.by, "the top")
        }
        self.numeric(&q.scalar, what)
    }
    fn bounds(&mut self, b: &Bounds, left: Option<&Scalar>, what: &str) {
        for (_, o) in b.given() {
            if let Operand::Quantity(q) = o {
                self.quantity(q, what);
                if let Some(l) = left {
                    self.pair(l, &q.scalar, what, true)
                }
            }
        }
        let n = |o: &Option<Operand>| if let Some(Operand::Number(n)) = o { Some(n.0) } else { None };
        let low = [n(&b.gt), n(&b.gte)].into_iter().flatten().fold(f64::NEG_INFINITY, f64::max);
        let high = [n(&b.lt), n(&b.lte)].into_iter().flatten().fold(f64::INFINITY, f64::min);
        if low > high {
            self.bad(format!("{what}: the bounds are empty"))
        }
    }
    fn condition(&mut self, c: &Condition) {
        match c {
            Condition::Not { not } => self.condition(not),
            Condition::Term { term } => {
                for c in &self.v.terms[term].conditions {
                    self.condition(c)
                }
            }
            Condition::Row { row } => {
                if row.iter().map(|r| &self.measure(&r.scalar).data).collect::<IndexSet<_>>().len() > 1 {
                    self.bad("row: every condition of one row reads the same data".into())
                }
                for r in row {
                    if self.measure(&r.scalar).column.is_none() {
                        self.bad(format!("row: {} must be a column", r.scalar.measure))
                    }
                    self.measured(r)
                }
            }
            Condition::Change { from, to, bounds, .. } => {
                self.forward(from, to, "change");
                self.numeric(from, "change");
                self.bounds(bounds, None, "change")
            }
            Condition::Measured(m) => self.measured(m),
        }
    }
    fn measured(&mut self, m: &Measured) {
        if m.bounds.is_empty() != m.named() {
            self.bad(format!("{}: a condition has bounds or a name", m.scalar.measure));
            return;
        }
        if m.named() {
            if self.measure(&m.scalar).unit != "text" {
                self.bad(format!("{}: is, among and tied are for names", m.scalar.measure))
            }
        } else {
            self.numeric(&m.scalar, "condition");
            self.bounds(&m.bounds, Some(&m.scalar), "condition")
        }
    }
}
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

/// Why a claim is refused, one line each; empty when it may be evaluated.
pub fn problems(v: &Vocabulary, entries: &IndexMap<String, Entry>, entry: &Entry) -> Vec<String> {
    let Some(claim) = &entry.claim else { return vec!["no claim".into()] };
    let mut k = Check { v, out: IndexSet::new() };
    let used = Use::of(claim, &v.terms);
    for m in &used.measures {
        match v.measures.get(m) {
            None => k.bad(format!("unknown measure \"{m}\"")),
            Some(x) => {
                if !v.periods.contains_key(&x.period) {
                    k.bad(format!("measure \"{m}\": unknown period \"{}\"", x.period))
                }
                if x.unit == "%" && x.base.is_none() {
                    k.bad(format!("measure \"{m}\": a percentage needs its base"))
                }
            }
        }
    }
    for u in &used.universes {
        if !v.universes.contains_key(u) {
            k.bad(format!("unknown universe \"{u}\""))
        }
    }
    for t in &used.terms {
        if !v.terms.contains_key(t) {
            k.bad(format!("unknown term \"{t}\""))
        }
    }
    for n in &used.numbers {
        if entries.get(n).and_then(Entry::number).is_none() {
            k.bad(format!("\"{n}\" is not a number of the text"))
        }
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
            Claim::Times { .. } => Some(None),
            _ => None,
        };
        if top.is_some_and(|t| vacuous(b, t)) {
            k.bad(format!("{}: no possible value would make the limit false", claim.op()))
        }
    }
    if let Some(s) = claim.set() {
        k.scoped(&s.over, s.scope.as_ref())
    }
    for c in claim.conditions() {
        k.condition(c)
    }

    let gives = matches!(
        claim,
        Claim::Value { .. } | Claim::Count { .. } | Claim::Change { .. } | Claim::Times { .. } | Claim::Share { .. }
    );
    let named = matches!(claim, Claim::Value { text: Some(_), .. });
    if entry.kind == Kind::Number && !gives {
        k.bad(format!("\"{}\" states a fact, not a number", claim.op()))
    }
    if entry.kind == Kind::Number && entry.number().is_none() {
        k.bad("a number needs its printed value".into())
    }
    if entry.kind == Kind::Label && !matches!(claim, Claim::Value { .. }) {
        k.bad("\"prints\" goes with the value of one measure".into())
    }
    if entry.kind == Kind::Label && entry.value.as_ref().and_then(|v| v.as_str()).is_none_or(|s| s.chars().any(char::is_numeric))
    {
        k.bad("a printed name is a text without digits".into())
    }
    if entry.kind == Kind::Fact && gives && claim.limits().is_none() && !named {
        k.bad(format!("incomplete claim: \"{}\" in a fact needs the limits it states", claim.op()))
    }
    if entry.kind != Kind::Fact && named {
        k.bad("a name after \"is\" states a fact: it has no printed number".into())
    }
    match claim {
        Claim::Value { of, is, .. } => {
            let is_text = k.measure(&of.scalar).unit == "text";
            if (entry.kind == Kind::Label || named) != is_text {
                k.bad(format!("value: {} {}", of.scalar.measure, if is_text { "is a name" } else { "is not a name" }))
            }
            if !is_text {
                k.quantity(of, "value")
            } else if let Some(o) = &of.over {
                k.scoped(o, of.scope.as_ref());
                if of.summary.is_some() {
                    k.bad("a name has no mean nor median".into())
                }
            }
            if let Some(b) = is {
                k.bounds(b, Some(&of.scalar), "value")
            }
        }
        Claim::Count { is: Some(b), .. } => k.bounds(b, None, "count"),
        Claim::Rank { by, ties, who, .. } => {
            match by {
                By::Change { from, to } => {
                    k.forward(from, to, "rank");
                    k.numeric(from, "rank")
                }
                By::Value(s) => k.numeric(s, "rank"),
            }
            if ties.contains(who) {
                k.bad("rank: \"tied_with\" lists the others, not the one ranked".into())
            }
        }
        Claim::Compare { left, right, .. } => {
            k.quantity(left, "compare");
            k.quantity(right, "compare");
            k.pair(&left.scalar, &right.scalar, "compare", true)
        }
        Claim::Times { left, right, is } => {
            k.quantity(left, "times");
            k.quantity(right, "times");
            k.pair(&left.scalar, &right.scalar, "times", true);
            if let Some(b) = is {
                k.bounds(b, None, "times")
            }
        }
        Claim::Change { from, to, is, .. } => {
            k.quantity(from, "change");
            k.quantity(to, "change");
            k.forward(&from.scalar, &to.scalar, "change");
            if let Some(b) = is {
                k.bounds(b, None, "change")
            }
        }
        Claim::Share { part, whole, is } => {
            k.quantity(part, "share");
            k.quantity(whole, "share");
            if part.summary.is_some() || whole.summary.is_some() {
                k.bad("share: a mean or a median is not a part of anything".into())
            }
            let m = k.measure(&part.scalar).clone();
            if part.scalar.measure != whole.scalar.measure {
                k.bad("share: the part and the whole are the same measure".into())
            } else if m.ratio.is_some() || (m.column.is_some() && m.unit == "%") {
                k.bad(format!("share: {} is already a ratio", part.scalar.measure))
            }
            if let Some(b) = is {
                k.bounds(b, None, "share")
            }
        }
        _ => {}
    }
    k.out.into_iter().collect()
}
