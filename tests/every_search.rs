//! Every way to search, against a count that uses nothing of Psefo: the rows are drawn, with cells that are empty, ties, accents and
//! names that repeat; the question is drawn too; and what is expected is worked out here, one by one, in the plainest way.
use psefo::ask::Answer;
use psefo::book::{self, Frozen, Open};
use psefo::eval::Verdict;
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::{Value, json};

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, d: &str) -> &[Row] {
        self.0.rows(d)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn one<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}
#[derive(Clone, Debug)]
struct City {
    code: i64,
    name: Option<&'static str>,
    state: &'static str,
    people: Option<i64>,
    before: Option<i64>,
    income: Option<i64>,
    extra: i64,
    mayor: Option<&'static str>,
    /// Party and votes of each row.
    votes: Vec<(Option<&'static str>, i64)>,
}
const NAMES: &[(&str, &str)] = &[
    ("São João", "sao joao"),
    ("SANTA CRUZ", "santa cruz"),
    ("Porto Belo", "porto belo"),
    ("Açaí", "acai"),
    ("Belém", "belem"),
    ("Lagoa", "lagoa"),
    ("Ilhéus", "ilheus"),
];
const PIECES: &[(&str, &str)] =
    &[("sa", "sa"), ("SÃO", "sao"), ("bel", "bel"), ("é", "e"), ("a", "a"), ("zz", "zz"), ("o b", "o b"), ("ÇA", "ca")];
const PARTIES: &[&str] = &["X", "Y", "Z"];

fn cities(d: &mut Dice) -> Vec<City> {
    let (holes, spread) = (d.roll(3) == 0, 2 + d.roll(30));
    let n = 1 + d.roll(12);
    let some = |d: &mut Dice, v: i64| if holes && d.roll(9) == 0 { None } else { Some(v) };
    (1..=n as i64)
        .map(|code| City {
            code,
            name: if holes && d.roll(25) == 0 { None } else { Some(d.one(NAMES).0) },
            state: d.one(&["A", "B"]),
            people: {
                let v = d.roll(spread) as i64;
                some(d, v)
            },
            before: {
                let v = 1 + d.roll(spread) as i64;
                some(d, v)
            },
            income: {
                let v = d.roll(spread) as i64 - 3;
                some(d, v)
            },
            extra: d.roll(9) as i64,
            mayor: if holes && d.roll(9) == 0 { None } else { Some(d.one(PARTIES)) },
            votes: (0..1 + d.roll(4))
                .map(|_| (if holes && d.roll(20) == 0 { None } else { Some(d.one(PARTIES)) }, d.roll(20) as i64))
                .collect(),
        })
        .collect()
}
fn data(all: &[City]) -> Data {
    let row = |v: Value| -> Row { serde_json::from_value(v).unwrap() };
    let one = |c: &City| {
        row(
            json!({ "code": c.code, "name": c.name, "state": c.state, "people": c.people, "before": c.before, "income": c.income, "extra": c.extra, "mayor": c.mayor }),
        )
    };
    let votes = all.iter().flat_map(|c| c.votes.iter().map(|(p, v)| row(json!({ "code": c.code, "party": p, "votes": v }))));
    Data(MemoryRows([("city".into(), all.iter().map(one).collect()), ("votes".into(), votes.collect())].into()))
}
fn vocabulary(all: &[City]) -> String {
    let sizes: Vec<String> = ["A", "B"]
        .iter()
        .map(|s| (s, all.iter().filter(|c| c.state == *s).count()))
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| format!("\"{s}\" {n}"))
        .collect();
    let measure = |name: &str, from: &str, how: &str, unit: &str, period: &str| {
        format!("measure {name}\n  from \"{from}\"\n  {how}\n  unit \"{unit}\"\n  during {period}\n\n")
    };
    format!(
        "period now\n  covers 2024\n\nperiod then\n  covers 2020\n\nuniverse cities\n  from \"city\"\n  key code\n  label name\n  size {}\n  sizes state {}\n\n",
        all.len(),
        sizes.join(", ")
    ) + &measure("people", "city", "value people", "people", "now")
        + &measure("before", "city", "value people_before", "people", "then").replace("people_before", "before")
        + &measure("income", "city", "value income", "dollars", "now")
        + &measure("sum_people", "city", "sum people", "people", "now")
        + &measure("mayor", "city", "value mayor", "text", "now")
        + &measure("votes", "votes", "sum votes", "votes", "now")
        + &measure("one_vote", "votes", "value votes", "votes", "now")
        + &measure("rows_of", "votes", "count_rows", "rows", "now")
        + &measure("parties", "votes", "count_distinct party", "parties", "now")
        + &measure("extra", "city", "value extra", "dollars", "now")
        + "measure both\n  is income + extra\n  unit \"dollars\"\n\nmeasure less\n  is income - extra\n  unit \"dollars\"\n\n"
        + "measure rate\n  is income share_of extra\n  unit \"%\"\n  base \"the extra\"\n\n"
        + "term small\n  means people < 8\n\n"
}

