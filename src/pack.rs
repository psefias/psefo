//! Packages: what many texts share, for a text to import by name. A package is a text in Psefo that says `package NAME`, with
//! kinds, relations and things. It comes with the files of a book: the language knows none, and this part opens no file.
use crate::book::Book;
use crate::model::{Body, Document, Thing, Vocabulary};
use indexmap::{IndexMap, IndexSet};
use std::sync::Arc;

/// A package that was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// The packages it imports, with the least version of each.
    pub needs: IndexMap<String, String>,
    /// The SHA-256 of its text.
    pub sha256: String,
    words: Vocabulary,
    /// The things it declares; the others in `words` are of the packages it imports.
    own: IndexSet<String>,
}
/// The packages that came with a text, by name.
pub type Packages = IndexMap<String, Arc<Package>>;
/// What one import takes from a package.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub package: Arc<Package>,
    /// The thing it names; none when it takes all.
    pub thing: Option<String>,
    pub words: Vocabulary,
}

/// The three numbers of a version.
pub fn version(text: &str) -> Option<[u64; 3]> {
    let plain = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'));
    let numbers: Vec<u64> = text.split('.').map(|n| n.parse().ok().filter(|_| plain(n))).collect::<Option<_>>()?;
    numbers.try_into().ok()
}
/// A version serves who needs another: it is not older, and its first number is the same.
pub fn serves(is: &str, needed: &str) -> bool {
    matches!((version(is), version(needed)), (Some(a), Some(b)) if a[0] == b[0] && a >= b)
}
/// A name of a package may be the path of a file: small letters, digits and "_", with dots between.
pub fn is_name(name: &str) -> bool {
    let rest = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    name.split('.').all(|p| p.starts_with(|c: char| c.is_ascii_lowercase()) && p.bytes().all(rest))
}

impl Package {
    /// `known`: the packages it may import.
    pub fn read(file: &str, text: &str, known: &Packages) -> Result<Self, String> {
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
                Body::Kind(_) | Body::Relation(_) => {}
                _ => {
                    return Err(format!("{file}:{} E003: a package has kinds, relations and things, and no other block", b.line));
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
        Ok(Self { name, version: m.version, needs: m.needs, sha256, words: read.document.vocabulary(), own })
    }
    /// The thing, what it is a part of, and so on.
    fn wholes<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        let things = &self.words.things;
        std::iter::successors(Some(id), |i| things.get(*i)?.of.as_deref()).take(things.len() + 1)
    }
    /// A thing is the one that is named, or is a part of it.
    fn inside(&self, id: &str, name: &str) -> bool {
        self.wholes(id).any(|i| i == name)
    }
    /// The kinds and relations, and the things it declares, or the one named with its parts; and what these name in turn. So
    /// no relation is left with one side.
    fn take(&self, name: Option<&str>) -> Vocabulary {
        let all = &self.words.things;
        let mut next: Vec<&str> =
            self.own.iter().map(String::as_str).filter(|id| name.is_none_or(|n| self.inside(id, n))).collect();
        let mut taken: IndexSet<&str> = IndexSet::new();
        while let Some(id) = next.pop() {
            if let Some(t) = all.get(id).filter(|_| taken.insert(id)) {
                next.extend(t.of.iter().chain(t.relations.values().flatten()).map(String::as_str))
            }
        }
        let things = all.iter().filter(|(id, _)| taken.contains(id.as_str())).map(|(id, t)| (id.clone(), t.clone())).collect();
        Vocabulary { kinds: self.words.kinds.clone(), relations: self.words.relations.clone(), things, ..Default::default() }
    }
    fn own(&self) -> impl Iterator<Item = (&String, &Thing)> {
        self.own.iter().filter_map(|id| self.words.things.get_key_value(id))
    }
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
    if let Some(n) = thing.as_ref().filter(|n| !package.own.contains(*n)) {
        let near = crate::parse::nearest(n, package.own.iter().map(String::as_str));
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
        .or_else(|| of("thing", &a.things, &b.things))
}
/// For a name that a text says and nothing declares: the import that brings it.
pub(crate) fn offer(said: &str, v: &Vocabulary) -> Option<String> {
    let id = said.split(['.', ' ']).next()?;
    let p = v.packages.values().find(|p| p.own.contains(id))?;
    // what is imported is the whole, not its part
    let whole = p.wholes(id).filter(|i| p.own.contains(*i)).last()?;
    Some(format!(": it is in a package, write import {}.{whole}", p.name))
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
    said.extend(own.flat_map(|t| t.relations.values().flatten().chain(&t.of).cloned()));
    let used = |x: &Import| {
        let of = |s: &String| x.package.own.contains(s) && x.thing.as_ref().is_none_or(|n| x.package.inside(s, n));
        said.iter().any(of)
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
        Package::read(&texts[0].0, &texts[0].1, &known)?;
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
        let p = Package::read(&file, &text, &out)?;
        if out.contains_key(&p.name) {
            return Err(format!("{file} E204: the package {} came twice", p.name));
        }
        out.insert(p.name.clone(), Arc::new(p));
    }
    Ok(out)
}
/// The packages, or the things of them that have these words in their name, their number or their source.
pub fn list(words: &str, known: &Packages) -> String {
    let mut out = String::new();
    let words = words.to_lowercase();
    for p in known.values() {
        if words.is_empty() {
            out += &format!("{} {}  {} things  sha256 {}\n", p.name, p.version, p.own.len(), p.sha256);
            continue;
        }
        for (id, t) in p.own().filter(|(_, t)| t.of.is_none()) {
            let source = t.origin.source.as_deref().unwrap_or_default();
            if format!("{}.{id} {} {source}", p.name, t.is).to_lowercase().contains(&words) {
                out += &format!("import {}.{id}  # {source}\n", p.name)
            }
        }
    }
    out
}
