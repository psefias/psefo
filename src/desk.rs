//! What the people who make a book keep of it: glossary, reviews, corrections, questions, pitch, plan, products, scripts,
//! files and pictures. No number is claimed here and no reader sees it. One table says the words of every block and what
//! each one takes: the reader of the text, its writer, the tree and the editor all follow it.
use crate::{
    book::Book,
    model::{Block, Body},
    prints,
    rows::Rows,
    warning::Warning,
};
use indexmap::IndexMap;
use serde_json::Value;
use std::path::{Component, Path};

/// What a word takes after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    /// Nothing: the word is the whole of it.
    Nothing,
    Text,
    Texts,
    /// `pt "…" en "…"`.
    Said,
    /// `pt "…", "…" en "…"`: more than one form in a language.
    Forms,
    Name,
    Day,
    Print,
    Integer,
    OneOf(&'static [&'static str]),
    /// The text below, as it is.
    Code,
}
/// A word that may follow the value of a line, in this order.
pub struct Then {
    pub word: &'static str,
    pub takes: Takes,
    pub needed: bool,
}
pub struct Line {
    pub word: &'static str,
    pub takes: Takes,
    pub then: &'static [Then],
    pub needed: bool,
    pub many: bool,
}
pub struct Sheet {
    pub kind: &'static str,
    /// Its name is written between quotes: the path of a file.
    pub quoted: bool,
    pub lines: &'static [Line],
}
/// The lines of a block, by word, each as it was written: its value is under `value`, the rest under their words.
pub type Lines = IndexMap<String, Vec<IndexMap<String, Value>>>;
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub kind: &'static str,
    pub lines: Lines,
}
impl Desk {
    pub fn all(&self, word: &str) -> &[IndexMap<String, Value>] {
        self.lines.get(word).map_or(&[], Vec::as_slice)
    }
    pub fn text(&self, word: &str) -> Option<&str> {
        self.all(word).first()?.get("value")?.as_str()
    }
}

pub const LANGUAGES: &[&str] = &["pt", "en", "es", "fr", "de"];
const fn may(word: &'static str, takes: Takes) -> Then {
    Then { word, takes, needed: false }
}
const fn must(word: &'static str, takes: Takes) -> Then {
    Then { word, takes, needed: true }
}
const fn line(word: &'static str, takes: Takes, then: &'static [Then]) -> Line {
    Line { word, takes, then, needed: false, many: false }
}
const fn many(word: &'static str, takes: Takes, then: &'static [Then]) -> Line {
    Line { word, takes, then, needed: false, many: true }
}
const fn needed(l: Line) -> Line {
    Line { needed: true, ..l }
}
const NOTE: Line = many("note", Takes::Text, &[]);
use Takes::*;

