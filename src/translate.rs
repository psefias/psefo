//! Translation as a job of the language: what a book does not say yet in another language, or said before its words changed,
//! given in segments; and the answers put in their places. No model is called here. An answer enters only when it has the
//! slots and the numbers of its source, and a language enters a book only whole.
use crate::{
    book::{self, Book},
    desk::{self, LANGUAGES},
    model::{Body, Document, Entry, Names},
    prints,
    rows::Rows,
    slot,
};
use indexmap::{IndexMap, IndexSet};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

/// A text to translate. The same words are one segment, wherever they are.
#[derive(Clone, Debug, Serialize)]
pub struct Segment {
    /// From the words themselves: when they change, an answer to the old ones finds nothing.
    pub id: String,
    /// The first place that says it.
    pub at: String,
    /// The words, each slot with its number and what it prints: `{1:25,3}`. An answer says `{1}`; words bound to a claim
    /// are translated where they are: `{1:quase o triplo}` is `{1:almost triple}`.
    pub text: String,
    pub into: IndexSet<String>,
    /// What a language says now, when the words changed after it was translated, or what another book says of the same words.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub said: Names,
}
/// What a translator gives back: `{"id": {"en": "…", "es": "…"}}`.
pub type Answers = IndexMap<String, Names>;

/// A text of a block with its languages, as the walk over the tree finds it.
struct Said<'a> {
    at: String,
    names: &'a Map<String, Value>,
}
/// Members of the tree that are keyed by columns, where a column named `pt` is not a language.
const NOT_WORDS: [&str; 7] = ["for", "in", "at", "only", "scope", "sizes", "key_in"];
fn is_names(o: &Map<String, Value>, original: &str) -> bool {
    o.contains_key(original) && o.iter().all(|(k, v)| v.is_string() && k.len() == 2 && k.bytes().all(|c| c.is_ascii_lowercase()))
}
fn walk<'a>(v: &'a Value, at: &str, original: &str, out: &mut Vec<Said<'a>>) {
    match v {
        Value::Object(o) if is_names(o, original) => out.push(Said { at: at.to_owned(), names: o }),
        Value::Object(o) => {
            for (k, v) in o.iter().filter(|(k, _)| !NOT_WORDS.contains(&k.as_str())) {
                walk(v, &format!("{at} {k}"), original, out)
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| walk(v, &format!("{at} {}", i + 1), original, out)),
        _ => {}
    }
}
fn change(v: &mut Value, original: &str, with: &mut impl FnMut(&mut Map<String, Value>)) {
    match v {
        Value::Object(o) if is_names(o, original) => with(o),
        Value::Object(o) => {
            o.iter_mut().filter(|(k, _)| !NOT_WORDS.contains(&k.as_str())).for_each(|(_, v)| change(v, original, with))
        }
        Value::Array(a) => a.iter_mut().for_each(|v| change(v, original, with)),
        _ => {}
    }
}