type Tri = Option<bool>;
fn and(all: impl Iterator<Item = Tri>) -> Tri {
    let all: Vec<Option<bool>> = all.collect();
    match all.contains(&Some(false)) {
        true => Some(false),
        false => (!all.contains(&None)).then_some(true),
    }
}
fn not(a: Tri) -> Tri {
    a.map(|x| !x)
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum M {
    People,
    Before,
    Income,
    Votes,
    RowsOf,
    Parties,
    /// income + people, people - before, people of income: made of others.
    Both,
    Less,
}
impl M {
    fn name(self) -> &'static str {
        match self {
            M::People => "people",
            M::Before => "before",
            M::Income => "income",
            M::Votes => "votes",
            M::RowsOf => "rows_of",
            M::Parties => "parties",
            M::Both => "both",
            M::Less => "less",
        }
    }
    fn unit(self) -> &'static str {
        match self {
            M::People | M::Before => "people",
            M::Income => "dollars",
            M::Votes => "votes",
            M::RowsOf => "rows",
            M::Parties => "parties",
            M::Both => "dollars",
            M::Less => "dollars",
        }
    }
    fn of(self, c: &City) -> Option<i64> {
        match self {
            M::People => c.people,
            M::Before => c.before,
            M::Income => c.income,
            M::Votes => Some(c.votes.iter().map(|v| v.1).sum()),
            M::RowsOf => Some(c.votes.len() as i64),
            M::Parties => distinct([c].into_iter()),
            M::Both => Some(c.income? + c.extra),
            M::Less => Some(c.income? - c.extra),
        }
    }
}
fn distinct<'a>(all: impl Iterator<Item = &'a City>) -> Option<i64> {
    let mut seen = vec![];
    for (p, _) in all.flat_map(|c| &c.votes) {
        let p = (*p)?;
        if !seen.contains(&p) {
            seen.push(p)
        }
    }
    Some(seen.len() as i64)
}
const MEASURES: &[M] = &[M::People, M::Before, M::Income, M::Votes, M::RowsOf, M::Parties, M::Both, M::Less];

