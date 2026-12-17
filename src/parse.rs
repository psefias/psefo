//! Text → tree. Recursive descent, one token ahead (two in a filter). A problem ends its block and the next one is still
//! read, so a text shows all its problems at once. The vocabulary is read before the claims, wherever it is in the text.
use crate::lexer::{Kind as T, Problem, Token, tokens};
use crate::model::*;
use crate::rows::{Rows, keys_of, text};
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashSet;

pub struct Parsed {
    pub document: Document,
    pub problems: Vec<Problem>,
}
type Read<X> = Result<X, Problem>;

struct Printed {
    value: f64,
    decimals: Option<u32>,
    percent: bool,
}
struct Stated {
    printed: Option<Printed>,
    bounds: Option<Bounds>,
    percent: bool,
    at: Token,
}

/// The nearest known name, when it is near enough to be a slip.
fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let a: Vec<char> = name.chars().collect();
    let (mut best, mut least) = (None, (a.len() / 3).max(1) + 1);
    for k in known {
        let b: Vec<char> = k.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut next = vec![i];
            for j in 1..=b.len() {
                next.push((next[j - 1] + 1).min(row[j] + 1).min(row[j - 1] + usize::from(a[i - 1] != b[j - 1])))
            }
            row = next;
        }
        if row[b.len()] < least {
            least = row[b.len()];
            best = Some(k)
        }
    }
    best
}
fn hint(near: Option<&str>) -> String {
    near.map(|n| format!(": did you mean \"{n}\"?")).unwrap_or_default()
}

struct Parser<'a> {
    list: Vec<Token>,
    at: usize,
    vocabulary: &'a Vocabulary,
    rows: Option<&'a dyn Rows>,
    unread: bool,
    entities: IndexMap<String, Filter>,
}

impl<'a> Parser<'a> {
    // ---- tokens
    fn ahead(&self, n: usize) -> &Token {
        &self.list[(self.at + n).min(self.list.len() - 1)]
    }
    fn token(&self) -> &Token {
        self.ahead(0)
    }
    fn next(&mut self) -> Token {
        let t = self.token().clone();
        if self.at < self.list.len() - 1 {
            self.at += 1
        }
        t
    }
    fn is_word(&self, n: usize, w: &str) -> bool {
        let t = self.ahead(n);
        t.kind == T::Name && t.text == w
    }
    fn is_mark(&self, n: usize, m: &str) -> bool {
        let t = self.ahead(n);
        t.kind == T::Mark && t.text == m
    }
    fn word(&mut self, w: &str) -> bool {
        let yes = self.is_word(0, w);
        if yes {
            self.next();
        }
        yes
    }
    fn mark(&mut self, m: &str) -> bool {
        let yes = self.is_mark(0, m);
        if yes {
            self.next();
        }
        yes
    }
    fn describe(t: &Token) -> String {
        match t.kind {
            T::End => "the end of the block".into(),
            T::String => serde_json::to_string(&t.text).unwrap_or_default(),
            _ => format!("\"{}\"", t.text),
        }
    }
    fn seen(&self) -> String {
        Self::describe(self.token())
    }
    fn fail_at<X>(code: &'static str, message: impl Into<String>, t: &Token) -> Read<X> {
        Err(Problem { code, line: t.line, column: t.column, message: message.into() })
    }
    fn fail<X>(&self, code: &'static str, message: impl Into<String>) -> Read<X> {
        Self::fail_at(code, message, self.token())
    }
    fn need(&mut self, w: &str) -> Read<()> {
        self.need_or(w, "E002", "")
    }
    fn need_or(&mut self, w: &str, code: &'static str, hint: &str) -> Read<()> {
        if self.word(w) {
            return Ok(());
        }
        self.fail(code, format!("expected \"{w}\", found {}{}{hint}", self.seen(), if hint.is_empty() { "" } else { ". " }))
    }
    fn need_mark(&mut self, m: &str) -> Read<()> {
        if self.mark(m) { Ok(()) } else { self.fail("E002", format!("expected \"{m}\", found {}", self.seen())) }
    }
    fn name(&mut self, what: &str) -> Read<String> {
        if matches!(self.token().kind, T::Name | T::Quoted) {
            Ok(self.next().text)
        } else {
            self.fail("E002", format!("expected {what}, found {}", self.seen()))
        }
    }
    fn string(&mut self, what: &str) -> Read<String> {
        if self.token().kind == T::String {
            Ok(self.next().text)
        } else {
            self.fail("E002", format!("expected {what} between quotes, found {}", self.seen()))
        }
    }
    fn number(&mut self, what: &str) -> Read<f64> {
        if self.token().kind != T::Number {
            return self.fail("E002", format!("expected {what}, found {}", self.seen()));
        }
        match self.token().text.replace('_', "").parse() {
            Ok(n) => {
                self.next();
                Ok(n)
            }
            Err(_) => self.fail("E002", format!("{} is not a number", self.seen())),
        }
    }
    fn integer(&mut self, what: &str) -> Read<u64> {
        let (t, n) = (self.token().clone(), self.number(what)?);
        if n.fract() != 0.0 || n < 0.0 {
            return Self::fail_at("E002", format!("expected {what}, a whole number"), &t);
        }
        Ok(n as u64)
    }
    fn places(&mut self) -> Read<u32> {
        Ok(self.integer("the decimals")?.min(15) as u32)
    }
    fn known<V>(&mut self, kind: &str, of: &IndexMap<String, V>) -> Read<String> {
        let (t, name) = (self.token().clone(), self.name(&format!("the name of one of the {kind}"))?);
        if of.contains_key(&name) {
            return Ok(name);
        }
        Self::fail_at(
            "E203",
            format!("\"{name}\" is not one of the {kind}{}", hint(nearest(&name, of.keys().map(String::as_str)))),
            &t,
        )
    }
    fn a_universe(&mut self) -> Read<String> {
        let v = self.vocabulary;
        self.known("universes", &v.universes)
    }
    fn a_measure(&mut self) -> Read<String> {
        let v = self.vocabulary;
        self.known("measures", &v.measures)
    }
    fn list<X>(&mut self, mut item: impl FnMut(&mut Self) -> Read<X>) -> Read<Vec<X>> {
        let mut out = vec![item(self)?];
        while self.mark(",") {
            out.push(item(self)?)
        }
        Ok(out)
    }