/// What a block says, as the tree has it; nothing for a block that has no words of its own.
pub(crate) fn words_of(body: &Body, original: &str) -> Result<Option<Value>, String> {
    fn json(x: &impl Serialize) -> Result<Option<Value>, String> {
        serde_json::to_value(x).map(Some).map_err(|e| e.to_string())
    }
    match body {
        Body::Section(x) => json(x),
        Body::Part(x) => json(x),
        Body::Psefo(x) => json(x),
        Body::Video(x) => json(x),
        Body::Scene(x) => json(x),
        Body::Period(x) => json(x),
        Body::Universe(x) => json(x),
        Body::Measure(x) => {
            let mut v = json(x)?;
            // a unit that is a word is shown to the reader as it is, until a language says it
            let word = x.unit != "text" && x.unit.chars().filter(|c| c.is_alphabetic()).count() > 2;
            if let Some(Value::Object(o)) = v.as_mut().filter(|_| word && x.unit_names.is_empty()) {
                o.insert("unitNames".into(), Map::from_iter([(original.to_owned(), x.unit.as_str().into())]).into());
            }
            Ok(v)
        }
        Body::Term(x) => json(x),
        Body::Kind(x) => json(x),
        Body::Relation(x) => json(x),
        Body::Rule(x) => json(x),
        Body::Dataset(x) => json(x),
        Body::Book { front, .. } => json(front),
        Body::Desk(x) => json(&x.lines),
        _ => Ok(None),
    }
}
pub(crate) fn put_words(body: &mut Body, v: Value) -> Result<(), String> {
    fn read<T: DeserializeOwned>(x: &mut T, v: Value) -> Result<(), String> {
        *x = serde_json::from_value(v).map_err(|e| e.to_string())?;
        Ok(())
    }
    match body {
        Body::Section(x) => read(x, v),
        Body::Part(x) => read(x, v),
        Body::Psefo(x) => read(x, v),
        Body::Video(x) => read(x, v),
        Body::Scene(x) => read(x, v),
        Body::Period(x) => read(x, v),
        Body::Universe(x) => read(x, v),
        Body::Measure(x) => read(x, v),
        Body::Term(x) => read(x, v),
        Body::Kind(x) => read(x, v),
        Body::Relation(x) => read(x, v),
        Body::Rule(x) => read(x, v),
        Body::Dataset(x) => read(x, v),
        Body::Book { front, .. } => read(front, v),
        Body::Desk(x) => read(&mut x.lines, v),
        _ => Ok(()),
    }
}
fn kind(body: &Body) -> &'static str {
    match body {
        Body::Section(_) => "section",
        Body::Part(_) => "part",
        Body::Psefo(_) => "psefo",
        Body::Video(_) => "video",
        Body::Scene(_) => "scene",
        Body::Period(_) => "period",
        Body::Universe(_) => "universe",
        Body::Measure(_) => "measure",
        Body::Term(_) => "term",
        Body::Kind(_) => "kind",
        Body::Relation(_) => "relation",
        Body::Rule(_) => "rule",
        Body::Dataset(_) => "dataset",
        Body::Book { .. } => "book",
        Body::Desk(d) => d.kind,
        _ => "",
    }
}

fn paragraphs(text: &str) -> Vec<&str> {
    text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect()
}
fn id(text: &str) -> String {
    prints::sha256(text.as_bytes())[..12].to_owned()
}
/// The slots of a text as they are written, each once, in order; the number of a slot is its place here.
fn slots(text: &str) -> IndexSet<&str> {
    every_slot(text).collect()
}
fn every_slot(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('{').filter_map(|(i, _)| Some(&text[i..=i + text[i..].find('}')?]))
}
fn numbered(text: &str, entries: &IndexMap<String, Entry>, things: &crate::thing::Index, language: &str) -> String {
    let mut out = text.to_owned();
    for (i, raw) in slots(text).into_iter().enumerate() {
        let inside = raw[1..raw.len() - 1].trim();
        if let Some((_, words)) = crate::bound::bound(inside) {
            out = out.replace(raw, &format!("\u{1}{}:{words}\u{2}", i + 1));
            continue;
        }
        let (name, modifiers) = inside.split_once(char::is_whitespace).unwrap_or((inside, ""));
        let shown = match entries.get(name) {
            Some(e) => slot::print(e, modifiers.trim(), language).unwrap_or_else(|_| name.to_owned()),
            None => match crate::thing::words(things, raw, language, |_| false) {
                said if said != raw => said,
                _ => inside.to_owned(),
            },
        };
        out = out.replace(raw, &format!("\u{1}{}:{shown}\u{2}", i + 1))
    }
    out.replace('\u{1}', "{").replace('\u{2}', "}")
}
/// The answer with the slots of its source in the place of their numbers.
fn restored(source: &str, answer: &str) -> Result<String, String> {
    let all = slots(source);
    let (mut out, mut rest) = (String::new(), answer);
    while let Some(i) = rest.find('{') {
        let end = rest[i..].find('}').ok_or("a slot is not closed")? + i;
        let n = rest[i + 1..end].split(':').next().unwrap_or_default().trim();
        let raw = n.parse::<usize>().ok().and_then(|n| all.get_index(n.checked_sub(1)?));
        out.push_str(&rest[..i]);
        let raw = raw.ok_or_else(|| format!("{{{n}}} is not a slot of the source"))?;
        match crate::bound::bound(&raw[1..raw.len() - 1]) {
            // the claim stays, and its words are the ones of the other language
            Some((name, _)) => {
                let words = rest[i + 1..end].split_once(':').map(|(_, w)| w.trim()).filter(|w| !w.is_empty());
                let words = words.ok_or_else(|| format!("{{{n}}} has words to translate: {{{n}:…}}"))?;
                out.push_str(&format!("{{{name}: {words}}}"))
            }
            None => out.push_str(raw),
        }
        rest = &rest[end + 1..]
    }
    Ok(out + rest)
}
/// The numbers of a text outside its slots, whatever a language puts between thousands: 4 799, 4.799 and 4,799 are one.
fn numbers(text: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        plain.push_str(&rest[..i]);
        plain.push(' ');
        rest = rest[i..].find('}').map_or("", |e| &rest[i + e + 1..])
    }
    plain.push_str(rest);
    let c: Vec<char> = plain.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let (mut out, mut now) = (vec![], String::new());
    for (i, x) in c.iter().copied().chain([' ']).enumerate() {
        if digit(i) {
            now.push(x);
            continue;
        }
        let between = i > 0 && digit(i - 1) && (1..4).all(|k| digit(i + k)) && !digit(i + 4);
        if between && matches!(x, ' ' | '.' | ',' | '\u{a0}' | '\u{202f}') {
            continue;
        }
        if !now.is_empty() {
            out.push(std::mem::take(&mut now))
        }
    }
    out.sort();
    out
}
/// An answer as it enters the book, or why it does not.
fn accepted(source: &str, answer: &str) -> Result<String, String> {
    let text = restored(source, answer.trim())?;
    let sorted = |t: &str| {
        let mut all: Vec<String> = every_slot(t)
            .map(|s| crate::bound::bound(&s[1..s.len() - 1]).map_or(s.to_owned(), |(id, _)| format!("{{{id}:}}")))
            .collect();
        all.sort();
        all
    };
    if text.is_empty() {
        return Err("it is empty".into());
    }
    if sorted(source) != sorted(&text) {
        return Err("its slots are not the ones of the source, each as many times".into());
    }
    if numbers(source) != numbers(&text) {
        return Err(format!("its numbers are {:?}, and the source has {:?}", numbers(&text), numbers(source)));
    }
    if text.contains("\n\n") {
        return Err("it has a paragraph more than the source".into());
    }
    if source.chars().count() > 80 && source == text {
        return Err("it is the source, not translated".into());
    }
    Ok(text)
}

