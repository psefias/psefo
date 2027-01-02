//! Questions. A question is a claim with a "?" in the place of what is not known: how much, how many, who, in what place, which
//! ones; without a "?", whether it is so. What is found fills the place, and the claim it makes goes through the verifier: only
//! what the verifier proves is an answer.
use crate::{
    eval::{Evaluation, Evaluator, Named, Verdict},
    model::*,
    rows::{Rows, text},
    value::{Exact, Interval, Rat},
};
use indexmap::IndexMap;
use psefo_core::order::Ordered;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// The decimals of a value that does not end, when the question does not say how many.
const PLACES: u32 = 4;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    /// "634446.3", "49.96%", "SP"; a list for the entities of "only ?" or of a tie; true or false when nothing was left open; a
    /// list of `Line` for the questions that have many.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Value>,
    /// The unit of a number that is not a percentage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Of the claim that answers. Without an answer: false when the question supposes what is not so, unproven when the data do
    /// not decide it.
    pub verdict: Verdict,
    /// The answer as a claim, or as the claims of its lines, ready to be kept in a file and checked by anyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
    pub result: String,
    pub evidence: Vec<String>,
    pub reasons: Vec<String>,
}
/// One line of an answer that has many: who, in what place, and the value, or why there is none.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<u64>,
    pub who: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When many measures are asked, the value by each; then the line has no value of its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<Measurement>,
}
/// The value by one of the measures asked, or why there is none.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measurement {
    pub measure: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
impl Line {
    fn open(&self) -> bool {
        self.why.is_some() || self.measures.iter().any(|m| m.why.is_some())
    }
}
impl Answer {
    /// Answered, with no line left without a value.
    pub fn whole(&self) -> bool {
        self.answer.is_some() && self.verdict != Verdict::Unproven
    }
    /// For a person: "634446.3 habitantes", "SP", "yes", or why there is no answer.
    pub fn said(&self) -> String {
        let one = |v: &Value| match v {
            Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
            Value::Array(all) if all.is_empty() => "none".into(),
            Value::Array(all) if all[0].is_object() => all
                .iter()
                .map(|l| {
                    let place = l.get("place").map(|p| format!("{p}. ")).unwrap_or_default();
                    let value = |l: &Value| {
                        let value = match (l.get("value"), l.get("why")) {
                            (Some(Value::Array(v)), _) => format!(": {}", v.iter().map(text).collect::<Vec<_>>().join(", ")),
                            (Some(v), _) => format!(": {}", text(v)),
                            (None, Some(why)) => format!(": not decided ({})", text(why)),
                            _ => String::new(),
                        };
                        value + &l.get("unit").map(|u| format!(" {}", text(u))).unwrap_or_default()
                    };
                    let many = l.get("measures").and_then(Value::as_array).into_iter().flatten();
                    let many: String = many.map(|m| format!("\n    {}{}", text(&m["measure"]), value(m))).collect();
                    format!("\n  {place}{}{}{many}", text(&l["who"]), value(l))
                })
                .collect(),
            Value::Array(all) => all.iter().map(text).collect::<Vec<_>>().join(", "),
            v => text(v),
        };
        match &self.answer {
            Some(Value::Bool(false)) => {
                format!("no: {}", [std::slice::from_ref(&self.result), &self.evidence[..]].concat().join("; "))
            }
            Some(v) => one(v) + &self.unit.as_ref().map_or(String::new(), |u| format!(" {u}")),
            None => {
                let why: Vec<&str> = self.reasons.iter().chain(&self.evidence).map(String::as_str).collect();
                let what =
                    if self.verdict == Verdict::False { "no answer, the question does not fit the data" } else { "not decided" };
                format!("{what}: {} ({})", self.result, why.join("; "))
            }
        }
    }
    fn none(e: Evaluation) -> Self {
        let Evaluation { verdict, result, evidence, reasons } = e;
        Self { answer: None, unit: None, verdict, claim: None, result, evidence, reasons }
    }
}
fn no_answer(verdict: Verdict, why: String) -> Evaluation {
    Evaluation { verdict, result: "no answer".into(), evidence: vec![], reasons: vec![why] }
}

