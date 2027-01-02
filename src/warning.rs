//! What is not wrong and somebody has to look at, by kind; and the short answer of a check, for who reads it in pages: the
//! counts, what is wrong, then the warnings of each kind together.
use crate::{Evaluation, Verdict};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::fmt;

/// The kinds, in the order they are read: what may make a number wrong first, then the words, then what is left to do.
pub const KINDS: [(&str, &str); 21] = [
    ("lost", "a cell that prints empty although the data have its value"),
    ("premise", "a conclusion drawn from what does not hold"),
    ("rounded", "a column that was rounded before it was frozen"),
    ("control", "a total that is not the published one, inside what was declared"),
    ("series", "two values of a series from two sources, put side by side"),
    ("tie", "a query that keeps the first rows of an order with ties"),
    ("query", "a dataset whose query reads only itself"),
    ("figure", "a figure that cannot be drawn whole"),
    ("table", "a table or a dossier with a cell without a value"),
    ("source", "what is shown without a source for its reader"),
    ("cited", "a number cited as words, which every language prints alike"),
    ("raw", "a raw word shown to the reader"),
    ("size", "a size in words that no statement of its sentence has"),
    ("word", "a strong word with no statement behind it"),
    ("translation", "a translation of an older text"),
    ("glossary", "a term said with another word"),
    ("correction", "a correction that was not made"),
    ("question", "a question with no answer"),
    ("review", "a review with something open"),
    ("import", "something of a package that no text says"),
    ("deprecated", "a thing said by a name that texts stop using"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub kind: &'static str,
    pub text: String,
}
impl Warning {
    pub fn new(kind: &'static str, text: String) -> Self {
        debug_assert!(KINDS.iter().any(|(k, _)| *k == kind), "{kind}");
        Self { kind, text }
    }
}
impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// How many lines a page has.
pub const PAGE: usize = 20;
/// What a page of a check is asked with: one kind of warning or all, and which page, from 1.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub kind: Option<String>,
    pub page: usize,
}
/// A page of a check.
pub struct Brief {
    pub ok: bool,
    pub counts: [usize; 3],
    pub kinds: IndexMap<&'static str, usize>,
    pub lines: Vec<(&'static str, String)>,
    pub page: usize,
    pub pages: usize,
}
/// The counts are always of the whole book. What is wrong comes first, on every kind asked for.
pub fn brief(answers: &IndexMap<String, Evaluation>, warnings: &[Warning], asked: &Asked) -> Result<Brief, String> {
    if let Some(k) = asked.kind.as_ref().filter(|k| !KINDS.iter().any(|(x, _)| x == k)) {
        let all = KINDS.iter().map(|(k, why)| format!("  {k:<12} {why}")).collect::<Vec<_>>().join("\n");
        return Err(format!("no warning is of the kind \"{k}\". The kinds are\n{all}"));
    }
    let count = |v| answers.values().filter(|a| a.verdict == v).count();
    let counts = [count(Verdict::True), count(Verdict::False), count(Verdict::Unproven)];
    let mut lines: Vec<(&'static str, String)> = vec![];
    for (verdict, said) in [(Verdict::False, "false"), (Verdict::Unproven, "unproven")] {
        for (id, a) in answers.iter().filter(|(_, a)| a.verdict == verdict) {
            let why = a.reasons.iter().chain(&a.evidence).next().map(|w| format!(" ({w})")).unwrap_or_default();
            lines.push((said, format!("{id}: {}{why}", a.result)))
        }
    }
    let mut kinds = IndexMap::new();
    for (kind, _) in KINDS {
        let of: Vec<_> = warnings.iter().filter(|w| w.kind == kind).collect();
        if of.is_empty() {
            continue;
        }
        kinds.insert(kind, of.len());
        if asked.kind.as_deref().is_none_or(|k| k == kind) {
            lines.extend(of.into_iter().map(|w| (kind, w.text.clone())))
        }
    }
    let pages = lines.len().div_ceil(PAGE).max(1);
    let page = asked.page.max(1);
    if page > pages {
        return Err(format!("there is no page {page}: the last one is {pages}"));
    }
    let lines = lines.into_iter().skip((page - 1) * PAGE).take(PAGE).collect();
    Ok(Brief { ok: counts[0] == answers.len(), counts, kinds, lines, page, pages })
}
impl Brief {
    pub fn json(&self) -> Value {
        let [yes, no, open] = self.counts;
        let lines: Vec<_> = self.lines.iter().map(|(kind, text)| json!({ "kind": kind, "text": text })).collect();
        json!({
            "ok": self.ok,
            "summary": { "total": yes + no + open, "true": yes, "false": no, "unproven": open },
            "warnings": self.kinds,
            "page": self.page,
            "pages": self.pages,
            "lines": lines
        })
    }
}
impl fmt::Display for Brief {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [yes, no, open] = self.counts;
        writeln!(f, "{yes} true, {no} false, {open} unproven")?;
        if !self.kinds.is_empty() {
            let each: Vec<_> = self.kinds.iter().map(|(k, n)| format!("{n} {k}")).collect();
            writeln!(f, "warnings: {}", each.join(", "))?
        }
        let mut last = "";
        for (kind, text) in &self.lines {
            if *kind != last {
                writeln!(f, "\n{kind}")?;
                last = kind
            }
            writeln!(f, "  {}", text.replace('\n', " "))?
        }
        if self.pages > 1 {
            write!(f, "\npage {} of {}", self.page, self.pages)?;
            if self.page < self.pages {
                write!(f, ": --page {} for the next", self.page + 1)?
            }
            writeln!(f)?
        }
        Ok(())
    }
}