pub const SHEETS: &[Sheet] = &[
    Sheet {
        kind: "glossary",
        quoted: false,
        lines: &[many("entry", Forms, &[may("gloss", Nothing), may("because", Text)]), many("keep", Texts, &[]), NOTE],
    },
    Sheet {
        kind: "translation",
        quoted: false,
        lines: &[needed(many(
            "into",
            OneOf(LANGUAGES),
            &[must("from", Print), may("written_by", Text), may("reviewed_by", Text), may("at", Day)],
        ))],
    },
    Sheet {
        kind: "review",
        quoted: false,
        lines: &[
            needed(line("of", Name, &[])),
            needed(line("as", Name, &[])),
            needed(line("written_by", Text, &[must("at", Day)])),
            many(
                "finding",
                Text,
                &[
                    may("in", Name),
                    may("severity", OneOf(&["blocking", "serious", "minor"])),
                    must("state", OneOf(&["open", "fixed", "dismissed"])),
                    may("because", Text),
                ],
            ),
            line("verdict", OneOf(&["ready", "not_ready"]), &[]),
            NOTE,
        ],
    },
    Sheet {
        kind: "correction",
        quoted: false,
        lines: &[
            needed(line("of", Name, &[])),
            needed(line("was", Text, &[])),
            needed(line("now", Text, &[])),
            needed(line("because", Text, &[])),
            line("written_by", Text, &[may("at", Day)]),
        ],
    },
    Sheet {
        kind: "question",
        quoted: false,
        lines: &[
            needed(line("of", Name, &[])),
            needed(line("asks", Text, &[])),
            many("option", Text, &[]),
            line("answer", Text, &[must("written_by", Text), must("at", Day)]),
            NOTE,
        ],
    },
    Sheet {
        kind: "pitch",
        quoted: false,
        lines: &[
            line("shelf", Text, &[]),
            line("shape", Text, &[]),
            needed(line("central", Text, &[])),
            many("summary", Text, &[]),
            many("audience", Text, &[]),
            line("territory", Text, &[]),
            line("period", Text, &[]),
            line("unit", Text, &[]),
            many("outside", Text, &[]),
            many("question", Text, &[may("data", Texts), must("state", OneOf(&["exists", "partial", "missing"]))]),
            many("source", Text, &[may("link", Text)]),
            many("part", Text, &[may("chapters", Texts)]),
            many("lacks", Text, &[]),
            many("risk", Text, &[]),
            line("drawing", Text, &[]),
            line("trim", Text, &[]),
            line("words", Integer, &[]),
            line("approved_by", Text, &[must("at", Day)]),
            NOTE,
        ],
    },
    Sheet {
        kind: "plan",
        quoted: false,
        lines: &[line("words", Integer, &[]), many("says", Text, &[]), many("data", Texts, &[]), NOTE],
    },
    Sheet {
        kind: "listing",
        quoted: false,
        lines: &[
            line("imprint", Text, &[]),
            line("stage", Name, &[]),
            line("edition", Integer, &[may("revision", Integer)]),
            line("short", Said, &[]),
            line("long", Said, &[]),
            many("keyword", Said, &[]),
            many("subject", Text, &[must("scheme", Text)]),
            many("readers", Text, &[must("scheme", Text)]),
            line("cip", Text, &[]),
            many(
                "product",
                Text,
                &[
                    may("isbn", Text),
                    may("pages", Integer),
                    may("trim", Text),
                    may("published", Day),
                    may("accessible", Texts),
                    may("summary", Text),
                ],
            ),
            NOTE,
        ],
    },
    Sheet {
        kind: "jacket",
        quoted: false,
        lines: &[
            line("lead", Said, &[]),
            line("title", Said, &[]),
            line("under", Said, &[]),
            line("accent", Text, &[]),
            line("ink", Text, &[]),
            line("revision", Integer, &[]),
            many("art", Text, &[]),
            NOTE,
        ],
    },
    Sheet {
        kind: "collection",
        quoted: false,
        lines: &[
            needed(line("title", Said, &[])),
            line("under", Said, &[]),
            many("author", Text, &[]),
            line("license", Text, &[]),
            many("book", Name, &[may("volume", Integer)]),
            many(
                "volume",
                Text,
                &[
                    may("title", Text),
                    may("period", Text),
                    may("holds", Text),
                    may("pages", Integer),
                    may("spine", Text),
                    may("accent", Text),
                ],
            ),
            many("shop", Text, &[may("formats", Texts), may("because", Text)]),
            NOTE,
        ],
    },
    Sheet {
        kind: "agenda",
        quoted: false,
        lines: &[
            many(
                "ask",
                Text,
                &[
                    may("volume", Text),
                    may("thread", Text),
                    may("theme", Text),
                    may("law", Text),
                    may("crosses", Text),
                    may("data", Texts),
                    may("stage", Text),
                    may("method", Text),
                ],
            ),
            NOTE,
        ],
    },
    Sheet {
        kind: "house",
        quoted: false,
        lines: &[
            many(
                "never",
                Texts,
                &[
                    may("exact", Nothing),
                    may("in", OneOf(LANGUAGES)),
                    may("only", OneOf(&["listing", "jacket"])),
                    must("because", Text),
                ],
            ),
            NOTE,
        ],
    },
    Sheet {
        kind: "script",
        quoted: false,
        lines: &[needed(line("language", Name, &[])), many("reads", Texts, &[]), NOTE, needed(line("code", Code, &[]))],
    },
    Sheet {
        kind: "file",
        quoted: true,
        lines: &[
            needed(line("source", Text, &[may("link", Text), may("accessed", Day)])),
            needed(line("sha256", Print, &[])),
            NOTE,
        ],
    },
    Sheet {
        kind: "asset",
        quoted: true,
        lines: &[
            needed(line("sha256", Print, &[])),
            line("alt", Said, &[]),
            line("license", Text, &[]),
            line("credit", Text, &[]),
            NOTE,
        ],
    },
];
/// Every word of the table, for an editor.
pub fn words() -> impl Iterator<Item = &'static str> {
    SHEETS.iter().flat_map(|s| {
        let lines = s.lines.iter().flat_map(|l| std::iter::once(l.word).chain(l.then.iter().map(|t| t.word)));
        std::iter::once(s.kind).chain(lines)
    })
}
pub fn sheet(kind: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.kind == kind)
}