#[derive(Clone, Debug)]
enum Cond {
    Limit(M, &'static str, i64),
    Between(M, i64, i64),
    Mayor(Vec<&'static str>),
    Row(i64),
    RowOf(&'static str, i64),
    /// The votes of the rows of some parties, and of the rows that have from so many votes to so many.
    RowsOf(Vec<&'static str>, i64),
    RowsWith(i64, i64, i64),
    Rate(i64),
    Small,
    Same(bool),
    Grew(i64),
    And(Vec<Cond>),
    Or(Vec<Cond>),
    Not(Box<Cond>),
}
fn compare(a: i64, op: &str, b: i64) -> bool {
    match op {
        "<" => a < b,
        "<=" => a <= b,
        ">" => a > b,
        ">=" => a >= b,
        _ => a == b,
    }
}
impl Cond {
    fn draw(d: &mut Dice, deep: u32) -> Cond {
        match d.roll(if deep == 0 { 8 } else { 12 }) {
            0 if d.roll(2) == 0 => match d.roll(3) {
                0 => Cond::RowsOf(vec!["X", "Y"], d.roll(30) as i64),
                1 => {
                    let a = d.roll(15) as i64;
                    Cond::RowsWith(a, a + d.roll(6) as i64, d.roll(20) as i64)
                }
                _ => Cond::Rate(d.roll(200) as i64),
            },
            0..=2 => Cond::Limit(d.one(MEASURES), d.one(&["<", "<=", ">", ">=", "="]), d.roll(20) as i64 - 2),
            3 => {
                let a = d.roll(12) as i64;
                Cond::Between(d.one(MEASURES), a, a + 1 + d.roll(10) as i64)
            }
            4 => {
                if d.roll(2) == 0 {
                    Cond::Mayor(vec![d.one(PARTIES)])
                } else {
                    Cond::Mayor(vec!["X", "Z"])
                }
            }
            5 => {
                if d.roll(2) == 0 {
                    Cond::Row(d.roll(20) as i64)
                } else {
                    Cond::RowOf(d.one(PARTIES), d.roll(20) as i64)
                }
            }
            6 => {
                if d.roll(2) == 0 {
                    Cond::Small
                } else {
                    Cond::Same(d.roll(2) == 0)
                }
            }
            7 => Cond::Grew(d.roll(30) as i64 - 15),
            8 | 9 => Cond::And((0..2 + d.roll(2)).map(|_| Cond::draw(d, deep - 1)).collect()),
            10 => Cond::Or((0..2 + d.roll(2)).map(|_| Cond::draw(d, deep - 1)).collect()),
            _ => loop {
                let c = Cond::draw(d, deep - 1);
                if !c.denies() {
                    break Cond::Not(c.into());
                }
            },
        }
    }
    fn denies(&self) -> bool {
        match self {
            Cond::Not(_) => true,
            Cond::And(a) | Cond::Or(a) => a.iter().any(Cond::denies),
            _ => false,
        }
    }
    fn text(&self) -> String {
        let inside = |all: &[Cond], by: &str| all.iter().map(Cond::closed).collect::<Vec<_>>().join(by);
        match self {
            Cond::Limit(m, op, n) => format!("{} {op} {n}", m.name()),
            Cond::Between(m, a, b) => format!("{} >= {a} and < {b}", m.name()),
            Cond::Mayor(one) if one.len() == 1 => format!("mayor is \"{}\"", one[0]),
            Cond::Mayor(all) => {
                format!("mayor is one_of {}", all.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", "))
            }
            Cond::Row(n) => format!("some row (one_vote > {n})"),
            Cond::RowOf(p, n) => format!("votes for party \"{p}\" > {n}"),
            Cond::RowsOf(all, n) => {
                format!("votes for party one_of {} > {n}", all.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", "))
            }
            Cond::RowsWith(a, b, n) => format!("votes for votes {a} to {b} > {n}"),
            Cond::Rate(n) => format!("rate > {n}%"),
            Cond::Small => "meets small".into(),
            Cond::Same(same) => format!("mayor is {} mayor", if *same { "equal_to" } else { "different_from" }),
            Cond::Grew(n) => format!("change from before to people > {n}"),
            Cond::And(all) => inside(all, " and "),
            Cond::Or(all) => inside(all, " or "),
            Cond::Not(c) => format!("not ({})", c.text()),
        }
    }
    fn closed(&self) -> String {
        match self {
            Cond::And(_) | Cond::Or(_) | Cond::Between(..) => format!("({})", self.text()),
            _ => self.text(),
        }
    }
    fn of(&self, c: &City) -> Tri {
        match self {
            Cond::Limit(m, op, n) => m.of(c).map(|x| compare(x, op, *n)),
            Cond::Between(m, a, b) => m.of(c).map(|x| x >= *a && x < *b),
            Cond::Mayor(all) => c.mayor.map(|m| all.contains(&m)),
            Cond::Row(n) => Some(c.votes.iter().any(|v| v.1 > *n)),
            // who has no row of the party has no value
            Cond::RowOf(p, n) => {
                let own: Vec<i64> = c.votes.iter().filter(|v| v.0 == Some(*p)).map(|v| v.1).collect();
                (!own.is_empty()).then(|| own.iter().sum::<i64>() > *n)
            }
            Cond::RowsOf(all, n) => {
                let own: Vec<i64> = c.votes.iter().filter(|v| v.0.is_some_and(|p| all.contains(&p))).map(|v| v.1).collect();
                (!own.is_empty()).then(|| own.iter().sum::<i64>() > *n)
            }
            Cond::RowsWith(a, b, n) => {
                let own: Vec<i64> = c.votes.iter().filter(|v| v.1 >= *a && v.1 <= *b).map(|v| v.1).collect();
                (!own.is_empty()).then(|| own.iter().sum::<i64>() > *n)
            }
            // a share is of something, and is not below zero
            Cond::Rate(n) => c.income.filter(|i| *i >= 0 && c.extra > 0).map(|i| i * 100 > n * c.extra),
            Cond::Small => c.people.map(|x| x < 8),
            Cond::Same(same) => c.mayor.map(|_| *same),
            Cond::Grew(n) => Some(c.people? - c.before? > *n),
            Cond::And(all) => and(all.iter().map(|x| x.of(c))),
            Cond::Or(all) => not(and(all.iter().map(|x| not(x.of(c))))),
            Cond::Not(x) => not(x.of(c)),
        }
    }
}
#[derive(Clone, Debug, Default)]
struct Set {
    state: Option<&'static str>,
    piece: Option<(&'static str, &'static str)>,
    /// From one key to another.
    keys: Option<(i64, i64)>,
    except: Vec<i64>,
    only: Option<Cond>,
}
impl Set {
    fn draw(d: &mut Dice, all: &[City]) -> Set {
        // the size of a range of keys is known when it is asked alone
        if d.roll(8) == 0 {
            let a = 1 + d.roll(all.len() as u64) as i64;
            let keys = Some((a, a + 1 + d.roll(4) as i64));
            return Set { keys, only: (d.roll(3) == 0).then(|| Cond::draw(d, 1)), ..Set::default() };
        }
        Set {
            keys: None,
            state: (d.roll(3) == 0).then(|| all[d.roll(all.len() as u64) as usize].state),
            piece: (d.roll(3) == 0).then(|| d.one(PIECES)),
            except: if d.roll(5) == 0 { vec![all[d.roll(all.len() as u64) as usize].code] } else { vec![] },
            only: (d.roll(3) == 0).then(|| Cond::draw(d, 1)),
        }
    }
    fn text(&self) -> String {
        let mut inside = vec![];
        inside.extend(self.state.map(|s| format!("state \"{s}\"")));
        inside.extend(self.keys.map(|(a, b)| format!("code {a} to {b}")));
        inside.extend(self.piece.map(|p| format!("name contains \"{}\"", p.0)));
        let inside = if inside.is_empty() { String::new() } else { format!(" in {}", inside.join(", ")) };
        let except = self.except.iter().map(|k| format!(" except key {k}")).collect::<String>();
        format!("cities{inside}{except}{}", self.only.as_ref().map(|c| format!(" where {}", c.text())).unwrap_or_default())
    }
    /// Who is in it; none when the data do not tell.
    fn of<'a>(&self, all: &'a [City]) -> Option<Vec<&'a City>> {
        let mut here: Vec<&City> = all.iter().filter(|c| self.state.is_none_or(|s| c.state == s)).collect();
        if let Some((a, b)) = self.keys {
            here.retain(|c| c.code >= a && c.code <= b);
            // somebody of the range is not in the data
            if here.len() as i64 != b - a + 1 {
                return None;
            }
        }
        if let Some((_, piece)) = self.piece {
            if here.iter().any(|c| c.name.is_none()) {
                return None;
            }
            here.retain(|c| NAMES.iter().any(|n| Some(n.0) == c.name && n.1.contains(piece)));
            if here.is_empty() {
                return None;
            }
        }
        if self.except.iter().any(|k| here.iter().all(|c| c.code != *k)) {
            return None;
        }
        here.retain(|c| !self.except.contains(&c.code));
        if let Some(only) = &self.only {
            if here.iter().any(|c| only.of(c).is_none()) {
                return None;
            }
            here.retain(|c| only.of(c) == Some(true));
        }
        Some(here)
    }
}
fn called(c: &City) -> Value {
    c.name.map_or_else(|| json!(c.code.to_string()), |n| json!(n))
}
/// A fraction as an answer prints it: as it is when it ends within 9 places, else with 4.
fn print(a: i128, b: i128) -> String {
    let (a, b) = if b < 0 { (-a, -b) } else { (a, b) };
    for d in 0..=9u32 {
        let p = 10i128.pow(d);
        if (a * p) % b == 0 {
            return write(a * p / b, d);
        }
    }
    let (p, sign) = (10i128.pow(4), if a < 0 { -1 } else { 1 });
    write(sign * ((2 * a.abs() * p + b) / (2 * b)), 4)
}
fn write(n: i128, d: u32) -> String {
    if d == 0 {
        return n.to_string();
    }
    let p = 10i128.pow(d);
    format!("{}{}.{:0w$}", if n < 0 { "-" } else { "" }, n.abs() / p, n.abs() % p, w = d as usize)
}
/// The value at a percentile, as it is printed. Who has no value may be anywhere, from the first to the last: there is an answer
/// when it makes no difference, or when both ends print the same.
fn percentile(all: &[Option<i64>], p: i128) -> Option<String> {
    let end = |unknown: i64| -> Option<i128> {
        let mut v: Vec<i64> = all.iter().map(|x| x.unwrap_or(unknown)).collect();
        v.sort_unstable();
        let at = (v.len() as i128 - 1) * p;
        let (i, part) = ((at / 100) as usize, at % 100);
        let next = if part == 0 { v[i] } else { v[i + 1] };
        (v[i] != unknown && next != unknown).then(|| v[i] as i128 * 100 + (next - v[i]) as i128 * part)
    };
    let (a, b) = (end(i64::MIN / 4)?, end(i64::MAX / 4)?);
    if a == b {
        return Some(print(a, 100));
    }
    let round = |x: i128, d: u32| {
        let half = (2 * x.abs() * 10i128.pow(d) + 100) / 200;
        if x < 0 { -half } else { half }
    };
    (0..=4).rev().find(|d| round(a, *d) == round(b, *d)).map(|d| write(round(a, d), d))
}
/// Key, place and who is tied, in order; none when somebody has no value.
fn places<'a>(here: &[&'a City], by: impl Fn(&City) -> Option<(i64, i64)>, highest: bool) -> Option<Vec<(usize, &'a City)>> {
    let value: Vec<(i64, i64)> = here.iter().map(|c| by(c)).collect::<Option<_>>()?;
    let before = |a: (i64, i64), b: (i64, i64)| if highest { a.0 * b.1 > b.0 * a.1 } else { a.0 * b.1 < b.0 * a.1 };
    let mut out: Vec<(usize, &City)> =
        here.iter().enumerate().map(|(i, c)| (1 + value.iter().filter(|v| before(**v, value[i])).count(), *c)).collect();
    out.sort_by_key(|x| x.0);
    Some(out)
}
/// A question, and its answer: none when there is not one.
fn question(d: &mut Dice, all: &[City]) -> (String, Option<Value>) {
    let set = Set::draw(d, all);
    let here = set.of(all);
    let (m, cond) = (d.one(MEASURES), Cond::draw(d, 2));
    let (high, order) = if d.roll(2) == 0 { (true, "highest") } else { (false, "lowest") };
    let change = d.roll(6) == 0;
    let by = |c: &City| if change { c.people.zip(c.before).map(|(a, b)| (a - b, 1)) } else { m.of(c).map(|x| (x, 1)) };
    let by_text = if change { "change from before to people".to_owned() } else { m.name().to_owned() };
    let nth = |n: u64| {
        format!(
            "{n}{}",
            match n {
                1 | 21 => "st",
                2 | 22 => "nd",
                3 | 23 => "rd",
                _ => "th",
            }
        )
    };
    let met = |here: &[&City]| here.iter().map(|c| cond.of(c)).collect::<Vec<Tri>>();
    let given = |line: &mut serde_json::Map<String, Value>, m: M, v: Option<i64>| match v {
        Some(v) => {
            line.insert("value".into(), json!(v.to_string()));
            line.insert("unit".into(), json!(m.unit()));
        }
        None => {
            line.insert("why".into(), json!("?"));
        }
    };
    let lines = |who: Vec<(Option<usize>, &City)>, by: &[M]| -> Value {
        who.into_iter()
            .map(|(place, c)| {
                let mut line = serde_json::Map::new();
                line.extend(place.map(|p| ("place".to_owned(), json!(p))));
                line.insert("who".into(), called(c));
                if let [one] = by {
                    given(&mut line, *one, one.of(c));
                } else if !by.is_empty() {
                    let of = |m: &M| {
                        let mut x = serde_json::Map::from_iter([("measure".to_owned(), json!(m.name()))]);
                        given(&mut x, *m, m.of(c));
                        Value::Object(x)
                    };
                    line.insert("measures".into(), by.iter().map(of).collect());
                }
                Value::Object(line)
            })
            .collect()
    };
    match d.roll(17) {
        0 => {
            let c = &all[d.roll(all.len() as u64) as usize];
            (format!("{} of key {} in cities is ?", m.name(), c.code), m.of(c).map(|x| json!(x.to_string())))
        }
        1 => {
            let yes = here.as_ref().map(|h| met(h)).filter(|t| !t.contains(&None));
            let n = yes.map(|t| t.iter().filter(|x| **x == Some(true)).count());
            (format!("? of {} have {}", set.text(), cond.text()), n.map(|n| json!(n.to_string())))
        }
        2 => {
            let yes = here.as_ref().map(|h| met(h)).filter(|t| !t.contains(&None) && !t.is_empty());
            let n =
                yes.map(|t| json!(print(t.iter().filter(|x| **x == Some(true)).count() as i128 * 100, t.len() as i128) + "%"));
            (format!("?% of {} have {}", set.text(), cond.text()), n)
        }
        3 => {
            let yes = here.as_ref().filter(|h| !h.is_empty() && !met(h).contains(&None));
            let who = yes.map(|h| h.iter().filter(|c| cond.of(c) == Some(true)).map(|c| called(c)).collect::<Value>());
            (format!("only ? of {} have {}", set.text(), cond.text()), who)
        }
        4..=6 => {
            let (word, t) = (d.one(&["all", "no", "some", "most"]), here.as_ref().map(|h| met(h)));
            let t = t.and_then(|t| {
                let (yes, no) = (t.iter().filter(|x| **x == Some(true)).count(), t.iter().filter(|x| **x == Some(false)).count());
                let open = t.len() - yes - no;
                match word {
                    "some" if yes > 0 => Some(true),
                    "some" => (open == 0).then_some(false),
                    _ if t.is_empty() => None,
                    "all" if no > 0 => Some(false),
                    "no" if yes > 0 => Some(false),
                    "all" | "no" => (open == 0).then_some(true),
                    _ if yes * 2 > t.len() => Some(true),
                    _ => ((yes + open) * 2 <= t.len()).then_some(false),
                }
            });
            (format!("{word} {} have {}", set.text(), cond.text()), t.map(|t| json!(t)))
        }
        7 | 8 => {
            let n = 1 + d.roll(4);
            let who = here
                .as_ref()
                .and_then(|h| places(h, by, high))
                .map(|p| p.into_iter().filter(|x| x.0 as u64 == n).map(|x| called(x.1)).collect::<Vec<_>>());
            let who = who.filter(|w| !w.is_empty()).map(|w| if let [one] = &w[..] { one.clone() } else { json!(w) });
            (format!("? is {} {order} of {} by {by_text}", nth(n), set.text()), who)
        }
        9 => {
            let c = &all[d.roll(all.len() as u64) as usize];
            let p = here.as_ref().and_then(|h| places(h, by, high)).and_then(|p| p.into_iter().find(|x| x.1.code == c.code));
            (format!("key {} is ? {order} of {} by {by_text}", c.code, set.text()), p.map(|p| json!(p.0.to_string())))
        }
        10 | 11 => {
            let (from, more) = (1 + d.roll(3), d.roll(4));
            let with: Vec<M> = (0..d.roll(3)).map(|_| d.one(MEASURES)).collect();
            let to = from + more;
            let list = here.as_ref().and_then(|h| places(h, by, high)).filter(|p| p.len() as u64 >= to);
            let who = list.map(|p| {
                p.into_iter().filter(|x| (from..=to).contains(&(x.0 as u64))).map(|x| (Some(x.0), x.1)).collect::<Vec<_>>()
            });
            let first = if change { vec![] } else { vec![m] };
            let shown: Vec<M> = first.into_iter().chain(with.iter().copied()).collect();
            let more = with.iter().map(|m| m.name()).collect::<Vec<_>>().join(" and ");
            let more = if with.is_empty() { String::new() } else { format!(" with {more}") };
            let answer = who.filter(|w| !w.is_empty()).map(|w| {
                // a change with one measure beside it has a list of one
                if change && with.len() == 1 {
                    let mut all = lines(w, &[with[0], with[0]]);
                    all.as_array_mut().unwrap().iter_mut().for_each(|l| l["measures"].as_array_mut().unwrap().truncate(1));
                    all
                } else {
                    lines(w, &shown)
                }
            });
            (format!("? are {} to {} {order} of {} by {by_text}{more}", nth(from), nth(to), set.text()), answer)
        }
        12 => {
            let by: Vec<M> = (0..1 + d.roll(3)).map(|_| d.one(MEASURES)).collect();
            let said = by.iter().map(|m| m.name()).collect::<Vec<_>>().join(" and ");
            let who = here.filter(|h| !h.is_empty()).map(|h| lines(h.into_iter().map(|c| (None, c)).collect(), &by));
            (format!("{said} of each {} is ?", set.text()), who)
        }
        13 => {
            // in all of them together
            let (word, m) =
                d.one(&[("sum_people", M::People), ("votes", M::Votes), ("rows_of", M::RowsOf), ("parties", M::Parties)]);
            let total = here.filter(|h| !h.is_empty()).and_then(|h| match m {
                M::Parties => distinct(h.into_iter()),
                m => h.into_iter().map(|c| m.of(c)).sum::<Option<i64>>(),
            });
            (format!("total {word} of all {} is ?", set.text()), total.map(|x| json!(x.to_string())))
        }
        14 => {
            let p = d.one(&[0, 10, 25, 50, 75, 90, 100]);
            let values = here.filter(|h| !h.is_empty()).map(|h| h.iter().map(|c| m.of(c)).collect::<Vec<_>>());
            let known = values.clone().and_then(|v| v.into_iter().collect::<Option<Vec<_>>>());
            let (word, x) = match d.roll(5) {
                0 => ("median".to_owned(), values.and_then(|v| percentile(&v, 50))),
                1 => ("highest".to_owned(), known.map(|v| v.iter().max().unwrap().to_string())),
                2 => ("lowest".to_owned(), known.map(|v| v.iter().min().unwrap().to_string())),
                3 => ("simple mean".to_owned(), known.map(|v| print(v.iter().sum::<i64>() as i128, v.len() as i128))),
                _ => (format!("percentile {p}"), values.and_then(|v| percentile(&v, p))),
            };
            (format!("{word} {} of all {} is ?", m.name(), set.text()), x.map(|x| json!(x)))
        }
        15 => {
            let n = 1 + d.roll(4) as usize;
            let (end, high) = if d.roll(2) == 0 { ("top", true) } else { ("bottom", false) };
            let total = here.and_then(|h| places(&h, |c| m.of(c).map(|x| (x, 1)), high)).filter(|p| p.len() >= n).and_then(|p| {
                // of a set whose size is declared, all of them are not the top
                if p.len() == n && set.piece.is_none() && set.only.is_none() {
                    return None;
                }
                let clear = p.get(n).is_none_or(|next| next.0 == n + 1);
                p[..n].iter().map(|x| x.1.people).sum::<Option<i64>>().filter(|_| clear)
            });
            (format!("total sum_people of {end} {n} {} by {} is ?", set.text(), m.name()), total.map(|x| json!(x.to_string())))
        }
        _ => {
            let (c, op, n) = (&all[d.roll(all.len() as u64) as usize], d.one(&["<", "<=", ">", ">=", "="]), d.roll(20) as i64);
            // a limit that nothing could break says nothing
            let empty = op == ">=" && n == 0 && matches!(m, M::RowsOf | M::Parties);
            let t = m.of(c).filter(|_| !empty).map(|x| json!(compare(x, op, n)));
            (format!("{} of key {} in cities is {op} {n}", m.name(), c.code), t)
        }
    }
}
/// Why there is no value is for a person: here it is only that there is none.
fn plain(mut v: Value) -> Value {
    fn walk(v: &mut Value) {
        match v {
            Value::Array(a) => a.iter_mut().for_each(walk),
            Value::Object(o) => o.iter_mut().for_each(|(k, v)| if k == "why" { *v = json!("?") } else { walk(v) }),
            _ => {}
        }
    }
    walk(&mut v);
    v
}