/// The languages a text was translated to before its words changed, by the name of the text.
fn stale(b: &Book) -> IndexMap<&str, Vec<&str>> {
    let of = |l: &'_ IndexMap<String, Value>, w: &str| l.get(w).and_then(Value::as_str).map(str::to_owned);
    let mut out = IndexMap::new();
    for (name, d) in b.all.desk().into_iter().filter(|(_, d)| d.kind == "translation") {
        let now = desk::source_print(b, name);
        let old = d.all("into").iter().filter(|l| of(l, "from") != now).filter_map(|l| l.get("value")?.as_str());
        let old: Vec<_> = old.collect();
        if !old.is_empty() {
            out.insert(name, old);
        }
    }
    out
}
/// Only these have a print of their words, and so may be told as translated.
fn has_print(body: &Body) -> bool {
    matches!(body, Body::Psefo(_) | Body::Section(_) | Body::Part(_) | Body::Book { .. })
}
fn languages<'a>(b: &'a Book, into: &'a [String]) -> Result<(&'a str, Vec<&'a str>), String> {
    let original = b.all.original().ok_or("no language they are translated from: write book NAME written_in pt")?;
    if let Some(x) = into.iter().find(|x| !LANGUAGES.contains(&x.as_str()) || *x == original) {
        return Err(format!("\"{x}\" is not a language this book is translated into: {}", LANGUAGES.join(", ")));
    }
    let all: Vec<&str> = if into.is_empty() {
        LANGUAGES.iter().copied().filter(|l| *l != original).collect()
    } else {
        into.iter().map(String::as_str).collect()
    };
    Ok((original, all))
}