fn some_of(mut names: Vec<String>) -> String {
    let more = names.len().saturating_sub(5);
    names.truncate(5);
    names.join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() }
}
fn undecided(open: Vec<String>) -> Vec<String> {
    vec![format!("not decided for {}", some_of(open))]
}

/// What a question leaves open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Value,
    Who,
    Position,
    Which,
}
pub fn open(e: &Entry) -> Option<Open> {
    match e.claim.as_ref()? {
        Claim::Rank { who: Value::Null, .. } => Some(Open::Who),
        Claim::Rank { position: 0, .. } => Some(Open::Position),
        Claim::Only { who, .. } if who.is_empty() => Some(Open::Which),
        _ => (e.kind == Kind::Number && e.value.is_none()).then_some(Open::Value),
    }
}
/// The question with something in its place, so that the rules can be asked about the rest of it.
pub(crate) fn supposed(v: &Vocabulary, e: &Entry) -> Entry {
    let mut e = e.clone();
    match (open(&e), &mut e.claim) {
        (Some(Open::Who), Some(Claim::Rank { who, .. })) => *who = json!("?"),
        (Some(Open::Position), Some(Claim::Rank { position, .. })) => *position = 1,
        (Some(Open::Which), Some(Claim::Only { who, .. })) => *who = vec![json!("?")],
        (Some(Open::Value), Some(Claim::Value { of, text, .. })) => {
            match v.measures.get(&of.scalar.measure).map(|m| m.unit.as_str()) {
                Some("text") => (e.kind, *text) = (Kind::Fact, Some(OneOrMore::One("?".into()))),
                Some("date") => (e.kind, e.value) = (Kind::Date, Some("2026-01-01".into())),
                _ => (e.value, e.decimals) = (Some(json!(1)), e.decimals.or(Some(0))),
            }
        }
        (Some(Open::Value), _) => (e.value, e.decimals) = (Some(json!(1)), e.decimals.or(Some(0))),
        _ => {}
    }
    e
}

/// The claims that a question supposes, for the rules to see.
pub(crate) fn to_check(v: &Vocabulary, q: &Question) -> Vec<Entry> {
    let entry = |claim| Entry { claim: Some(claim), ..Entry::default() };
    let fact = |claim| Entry { kind: Kind::Fact, ..entry(claim) };
    match q {
        Question::One(e) => vec![supposed(v, e)],
        Question::Places { set, by, order, from, decimals, with, .. } => [fact(Claim::Rank {
            set: set.clone(),
            by: by.clone(),
            order: *order,
            who: json!("?"),
            position: *from,
            ties: vec![],
            decimals: *decimals,
        })]
        .into_iter()
        .chain(with.iter().map(|s| supposed(v, &entry(value_of(v, s, &set.over, json!("?"))))))
        .collect(),
        Question::Each { scalars, set, decimals } => {
            let how_many = entry(Claim::Count { set: set.clone(), conditions: vec![], unit: None, is: None });
            let one = |s| supposed(v, &Entry { decimals: *decimals, ..entry(value_of(v, s, &set.over, json!("?"))) });
            let how_many = Entry { value: Some(json!(1)), decimals: Some(0), ..how_many };
            [how_many].into_iter().chain(scalars.iter().map(one)).collect()
        }
    }
}
fn value_of(v: &Vocabulary, scalar: &Scalar, over: &str, key: Value) -> Claim {
    let data = v.measures.get(&scalar.measure).map_or("", |m| &m.data);
    let at = v.universes.get(over).map(|u| Filter::from_iter([(u.key_in(data).to_owned(), key)]));
    let of = Quantity {
        summary: None,
        scalar: scalar.clone(),
        at,
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };
    Claim::Value { of, is: None, text: None }
}

/// The answers of a document's questions, by their ids.
pub fn answers(doc: &Document, v: &Vocabulary, rows: &dyn Rows) -> IndexMap<String, Answer> {
    let (entries, none) = (doc.questions(), IndexMap::new());
    let evaluator = Evaluator::new(v, &none, rows);
    let with = Asks(&evaluator);
    entries.into_iter().map(|(id, q)| (id.to_owned(), with.ask_many(id, q))).collect()
}
pub fn answer(v: &Vocabulary, rows: &dyn Rows, id: &str, question: &Entry) -> Answer {
    Asks(&Evaluator::new(v, &IndexMap::new(), rows)).ask(id, question)
}