/// Whether an ISBN of 13 digits has the last one right.
fn isbn(s: &str) -> bool {
    let d: Vec<u32> = s.chars().filter(|c| *c != '-' && *c != ' ').map(|c| c.to_digit(10).unwrap_or(99)).collect();
    d.len() == 13 && d.iter().all(|x| *x < 10) && d.iter().enumerate().map(|(i, x)| x * [1, 3][i % 2]).sum::<u32>() % 10 == 0
}
/// What a block says that cannot be, by itself.
pub fn invalid(d: &Desk) -> Option<String> {
    let of = |l: &IndexMap<String, Value>, w: &str| l.get(w).and_then(Value::as_str).map(str::to_owned);
    for e in d.all("entry") {
        if !e.contains_key("gloss") && e.get("value").and_then(Value::as_object).is_some_and(|o| o.len() < 2) {
            return Some(
                "an entry of a glossary has a term and what it is in another language, or it stays as it is and says \"gloss\""
                    .into(),
            );
        }
    }
    if let Some(x) = d.all("product").iter().filter_map(|p| of(p, "isbn")).find(|x| !isbn(x)) {
        return Some(format!("\"{x}\" is not an ISBN: 13 digits, and the last one follows from the others"));
    }
    for f in d.all("finding") {
        if of(f, "state").as_deref() == Some("dismissed") && !f.contains_key("because") {
            return Some("a finding that is dismissed says why: because \"…\"".into());
        }
    }
    let open = d.all("finding").iter().filter(|f| of(f, "state").as_deref() == Some("open")).count();
    if open > 0 && d.text("verdict") == Some("ready") {
        return Some(format!("a review with {open} open finding(s) cannot say ready"));
    }
    let mut seen = std::collections::HashSet::new();
    d.all("into")
        .iter()
        .filter_map(|l| of(l, "value"))
        .find(|l| !seen.insert(l.clone()))
        .map(|l| format!("the translation into {l} is told twice"))
}

/// Every text of a part of the tree in one language, in order.
fn texts(v: &Value, language: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| match v {
            Value::String(s) if k == language => out.push(s.clone()),
            v => texts(v, language, out),
        }),
        Value::Array(a) => a.iter().for_each(|v| texts(v, language, out)),
        _ => {}
    }
}
/// What has words for a reader, by name: a psefo, a section, a part, the book.
fn worded(b: &Book) -> IndexMap<&str, Value> {
    let json = |x: Result<Value, serde_json::Error>| x.unwrap_or_default();
    let mut out = IndexMap::new();
    for x in &b.all.blocks {
        let v = match &x.body {
            Body::Psefo(p) => json(serde_json::to_value(p)),
            Body::Section(s) => json(serde_json::to_value(s)),
            Body::Part(p) => json(serde_json::to_value(p)),
            Body::Book { front, .. } => json(serde_json::to_value(front)),
            _ => continue,
        };
        out.insert(x.id.as_str(), v);
    }
    out
}
/// The print of the words a translation is made from: those of the language the book was written in.
pub fn source_print(b: &Book, id: &str) -> Option<String> {
    print_of(&worded(b), b.all.original()?, id)
}

fn print_of(known: &IndexMap<&str, Value>, original: &str, id: &str) -> Option<String> {
    let mut own = vec![];
    texts(known.get(id)?, original, &mut own);
    Some(prints::sha256(serde_json::to_string(&own).ok()?.as_bytes()))
}

