//! Packages: what many texts share, for a text to import by name. A package is a text in Psefo that says `package NAME`, with
//! kinds, relations, things and series. It comes with the files of a book: the language knows none, and this part opens no file.
pub use psefo_core::pack::*;

use crate::book::Book;
use crate::model::{Body, Document, Names, Release, Thing, Vocabulary};
use indexmap::{IndexMap, IndexSet};
use std::collections::BTreeMap;
use std::sync::Arc;

/// `known`: the packages it may import.
pub fn read(file: &str, text: &str, known: &Packages) -> Result<Package, String> {
    let read = crate::parse_without_rows(text, &Vocabulary { packages: known.clone(), ..Default::default() });
    if !read.problems.is_empty() {
        let line = |p: &crate::lexer::Problem| format!("{file}:{}:{} {}: {}\n", p.line, p.column, p.code, p.message);
        let all: String = read.problems.iter().map(line).collect();
        return Err(all + &format!("{} problem(s) in the text", read.problems.len()));
    }
    let (mut says, mut own, mut imports) = (None, IndexSet::new(), vec![]);
    for b in &read.document.blocks {
        match &b.body {
            Body::Manifest(_) if says.is_some() => return Err(format!("{file}:{} E204: a text is one package", b.line)),
            Body::Manifest(m) => says = Some((b.id.clone(), m.clone())),
            Body::Thing(_) => {
                own.insert(b.id.clone());
            }
            Body::Package(x) => imports.push((b.line, x.package.name.clone(), x.package.version.clone())),
            Body::Kind(_) | Body::Relation(_) | Body::Pronunciation(_) | Body::Series(_) => {}
            _ => {
                return Err(format!(
                    "{file}:{} E003: a package has kinds, relations, things, series and pronunciations, and no other block",
                    b.line
                ));
            }
        }
    }
    let (name, m) = says.ok_or_else(|| format!("{file} E003: it does not say package NAME"))?;
    for (line, other, is) in &imports {
        match m.needs.get(other) {
            None => {
                return Err(format!("{file}:{line} E203: it imports {other} and does not say so: needs {other} \"{is}\""));
            }
            Some(needed) if !serves(is, needed) => {
                return Err(format!("{file}:{line} E203: it needs {other} \"{needed}\", and the one here is \"{is}\""));
            }
            _ => {}
        }
    }
    let sha256 = crate::prints::sha256(text.as_bytes());
    Ok(Package {
        name,
        version: m.version,
        needs: m.needs,
        sha256,
        words: read.document.vocabulary(),
        own,
        spelt: Default::default(),
        taken: Default::default(),
    })
}

