//! Text → tree. Recursive descent, one token ahead (two in a filter). A problem ends its block and the next one is still
//! read, so a text shows all its problems at once. The vocabulary is read before the claims, wherever it is in the text.
mod block;
mod book;
mod claims;
mod data;
mod desk;
mod figure;
mod library;
mod passage;
mod scene;
mod scene_check;
mod sourced;
mod table;
mod video;
mod words;

use crate::lexer::{Kind as T, Problem, Token, tokens};
use crate::model::*;
use crate::rows::{Rows, keys_of, text};
use crate::typed;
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
pub fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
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
        } else if allow_range && self.is_word(0, "contains") {
            self.next();
            let at = self.token().clone();
            let piece = self.string("a piece of the text")?;
            if crate::rows::folded(&piece).trim().is_empty() {
                return Self::fail_at("E003", "a search needs a piece of the text: contains \"harb\"", &at);
            }
            serde_json::json!({ "contains": piece })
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

    // ---- video and scene blocks
    fn lang_name(&mut self) -> Read<String> {
        if !self.is_language() {
            return self.fail("E002", format!("expected a language tag (e.g. pt, en), found {}", self.seen()));
        }
        Ok(self.next().text)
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

const VOCABULARY: [&str; 12] =
    ["period", "universe", "measure", "term", "named", "dataset", "kind", "relation", "pronunciation", "thing", "series", "rule"];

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
    let mut catalogue = crate::catalogue::Catalogue::default();
    for step in 0..5 {
        // rows that are kept open bring the tables of things
        if step >= 2 && catalogue.is_empty() && !rows.is_some_and(|r| r.ready().is_some()) {
            catalogue = crate::catalogue::Catalogue::of(&vocabulary)
        }
        let over = rows.map(|r| catalogue.over(r));
        let rows = if catalogue.is_empty() { rows } else { over.as_ref().map(|o| o as &dyn Rows) };
        if step == 2 {
            // Derived measures may depend on earlier derived measures in the same file; resolve to a fixed point.
            let mut pending: Vec<usize> = groups
                .iter()
                .enumerate()
                .filter_map(|(i, g)| {
                    (g[0].text == "measure" && g.get(2).is_some_and(|t| t.kind == T::Name && t.text == "is")).then_some(i)
                })
                .collect();
            while !pending.is_empty() {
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
            }
            continue;
        }
        let mut now = vec![];
        for (i, g) in groups.iter().enumerate() {
            let kind = g[0].text.as_str();
            let is_derived = kind == "measure" && g.get(2).is_some_and(|t| t.kind == T::Name && t.text == "is");
            let mine = match step {
                0 => ["import", "period", "universe", "named", "dataset", "kind", "relation", "pronunciation", "thing", "series"]
                    .contains(&kind),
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
                vocabulary: &vocabulary,
                rows,
                unread,
                entities: IndexMap::new(),
                inside: IndexMap::new(),
                asking: false,
            })
            .block()
            {
                Ok(b) => {
                    blocks[i] = Some(b);
                    now.push(i)
                }
                Err(p) => problems.push(p),
            }
        }
        define(&mut vocabulary, now.iter().filter_map(|i| blocks[*i].as_ref()));
    }
    for (i, r) in crate::thing::undeclared(&blocks, &vocabulary) {
        problems.push(Problem { code: r.code, line: groups[i][0].line, column: groups[i][0].column, message: r.why })
    }
    for (i, b) in blocks.iter().enumerate() {
        let Some(Block { body: Body::Universe(u), .. }) = b else { continue };
        for k in u.kinds.iter().filter(|k| !vocabulary.kinds.contains_key(*k)) {
            let near = || hint(nearest(k, vocabulary.kinds.keys().map(String::as_str)));
            let help = crate::pack::offer_kind(k, &vocabulary).unwrap_or_else(near);
            let at = groups[i].iter().rfind(|t| t.text == *k).unwrap_or(&groups[i][0]);
            problems.push(Problem {
                code: "E203",
                line: at.line,
                column: at.column,
                message: format!("there is no kind \"{k}\"{help}"),
            })
        }
    }
    for (i, b) in blocks.iter().enumerate() {
        let Some(Block { body: Body::Series(s), .. }) = b else { continue };
        let of = std::slice::from_ref(&s.of);
        let wrong = if vocabulary.kinds.contains_key(&s.of) {
            let other = s.points.keys().find(|t| typed::thing(&vocabulary, of, t).is_none());
            other.map(|t| {
                let near = || hint(nearest(t, typed::things(&vocabulary, of).map(|(i, _)| i)));
                let is = vocabulary.things.get(t).map(|x| format!(": it is {}", x.kind));
                let help = crate::pack::offer(t, &vocabulary).or(is).unwrap_or_else(near);
                (t, format!("\"{t}\" is no {}{help}", s.of))
            })
        } else {
            let near = || hint(nearest(&s.of, vocabulary.kinds.keys().map(String::as_str)));
            let help = crate::pack::offer_kind(&s.of, &vocabulary).unwrap_or_else(near);
            Some((&s.of, format!("there is no kind \"{}\"{help}", s.of)))
        };
        if let Some((name, message)) = wrong {
            let at = groups[i].iter().skip(2).find(|t| t.text == *name).unwrap_or(&groups[i][0]);
            problems.push(Problem { code: "E203", line: at.line, column: at.column, message })
        }
    }
    for (i, b) in blocks.iter().enumerate() {
        let (data, joins) = match b.as_ref().map(|b| &b.body) {
            Some(Body::Universe(u)) => (&u.data, &u.joins),
            Some(Body::Measure(m)) => (&m.data, &m.joins),
            _ => continue,
        };
        for data in [data].into_iter().chain(joins.iter().map(|j| &j.table)) {
            let Some((name, message)) = crate::catalogue::unknown(&vocabulary, data) else { continue };
            let at = groups[i].iter().find(|t| t.text == name).unwrap_or(&groups[i][0]);
            problems.push(Problem { code: "E203", line: at.line, column: at.column, message })
        }
    }
    for (i, message) in crate::speech::twice(&blocks, outer) {
        problems.push(Problem { code: "E204", line: groups[i][0].line, column: groups[i][0].column, message })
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
    // a series is a measure and a universe too
    let of_series = |k: &str| ["series", "measure", "universe"].map(|what| format!("{what} {k}"));
    // one meaning a name, here and in the dictionary
    let mut seen: HashSet<String> = HashSet::new();
    seen.extend(outer.periods.keys().map(|k| format!("period {k}")));
    seen.extend(outer.universes.keys().map(|k| format!("universe {k}")));
    seen.extend(outer.measures.keys().map(|k| format!("measure {k}")));
    seen.extend(outer.terms.keys().map(|k| format!("term {k}")));
    seen.extend(outer.kinds.keys().map(|k| format!("kind {k}")));
    seen.extend(outer.rules.keys().map(|k| format!("rule {k}")));
    seen.extend(outer.relations.keys().map(|k| format!("relation {k}")));
    seen.extend(outer.pronunciations.keys().map(|k| format!("pronunciation {k}")));
    seen.extend(outer.things.keys().map(|k| format!("thing {k}")));
    for b in blocks.iter().flatten() {
        let Body::Package(x) = &b.body else { continue };
        let v = &x.words;
        seen.extend(v.kinds.keys().map(|k| format!("kind {k}")));
        seen.extend(v.relations.keys().map(|k| format!("relation {k}")));
        seen.extend(v.pronunciations.keys().map(|k| format!("pronunciation {k}")));
        seen.extend(v.things.keys().map(|k| format!("thing {k}")));
        seen.extend(v.series.keys().flat_map(|k| of_series(k)));
    }
    for (b, g) in blocks.iter().zip(&groups) {
        let Some(b) = b else { continue };
        if let Body::Series(_) = b.body {
            if let Some(key) = of_series(&b.id).iter().find(|k| seen.contains(*k)) {
                problems.push(Problem {
                    code: "E204",
                    line: g[0].line,
                    column: g[0].column,
                    message: format!("{key} is defined twice: a series is a measure and a universe with its name"),
                })
            }
            seen.extend(of_series(&b.id));
            continue;
        }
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