/// What the book does not say in `into` (every language of the desk, when empty), and what it said of older words.
/// `like`: other books, whose words for a short text without numbers are shown to the translator when they all agree.
pub fn missing(b: &Book, into: &[String], like: &[Book]) -> Result<Vec<Segment>, String> {
    let (original, into) = languages(b, into)?;
    let (stale, entries) = (stale(b), b.all.entries());
    let things = crate::thing::Index::of_book(&b.vocabulary, &b.all);
    let known = agreed(like, original)?;
    let mut out: IndexMap<String, Segment> = IndexMap::new();
    for x in &b.all.blocks {
        let Some(v) = words_of(&x.body, original)? else { continue };
        let old = stale.get(x.id.as_str()).filter(|_| has_print(&x.body));
        let mut said = vec![];
        walk(&v, &format!("{} {}", kind(&x.body), x.id), original, &mut said);
        for s in said {
            let text = |l: &str| s.names.get(l).and_then(Value::as_str);
            let source = paragraphs(text(original).unwrap_or_default());
            for language in &into {
                let there = text(language);
                if there.is_some() && !old.is_some_and(|o| o.contains(language)) {
                    continue;
                }
                let before = there.map(paragraphs).filter(|p| p.len() == source.len());
                for (i, p) in source.iter().enumerate() {
                    let segment = out.entry(id(p)).or_insert_with(|| Segment {
                        id: id(p),
                        at: s.at.clone(),
                        text: numbered(p, &entries, &things, original),
                        into: IndexSet::new(),
                        said: known.get(*p).cloned().unwrap_or_default(),
                    });
                    segment.into.insert((*language).to_owned());
                    if let Some(t) = before.as_ref().map(|b| b[i]) {
                        segment.said.insert((*language).to_owned(), numbered(t, &entries, &things, language));
                    }
                }
            }
        }
    }
    for s in out.values_mut() {
        let into = s.into.clone();
        s.said.retain(|l, _| into.contains(l))
    }
    Ok(out.into_values().collect())
}
/// What the other books say of a short text, when none says it otherwise.
fn agreed(books: &[Book], original: &str) -> Result<IndexMap<String, Names>, String> {
    let mut known: IndexMap<String, IndexMap<String, Option<String>>> = IndexMap::new();
    for b in books {
        for x in &b.all.blocks {
            let Some(v) = words_of(&x.body, original)? else { continue };
            let mut said = vec![];
            walk(&v, "", original, &mut said);
            for s in said {
                let source = s.names[original].as_str().unwrap_or_default();
                if source.chars().count() > 90 || source.contains('{') {
                    continue;
                }
                let of = known.entry(source.to_owned()).or_default();
                for (l, t) in s.names.iter().filter(|(l, _)| *l != original).filter_map(|(l, t)| Some((l, t.as_str()?))) {
                    let same = of.get(l).is_none_or(|k| k.as_deref() == Some(t));
                    of.insert(l.clone(), same.then(|| t.to_owned()));
                }
            }
        }
    }
    let whole = |of: IndexMap<String, Option<String>>| of.into_iter().filter_map(|(l, t)| Some((l, t?))).collect();
    Ok(known.into_iter().map(|(k, of)| (k, whole(of))).collect())
}

/// A page of segments with no more than these words, one at least.
pub fn page(all: &[Segment], words: usize, page: usize) -> (Vec<&Segment>, usize) {
    let (mut pages, mut size): (Vec<Vec<&Segment>>, usize) = (vec![vec![]], 0);
    for s in all {
        let own = s.text.split_whitespace().count();
        if size > 0 && size + own > words {
            pages.push(vec![]);
            size = 0
        }
        size += own;
        pages.last_mut().expect("there is one page").push(s)
    }
    let count = pages.len();
    (pages.into_iter().nth(page.saturating_sub(1)).unwrap_or_default(), count)
}

/// The answer of `psefo missing`: how much there is, and one page of it.
pub fn told(all: &[Segment], words: usize, n: usize) -> Result<Value, String> {
    let (segments, pages) = page(all, words, n);
    if n > pages {
        return Err(format!("there is no page {n}: the last one is {pages}"));
    }
    let count = |s: &Segment| s.text.split_whitespace().count();
    Ok(serde_json::json!({
        "segments_left": all.len(),
        "words_left": all.iter().map(count).sum::<usize>(),
        "page": n,
        "pages": pages,
        "segments": segments
    }))
}