    // ---- values
    fn is_cell(&self, n: usize) -> bool {
        matches!(self.ahead(n).kind, T::String | T::Number) || self.is_word(n, "true") || self.is_word(n, "false")
    }
    fn cell(&mut self) -> Read<Value> {
        if self.word("true") {
            return Ok(true.into());
        }
        if self.word("false") {
            return Ok(false.into());
        }
        if self.token().kind == T::Number {
            return Ok(Num(self.number("a value")?).json());
        }
        Ok(self.string("a value")?.into())
    }
    fn filter(&mut self) -> Read<Filter> {
        let mut out = Filter::new();
        loop {
            let (at, column) = (self.token().clone(), self.name("a column")?);
            if out.contains_key(&column) {
                return Self::fail_at("E204", format!("\"{column}\" is given twice"), &at);
            }
            let v = if self.word("one_of") {
                let mut cells = vec![self.cell()?];
                while self.is_mark(0, ",") && self.is_cell(1) {
                    self.next();
                    cells.push(self.cell()?)
                }
                Value::Array(cells)
            } else {
                self.cell()?
            };
            out.insert(column, v);
            if !self.mark(",") {
                return Ok(out);
            }
        }
    }
    fn filter_after(&mut self, w: &str) -> Read<Option<Filter>> {
        if self.word(w) { self.filter().map(Some) } else { Ok(None) }
    }
    fn scalar(&mut self) -> Read<Scalar> {
        Ok(Scalar { measure: self.a_measure()?, only: self.filter_after("for")? })
    }
    /// An entity: its key, or its name when its universe has a label.
    fn entity(&mut self, universe: &str, within: Option<&Filter>) -> Read<Value> {
        if self.word("key") {
            return self.cell();
        }
        let (at, u) = (self.token().clone(), &self.vocabulary.universes[universe]);
        if u.label.is_none() || at.kind != T::String {
            return self.cell();
        }
        let name = self.string("a name")?;
        if self.unread {
            return Ok(serde_json::json!({ "name": name, "in": universe }));
        }
        let Some(rows) = self.rows else {
            return Self::fail_at(
                "E211",
                format!("the rows of \"{universe}\" are needed to read the name \"{name}\": write its key"),
                &at,
            );
        };
        let mut keys = keys_of(rows, u, &name, within);
        match keys.len() {
            1 => {
                let key = keys.remove(0);
                self.entities.entry(universe.to_owned()).or_default().insert(name, key.clone());
                Ok(key)
            }
            0 => Self::fail_at("E211", format!("no \"{name}\" in {universe}"), &at),
            n => Self::fail_at(
                "E211",
                format!(
                    "\"{name}\" is the name of {n} {universe}: write key {}",
                    keys.iter().map(text).collect::<Vec<_>>().join(" or ")
                ),
                &at,
            ),
        }
    }
    /// "median", "simple mean", "mean weighted_by w of", "percentile 90": before a measure, not the name of one.
    fn summary(&mut self) -> Read<Option<Summary>> {
        if self.is_word(1, "of") || self.is_word(1, "for") {
            return Ok(None);
        }
        if self.word("total") {
            return Ok(None);
        }
        if self.word("median") {
            return Ok(Some(Summary::Median));
        }
        if self.word("simple") {
            self.need("mean")?;
            return Ok(Some(Summary::Mean));
        }
        if self.word("percentile") {
            let at = self.token().clone();
            let p = self.number("the percentile")?;
            if !(0.0..=100.0).contains(&p) {
                return Self::fail_at("E401", "a percentile goes from 0 to 100", &at);
            }
            return Ok(Some(Summary::Percentile(Num(p))));
        }
        if !self.is_word(0, "mean") {
            return Ok(None);
        }
        if !self.is_word(1, "weighted_by") {
            return self
                .fail("E105", "write \"simple mean\", where every place weighs the same, or \"mean weighted_by <measure> of\"");
        }
        self.next();
        self.next();
        let by = self.scalar()?;
        self.need("of")?;
        Ok(Some(Summary::WeightedMean(by)))
    }
    fn quantity(&mut self) -> Read<Quantity> {
        let summary = self.summary()?;
        let scalar = self.scalar()?;
        self.need_or("of", "E101", "A value has a place: \"of all <universe>\", or \"of\" and the place")?;
        if self.word("all") {
            return Ok(Quantity {
                summary,
                scalar,
                at: None,
                over: Some(self.a_universe()?),
                scope: self.filter_after("in")?,
                top: None,
            });
        }
        if self.is_word(0, "top") && self.ahead(1).kind == T::Number {
            self.next();
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", "the top 0 is nobody", &at);
            }
            let (over, scope) = (self.a_universe()?, self.filter_after("in")?);
            self.need_or("by", "E101", "Say what puts them first: \"of top 10 municipalities by population\"")?;
            return Ok(Quantity { summary, scalar, at: None, over: Some(over), scope, top: Some(Top { n, by: self.scalar()? }) });
        }
        if summary.is_some() {
            return self.fail("E101", "a mean, a median or a percentile is of many: \"of all <universe>\"");
        }
        if self.token().kind != T::String && !self.is_word(0, "key") {
            return Ok(Quantity { summary, scalar, at: Some(self.filter()?), over: None, scope: None, top: None });
        }
        // the universe comes after the name, so it is read first
        let back = self.at;
        self.next();
        if self.is_cell(0) {
            self.next();
        }
        self.need_or("in", "E101", "Say where the name is: \"São Luís\" in municipalities")?;
        let universe = self.a_universe()?;
        let rest = if self.mark(",") { self.filter()? } else { Filter::new() };
        let after = std::mem::replace(&mut self.at, back);
        // of two places with one name, the rest of the place may say which: "Santana" in municipalities, uf "AP"
        let u = &self.vocabulary.universes[&universe];
        let within: Filter = rest
            .iter()
            .filter(|(c, _)| self.rows.is_some_and(|r| r.rows(&u.data).first().is_some_and(|x| x.contains_key(*c))))
            .map(|(c, v)| (c.clone(), v.clone()))
            .collect();
        let key = self.entity(&universe, Some(&within))?;
        self.at = after;
        let mut at = Filter::from_iter([(u.key.clone(), key)]);
        at.extend(rest);
        Ok(Quantity { summary, scalar, at: Some(at), over: None, scope: None, top: None })
    }
    fn operand(&mut self) -> Read<(Operand, bool)> {
        if self.mark("(") {
            let q = self.quantity()?;
            self.need_mark(")")?;
            return Ok((Operand::Quantity(Box::new(q)), false));
        }
        if self.word("value_of") {
            return Ok((Operand::ValueOf { number: self.name("the id of a claim")? }, false));
        }
        let n = Num(self.number("a limit")?);
        if self.mark("/") {
            return Ok((Operand::Ratio { ratio: (n, Num(self.number("a number")?)) }, false));
        }
        Ok((Operand::Number(n), self.mark("%")))
    }
    fn sign(&self, n: usize) -> Option<Sign> {
        let t = self.ahead(n);
        (t.kind == T::Mark).then(|| Sign::from_mark(&t.text)).flatten()
    }
    fn bounds(&mut self) -> Read<(Bounds, bool)> {
        let (mut bounds, mut percent) = (Bounds::default(), false);
        if self.sign(0).is_none() {
            let low = self.operand()?;
            self.need_or("to", "E103", "A limit is \"> 5\", \"<= 5\", \"= 5\" or \"4 to 6\"")?;
            let high = self.operand()?;
            return Ok((Bounds { gte: Some(low.0), lte: Some(high.0), ..bounds }, low.1 || high.1));
        }
        while let Some(sign) = self.sign(0) {
            let t = self.next();
            if bounds.slot(sign).is_some() {
                return Self::fail_at("E204", format!("the limit \"{}\" is given twice", t.text), &t);
            }
            let (o, p) = self.operand()?;
            *bounds.slot(sign) = Some(o);
            percent |= p;
            if self.is_word(0, "and") && self.sign(1).is_some() {
                self.next();
            } else {
                break;
            }
        }
        Ok((bounds, percent))
    }
    fn printed(&mut self) -> Read<Printed> {
        let raw = self.token().text.clone();
        let (value, percent) = (self.number("the printed number")?, self.mark("%"));
        let decimals = if self.word("exact") {
            None
        } else if self.word("decimals") {
            Some(self.places()?)
        } else {
            Some(raw.split_once('.').map_or(0, |(_, d)| d.chars().take_while(char::is_ascii_digit).count() as u32))
        };
        Ok(Printed { value, decimals, percent })
    }
    fn is_range(&self) -> bool {
        let mut n = 1;
        if self.is_mark(n, "/") {
            n += 2
        }
        if self.is_mark(n, "%") {
            n += 1
        }
        self.is_word(n, "to")
    }
    /// After "is": a printed number, limits, or both.
    fn stated(&mut self) -> Read<Stated> {
        let at = self.token().clone();
        if self.sign(0).is_some() || (at.kind == T::Number && self.is_range()) {
            let (b, percent) = self.bounds()?;
            return Ok(Stated { printed: None, bounds: Some(b), percent, at });
        }
        if at.kind != T::Number {
            return self.fail("E103", format!("expected a number or a limit, found {}", self.seen()));
        }
        let printed = self.printed()?;
        let percent = printed.percent;
        if !self.word("and") {
            return Ok(Stated { printed: Some(printed), bounds: None, percent, at });
        }
        let (b, p) = self.bounds()?;
        Ok(Stated { printed: Some(printed), bounds: Some(b), percent: percent || p, at })
    }
    fn unit_is(s: &Stated, unit: &str, what: &str) -> Read<()> {
        if s.percent && unit != "%" {
            Self::fail_at("E201", format!("\"%\" in {what}, whose unit is \"{unit}\""), &s.at)
        } else {
            Ok(())
        }
    }
    fn unit(&self, measure: &str) -> &'a str {
        self.vocabulary.measures.get(measure).map_or("", |m| &m.unit)
    }
    fn decimals(&mut self) -> Read<Option<u32>> {
        if self.word("decimals") { self.places().map(Some) } else { Ok(None) }
    }

    // ---- conditions
    fn condition(&mut self) -> Read<Condition> {
        if self.word("not") {
            let c = self.condition()?;
            if matches!(c, Condition::Not { .. }) {
                return self.fail("E002", "\"not\" is written once");
            }
            return Ok(Condition::Not { not: Box::new(c) });
        }
        if self.word("meets") {
            let v = self.vocabulary;
            return Ok(Condition::Term { term: self.known("terms", &v.terms)? });
        }
        if self.word("some") {
            self.need("row")?;
            self.need_mark("(")?;
            let row = self.conditions(Self::measured)?;
            self.need_mark(")")?;
            return Ok(Condition::Row { row });
        }
        if self.word("change") {
            self.need("from")?;
            let from = self.scalar()?;
            self.need("to")?;
            let to = self.scalar()?;
            return Ok(Condition::Change { from, to, bounds: self.bounds()?.0, decimals: self.decimals()? });
        }
        Ok(Condition::Measured(self.measured()?))
    }
    fn measured(&mut self) -> Read<Measured> {
        let (at, scalar) = (self.token().clone(), self.scalar()?);
        let (bounds, percent) = if self.sign(0).is_some() { self.bounds()? } else { Default::default() };
        let unit = self.unit(&scalar.measure);
        if percent && unit != "%" {
            return Self::fail_at("E201", format!("\"%\" in {}, whose unit is \"{unit}\"", scalar.measure), &at);
        }
        // "is" and a limit belongs to the count around the condition: "have seats >= 4 is = 5"
        let named = self.is_word(0, "is") && (self.ahead(1).kind == T::String || self.is_word(1, "one_of"));
        let is = if named {
            self.next();
            Some(if self.word("one_of") {
                OneOrMore::More(self.list(|p| p.string("a name"))?)
            } else {
                OneOrMore::One(self.string("a name")?)
            })
        } else {
            None
        };
        let among = if self.word("among") { Some(self.string("a name")?) } else { None };
        let mut c = Measured { scalar, bounds, is, among, tied: self.word("tied"), decimals: None };
        if c.bounds.is_empty() && !c.named() {
            return self.fail(
                "E103",
                format!("what is said of \"{}\"? Write a limit (\"< 50\"), is \"…\" or among \"…\"", c.scalar.measure),
            );
        }
        c.decimals = self.decimals()?;
        Ok(c)
    }
    fn conditions<X>(&mut self, one: impl Fn(&mut Self) -> Read<X>) -> Read<Vec<X>> {
        let mut out = vec![one(self)?];
        while self.word("and") {
            out.push(one(self)?)
        }
        Ok(out)
    }
    fn have(&mut self) -> Read<Vec<Condition>> {
        self.need_or("have", "E103", "Say what they have: \"have <measure> < 50%\"")?;
        self.conditions(Self::condition)
    }

    // ---- claims
    /// "of 399 municipalities in uf "PR"": the total is checked against the vocabulary.
    fn set(&mut self) -> Read<Set> {
        let at = self.token().clone();
        let total = if at.kind == T::Number { Some(self.integer("how many there are")?) } else { None };
        self.set_of(total, &at)
    }
    fn set_of(&mut self, total: Option<u64>, at: &Token) -> Read<Set> {
        let set = Set { over: self.a_universe()?, scope: self.filter_after("in")? };
        if let Some(total) = total {
            match self.vocabulary.universes[&set.over].expected(set.scope.as_ref()) {
                None => {
                    return Self::fail_at(
                        "E212",
                        format!("the number of {} there is not declared: add it to \"sizes\", or leave out the total", set.over),
                        at,
                    );
                }
                Some(size) if size != total => {
                    return Self::fail_at("E212", format!("there are {size} {} there, not {total}", set.over), at);
                }
                _ => {}
            }
        }
        Ok(set)
    }
    fn of_set(&mut self) -> Read<Set> {
        if !self.word("of") {
            return self.fail(
                "E101",
                format!("a superlative needs its set: \"of 399 municipalities in uf \"PR\"\"; found {}", self.seen()),
            );
        }
        self.set()
    }
    fn count(&mut self) -> Read<Entry> {
        let percent_word = self.is_word(0, "percent");
        let (printed, percent, set) = if percent_word || self.is_word(0, "number") {
            self.next();
            self.need("of")?;
            (None, percent_word, self.set()?)
        } else {
            let printed = self.printed()?;
            let of = self.word("of");
            let at = self.token().clone();
            if !matches!(at.kind, T::Number | T::Name | T::Quoted) || self.is_word(0, "have") {
                return self.fail("E101", "a count needs its set: \"104 of 399 municipalities in uf \"PR\"\"");
            }
            let percent = printed.percent;
            (Some(printed), percent, if of { self.set()? } else { self.set_of(None, &at)? })
        };
        let conditions = if self.is_word(0, "have") { self.have()? } else { vec![] };
        let is = if self.word("is") { Some(self.bounds()?) } else { None };
        if is.as_ref().is_some_and(|b| b.1) && !percent {
            return self.fail("E201", "\"%\" in a count: write \"percent of\"");
        }
        let number = self.word("as");
        if number {
            self.need("number")?
        }
        if printed.is_none() && is.is_none() {
            return self.fail("E103", "how many? Write the number, or \"is\" and a limit");
        }
        let unit = if percent { Some(CountAs::Percent) } else { number.then_some(CountAs::Number) };
        Ok(Self::entry(Claim::Count { set, conditions, unit, is: is.map(|b| b.0) }, printed))
    }
    fn entry(claim: Claim, printed: Option<Printed>) -> Entry {
        match printed {
            Some(p) => Entry { value: Some(Num(p.value).json()), decimals: p.decimals, claim: Some(claim), ..Entry::default() },
            None => Entry { kind: Kind::Fact, claim: Some(claim), ..Entry::default() },
        }
    }
    fn rank(&mut self) -> Read<Entry> {
        let back = self.at;
        if self.next().text == "key" && self.list[back].kind == T::Name {
            self.next();
        }
        self.need("is")?;
        if self.token().kind != T::Ordinal {
            return self.fail("E002", format!("expected a position (\"1st\", \"9th\"), found {}", self.seen()));
        }
        let position = self.next().text.trim_end_matches(char::is_alphabetic).parse().unwrap_or(0);
        let order = if self.word("lowest") {
            Order::Lowest
        } else if self.word("highest") {
            Order::Highest
        } else {
            return self.fail("E002", format!("expected \"lowest\" or \"highest\", found {}", self.seen()));
        };
        let set = self.of_set()?;
        let after = std::mem::replace(&mut self.at, back);
        let who = self.entity(&set.over, set.scope.as_ref())?;
        self.at = after;
        self.need_or("by", "E103", "By which measure?")?;
        let by = if self.word("change") {
            self.need("from")?;
            let from = self.scalar()?;
            self.need("to")?;
            By::Change { from, to: self.scalar()? }
        } else {
            By::Value(self.scalar()?)
        };
        let decimals = self.decimals()?;
        let ties = if self.word("without_ties") {
            vec![]
        } else if self.word("tied_with") {
            self.list(|p| p.entity(&set.over, set.scope.as_ref()))?
        } else {
            return self
                .fail("E102", format!("a position says \"without_ties\" or \"tied_with\" and who; found {}", self.seen()));
        };
        if position == 0 {
            return Self::fail_at("E003", "a position starts at 1st", &self.list[back]);
        }
        Ok(Self::entry(Claim::Rank { set, by, order, who, position, ties, decimals }, None))
    }
    fn only(&mut self) -> Read<Entry> {
        let back = self.at;
        loop {
            self.word("key");
            self.cell()?;
            if !self.mark(",") {
                break;
            }
        }
        let set = self.of_set()?;
        let after = std::mem::replace(&mut self.at, back);
        let who = self.list(|p| p.entity(&set.over, set.scope.as_ref()))?;
        self.at = after;
        Ok(Self::entry(Claim::Only { set, conditions: self.have()?, who }, None))
    }
    fn change(&mut self) -> Read<Entry> {
        let unit = if !self.word("in") {
            None
        } else if self.word("points") {
            Some(ChangeAs::Points)
        } else if self.word("percent") {
            Some(ChangeAs::Percent)
        } else if self.word("times") {
            Some(ChangeAs::Times)
        } else {
            None
        };
        let Some(unit) = unit else {
            return self.fail(
                "E104",
                format!("a change says its unit: \"change in points\", \"in percent\" or \"in times\"; found {}", self.seen()),
            );
        };
        self.need("from")?;
        let from = self.quantity()?;
        self.need("to")?;
        let to = self.quantity()?;
        if !self.word("is") {
            return self.fail("E103", "how much is the change? Write \"is\" and a number or a limit");
        }
        let s = self.stated()?;
        Self::unit_is(
            &s,
            match unit {
                ChangeAs::Percent => "%",
                ChangeAs::Points => "points",
                ChangeAs::Times => "times",
            },
            "a change",
        )?;
        Ok(Self::entry(Claim::Change { from, to, unit, is: s.bounds }, s.printed))
    }
    fn about(&mut self) -> Read<Entry> {
        let left = self.quantity()?;
        if !self.word("is") {
            return self.fail(
                "E103",
                format!("nothing is said of \"{}\": write \"is\" and a number, a limit or a name", left.scalar.measure),
            );
        }
        for (w, is) in [("higher_than", Relation::Greater), ("lower_than", Relation::Less), ("equal_to", Relation::Equal)] {
            if self.word(w) {
                return Ok(Self::entry(Claim::Compare { left, right: self.quantity()?, is, decimals: self.decimals()? }, None));
            }
        }
        if self.word("tied") {
            let names = self.list(|p| p.string("a name"))?;
            return Ok(Self::entry(Claim::Value { of: left, is: None, text: Some(OneOrMore::More(names)) }, None));
        }
        if self.token().kind == T::String {
            return Ok(Self::entry(Claim::Value { of: left, is: None, text: Some(OneOrMore::One(self.next().text)) }, None));
        }
        if self.token().kind == T::Date {
            let e = Self::entry(Claim::Value { of: left, is: None, text: None }, None);
            return Ok(Entry { kind: Kind::Date, value: Some(self.day()?.into()), ..e });
        }
        let s = self.stated()?;
        if self.word("times") {
            Self::unit_is(&s, "times", "a ratio")?;
            return Ok(Self::entry(Claim::Times { left, right: self.quantity()?, is: s.bounds }, s.printed));
        }
        if self.word("more_than") {
            let right = self.quantity()?;
            if self.unit(&left.scalar.measure) == "%" || s.percent {
                return Self::fail_at(
                    "E201",
                    "more_than is for amounts, not for shares; between two years a share has \"change in points\"",
                    &s.at,
                );
            }
            let low = s.bounds.iter().flat_map(Bounds::given).find_map(|(_, o)| match o {
                Operand::Number(n) if n.0 <= 0.0 => Some(n.0),
                _ => None,
            });
            if let Some(n) = s.printed.as_ref().map(|p| p.value).filter(|n| *n <= 0.0).or(low) {
                return Self::fail_at(
                    "E003",
                    format!(
                        "{} more_than: {}",
                        Num(n),
                        if n < 0.0 {
                            "write the larger side first, with a number above 0"
                        } else {
                            "for two equal sides write \"equal_to\", and \"higher_than\" for any difference"
                        }
                    ),
                    &s.at,
                );
            }
            return Ok(Self::entry(Claim::Difference { left, right, is: s.bounds }, s.printed));
        }
        if self.word("share_of") {
            return Ok(Self::entry(Claim::Share { part: left, whole: self.quantity()?, is: s.bounds }, s.printed));
        }
        Self::unit_is(&s, self.unit(&left.scalar.measure), &left.scalar.measure)?;
        Ok(Self::entry(Claim::Value { of: left, is: s.bounds, text: None }, s.printed))
    }
    fn statement(&mut self) -> Read<Entry> {
        let kind = self.token().kind;
        if kind == T::Number || self.is_word(0, "number") || self.is_word(0, "percent") {
            return self.count();
        }
        for w in ["all", "some", "no", "most"] {
            if !self.word(w) {
                continue;
            }
            let (set, conditions) = (self.set()?, self.have()?);
            return Ok(Self::entry(
                match w {
                    "all" => Claim::Every { set, conditions },
                    "some" => Claim::Some { set, conditions },
                    "no" => Claim::None { set, conditions },
                    _ => Claim::Most { set, conditions },
                },
                None,
            ));
        }
        if self.word("only") {
            return self.only();
        }
        if self.word("change") {
            return self.change();
        }
        if kind == T::String || self.is_word(0, "key") {
            return self.rank();
        }
        if kind == T::End {
            return self.fail("E103", "the claim states nothing");
        }
        self.about()
    }
    fn claim(&mut self) -> Read<Entry> {
        let mut e = self.statement()?;
        if self.word("printed") {
            let p = self.printed()?;
            e = Entry { kind: Kind::Number, value: Some(Num(p.value).json()), decimals: p.decimals, ..e }
        }
        if self.word("prints") {
            e.kind = Kind::Label;
            e.value = Some(self.string("the printed name")?.into())
        }
        e.origin = self.origin()?;
        e.by = self.string_after("written_by", "who wrote it")?;
        e.notes = self.notes()?;
        Ok(e)
    }
    fn credit(&mut self) -> Read<(Option<String>, Option<String>)> {
        Ok((self.string_after("source", "the source")?, self.string_after("written_by", "who wrote it")?))
    }
    fn string_after(&mut self, w: &str, what: &str) -> Read<Option<String>> {
        if self.word(w) { self.string(what).map(Some) } else { Ok(None) }
    }

    fn origin(&mut self) -> Read<Origin> {
        let source = self.string_after("source", "the source")?;
        let link = if source.is_some() { self.string_after("link", "the address")? } else { None };
        let accessed = if link.is_some() && self.word("accessed") { Some(self.day()?) } else { None };
        Ok(Origin { source, link, accessed })
    }
    fn notes(&mut self) -> Read<Vec<String>> {
        let mut out = vec![];
        while let Some(n) = self.string_after("note", "the note")? {
            out.push(n)
        }
        Ok(out)
    }
    fn day(&mut self) -> Read<String> {
        if self.token().kind == T::Date && self.token().text.len() == 10 {
            let at = self.next();
            crate::day::problem(&at.text).map_or(Ok(at.text.clone()), |why| Self::fail_at("E003", why, &at))
        } else {
            self.fail("E002", format!("expected a whole date (2026-11-18), found {}", self.seen()))
        }
    }
    fn moment(&mut self) -> Read<String> {
        if self.token().kind == T::Moment {
            let at = self.next();
            crate::day::problem(&at.text[..10]).map_or(Ok(at.text.clone()), |why| Self::fail_at("E003", why, &at))
        } else {
            self.fail("E002", format!("expected a moment in UTC (2026-12-16T13:58:19Z), found {}", self.seen()))
        }
    }
    /// A sha256, between quotes.
    fn print(&mut self, what: &str) -> Read<String> {
        let (at, p) = (self.token().clone(), self.string(what)?);
        if p.len() == 64 && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(p)
        } else {
            Self::fail_at("E003", format!("{what} is a sha256: 64 characters, 0 to 9 and a to f"), &at)
        }
    }

    // ---- what the data are and what was recorded
    fn database(&mut self) -> Read<Database> {
        self.need("frozen_on")?;
        let mut l = Database { frozen_on: self.day()?, tables: Names::new(), sql: None };
        while self.word("table") {
            let t = self.name("a table")?;
            self.need("snapshot")?;
            l.tables.insert(t, self.string("the snapshot")?);
        }
        l.sql = self.string_after("sql", "the preparation")?;
        Ok(l)
    }
    fn dataset(&mut self) -> Read<Dataset> {
        let origin = self.origin()?;
        if origin.source.is_none() {
            return self.fail("E103", "a dataset says its source: source \"TSE, …\"");
        }
        let database = self.string_after("database", "the version of the database")?;
        self.need("rows")?;
        let rows = self.integer("how many rows")?;
        self.need("sha256")?;
        let sha256 = self.print("the print of the rows")?;
        let (notes, sql) = (self.notes()?, self.string_after("sql", "the query")?);
        if database.is_some() && sql.is_none() {
            return self.fail("E103", "a dataset of the database shows its query: \"sql\" and the text below it");
        }
        Ok(Dataset { origin, database, rows, sha256, notes, sql })
    }
    fn record(&mut self) -> Read<Record> {
        use crate::eval::Verdict;
        let verdict = if self.word("true") {
            Verdict::True
        } else if self.word("false") {
            Verdict::False
        } else {
            self.need_or("unproven", "E002", "A record says true, false or unproven")?;
            Verdict::Unproven
        };
        self.need("at")?;
        let at = self.moment()?;
        self.need("engine")?;
        let engine = self.string("the engine")?;
        let mut r = Record {
            verdict,
            at,
            engine,
            result: self.string_after("result", "the result")?,
            note: self.string_after("note", "what the checker says")?,
            database: self.string_after("database", "the version of the database")?,
            prints: Names::new(),
            entities: IndexMap::new(),
            signatures: IndexMap::new(),
        };
        while self.word("print") {
            let of = self.name("written, claim, measures or data")?;
            r.prints.insert(of, self.print("a print")?);
        }
        while self.word("entity") {
            let name = self.string("a name")?;
            self.need("in")?;
            let universe = self.name("a universe")?;
            self.need("key")?;
            let key = self.cell()?;
            r.entities.entry(universe).or_default().insert(name, key);
        }
        while self.word("signed") {
            let lang = self.name("a language")?;
            self.need("by")?;
            let by = self.string("who signed")?;
            self.need("at")?;
            let at = self.moment()?;
            self.need("pair")?;
            r.signatures.insert(lang, Signature { by, at, pair: self.print("the pair")? });
        }
        Ok(r)
    }

    // ---- vocabulary
    fn labels(&mut self) -> Read<Names> {
        let mut out = Names::new();
        while self.word("name") {
            let lang = self.name("a language")?;
            out.insert(lang, self.string("the name")?);
        }
        Ok(out)
    }
    fn date(&mut self) -> Read<String> {
        if self.token().kind == T::Date {
            // a month is a day of it: 2026-13 is no month
            let at = self.next();
            let (day, month) = (at.text.clone(), at.text.len() == 7);
            return match crate::day::problem(&if month { format!("{day}-01") } else { day.clone() }) {
                Some(_) if month => Self::fail_at("E003", format!("there is no month {day} in the calendar"), &at),
                Some(why) => Self::fail_at("E003", why, &at),
                None => Ok(day),
            };
        }
        if self.token().kind == T::Number {
            Ok(self.next().text)
        } else {
            self.fail("E002", format!("expected a date, found {}", self.seen()))
        }
    }
    fn period(&mut self) -> Read<Period> {
        self.need("covers")?;
        let mut covers = self.date()?;
        if self.word("to") {
            covers = format!("{covers}/{}", self.date()?)
        }
        Ok(Period { covers, data_as_of: if self.word("data_as_of") { Some(self.date()?) } else { None }, name: self.labels()? })
    }
    fn universe(&mut self) -> Read<Universe> {
        self.need("from")?;
        let (data, only) = (self.string("the data")?, self.filter_after("only")?);
        self.need("key")?;
        let key = self.name("a column")?;
        let label = if self.word("label") { Some(self.name("a column")?) } else { None };
        self.need("size")?;
        let mut u = Universe {
            data,
            only,
            key,
            label,
            size: self.integer("the size")?,
            sizes: IndexMap::new(),
            key_in: IndexMap::new(),
            lacks: vec![],
            name: Names::new(),
        };
        while self.word("sizes") {
            let column = self.name("a column")?;
            let sizes = self.list(|p| Ok((p.string("a value")?, p.integer("its size")?)))?;
            u.sizes.insert(column, sizes.into_iter().collect());
        }
        while self.word("key_in") {
            let data = self.string("the data")?;
            u.key_in.insert(data, self.name("a column")?);
        }
        while self.word("lacks") {
            let (key, name, scope) = (self.cell()?, self.string("the name")?, self.filter_after("in")?);
            self.need("because")?;
            u.lacks.push(Lack { key, name, scope, because: self.string("the reason")? })
        }
        u.name = self.labels()?;
        Ok(u)
    }
    fn columns(&mut self) -> Read<Columns> {
        if !self.mark("(") {
            return Ok(Columns::One(self.name("a column")?));
        }
        let mut out = vec![self.name("a column")?];
        while self.mark("+") {
            out.push(self.name("a column")?)
        }
        self.need_mark(")")?;
        Ok(Columns::Sum(out))
    }
    fn measure(&mut self) -> Read<Measure> {
        self.need("from")?;
        let mut m = Measure {
            data: self.string("the data")?,
            only: self.filter_after("only")?,
            column: None,
            ratio: None,
            sum: None,
            rows: false,
            leader: None,
            unit: String::new(),
            base: None,
            period: When::Named(String::new()),
            rounded: None,
            absent: None,
            partial: None,
            name: Names::new(),
        };
        if self.word("value") {
            m.column = Some(self.name("a column")?)
        } else if self.word("ratio") {
            let part = self.columns()?;
            self.need_mark("/")?;
            m.ratio = Some((part, self.columns()?))
        } else if self.word("sum") {
            m.sum = Some(self.name("a column")?)
        } else if self.word("count_rows") {
            m.rows = true
        } else if self.word("leader_of") {
            let of = self.name("a column")?;
            self.need("by")?;
            m.leader = Some(Leader { by: self.name("a column")?, of })
        } else {
            return self.fail(
                "E002",
                format!("expected \"value\", \"ratio\", \"sum\", \"count_rows\" or \"leader_of\", found {}", self.seen()),
            );
        }
        self.need("unit")?;
        m.unit = self.string("the unit")?;
        m.base = self.string_after("base", "the base")?;
        self.need("during")?;
        let v = self.vocabulary;
        m.period = if self.word("each") {
            When::Each { each: self.name("the column of the time")? }
        } else {
            When::Named(self.known("periods", &v.periods)?)
        };
        if self.word("rounded") {
            m.rounded = Some(self.places()?)
        }
        if self.word("absent") {
            self.need("is")?;
            let (at, zero) = (self.token().clone(), self.number("0")?);
            if zero != 0.0 {
                return Self::fail_at("E003", "a missing row can only mean zero: \"absent is 0\"", &at);
            }
            self.need("because")?;
            m.absent = Some(Absent { value: 0, because: self.string("the reason")? });
        }
        if self.word("partial") {
            self.need("because")?;
            m.partial = Some(Partial {
                because: self.string("the reason")?,
                top_by: if self.word("top_by") { Some(self.name("a column")?) } else { None },
            })
        }
        m.name = self.labels()?;
        Ok(m)
    }
    fn term(&mut self) -> Read<Term> {
        self.need("means")?;
        let mut t = Term {
            conditions: self.conditions(Self::condition)?,
            name: self.labels()?,
            wording: IndexMap::new(),
            computed_in: None,
        };
        if !t.conditions.iter().all(|c| matches!(c, Condition::Measured(_) | Condition::Row { .. })) {
            return Self::fail_at(
                "E003",
                "a term is made of conditions on measures: no \"not\", \"change\" or other term",
                &self.list[0],
            );
        }
        while self.word("wording") {
            let lang = self.name("a language")?;
            t.wording.insert(lang, self.list(|p| p.string("a piece of text"))?);
        }
        t.computed_in = self.string_after("computed_in", "the file")?;
        Ok(t)
    }

    // ---- a block
    fn block(&mut self) -> Read<Block> {
        let head = self.next();
        let kind = if head.kind == T::Name { head.text.as_str() } else { "" };
        let mut written = None;
        let block = |id, body| Block { id, body, comments: vec![], line: head.line, written: None, entities: IndexMap::new() };
        let out = match kind {
            "defaults" => {
                let (source, by) = self.credit()?;
                block(String::new(), Body::Defaults { source, by })
            }
            "claim" => {
                let id = self.name("an id")?;
                let from = self.at;
                let e = self.claim()?;
                let end = (from..self.at)
                    .find(|&i| {
                        self.list[i].kind == T::Name
                            && ["source", "written_by", "note"].contains(&self.list[i].text.as_str())
                            && self.list.get(i + 1).is_some_and(|n| n.kind == T::String)
                    })
                    .unwrap_or(self.at);
                written = Some(Self::written(&self.list[from..end]));
                block(id, Body::Entry(e))
            }
            "cited" | "unchecked" => {
                let id = self.name("an id")?;
                // what is cited may be a day, for the text to print; nothing here checks it
                let day = if kind == "cited" && self.token().kind != T::End && !self.is_word(0, "source") {
                    Some(self.day()?.into())
                } else {
                    None
                };
                let (origin, reason, notes) = (self.origin()?, self.string_after("because", "the reason")?, self.notes()?);
                if kind == "cited" && origin.source.is_none() {
                    return self.fail("E103", "a cited sentence needs its source");
                }
                if kind == "unchecked" && reason.is_none() {
                    return self.fail("E103", "an unchecked sentence needs its reason: because \"…\"");
                }
                block(
                    id,
                    Body::Entry(Entry {
                        kind: if kind == "cited" { Kind::Cited } else { Kind::Unchecked },
                        value: day,
                        origin,
                        reason,
                        notes,
                        ..Entry::default()
                    }),
                )
            }
            "gap" => {
                let id = self.name("an id")?;
                let e = Entry {
                    kind: Kind::Gap,
                    reason: Some(self.string("what is missing")?),
                    issue: self.string_after("issue", "where it is being solved")?,
                    by: self.string_after("written_by", "who wrote it")?,
                    notes: self.notes()?,
                    ..Entry::default()
                };
                block(id, Body::Entry(e))
            }
            "period" => {
                let id = self.name("a name")?;
                block(id, Body::Period(self.period()?))
            }
            "universe" => {
                let id = self.name("a name")?;
                block(id, Body::Universe(self.universe()?))
            }
            "measure" => {
                let id = self.name("a name")?;
                block(id, Body::Measure(self.measure()?))
            }
            "term" => {
                let id = self.name("a name")?;
                block(id, Body::Term(self.term()?))
            }
            "queried" => {
                let id = self.name("an id")?;
                // what the query answers: a number, or a name between quotes
                let (kind, value, decimals) = if self.token().kind == T::String {
                    (Kind::Label, self.string("the name")?.into(), None)
                } else {
                    let p = self.printed()?;
                    (Kind::Number, Num(p.value).json(), p.decimals)
                };
                let mut e = Entry {
                    kind,
                    value: Some(value),
                    decimals,
                    printed: self.string_after("as", "what the text shows")?,
                    label: self.string_after("label", "what the number is")?,
                    unit: self.string_after("unit", "the unit")?,
                    base: self.string_after("base", "the base")?,
                    period: self.string_after("during", "the period")?,
                    origin: self.origin()?,
                    by: self.string_after("written_by", "who wrote it")?,
                    ran_at: if self.word("ran_at") { Some(self.moment()?) } else { None },
                    notes: self.notes()?,
                    ..Entry::default()
                };
                if self.word("columns") {
                    e.columns = self.list(|p| p.string("a column"))?
                }
                if self.word("fills") {
                    e.fills = self.list(|p| p.string("a table of the book"))?
                }
                e.prelude = self.string_after("after", "what runs before the query")?;
                e.query = self.string_after("sql", "the query")?;
                if e.query.is_none() {
                    return self.fail("E103", "a queried answer shows its query: \"sql\" and the text below it");
                }
                if self.word("rows") {
                    let at = self.token().clone();
                    let mut rows = vec![];
                    for (i, l) in self.string("the rows")?.lines().enumerate() {
                        rows.push(serde_json::from_str(l).or_else(|_| {
                            Self::fail_at("E003", "a row is a list: [\"Beta\", 12]", &Token { line: at.line + i, ..at.clone() })
                        })?)
                    }
                    e.rows = Some(rows)
                }
                block(id, Body::Entry(e))
            }
            "editorial" => {
                let id = self.name("an id")?;
                let p = self.printed()?;
                let e = Entry {
                    value: Some(Num(p.value).json()),
                    decimals: p.decimals,
                    printed: self.string_after("as", "what the text shows")?,
                    label: self.string_after("label", "what the number is")?,
                    period: self.string_after("during", "the period")?,
                    origin: self.origin()?,
                    notes: self.notes()?,
                    editorial: true,
                    ..Entry::default()
                };
                if e.origin.source.is_none() {
                    return self.fail("E103", "a number that no data gives says where it comes from: source \"…\"");
                }
                block(id, Body::Entry(e))
            }
            "book" => {
                let id = self.name("its name")?;
                self.need("written_in")?;
                let original = self.name("a language")?;
                block(id, Body::Book { original })
            }
            "prelude" => {
                let id = self.string("its name")?;
                match self.string_after("sql", "what runs")? {
                    Some(sql) => block(id, Body::Prelude { sql }),
                    None => return self.fail("E103", "a prelude shows what runs: \"sql\" and the text below it"),
                }
            }
            "database" => {
                let id = self.string("its version")?;
                block(id, Body::Database(self.database()?))
            }
            "dataset" => {
                let id = self.string("its name")?;
                block(id, Body::Dataset(self.dataset()?))
            }
            "record" => {
                let id = self.name("the id of a claim")?;
                block(id, Body::Record(self.record()?))
            }
            _ => {
                let near = nearest(
                    &head.text,
                    [
                        "claim",
                        "cited",
                        "unchecked",
                        "gap",
                        "defaults",
                        "period",
                        "universe",
                        "measure",
                        "term",
                        "prelude",
                        "database",
                        "dataset",
                        "record",
                        "queried",
                        "editorial",
                        "book",
                    ],
                );
                return Self::fail_at(
                    "E002",
                    format!(
                        "a block starts with claim, cited, unchecked, gap, defaults, period, universe, measure, term, prelude, database, dataset, record, queried, editorial or book, not {}{}",
                        Self::describe(&head),
                        hint(near)
                    ),
                    &head,
                );
            }
        };
        if self.token().kind != T::End {
            return self.fail("E002", format!("unexpected {}", self.seen()));
        }
        match crate::rules::invalid(&out.body) {
            Some(why) => Self::fail_at("E003", why, &head),
            None => Ok(Block { written, entities: std::mem::take(&mut self.entities), ..out }),
        }
    }
    /// The statement, token by token: blanks, backquotes and the grouping of digits say nothing.
    fn written(list: &[Token]) -> String {
        let all: Vec<String> = list
            .iter()
            .map(|t| match t.kind {
                T::String => serde_json::to_string(&t.text).unwrap_or_default(),
                T::Number => t.text.replace('_', ""),
                _ => t.text.clone(),
            })
            .collect();
        crate::prints::sha256(all.join(" ").as_bytes())
    }
}

