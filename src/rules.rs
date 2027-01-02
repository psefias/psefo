//! The rules of the core over a whole text, and what each block reads.
use crate::lexer::Problem;
use crate::model::*;
use indexmap::IndexMap;
pub use psefo_core::rules::*;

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
        Body::Series(s) => names(&s.name),
        Body::Pronunciation(p) => crate::speech::invalid(p),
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

/// What the blocks of a book read of the vocabulary.
pub trait Reads: Sized {
    fn of_table(t: &Table, terms: &IndexMap<String, Term>) -> Self;
    fn of_dossier(d: &Dossier, terms: &IndexMap<String, Term>) -> Self;
    fn of_figure(f: &Figure) -> Self;
}
impl Reads for Use {
    fn of_table(t: &Table, terms: &IndexMap<String, Term>) -> Self {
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
    fn of_dossier(d: &Dossier, terms: &IndexMap<String, Term>) -> Self {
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
    fn of_figure(f: &Figure) -> Self {
        let mut u = Self::default();
        f.scalars().for_each(|s| u.scalar(s));
        u
    }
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