/// The number that a range prints: with the decimals asked for, or the most that all of the range has in common.
fn one_number(x: &Interval, stored: Option<&(Rat, u32)>, asked: Option<u32>) -> Option<(Rat, u32)> {
    let common = |d: u32| match (x.round(d).lo, x.round(d).hi) {
        (Exact::Fin(a), Exact::Fin(b)) if a == b => Some((a, d)),
        _ => None,
    };
    match (asked, stored) {
        (Some(d), Some((r, own))) if d == *own => Some((r.round(d), d)),
        (Some(d), _) => common(d),
        (None, Some((r, own))) => Some((r.round(*own), *own)),
        (None, None) => {
            if let (true, Some(r)) = (x.is_point(), x.lo.as_fin())
                && let Some(d) = (0..=9).find(|d| r.round(*d) == *r)
            {
                return Some((r.clone(), d));
            }
            (0..=PLACES).rev().find_map(common)
        }
    }
}

/// The entities of a set in order.
enum Ranking {
    /// Everyone has an exact value.
    Made(Arc<Option<Ordered>>, Order),
    /// Key, name and the value that orders them.
    Read(Vec<(String, String, Interval)>, Order),
}
impl Ranking {
    fn made(&self) -> Option<(&Ordered, Order)> {
        if let Self::Made(o, order) = self { Some((o.as_ref().as_ref()?, *order)) } else { None }
    }
    fn read(&self) -> &[(String, String, Interval)] {
        if let Self::Read(all, _) = self { all } else { &[] }
    }
    fn len(&self) -> usize {
        self.made().map_or_else(|| self.read().len(), |(o, _)| o.count())
    }
    /// Key and name.
    fn get(&self, i: usize) -> Option<(&str, &str)> {
        match self.made() {
            Some((o, order)) => o.nth(order, i).map(|m| (m.key.as_str(), m.name.as_str())),
            None => self.read().get(i).map(|x| (x.0.as_str(), x.1.as_str())),
        }
    }
    fn line_of(&self, key: &str) -> Option<usize> {
        match self.made() {
            Some((o, order)) => o.line_of(order, key),
            None => self.read().iter().position(|x| x.0 == key),
        }
    }
    /// The place of one of them, and who is tied with it, key and name.
    fn place(&self, i: usize) -> Option<(u64, Vec<(&str, &str)>)> {
        if let Some((o, order)) = self.made() {
            let (place, tied) = o.place(order, i)?;
            return Some((place, tied.into_iter().map(|m| (m.key.as_str(), m.name.as_str())).collect()));
        }
        let Self::Read(list, order) = self else { return None };
        let me = list.get(i)?;
        let before = |x: &Interval| if *order == Order::Highest { x.greater(&me.2) } else { me.2.greater(x) };
        let place = 1 + list.iter().filter(|x| before(&x.2) == Some(true)).count() as u64;
        let tied = list.iter().filter(|x| x.0 != me.0 && x.2.equal(&me.2) == Some(true));
        Some((place, tied.map(|x| (x.0.as_str(), x.1.as_str())).collect()))
    }
}

