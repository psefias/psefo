//! Packages: what the language brings with it, for a text to import by name, as `import br.leis.lei_11445`.
//! A package is a text in Psefo with kinds, relations and things. It is inside the program: nothing is fetched, and one
//! version of Psefo has one version of each.
use crate::book::Book;
use crate::model::{Body, Document, Thing, Vocabulary};
use indexmap::{IndexMap, IndexSet};
use std::sync::OnceLock;

struct Package {
    name: &'static str,
    text: &'static str,
    read: OnceLock<Vocabulary>,
}
static ALL: [Package; 1] = [Package { name: "br.leis", text: include_str!("../packages/br/leis.psefo"), read: OnceLock::new() }];

impl Package {
    fn words(&self) -> &Vocabulary {
        self.read.get_or_init(|| crate::parse_without_rows(self.text, &Vocabulary::default()).document.vocabulary())
    }
}
/// The package of an import, and what the import takes from it: one thing, or all.
fn split(import: &str) -> Option<(&'static Package, Option<&str>)> {
    ALL.iter().find_map(|p| match import.strip_prefix(p.name)? {
        "" => Some((p, None)),
        rest => Some((p, Some(rest.strip_prefix('.')?))),
    })
}
/// A thing is the one that is named, or is inside it: an article of a law.
fn inside(all: &IndexMap<String, Thing>, id: &str, name: &str) -> bool {
    let (mut at, mut left) = (Some(id), all.len());
    while let Some(i) = at.filter(|_| left > 0) {
        if i == name {
            return true;
        }
        (at, left) = (all.get(i).and_then(|t| t.of.as_deref()), left - 1)
    }
    false
}

/// Why an import names nothing.
pub(crate) fn unknown(import: &str) -> Option<String> {
    let near = |name: &str, known: Vec<&'static str>| crate::parse::hint(crate::parse::nearest(name, known));
    match split(import) {
        None => {
            let known: Vec<&str> = ALL.iter().map(|p| p.name).collect();
            Some(format!("there is no package \"{import}\": the packages are {}", known.join(", ")))
        }
        Some((p, Some(name))) if !p.words().things.contains_key(name) => {
            let known = p.words().things.keys().map(String::as_str).collect();
            Some(format!("there is no \"{name}\" in {}{}", p.name, near(name, known)))
        }
        _ => None,
    }
}
/// What an import brings: the kinds and relations of its package, and the thing it names, with what is inside it and what
/// these name in turn. So no relation is left with one side.
pub(crate) fn vocabulary(import: &str) -> Vocabulary {
    let Some((p, name)) = split(import) else { return Vocabulary::default() };
    let all = p.words();
    let Some(name) = name else { return all.clone() };
    let mut next: Vec<&str> = all.things.keys().map(String::as_str).filter(|id| inside(&all.things, id, name)).collect();
    let mut taken: IndexSet<&str> = IndexSet::new();
    while let Some(id) = next.pop() {
        if let Some((_, t)) = all.things.get_key_value(id).filter(|(id, _)| taken.insert(id)) {
            next.extend(t.of.iter().chain(t.relations.values().flatten()).map(String::as_str))
        }
    }
    let things = all.things.iter().filter(|(id, _)| taken.contains(id.as_str())).map(|(id, t)| (id.clone(), t.clone())).collect();
    Vocabulary { kinds: all.kinds.clone(), relations: all.relations.clone(), things, ..Default::default() }
}
/// For a name that a text says and nothing declares: the import that brings it.
pub(crate) fn offer(said: &str) -> Option<String> {
    let id = said.split(['.', ' ']).next()?;
    let p = ALL.iter().find(|p| p.words().things.contains_key(id))?;
    Some(format!(": it is in a package, write import {}.{}", p.name, whole(p, id)))
}
/// The law of an article: what is imported is the whole.
fn whole<'a>(p: &'a Package, id: &'a str) -> &'a str {
    let things = &p.words().things;
    let (mut at, mut left) = (id, things.len());
    while let Some(o) = things.get(at).and_then(|t| t.of.as_deref()).filter(|_| left > 0) {
        (at, left) = (o, left - 1)
    }
    at
}
/// For a thing typed by hand that nothing declares: the import that brings it, and its slot.
pub(crate) fn holds(kind: &str, is: impl Fn(&str) -> bool) -> Option<String> {
    ALL.iter().find_map(|p| {
        let (id, _) = p.words().things.iter().find(|(_, t)| t.kind == kind && t.of.is_none() && is(&t.is))?;
        Some(format!("it is in a package, write import {}.{id} and {{{id}}}", p.name))
    })
}
/// The imports of a book that none of its texts says.
pub(crate) fn unused(b: &Book) -> Vec<String> {
    let imports: IndexSet<&str> =
        b.all.blocks.iter().filter(|x| matches!(x.body, Body::Package)).map(|x| x.id.as_str()).collect();
    if imports.is_empty() {
        return vec![];
    }
    let part = |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-'));
    let texts = b.files.iter().flat_map(|(_, t)| t.lines()).filter(|l| !l.starts_with("import "));
    let mut said: IndexSet<String> = texts.flat_map(|l| l.split(part)).map(str::to_owned).collect();
    // a thing of the book may name one of a package by any of its spellings
    let things = crate::thing::resolved(&crate::thing::Index::of(&b.vocabulary));
    let own = b.all.blocks.iter().filter(|x| matches!(x.body, Body::Thing(_))).filter_map(|x| things.get(&x.id));
    said.extend(own.flat_map(|t| t.relations.values().flatten().chain(&t.of).cloned()));
    let used = |import: &str| {
        let Some((p, name)) = split(import) else { return true };
        let all = &p.words().things;
        said.iter().any(|s| all.contains_key(s) && name.is_none_or(|n| inside(all, s, n)))
    };
    imports.into_iter().filter(|i| !used(i)).map(|i| format!("import {i} is of no use: no text says it")).collect()
}
/// The packages a book imports, with the print of each.
pub(crate) fn prints(all: &Document) -> IndexMap<&'static str, String> {
    let imports = all.blocks.iter().filter(|x| matches!(x.body, Body::Package));
    imports.filter_map(|x| split(&x.id)).map(|(p, _)| (p.name, crate::prints::sha256(p.text.as_bytes()))).collect()
}
/// The packages, or the things of them that have these words in their name, their number or their source.
pub fn list(words: &str) -> String {
    let mut out = String::new();
    let words = words.to_lowercase();
    for p in &ALL {
        let v = p.words();
        if words.is_empty() {
            out += &format!("{}  {} things  sha256 {}\n", p.name, v.things.len(), crate::prints::sha256(p.text.as_bytes()));
            continue;
        }
        for (id, t) in v.things.iter().filter(|(_, t)| t.of.is_none()) {
            let source = t.origin.source.clone().unwrap_or_default();
            if format!("{}.{id} {} {source}", p.name, t.is).to_lowercase().contains(&words) {
                out += &format!("import {}.{id}  # {source}\n", p.name)
            }
        }
    }
    out
}