/// Says, for each text that speaks another language, which words that translation was made from. A language that was told
/// before stays as it was, stale or not, unless the text is named in `again`: only who read it again knows that it follows.
/// Gives the files that change, and how many translations were told.
pub fn translated(b: &Book, rows: &dyn Rows, by: Option<&str>, day: &str, again: &[String]) -> Result<Told, String> {
    let original = b.all.original().ok_or("no language they are translated from: write book NAME written_in pt")?;
    let known = worded(b);
    if let Some(x) = again.iter().find(|x| !known.contains_key(x.as_str())) {
        return Err(format!("E203: no psefo, section, part or book is named {x}"));
    }
    let old: IndexMap<_, _> = b.all.desk().into_iter().filter(|(_, d)| d.kind == "translation").collect();
    let (mut changed, mut told) = (vec![], 0);
    for ((file, text), read) in b.files.iter().zip(&b.read) {
        let mut doc = read.document.clone();
        let worded = |x: &&Block| matches!(x.body, Body::Psefo(_) | Body::Section(_) | Body::Part(_) | Body::Book { .. });
        let here: Vec<String> = doc.blocks.iter().filter(worded).map(|x| x.id.clone()).collect();
        for id in here {
            let (Some(from), v) = (print_of(&known, original, &id), &known[id.as_str()]) else { continue };
            let mut into: Vec<_> = old.get(id.as_str()).map(|d| d.all("into").to_vec()).unwrap_or_default();
            let before = told;
            for language in LANGUAGES.iter().filter(|l| **l != original) {
                let mut own = vec![];
                texts(v, language, &mut own);
                let at = into.iter().position(|l| l.get("value").and_then(Value::as_str) == Some(*language));
                if own.is_empty() || (at.is_some() && !again.contains(&id)) {
                    continue;
                }
                let mut line =
                    IndexMap::from([("value".to_owned(), Value::from(*language)), ("from".to_owned(), from.as_str().into())]);
                line.extend(by.map(|by| ("written_by".to_owned(), by.into())));
                line.insert("at".into(), day.into());
                match at {
                    Some(i) => into[i] = line,
                    None => into.push(line),
                }
                told += 1;
            }
            if told == before {
                continue;
            }
            let body = Body::Desk(Desk { kind: "translation", lines: Lines::from([("into".to_owned(), into)]) });
            match doc.blocks.iter_mut().find(|x| x.id == id && matches!(&x.body, Body::Desk(d) if d.kind == "translation")) {
                Some(x) => x.body = body,
                None if old.contains_key(id.as_str()) => {
                    return Err(format!("the translation of {id} is told in another file: move it to {file}"));
                }
                None => doc.blocks.push(Block {
                    id,
                    body,
                    comments: vec![],
                    line: 0,
                    written: None,
                    entities: Default::default(),
                    inside: Default::default(),
                }),
            }
        }
        let new = crate::format(&doc, &b.vocabulary, Some(rows));
        if doc != read.document && new != *text {
            changed.push((file.clone(), new))
        }
    }
    Ok(Told { changed, told })
}
pub struct Told {
    pub changed: Vec<(String, String)>,
    pub told: usize,
}
/// Whether the words say a term. `whole`: not as the beginning of a longer word.
fn says(words: &str, term: &str, whole: bool) -> bool {
    found(&words.to_lowercase(), &term.to_lowercase(), whole)
}
fn found(words: &str, term: &str, whole: bool) -> bool {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    !term.is_empty()
        && words
            .match_indices(term)
            .any(|(i, _)| !letter(words[..i].chars().next_back()) && !(whole && letter(words[i + term.len()..].chars().next())))
}
fn strings(l: &IndexMap<String, Value>) -> impl Iterator<Item = &str> {
    l.get("value").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
}

