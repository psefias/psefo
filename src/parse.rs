//! Text → tree. Recursive descent, one token ahead (two in a filter). A problem ends its block and the next one is still
//! read, so a text shows all its problems at once. The vocabulary is read before the claims, wherever it is in the text.
use crate::lexer::{Kind as T, Problem, Token, tokens};
use crate::model::*;
use crate::rows::{Rows, keys_of, text};
use crate::value::Rat;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashSet;

pub struct Parsed {
    pub document: Document,
    pub problems: Vec<Problem>,
}
type Read<X> = Result<X, Problem>;

struct Printed {
    /// A "?": the number is what is asked.
    asked: bool,
    value: f64,
    exact: Option<String>,
    decimals: Option<u32>,
    percent: bool,
}
struct Stated {
    printed: Option<Printed>,
    bounds: Option<Bounds>,
    percent: bool,
    at: Token,
}

/// The nearest known name (Damerau-Levenshtein), when it is near enough to be a slip.
pub(crate) fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let a: Vec<char> = name.chars().collect();
    let (m, mut best, mut least) = (a.len(), None, (a.len() / 3).max(1) + 1);
    let (mut b, mut dp) = (Vec::new(), Vec::new());
    for k in known {
        // UTF-8 char count n satisfies k.len().div_ceil(4) <= n <= k.len(), so |m - n| >= least skips without decoding
        if k.len() + least <= m || m + least <= k.len().div_ceil(4) {
            continue;
        }
        b.clear();
        b.extend(k.chars());
        let n = b.len();
        if m.abs_diff(n) >= least {
            continue;
        }
        let w = n + 1;
        dp.resize((m + 1) * w, 0);
        for i in 0..=m {
            dp[i * w] = i;
        }
        for (j, x) in dp.iter_mut().enumerate().take(n + 1).skip(1) {
            *x = j;
        }
        for i in 1..=m {
            for j in 1..=n {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut v = (dp[(i - 1) * w + j] + 1).min(dp[i * w + j - 1] + 1).min(dp[(i - 1) * w + j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    v = v.min(dp[(i - 2) * w + j - 2] + 1);
                }
                dp[i * w + j] = v;
            }
        }
        if dp[m * w + n] < least {
            least = dp[m * w + n];
            best = Some(k);
        }
    }
    best
}
pub(crate) fn hint(near: Option<&str>) -> String {
    near.map(|n| format!(": did you mean \"{n}\"?")).unwrap_or_default()
}

struct Parser<'a> {
    list: Vec<Token>,
    at: usize,
    vocabulary: &'a Vocabulary,
    rows: Option<&'a dyn Rows>,
    unread: bool,
    entities: IndexMap<String, Filter>,
    inside: IndexMap<String, (String, IndexMap<String, Filter>)>,
    /// Inside a question, where a "?" may stand.
    asking: bool,
}

