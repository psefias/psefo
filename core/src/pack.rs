//! What a package has, and which version of it serves. A text is read as a package by who reads texts.
use crate::model::{Thing, Vocabulary};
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
    pub words: Vocabulary,
    /// The things it declares; the others in `words` are of the packages it imports.
    pub own: IndexSet<String>,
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
    /// A kind that a text may ask it for.
    pub fn kind(&self, name: &str) -> Option<&crate::model::ThingKind> {
        self.words.kinds.get(name)
    }
    /// The thing, what it is a part of, and so on.
    pub fn wholes<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        let things = &self.words.things;
        std::iter::successors(Some(id), |i| things.get(*i)?.of.as_deref()).take(things.len() + 1)
    }
    /// A thing is the one that is named, or is a part of it.
    pub fn inside(&self, id: &str, name: &str) -> bool {
        self.wholes(id).any(|i| i == name)
    }
    /// The kinds, relations and pronunciations, and the things it declares, or the one named with its parts; and what these name in turn. So
    /// no relation is left with one side.
    /// A name that is of a kind brings no thing.
    pub fn take(&self, name: Option<&str>) -> Vocabulary {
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
        Vocabulary {
            kinds: self.words.kinds.clone(),
            relations: self.words.relations.clone(),
            pronunciations: self.words.pronunciations.clone(),
            things,
            ..Default::default()
        }
    }
    pub fn own(&self) -> impl Iterator<Item = (&String, &Thing)> {
        self.own.iter().filter_map(|id| self.words.things.get_key_value(id))
    }
}