#[test]
fn every_search_answers_what_a_plain_count_gives() {
    let rounds: u64 = std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(400);
    let seed: u64 = std::env::var("SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut d = Dice(seed);
    let (mut answered, mut left, mut wrong) = (0, 0, vec![]);
    for _ in 0..rounds {
        let all = cities(&mut d);
        let words = vocabulary(&all);
        let book_of = |more: &str, rows: &Data| book::book(vec![("a.psefo".into(), format!("{words}{more}"))], Some(rows), false);
        let open = Open::new(book_of("", &data(&all)).unwrap(), data(&all)).unwrap();
        for _ in 0..25 {
            let (q, want) = question(&mut d, &all);
            let text = format!("ask q\n  {q}\n");
            let got: Answer = match open.ask(&text) {
                Ok(a) => a["q"].clone(),
                Err(e) => {
                    wrong.push(format!("{q}\n   refused: {e}"));
                    continue;
                }
            };
            let rows = data(&all);
            let alone = book::ask(&book_of(&text, &rows).unwrap(), &rows).unwrap();
            if alone["q"] != got {
                wrong.push(format!("{q}\n   open {got:?}\n   alone {:?}", alone["q"]));
            }
            if got.answer.clone().map(plain) != want {
                wrong.push(format!("{q}\n   expected {want:?}\n   got {got:?}\n   of {all:?}"));
                continue;
            }
            if want.is_some() {
                answered += 1
            } else {
                left += 1
            }
            // the answer is a claim that stands alone
            if let Some(claim) = &got.claim {
                let (e, _) = book::check(&book_of(claim, &rows).unwrap_or_else(|e| panic!("{q}\n{claim}\n{e}")), &rows).unwrap();
                if e.is_empty() || e.values().any(|e| e.verdict != Verdict::True) {
                    wrong.push(format!("{q}\n   its claim is not proved: {claim} {e:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong of {}:\n{}", wrong.len(), rounds * 25, wrong[..wrong.len().min(12)].join("\n"));
    assert!(answered > rounds * 10 && left > rounds, "{answered} {left}");
}