/// The names a block gives that nothing has.
pub fn names(b: &Book) -> Result<(), String> {
    let known = worded(b);
    let datasets = b.all.datasets();
    let desk = b.all.desk();
    let has = |kind: &str, id: &str| desk.iter().any(|(x, d)| d.kind == kind && *x == id);
    for (id, d) in &desk {
        let at = format!("{} {id}", d.kind);
        if d.kind == "translation" && !known.contains_key(id) {
            return Err(format!("E203: {at}: no psefo, section, part or book has that name"));
        }
        if d.kind == "plan" && !known.contains_key(id) {
            return Err(format!("E203: {at}: no psefo, section, part or book has that name"));
        }
        if let Some(of) = d.text("of").filter(|of| !known.contains_key(of)) {
            return Err(format!("E203: {at} is of \"{of}\", and no psefo, section, part or book has that name"));
        }
        if d.kind == "script"
            && let Some(x) = d.all("reads").iter().flat_map(strings).find(|x| !datasets.contains_key(x) && !has("file", x))
        {
            return Err(format!("E203: {at} reads \"{x}\", which is not a dataset nor a file of the book"));
        }
    }
    for (id, d) in &datasets {
        if let Some(s) = d.made_by.as_ref().filter(|s| !has("script", s)) {
            return Err(format!("E203: dataset \"{id}\" is made by {s}, and no script has that name"));
        }
        for r in &d.reads {
            if r.name == *id {
                return Err(format!("E203: dataset \"{id}\" reads itself: name the one it is computed from"));
            }
            let now = match datasets.get(r.name.as_str()) {
                Some(x) => x.print(),
                None => desk
                    .iter()
                    .find(|(x, f)| f.kind == "file" && **x == r.name)
                    .ok_or_else(|| format!("E203: dataset \"{id}\" reads \"{}\", which is not a dataset nor a file", r.name))?
                    .1
                    .text("sha256")
                    .map(str::to_owned),
            };
            if let Some(was) = r.print.as_ref().filter(|p| now.as_ref() != Some(p)) {
                return Err(format!(
                    "E405: dataset \"{id}\" was computed from other rows of \"{}\": it read {was}, which is now {}. Compute it again",
                    r.name,
                    now.as_deref().unwrap_or("nothing")
                ));
            }
        }
    }
    let house = desk.iter().filter(|(_, d)| d.kind == "house").flat_map(|(_, d)| d.all("never"));
    // what a shop and a cover print is said on the desk, and a reader sees it all the same
    let shown: Vec<(&str, &str, Value)> = desk
        .iter()
        .filter(|(_, d)| ["listing", "jacket"].contains(&d.kind))
        .filter_map(|(id, d)| Some((*id, d.kind, serde_json::to_value(&d.lines).ok()?)))
        .collect();
    for rule in house {
        let only = rule.get("in").and_then(Value::as_str);
        let place = rule.get("only").and_then(Value::as_str);
        let book = known.iter().filter(|_| place.is_none()).map(|(id, v)| ((*id).to_owned(), v));
        let shop = shown.iter().filter(|(_, kind, _)| place.is_none_or(|p| p == *kind));
        let printed: Vec<_> = book.chain(shop.map(|(id, kind, v)| (format!("{kind} {id}"), v))).collect();
        for language in LANGUAGES.iter().filter(|l| only.is_none_or(|o| o == **l)) {
            for (id, v) in &printed {
                let mut own = vec![];
                texts(v, language, &mut own);
                // an acronym is the letters it has: "PT" is not "pt"
                let exact = rule.contains_key("exact");
                let has = |t: &str, x: &str| if exact { found(t, x, true) } else { says(t, x, true) };
                if let Some(x) = strings(rule).find(|x| own.iter().any(|t| has(t, x))) {
                    let why = rule.get("because").and_then(Value::as_str).unwrap_or_default();
                    return Err(format!("E701: \"{x}\" is printed in {id}, in {language}, and this house never does: {why}"));
                }
            }
        }
    }
    Ok(())
}

/// The pictures and the source files a book names: whether each one is there and is the one it says. `print`: of the file
/// at that path.
pub fn files(b: &Book, print: impl Fn(&str) -> Result<String, String>) -> Result<usize, String> {
    each_file(b, print).into_iter().try_fold(0, |n, one| one.map(|()| n + 1))
}
/// The same, file by file: why each one is not the one the book names.
pub fn each_file(b: &Book, print: impl Fn(&str) -> Result<String, String>) -> Vec<Result<(), String>> {
    let one = |path: &str, d: &Desk| {
        if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("E402: {} \"{path}\" is outside the folder of the book", d.kind));
        }
        let now = print(path).map_err(|why| format!("E402: {} \"{path}\": {why}", d.kind))?;
        if d.text("sha256") != Some(&now) {
            return Err(format!("E402: {} \"{path}\" is not the one the book names: it is {now}", d.kind));
        }
        Ok(())
    };
    b.all.desk().into_iter().filter(|(_, d)| ["file", "asset"].contains(&d.kind)).map(|(path, d)| one(path, d)).collect()
}