/// What an import brings, or why it names nothing.
pub(crate) fn import(name: &str, known: &Packages) -> Result<Arc<Import>, String> {
    let of = |p: &Arc<Package>| match name.strip_prefix(p.name.as_str())? {
        "" => Some((p.clone(), None)),
        rest => Some((p.clone(), Some(rest.strip_prefix('.')?.to_owned()))),
    };
    // of "a.b" and "a.b.c", the longest that the import names
    let Some((package, thing)) = known.values().filter_map(of).max_by_key(|(p, _)| p.name.len()) else {
        let all: Vec<&str> = known.keys().map(String::as_str).collect();
        let here =
            if all.is_empty() { "none came with this text".to_owned() } else { format!("the ones here are {}", all.join(", ")) };
        return Err(format!("\"{name}\" is of no package: {here}. `psefo add NAME` brings one"));
    };
    if let Some(n) = thing
        .as_ref()
        .filter(|n| !package.own.contains(*n) && package.kind(n).is_none() && !package.words.series.contains_key(*n))
    {
        let near = crate::parse::nearest(
            n,
            package.own.iter().chain(package.words.kinds.keys()).chain(package.words.series.keys()).map(String::as_str),
        );
        return Err(format!("there is no \"{n}\" in {} {}{}", package.name, package.version, crate::parse::hint(near)));
    }
    let words = package.take(thing.as_deref());
    Ok(Arc::new(Import { package, thing, words }))
}
/// The first name that two vocabularies have and do not say the same of: "relation follows".
pub(crate) fn clash(a: &Vocabulary, b: &Vocabulary) -> Option<String> {
    fn of<V: PartialEq>(what: &str, a: &IndexMap<String, V>, b: &IndexMap<String, V>) -> Option<String> {
        b.iter().find(|(k, v)| a.get(*k).is_some_and(|x| x != *v)).map(|(k, _)| format!("{what} {k}"))
    }
    of("kind", &a.kinds, &b.kinds)
        .or_else(|| of("relation", &a.relations, &b.relations))
        .or_else(|| {
            let same = |x: &Arc<_>, y: &Arc<_>| Arc::ptr_eq(x, y) || x == y;
            let other = b.things.iter().find(|(k, t)| a.things.get(*k).is_some_and(|x| !same(x, t)));
            other.map(|(k, _)| format!("thing {k}"))
        })
        .or_else(|| of("series", &a.series, &b.series))
        .or_else(|| of("pronunciation", &a.pronunciations, &b.pronunciations))
}
/// For a name that a text says and nothing declares: the import that brings it.
pub(crate) fn offer(said: &str, v: &Vocabulary) -> Option<String> {
    let id = said.split(['.', ' ']).next()?;
    let p = v.packages.values().find(|p| p.own.contains(id))?;
    // what is imported is the whole, not its part
    let whole = p.wholes(id).filter(|i| p.own.contains(*i)).last()?;
    Some(format!(": it is in a package, write import {}.{whole}", p.name))
}
/// For a kind that nothing declares: the import that brings it.
pub(crate) fn offer_kind(kind: &str, v: &Vocabulary) -> Option<String> {
    let p = v.packages.values().find(|p| p.kind(kind).is_some())?;
    Some(format!(": it is in a package, write import {}.{kind}", p.name))
}
/// For a series that nothing declares: the import that brings it.
pub(crate) fn offer_series(id: &str, v: &Vocabulary) -> Option<String> {
    let p = v.packages.values().find(|p| p.words.series.contains_key(id))?;
    Some(format!(": it is in a package, write import {}.{id}", p.name))
}
/// For a thing typed by hand that nothing declares: the import that brings it, and its slot.
pub(crate) fn holds(kind: &str, v: &Vocabulary, is: impl Fn(&str) -> bool) -> Option<String> {
    v.packages.values().find_map(|p| {
        let (id, _) = p.own().find(|(_, t)| t.kind == kind && t.of.is_none() && is(&t.is))?;
        Some(format!("it is in a package, write import {}.{id} and {{{id}}}", p.name))
    })
}
fn imports(all: &Document) -> impl Iterator<Item = (&str, &Import)> {
    all.blocks.iter().filter_map(|b| if let Body::Package(x) = &b.body { Some((b.id.as_str(), &**x)) } else { None })
}
/// The imports of a book that none of its texts says.
pub(crate) fn unused(b: &Book) -> Vec<String> {
    let all: IndexMap<&str, &Import> = imports(&b.all).collect();
    if all.is_empty() {
        return vec![];
    }
    let part = |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-'));
    let texts = b.files.iter().flat_map(|(_, t)| t.lines()).filter(|l| !l.starts_with("import "));
    let mut said: IndexSet<String> = texts.flat_map(|l| l.split(part)).map(str::to_owned).collect();
    // a thing of the book may name one of a package by any of its spellings
    let things = crate::thing::resolved(&crate::thing::Index::of(&b.vocabulary));
    let own = b.all.blocks.iter().filter(|x| matches!(x.body, Body::Thing(_))).filter_map(|x| things.get(&x.id));
    said.extend(own.flat_map(|t| t.relations.values().flatten().map(|e| &e.to).chain(&t.of).cloned()));
    let keys: Vec<&String> = b.vocabulary.universes.values().flat_map(|u| &u.kinds).collect();
    let tables = || crate::catalogue::named(&b.vocabulary).filter_map(|d| crate::catalogue::read(d));
    let used = |x: &Import| {
        let of_table = |of| match of {
            crate::catalogue::Of::Things(all) => {
                all.iter().any(|k| x.package.kind(k).is_some() && x.thing.as_ref().is_none_or(|n| n == k))
            }
            crate::catalogue::Of::Paths(all) => all.iter().any(|r| x.package.words.relations.contains_key(r)),
            // the texts say it, as they say a thing
            crate::catalogue::Of::Series(_) => false,
            crate::catalogue::Of::Relation(r) => x.package.words.relations.contains_key(&r),
        };
        if tables().any(|(of, _)| of_table(of)) {
            return true;
        }
        // what is a key may be any of its kind
        if keys.iter().any(|k| x.package.kind(k).is_some() && x.thing.as_ref().is_none_or(|n| n == *k)) {
            return true;
        }
        let of = |s: &String| x.package.own.contains(s) && x.thing.as_ref().is_none_or(|n| x.package.inside(s, n));
        let spoken = &x.package.words.pronunciations;
        let series = |s: &&String| x.thing.as_ref().is_none_or(|n| n == *s);
        said.iter().any(of)
            || x.package.words.series.keys().filter(series).any(|s| said.contains(s))
            || b.files.iter().any(|(_, t)| crate::speech::said(spoken, t))
    };
    all.into_iter().filter(|(_, x)| !used(x)).map(|(i, _)| format!("import {i} is of no use: no text says it")).collect()
}
/// The packages a book imports, with the print of each.
pub(crate) fn prints(all: &Document) -> IndexMap<String, String> {
    imports(all).map(|(_, x)| (x.package.name.clone(), x.package.sha256.clone())).collect()
}