/// What came of the answers.
pub struct Merged {
    pub changed: Vec<(String, String)>,
    /// The segments that entered.
    pub entered: usize,
    /// Each answer that was refused, and why.
    pub refused: Vec<String>,
    /// How many segments each language still waits for. With one that waits, a new language does not enter.
    pub waits: IndexMap<String, usize>,
}
/// Who translated, and the day.
pub struct By<'a> {
    pub name: &'a str,
    pub day: &'a str,
}
/// Puts the answers in the book. A language that the book did not speak enters whole or waits. With `by`, each text also says
/// from which words it was translated; a text that said so before needs it.
pub fn merge(b: &Book, rows: &dyn Rows, into: &[String], answers: &Answers, by: Option<&By>) -> Result<Merged, String> {
    let wanted = missing(b, into, &[])?;
    let (original, into) = languages(b, into)?;
    let sources = sources(b, original)?;
    let mut ready: IndexMap<(&str, &str), String> = IndexMap::new();
    let mut refused = vec![];
    for (id, said) in answers {
        let Some(segment) = wanted.iter().find(|s| s.id == *id) else {
            refused.push(format!("{id}: the book does not ask for it: its words changed, or it is already translated"));
            continue;
        };
        for (language, text) in said {
            match accepted(&sources[id.as_str()], text) {
                _ if !segment.into.contains(language) => refused.push(format!("{id} {language}: this language was not asked")),
                Ok(text) => {
                    ready.insert((segment.id.as_str(), segment.into.get(language).map_or("", String::as_str)), text);
                }
                Err(why) => refused.push(format!("{id} {language}: {why}")),
            }
        }
    }
    let has = |id: &str, l: &str| ready.contains_key(&(id, l));
    let mut waits = IndexMap::new();
    for l in &into {
        let n = wanted.iter().filter(|s| s.into.contains(*l) && !has(&s.id, l)).count();
        if n > 0 {
            waits.insert((*l).to_owned(), n);
        }
    }
    let stale = stale(b);
    let (mut entered, mut again, mut read) = (IndexSet::new(), IndexSet::new(), vec![]);
    for p in &b.read {
        let mut doc: Document = p.document.clone();
        for x in &mut doc.blocks {
            let Some(mut v) = words_of(&x.body, original)? else { continue };
            let was = v.clone();
            let old = stale.get(x.id.as_str()).filter(|_| has_print(&x.body));
            let mut whole = old.is_some();
            change(&mut v, original, &mut |names| {
                let ids: Vec<String> = paragraphs(names[original].as_str().unwrap_or_default()).into_iter().map(id).collect();
                for l in &into {
                    let outdated = old.is_some_and(|o| o.contains(l));
                    let there = names.contains_key(*l);
                    if there && !outdated {
                        continue;
                    }
                    let all: Option<Vec<&String>> = ids.iter().map(|i| ready.get(&(i.as_str(), *l))).collect();
                    match all.filter(|_| there || !waits.contains_key(*l)) {
                        Some(all) => {
                            entered.extend(ids.iter().map(|i| (i.clone(), (*l).to_owned())));
                            let text = all.into_iter().map(String::as_str).collect::<Vec<_>>().join("\n\n");
                            names.insert((*l).to_owned(), text.into());
                        }
                        None => whole = false,
                    }
                }
            });
            if whole && old.is_some_and(|o| o.iter().all(|l| into.contains(l))) {
                again.insert(x.id.clone());
            }
            if v != was {
                // nothing of the block may be lost on its way through the tree
                let mut same = x.body.clone();
                put_words(&mut same, was)?;
                if same != x.body && !matches!(x.body, Body::Measure(_)) {
                    return Err(format!("{} {} is not read back from its tree as it was", kind(&x.body), x.id));
                }
                put_words(&mut x.body, v).map_err(|e| format!("{} {}: {e}", kind(&x.body), x.id))?
            }
        }
        read.push(doc)
    }
    if by.is_none() && !again.is_empty() {
        return Err("these texts say who translated them, and from which words: say who translated them again, with --by".into());
    }
    let mut files = b.files.clone();
    for (((_, text), doc), p) in files.iter_mut().zip(&read).zip(&b.read) {
        if *doc != p.document {
            *text = crate::format(doc, &b.vocabulary, Some(rows))
        }
    }
    let after = book::book(files.clone(), Some(rows), false)?;
    if let Some(by) = by.filter(|_| !entered.is_empty()) {
        let again: Vec<String> = again.into_iter().collect();
        for (file, text) in desk::translated(&after, rows, Some(by.name), by.day, &again)?.changed {
            files.iter_mut().filter(|(f, _)| *f == file).for_each(|(_, t)| t.clone_from(&text))
        }
        book::book(files.clone(), Some(rows), false)?;
    }
    let changed = files.into_iter().zip(&b.files).filter(|(new, old)| new.1 != old.1).map(|(new, _)| new).collect();
    Ok(Merged { changed, entered: entered.len(), refused, waits })
}
/// The words of every segment, by its id.
fn sources(b: &Book, original: &str) -> Result<IndexMap<String, String>, String> {
    let mut out = IndexMap::new();
    for x in &b.all.blocks {
        let Some(v) = words_of(&x.body, original)? else { continue };
        let mut said = vec![];
        walk(&v, "", original, &mut said);
        for s in said {
            out.extend(paragraphs(s.names[original].as_str().unwrap_or_default()).into_iter().map(|p| (id(p), p.to_owned())))
        }
    }
    Ok(out)
}