/// What is not wrong and somebody has to look at: a translation of an older text, a term with another word, a correction
/// that was not made, a question with no answer.
pub fn warnings(b: &Book) -> Vec<String> {
    warned(b).into_iter().map(|w| w.text).collect()
}
pub(crate) fn warned(b: &Book) -> Vec<Warning> {
    let known = worded(b);
    let original = b.all.original().unwrap_or_default();
    let desk = b.all.desk();
    let mut out = vec![];
    let words = |v: &Value, l: &str| {
        let mut own = vec![];
        texts(v, l, &mut own);
        own.join("\n")
    };
    for (id, d) in &desk {
        match d.kind {
            "translation" => {
                let now = print_of(&known, original, id);
                let old = d.all("into").iter().filter(|l| l.get("from").and_then(Value::as_str) != now.as_deref());
                let old: Vec<_> = old.filter_map(|l| l.get("value")?.as_str()).collect();
                if !old.is_empty() {
                    out.push(Warning::new(
                        "translation",
                        format!("{id} changed after it was translated: look again at {}", old.join(", ")),
                    ))
                }
            }
            "correction" => {
                if let (Some(of), Some(was)) = (d.text("of").and_then(|o| known.get(o)), d.text("was"))
                    && words(of, original).contains(was)
                {
                    out.push(Warning::new("correction", format!("correction {id} was not made: the text still says \"{was}\"")))
                }
            }
            "question" if d.all("answer").is_empty() => {
                out.push(Warning::new("question", format!("question {id} has no answer: {}", d.text("asks").unwrap_or_default())))
            }
            "review" => {
                let open = d.all("finding").iter().filter(|f| f.get("state").and_then(Value::as_str) == Some("open")).count();
                if open > 0 {
                    out.push(Warning::new("review", format!("review {id} has {open} open finding(s)")))
                }
            }
            _ => {}
        }
    }
    let forms = |e: &IndexMap<String, Value>, l: &str| -> Vec<String> {
        let of = e.get("value").and_then(|v| v.get(l)).and_then(Value::as_array);
        of.into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let glossaries: Vec<_> = desk.iter().filter(|(_, d)| d.kind == "glossary").collect();
    for (name, d) in &glossaries {
        for language in LANGUAGES.iter().filter(|l| **l != original) {
            let kept = d.all("keep").iter().flat_map(strings).map(|k| (vec![k.to_owned()], vec![k.to_owned()]));
            // a term that another glossary has too, the one of the book beside the one of the house: each form is a good one
            let others: Vec<_> = glossaries.iter().filter(|(n, _)| n != name).flat_map(|(_, g)| g.all("entry")).collect();
            let terms = d.all("entry").iter().map(|e| {
                let from = forms(e, original);
                let same = others.iter().filter(|o| forms(o, original).iter().any(|f| from.contains(f)));
                let to = forms(e, language).into_iter().chain(same.flat_map(|o| forms(o, language))).collect();
                (from, to)
            });
            for (from, to) in terms.chain(kept).filter(|(from, to)| !from.is_empty() && !to.is_empty()) {
                let missing: Vec<_> = known
                    .iter()
                    .filter(|(_, v)| {
                        let there = words(v, language);
                        !there.is_empty()
                            && from.iter().any(|f| says(&words(v, original), f, true))
                            && !to.iter().any(|t| says(&there, t, false))
                    })
                    .map(|(id, _)| *id)
                    .collect();
                if let Some(first) = missing.first() {
                    let why = format!(
                        "\"{}\" is \"{}\" in {language}, and {} text(s) say it otherwise: {first}{}",
                        from[0],
                        to.join("\" or \""),
                        missing.len(),
                        if missing.len() > 1 { ", …" } else { "" }
                    );
                    out.push(Warning::new("glossary", why))
                }
            }
        }
    }
    out
}