const VOCABULARY: [&str; 4] = ["period", "universe", "measure", "term"];

/// Reads a text. `outer`: definitions from other texts. `rows`: without them a text names entities by key. The document
/// holds the blocks without problems; a caller that finds problems does not use it.
pub fn parse(source: &str, outer: &Vocabulary, rows: Option<&dyn Rows>) -> Parsed {
    read(source, outer, rows, false)
}
/// For a reader without the data: an entity stays as the name written, { "name": "…" }. Such a tree is not evaluated.
pub fn parse_without_rows(source: &str, outer: &Vocabulary) -> Parsed {
    read(source, outer, None, true)
}
fn read(source: &str, outer: &Vocabulary, rows: Option<&dyn Rows>, unread: bool) -> Parsed {
    let (list, comments) = match tokens(source) {
        Ok(x) => x,
        Err(p) => return Parsed { document: Document::default(), problems: vec![p] },
    };
    let mut groups: Vec<Vec<Token>> = vec![];
    for t in list {
        if t.column == 1 || groups.is_empty() {
            groups.push(vec![])
        }
        groups.last_mut().unwrap().push(t)
    }
    let mut blocks: Vec<Option<Block>> = groups.iter().map(|_| None).collect();
    let (mut problems, mut vocabulary) = (vec![], outer.clone());
    for step in 0..4 {
        let reading = vocabulary.clone();
        for (i, g) in groups.iter().enumerate() {
            let kind = g[0].text.as_str();
            let mine = match step {
                0 => kind == "period" || kind == "universe",
                1 => kind == "measure",
                2 => kind == "term",
                _ => !VOCABULARY.contains(&kind),
            };
            if !mine {
                continue;
            }
            let last = g.last().unwrap();
            let mut list = g.clone();
            list.push(Token { kind: T::End, text: String::new(), line: last.line, column: last.column + last.width, width: 0 });
            match (Parser { list, at: 0, vocabulary: &reading, rows, unread, entities: IndexMap::new() }).block() {
                Ok(b) => blocks[i] = Some(b),
                Err(p) => problems.push(p),
            }
        }
        vocabulary.extend(&Document { blocks: blocks.iter().flatten().cloned().collect(), trailing: vec![] }.vocabulary());
    }
    // one meaning a name, here and in the dictionary
    let mut seen: HashSet<String> = HashSet::new();
    seen.extend(outer.periods.keys().map(|k| format!("period {k}")));
    seen.extend(outer.universes.keys().map(|k| format!("universe {k}")));
    seen.extend(outer.measures.keys().map(|k| format!("measure {k}")));
    seen.extend(outer.terms.keys().map(|k| format!("term {k}")));
    for (b, g) in blocks.iter().zip(&groups) {
        let Some(b) = b else { continue };
        let kind = match b.body {
            Body::Defaults { .. } => continue,
            Body::Entry(_) => "claim",
            _ => g[0].text.as_str(),
        };
        let key = format!("{kind} {}", b.id);
        if seen.contains(&key) {
            problems.push(Problem {
                code: "E204",
                line: g[0].line,
                column: g[0].column,
                message: format!("{key} is defined twice"),
            })
        }
        seen.insert(key);
    }
    // a comment belongs to the block it is in, or to the next one
    let mut trailing = vec![];
    for c in comments {
        let place = (0..groups.len()).find(|&i| {
            groups[i].last().unwrap().line >= c.line
                || (c.column > 1 && groups[i][0].line < c.line && groups.get(i + 1).is_none_or(|n| n[0].line > c.line))
        });
        match place {
            None => trailing.push(c.text),
            Some(i) => {
                if let Some(b) = &mut blocks[i] {
                    b.comments.push(c.text)
                }
            }
        }
    }
    problems.sort_by_key(|p| (p.line, p.column));
    Parsed { document: Document { blocks: blocks.into_iter().flatten().collect(), trailing }, problems }
}