/// `{table NAME 2}`: a table or a figure a text sends its reader to. Who prints the book numbers it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Reference {
    pub table: bool,
    pub psefo: String,
    /// Which of that psefo, from 1.
    pub at: usize,
}
impl std::fmt::Display for Reference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", if self.table { "table" } else { "figure" }, self.psefo)?;
        if self.at == 1 { Ok(()) } else { write!(f, " {}", self.at) }
    }
}
pub(crate) fn reference(inside: &str) -> Option<Reference> {
    let mut words = inside.split_whitespace();
    let table = match words.next()? {
        "table" => true,
        "figure" => false,
        _ => return None,
    };
    let psefo = words.next().filter(|p| matches!(*p, "place" | "feminine") || !crate::slot::MODIFIERS.contains(p))?.to_owned();
    let at = words.next().map_or(Some(1), |n| n.parse().ok())?;
    words.next().is_none().then_some(Reference { table, psefo, at })
}
/// The tables and figures a text sends its reader to.
pub(crate) fn references(text: &str) -> Vec<Reference> {
    text.split('{').skip(1).filter_map(|x| reference(x.split_once('}')?.0.trim())).collect()
}
/// The statements a text prints or ties itself to.
pub(crate) fn statements(text: &str) -> Vec<String> {
    Parser::scan_prose(text, &[]).0
}
/// A text without the names declared, where each stands whole: `BR-101` is not in "BR-1015" nor in "BR-101,5".
pub(crate) fn without_names(text: &str, named: &[String]) -> String {
    let mut names: Vec<&String> = named.iter().collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let joined = |c: char| c.is_alphanumeric() || matches!(c, '_' | '%');
    let mut out = text.to_owned();
    for n in names {
        let mut kept = String::new();
        let mut rest = out.as_str();
        while let Some(i) = rest.find(n.as_str()) {
            let (before, after) = (&rest[..i], &rest[i + n.len()..]);
            let mut next = after.chars();
            let whole = !before.chars().next_back().or(kept.chars().next_back()).is_some_and(|c| joined(c) || c == '-')
                && !match (next.next(), next.next()) {
                    (Some('.' | ',' | '-'), Some(d)) => d.is_ascii_digit(),
                    (Some(c), _) => joined(c),
                    _ => false,
                };
            kept.push_str(before);
            kept.push_str(if whole { " " } else { n });
            rest = after;
        }
        kept.push_str(rest);
        out = kept;
    }
    out
}
/// Why words are not a name that carries a number: a number that measures something is a claim, never a name.
fn not_a_name(n: &str) -> Option<&'static str> {
    let c: Vec<char> = n.chars().collect();
    let glued = c.windows(3).any(|w| w[0].is_alphabetic() && w[1] == '-' && w[2].is_ascii_digit());
    if !c.iter().any(char::is_ascii_digit) {
        Some("has no number: only a name with a number in it is declared")
    } else if n.trim() != n || c.iter().any(|x| matches!(x, '{' | '}' | '%' | '$' | '€' | '£' | '\n')) {
        Some("is not a name")
    } else if !(glued || c.iter().any(|x| x.is_uppercase())) {
        Some("is not the name of anything: a name has a capital letter, or its number joined by a hyphen")
    } else {
        None
    }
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
        match self.token().text.replace('_', "").parse::<f64>() {
            Ok(n) if n.is_finite() => {
                self.next();
                Ok(n)
            }
            _ => self.fail("E002", format!("{} is not a number", self.seen())),
        }
    }
    fn integer(&mut self, what: &str) -> Read<u64> {
        if self.token().kind != T::Number {
            return self.fail("E002", format!("expected {what}, found {}", self.seen()));
        }
        let t = self.token().clone();
        match t.text.replace('_', "").parse::<u64>() {
            Ok(n) => {
                self.next();
                Ok(n)
            }
            Err(_) => Self::fail_at("E002", format!("expected {what}, a whole number"), &t),
        }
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
    fn column_filter(&mut self, allow_range: bool) -> Read<(String, Value)> {
        let column = self.name("a column")?;
        let v = if self.word("one_of") {
            let mut cells = vec![self.cell()?];
            while self.is_mark(0, ",") && self.is_cell(1) {
                self.next();
                cells.push(self.cell()?)
            }
            Value::Array(cells)
        } else {
            let first = self.cell()?;
            if allow_range && self.is_word(0, "to") && self.is_cell(1) {
                self.next();
                let second = self.cell()?;
                serde_json::json!({ "from": first, "to": second })
            } else {
                first
            }
        };
        Ok((column, v))
    }
    fn filter(&mut self) -> Read<Filter> {
        let mut out = Filter::new();
        loop {
            let at = self.token().clone();
            let (column, v) = self.column_filter(true)?;
            if out.contains_key(&column) {
                return Self::fail_at("E204", format!("\"{column}\" is given twice"), &at);
            }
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
    /// An entity: its key, "COLUMN cell", or its name when its universe has a label.
    fn entity(&mut self, universe: &str, within: Option<&Filter>) -> Read<Value> {
        if self.word("key") {
            return self.cell();
        }
        let (at, u) = (self.token().clone(), &self.vocabulary.universes[universe]);
        if matches!(at.kind, T::Name | T::Quoted) && self.is_cell(1) && at.text == u.key {
            self.next();
            return self.cell();
        }
        // any entity, in the form of a rule
        if u.label.is_none() || at.kind != T::String || at.text.starts_with('?') {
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
    /// "median", "simple mean", "mean weighted_by w of", "percentile 90", "highest", "lowest": before a measure.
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
        if self.word("highest") {
            return Ok(Some(Summary::Highest));
        }
        if self.word("lowest") {
            return Ok(Some(Summary::Lowest));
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
    fn except_and_where(&mut self, over: &str, scope: Option<&Filter>) -> Read<(Vec<Value>, Vec<Condition>)> {
        let except = if self.word("except") { self.list(|p| p.entity(over, scope))? } else { vec![] };
        let subset = if self.word("where") { self.condition_top()? } else { vec![] };
        Ok((except, subset))
    }
    fn quantity(&mut self) -> Read<Quantity> {
        let summary = self.summary()?;
        let scalar = self.scalar()?;
        self.need_or("of", "E101", "A value has a place: \"of all <universe>\", or \"of\" and the place")?;
        if self.word("all") {
            let over = self.a_universe()?;
            let scope = self.filter_after("in")?;
            let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
            return Ok(Quantity { summary, scalar, at: None, over: Some(over), scope, except, subset, top: None });
        }
        if (self.is_word(0, "top") || self.is_word(0, "bottom")) && self.ahead(1).kind == T::Number {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            let (over, scope) = (self.a_universe()?, self.filter_after("in")?);
            let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
            self.need_or("by", "E101", "Say what puts them first: \"of top 10 cities by population\"")?;
            return Ok(Quantity {
                summary,
                scalar,
                at: None,
                over: Some(over),
                scope,
                except,
                subset,
                top: Some(Top { n, by: self.scalar()?, bottom }),
            });
        }
        if summary.is_some() {
            return self.fail("E101", "a mean, a median or a percentile is of many: \"of all <universe>\"");
        }
        if self.token().kind != T::String && !self.is_word(0, "key") {
            return Ok(Quantity {
                summary,
                scalar,
                at: Some(self.filter()?),
                over: None,
                scope: None,
                except: vec![],
                subset: vec![],
                top: None,
            });
        }
        // the universe comes after the name, so it is read first
        let back = self.at;
        self.next();
        if self.is_cell(0) {
            self.next();
        }
        self.need_or("in", "E101", "Say where the name is: \"Beta\" in cities")?;
        let universe = self.a_universe()?;
        let rest = if self.mark(",") { self.filter()? } else { Filter::new() };
        let after = std::mem::replace(&mut self.at, back);
        // of two places with one name, the rest of the place may say which: "Springfield" in cities, region "North"
        let u = &self.vocabulary.universes[&universe];
        let within: Filter = rest
            .iter()
            .filter(|(c, _)| self.rows.is_some_and(|r| r.rows(&u.data).first().is_some_and(|x| x.contains_key(*c))))
            .map(|(c, v)| (c.clone(), v.clone()))
            .collect();
        let key = self.entity(&universe, Some(&within))?;
        self.at = after;
        // the dataset of the measure may have the key under another name
        let data = self.vocabulary.measures.get(&scalar.measure).map_or("", |m| &m.data);
        let mut at = Filter::from_iter([(self.vocabulary.universes[&universe].key_in(data).to_owned(), key)]);
        at.extend(rest);
        Ok(Quantity { summary, scalar, at: Some(at), over: None, scope: None, except: vec![], subset: vec![], top: None })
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
        let raw = self.token().text.replace('_', "");
        let v = self.number("a limit")?;
        let n = Num(v);
        if self.mark("/") {
            return Ok((Operand::Ratio { ratio: (n, Num(self.number("a number")?)) }, false));
        }
        let op = if Rat::parse_decimal(&raw) != Rat::from_f64(v) { Operand::Exact { exact: raw } } else { Operand::Number(n) };
        Ok((op, self.mark("%")))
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
    /// The place of what is asked, in a question.
    fn open(&mut self, mark: &str) -> bool {
        self.asking && self.mark(mark)
    }
    fn printed(&mut self) -> Read<Printed> {
        if self.open("?") {
            let percent = self.mark("%");
            let decimals = if self.word("decimals") { Some(self.places()?) } else { None };
            return Ok(Printed { asked: true, value: 1.0, exact: None, decimals, percent });
        }
        let raw = self.token().text.clone();
        let clean = raw.replace('_', "");
        let (value, percent) = (self.number("the printed number")?, self.mark("%"));
        let exact = (Rat::parse_decimal(&clean) != Rat::from_f64(value)).then_some(clean);
        let decimals = if self.word("exact") {
            None
        } else if self.word("decimals") {
            Some(self.places()?)
        } else {
            Some(raw.split_once('.').map_or(0, |(_, d)| d.chars().take_while(char::is_ascii_digit).count() as u32))
        };
        Ok(Printed { asked: false, value, exact, decimals, percent })
    }
    fn is_range(&self) -> bool {
        let mut n = 0;
        if self.is_mark(0, "(") {
            let mut depth = 0usize;
            loop {
                if self.is_mark(n, "(") {
                    depth += 1;
                } else if self.is_mark(n, ")") {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        n += 1;
                        break;
                    }
                } else if self.ahead(n).kind == T::End {
                    return false;
                }
                n += 1;
            }
        } else if self.is_word(0, "value_of") {
            n = 2;
        } else if self.ahead(0).kind == T::Number {
            n = 1;
            if self.is_mark(n, "/") {
                n += 2
            }
            if self.is_mark(n, "%") {
                n += 1
            }
        } else {
            return false;
        }
        self.is_word(n, "to")
    }
    /// After "is": a printed number, limits, or both.
    fn stated(&mut self) -> Read<Stated> {
        let at = self.token().clone();
        if self.sign(0).is_some() || self.is_range() {
            let (b, percent) = self.bounds()?;
            return Ok(Stated { printed: None, bounds: Some(b), percent, at });
        }
        if at.kind != T::Number && !(self.asking && self.is_mark(0, "?")) {
            return self.fail("E103", format!("expected a number or a limit, found {}", self.seen()));
        }
        let printed = self.printed()?;
        let percent = printed.percent;
        if printed.asked || !self.word("and") {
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

    // ---- conditions (`and` binds tighter than `or` both at top level and inside parentheses)
    fn condition_and_group(&mut self) -> Read<Condition> {
        let first = self.condition()?;
        if !self.is_word(0, "and") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.word("and") {
            items.push(self.condition()?);
        }
        Ok(Condition::And { and: items })
    }
    fn condition_group(&mut self) -> Read<Condition> {
        let first = self.condition_and_group()?;
        if !self.is_word(0, "or") {
            return Ok(first);
        }
        let mut branches = vec![first];
        while self.word("or") {
            branches.push(self.condition_and_group()?);
        }
        Ok(Condition::Or { or: branches })
    }
    fn condition_top(&mut self) -> Read<Vec<Condition>> {
        match self.condition_group()? {
            Condition::And { and } => Ok(and),
            other => Ok(vec![other]),
        }
    }
    fn direction(&mut self) -> Option<Direction> {
        if self.word("rise") {
            Some(Direction::Rise)
        } else if self.word("fall") {
            Some(Direction::Fall)
        } else if self.is_word(0, "change") && self.is_word(1, "in") {
            self.next();
            Some(Direction::Change)
        } else {
            None
        }
    }
    fn condition(&mut self) -> Read<Condition> {
        if self.mark("(") {
            let c = self.condition_group()?;
            self.need_mark(")")?;
            return Ok(c);
        }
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
        if let Some(direction) = self.direction() {
            self.need("in")?;
            let scalar = self.scalar()?;
            self.need("from")?;
            self.need("the")?;
            self.need("previous")?;
            let previous = self.name("a column")?;
            let (bounds, percent) = self.bounds()?;
            if percent && self.unit(&scalar.measure) == "%" {
                return self.fail(
                    "E207",
                    format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", scalar.measure),
                );
            }
            return Ok(Condition::Previous { direction, scalar, previous, bounds, percent, decimals: self.decimals()? });
        }
        if self.word("change") {
            let at = self.token().clone();
            self.need("from")?;
            let from = self.scalar()?;
            self.need("to")?;
            let to = self.scalar()?;
            let (bounds, percent) = self.bounds()?;
            if percent {
                let unit = self.unit(&from.measure);
                if unit == "%" {
                    return Self::fail_at(
                        "E207",
                        format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", from.measure),
                        &at,
                    );
                }
                return Self::fail_at("E201", format!("\"%\" in change of {}, whose unit is \"{unit}\"", from.measure), &at);
            }
            return Ok(Condition::Change { from, to, bounds, decimals: self.decimals()? });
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
        if bounds.is_empty()
            && self.is_word(0, "is")
            && let Some(is) = [("equal_to", Relation::Equal), ("different_from", Relation::Different)]
                .into_iter()
                .find_map(|(w, is)| self.is_word(1, w).then_some(is))
        {
            self.next();
            self.next();
            let against = Some(Against { is, scalar: self.scalar()? });
            return Ok(Measured { scalar, bounds, is: None, among: None, tied: false, against, decimals: None });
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
        let mut c = Measured { scalar, bounds, is, among, tied: self.word("tied"), against: None, decimals: None };
        if c.bounds.is_empty() && !c.named() {
            return self.fail(
                "E103",
                format!(
                    "what is said of \"{}\"? Write a limit (\"< 50\"), is \"…\", among \"…\" or is equal_to another measure",
                    c.scalar.measure
                ),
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
        self.condition_top()
    }

    // ---- claims
    /// "of 4 cities in region \"North\"": the total is checked against the vocabulary.
    fn set(&mut self) -> Read<Set> {
        let at = self.token().clone();
        let total = if at.kind == T::Number { Some(self.integer("how many there are")?) } else { None };
        self.set_of(total, &at)
    }
    fn set_of(&mut self, total: Option<u64>, at: &Token) -> Read<Set> {
        let over = self.a_universe()?;
        let scope = self.filter_after("in")?;
        let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
        let set = Set { over, scope, except, subset };
        if let Some(total) = total {
            match self.vocabulary.universes[&set.over].expected(set.scope.as_ref()) {
                None => {
                    return Self::fail_at(
                        "E212",
                        format!("the number of {} there is not declared: add it to \"sizes\", or leave out the total", set.over),
                        at,
                    );
                }
                Some(size) if set.except.is_empty() && set.subset.is_empty() && size != total => {
                    return Self::fail_at("E212", format!("there are {size} {} there, not {total}", set.over), at);
                }
                Some(size)
                    if !set.except.is_empty()
                        && set.subset.is_empty()
                        && size.saturating_sub(set.except.len() as u64) != total =>
                {
                    return Self::fail_at(
                        "E212",
                        format!("there are {} {} there, not {total}", size.saturating_sub(set.except.len() as u64), set.over),
                        at,
                    );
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
                format!("a superlative needs its set: \"of 4 cities in region \"North\"\"; found {}", self.seen()),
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
                return self.fail("E101", "a count needs its set: \"2 of 4 cities in region \"North\"\"");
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
            Some(p) if p.asked => Entry { decimals: p.decimals, claim: Some(claim), ..Entry::default() },
            Some(p) => Entry {
                value: Some(Num(p.value).json()),
                exact: p.exact,
                decimals: p.decimals,
                claim: Some(claim),
                ..Entry::default()
            },
            None => Entry { kind: Kind::Fact, claim: Some(claim), ..Entry::default() },
        }
    }
    fn rank(&mut self) -> Read<Entry> {
        let back = self.at;
        let asked_who = self.open("?");
        let first = if asked_who { self.ahead(0).clone() } else { self.next() };
        if !asked_who
            && ((first.text == "key" && first.kind == T::Name) || (matches!(first.kind, T::Name | T::Quoted) && self.is_cell(0)))
        {
            self.next();
        }
        self.need("is")?;
        let asked_place = self.open("?");
        let position = if asked_place { 0 } else { self.place()? };
        let order = self.order()?;
        let set = self.of_set()?;
        let after = std::mem::replace(&mut self.at, back);
        let who = if asked_who { Value::Null } else { self.entity(&set.over, set.scope.as_ref())? };
        self.at = after;
        self.need_or("by", "E103", "By which measure?")?;
        let by = self.by()?;
        let decimals = self.decimals()?;
        let asked = asked_who || asked_place;
        let ties = if asked {
            if self.is_word(0, "without_ties") || self.is_word(0, "tied_with") {
                return self.fail("E002", "a question about a place does not say the tie: the answer does");
            }
            vec![]
        } else if self.word("without_ties") {
            vec![]
        } else if self.word("tied_with") {
            self.list(|p| p.entity(&set.over, set.scope.as_ref()))?
        } else {
            return self
                .fail("E102", format!("a position says \"without_ties\" or \"tied_with\" and who; found {}", self.seen()));
        };
        if position == 0 && !asked_place {
            return Self::fail_at("E003", "a position starts at 1st", &self.list[back]);
        }
        Ok(Self::entry(Claim::Rank { set, by, order, who, position, ties, decimals }, None))
    }
    /// The questions that have many lines: "? are 1st to 5th highest of …", "MEASURE of each UNIVERSE is ?".
    fn question(&mut self) -> Read<Question> {
        if self.is_mark(0, "?") && self.is_word(1, "are") {
            self.next();
            self.next();
            let at = self.token().clone();
            let from = self.place()?;
            self.need("to")?;
            let to = self.place()?;
            if from == 0 || to < from {
                return Self::fail_at("E003", "places go from the first to the last: \"1st to 5th\"", &at);
            }
            let (order, set) = (self.order()?, self.of_set()?);
            self.need_or("by", "E103", "By which measure?")?;
            let (by, decimals) = (self.by()?, self.decimals()?);
            if self.is_word(0, "without_ties") || self.is_word(0, "tied_with") {
                return self.fail("E002", "a question about a place does not say the tie: the answer does");
            }
            return Ok(Question::Places { set, by, order, from, to, decimals });
        }
        let each = self.list[self.at..]
            .windows(2)
            .any(|t| t.iter().all(|t| t.kind == T::Name) && t[0].text == "of" && t[1].text == "each");
        if !each {
            return self.statement().map(Question::One);
        }
        let scalar = self.scalar()?;
        self.need("of")?;
        self.need("each")?;
        let at = self.token().clone();
        let set = self.set_of(None, &at)?;
        self.need("is")?;
        let s = self.stated()?;
        let Some(p) = s.printed.as_ref().filter(|p| p.asked) else {
            return Self::fail_at("E103", "the value of each one is asked: \"is ?\"", &s.at);
        };
        Self::unit_is(&s, self.unit(&scalar.measure), &scalar.measure)?;
        Ok(Question::Each { scalar, set, decimals: p.decimals })
    }
    fn place(&mut self) -> Read<u64> {
        if self.token().kind != T::Ordinal {
            return self.fail("E002", format!("expected a position (\"1st\", \"9th\"), found {}", self.seen()));
        }
        Ok(self.next().text.trim_end_matches(char::is_alphabetic).replace('_', "").parse().unwrap_or(0))
    }
    fn order(&mut self) -> Read<Order> {
        if self.word("lowest") {
            Ok(Order::Lowest)
        } else if self.word("highest") {
            Ok(Order::Highest)
        } else {
            self.fail("E002", format!("expected \"lowest\" or \"highest\", found {}", self.seen()))
        }
    }
    fn by(&mut self) -> Read<By> {
        if !self.word("change") {
            return self.scalar().map(By::Value);
        }
        self.need("from")?;
        let from = self.scalar()?;
        self.need("to")?;
        Ok(By::Change { from, to: self.scalar()? })
    }
    fn only(&mut self) -> Read<Entry> {
        if self.open("?") {
            let set = self.of_set()?;
            return Ok(Self::entry(Claim::Only { set, conditions: self.have()?, who: vec![] }, None));
        }
        let back = self.at;
        loop {
            if !self.word("key") && matches!(self.token().kind, T::Name | T::Quoted) && self.is_cell(1) {
                self.next();
            }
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
    fn movement(&mut self) -> Read<Movement> {
        let direction = if self.word("rise") {
            Direction::Rise
        } else if self.word("fall") {
            Direction::Fall
        } else {
            self.need("change")?;
            Direction::Change
        };
        self.need("in")?;
        let scalar = self.scalar()?;
        self.need("from")?;
        let (fc, fv) = self.column_filter(false)?;
        self.need("to")?;
        let (tc, tv) = self.column_filter(false)?;
        Ok(Movement { direction, scalar, from: Filter::from_iter([(fc, fv)]), to: Filter::from_iter([(tc, tv)]) })
    }
    fn moved(&mut self) -> Read<Entry> {
        let movement = self.movement()?;
        if !self.word("is") {
            return self.fail("E103", "how much is the movement? Write \"is\" and a number, a limit or a comparison");
        }
        for (w, is) in [("higher_than", Relation::Greater), ("lower_than", Relation::Less), ("equal_to", Relation::Equal)] {
            if self.word(w) {
                return Ok(Self::entry(
                    Claim::CompareMovements { left: movement, right: self.movement()?, is, decimals: self.decimals()? },
                    None,
                ));
            }
        }
        let s = self.stated()?;
        let points = self.word("points");
        let m_unit = self.unit(&movement.scalar.measure);
        if m_unit == "%" && s.percent {
            return Self::fail_at(
                "E207",
                format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", movement.scalar.measure),
                &s.at,
            );
        }
        let unit = if points {
            MoveUnit::Points
        } else if s.percent {
            MoveUnit::Percent
        } else {
            MoveUnit::Units
        };
        Ok(Self::entry(Claim::Movement { movement, unit, is: s.bounds }, s.printed))
    }
    fn change(&mut self, direction: Option<Direction>) -> Read<Entry> {
        let at = self.token().clone();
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
        if direction.is_some() && unit == ChangeAs::Times {
            return Self::fail_at(
                "E104",
                "a rise or a fall is \"in points\" or \"in percent\"; \"change in times\" is how many times",
                &at,
            );
        }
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
        Ok(Self::entry(Claim::Change { from, to, unit, direction, is: s.bounds }, s.printed))
    }
    fn about(&mut self) -> Read<Entry> {
        let left = self.quantity()?;
        if !self.word("is") {
            return self.fail(
                "E103",
                format!("nothing is said of \"{}\": write \"is\" and a number, a limit or a name", left.scalar.measure),
            );
        }
        for (w, is) in [
            ("higher_than", Relation::Greater),
            ("lower_than", Relation::Less),
            ("equal_to", Relation::Equal),
            ("different_from", Relation::Different),
        ] {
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
        let less = self.is_word(0, "less_than");
        if less || self.is_word(0, "more_than") {
            let what = self.next().text;
            let right = self.quantity()?;
            if self.unit(&left.scalar.measure) == "%" {
                return Self::fail_at(
                    "E201",
                    format!("{what} is for amounts, not for shares; between two years a share has \"change in points\""),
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
                        "{} {what}: {}",
                        Num(n),
                        if n < 0.0 {
                            "write the larger side first, or \"less_than\", with a number above 0"
                        } else {
                            "for two equal sides write \"equal_to\", and \"higher_than\" for any difference"
                        }
                    ),
                    &s.at,
                );
            }
            let unit = s.percent.then_some(CountAs::Percent);
            return Ok(Self::entry(Claim::Difference { left, right, less, unit, is: s.bounds }, s.printed));
        }
        if self.word("share_of") {
            return Ok(Self::entry(Claim::Share { part: left, whole: self.quantity()?, is: s.bounds }, s.printed));
        }
        Self::unit_is(&s, self.unit(&left.scalar.measure), &left.scalar.measure)?;
        Ok(Self::entry(Claim::Value { of: left, is: s.bounds, text: None }, s.printed))
    }
    fn statement(&mut self) -> Read<Entry> {
        let kind = self.token().kind;
        let asked = self.asking && self.is_mark(0, "?");
        if asked && self.is_word(1, "is") {
            return self.rank();
        }
        if asked || kind == T::Number || self.is_word(0, "number") || self.is_word(0, "percent") {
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
        // "fall in percent from …" is between two quantities, "fall in MEASURE from year 2010 …" between two rows of a series
        let by_unit = ["points", "percent", "times"].iter().any(|w| self.is_word(2, w));
        if self.is_word(1, "in") && !by_unit && ["rise", "fall", "change"].iter().any(|w| self.is_word(0, w)) {
            return self.moved();
        }
        for (w, direction) in [("change", None), ("rise", Some(Direction::Rise)), ("fall", Some(Direction::Fall))] {
            if self.word(w) {
                return self.change(direction);
            }
        }
        if kind == T::String
            || self.is_word(0, "key")
            || (matches!(kind, T::Name | T::Quoted)
                && self.is_cell(1)
                && self.is_word(2, "is")
                && (self.ahead(3).kind == T::Ordinal || self.asking && self.is_mark(3, "?")))
        {
            return self.rank();
        }
        if self.is_word(0, "quote") && self.ahead(1).kind == T::String {
            self.next();
            return self.quote_claim();
        }
        if (self.is_word(0, "absence") || self.is_word(0, "not_informed")) && self.ahead(1).kind == T::String {
            self.next();
            return self.absence_claim();
        }
        if self.is_word(0, "reference") && self.ahead(1).kind == T::String {
            self.next();
            return self.reference_claim();
        }
        if self.is_word(0, "adjudication") && self.ahead(1).kind == T::String {
            self.next();
            return self.adjudication_claim();
        }
        if kind == T::End {
            return self.fail("E103", "the claim states nothing");
        }
        self.about()
    }
    fn quote_claim(&mut self) -> Read<Entry> {
        let text = self.string("the quoted text")?;
        let (mut doc, mut text_sha256, mut normalize, mut offset) = (None, None, false, None);
        loop {
            if self.word("in") {
                if doc.is_some() {
                    return self.fail("E204", "in written twice in a quote claim");
                }
                doc = Some(self.string("the archived document id")?);
            } else if self.word("text_sha256") {
                if text_sha256.is_some() {
                    return self.fail("E204", "text_sha256 written twice in a quote claim");
                }
                text_sha256 = Some(self.print("text_sha256")?);
            } else if self.word("normalize") {
                if normalize {
                    return self.fail("E204", "normalize written twice in a quote claim");
                }
                normalize = true;
            } else if self.word("offset") {
                if offset.is_some() {
                    return self.fail("E204", "offset written twice in a quote claim");
                }
                offset = Some(self.integer("the character offset")?);
            } else {
                break;
            }
        }
        let said_by = self.string_after("said_by", "who said it")?;
        let on = if said_by.is_some() && self.word("on") { Some(self.day()?) } else { None };
        let translated = if self.word("translated") { self.in_languages("the words in another language")? } else { Names::new() };
        let Some(doc) = doc else {
            return self.fail("E103", "a quote claim names its archived document: in \"doc_id\"");
        };
        let Some(text_sha256) = text_sha256 else {
            return self.fail("E103", "a quote claim declares its archived text hash: text_sha256 \"…\"");
        };
        Ok(Self::entry(Claim::Quote { text, doc, text_sha256, normalize, offset, said_by, on, translated }, None))
    }
    fn absence_claim(&mut self) -> Read<Entry> {
        let target = self.string("the absent statement or entity")?;
        let mut searches = vec![];
        let mut reason = None;
        loop {
            if self.word("searched") {
                let query = self.string("the search query")?;
                let (mut url, mut sha256, mut at, mut doc) = (None, None, None, None);
                loop {
                    if self.word("url") {
                        if url.is_some() {
                            return self.fail("E204", "url written twice in searched");
                        }
                        url = Some(self.string("the search URL")?);
                    } else if self.word("sha256") {
                        if sha256.is_some() {
                            return self.fail("E204", "sha256 written twice in searched");
                        }
                        sha256 = Some(self.print("the search result sha256")?);
                    } else if self.word("at") {
                        if at.is_some() {
                            return self.fail("E204", "at written twice in searched");
                        }
                        at = Some(self.day()?);
                    } else if self.word("in") {
                        if doc.is_some() {
                            return self.fail("E204", "in written twice in searched");
                        }
                        doc = Some(self.string("the archived search artifact id")?);
                    } else {
                        break;
                    }
                }
                let Some(url) = url else {
                    return self.fail("E103", "searched needs its url \"https://…\"");
                };
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return self.fail("E003", "searched url must start with http:// or https://");
                }
                let Some(sha256) = sha256 else {
                    return self.fail("E103", "searched needs sha256 \"…\" of the retrieved artifact");
                };
                let Some(at) = at else {
                    return self.fail("E103", "searched needs its date: at YYYY-MM-DD");
                };
                searches.push(SearchLog { query, url, sha256, at, doc });
            } else if self.word("reason") || self.word("because") {
                if reason.is_some() {
                    return self.fail("E204", "reason written twice in an absence claim");
                }
                reason = Some(self.string("the reason")?);
            } else {
                break;
            }
        }
        if searches.is_empty() {
            return self.fail(
                "E103",
                "an absence/not_informed claim needs at least one searched \"query\" url \"…\" sha256 \"…\" at YYYY-MM-DD",
            );
        }
        Ok(Self::entry(Claim::Absence { target, searches, reason }, None))
    }
    fn reference_claim(&mut self) -> Read<Entry> {
        let citation = self.string("the citation")?;
        let (mut doi, mut url, mut snapshot_sha256, mut accessed, mut doc) = (None, None, None, None, None);
        loop {
            if self.word("doi") {
                if doi.is_some() {
                    return self.fail("E204", "doi written twice in a reference claim");
                }
                doi = Some(self.string("the DOI")?);
            } else if self.word("url") {
                if url.is_some() {
                    return self.fail("E204", "url written twice in a reference claim");
                }
                let u = self.string("the URL")?;
                if !(u.starts_with("https://") || u.starts_with("http://")) {
                    return self.fail("E003", "reference url must start with http:// or https://");
                }
                url = Some(u);
            } else if self.word("snapshot_sha256") || self.word("sha256") {
                if snapshot_sha256.is_some() {
                    return self.fail("E204", "snapshot_sha256 written twice in a reference claim");
                }
                snapshot_sha256 = Some(self.print("snapshot_sha256")?);
            } else if self.word("accessed") {
                if accessed.is_some() {
                    return self.fail("E204", "accessed written twice in a reference claim");
                }
                accessed = Some(self.day()?);
            } else if self.word("in") {
                if doc.is_some() {
                    return self.fail("E204", "in written twice in a reference claim");
                }
                doc = Some(self.string("the archived snapshot document id")?);
            } else {
                break;
            }
        }
        if doi.is_none() && url.is_none() {
            return self.fail("E103", "a reference claim needs a doi \"…\" or url \"https://…\"");
        }
        let Some(snapshot_sha256) = snapshot_sha256 else {
            return self.fail("E103", "a reference claim needs snapshot_sha256 \"…\"");
        };
        Ok(Self::entry(Claim::Reference { citation, doi, url, snapshot_sha256, accessed, doc }, None))
    }
    fn adjudication_claim(&mut self) -> Read<Entry> {
        let subject = self.string("the adjudication subject")?;
        let mut coders = vec![];
        let mut verdicts = vec![];
        let mut decision = None;
        let mut adjudicator = None;
        let mut at = None;
        let mut agreed = None;
        let mut total = None;
        let mut min_agreement = None;
        loop {
            if self.word("coders") {
                if !coders.is_empty() {
                    return self.fail("E204", "coders written twice in an adjudication claim");
                }
                coders.push(self.string("a coder name")?);
                while self.mark(",") {
                    coders.push(self.string("a coder name")?);
                }
            } else if self.word("verdicts") {
                if !verdicts.is_empty() {
                    return self.fail("E204", "verdicts written twice in an adjudication claim");
                }
                verdicts.push(self.string("a coder verdict")?);
                while self.mark(",") {
                    verdicts.push(self.string("a coder verdict")?);
                }
            } else if self.word("decision") {
                if decision.is_some() {
                    return self.fail("E204", "decision written twice in an adjudication claim");
                }
                decision = Some(self.string("the adjudicated decision")?);
            } else if self.word("by") {
                if adjudicator.is_some() {
                    return self.fail("E204", "by written twice in an adjudication claim");
                }
                adjudicator = Some(self.string("the adjudicator")?);
            } else if self.word("at") {
                if at.is_some() {
                    return self.fail("E204", "at written twice in an adjudication claim");
                }
                at = Some(self.day()?);
            } else if self.word("agreed") {
                if agreed.is_some() {
                    return self.fail("E204", "agreed written twice in an adjudication claim");
                }
                let a = self.integer("agreed count")?;
                self.need("of")?;
                let t = self.integer("total count")?;
                agreed = Some(a);
                total = Some(t);
            } else if self.word("min_agreement") {
                if min_agreement.is_some() {
                    return self.fail("E204", "min_agreement written twice in an adjudication claim");
                }
                let n = self.number("min_agreement percentage")?;
                self.mark("%");
                if !(0.0..=100.0).contains(&n) {
                    return self.fail("E401", "min_agreement must be between 0 and 100");
                }
                min_agreement = Some(Num(n));
            } else {
                break;
            }
        }
        if coders.len() < 2 {
            return self.fail("E103", "an adjudication claim requires at least two coders: coders \"a\", \"b\"");
        }
        let Some(decision) = decision else {
            return self.fail("E103", "an adjudication claim requires decision \"…\"");
        };
        Ok(Self::entry(
            Claim::Adjudication { subject, coders, verdicts, decision, adjudicator, at, agreed, total, min_agreement },
            None,
        ))
    }
    fn claim(&mut self) -> Read<Entry> {
        let mut e = self.statement()?;
        if self.word("printed") {
            let p = self.printed()?;
            e = Entry { kind: Kind::Number, value: Some(Num(p.value).json()), exact: p.exact, decimals: p.decimals, ..e }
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
    /// `also "M.P.", "MPV"`: other ways to write a name.
    fn also(&mut self) -> Read<Vec<String>> {
        if self.word("also") { self.list(|p| p.string("another way to write it")) } else { Ok(vec![]) }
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

    // ---- what the people who make the book keep
    fn desk(&mut self, sheet: &'static crate::desk::Sheet) -> Read<crate::desk::Desk> {
        let mut lines = crate::desk::Lines::new();
        while self.token().kind != T::End {
            let Some(line) = sheet.lines.iter().find(|l| self.is_word(0, l.word)) else {
                let words: Vec<_> = sheet.lines.iter().map(|l| l.word).collect();
                return self.fail("E002", format!("inside a {}: {}, not {}", sheet.kind, words.join(", "), self.seen()));
            };
            if !line.many && lines.contains_key(line.word) {
                return self.fail("E204", format!("{} written twice in a {}", line.word, sheet.kind));
            }
            self.next();
            let mut one = IndexMap::from([("value".to_owned(), self.taken(line.word, line.takes)?)]);
            for t in line.then {
                // the word may also begin a line of the block: `book b` and then `volume "II"`, or `book b volume 2`
                let other = sheet.lines.iter().any(|l| l.word == t.word) && !self.takes(1, t.takes);
                if !other && self.word(t.word) {
                    one.insert(t.word.into(), self.taken(t.word, t.takes)?);
                } else if t.needed {
                    return self
                        .fail("E103", format!("{} of a {} says {}, found {}", line.word, sheet.kind, t.word, self.seen()));
                }
            }
            lines.entry(line.word.to_owned()).or_default().push(one);
        }
        if let Some(l) = sheet.lines.iter().find(|l| l.needed && !lines.contains_key(l.word)) {
            return self.fail("E103", format!("a {} says {}", sheet.kind, l.word));
        }
        // told in the order of the table, whatever the order it was written in
        lines.sort_by_cached_key(|k, _| sheet.lines.iter().position(|l| l.word == k));
        Ok(crate::desk::Desk { kind: sheet.kind, lines })
    }
    /// Whether the token `n` ahead can begin what a word takes.
    fn takes(&self, n: usize, takes: crate::desk::Takes) -> bool {
        use crate::desk::Takes;
        let t = self.ahead(n);
        match takes {
            Takes::Nothing => true,
            Takes::Text | Takes::Texts | Takes::Code | Takes::Print => t.kind == T::String,
            Takes::Said | Takes::Forms => t.kind == T::Name && crate::desk::LANGUAGES.contains(&t.text.as_str()),
            Takes::Name | Takes::OneOf(_) => matches!(t.kind, T::Name | T::Quoted),
            Takes::Day => t.kind == T::Date,
            Takes::Integer => t.kind == T::Number,
        }
    }
    fn taken(&mut self, word: &str, takes: crate::desk::Takes) -> Read<Value> {
        use crate::desk::Takes;
        let full = |p: &mut Self| {
            let at = p.token().clone();
            let s = p.string(&format!("the text of {word}"))?;
            if s.trim().is_empty() { Self::fail_at("E103", format!("{word} is empty"), &at) } else { Ok(Value::from(s)) }
        };
        Ok(match takes {
            Takes::Nothing => true.into(),
            Takes::Text | Takes::Code => full(self)?,
            Takes::Texts => self.list(full)?.into(),
            Takes::Said => serde_json::json!(self.in_languages(word)?),
            Takes::Forms => {
                let mut out = serde_json::Map::new();
                while self.is_language() {
                    let language = self.next().text;
                    if out.contains_key(&language) {
                        return self.fail("E204", format!("{language} is said twice: separate its forms with commas"));
                    }
                    out.insert(language, self.list(full)?.into());
                }
                if out.is_empty() {
                    return self.fail("E002", format!("expected a language and a text after {word}, found {}", self.seen()));
                }
                out.into()
            }
            Takes::Name => self.name(word)?.into(),
            Takes::Day => self.day()?.into(),
            Takes::Print => self.print("the print")?.into(),
            Takes::Integer => self.integer(word)?.into(),
            Takes::OneOf(list) => {
                let at = self.token().clone();
                let s = self.name(word)?;
                if !list.contains(&s.as_str()) {
                    return Self::fail_at("E002", format!("{word} is {}, not {s}", list.join(", ")), &at);
                }
                s.into()
            }
        })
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
        if let Some(sql) = self.string_after("sql", "the preparation")? {
            if sql.trim().is_empty() {
                return self.fail("E103", "sql cannot be empty");
            }
            l.sql = Some(sql);
        }
        Ok(l)
    }
    fn external(&mut self) -> Read<Source> {
        self.need("kind")?;
        let kind = self.name("what keeps the rows, as bigquery")?;
        self.need("address")?;
        let at = self.token().clone();
        let address = self.string("where the rows are")?;
        if address.trim().is_empty() {
            return Self::fail_at("E103", "a source says its address", &at);
        }
        Ok(Source { kind, address })
    }
    fn dataset(&mut self) -> Read<Dataset> {
        let origin = self.origin()?;
        if origin.source.is_none() {
            return self.fail("E103", "a dataset says its source: source \"National Statistics, …\"");
        }
        let storage = self.string_after("storage", "the storage format")?;
        if let Some(format) = &storage
            && !["parquet", "jsonl"].contains(&format.as_str())
        {
            return self.fail("E103", format!("storage is \"parquet\" or \"jsonl\", not {format:?}"));
        }
        let database = self.string_after("database", "the version of the database")?;
        let from = if self.word("from") { Some(self.name("a source")?) } else { None };
        self.need("rows")?;
        let rows = self.integer("how many rows")?;
        let sha256 = if self.word("sha256") { Some(self.print("the print of the file")?) } else { None };
        let rows_sha256 = if self.word("rows_sha256") { Some(self.print("the print of the rows")?) } else { None };
        if rows_sha256.is_none() {
            if from.is_some() {
                return self.fail("E103", "a dataset from a source gives the print of its rows: rows_sha256 \"…\"");
            }
            if sha256.is_none() {
                self.need("sha256")?;
            }
        }
        let (mut notes, mut controls, mut public) = (vec![], Vec::<Control>::new(), vec![]);
        let (mut made_by, mut reads, mut reach) = (None, Vec::<ReadFrom>::new(), None);
        let (mut sql, mut collection, mut rule, mut query) = (None, None, None, None);
        loop {
            if self.word("sql") {
                if sql.is_some() {
                    return self.fail("E204", "sql written twice in a dataset");
                }
                let text = self.string("the query")?;
                if text.trim().is_empty() {
                    return self.fail("E103", "sql cannot be empty");
                }
                sql = Some(text);
            } else if self.word("made_by") {
                if made_by.is_some() {
                    return self.fail("E204", "made_by written twice in a dataset");
                }
                made_by = Some(self.name("a script")?);
            } else if self.word("reads") {
                let name = self.string("the dataset or the file it was computed from")?;
                if reads.iter().any(|r| r.name == name) {
                    return self.fail("E204", format!("\"{name}\" is read twice"));
                }
                let print = if self.word("print") { Some(self.print("the print of what was read")?) } else { None };
                reads.push(ReadFrom { name, print });
            } else if self.is_word(0, "latest") || self.is_word(0, "fixed") {
                if reach.is_some() {
                    return self.fail("E204", "a dataset is latest or fixed, once");
                }
                reach = Some(if self.word("latest") {
                    Reach::Latest(self.name("the column of the period")?)
                } else {
                    self.next();
                    self.need("because")?;
                    Reach::Fixed(self.string("the reason")?)
                });
            } else if self.word("collection") {
                if collection.is_some() {
                    return self.fail("E204", "collection written twice in a dataset");
                }
                collection = Some(self.string("the collection")?);
            } else if self.word("rule") {
                if rule.is_some() {
                    return self.fail("E204", "rule written twice in a dataset");
                }
                rule = Some(self.string("the rule")?);
            } else if self.word("query") {
                if query.is_some() {
                    return self.fail("E204", "query written twice in a dataset");
                }
                let text = self.string("the query")?;
                if text.trim().is_empty() {
                    return self.fail("E103", "query cannot be empty");
                }
                query = Some(text);
            } else if self.word("note") {
                notes.push(self.string("the note")?);
            } else if self.is_word(0, "control") {
                let at = self.token().clone();
                let c = self.control()?;
                let kind = |c: &Control| match &c.states {
                    Published::Total { .. } => (false, None),
                    Published::Every { per, .. } => (true, per.clone()),
                };
                if controls.iter().any(|o| o.column == c.column && o.only == c.only && kind(o) == kind(&c)) {
                    return Self::fail_at("E204", format!("the control of {} is given twice", c.column), &at);
                }
                controls.push(c)
            } else if self.word("public") {
                public.push(self.public_source()?)
            } else {
                break;
            }
        }
        if database.is_some() && sql.is_none() && collection.is_none() && rule.is_none() && query.is_none() && made_by.is_none() {
            return self.fail(
                "E103",
                "a dataset of the database shows how it was extracted: \"sql\", \"query\", \"collection\", \"rule\", or \"made_by\"",
            );
        }
        Ok(Dataset {
            origin,
            storage,
            database,
            from,
            rows,
            sha256,
            rows_sha256,
            made_by,
            reads,
            reach,
            controls,
            public,
            notes,
            sql,
            collection,
            rule,
            query,
        })
    }
    /// Who published the data, in every language of the book.
    fn public_source(&mut self) -> Read<PublicSource> {
        let at = self.token().clone();
        self.need("institution")?;
        let institution = self.in_languages("the institution")?;
        self.need("survey")?;
        let survey = self.in_languages("the survey")?;
        if let Some(l) = crate::day::LANGUAGES.iter().find(|l| institution.contains_key(**l) != survey.contains_key(**l)) {
            return Self::fail_at("E301", format!("the institution and the survey do not both speak \"{l}\""), &at);
        }
        let covers = self.covers()?;
        let table = self.string_after("table", "the number of the table")?;
        Ok(PublicSource { institution, survey, covers, table })
    }
    /// What somebody else published of a column: its total, or a limit of every row.
    fn control(&mut self) -> Read<Control> {
        self.need("control")?;
        let every = self.word("every");
        if !every && !self.word("total") {
            return self.fail("E002", format!("expected \"total\" or \"every\", found {}", self.seen()));
        }
        let column = self.name("a column")?;
        let per = if every && self.mark("/") { Some(self.name("a column")?) } else { None };
        let only = self.filter_after("for")?;
        let states = if every { Published::Every { every: self.row_limits()?, per } } else { self.total()? };
        let origin = self.origin()?;
        if origin.source.is_none() {
            return self.fail("E103", "a control says who published it: source \"National Statistics, Census 2022\"");
        }
        Ok(Control { column, only, states, origin })
    }
    /// A number a control compares with, kept whole.
    fn whole_number(&mut self, what: &str) -> Read<Num> {
        let at = self.token().clone();
        let n = self.number(what)?;
        if Rat::parse_decimal(&at.text.replace('_', "")) != Rat::from_f64(n) {
            return Self::fail_at("E401", format!("{what} has more digits than a number keeps"), &at);
        }
        Ok(Num(n))
    }
    fn total(&mut self) -> Read<Published> {
        self.need("is")?;
        let is = self.whole_number("the total")?;
        if !self.word("within") {
            return Ok(Published::Total { is, within: None });
        }
        let at = self.token().clone();
        let value = self.whole_number("the tolerance")?;
        let percent = self.mark("%");
        if value.0 <= 0.0 || percent && value.0 >= 100.0 {
            return Self::fail_at("E205", "a tolerance is above 0, and below 100%", &at);
        }
        self.need_or("because", "E103", "Say why the data differ from the source: because \"…\"")?;
        let because = self.string("the reason")?;
        if because.trim().is_empty() {
            return self.fail("E103", "the reason of the tolerance is empty");
        }
        Ok(Published::Total { is, within: Some(Tolerance { value, percent, because }) })
    }
    fn row_limits(&mut self) -> Read<Bounds> {
        let at = self.token().clone();
        let mut limits = Bounds::default();
        while let Some(sign) = self.sign(0) {
            let t = self.next();
            let n = self.whole_number("the limit")?;
            if limits.slot(sign).replace(Operand::Number(n)).is_some() {
                return Self::fail_at("E204", format!("the limit \"{}\" is given twice", t.text), &t);
            }
            if !(self.is_word(0, "and") && self.sign(1).is_some()) {
                break;
            }
            self.next();
        }
        let value = |o: &Option<Operand>| if let Some(Operand::Number(n)) = o { Some(n.0) } else { None };
        let (low, high) = (value(&limits.gt).or(value(&limits.gte)), value(&limits.lt).or(value(&limits.lte)));
        if limits.given().next().is_none() {
            return self.fail("E103", format!("a control of every row says its limit: <= 200_000, found {}", self.seen()));
        }
        if low.zip(high).is_some_and(|(a, b)| a > b) {
            return Self::fail_at("E205", "no number is inside these limits", &at);
        }
        Ok(limits)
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
    /// `covers 2021 to 2022`, kept as "2021/2022".
    fn covers(&mut self) -> Read<String> {
        self.need("covers")?;
        let covers = self.date()?;
        Ok(if self.word("to") { format!("{covers}/{}", self.date()?) } else { covers })
    }
    fn period(&mut self) -> Read<Period> {
        let covers = self.covers()?;
        Ok(Period { covers, data_as_of: if self.word("data_as_of") { Some(self.date()?) } else { None }, name: self.labels()? })
    }
    fn joins(&mut self) -> Read<Vec<Join>> {
        let mut out = vec![];
        while self.word("join") {
            let table = self.string("the table to join")?;
            self.need("on")?;
            let on_left = self.name("a column of the left table")?;
            self.need_mark("=")?;
            let on_right = self.name("a column of the right table")?;
            let prefix = if self.word("prefix") { self.string("a column prefix")? } else { String::new() };
            out.push(Join { table, on_left, on_right, prefix });
        }
        Ok(out)
    }
    fn universe(&mut self) -> Read<Universe> {
        self.need("from")?;
        let (data, joins, only) = (self.string("the data")?, self.joins()?, self.filter_after("only")?);
        self.need("key")?;
        let key = self.name("a column")?;
        let label = if self.word("label") { Some(self.name("a column")?) } else { None };
        self.need("size")?;
        let mut u = Universe {
            data,
            joins,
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
    fn derived_part(&mut self) -> Read<DerivedPart> {
        let scalar = self.scalar()?;
        let over = if self.word("over") {
            let n = self.integer("the window size")?;
            if n == 0 || n > crate::rules::MAX_WINDOW {
                return self.fail("E401", format!("a window covers between 1 and {} periods", crate::rules::MAX_WINDOW));
            }
            Some((n, self.name("a column")?))
        } else {
            None
        };
        Ok(DerivedPart { scalar, over })
    }
    /// `"R$/hab." pt "reais por habitante" en "reais per person"`: the unit, and how each language says it.
    fn unit_said(&mut self) -> Read<(String, Names)> {
        let unit = self.string("the unit")?;
        Ok((unit, if self.is_language() { self.in_languages("the unit")? } else { Names::new() }))
    }
    fn measure(&mut self) -> Read<Measure> {
        if self.word("is") {
            let left = self.derived_part()?;
            let op = if self.word("share_of") {
                DerivedOp::ShareOf
            } else if self.mark("/") {
                DerivedOp::Ratio
            } else if self.mark("-") {
                DerivedOp::Minus
            } else if self.mark("+") {
                DerivedOp::Plus
            } else {
                return self.fail("E002", format!("expected \"share_of\", \"/\", \"+\" or \"-\", found {}", self.seen()));
            };
            let right = self.derived_part()?;
            self.need("unit")?;
            let (unit, unit_names) = self.unit_said()?;
            let base = self.string_after("base", "the base")?;
            let period = self
                .vocabulary
                .measures
                .get(&left.scalar.measure)
                .map(|m| m.period.clone())
                .unwrap_or_else(|| When::Named(String::new()));
            let name = self.labels()?;
            return Ok(Measure {
                data: String::new(),
                joins: vec![],
                only: None,
                column: None,
                ratio: None,
                sum: None,
                rows: false,
                leader: None,
                derived: Some(Derived { left, op, right }),
                unit,
                unit_names,
                base,
                period,
                rounded: None,
                absent: None,
                partial: None,
                name,
            });
        }
        self.need("from")?;
        let data = self.string("the data")?;
        let joins = self.joins()?;
        let mut m = Measure {
            data,
            joins,
            only: self.filter_after("only")?,
            column: None,
            ratio: None,
            sum: None,
            rows: false,
            leader: None,
            derived: None,
            unit: String::new(),
            unit_names: Names::new(),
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
        (m.unit, m.unit_names) = self.unit_said()?;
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
        let mut t = Term { conditions: self.condition_top()?, name: self.labels()?, wording: IndexMap::new(), computed_in: None };
        fn term_ok(c: &Condition) -> bool {
            match c {
                Condition::Measured(_) | Condition::Row { .. } => true,
                Condition::And { and } => and.iter().all(term_ok),
                Condition::Or { or } => or.iter().all(term_ok),
                _ => false,
            }
        }
        if !t.conditions.iter().all(term_ok) {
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

    fn section(&mut self) -> Read<Section> {
        let role = if self.word("as") {
            let at = self.token().clone();
            let word = self.name("what the section is")?;
            match Role::ALL.iter().find(|(w, _)| *w == word) {
                Some((_, role)) => Some(*role),
                None => {
                    return Self::fail_at(
                        "E002",
                        format!("a section is a chapter, or as presentation, as method or as appendix, not \"{word}\""),
                        &at,
                    );
                }
            }
        } else {
            None
        };
        let titles = if self.is_word(0, "contains") { Names::new() } else { self.in_languages("the title of the section")? };
        let at = self.token().clone();
        let question = if self.word("question") { self.in_languages("the question of the section")? } else { Names::new() };
        for (lang, words) in &question {
            if let (_, Some(num)) = Self::scan_prose(words, &self.vocabulary.named) {
                let why = format!("loose number \"{num}\" in the question of the section, in {lang}, has no backing statement");
                return Self::fail_at("E305", why, &at);
            }
        }
        if let Some(lang) = titles.keys().find(|l| !question.is_empty() && !question.contains_key(*l)) {
            return Self::fail_at("E301", format!("the question of the section is missing in \"{lang}\""), &at);
        }
        self.need("contains")?;
        let contains = self.list(|p| p.name("a passage"))?;
        Ok(Section { role, titles, question, contains })
    }
    fn part(&mut self) -> Read<Part> {
        let titles = self.in_languages("the title of the part")?;
        self.need("contains")?;
        Ok(Part { titles, contains: self.list(|p| p.name("a section"))? })
    }
    /// What a book says of itself, a line each, in any order.
    fn front(&mut self) -> Read<Front> {
        let mut f = Front::default();
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let mut again = false;
            let mut one = |slot: &mut Names, words: Names| again |= !std::mem::replace(slot, words).is_empty();
            match word {
                "title" => one(&mut f.title, self.in_languages("the title of the book")?),
                "subtitle" => one(&mut f.subtitle, self.in_languages("the subtitle")?),
                "edition" => one(&mut f.edition, self.in_languages("the edition")?),
                "license" => one(&mut f.license, self.in_languages("the license")?),
                "hook" => one(&mut f.hook, self.told("the hook")?),
                "blurb" => one(&mut f.blurb, self.told("the blurb")?),
                "cover" => one(&mut f.cover, self.told("the words of the cover")?),
                "cover_alt" => one(&mut f.cover_alt, self.told("what the cover shows")?),
                "audience" => one(&mut f.audience, self.told("the audience")?),
                "fact" => {
                    let value = self.told("the fact")?;
                    if let Some(lang) = value
                        .iter()
                        .find(|(_, w)| crate::slot::slots(w).next().is_none() && !crate::bound::any(w))
                        .map(|(l, _)| l)
                    {
                        let why = format!("a fact shows a claim, and in \"{lang}\" it has none: fact en \"{{cities}}\"");
                        return Self::fail_at("E103", why, &at);
                    }
                    self.need_or("label", "E103", "Say what the fact is: label en \"cities\"")?;
                    f.facts.push(FrontFact { value, label: self.told("the label of a fact")? })
                }
                "cover_art" => {
                    let path = self.string("the cover art path")?;
                    if path.trim().is_empty() {
                        return Self::fail_at("E003", "cover_art cannot be empty", &at);
                    }
                    again = f.cover_art.replace(path).is_some();
                }
                "kind" => {
                    let kind = self.string("the book kind")?;
                    if !BOOK_KINDS.contains(&kind.as_str()) {
                        return Self::fail_at(
                            "E601",
                            format!("unknown book kind \"{kind}\" (expected {})", BOOK_KINDS.join(", ")),
                            &at,
                        );
                    }
                    again = f.kind.replace(kind).is_some();
                }
                "outputs" => {
                    let items = self.list(|p| p.string("an output format"))?;
                    for item in &items {
                        if !BOOK_OUTPUTS.contains(&item.as_str()) {
                            return Self::fail_at(
                                "E601",
                                format!("unknown book output \"{item}\" (expected {})", BOOK_OUTPUTS.join(", ")),
                                &at,
                            );
                        }
                    }
                    if items.iter().enumerate().any(|(i, x)| items[..i].contains(x)) || !f.outputs.is_empty() {
                        again = true;
                    } else {
                        f.outputs = items;
                    }
                }
                "series" => {
                    one(&mut f.series, self.in_languages("the series")?);
                    if self.word("volume") {
                        f.volume = Some(self.integer("its place in the series")?)
                    }
                }
                "author" => f.authors.push(self.in_languages("the author")?),
                "colophon" => f.colophon.push(self.in_languages("the colophon")?),
                "highlight" => f.highlights.push(self.told("the highlight")?),
                "credit" => {
                    let role = self.in_languages("what they did")?;
                    self.need_or("names", "E103", "Say who did it: names \"Ana\", \"Rui\"")?;
                    f.credits.push(Credit { role, names: self.list(|p| p.string("a name"))? })
                }
                "published" => again = f.published.replace(self.day()?).is_some(),
                "publisher" => again = f.publisher.replace(self.string("the publisher")?).is_some(),
                "isbn" => again = f.isbn.replace(self.string("the ISBN")?).is_some(),
                "format" => {
                    let fmt = self.string("the trim size")?;
                    let valid = fmt
                        .split_once('x')
                        .is_some_and(|(w, h)| w.parse::<u32>().is_ok_and(|n| n > 0) && h.parse::<u32>().is_ok_and(|n| n > 0));
                    if !valid {
                        return Self::fail_at(
                            "E601",
                            format!("book format \"{fmt}\" must be WIDTHxHEIGHT (e.g. \"13x21\")"),
                            &at,
                        );
                    }
                    again = f.format.replace(fmt).is_some();
                }
                "style" => again = f.style.replace(self.string("the style")?).is_some(),
                "accent" => again = f.accent.replace(self.string("a colour")?).is_some(),
                _ => {
                    let why = format!(
                        "a book says its title, subtitle, author, publisher, series, edition, published, isbn, license, credit, colophon, hook, blurb, highlight, fact, audience, cover, cover_alt, cover_art, kind, outputs, format, style or accent, not \"{word}\""
                    );
                    return Self::fail_at("E002", why, &at);
                }
            }
            if again {
                return Self::fail_at("E204", format!("the {word} of the book is given twice"), &at);
            }
        }
        if !f.is_empty() && f.title.is_empty() {
            return self.fail("E103", "a book that says who made it says its title: title en \"…\"");
        }
        for (what, words) in f.said() {
            if let Some(l) = f.title.keys().find(|l| !words.contains_key(*l)) {
                return self.fail("E301", format!("the {what} of the book is missing in \"{l}\""));
            }
        }
        Ok(f)
    }
    /// Words for the reader with no loose number in them.
    fn told(&mut self, what: &str) -> Read<Names> {
        let at = self.token().clone();
        let words = self.in_languages(what)?;
        for (lang, text) in &words {
            if let (_, Some(num)) = Self::scan_prose(text, &self.vocabulary.named) {
                let why = format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement");
                return Self::fail_at("E305", why, &at);
            }
        }
        Ok(words)
    }
    fn figure(&mut self) -> Read<Figure> {
        self.need("shows")?;
        let at_first = self.token().clone();
        let scalar = self.scalar()?;
        let mut others = vec![];
        while self.word("and") {
            others.push(self.scalar()?);
        }
        self.need("by")?;
        let by = self.name("a column")?;
        let over = if self.word("over") { Some(self.name("a column")?) } else { None };
        let (from, to) = if self.word("from") {
            let a = self.cell()?;
            self.need("to")?;
            let b = self.cell()?;
            (Some(a), Some(b))
        } else {
            (None, None)
        };
        let at = self.token().clone();
        let drawn = if self.word("as") {
            let how = self.name("a figure form")?;
            Some(match how.as_str() {
                "line" => Drawn::Line,
                "area" => Drawn::Area,
                "stacked_bars" => Drawn::StackedBars { normalized: self.word("normalized") },
                "diverging" => Drawn::Diverging,
                "slope" => Drawn::Slope,
                "box" => Drawn::Box,
                "waffle" => {
                    let columns = if self.word("columns") {
                        let col_at = self.token().clone();
                        let n = self.integer("how many columns")?;
                        if n == 0 || n > 100 {
                            return Self::fail_at("E401", "waffle columns must be between 1 and 100", &col_at);
                        }
                        Some(n as u32)
                    } else {
                        None
                    };
                    Drawn::Waffle { columns }
                }
                "treemap" => Drawn::Treemap,
                "map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "map name cannot be empty", &at);
                    }
                    Drawn::Map(name)
                }
                "symbol_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "symbol_map name cannot be empty", &at);
                    }
                    Drawn::SymbolMap(name)
                }
                "race" => Drawn::Race,
                "beeswarm" => Drawn::Beeswarm,
                "histogram" => {
                    let bins = if self.word("bins") {
                        let b_at = self.token().clone();
                        let n = self.integer("how many bins")?;
                        if n == 0 || n > 200 {
                            return Self::fail_at("E401", "histogram bins must be between 1 and 200", &b_at);
                        }
                        Some(n as u32)
                    } else {
                        None
                    };
                    Drawn::Histogram { bins }
                }
                "dot_plot" => Drawn::DotPlot,
                "donut" => Drawn::Donut,
                "pie" => Drawn::Pie,
                "marimekko" => Drawn::Marimekko,
                "sankey" => Drawn::Sankey,
                "bubble_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "bubble_map name cannot be empty", &at);
                    }
                    Drawn::BubbleMap(name)
                }
                "spike_map" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "spike_map name cannot be empty", &at);
                    }
                    Drawn::SpikeMap(name)
                }
                "horizon" => Drawn::Horizon,
                "calendar_heatmap" => Drawn::CalendarHeatmap,
                "scatter" => Drawn::Scatter,
                "difference" => Drawn::Difference,
                "ridgeline" => Drawn::Ridgeline,
                "pyramid" => Drawn::Pyramid,
                "pack" => Drawn::Pack,
                "partition" => Drawn::Partition,
                "parallel_sets" => Drawn::ParallelSets,
                "cartogram" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "cartogram name cannot be empty", &at);
                    }
                    Drawn::Cartogram(name)
                }
                "hexbin" => Drawn::Hexbin,
                "choropleth" => {
                    let name = self.string("the name of the map")?;
                    if name.trim().is_empty() {
                        return Self::fail_at("E003", "choropleth name cannot be empty", &at);
                    }
                    Drawn::Choropleth(name)
                }
                _ => {
                    return Self::fail_at("E002", format!("unknown figure drawing form \"{how}\""), &at);
                }
            })
        } else {
            None
        };
        let mut classes: Vec<Num> = vec![];
        let classes_at = self.token().clone();
        if self.word("classes") {
            if !matches!(drawn, Some(Drawn::Map(_) | Drawn::Choropleth(_))) {
                return Self::fail_at(
                    "E002",
                    "classes colour a map: write them after as choropleth \"…\" or as map \"…\"",
                    &classes_at,
                );
            }
            classes = self.list(|p| p.number("where a class ends").map(Num))?;
            if classes.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Self::fail_at("E003", "the limits of the classes increase: classes 10, 20, 50", &classes_at);
            }
        }
        if drawn == Some(Drawn::Slope) {
            if over.is_none() || from.is_none() || to.is_none() {
                return Self::fail_at(
                    "E002",
                    "a slope figure compares two points: write \"by <col> over <period> from <a> to <b> as slope\"",
                    &at,
                );
            }
        } else if drawn == Some(Drawn::Race) {
            if over.is_none() {
                return Self::fail_at(
                    "E002",
                    "a race figure animates over a period column: write \"by <col> over <period> as race\"",
                    &at,
                );
            }
        } else if drawn.is_some() && over.is_some() && !matches!(drawn, Some(Drawn::Horizon | Drawn::Difference)) {
            return Self::fail_at(
                "E002",
                "a figure over a column is a line, area, slope, race, horizon or difference: it takes no other \"as\"",
                &at,
            );
        }
        let requires_multi = drawn.as_ref().is_some_and(Drawn::multi_measure);
        let allows_multi = drawn.as_ref().is_some_and(Drawn::allows_multi_measure);
        if requires_multi && others.is_empty() {
            let why = "this figure form compares multiple measures: write `figure shows a and b by <col> as <form>`";
            return Self::fail_at("E002", why, &at_first);
        }
        if !others.is_empty() && !allows_multi {
            let why = "multiple measures (`a and b`) require `as line`, `as area`, `as stacked_bars`, `as marimekko`, `as difference`, `as pyramid` or `as scatter`";
            return Self::fail_at("E002", why, &at_first);
        }
        if !others.is_empty() && over.is_some() {
            return Self::fail_at("E002", "a figure with multiple measures (`a and b`) cannot also declare `over`", &at_first);
        }
        for (i, other) in others.iter().enumerate() {
            if *other == scalar || others[..i].contains(other) {
                return Self::fail_at("E204", format!("\"{}\" is shown twice", other.measure), &at_first);
            }
            let unit = |s: &Scalar| self.vocabulary.measures.get(&s.measure).map(|m| (m.unit.clone(), m.base.clone()));
            if unit(other) != unit(&scalar) {
                let why =
                    format!("\"{}\" and \"{}\" are not in one unit: they are no parts of a whole", scalar.measure, other.measure);
                return Self::fail_at("E201", why, &at_first);
            }
        }
        let titles = if self.is_language() { self.in_languages("the title of the figure")? } else { Names::new() };
        let (mut highlight, mut words, mut says, mut note) = (vec![], IndexMap::new(), IndexMap::new(), Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("highlight") {
                if !highlight.is_empty() {
                    return Self::fail_at("E204", "a figure has one highlight list", &at);
                }
                let list = self.list(|p| p.string("an entity to highlight"))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("\"{twice}\" is highlighted twice"), &at);
                }
                highlight = list;
            } else if self.word("words") {
                let column = self.name("a column")?;
                if column != by && over.as_ref() != Some(&column) {
                    return Self::fail_at("E203", format!("the figure is not by \"{column}\" nor over it"), &at);
                }
                if words.insert(column.clone(), self.in_languages("the name of the column")?).is_some() {
                    return Self::fail_at("E204", format!("\"{column}\" is named twice"), &at);
                }
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a figure has one note", &at);
                }
                note = self.in_languages("the note of the figure")?;
            } else {
                return self
                    .fail("E002", format!("inside a figure, expected highlight, words, says or note, found {}", self.seen()));
            }
        }
        Ok(Figure { scalar, others, drawn, by, over, from, to, classes, titles, highlight, words, says, note })
    }
    fn panel(&mut self) -> Read<Panel> {
        let titles = self.in_languages("the title of the panel")?;
        let mut shows = IndexMap::new();
        let mut note = Names::new();
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("shows") {
                let id_at = self.token().clone();
                let id = self.name("the id of a statement")?;
                if shows.insert(id.clone(), self.in_languages("what the number is")?).is_some() {
                    return Self::fail_at("E204", format!("{id} is shown twice"), &id_at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a panel has one note", &at);
                }
                note = self.in_languages("the note of the panel")?;
            } else {
                return self.fail("E002", format!("inside a panel, expected shows or note, found {}", self.seen()));
            }
        }
        if shows.is_empty() {
            return self.fail("E103", "a panel shows no number: write \"shows <id of a statement>\" and its words");
        }
        Ok(Panel { titles, shows, note })
    }
    fn promise(&mut self) -> Read<Promise> {
        let mut p = Promise::default();
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let again = match word {
                "norm" => !std::mem::replace(&mut p.norm, self.in_languages("the norm")?).is_empty(),
                "text" => !std::mem::replace(&mut p.text, self.in_languages("the text of the promise")?).is_empty(),
                "scope" => !std::mem::replace(&mut p.scope, self.in_languages("the scope of the promise")?).is_empty(),
                "urn" => p.urn.replace(self.string("the URN")?).is_some(),
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!("inside a promise, expected norm, text, scope or urn, found \"{word}\""),
                        &at,
                    );
                }
            };
            if again {
                return Self::fail_at("E204", format!("the {word} of a promise is given twice"), &at);
            }
        }
        if p.norm.is_empty() || p.text.is_empty() || p.scope.is_empty() {
            return self.fail("E103", "a promise needs norm, text and scope");
        }
        Ok(p)
    }
    fn editorial_verdict(&mut self) -> Read<EditorialVerdict> {
        let (mut statement, mut of, mut state, mut detail, mut rule, mut delta) =
            (Names::new(), None, None, Names::new(), Names::new(), None);
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let again = match word {
                "statement" => !std::mem::replace(&mut statement, self.in_languages("the statement being judged")?).is_empty(),
                "of" => of.replace(self.name("the id of a statement")?).is_some(),
                "state" => {
                    let st_at = self.token().clone();
                    let raw = self.name("proved, refuted, pending or not_disclosed")?;
                    let parsed = VerdictState::ALL.iter().find(|(w, _)| *w == raw).map(|(_, s)| *s).ok_or_else(|| Problem {
                        code: "E002",
                        message: format!("a verdict state is proved, refuted, pending or not_disclosed, not \"{raw}\""),
                        line: st_at.line,
                        column: st_at.column,
                    })?;
                    state.replace(parsed).is_some()
                }
                "detail" => !std::mem::replace(&mut detail, self.in_languages("the detail of the verdict")?).is_empty(),
                "rule" => !std::mem::replace(&mut rule, self.in_languages("the rule of the verdict")?).is_empty(),
                "delta" => delta.replace(self.name("the id of a delta statement")?).is_some(),
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!("inside a verdict, expected statement, of, state, detail, rule or delta, found \"{word}\""),
                        &at,
                    );
                }
            };
            if again {
                return Self::fail_at("E204", format!("the {word} of a verdict is given twice"), &at);
            }
        }
        let (Some(of), Some(state)) = (of, state) else {
            return self
                .fail("E103", "a verdict needs statement, of <id> and state (proved | refuted | pending | not_disclosed)");
        };
        if statement.is_empty() {
            return self.fail("E103", "a verdict needs its statement");
        }
        Ok(EditorialVerdict { statement, of, state, detail, rule, delta })
    }
    fn limits(&mut self) -> Read<Limits> {
        let steps = if self.word("as") {
            self.need_or("steps", "E002", "limits takes \"as steps\" or no form")?;
            true
        } else {
            false
        };
        let titles = self.in_languages("the title of the limits")?;
        let (mut badge, mut items) = (Names::new(), vec![]);
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("badge") {
                if !badge.is_empty() {
                    return Self::fail_at("E204", "limits has one badge", &at);
                }
                badge = self.in_languages("the badge of the limits")?;
            } else if self.word("item") {
                let claim = self.in_languages("what cannot be claimed")?;
                self.need_or("because", "E103", "each limit item needs \"because\" and its reason")?;
                let reason = self.in_languages("why it cannot be claimed")?;
                let cue = if self.word("cue") { self.in_languages("the cue word")? } else { Names::new() };
                items.push(LimitItem { claim, reason, cue });
            } else {
                return self.fail("E002", format!("inside limits, expected badge or item, found {}", self.seen()));
            }
        }
        if items.is_empty() {
            return self.fail("E103", "limits needs at least one item");
        }
        Ok(Limits { titles, badge, steps, items })
    }
    fn table_order(&mut self) -> Read<TableOrder> {
        self.need_or("by", "E101", "Say what orders the rows: \"order by <measure> [asc | desc]\"")?;
        let by = self.scalar()?;
        let asc = if self.word("asc") {
            true
        } else {
            let _ = self.word("desc");
            false
        };
        Ok(TableOrder { by, asc })
    }
    fn is_language(&self) -> bool {
        self.token().kind == T::Name && crate::day::LANGUAGES.contains(&self.token().text.as_str())
    }
    /// `pt "…" en "…"`: the words of one thing, in each language.
    fn version(&mut self) -> Read<String> {
        let at = self.token().clone();
        let v = self.string("a version, as \"1.0.0\"")?;
        if crate::pack::version(&v).is_none() {
            return Self::fail_at("E003", format!("\"{v}\" is not a version: it is three numbers, as \"1.0.0\""), &at);
        }
        Ok(v)
    }
    fn in_languages(&mut self, what: &str) -> Read<Names> {
        let mut out = Names::new();
        while self.is_language() {
            let at = self.next();
            if out.insert(at.text.clone(), self.string(what)?).is_some() {
                return Self::fail_at("E204", format!("language \"{}\" is given twice", at.text), &at);
            }
        }
        if out.is_empty() {
            return self.fail("E103", format!("{what} is missing: a language and its words, found {}", self.seen()));
        }
        Ok(out)
    }
    fn table(&mut self) -> Read<Table> {
        self.need_or("of", "E101", "Say what the rows are: \"table of all cities\", \"table of top 10 cities by loans\"")?;
        if self.is_word(0, "claims") || self.is_word(0, "words") {
            return self.written_table();
        }
        let mut top = None;
        if self.is_word(0, "top") || self.is_word(0, "bottom") {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            top = Some((n, bottom));
        } else {
            self.need("all")?;
        }
        let Set { over, scope, except, subset } = self.set()?;
        let top = match top {
            Some((n, bottom)) => {
                self.need_or("by", "E101", "Say what puts them first: \"of top 10 cities by population\"")?;
                Some(Top { n, by: self.scalar()?, bottom })
            }
            None => None,
        };
        let order_at = self.token().clone();
        let order = if self.word("order") {
            if top.is_some() {
                return Self::fail_at("E002", "top/bottom tables are already ordered by their measure", &order_at);
            }
            Some(self.table_order()?)
        } else {
            None
        };
        let at = self.token().clone();
        let (mut lookup, mut ranking) = (None, false);
        if self.word("as") {
            if self.word("lookup") {
                if top.is_some() {
                    return Self::fail_at("E002", "a lookup has every row: write \"table of all … as lookup\"", &at);
                }
                lookup = Some(self.lookup_first(&over, scope.as_ref())?);
            } else if self.word("ranking") {
                ranking = true;
            } else {
                return Self::fail_at("E002", "A table is drawn whole, \"as lookup\", or \"as ranking\"", &at);
            }
        }
        let titles = self.in_languages("the title of the table")?;
        let (mut columns, mut highlight, mut total, mut says, mut note) =
            (vec![], vec![], Names::new(), IndexMap::new(), Names::new());
        let mut totals = vec![];
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("column") {
                let shows = Shown::Measure(self.scalar()?);
                let decimals = self.decimals()?;
                columns.push(TableColumn {
                    shows,
                    decimals,
                    beside: None,
                    titles: self.in_languages("the title of the column")?,
                });
            } else if self.word("words") {
                let shows = Shown::Words(self.name("a column")?);
                columns.push(TableColumn {
                    shows,
                    decimals: None,
                    beside: None,
                    titles: self.in_languages("the title of the column")?,
                });
            } else if self.word("highlight") {
                if !highlight.is_empty() {
                    return Self::fail_at("E204", "a table has one highlight list", &at);
                }
                let list = self.list(|p| p.entity(&over, scope.as_ref()))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("{} is highlighted twice", text(twice)), &at);
                }
                highlight = list;
            } else if self.word("with") {
                self.need_or("total", "E002", "expected \"with total\" followed by its label in each language")?;
                if self.word("of") {
                    self.need("all")?;
                    let of = self.token().clone();
                    let Set { over: other, scope, except, subset } = self.set()?;
                    if other != over {
                        let why = format!("the rows of the table are {over}, and this total is of {other}");
                        return Self::fail_at("E209", why, &of);
                    }
                    let titles = self.in_languages("the label of the total row")?;
                    totals.push(TableTotal { scope, except, subset, titles });
                    continue;
                }
                if !total.is_empty() {
                    return Self::fail_at("E204", "a table has one total row", &at);
                }
                total = self.in_languages("the label of the total row")?;
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a table has one note", &at);
                }
                note = self.in_languages("the note of the table")?;
            } else {
                return self.fail(
                    "E002",
                    format!("inside a table, expected column, words, highlight, with, says or note, found {}", self.seen()),
                );
            }
        }
        if columns.is_empty() {
            return self.fail("E103", "a table has no column: write \"column <measure>\" or \"words <column>\"");
        }
        Ok(Table {
            titles,
            over,
            scope,
            except,
            subset,
            top,
            order,
            lookup,
            ranking,
            highlight,
            total,
            totals,
            columns,
            written: None,
            says,
            note,
        })
    }
    /// `pt "1995" en "1995" pt "2026" en "2026"`: things side by side, a language said again begins the next.
    fn side_by_side(&mut self, what: &str) -> Read<Vec<Names>> {
        let mut out = vec![Names::new()];
        while self.is_language() {
            let language = self.next().text;
            if out.last().is_some_and(|n| n.contains_key(&language)) {
                out.push(Names::new());
            }
            let words = self.string(what)?;
            if let Some(last) = out.last_mut() {
                last.insert(language, words);
            }
        }
        if out[0].is_empty() {
            return self.fail("E103", format!("{what} is missing: a language and its words, found {}", self.seen()));
        }
        Ok(out)
    }
    /// `table of claims` and `table of words`: the rows are written, and have a cell for each column.
    fn written_table(&mut self) -> Read<Table> {
        let words = self.next().text == "words";
        let titles = self.in_languages("the title of the table")?;
        let (mut labels, mut columns, mut rows, mut note) = (Names::new(), vec![], vec![], Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("labels") {
                if !labels.is_empty() {
                    return Self::fail_at("E204", "a table has one head over the titles of its rows", &at);
                }
                labels = self.in_languages("the head over the titles of the rows")?;
            } else if self.word("columns") {
                if !columns.is_empty() {
                    return Self::fail_at("E204", "a table has one line of columns", &at);
                }
                columns = self.side_by_side("the title of a column")?;
            } else if self.word("row") {
                if columns.is_empty() {
                    return Self::fail_at(
                        "E103",
                        "the columns come before the rows: write \"columns\" and the title of each",
                        &at,
                    );
                }
                let titles = self.in_languages("the title of the row")?;
                let cells: Vec<WrittenCell> = if words {
                    self.need_or("says", "E002", "a row of a table of words \"says\" the words of each column")?;
                    self.side_by_side("the words of a cell")?.into_iter().map(WrittenCell::Said).collect()
                } else {
                    self.need_or("shows", "E002", "a row of a table of claims \"shows\" a claim for each column")?;
                    let mut ids = vec![];
                    while ids.len() < columns.len()
                        && self.token().kind != T::End
                        && !self.is_word(0, "row")
                        && !self.is_word(0, "note")
                    {
                        ids.push(WrittenCell::Claim(self.name("the id of a statement")?));
                    }
                    ids
                };
                if cells.len() != columns.len() {
                    let why = format!("this row has {} cells and the table has {} columns", cells.len(), columns.len());
                    return Self::fail_at("E103", why, &at);
                }
                rows.push(WrittenRow { titles, cells });
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a table has one note", &at);
                }
                note = self.in_languages("the note of the table")?;
            } else {
                let of = if words { "words" } else { "claims" };
                return self.fail(
                    "E002",
                    format!("inside a table of {of}, expected labels, columns, row or note, found {}", self.seen()),
                );
            }
        }
        if rows.is_empty() {
            return self.fail("E103", "a table has no row: write \"columns\" and then a \"row\" for each line");
        }
        Ok(Table {
            titles,
            over: String::new(),
            scope: None,
            except: vec![],
            subset: vec![],
            top: None,
            order: None,
            lookup: None,
            ranking: false,
            highlight: vec![],
            total: Names::new(),
            totals: vec![],
            columns: vec![],
            written: Some(Written { words, labels, columns, rows }),
            says: IndexMap::new(),
            note,
        })
    }
    /// `first "Alfa", "Beta"`: the rows the reader is offered before asking for one.
    fn lookup_first(&mut self, over: &str, scope: Option<&Filter>) -> Read<Vec<Value>> {
        if !self.word("first") {
            return Ok(vec![]);
        }
        let at = self.token().clone();
        let first = self.list(|p| p.entity(over, scope))?;
        match first.iter().enumerate().find(|(i, x)| first[..*i].contains(x)) {
            Some((_, twice)) => Self::fail_at("E204", format!("{} comes first twice", text(twice)), &at),
            None => Ok(first),
        }
    }
    /// `dossier of all cities [order by ...]`: parametric profile template instantiated for every entity of a universe.
    fn dossier(&mut self) -> Read<Dossier> {
        self.need_or("of", "E101", "Say what the profiles are of: \"dossier of all cities\"")?;
        let mut top = None;
        if self.is_word(0, "top") || self.is_word(0, "bottom") {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            top = Some((n, bottom));
        } else {
            self.need("all")?;
        }
        let Set { over, scope, except, subset } = self.set()?;
        let top = match top {
            Some((n, bottom)) => {
                self.need_or("by", "E101", "Say what puts them first: \"dossier of top 10 cities by loans\"")?;
                Some(Top { n, by: self.scalar()?, bottom })
            }
            None => None,
        };
        let order_at = self.token().clone();
        let order = if self.word("order") {
            if top.is_some() {
                return Self::fail_at("E002", "top/bottom dossiers are already ordered by their measure", &order_at);
            }
            Some(self.table_order()?)
        } else {
            None
        };
        let titles = self.in_languages("the title of the dossier")?;
        let (mut first, mut fields, mut figures, mut says, mut note) = (vec![], vec![], vec![], IndexMap::new(), Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("first") {
                if !first.is_empty() {
                    return Self::fail_at("E204", "a dossier has one first list", &at);
                }
                let list = self.list(|p| p.entity(&over, scope.as_ref()))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("{} comes first twice", text(twice)), &at);
                }
                first = list;
            } else if self.word("field") {
                let shows = Shown::Measure(self.scalar()?);
                let decimals = self.decimals()?;
                let beside = if self.word("beside") {
                    self.need_or("median", "E101", "Say what is beside each value: \"beside median\"")?;
                    Some(Beside::Median)
                } else {
                    None
                };
                fields.push(TableColumn { shows, decimals, beside, titles: self.in_languages("the title of the field")? });
            } else if self.word("words") {
                let shows = Shown::Words(self.name("a column")?);
                fields.push(TableColumn {
                    shows,
                    decimals: None,
                    beside: None,
                    titles: self.in_languages("the title of the field")?,
                });
            } else if self.word("figure") {
                // Collect tokens of this nested figure until the next dossier clause at column <= at.column.
                let mut sub_tokens = vec![];
                while self.token().kind != T::End && (sub_tokens.is_empty() || self.token().column > at.column) {
                    sub_tokens.push(self.next());
                }
                let last = sub_tokens.last().unwrap_or(&at);
                sub_tokens.push(Token {
                    kind: T::End,
                    text: String::new(),
                    line: last.line,
                    column: last.column + last.width,
                    width: 0,
                });
                let mut sub = Parser {
                    asking: false,
                    list: sub_tokens,
                    at: 0,
                    vocabulary: self.vocabulary,
                    rows: self.rows,
                    unread: self.unread,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                let fig = sub.figure()?;
                if sub.token().kind != T::End {
                    return sub.fail("E002", format!("unexpected {}", sub.seen()));
                }
                figures.push(fig);
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a dossier has one note", &at);
                }
                note = self.in_languages("the note of the dossier")?;
            } else {
                return self.fail(
                    "E002",
                    format!("inside a dossier, expected first, field, words, figure, says or note, found {}", self.seen()),
                );
            }
        }
        if fields.is_empty() && figures.is_empty() {
            return self.fail("E103", "a dossier needs at least one field, words column or figure");
        }
        Ok(Dossier { titles, over, scope, except, subset, top, order, first, fields, figures, says, note })
    }
    fn psefo(&mut self) -> Read<Passage> {
        // Sub-blocks inside a psefo passage start at column 3 (2-space indent).
        let mut groups: Vec<Vec<Token>> = vec![];
        while self.token().kind != T::End {
            let t = self.next();
            if t.column == 3 || groups.is_empty() {
                groups.push(vec![]);
            }
            groups.last_mut().unwrap().push(t);
        }
        let mut passage = Passage::default();
        let mut text_lines: IndexMap<String, Token> = IndexMap::new();
        let mut table_languages: IndexMap<String, Token> = IndexMap::new();
        for g in groups {
            let head = &g[0];
            let kind = if head.kind == T::Name { head.text.as_str() } else { "" };
            let last = g.last().unwrap();
            let mut sub_list = g.clone();
            sub_list.push(Token {
                kind: T::End,
                text: String::new(),
                line: last.line,
                column: last.column + last.width,
                width: 0,
            });
            let mut sub = Parser {
                asking: false,
                list: sub_list,
                at: 0,
                vocabulary: self.vocabulary,
                rows: self.rows,
                unread: self.unread,
                entities: IndexMap::new(),
                inside: IndexMap::new(),
            };
            match kind {
                "pt" | "en" | "es" | "fr" | "de" => {
                    let lang_tok = sub.next();
                    let body = sub.string("the passage text")?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                    if passage.texts.contains_key(&lang_tok.text) {
                        return Self::fail_at("E204", format!("language \"{}\" is given twice", lang_tok.text), &lang_tok);
                    }
                    text_lines.insert(lang_tok.text.clone(), lang_tok.clone());
                    passage.texts.insert(lang_tok.text, body);
                }
                "title" => {
                    sub.next();
                    if !passage.titles.is_empty() {
                        return Self::fail_at("E204", "a psefo has one title", head);
                    }
                    passage.titles = sub.in_languages("the title of the psefo")?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                }
                "figure" => {
                    sub.next();
                    let fig = sub.figure()?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                    let heads = fig.words.values().chain(fig.says.values());
                    for lang in std::iter::once(&fig.titles).chain(heads).chain([&fig.note]).flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.figures.push(fig);
                }
                "panel" => {
                    sub.next();
                    let panel = sub.panel()?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("inside a panel, expected shows or note, found {}", sub.seen()));
                    }
                    for lang in
                        std::iter::once(&panel.titles).chain(panel.shows.values()).chain([&panel.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.panels.push(panel);
                }
                "table" => {
                    let at = sub.next();
                    let table = sub.table()?;
                    for (u, es) in sub.entities {
                        self.entities.entry(u).or_default().extend(es);
                    }
                    let heads = table.columns.iter().map(|c| &c.titles).chain(table.says.values());
                    let heads = heads
                        .chain(table.totals.iter().map(|t| &t.titles))
                        .chain(table.written.iter().flat_map(|w| w.columns.iter().chain([&w.labels])))
                        .chain(table.written.iter().flat_map(|w| w.rows.iter().map(|r| &r.titles)));
                    for lang in
                        std::iter::once(&table.titles).chain(heads).chain([&table.total, &table.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| at.clone());
                    }
                    passage.tables.push(table);
                }
                "promise" => {
                    sub.next();
                    let pr = sub.promise()?;
                    for lang in [&pr.norm, &pr.text, &pr.scope].into_iter().flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.promises.push(pr);
                }
                "verdict" => {
                    sub.next();
                    let v = sub.editorial_verdict()?;
                    for lang in [&v.statement, &v.detail, &v.rule].into_iter().flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.verdicts.push(v);
                }
                "limits" => {
                    sub.next();
                    let l = sub.limits()?;
                    let item_langs = l.items.iter().flat_map(|i| [&i.claim, &i.reason, &i.cue]);
                    for lang in [&l.titles, &l.badge].into_iter().chain(item_langs).flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.limits.push(l);
                }
                "dossier" => {
                    let at = sub.next();
                    let d = sub.dossier()?;
                    for (u, es) in sub.entities {
                        self.entities.entry(u).or_default().extend(es);
                    }
                    let f_heads = d.fields.iter().map(|c| &c.titles).chain(d.says.values());
                    let fig_langs = d
                        .figures
                        .iter()
                        .flat_map(|f| std::iter::once(&f.titles).chain(f.words.values()).chain(f.says.values()).chain([&f.note]));
                    for lang in std::iter::once(&d.titles).chain(f_heads).chain(fig_langs).chain([&d.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| at.clone());
                    }
                    passage.dossiers.push(d);
                }
                "claim" | "cited" | "unchecked" | "gap" | "concluded" => {
                    let b = sub.block()?;
                    if passage.entries.contains_key(&b.id) {
                        return Self::fail_at("E204", format!("claim {} is defined twice", b.id), head);
                    }
                    if let Some(written) = b.written {
                        self.inside.insert(b.id.clone(), (written, b.entities));
                    }
                    if let Body::Entry(e) = b.body {
                        passage.entries.insert(b.id, e);
                    }
                }
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!(
                            "inside a psefo, expected title, claim, cited, unchecked, gap, concluded, figure, table, panel, promise, verdict, limits, dossier or a language, found {}",
                            Self::describe(head)
                        ),
                        head,
                    );
                }
            }
        }
        // a psefo may be only its table, figure or panel: it says which languages the psefo speaks
        Self::check_passage_texts(&passage, if text_lines.is_empty() { &table_languages } else { &text_lines }, self.vocabulary)?;
        Ok(passage)
    }
    fn check_passage_texts(passage: &Passage, text_lines: &IndexMap<String, Token>, vocabulary: &Vocabulary) -> Read<()> {
        let named = &vocabulary.named;
        if text_lines.is_empty() {
            return Ok(());
        }
        let known: Vec<&str> = passage.entries.keys().map(String::as_str).collect();
        let mut spans_by_lang: IndexMap<&str, Vec<String>> = IndexMap::new();
        let mut all_used: HashSet<String> = HashSet::new();
        let mut para_counts: Vec<(&str, usize)> = vec![];
        for (lang, body) in &passage.texts {
            let tok = &text_lines[lang];
            let (spans, loose) = Self::scan_prose(body, named);
            for id in &spans {
                if !passage.entries.contains_key(id) && !crate::thing::mentions(vocabulary, id) {
                    return Self::fail_at(
                        "E303",
                        format!(
                            "unknown span \"{{{id}}}\" in {lang}{}",
                            crate::pack::offer(id, vocabulary).unwrap_or_else(|| hint(nearest(id, known.iter().copied())))
                        ),
                        tok,
                    );
                }
                all_used.insert(id.clone());
            }
            Self::check_slots(vocabulary, &passage.entries, body, lang, tok)?;
            if let Some(num) = loose {
                return Self::fail_at("E305", format!("loose number \"{num}\" in {lang} has no backing statement"), tok);
            }
            let paras = body.split("\n\n").filter(|p| !p.trim().is_empty()).count();
            para_counts.push((lang.as_str(), paras));
            spans_by_lang.insert(lang.as_str(), spans.into_iter().map(|id| crate::thing::canonical(vocabulary, id)).collect());
        }
        // a figure and a table speak every language of the text, and take their numbers from the same claims
        let figures = passage.figures.iter().flat_map(|f| {
            (!f.titles.is_empty())
                .then_some(("the title of a figure", &f.titles, true))
                .into_iter()
                .chain(f.words.values().map(|w| ("the name of a column of a figure", w, false)))
                .chain(f.says.values().map(|w| ("a word of a figure", w, false)))
                .chain((!f.note.is_empty()).then_some(("the note of a figure", &f.note, true)))
        });
        for id in passage.panels.iter().flat_map(|p| p.shows.keys()) {
            if !passage.entries.contains_key(id) {
                let why = format!(
                    "a panel shows \"{id}\", which this psefo does not state{}",
                    hint(nearest(id, known.iter().copied()))
                );
                return Self::fail_at("E303", why, &text_lines[0]);
            }
            all_used.insert(id.clone());
        }
        for cell in passage.tables.iter().flat_map(|t| &t.written).flat_map(|w| &w.rows).flat_map(|r| &r.cells) {
            let WrittenCell::Claim(id) = cell else { continue };
            if !passage.entries.contains_key(id) {
                let why = format!(
                    "a table shows \"{id}\", which this psefo does not state{}",
                    hint(nearest(id, known.iter().copied()))
                );
                return Self::fail_at("E303", why, &text_lines[0]);
            }
            all_used.insert(id.clone());
        }
        for v in &passage.verdicts {
            for (role, id) in std::iter::once(("verdict", &v.of)).chain(v.delta.as_ref().map(|d| ("verdict delta", d))) {
                if !passage.entries.contains_key(id) {
                    let why = format!(
                        "a {role} refers to \"{id}\", which this psefo does not state{}",
                        hint(nearest(id, known.iter().copied()))
                    );
                    return Self::fail_at("E303", why, &text_lines[0]);
                }
                all_used.insert(id.clone());
            }
        }
        let panels = passage.panels.iter().flat_map(|p| {
            std::iter::once(("the title of a panel", &p.titles, true))
                .chain(p.shows.values().map(|w| ("a number of a panel", w, false)))
                .chain((!p.note.is_empty()).then_some(("the note of a panel", &p.note, true)))
        });
        // the head of a column and a word of the data say what a thing is ("per 100 000 people"): they state no number
        let tables = passage.tables.iter().flat_map(|t| {
            std::iter::once(("the title of a table", &t.titles, true))
                .chain(t.columns.iter().map(|c| ("the title of a column", &c.titles, false)))
                .chain(t.says.values().map(|w| ("a word of a table", w, false)))
                .chain((!t.total.is_empty()).then_some(("the total label of a table", &t.total, false)))
                .chain(t.totals.iter().map(|x| ("the total label of a table", &x.titles, false)))
                .chain(t.written.iter().flat_map(|w| {
                    let heads = w.columns.iter().chain((!w.labels.is_empty()).then_some(&w.labels));
                    // a row of words states what it says; the title of a row of claims says what the numbers are
                    let rows = w.rows.iter().flat_map(|r| {
                        let said = r.cells.iter().filter_map(|c| match c {
                            WrittenCell::Said(n) => Some(("a cell of a table", n, true)),
                            WrittenCell::Claim(_) => None,
                        });
                        std::iter::once(("the title of a row", &r.titles, w.words)).chain(said)
                    });
                    heads.map(|n| ("the title of a column", n, false)).chain(rows)
                }))
                .chain((!t.note.is_empty()).then_some(("the note of a table", &t.note, true)))
        });
        let promises = passage.promises.iter().flat_map(|p| {
            [
                ("the norm of a promise", &p.norm, true),
                ("the text of a promise", &p.text, true),
                ("the scope of a promise", &p.scope, true),
            ]
        });
        let verdicts = passage.verdicts.iter().flat_map(|v| {
            std::iter::once(("the statement of a verdict", &v.statement, true))
                .chain((!v.detail.is_empty()).then_some(("the detail of a verdict", &v.detail, true)))
                .chain((!v.rule.is_empty()).then_some(("the rule of a verdict", &v.rule, false)))
        });
        let limits = passage.limits.iter().flat_map(|l| {
            std::iter::once(("the title of limits", &l.titles, true))
                .chain((!l.badge.is_empty()).then_some(("the badge of limits", &l.badge, false)))
                .chain(l.items.iter().flat_map(|i| {
                    [("a limit claim", &i.claim, true), ("a limit reason", &i.reason, true)]
                        .into_iter()
                        .chain((!i.cue.is_empty()).then_some(("a limit cue", &i.cue, false)))
                }))
        });
        let dossiers = passage.dossiers.iter().flat_map(|d| {
            std::iter::once(("the title of a dossier", &d.titles, true))
                .chain(d.fields.iter().map(|c| ("the title of a dossier field", &c.titles, false)))
                .chain(d.says.values().map(|w| ("a word of a dossier", w, false)))
                .chain((!d.note.is_empty()).then_some(("the note of a dossier", &d.note, true)))
                .chain(d.figures.iter().flat_map(|f| {
                    (!f.titles.is_empty())
                        .then_some(("the title of a dossier figure", &f.titles, true))
                        .into_iter()
                        .chain(f.words.values().map(|w| ("the name of a column of a dossier figure", w, false)))
                        .chain(f.says.values().map(|w| ("a word of a dossier figure", w, false)))
                        .chain((!f.note.is_empty()).then_some(("the note of a dossier figure", &f.note, true)))
                }))
        });
        let title = (!passage.titles.is_empty()).then_some(("the title of the psefo", &passage.titles, true));
        for (what, words, states) in title
            .into_iter()
            .chain(figures)
            .chain(tables)
            .chain(panels)
            .chain(promises)
            .chain(verdicts)
            .chain(limits)
            .chain(dossiers)
        {
            for (lang, tok) in text_lines {
                let Some(words) = words.get(lang) else {
                    return Self::fail_at("E301", format!("{what} is missing in \"{lang}\""), tok);
                };
                if let Some(file) = crate::rules::file_name(words) {
                    return Self::fail_at("E003", format!("{what}, in {lang}, shows the reader a file: \"{file}\""), tok);
                }
                let (spans, loose) = Self::scan_prose(words, named);
                for id in spans {
                    if !passage.entries.contains_key(&id) && !crate::thing::mentions(vocabulary, &id) {
                        return Self::fail_at(
                            "E303",
                            format!(
                                "unknown span \"{{{id}}}\" in {what}, in {lang}{}",
                                crate::pack::offer(&id, vocabulary).unwrap_or_default()
                            ),
                            tok,
                        );
                    }
                    all_used.insert(id);
                }
                Self::check_slots(vocabulary, &passage.entries, words, lang, tok)?;
                if let Some(num) = loose.filter(|_| states) {
                    return Self::fail_at(
                        "E305",
                        format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement"),
                        tok,
                    );
                }
            }
        }
        if let Some((_, want)) = para_counts.first().copied() {
            for (lang, got) in para_counts.iter().skip(1) {
                if *got != want {
                    return Self::fail_at(
                        "E302",
                        format!("language \"{lang}\" has {got} paragraphs, expected {want}"),
                        &text_lines[*lang],
                    );
                }
            }
        }
        let pointed: IndexMap<&str, HashSet<Reference>> =
            passage.texts.iter().map(|(l, t)| (l.as_str(), references(t).into_iter().collect())).collect();
        for (lang, own) in &pointed {
            if let Some(r) = pointed.values().flatten().find(|r| !own.contains(*r)) {
                return Self::fail_at("E301", format!("language \"{lang}\" is missing {{{r}}}"), &text_lines[*lang]);
            }
        }
        let all_spans: indexmap::IndexSet<&str> = spans_by_lang.values().flat_map(|v| v.iter().map(String::as_str)).collect();
        for (lang, spans) in &spans_by_lang {
            let have: HashSet<&str> = spans.iter().map(String::as_str).collect();
            for id in &all_spans {
                if !have.contains(id) {
                    return Self::fail_at(
                        "E301",
                        format!("language \"{lang}\" is missing span \"{{{id}}}\""),
                        &text_lines[*lang],
                    );
                }
            }
        }
        // what a conclusion of the text is drawn from is there for it, to the last one
        let mut drawn: Vec<String> = all_used.iter().cloned().collect();
        while let Some(id) = drawn.pop() {
            let Some(e) = passage.entries.get(&id) else { continue };
            drawn.extend(e.premises.iter().chain(&e.unless).filter(|p| all_used.insert((*p).clone())).cloned())
        }
        for id in passage.entries.keys() {
            if !all_used.contains(id) {
                let first_tok = text_lines.values().next().unwrap();
                return Self::fail_at("E304", format!("statement \"{id}\" is never used in the text"), first_tok);
            }
        }
        Ok(())
    }
    /// Every slot with modifiers prints: the claim it names decides the digits.
    fn check_slots(
        vocabulary: &Vocabulary,
        entries: &IndexMap<String, Entry>,
        words: &str,
        language: &str,
        tok: &Token,
    ) -> Read<()> {
        crate::slot::problem(words, language, vocabulary, |id| entries.get(id))
            .map_or(Ok(()), |r| Self::fail_at(r.code, r.why, tok))
    }
    /// Extract `{id}` / `{id <mod>...}` / `{=id1 id2}` spans and detect the first unbacked numeric literal outside spans.
    /// `named`: the names whose number is part of the name.
    fn scan_prose(text: &str, named: &[String]) -> (Vec<String>, Option<String>) {
        let chars: Vec<char> = text.chars().collect();
        let mut spans = vec![];
        let mut plain = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '{' && chars.get(i + 1) == Some(&'{') {
                plain.push('{');
                i += 2;
                continue;
            }
            if chars[i] == '}' && chars.get(i + 1) == Some(&'}') {
                plain.push('}');
                i += 2;
                continue;
            }
            if chars[i] == '{'
                && let Some(rel) = chars[i + 1..].iter().position(|&c| c == '}')
            {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let trimmed = inner.trim();
                if let Some(rest) = trimmed.strip_prefix('=') {
                    for id in rest.split_whitespace() {
                        if !id.is_empty() {
                            spans.push(id.to_owned());
                        }
                    }
                } else if let Some((id, words)) = crate::bound::bound(trimmed) {
                    spans.push(id.to_owned());
                    // a number of the words is a number of the text
                    plain.push(' ');
                    plain.push_str(words)
                } else if let Some(section) = crate::thing::chapter(trimmed) {
                    spans.push(format!("chapter {section}"));
                } else if !trimmed.is_empty()
                    && reference(trimmed).is_none()
                    && let Some(id) = trimmed.split_whitespace().next()
                {
                    spans.push(id.to_owned());
                }
                plain.push(' ');
                i += rel + 2;
                continue;
            }
            plain.push(chars[i]);
            i += 1;
        }
        // Scan plain prose for loose numbers (ignoring standalone 4-digit calendar years 1800..=2199).
        let p: Vec<char> = without_names(&plain, named).chars().collect();
        let mut loose = None;
        let mut j = 0;
        while j < p.len() {
            let prev_word = j > 0 && (p[j - 1].is_alphabetic() || p[j - 1] == '_');
            if p[j].is_ascii_digit() && !prev_word {
                let start = j;
                while j < p.len()
                    && (p[j].is_ascii_digit()
                        || matches!(p[j], '.' | ',' | '_') && p.get(j + 1).is_some_and(char::is_ascii_digit))
                {
                    j += 1;
                }
                if p.get(j) == Some(&'%') {
                    j += 1;
                }
                let tok: String = p[start..j].iter().collect();
                let is_year = tok.len() == 4
                    && tok.bytes().all(|b| b.is_ascii_digit())
                    && tok.parse::<u32>().is_ok_and(|y| (1800..=2199).contains(&y));
                if !is_year {
                    loose = Some(tok);
                    break;
                }
            } else {
                j += 1;
            }
        }
        (spans, loose)
    }

    // ---- video and scene blocks
    fn lang_name(&mut self) -> Read<String> {
        if !self.is_language() {
            return self.fail("E002", format!("expected a language tag (e.g. pt, en), found {}", self.seen()));
        }
        Ok(self.next().text)
    }
    fn video(&mut self) -> Read<Video> {
        let mut v = Video { fps: 30, ..Video::default() };
        let mut seen_format = false;
        let mut seen_written_in = false;
        let mut seen_fps = false;
        while self.token().kind != T::End {
            let at = self.token().clone();
            let kw = self.name("a video property")?;
            match kw.as_str() {
                "written_in" => {
                    if seen_written_in {
                        return Self::fail_at("E204", "written_in of the video is given twice", &at);
                    }
                    v.written_in = self.lang_name()?;
                    seen_written_in = true;
                }
                "format" => {
                    if seen_format {
                        return Self::fail_at("E204", "format of the video is given twice", &at);
                    }
                    let fmt = self.string("the video aspect ratio (\"9:16\", \"4:5\", \"1:1\", \"16:9\")")?;
                    if !VIDEO_FORMATS.contains(&fmt.as_str()) {
                        return Self::fail_at(
                            "E610",
                            format!("video format \"{fmt}\" is not one of {}", VIDEO_FORMATS.join(", ")),
                            &at,
                        );
                    }
                    v.format = fmt;
                    seen_format = true;
                }
                "fps" => {
                    if seen_fps {
                        return Self::fail_at("E204", "fps of the video is given twice", &at);
                    }
                    let n = self.integer("frames per second")?;
                    if !(1..=120).contains(&n) {
                        return Self::fail_at("E401", "video fps must be between 1 and 120", &at);
                    }
                    v.fps = n as u32;
                    seen_fps = true;
                }
                "title" => {
                    if !v.title.is_empty() {
                        return Self::fail_at("E204", "title of the video is given twice", &at);
                    }
                    v.title = self.in_languages("the title of the video")?;
                }
                "style" => {
                    if v.style.is_some() {
                        return Self::fail_at("E204", "style of the video is given twice", &at);
                    }
                    v.style = Some(self.string("the style")?);
                }
                "accent" => {
                    if v.accent.is_some() {
                        return Self::fail_at("E204", "accent of the video is given twice", &at);
                    }
                    v.accent = Some(self.string("the accent colour")?);
                }
                "book" => {
                    if v.book.is_some() {
                        return Self::fail_at("E204", "book of the video is given twice", &at);
                    }
                    let book = self.name("the name of the book")?;
                    let cover = if self.word("cover") { Some(self.string("the cover path")?) } else { None };
                    let ratio = if self.word("ratio") { Some(Num(self.number("the cover aspect ratio")?)) } else { None };
                    v.book = Some(VideoBookRef { book, cover, ratio });
                }
                "narration" => {
                    if v.narration.is_some() {
                        return Self::fail_at("E204", "narration of the video is given twice", &at);
                    }
                    let mode_at = self.token().clone();
                    let mode = self.name("none or voice")?;
                    v.narration = Some(match mode.as_str() {
                        "none" => {
                            let wpm = if self.word("wpm") { Some(self.integer("words per minute")? as u32) } else { None };
                            let min = if self.word("min") { Some(Num(self.number("minimum scene duration")?)) } else { None };
                            VideoNarration::None { wpm, min }
                        }
                        "voice" => {
                            self.need("provider")?;
                            let provider = self.string("the voice provider")?;
                            self.need("model")?;
                            let model = self.string("the voice model")?;
                            self.need("voice")?;
                            let voice = self.string("the voice name")?;
                            self.need("pace")?;
                            let pace = Num(self.number("the speaking pace")?);
                            let style = if self.word("style") { Some(self.string("the voice style")?) } else { None };
                            VideoNarration::Voice { provider, model, voice, pace, style }
                        }
                        _ => {
                            return Self::fail_at(
                                "E610",
                                format!("video narration must be \"none\" or \"voice\", not \"{mode}\""),
                                &mode_at,
                            );
                        }
                    });
                }
                "contains" => {
                    if !v.contains.is_empty() {
                        return Self::fail_at("E204", "contains of the video is given twice", &at);
                    }
                    v.contains = self.list(|p| p.name("a scene name"))?;
                }
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!(
                            "a video says written_in, format, fps, title, style, accent, book, narration or contains, not \"{kw}\""
                        ),
                        &at,
                    );
                }
            }
        }
        if !seen_written_in {
            return self.fail("E610", "video block must declare `written_in <lang>`");
        }
        if !seen_format {
            return self.fail("E610", "video block must declare `format \"9:16\" | \"4:5\" | \"1:1\" | \"16:9\"`");
        }
        if v.narration.is_none() {
            return self.fail("E610", "video block must declare `narration none ...` or `narration voice ...`");
        }
        if v.contains.is_empty() {
            return self.fail("E610", "video block must declare `contains <scene>, ...`");
        }
        Ok(v)
    }

    fn scene(&mut self) -> Read<Scene> {
        let head_at = self.token().clone();
        self.need_or("as", "E610", "Write `scene <name> as <kind>` (e.g. `as hook`, `as chart`, `as verdict`)")?;
        let kind_at = self.token().clone();
        let kind_word = self.name("a scene kind")?;
        let Some(&(_, kind)) = SceneKind::ALL.iter().find(|(w, _)| *w == kind_word) else {
            return Self::fail_at("E610", format!("unknown scene kind \"{kind_word}\""), &kind_at);
        };
        let mut s = Scene::new(kind);
        let mut text_toks: IndexMap<String, Token> = IndexMap::new();
        let mut said_fields: Vec<(String, Names, Token)> = vec![];
        let mut seen_props: HashSet<&'static str> = HashSet::new();
        let mut seen_verdict_state = false;

        while self.token().kind != T::End {
            let at = self.token().clone();
            let kw = self.token().text.clone();
            if kw == "caption" && self.token().kind == T::Name {
                self.next();
                let cap_col = at.column;
                while self.token().kind != T::End && self.token().column > cap_col {
                    let lang_tok = self.token().clone();
                    let lang = self.lang_name()?;
                    if s.captions.contains_key(&lang) {
                        return Self::fail_at("E204", format!("caption language \"{lang}\" is given twice"), &lang_tok);
                    }
                    let body = self.string("the caption text")?;
                    if body.trim().is_empty() {
                        return Self::fail_at("E002", format!("empty caption for language \"{lang}\""), &lang_tok);
                    }
                    text_toks.insert(lang.clone(), lang_tok);
                    s.captions.insert(lang, body);
                }
                continue;
            }
            if matches!(kw.as_str(), "claim" | "cited" | "unchecked" | "gap" | "concluded" | "figure" | "panel")
                && self.token().kind == T::Name
            {
                let start = self.at;
                let base_col = at.column;
                let mut end = start + 1;
                while end < self.list.len() && self.list[end].kind != T::End && self.list[end].column > base_col {
                    end += 1;
                }
                let mut sub_list = self.list[start..end].to_vec();
                let last = sub_list.last().unwrap().clone();
                sub_list.push(Token {
                    kind: T::End,
                    text: String::new(),
                    line: last.line,
                    column: last.column + last.width,
                    width: 0,
                });
                self.at = end;
                let mut sub = Parser {
                    asking: false,
                    list: sub_list,
                    at: 0,
                    vocabulary: self.vocabulary,
                    rows: self.rows,
                    unread: self.unread,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                match kw.as_str() {
                    "figure" => {
                        sub.next();
                        let fig = sub.figure()?;
                        if sub.token().kind != T::End {
                            return sub.fail("E002", format!("unexpected {}", sub.seen()));
                        }
                        self.entities.extend(sub.entities);
                        s.figures.push(fig);
                    }
                    "panel" => {
                        sub.next();
                        let pnl = sub.panel()?;
                        if sub.token().kind != T::End {
                            return sub.fail("E002", format!("inside a panel, expected shows or note, found {}", sub.seen()));
                        }
                        if !pnl.note.is_empty() {
                            said_fields.push(("the note of a panel".into(), pnl.note.clone(), at.clone()));
                        }
                        self.entities.extend(sub.entities);
                        s.panels.push(pnl);
                    }
                    _ => {
                        let b = sub.block()?;
                        if let Some(written) = b.written {
                            self.inside.insert(b.id.clone(), (written, b.entities));
                        }
                        if let Body::Entry(e) = b.body {
                            if s.entries.contains_key(&b.id) {
                                return Self::fail_at("E204", format!("statement \"{}\" is defined twice in scene", b.id), &at);
                            }
                            s.entries.insert(b.id, e);
                        }
                    }
                }
                continue;
            }

            let word = self.name("a scene property")?;
            let unique_key: Option<&'static str> = match word.as_str() {
                "duration" => Some("duration"),
                "kicker" => Some("kicker"),
                "title" => Some("title"),
                "lead" => Some("lead"),
                "note" => Some("note"),
                "norm" => Some("norm"),
                "promise" | "quote" => Some("promise"),
                "scope" => Some("scope"),
                "urn" => Some("urn"),
                "statement" => Some("statement"),
                "of" => Some("of"),
                "state" => Some("state"),
                "detail" => Some("detail"),
                "rule" => Some("rule"),
                "delta" => Some("delta"),
                "badge" => Some("badge"),
                "value" => Some("value"),
                "highlight" => Some("highlight"),
                "label" => Some("label"),
                "comparison_label" => Some("comparison_label"),
                "uf" => Some("uf"),
                "threshold" => Some("threshold"),
                "zoom" => Some("zoom"),
                "marks" => Some("marks"),
                "map_style" => Some("map_style"),
                "entity" => Some("entity"),
                "example" => Some("example"),
                "before" => Some("before"),
                "before_label" => Some("before_label"),
                "after" => Some("after"),
                "after_label" => Some("after_label"),
                "change" => Some("change"),
                "count" => Some("count"),
                "part" => Some("part"),
                "whole" => Some("whole"),
                "names" => Some("names"),
                "form" => Some("form"),
                "header" => Some("header"),
                "question" => Some("question"),
                "from_book" => Some("from_book"),
                "book_title" => Some("book_title"),
                "book_subtitle" => Some("book_subtitle"),
                "cover" => Some("cover"),
                "ratio" => Some("ratio"),
                "offer" => Some("offer"),
                "button" => Some("button"),
                "hint" => Some("hint"),
                "cta" => Some("cta"),
                "prompt" => Some("prompt"),
                "signature" => Some("signature"),
                _ => None,
            };
            if let Some(key) = unique_key
                && !seen_props.insert(key)
            {
                return Self::fail_at("E204", format!("{word} of the scene is given twice"), &at);
            }
            match word.as_str() {
                "duration" => {
                    let n = self.number("the scene duration in seconds")?;
                    if n <= 0.0 {
                        return Self::fail_at("E401", "scene duration must be positive", &at);
                    }
                    s.duration = Some(Num(n));
                }
                "kicker" => {
                    let n = self.in_languages("the kicker")?;
                    said_fields.push(("kicker".into(), n.clone(), at));
                    s.kicker = n;
                }
                "title" => {
                    let n = self.in_languages("the title")?;
                    said_fields.push(("title".into(), n.clone(), at));
                    s.title = n;
                }
                "lead" => {
                    let n = self.in_languages("the lead")?;
                    said_fields.push(("lead".into(), n.clone(), at));
                    s.lead = n;
                }
                "note" => {
                    let n = self.in_languages("the note")?;
                    said_fields.push(("note".into(), n.clone(), at));
                    s.note = n;
                }
                // promise fields
                "norm" => {
                    let n = self.in_languages("the norm")?;
                    said_fields.push(("norm".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).norm = n;
                }
                "promise" | "quote" => {
                    let n = self.in_languages("the promise text")?;
                    said_fields.push(("promise".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).text = n;
                }
                "scope" => {
                    let n = self.in_languages("the promise scope")?;
                    said_fields.push(("scope".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).scope = n;
                }
                "urn" => {
                    s.promise.get_or_insert_with(Promise::default).urn = Some(self.string("the URN")?);
                }
                // verdict fields
                "statement" => {
                    let n = self.in_languages("the verdict statement")?;
                    said_fields.push(("statement".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.statement = n;
                }
                "of" => {
                    let target = self.name("the claim id for verdict")?;
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.of = target;
                }
                "state" => {
                    let st_at = self.token().clone();
                    let w = self.name("proved, refuted, pending or not_disclosed")?;
                    let Some(&(_, st)) = VerdictState::ALL.iter().find(|(k, _)| *k == w) else {
                        return Self::fail_at(
                            "E002",
                            format!("verdict state must be proved, refuted, pending or not_disclosed, not \"{w}\""),
                            &st_at,
                        );
                    };
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: st,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.state = st;
                    seen_verdict_state = true;
                }
                "detail" => {
                    let n = self.in_languages("the verdict detail")?;
                    said_fields.push(("detail".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.detail = n;
                }
                "rule" => {
                    let n = self.in_languages("the verdict rule")?;
                    said_fields.push(("rule".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.rule = n;
                }
                "delta" => {
                    let id = self.name("the delta claim id")?;
                    if kind == SceneKind::Verdict {
                        let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                            statement: Names::new(),
                            of: String::new(),
                            state: VerdictState::Pending,
                            detail: Names::new(),
                            rule: Names::new(),
                            delta: None,
                        });
                        v.delta = Some(id);
                    } else {
                        s.delta = Some(id);
                    }
                }
                // limits fields
                "badge" => {
                    let n = self.in_languages("the badge")?;
                    said_fields.push(("badge".into(), n.clone(), at));
                    s.limits.get_or_insert_with(Limits::default).badge = n;
                }
                "item" => {
                    let claim = self.in_languages("the limit claim")?;
                    self.need("because")?;
                    let reason = self.in_languages("the limit reason")?;
                    let cue = if self.word("cue") { self.in_languages("the cue phrase")? } else { Names::new() };
                    said_fields.push(("limit item".into(), claim.clone(), at.clone()));
                    said_fields.push(("limit reason".into(), reason.clone(), at));
                    s.limits.get_or_insert_with(Limits::default).items.push(LimitItem { claim, reason, cue });
                }
                // headline / number
                "value" => s.value = Some(self.name("the value claim id")?),
                "highlight" => {
                    let n = self.in_languages("the highlighted value text")?;
                    said_fields.push(("highlight".into(), n.clone(), at));
                    s.highlight = n;
                }
                "label" => {
                    let n = self.in_languages("the label")?;
                    said_fields.push(("label".into(), n.clone(), at));
                    s.label = n;
                }
                "comparison" => {
                    if self.is_language() {
                        if !seen_props.insert("comparison_text") {
                            return Self::fail_at("E204", "comparison text of the scene is given twice", &at);
                        }
                        let n = self.in_languages("the comparison text")?;
                        said_fields.push(("comparison".into(), n.clone(), at));
                        s.comparison_text = n;
                    } else {
                        if !seen_props.insert("comparison_id") {
                            return Self::fail_at("E204", "comparison of the scene is given twice", &at);
                        }
                        s.comparison = Some(self.name("the comparison claim id")?);
                    }
                }
                "comparison_label" => {
                    let n = self.in_languages("the comparison label")?;
                    said_fields.push(("comparison_label".into(), n.clone(), at));
                    s.comparison_label = n;
                }
                // map / municipal_map
                "uf" => {
                    let uf = self.string("the 2-letter Brazilian UF")?;
                    if !BR_UFS.contains(&uf.as_str()) {
                        return Self::fail_at("E613", format!("unknown Brazilian UF \"{uf}\""), &at);
                    }
                    s.uf = Some(uf);
                }
                "threshold" => s.threshold = Some(Num(self.number("the threshold")?)),
                "zoom" => s.zoom = Some(Num(self.number("the zoom factor")?)),
                "marks" => s.marks_count = Some(self.integer("the mark count")? as u32),
                "map_style" => {
                    let st = self.string("dots or filled")?;
                    if !matches!(st.as_str(), "dots" | "filled") {
                        return Self::fail_at("E610", format!("map_style must be \"dots\" or \"filled\", not \"{st}\""), &at);
                    }
                    s.map_style = Some(st);
                }
                "mark" => {
                    let code = self.string("the municipality IBGE code")?;
                    let label = self.in_languages("the mark label")?;
                    let emphasis = self.word("emphasis");
                    let offset = if self.word("offset") {
                        Some((Num(self.number("x offset")?), Num(self.number("y offset")?)))
                    } else {
                        None
                    };
                    said_fields.push(("mark".into(), label.clone(), at));
                    s.marks.push(SceneMark { code, label, emphasis, offset });
                }
                // city
                "entity" => {
                    self.need("key")?;
                    let key = self.string("the entity key")?;
                    self.need("in")?;
                    let u = self.a_universe()?;
                    s.entity_key = Some(key);
                    s.entity_in = Some(u);
                }
                "example" => {
                    let n = self.in_languages("the example text")?;
                    said_fields.push(("example".into(), n.clone(), at));
                    s.example = n;
                }
                "before" => s.before = Some(self.name("the before claim id")?),
                "before_label" => {
                    let n = self.in_languages("the before label")?;
                    said_fields.push(("before_label".into(), n.clone(), at));
                    s.before_label = n;
                }
                "after" => s.after = Some(self.name("the after claim id")?),
                "after_label" => {
                    let n = self.in_languages("the after label")?;
                    said_fields.push(("after_label".into(), n.clone(), at));
                    s.after_label = n;
                }
                "change" => s.change = Some(self.name("the change claim id")?),
                // ranking / chart
                "count" => s.count = Some(self.integer("the ranking count")? as u32),
                "option" => {
                    let k = self.name("a visual option name")?;
                    let val = if self.token().kind == T::String {
                        self.string("the option value")?
                    } else if self.token().kind == T::Number {
                        self.next().text
                    } else {
                        self.name("the option value")?
                    };
                    s.options.insert(k, val);
                }
                // method
                "part" => s.part = Some(self.name("the part claim id")?),
                "whole" => s.whole = self.list(|p| p.name("a whole claim id"))?,
                "names" => {
                    self.need("part")?;
                    let pn = self.in_languages("the part name")?;
                    self.need("rest")?;
                    let rn = self.in_languages("the rest name")?;
                    said_fields.push(("names part".into(), pn.clone(), at.clone()));
                    said_fields.push(("names rest".into(), rn.clone(), at));
                    s.part_name = pn;
                    s.rest_name = rn;
                }
                "form" => {
                    let fm = self.string("the visual form")?;
                    if kind == SceneKind::Limits {
                        if !matches!(fm.as_str(), "claims" | "steps") {
                            return Self::fail_at(
                                "E610",
                                format!("limits form must be \"claims\" or \"steps\", not \"{fm}\""),
                                &at,
                            );
                        }
                        s.limits.get_or_insert_with(Limits::default).steps = fm == "steps";
                    } else if kind == SceneKind::Method && !matches!(fm.as_str(), "treemap" | "waffle") {
                        return Self::fail_at(
                            "E610",
                            format!("method form must be \"treemap\" or \"waffle\", not \"{fm}\""),
                            &at,
                        );
                    }
                    s.form = Some(fm);
                }
                "callout" => {
                    let text = self.in_languages("the callout text")?;
                    self.need("cue")?;
                    let cue = self.in_languages("the cue phrase")?;
                    said_fields.push(("callout".into(), text.clone(), at));
                    s.callouts.push(SceneCallout { text, cue });
                }
                // trace
                "step" => {
                    let sk_at = self.token().clone();
                    let sk_word = self.string("number, query, table, source or version")?;
                    let Some(&(_, sk)) = TraceStepKind::ALL.iter().find(|(k, _)| *k == sk_word) else {
                        return Self::fail_at("E610", format!("unknown trace step kind \"{sk_word}\""), &sk_at);
                    };
                    let label = self.in_languages("the step label")?;
                    let (mut from, mut from_dataset, mut text) = (None, None, Names::new());
                    if self.word("from") {
                        from = Some(self.name("the statement id")?);
                    } else if self.word("from_dataset") {
                        from_dataset = Some(self.string("the dataset name")?);
                    } else if self.word("text") {
                        text = self.in_languages("the step text")?;
                        said_fields.push(("trace step text".into(), text.clone(), at.clone()));
                    } else {
                        return Self::fail_at(
                            "E610",
                            "trace step requires `from ID`, `from_dataset \"...\"`, or `text <lang> \"...\"`",
                            &at,
                        );
                    }
                    let note = if self.word("note") {
                        let n = self.in_languages("the step note")?;
                        said_fields.push(("trace step note".into(), n.clone(), at.clone()));
                        n
                    } else {
                        Names::new()
                    };
                    said_fields.push(("trace step label".into(), label.clone(), at));
                    s.trace_steps.push(SceneTraceStep { kind: sk, label, from, from_dataset, text, note });
                }
                // windows / chat / terminal / cta / closing
                "window" => {
                    let n = self.in_languages("the window title")?;
                    said_fields.push(("window".into(), n.clone(), at));
                    s.windows.push(n);
                }
                "header" => {
                    let n = self.in_languages("the header")?;
                    said_fields.push(("header".into(), n.clone(), at));
                    s.header = n;
                }
                "question" => {
                    let n = self.in_languages("the question")?;
                    said_fields.push(("question".into(), n.clone(), at));
                    s.question = n;
                }
                "line" => s.lines.push(self.string("the terminal line")?),
                "from_book" => s.cta.get_or_insert_with(SceneCta::default).from_book = true,
                "book_title" => {
                    let n = self.in_languages("the book title")?;
                    said_fields.push(("book_title".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).book_title = n;
                }
                "book_subtitle" => {
                    let n = self.in_languages("the book subtitle")?;
                    said_fields.push(("book_subtitle".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).book_subtitle = n;
                }
                "cover" => s.cta.get_or_insert_with(SceneCta::default).cover = Some(self.string("the cover path")?),
                "ratio" => s.cta.get_or_insert_with(SceneCta::default).ratio = Some(Num(self.number("the cover ratio")?)),
                "offer" => {
                    let n = self.in_languages("the offer text")?;
                    said_fields.push(("offer".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).offer = n;
                }
                "button" => {
                    let n = self.in_languages("the button text")?;
                    said_fields.push(("button".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).button = n;
                }
                "hint" => {
                    let n = self.in_languages("the hint text")?;
                    said_fields.push(("hint".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).hint = n;
                }
                "cta" => {
                    let n = self.in_languages("the closing CTA")?;
                    said_fields.push(("cta".into(), n.clone(), at));
                    s.closing_cta = n;
                }
                "prompt" => {
                    let n = self.in_languages("the prompt")?;
                    said_fields.push(("prompt".into(), n.clone(), at));
                    s.prompt = n;
                }
                "signature" => {
                    let n = self.in_languages("the signature")?;
                    said_fields.push(("signature".into(), n.clone(), at));
                    s.signature = n;
                }
                _ => {
                    return Self::fail_at("E002", format!("unexpected keyword \"{word}\" inside scene"), &at);
                }
            }
        }

        // Validate captions & said fields for E301/E303/E304/E305/E210 + E612 cue presence
        if s.captions.is_empty() {
            return Self::fail_at("E610", "every scene must declare a `caption` block", &head_at);
        }
        let mut used_ids: HashSet<String> = HashSet::new();
        for id in s
            .value
            .iter()
            .chain(&s.comparison)
            .chain(&s.delta)
            .chain(&s.before)
            .chain(&s.after)
            .chain(&s.change)
            .chain(&s.part)
            .chain(&s.whole)
        {
            used_ids.insert(id.clone());
        }
        if let Some(v) = &s.verdict {
            if !v.of.is_empty() {
                used_ids.insert(v.of.clone());
            }
            if let Some(d) = &v.delta {
                used_ids.insert(d.clone());
            }
        }
        for step in &s.trace_steps {
            if let Some(id) = &step.from {
                used_ids.insert(id.clone());
            }
        }
        for id in s.panels.iter().flat_map(|p| p.shows.keys()) {
            used_ids.insert(id.clone());
        }
        for (what, names, tok) in &said_fields {
            for (lang, text) in names {
                Self::check_slots(self.vocabulary, &s.entries, text, lang, tok)?;
                let (spans, loose) = Self::scan_prose(text, &self.vocabulary.named);
                if let Some(num) = loose {
                    return Self::fail_at(
                        "E305",
                        format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement"),
                        tok,
                    );
                }
                for id in spans {
                    used_ids.insert(id);
                }
            }
        }
        let mut by_lang: Vec<(&String, Vec<String>, usize)> = vec![];
        for (lang, body) in &s.captions {
            let tok = &text_toks[lang];
            Self::check_slots(self.vocabulary, &s.entries, body, lang, tok)?;
            let (spans, loose) = Self::scan_prose(body, &self.vocabulary.named);
            if let Some(num) = loose {
                return Self::fail_at(
                    "E305",
                    format!("loose number \"{num}\" in scene caption, in {lang}, has no backing statement"),
                    tok,
                );
            }
            for id in &spans {
                used_ids.insert(id.clone());
            }
            let paras = body.split("\n\n").filter(|p| !p.trim().is_empty()).count();
            by_lang.push((lang, spans.into_iter().map(|id| crate::thing::canonical(self.vocabulary, id)).collect(), paras));
        }
        if let Some((base_lang, base_spans, base_paras)) = by_lang.first() {
            let base_set: HashSet<&String> = base_spans.iter().collect();
            for (lang, spans, paras) in by_lang.iter().skip(1) {
                let tok = &text_toks[*lang];
                if *paras != *base_paras {
                    return Self::fail_at(
                        "E302",
                        format!("caption in \"{lang}\" has {paras} paragraph(s), \"{base_lang}\" has {base_paras}"),
                        tok,
                    );
                }
                let set: HashSet<&String> = spans.iter().collect();
                for id in &base_set {
                    if !set.contains(id) {
                        return Self::fail_at(
                            "E301",
                            format!("caption in \"{lang}\" is missing {{{id}}} present in \"{base_lang}\""),
                            tok,
                        );
                    }
                }
                for id in &set {
                    if !base_set.contains(id) {
                        return Self::fail_at(
                            "E301",
                            format!("caption in \"{base_lang}\" is missing {{{id}}} present in \"{lang}\""),
                            tok,
                        );
                    }
                }
            }
        }
        for id in s.entries.keys() {
            if !used_ids.contains(id) {
                let tok = text_toks.values().next().unwrap_or(&head_at);
                return Self::fail_at("E304", format!("statement \"{id}\" in scene is never used"), tok);
            }
        }
        // E612: every cue in method callouts or limits items must appear literally (case-insensitive) in the caption of that language.
        for co in &s.callouts {
            for (lang, cue) in &co.cue {
                let Some(cap) = s.captions.get(lang) else { continue };
                if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                    return Self::fail_at(
                        "E612",
                        format!("callout cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                        &text_toks[lang],
                    );
                }
            }
        }
        if let Some(lim) = &s.limits {
            for item in &lim.items {
                for (lang, cue) in &item.cue {
                    let Some(cap) = s.captions.get(lang) else { continue };
                    if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                        return Self::fail_at(
                            "E612",
                            format!("limit cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                            &text_toks[lang],
                        );
                    }
                }
            }
        }
        // E610: per-kind required property parity with SCENE_TYPES.
        let need_prop = |ok: bool, msg: &str| -> Read<()> { if ok { Ok(()) } else { Self::fail_at("E610", msg, &head_at) } };
        match kind {
            SceneKind::Hook => need_prop(!s.title.is_empty(), "hook scene requires `title`")?,
            SceneKind::Promise => {
                let ok = s.promise.as_ref().is_some_and(|p| !p.norm.is_empty() && !p.text.is_empty() && !p.scope.is_empty());
                need_prop(ok, "promise scene requires `norm`, `promise`, and `scope`")?;
            }
            SceneKind::Headline => {
                need_prop(s.value.is_some() && !s.label.is_empty(), "headline scene requires `value <claim>` and `label`")?
            }
            SceneKind::Number => {
                need_prop(!s.highlight.is_empty() && !s.label.is_empty(), "number scene requires `highlight` and `label`")?
            }
            SceneKind::Map => need_prop(!s.figures.is_empty(), "map scene requires an embedded `figure ... as map \"br-uf\"`")?,
            SceneKind::MunicipalMap => need_prop(
                s.uf.is_some() && !s.figures.is_empty(),
                "municipal_map scene requires `uf \"XX\"` and an embedded `figure`",
            )?,
            SceneKind::City => need_prop(
                s.entity_key.is_some() && s.entity_in.is_some() && s.before.is_some() && s.after.is_some() && s.change.is_some(),
                "city scene requires `entity key \"...\" in <universe>`, `before`, `after`, and `change`",
            )?,
            SceneKind::Ranking => {
                need_prop(!s.figures.is_empty(), "ranking scene requires an embedded `figure` (`as diverging` or `as race`)")?
            }
            SceneKind::Method => need_prop(
                s.part.is_some()
                    && !s.whole.is_empty()
                    && !s.part_name.is_empty()
                    && !s.rest_name.is_empty()
                    && !s.label.is_empty(),
                "method scene requires `part`, `whole`, `names part ... rest ...`, and `label`",
            )?,
            SceneKind::Verdict => {
                let ok = seen_verdict_state && s.verdict.as_ref().is_some_and(|v| !v.statement.is_empty() && !v.of.is_empty());
                need_prop(ok, "verdict scene requires `statement`, `of <claim>`, and `state`")?;
            }
            SceneKind::Limits => {
                let ok = s.limits.as_ref().is_some_and(|l| !l.items.is_empty());
                need_prop(ok, "limits scene requires at least one `item ... because ...`")?;
            }
            SceneKind::Chart => {
                need_prop(!s.figures.is_empty() && !s.label.is_empty(), "chart scene requires an embedded `figure` and `label`")?
            }
            SceneKind::Trace => need_prop(!s.trace_steps.is_empty(), "trace scene requires at least one `step`")?,
            SceneKind::Windows => need_prop(!s.windows.is_empty(), "windows scene requires at least one `window`")?,
            SceneKind::Chat => {
                need_prop(!s.header.is_empty() && !s.question.is_empty(), "chat scene requires `header` and `question`")?
            }
            SceneKind::Terminal => need_prop(
                !s.header.is_empty() && !s.lines.is_empty(),
                "terminal scene requires `header` and at least one `line`",
            )?,
            SceneKind::Cta => {
                let ok = s.cta.as_ref().is_some_and(|c| {
                    (c.from_book || (!c.book_title.is_empty() && c.cover.is_some()))
                        && !c.offer.is_empty()
                        && !c.button.is_empty()
                });
                need_prop(ok, "cta scene requires (`from_book` or `book_title`+`cover`), `offer`, and `button`")?;
            }
            SceneKind::Closing => need_prop(!s.closing_cta.is_empty(), "closing scene requires `cta`")?,
        }
        Ok(s)
    }

    // ---- a block
    fn block(&mut self) -> Read<Block> {
        let head = self.next();
        let kind = if head.kind == T::Name { head.text.as_str() } else { "" };
        let mut written = None;
        let block = |id, body| Block {
            id,
            body,
            comments: vec![],
            line: head.line,
            written: None,
            entities: IndexMap::new(),
            inside: IndexMap::new(),
        };
        let out = match kind {
            "defaults" => {
                let (source, by) = self.credit()?;
                block(String::new(), Body::Defaults { source, by })
            }
            "named" => {
                let at = self.token().clone();
                let names = self.list(|p| p.string("a name with a number in it"))?;
                if let Some((n, why)) = names.iter().find_map(|n| Some((n, not_a_name(n)?))) {
                    return Self::fail_at("E003", format!("\"{n}\" {why}"), &at);
                }
                if let Some(n) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)).map(|(_, n)| n) {
                    return Self::fail_at("E204", format!("\"{n}\" is named twice"), &at);
                }
                block(String::new(), Body::Named(names))
            }
            "import" => {
                if self.token().kind == T::String {
                    let path = self.string("a file path")?;
                    block(path.clone(), Body::Import { path })
                } else {
                    let at = self.token().clone();
                    let name = self.name("a file between quotes, or the name of a package")?;
                    match crate::pack::import(&name, &self.vocabulary.packages) {
                        Ok(x) => block(name, Body::Package(x)),
                        Err(why) => return Self::fail_at("E203", why, &at),
                    }
                }
            }
            "package" => {
                let at = self.token().clone();
                let id = self.name("the name of the package")?;
                if !crate::pack::is_name(&id) {
                    let why = "a package is named with small letters, digits and \"_\", with dots between";
                    return Self::fail_at("E003", why, &at);
                }
                self.need("version")?;
                let version = self.version()?;
                let about = if self.word("about") { self.in_languages("what the package has")? } else { Names::new() };
                let mut needs = IndexMap::new();
                while self.word("needs") {
                    let name = self.name("a package")?;
                    needs.insert(name, self.version()?);
                }
                block(id, Body::Manifest(Manifest { version, about, needs }))
            }
            "section" => {
                let id = self.name("a section")?;
                block(id, Body::Section(self.section()?))
            }
            "part" => {
                let id = self.name("a part")?;
                block(id, Body::Part(self.part()?))
            }
            "psefo" => {
                let id = self.name("a passage")?;
                block(id, Body::Psefo(self.psefo()?))
            }
            "video" => {
                let id = self.name("a video")?;
                block(id, Body::Video(self.video()?))
            }
            "scene" => {
                let id = self.name("a scene")?;
                block(id, Body::Scene(Box::new(self.scene()?)))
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
            "ask" => {
                let id = self.name("an id")?;
                let places = self.list.iter().filter(|t| t.kind == T::Mark && t.text == "?").count();
                if places > 1 {
                    return self.fail("E002", "a question has one \"?\": ask twice");
                }
                self.asking = true;
                if self.token().kind == T::End {
                    return self.fail("E103", "the question asks nothing");
                }
                let e = self.question()?;
                self.asking = false;
                block(id, Body::Ask(e))
            }
            "cited" | "unchecked" => {
                let id = self.name("an id")?;
                // what is cited may be a day, or the words of the source ("12.527", "art. 5"), for the text to print;
                // nothing here checks them
                let mut number = None;
                let value = if kind != "cited" || self.token().kind == T::End || self.is_word(0, "source") {
                    None
                } else if self.token().kind == T::String {
                    let at = self.token().clone();
                    let words = self.string("the words of the source")?;
                    // 04/10/2026 is two days: a day is written as a day, never as words
                    let numeric: Vec<&str> = words.trim().split(['/', '-', '.']).collect();
                    if numeric.len() == 3
                        && numeric.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
                        && numeric.iter().any(|x| x.len() == 4)
                    {
                        return Self::fail_at("E002", format!("expected a whole date (2026-11-18), found \"{words}\""), &at);
                    }
                    if words.trim().is_empty() {
                        return self.fail("E002", "what is cited is empty: write the words of the source, or none");
                    }
                    Some(words.into())
                } else if self.token().kind == T::Number {
                    // a number, for each language to print its own way: 40.5 is 40,5 to a reader of Portuguese
                    number = Some(self.printed()?);
                    None
                } else {
                    Some(self.day()?.into())
                };
                let origin = self.origin()?;
                let proved_in = if kind == "cited" && self.word("proved_in") {
                    let book = self.name("the name of the book that proves it")?;
                    self.need("claim")?;
                    Some(ProvedIn { book, claim: self.name("the claim of that book")? })
                } else {
                    None
                };
                let (reason, notes) = (self.string_after("because", "the reason")?, self.notes()?);
                if kind == "cited" && origin.source.is_none() {
                    return self.fail("E103", "a cited sentence needs its source");
                }
                if kind == "unchecked" && reason.is_none() {
                    return self.fail("E103", "an unchecked sentence needs its reason: because \"…\"");
                }
                if number.as_ref().is_some_and(|n| n.percent) {
                    return self.fail("E201", "\"%\" in a cited number: the text prints it, after the number");
                }
                let cited = number.map_or_else(Entry::default, |n| Entry {
                    exact: n.exact,
                    decimals: n.decimals,
                    value: Some(serde_json::json!(n.value)),
                    ..Entry::default()
                });
                let value = value.or_else(|| cited.value.clone());
                block(
                    id,
                    Body::Entry(Entry {
                        kind: if kind == "cited" { Kind::Cited } else { Kind::Unchecked },
                        value,
                        origin,
                        reason,
                        notes,
                        proved_in,
                        ..cited
                    }),
                )
            }
            "concluded" => {
                let id = self.name("an id")?;
                let rule = if self.word("by") { Some(self.name("a rule")?) } else { None };
                self.need_or(
                    "from",
                    "E103",
                    "a conclusion says what it is drawn from: concluded ID from CLAIM, CLAIM because \"…\"",
                )?;
                let premises = self.list(|p| p.name("a statement"))?;
                let unless = if self.word("unless") { self.list(|p| p.name("a statement"))? } else { vec![] };
                let reason = self.string_after("because", "how it follows")?;
                if rule.is_none() && reason.as_ref().is_none_or(|r| r.trim().is_empty()) {
                    return self.fail("E103", "a conclusion says how it follows: by RULE, or because \"…\"");
                }
                let notes = self.notes()?;
                block(id, Body::Entry(Entry { kind: Kind::Concluded, rule, premises, unless, reason, notes, ..Entry::default() }))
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
            "kind" => {
                let id = self.name("a name")?;
                self.need("name")?;
                let name = self.in_languages("the name of the kind")?;
                let short = match self.word("short") {
                    true if self.token().kind == T::String => Some(Short::One(self.string("the short name")?)),
                    true => Some(Short::Each(self.in_languages("the short name")?)),
                    false => None,
                };
                let number = if self.word("number") { self.in_languages("what comes before the number")? } else { Names::new() };
                let of = if self.word("of") { self.in_languages("what goes before it")? } else { Names::new() };
                block(id, Body::Kind(ThingKind { name, short, number, of, also: self.also()? }))
            }
            "relation" => {
                let at = self.token().clone();
                let id = self.name("a name")?;
                if ["full", "of", "also", "source", "link", "accessed", "book", "from", "until", "deprecated", "note"]
                    .contains(&id.as_str())
                {
                    return Self::fail_at(
                        "E003",
                        format!("a relation is not named {id}: a thing has a line with that word"),
                        &at,
                    );
                }
                self.need("from")?;
                let from = self.list(|p| p.name("a kind"))?;
                self.need("to")?;
                let to = self.list(|p| p.name("a kind"))?;
                self.need("says")?;
                let says = self.in_languages("what the relation says")?;
                let inverse = if self.word("inverse") {
                    let name = self.name("the name of the relation from its other side")?;
                    Some(Inverse { name, says: self.in_languages("what the relation says from its other side")? })
                } else {
                    None
                };
                block(id, Body::Relation(Tie { from, to, says, inverse }))
            }
            "rule" => {
                let id = self.name("a name")?;
                let mut when = vec![];
                while self.word("when") {
                    when.push(if self.word("by") {
                        let by = self.name("a rule")?;
                        let with = self.filter()?;
                        Needed::Concluded { by, with: with.into_iter().collect() }
                    } else {
                        Needed::Claim(Box::new(self.statement()?))
                    });
                }
                if when.is_empty() {
                    return self.fail("E103", "a rule says what it needs: when CLAIM, with \"?a\" for any value");
                }
                self.need("says")?;
                let says = self.in_languages("what follows")?;
                let because = self.string_after("because", "why it follows")?.filter(|b| !b.trim().is_empty());
                let Some(because) = because else {
                    return self.fail("E103", "a rule says why it is taken as true: because \"…\"");
                };
                block(id, Body::Rule(Rule { when, says, because }))
            }
            "thing" => {
                let id = self.name("a name")?;
                self.need("is")?;
                let kind = self.name("a kind")?;
                let is = self.string("its number or its name")?;
                // `of lei_1` is the whole it is in, and `of pt "da"` is what goes before its name
                let whole = self.is_word(0, "of") && self.ahead(2).kind != T::String;
                let of = if whole && self.word("of") { Some(self.name("the thing it is a part of")?) } else { None };
                let full = if self.word("full") { self.in_languages("its whole name")? } else { Names::new() };
                let before = if self.word("of") { self.in_languages("what goes before it")? } else { Names::new() };
                let also = self.also()?;
                let origin = self.origin()?;
                if origin.source.is_none() {
                    return self.fail("E103", "a thing says where it is read: source \"…\"");
                }
                let book = if self.word("book") { Some(self.name("the name of a book")?) } else { None };
                let from = if self.word("from") { Some(self.day()?) } else { None };
                let at = self.token().clone();
                let until = if self.word("until") { Some(self.day()?) } else { None };
                if let (Some(first), Some(last)) = (&from, &until)
                    && last < first
                {
                    return Self::fail_at("E003", format!("{id} ends on {last}, before it begins on {first}"), &at);
                }
                let deprecated = if self.word("deprecated") {
                    let instead = if self.word("use") { Some(self.name("the thing to say in its place")?) } else { None };
                    self.need("because")?;
                    Some(Deprecated { instead, because: self.string("why no text says it any more")? })
                } else {
                    None
                };
                let notes = self.notes()?;
                let mut relations = IndexMap::new();
                while matches!(self.token().kind, T::Name | T::Quoted) {
                    let at = self.next();
                    let ends =
                        self.list(|p| if p.token().kind == T::String { p.string("a thing") } else { p.name("a thing") })?;
                    if relations.insert(at.text.clone(), ends).is_some() {
                        return Self::fail_at("E204", format!("{} is given twice: one line has all its things", at.text), &at);
                    }
                }
                block(
                    id,
                    Body::Thing(Thing {
                        kind,
                        is,
                        of,
                        full,
                        before,
                        also,
                        origin,
                        book,
                        from,
                        until,
                        deprecated,
                        notes,
                        relations,
                    }),
                )
            }
            "queried" => {
                let id = self.name("an id")?;
                // what the query answers: a number, or a name between quotes
                let (kind, value, exact, decimals) = if self.token().kind == T::String {
                    (Kind::Label, self.string("the name")?.into(), None, None)
                } else {
                    let p = self.printed()?;
                    (Kind::Number, Num(p.value).json(), p.exact, p.decimals)
                };
                let mut e = Entry {
                    kind,
                    value: Some(value),
                    exact,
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
                if e.query.as_deref().is_none_or(|s| s.trim().is_empty()) {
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
                    exact: p.exact,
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
                let original = self.lang_name()?;
                let contains = if self.word("contains") { self.list(|p| p.name("a part or a section"))? } else { vec![] };
                let front = Box::new(self.front()?);
                block(id, Body::Book { original, front, contains })
            }
            "prelude" => {
                let id = self.string("its name")?;
                match self.string_after("sql", "what runs")? {
                    Some(sql) if !sql.trim().is_empty() => block(id, Body::Prelude { sql }),
                    _ => return self.fail("E103", "a prelude shows what runs: \"sql\" and the text below it"),
                }
            }
            "database" => {
                let id = self.string("its version")?;
                block(id, Body::Database(self.database()?))
            }
            "source" => {
                let id = self.name("its name")?;
                block(id, Body::Source(self.external()?))
            }
            "dataset" => {
                let id = self.string("its name")?;
                block(id, Body::Dataset(self.dataset()?))
            }
            "record" => {
                let id = self.name("the id of a claim")?;
                block(id, Body::Record(self.record()?))
            }
            _ if crate::desk::sheet(kind).is_some() => {
                let sheet = crate::desk::sheet(kind).unwrap();
                let id = if sheet.quoted { self.string("its path")? } else { self.name("its name")? };
                let desk = self.desk(sheet)?;
                if let Some(why) = crate::desk::invalid(&desk) {
                    return Self::fail_at("E003", why, &head);
                }
                block(id, Body::Desk(desk))
            }
            _ => {
                let desk = crate::desk::SHEETS.iter().map(|s| s.kind);
                let near = nearest(
                    &head.text,
                    [
                        "claim",
                        "ask",
                        "cited",
                        "unchecked",
                        "gap",
                        "concluded",
                        "defaults",
                        "named",
                        "import",
                        "section",
                        "part",
                        "psefo",
                        "video",
                        "scene",
                        "period",
                        "universe",
                        "measure",
                        "term",
                        "kind",
                        "relation",
                        "thing",
                        "rule",
                        "prelude",
                        "database",
                        "source",
                        "dataset",
                        "record",
                        "queried",
                        "editorial",
                        "book",
                    ]
                    .into_iter()
                    .chain(desk.clone()),
                );
                return Self::fail_at(
                    "E002",
                    format!(
                        "a block starts with claim, ask, cited, unchecked, gap, defaults, named, import, part, section, psefo, video, scene, period, universe, measure, term, kind, relation, thing, rule, prelude, database, source, dataset, record, queried, editorial, book, {}, not {}{}",
                        desk.collect::<Vec<_>>().join(", "),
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
            None => Ok(Block {
                written,
                entities: std::mem::take(&mut self.entities),
                inside: std::mem::take(&mut self.inside),
                ..out
            }),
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

const VOCABULARY: [&str; 10] = ["period", "universe", "measure", "term", "named", "dataset", "kind", "relation", "thing", "rule"];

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
    for step in 0..5 {
        if step == 2 {
            // Derived measures may depend on earlier derived measures in the same file; resolve to a fixed point.
            let mut pending: Vec<usize> = groups
                .iter()
                .enumerate()
                .filter_map(|(i, g)| {
                    (g[0].text == "measure" && g.get(2).is_some_and(|t| t.kind == T::Name && t.text == "is")).then_some(i)
                })
                .collect();
            loop {
                let reading = vocabulary.clone();
                let mut next_pending = vec![];
                let mut round_problems = vec![];
                let mut progressed = false;
                for i in pending {
                    let g = &groups[i];
                    let last = g.last().unwrap();
                    let mut list = g.clone();
                    list.push(Token {
                        kind: T::End,
                        text: String::new(),
                        line: last.line,
                        column: last.column + last.width,
                        width: 0,
                    });
                    match (Parser {
                        list,
                        at: 0,
                        vocabulary: &reading,
                        rows,
                        unread,
                        entities: IndexMap::new(),
                        inside: IndexMap::new(),
                        asking: false,
                    })
                    .block()
                    {
                        Ok(b) => {
                            if let Body::Measure(m) = &b.body {
                                vocabulary.measures.insert(b.id.clone(), m.clone());
                            }
                            blocks[i] = Some(b);
                            progressed = true;
                        }
                        Err(p) => {
                            next_pending.push(i);
                            round_problems.push(p);
                        }
                    }
                }
                if !progressed {
                    problems.extend(round_problems);
                    break;
                }
                pending = next_pending;
                if pending.is_empty() {
                    break;
                }
            }
            continue;
        }
        let reading = vocabulary.clone();
        for (i, g) in groups.iter().enumerate() {
            let kind = g[0].text.as_str();
            let is_derived = kind == "measure" && g.get(2).is_some_and(|t| t.kind == T::Name && t.text == "is");
            let mine = match step {
                0 => ["import", "period", "universe", "named", "dataset", "kind", "relation", "thing"].contains(&kind),
                1 => kind == "measure" && !is_derived,
                3 => kind == "term" || kind == "rule",
                _ => !VOCABULARY.contains(&kind),
            };
            if !mine {
                continue;
            }
            let last = g.last().unwrap();
            let mut list = g.clone();
            list.push(Token { kind: T::End, text: String::new(), line: last.line, column: last.column + last.width, width: 0 });
            match (Parser {
                list,
                at: 0,
                vocabulary: &reading,
                rows,
                unread,
                entities: IndexMap::new(),
                inside: IndexMap::new(),
                asking: false,
            })
            .block()
            {
                Ok(b) => blocks[i] = Some(b),
                Err(p) => problems.push(p),
            }
        }
        vocabulary.extend(&Document { blocks: blocks.iter().flatten().cloned().collect(), trailing: vec![] }.vocabulary());
    }
    for (i, r) in crate::thing::undeclared(&blocks, &vocabulary) {
        problems.push(Problem { code: r.code, line: groups[i][0].line, column: groups[i][0].column, message: r.why })
    }
    // what two packages say of one name is one thing: the second would change the words of the first
    let mut brought = outer.clone();
    for (b, g) in blocks.iter().zip(&groups) {
        let Some(Block { body: Body::Package(x), .. }) = b else { continue };
        if let Some(name) = crate::pack::clash(&brought, &x.words) {
            let message = format!("{name} of {} is not the {name} that is already here", x.package.name);
            problems.push(Problem { code: "E204", line: g[0].line, column: g[0].column, message })
        }
        brought.extend(&x.words)
    }
    // one meaning a name, here and in the dictionary
    let mut seen: HashSet<String> = HashSet::new();
    seen.extend(outer.periods.keys().map(|k| format!("period {k}")));
    seen.extend(outer.universes.keys().map(|k| format!("universe {k}")));
    seen.extend(outer.measures.keys().map(|k| format!("measure {k}")));
    seen.extend(outer.terms.keys().map(|k| format!("term {k}")));
    seen.extend(outer.kinds.keys().map(|k| format!("kind {k}")));
    seen.extend(outer.rules.keys().map(|k| format!("rule {k}")));
    seen.extend(outer.relations.keys().map(|k| format!("relation {k}")));
    seen.extend(outer.things.keys().map(|k| format!("thing {k}")));
    for b in blocks.iter().flatten() {
        let Body::Package(x) = &b.body else { continue };
        let v = &x.words;
        seen.extend(v.kinds.keys().map(|k| format!("kind {k}")));
        seen.extend(v.relations.keys().map(|k| format!("relation {k}")));
        seen.extend(v.things.keys().map(|k| format!("thing {k}")));
    }
    for (b, g) in blocks.iter().zip(&groups) {
        let Some(b) = b else { continue };
        let kind = match b.body {
            Body::Defaults { .. } | Body::Import { .. } | Body::Package(_) | Body::Named(_) => continue,
            Body::Entry(_) => "claim",
            Body::Ask(_) => "ask",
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
