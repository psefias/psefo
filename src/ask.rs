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
use serde::Serialize;
use serde_json::{Value, json};

/// The decimals of a value that does not end, when the question does not say how many.
const PLACES: u32 = 4;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    /// "634446.3", "49.96%", "SP"; a list for the entities of "only ?" or of a tie; true or false when nothing was left open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Value>,
    /// The unit of a number that is not a percentage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Of the claim that answers. Without an answer: false when the question supposes what is not so, unproven when the data do
    /// not decide it.
    pub verdict: Verdict,
    /// The answer as a claim, ready to be kept in a file and checked by anyone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
    pub result: String,
    pub evidence: Vec<String>,
    pub reasons: Vec<String>,
}
impl Answer {
    /// For a person: "634446.3 habitantes", "SP", "yes", or why there is no answer.
    pub fn said(&self) -> String {
        let one = |v: &Value| match v {
            Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
            Value::Array(all) if all.is_empty() => "none".into(),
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

/// The answers of a document's questions, by their ids.
pub fn answers(doc: &Document, v: &Vocabulary, rows: &dyn Rows) -> IndexMap<String, Answer> {
    let (entries, none) = (doc.questions(), IndexMap::new());
    let with = Evaluator::new(v, &none, rows);
    entries.into_iter().map(|(id, e)| (id.to_owned(), with.ask(id, e))).collect()
}
pub fn answer(v: &Vocabulary, rows: &dyn Rows, id: &str, question: &Entry) -> Answer {
    Evaluator::new(v, &IndexMap::new(), rows).ask(id, question)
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

impl Evaluator<'_> {
    pub fn ask(&self, id: &str, question: &Entry) -> Answer {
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
        let unproven = |why| no_answer(Verdict::Unproven, why);
        let (people, open) = self.entities_of(set).map_err(unproven)?;
        let mut open: Vec<String> = open;
        let mut list = vec![];
        for (key, name) in &people {
            match self.ranked_by(by, &set.over, key, *decimals) {
                Some(x) => list.push((key, name, x)),
                None => open.push(name.clone()),
            }
        }
        if !open.is_empty() {
            return Err(unproven(format!("no value for {}: the order is open", some_of(open))));
        }
        list.sort_by(|a, b| if *order == Order::Highest { b.2.lo.cmp(&a.2.lo) } else { a.2.lo.cmp(&b.2.lo) });
        let wanted = text(who);
        let i = if who.is_null() {
            usize::try_from(*position).unwrap_or(usize::MAX).saturating_sub(1)
        } else {
            list.iter().position(|x| **x.0 == wanted).unwrap_or(usize::MAX)
        };
        let Some(me) = list.get(i) else {
            let why = if who.is_null() {
                format!("there are {} in the set", list.len())
            } else {
                format!("{wanted} is not in the set")
            };
            return Err(no_answer(Verdict::False, why));
        };
        let before = |x: &Interval| if *order == Order::Highest { x.greater(&me.2) } else { me.2.greater(x) };
        let place = 1 + list.iter().filter(|x| before(&x.2) == Some(true)).count() as u64;
        let ties: Vec<_> = list.iter().filter(|x| x.0 != me.0 && x.2.equal(&me.2) == Some(true)).collect();
        if who.is_null() && place != *position {
            let who: Vec<&str> = [me].into_iter().chain(ties.iter().copied()).map(|x| x.1.as_str()).collect();
            return Err(no_answer(Verdict::False, format!("nobody has this place: a tie at {place}, {}", who.join(", "))));
        }
        let key = |k: &str| self.key_value(&set.over, k);
        let filled = Claim::Rank {
            set: set.clone(),
            by: by.clone(),
            order: *order,
            who: if who.is_null() { key(me.0) } else { who.clone() },
            position: place,
            ties: ties.iter().map(|x| key(x.0)).collect(),
            decimals: *decimals,
        };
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