/// What the core measures, for a question to be answered with claims that it proves.
struct Asks<'e, 'a>(&'e Evaluator<'a>);
impl<'a> std::ops::Deref for Asks<'_, 'a> {
    type Target = Evaluator<'a>;
    fn deref(&self) -> &Evaluator<'a> {
        self.0
    }
}
impl Asks<'_, '_> {
    fn ask_many(&self, id: &str, question: &Question) -> Answer {
        let v = self.vocabulary();
        if let Question::One(e) = question {
            return self.ask(id, e);
        }
        let refused: Vec<String> =
            to_check(v, question).iter().flat_map(|e| crate::rules::problems(v, &IndexMap::new(), e)).collect();
        if !refused.is_empty() {
            let result = "refused".into();
            return Answer::none(Evaluation { verdict: Verdict::False, result, evidence: vec![], reasons: refused });
        }
        let (mut lines, mut claims, mut asked) = (vec![], vec![], 0);
        // the value of one by a measure, as a question of its own
        let mut value = |scalar: &Scalar, set: &Set, key: &str, decimals, claims: &mut Vec<String>| {
            asked += 1;
            let claim = value_of(v, scalar, &set.over, self.key_value(&set.over, key));
            let a = self.ask(&format!("{id}.value_{asked}"), &Entry { claim: Some(claim), decimals, ..Entry::default() });
            let why = a.answer.is_none().then(|| a.reasons.first().unwrap_or(&a.result).clone());
            claims.extend(a.claim);
            Measurement { measure: scalar.measure.clone(), value: a.answer, unit: a.unit, why }
        };
        let line = |place, who| Line { place, who, value: None, unit: None, why: None, measures: vec![] };
        match question {
            Question::One(_) => unreachable!("answered above"),
            Question::Each { scalars, set, decimals } => {
                let (people, lacking) = match self.entities_of(set) {
                    Ok(x) => x,
                    Err(why) => return Answer::none(no_answer(Verdict::Unproven, why)),
                };
                for (key, name) in people {
                    let all: Vec<_> = scalars.iter().map(|s| value(s, set, &key, *decimals, &mut claims)).collect();
                    let of = line(None, name);
                    lines.push(match <[Measurement; 1]>::try_from(all) {
                        Ok([one]) => Line { value: one.value, unit: one.unit, why: one.why, ..of },
                        Err(measures) => Line { measures, ..of },
                    });
                }
                let why = Some("it is not in the data".to_owned());
                lines.extend(lacking.into_iter().map(|who| Line { why: why.clone(), ..line(None, who) }));
            }
            Question::Places { set, by, order, from, to, decimals, with } => {
                let list = match self.ranking(set, by, *order, *decimals) {
                    Ok(x) => x,
                    Err(why) => return Answer::none(no_answer(Verdict::Unproven, why)),
                };
                if usize::try_from(*to).map_or(true, |n| n > list.len()) {
                    return Answer::none(no_answer(Verdict::False, format!("there are {} in the set", list.len())));
                }
                let mut places = 0;
                for i in 0..list.len() {
                    let (Some((key, name)), Some((place, tied))) = (list.get(i), list.place(i)) else { break };
                    if place > *to {
                        break;
                    }
                    if place < *from {
                        continue;
                    }
                    places += 1;
                    let claim = self.in_place(key, place, &tied, set, by, *order, *decimals);
                    let e = Entry { kind: Kind::Fact, claim: Some(claim), ..Entry::default() };
                    let proved = self.evaluate(&e);
                    if proved.verdict != Verdict::True {
                        return Answer::none(proved);
                    }
                    claims.push(self.said(&format!("{id}.place_{}", places), &e));
                    // how much it changed is asked with "change in … from … to … is ?"
                    let first = if let By::Value(s) = by { Some(value(s, set, key, *decimals, &mut claims)) } else { None };
                    let others: Vec<_> = with.iter().map(|s| value(s, set, key, None, &mut claims)).collect();
                    let of = line(Some(place), name.to_owned());
                    lines.push(match first {
                        Some(one) if others.is_empty() => Line { value: one.value, unit: one.unit, why: one.why, ..of },
                        first => Line { measures: first.into_iter().chain(others).collect(), ..of },
                    });
                }
            }
        }
        if lines.is_empty() {
            let why = match question {
                Question::Places { .. } => "nobody has these places: a tie before them",
                _ => "nobody is in the set",
            };
            return Answer::none(no_answer(Verdict::False, why.into()));
        }
        let open = lines.iter().filter(|l| l.open()).count();
        Answer {
            answer: Some(json!(lines)),
            unit: None,
            verdict: if open == 0 { Verdict::True } else { Verdict::Unproven },
            claim: (!claims.is_empty()).then(|| claims.join("\n")),
            result: format!("{} of {} with a value", lines.len() - open, lines.len()),
            evidence: vec![],
            reasons: vec![],
        }
    }
    /// Everyone in order, or why the order is open.
    fn ranking(&self, set: &Set, by: &By, order: Order, decimals: Option<u32>) -> Result<Ranking, String> {
        let made = self.in_order(set, by, decimals);
        if made.is_some() {
            return Ok(Ranking::Made(made, order));
        }
        let (people, mut open) = self.entities_of(set)?;
        let mut list = vec![];
        for (key, name) in people {
            match self.ranked_by(by, &set.over, &key, decimals) {
                Some(x) => list.push((key, name, x)),
                None => open.push(name),
            }
        }
        if !open.is_empty() {
            return Err(format!("no value for {}: the order is open", some_of(open)));
        }
        list.sort_by(|a, b| if order == Order::Highest { b.2.lo.cmp(&a.2.lo) } else { a.2.lo.cmp(&b.2.lo) });
        Ok(Ranking::Read(list, order))
    }
    /// The claim that one has a place, with who is tied.
    #[allow(clippy::too_many_arguments)]
    fn in_place(
        &self,
        key: &str,
        position: u64,
        tied: &[(&str, &str)],
        set: &Set,
        by: &By,
        order: Order,
        decimals: Option<u32>,
    ) -> Claim {
        let ties = tied.iter().map(|x| self.key_value(&set.over, x.0)).collect();
        let who = self.key_value(&set.over, key);
        Claim::Rank { set: set.clone(), by: by.clone(), order, who, position, ties, decimals }
    }
    fn ask(&self, id: &str, question: &Entry) -> Answer {
        let v = self.vocabulary();
        let refused = crate::rules::problems(v, &IndexMap::new(), &supposed(v, question));
        let (Some(claim), true) = (&question.claim, refused.is_empty()) else {
            return Answer::none(Evaluation {
                verdict: Verdict::False,
                result: "refused".into(),
                evidence: vec![],
                reasons: refused,
            });
        };
        let Some(open) = open(question) else {
            let e = self.evaluate(question);
            let answer = match e.verdict {
                Verdict::True => Some(json!(true)),
                Verdict::False => Some(json!(false)),
                Verdict::Unproven => None,
            };
            let said = (e.verdict == Verdict::True).then(|| self.said(id, question));
            return Answer { answer, claim: said, ..Answer::none(e) };
        };
        let found = match open {
            Open::Value => self.how_much(question, claim),
            Open::Who | Open::Position => self.placed(question, claim),
            Open::Which => self.which(question, claim),
        };
        let (filled, answer, unit) = match found {
            Ok(x) => x,
            Err(e) => return Answer::none(e),
        };
        let e = self.evaluate(&filled);
        if e.verdict != Verdict::True {
            return Answer::none(e);
        }
        Answer { answer: Some(answer), unit, claim: Some(self.said(id, &filled)), ..Answer::none(e) }
    }
    fn said(&self, id: &str, e: &Entry) -> String {
        let block = Block {
            id: id.into(),
            body: Body::Entry(e.clone()),
            comments: vec![],
            line: 1,
            written: None,
            entities: IndexMap::new(),
            inside: IndexMap::new(),
        };
        crate::format::format(&Document { blocks: vec![block], trailing: vec![] }, self.vocabulary(), Some(self.rows()))
    }
    fn how_much(&self, question: &Entry, claim: &Claim) -> Result<(Entry, Value, Option<String>), Evaluation> {
        let e = Entry { kind: Kind::Fact, ..question.clone() };
        if let Claim::Value { of, .. } = claim {
            match self.vocabulary().measures[&of.scalar.measure].unit.as_str() {
                "text" => {
                    let names = self.names_of(of).map_err(|why| no_answer(Verdict::Unproven, why))?;
                    let answer = if names.len() == 1 { json!(names[0]) } else { json!(names) };
                    let text = Some(if names.len() == 1 { OneOrMore::One(names[0].clone()) } else { OneOrMore::More(names) });
                    return Ok((
                        Entry { claim: Some(Claim::Value { of: of.clone(), is: None, text }), decimals: None, ..e },
                        answer,
                        None,
                    ));
                }
                "date" => {
                    let day = self.day_of(of).map_err(|why| no_answer(Verdict::Unproven, why))?;
                    return Ok((Entry { kind: Kind::Date, value: Some(json!(day)), decimals: None, ..e }, json!(day), None));
                }
                _ => {}
            }
        }
        let (first, seen) = self.measured_answer(&e, claim);
        if first.verdict != Verdict::True {
            return Err(first);
        }
        let Some((x, stored, unit)) = seen else { return Err(no_answer(Verdict::Unproven, "no value".into())) };
        let Some((r, d)) = one_number(&x, stored.as_ref(), question.decimals) else {
            let mut reasons = vec!["the data give a range, not one number".into()];
            if let Claim::Count { set, conditions, .. } = claim {
                reasons = self.sorted(set, conditions).map_or_else(|why| vec![why], |(_, open)| undecided(open));
            }
            return Err(Evaluation { verdict: Verdict::Unproven, reasons, ..first });
        };
        let raw = r.format_fixed(d);
        let Ok(value) = raw.parse::<f64>() else { return Err(no_answer(Verdict::Unproven, format!("{raw} is not a number"))) };
        let exact = (Rat::parse_decimal(&raw) != Rat::from_f64(value)).then(|| raw.clone());
        let filled = Entry { kind: Kind::Number, value: Some(Num(value).json()), exact, decimals: Some(d), ..e };
        let percent = unit == "%";
        let answer = json!(format!("{raw}{}", if percent { "%" } else { "" }));
        let unit = if percent || unit == "count" { None } else { Some(if unit == "x" { "times".into() } else { unit }) };
        Ok((filled, answer, unit))
    }
    /// Who is in a place, or in what place someone is, with who is tied.
    fn placed(&self, question: &Entry, claim: &Claim) -> Result<(Entry, Value, Option<String>), Evaluation> {
        let Claim::Rank { set, by, order, who, position, decimals, .. } = claim else { unreachable!("only a rank has a place") };
        let list = self.ranking(set, by, *order, *decimals).map_err(|why| no_answer(Verdict::Unproven, why))?;
        let wanted = text(who);
        let i = if who.is_null() {
            usize::try_from(*position).unwrap_or(usize::MAX).saturating_sub(1)
        } else {
            list.line_of(&wanted).unwrap_or(usize::MAX)
        };
        let (Some(me), Some((place, ties))) = (list.get(i), list.place(i)) else {
            let why = if who.is_null() {
                format!("there are {} in the set", list.len())
            } else {
                format!("{wanted} is not in the set")
            };
            return Err(no_answer(Verdict::False, why));
        };
        let filled = self.in_place(me.0, place, &ties, set, by, *order, *decimals);
        if who.is_null() && place != *position {
            let who: Vec<&str> = [me].into_iter().chain(ties.iter().copied()).map(|x| x.1).collect();
            return Err(no_answer(Verdict::False, format!("nobody has this place: a tie at {place}, {}", who.join(", "))));
        }
        let answer = if !who.is_null() {
            json!(place.to_string())
        } else if ties.is_empty() {
            json!(me.1)
        } else {
            json!([me].into_iter().chain(ties.iter().copied()).map(|x| x.1).collect::<Vec<_>>())
        };
        Ok((Entry { claim: Some(filled), ..question.clone() }, answer, None))
    }
    /// The entities that meet the conditions, key and name, and the names of the ones not decided.
    fn sorted(&self, set: &Set, conditions: &[Condition]) -> Result<(Vec<Named>, Vec<String>), String> {
        let (people, mut open) = self.entities_of(set)?;
        let mut yes = vec![];
        for (key, name) in people {
            match self.meets(conditions, &set.over, &key) {
                Some(true) => yes.push((key, name)),
                Some(false) => {}
                None => open.push(name),
            }
        }
        Ok((yes, open))
    }
    fn which(&self, question: &Entry, claim: &Claim) -> Result<(Entry, Value, Option<String>), Evaluation> {
        let Claim::Only { set, conditions, .. } = claim else { unreachable!("only \"only\" asks which") };
        let unproven = |why| no_answer(Verdict::Unproven, why);
        let (yes, open) = self.sorted(set, conditions).map_err(unproven)?;
        if !open.is_empty() {
            return Err(Evaluation { reasons: undecided(open), ..unproven(String::new()) });
        }
        let (set, conditions) = (set.clone(), conditions.clone());
        let who: Vec<Value> = yes.iter().map(|(k, _)| self.key_value(&set.over, k)).collect();
        // nobody: the claim that says it is "no cities have …"
        let filled = if who.is_empty() { Claim::None { set, conditions } } else { Claim::Only { set, conditions, who } };
        Ok((Entry { claim: Some(filled), ..question.clone() }, json!(yes.iter().map(|x| &x.1).collect::<Vec<_>>()), None))
    }
}
