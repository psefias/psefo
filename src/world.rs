//! `psefo world DIR`: every book of a folder as one context. Each one is built, what one takes from another is followed, and
//! what two of them say of the same thing is compared. It writes nothing.
use crate::package::{self, Built};
use indexmap::IndexMap;
use psefo::{
    Entry,
    book::{self, Book},
    model::{Body, Claim, Document, Origin},
    prints,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

pub struct World {
    pub books: IndexMap<String, Built>,
    /// What is wrong between the books.
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    /// How many statements two books make, and say the same.
    pub shared: usize,
    /// Each statement that stands on others, by their whole names: BOOK.STATEMENT.
    pub uses: IndexMap<String, Vec<String>>,
}
impl World {
    pub fn ok(&self) -> bool {
        self.errors.is_empty() && self.books.values().all(|b| b.errors.is_empty())
    }
    pub fn json(&self) -> Value {
        let books: IndexMap<&String, Value> = self.books.iter().map(|(n, b)| (n, b.json())).collect();
        json!({ "ok": self.ok(), "books": books, "errors": self.errors, "warnings": self.warnings, "shared": self.shared, "uses": self.uses })
    }
}

/// The folders under one that hold a book: what `psefo build` takes.
fn folders(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = vec![];
    for (at, _) in crate::books_in(dir)? {
        let at = if at.file_name().is_some_and(|n| n == "psefo") { at.parent().map(Path::to_owned).unwrap_or(at) } else { at };
        if !out.contains(&at) {
            out.push(at)
        }
    }
    out.sort();
    Ok(out)
}

/// Builds every book at once, a few at a time.
fn built(all: &[PathBuf], strict: bool) -> Result<Vec<(Built, Option<Book>)>, String> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
    std::thread::scope(|s| {
        for _ in 0..workers.min(all.len()) {
            s.spawn(|| {
                while let Some((i, dir)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, all.get(i)?))) {
                    let one = package::read(dir, None, strict);
                    if let Ok(mut d) = done.lock() {
                        d.push((i, one))
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().map_err(|e| e.to_string())?;
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, one)| one).collect()
}

fn name(d: &Document) -> Option<&str> {
    d.blocks.iter().find(|b| matches!(b.body, Body::Book { .. })).map(|b| b.id.as_str())
}
fn credit(o: &Origin) -> Value {
    json!([o.source, o.link])
}
/// What a statement answers, without its answer: two that ask the same of the same source have to say the same.
/// Only a statement that prints one number or one name has an answer to compare.
fn question(b: &Book, e: &Entry) -> Option<String> {
    e.value.as_ref()?;
    let claim = e.claim.as_ref()?;
    if matches!(claim, Claim::Rank { .. } | Claim::Quote { .. } | Claim::Adjudication { .. } | Claim::Absence { .. }) {
        return None;
    }
    let mut asked = serde_json::to_value(claim).ok()?;
    // a limit is no answer: "more than 10" and "more than 20" are both true of 30
    if asked.get("is").is_some_and(|x| !x.is_null()) {
        return None;
    }
    asked.as_object_mut()?.shift_remove("text");
    let known = b.all.datasets();
    let from: Vec<Value> =
        prints::tables(&b.vocabulary, claim).iter().filter_map(|t| known.get(t.as_str())).map(|d| credit(&d.origin)).collect();
    Some(json!([asked, prints::measures(&b.vocabulary, claim), from]).to_string())
}
/// Two answers agree when they are one at the decimals of the shorter.
fn agree(a: &Entry, b: &Entry) -> bool {
    match (a.exact_rat(), b.exact_rat()) {
        (Some(x), Some(y)) => {
            let d = a.decimals.unwrap_or_default().min(b.decimals.unwrap_or_default());
            x == y || x.round(d) == y.round(d)
        }
        _ => a.value == b.value,
    }
}

pub fn world(dir: &Path, strict: bool) -> Result<World, String> {
    let all = folders(dir)?;
    if all.is_empty() {
        return Err(format!("{} has no book in any folder", dir.display()));
    }
    let mut out = World { books: IndexMap::new(), errors: vec![], warnings: vec![], shared: 0, uses: IndexMap::new() };
    let mut read: IndexMap<String, Book> = IndexMap::new();
    for (folder, (b, book)) in all.iter().zip(built(&all, strict)?) {
        let own = book.as_ref().and_then(|b| name(&b.all)).map(str::to_owned);
        let own = own.unwrap_or_else(|| folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        if out.books.contains_key(&own) {
            out.errors.push(format!("E204: two books are named {own}: the second is in {}", folder.display()));
            continue;
        }
        out.books.insert(own.clone(), b);
        if let Some(b) = book {
            read.insert(own, b);
        }
    }
    let others: Vec<Document> = read.values().map(|b| b.all.clone()).collect();
    let mut said: HashMap<String, (&String, String, Entry)> = HashMap::new();
    let (mut frozen, mut things) = (HashMap::new(), HashMap::new());
    for (own, b) in &read {
        let wrong = book::shelf(b, &others).into_iter().chain(book::lent(b, |n| Ok(read.get(n)))?);
        out.errors.extend(wrong.map(|w| format!("{own}: {w}")));
        for (id, e) in b.all.entries() {
            let here = e.premises.iter().chain(&e.unless).map(|p| format!("{own}.{p}"));
            let on: Vec<String> = here.chain(e.proved_in.iter().map(|p| format!("{}.{}", p.book, p.claim))).collect();
            if !on.is_empty() {
                out.uses.insert(format!("{own}.{id}"), on);
            }
            let Some(q) = question(b, &e) else { continue };
            match said.get(&q) {
                None => {
                    said.insert(q, (own, id, e));
                }
                Some((other, ..)) if *other == own => {}
                Some((_, _, was)) if agree(was, &e) => out.shared += 1,
                Some((other, with, was)) => {
                    let show =
                        |e: &Entry| e.exact.clone().unwrap_or_else(|| e.value.as_ref().map(Value::to_string).unwrap_or_default());
                    out.errors.push(format!(
                        "E210: {other}.{with} and {own}.{id} answer one question in two ways: {} and {}",
                        show(was),
                        show(&e)
                    ))
                }
            }
        }
        for (id, d) in b.all.datasets() {
            // a name such as "table_1" is of each book: one query over one source is what makes two datasets the same
            let (Some(print), Some(sql)) = (d.print(), &d.sql) else { continue };
            let key = json!([credit(&d.origin), d.from, sql]).to_string();
            match frozen.get(&key) {
                None => {
                    frozen.insert(key, (own, id.to_owned(), print));
                }
                Some((other, with, was)) if *was != print => out.warnings.push(format!(
                    "{other}.{with} and {own}.{id} are one query, and their rows are not the same: they were frozen at different times"
                )),
                _ => {}
            }
        }
        for (id, t) in &b.vocabulary.things {
            let key = (t.kind.clone(), t.is.clone(), t.of.clone());
            let Some((other, with, was)) = things.get(&key) else {
                things.insert(key, (own, id, t));
                continue;
            };
            let names = |ends: &[psefo::model::End]| ends.iter().map(|e| e.to.as_str()).collect::<Vec<_>>().join(", ");
            for (relation, ends) in &t.relations {
                if let Some(x) = was.relations.get(relation).filter(|x| names(x) != names(ends)) {
                    out.warnings.push(format!(
                        "{other}.{with} and {own}.{id} are one thing, and {relation} is {} in one and {} in the other",
                        names(x),
                        names(ends)
                    ))
                }
            }
        }
    }
    Ok(out)
}
