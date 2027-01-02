//! What a package has, and which version of it serves. A text is read as a package by who reads texts.
use crate::model::{Series, Thing, Vocabulary};
use crate::rows::Row;
use indexmap::{IndexMap, IndexSet};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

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
    pub spelt: Spelt,
    pub taken: Taken,
}
/// What each import takes of a package, and the rows of its series, made once. As `Spelt`, it follows from the package.
#[derive(Default)]
pub struct Taken {
    words: Mutex<HashMap<Option<String>, Arc<Vocabulary>>>,
    /// The rows of each series.
    series: Mutex<HashMap<String, Arc<Vec<Row>>>>,
}
impl Clone for Taken {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for Taken {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for Taken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Taken")
    }
}
/// The things of a package by each way to write them, made when somebody first asks. It follows from the package, and so two
/// packages do not differ by it.
#[derive(Default)]
pub struct Spelt(OnceLock<HashMap<String, Vec<usize>>>);
impl Clone for Spelt {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for Spelt {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for Spelt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Spelt")
    }
}
/// The packages that came with a text, by name.
pub type Packages = IndexMap<String, Arc<Package>>;
/// What one import takes from a package.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub package: Arc<Package>,
    /// The thing it names; none when it takes all.
    pub thing: Option<String>,
    pub words: Arc<Vocabulary>,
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
    /// The series that an import takes: all, or the one it names.
    fn series_of(&self, name: Option<&str>) -> impl Iterator<Item = (&String, &Arc<crate::model::Series>)> {
        self.words.series.iter().filter(move |(id, _)| name.is_none_or(|n| n == id.as_str()))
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
    pub fn take(&self, name: Option<&str>) -> Arc<Vocabulary> {
        let mut made = self.taken.words.lock().unwrap_or_else(|e| e.into_inner());
        made.entry(name.map(str::to_owned)).or_insert_with(|| Arc::new(self.part(name))).clone()
    }
    fn part(&self, name: Option<&str>) -> Vocabulary {
        let all = &self.words.things;
        let mut next: Vec<&str> =
            self.own.iter().map(String::as_str).filter(|id| name.is_none_or(|n| self.inside(id, n))).collect();
        next.extend(self.series_of(name).flat_map(|(_, s)| s.points.keys()).map(String::as_str));
        let mut taken: IndexSet<&str> = IndexSet::new();
        while let Some(id) = next.pop() {
            if let Some(t) = all.get(id).filter(|_| taken.insert(id)) {
                next.extend(t.of.iter().chain(t.relations.values().flatten().map(|e| &e.to)).map(String::as_str))
            }
        }
        let things = all.iter().filter(|(id, _)| taken.contains(id.as_str())).map(|(id, t)| (id.clone(), t.clone())).collect();
        let mut out = Vocabulary {
            kinds: self.words.kinds.clone(),
            relations: self.words.relations.clone(),
            pronunciations: self.words.pronunciations.clone(),
            things,
            ..Default::default()
        };
        for (id, s) in self.series_of(name) {
            out.add_series(id, s.clone())
        }
        out
    }
    /// The rows of a series of it. None: this series is not the one it has.
    pub fn rows(&self, id: &str, series: &Arc<Series>) -> Option<Arc<Vec<Row>>> {
        self.words.series.get(id).filter(|s| Arc::ptr_eq(s, series))?;
        let mut made = self.taken.series.lock().unwrap_or_else(|e| e.into_inner());
        Some(made.entry(id.to_owned()).or_insert_with(|| Arc::new(crate::series::rows(&self.words, series))).clone())
    }
    /// The things it declares that are written so, in their order.
    pub fn spelt(&self, key: &str) -> impl Iterator<Item = (&String, &Arc<Thing>)> {
        let all = self.spelt.0.get_or_init(|| {
            let mut all: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, id) in self.own.iter().enumerate() {
                let Some(t) = self.words.things.get(id) else { continue };
                for s in crate::typed::spellings(id, t) {
                    let here = all.entry(s.to_owned()).or_default();
                    if here.last() != Some(&i) {
                        here.push(i)
                    }
                }
            }
            all
        });
        let ids = all.get(key).into_iter().flatten().filter_map(|i| self.own.get_index(*i));
        ids.filter_map(|id| self.words.things.get_key_value(id))
    }
    pub fn own(&self) -> impl Iterator<Item = (&String, &Arc<Thing>)> {
        self.own.iter().filter_map(|id| self.words.things.get_key_value(id))
    }
}