type Files = Vec<(String, String)>;
/// The name a text has as a package.
pub fn named(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.strip_prefix("package ")).map(|l| l.split('#').next().unwrap_or_default().trim())
}
/// The versions of a package, of the text that is its index and nothing else.
pub fn versions(name: &str, index: &str) -> Result<BTreeMap<String, Release>, String> {
    let read = crate::parse(index, &Vocabulary::default(), None);
    if let Some(p) = read.problems.first() {
        return Err(format!("the index of {name}, line {}: {} {}", p.line, p.code, p.message));
    }
    match &read.document.blocks[..] {
        [b] if b.id == name => match &b.body {
            Body::Index(all) => Ok(all.clone().into_iter().collect()),
            _ => Err(format!("the index of {name} is not an index")),
        },
        _ => Err(format!("the index of {name} has index {name}, and no other block")),
    }
}
/// The text of an index, from the oldest version to the newest.
pub fn index(name: &str, all: &BTreeMap<String, Release>) -> String {
    let mut all: Vec<(&String, &Release)> = all.iter().collect();
    all.sort_by_key(|(v, _)| version(v));
    let all = all.into_iter().map(|(v, r)| (v.clone(), r.clone())).collect();
    let block = crate::model::Block {
        id: name.to_owned(),
        body: Body::Index(all),
        comments: vec![],
        line: 1,
        written: None,
        entities: Default::default(),
        inside: Default::default(),
    };
    crate::format(&Document { blocks: vec![block], ..Default::default() }, &Vocabulary::default(), None)
}
/// The version that a package says it is.
pub fn says_version(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.strip_prefix("  version ")).and_then(|l| l.split('"').nth(1))
}
/// What a package says it has, in each language.
pub fn about(text: &str) -> Names {
    let read = crate::parse_without_rows(text, &Vocabulary::default()).document;
    let says = read.blocks.into_iter().find_map(|b| if let Body::Manifest(m) = b.body { Some(m.about) } else { None });
    says.unwrap_or_default()
}
/// The names a text imports, and not the files.
pub fn imported(text: &str) -> impl Iterator<Item = &str> {
    let names = text.lines().filter_map(|l| l.strip_prefix("import "));
    names.map(|l| l.split('#').next().unwrap_or_default().trim()).filter(|n| !n.starts_with('"'))
}
/// An import is of the package: all of it, or a thing of it.
pub fn of_package(import: &str, name: &str) -> bool {
    import.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}
/// What a package says it needs: each name, and the least version.
pub fn needs(text: &str) -> Vec<(String, String)> {
    let lines = text.lines().filter_map(|l| l.strip_prefix("  needs ")?.trim().split_once(' '));
    lines.map(|(n, v)| (n.to_owned(), v.split('"').nth(1).unwrap_or_default().to_owned())).collect()
}
/// The packages among the files of a book, the other files, and the texts of the packages. With no other file, the first
/// package is the text to read.
pub fn apart(files: Files) -> Result<(Packages, Files, Files), String> {
    let (mut brought, mut texts): (Files, Files) = files.into_iter().partition(|(_, t)| named(t).is_some());
    let alone = texts.is_empty() && !brought.is_empty();
    if alone {
        texts.push(brought.remove(0))
    }
    let known = read_all(brought.clone())?;
    if alone {
        read(&texts[0].0, &texts[0].1, &known)?;
    }
    Ok((known, texts, brought))
}
/// Texts that are packages, each read after the ones it imports.
pub fn read_all(mut left: Files) -> Result<Packages, String> {
    let mut out = Packages::new();
    while !left.is_empty() {
        let names: Vec<String> = left.iter().filter_map(|(_, t)| named(t)).map(str::to_owned).collect();
        let waits = |text: &str| imported(text).any(|i| names.iter().any(|n| of_package(i, n)));
        let Some(next) = left.iter().position(|(_, t)| !waits(t)) else {
            return Err(format!("E003: packages that import each other: {}", names.join(", ")));
        };
        let (file, text) = left.remove(next);
        let p = read(&file, &text, &out)?;
        if out.contains_key(&p.name) {
            return Err(format!("{file} E204: the package {} came twice", p.name));
        }
        out.insert(p.name.clone(), Arc::new(p));
    }
    Ok(out)
}
/// A thing has all these words, in any of its names, its number or its source. Capitals and accents do not matter.
pub fn has(words: &str, id: &str, t: &Thing) -> bool {
    let source = t.origin.source.as_deref().unwrap_or_default();
    let all = [id, &t.is, source].into_iter().chain(t.full.values().chain(&t.also).map(String::as_str));
    let all = crate::rows::folded(&all.collect::<Vec<_>>().join(" "));
    crate::rows::folded(words).split_whitespace().all(|w| all.contains(w))
}
/// The packages, or the things of them that have these words.
pub fn list(words: &str, known: &Packages) -> String {
    let mut out = String::new();
    for p in known.values() {
        if words.is_empty() {
            out += &format!("{} {}  {} things  sha256 {}\n", p.name, p.version, p.own.len(), p.sha256);
            continue;
        }
        for (id, t) in p.own().filter(|(_, t)| t.of.is_none()) {
            let source = t.origin.source.as_deref().unwrap_or_default();
            if has(words, &format!("{}.{id}", p.name), t) {
                out += &format!("import {}.{id}  # {source}\n", p.name)
            }
        }
    }
    out
}
