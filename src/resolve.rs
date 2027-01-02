//! Which version of each package a book has. This part decides, and opens nothing: what is kept beside the book and what is
//! published come by two ports, `Kept` and `Published`.
use crate::model::Release;
use crate::pack::{self, Package};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// `psefo.lock`: the packages that were brought, each with its version, its print and where it came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub packages: BTreeMap<String, Locked>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locked {
    pub version: String,
    pub sha256: String,
    pub from: String,
    /// Nobody asked for it: it came because another package needs it, and it goes when none does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needed: bool,
}

/// The packages beside a book.
pub trait Kept {
    /// The text in the place of a package; none when there is nothing there.
    fn text(&self, name: &str) -> Result<Option<String>, String>;
}
/// The packages that others published, at a place that `from` names.
pub trait Published {
    fn versions(&self, from: &str, name: &str) -> Result<BTreeMap<String, Release>, String>;
    fn text(&self, from: &str, name: &str, version: &str) -> Result<String, String>;
}

/// What is asked of the packages of a book.
#[derive(Clone, Copy)]
pub enum Change<'a> {
    /// What the lock has, and nothing else.
    Nothing,
    /// A package that the author wrote, which is here, and what it needs.
    Own(&'a str),
    /// A package, and its version when it is not the newest.
    Add {
        name: &'a str,
        version: Option<&'a str>,
    },
    Remove(&'a [String]),
    /// These, or all when none is named, to the newest version that breaks nothing.
    Update(&'a [String]),
}
/// What a book will have: nothing was written yet.
#[derive(Debug)]
pub struct Plan {
    pub lock: Lock,
    /// The text of each package of the lock.
    pub texts: BTreeMap<String, String>,
    /// The packages that the author wrote and the others need.
    pub own: BTreeMap<String, String>,
}
impl Plan {
    /// Every package, each read after the ones it imports.
    pub fn read(&self) -> Result<pack::Packages, String> {
        pack::read_all(self.texts.iter().chain(&self.own).map(|(n, t)| (n.clone(), t.clone())).collect())
    }
}

impl Lock {
    /// A text in the place of a package is that package, and the one that was brought.
    pub fn accepts(&self, name: &str, text: &str) -> Result<(), String> {
        if pack::named(text) != Some(name) {
            return Err(format!("E003: it has the place of the package {name} and does not say package {name}"));
        }
        match self.packages.get(name) {
            Some(l) if l.sha256 != crate::prints::sha256(text.as_bytes()) => {
                Err("E402: it is not the text in psefo.lock: a package that was brought is not changed by hand".into())
            }
            _ => Ok(()),
        }
    }
}

/// The text of a version, which is the one of its print.
pub fn bring(there: &dyn Published, name: &str, of: &Locked) -> Result<String, String> {
    let text = there.text(&of.from, name, &of.version)?;
    if crate::prints::sha256(text.as_bytes()) != of.sha256 {
        return Err(format!("E402: {name} {} from {} is not the text that its print says", of.version, of.from));
    }
    Ok(text)
}
/// The newest version that was not withdrawn and that is accepted.
pub fn newest(all: &BTreeMap<String, Release>, accepts: impl Fn(&str) -> bool) -> Option<&str> {
    let good = all.iter().filter(|(v, r)| r.withdrawn.is_none() && accepts(v));
    good.max_by_key(|(v, _)| pack::version(v)).map(|(v, _)| v.as_str())
}

#[derive(Clone)]
enum Wish {
    Any,
    Is(String),
    Serves(String),
}
impl Wish {
    fn takes(&self, version: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Is(v) => v == version,
            Self::Serves(v) => pack::serves(version, v),
        }
    }
}
/// One package that has to be there, and who says so; the book itself when there is no name.
#[derive(Clone)]
struct Need {
    name: String,
    by: Option<String>,
    wish: Wish,
    from: String,
}
impl Need {
    fn said(&self) -> String {
        let by = self.by.as_deref().unwrap_or("the book");
        match &self.wish {
            Wish::Any => format!("{by} needs {}", self.name),
            Wish::Is(v) | Wish::Serves(v) => format!("{by} needs {} \"{v}\"", self.name),
        }
    }
}
/// A version that was taken, and its text. `of` is none for a package that the author wrote.
#[derive(Clone)]
struct Pick {
    version: String,
    of: Option<Locked>,
    text: String,
}
type Picks = BTreeMap<String, Pick>;

/// More ways than this to put the versions together, and the program stops looking.
const MOST: usize = 10_000;
struct Search<'a> {
    lock: &'a Lock,
    /// The ones that go to the newest, and do not stay as they are.
    moves: BTreeSet<String>,
    here: &'a dyn Kept,
    there: &'a dyn Published,
    versions: BTreeMap<(String, String), BTreeMap<String, Release>>,
    texts: BTreeMap<(String, String), String>,
    tried: usize,
    /// Why the first way did not serve: the one that is nearest to what was asked.
    why: Option<String>,
}
impl Search<'_> {
    fn no(&mut self, why: String) {
        self.why.get_or_insert(why);
    }
    fn versions(&mut self, from: &str, name: &str) -> Result<BTreeMap<String, Release>, String> {
        let key = (from.to_owned(), name.to_owned());
        if !self.versions.contains_key(&key) {
            self.versions.insert(key.clone(), self.there.versions(from, name)?);
        }
        Ok(self.versions[&key].clone())
    }
    fn text(&mut self, name: &str, of: &Locked) -> Result<String, String> {
        let key = (name.to_owned(), of.sha256.clone());
        if let Some(t) = self.texts.get(&key) {
            return Ok(t.clone());
        }
        let text = bring(self.there, name, of)?;
        self.texts.insert(key, text.clone());
        Ok(text)
    }
    /// What may be taken for a need, the best first. To stay as it is opens no connection.
    fn take(&mut self, need: &Need, mut each: impl FnMut(&mut Self, Pick) -> Result<bool, String>) -> Result<(), String> {
        let name = need.name.as_str();
        let locked = self.lock.packages.get(name).cloned();
        if locked.is_none()
            && let Some(text) = self.here.text(name)?
        {
            self.lock.accepts(name, &text).map_err(|e| format!("{name} {e}"))?;
            let version = pack::says_version(&text).unwrap_or_default().to_owned();
            if need.wish.takes(&version) {
                each(self, Pick { version, of: None, text })?;
            } else {
                self.no(format!("{}, and the one here, which did not come from psefo add, is \"{version}\"", need.said()))
            }
            return Ok(());
        }
        let stays = locked.filter(|l| !self.moves.contains(name) && need.wish.takes(&l.version));
        if let Some(l) = &stays {
            let text = self.text(name, l)?;
            if each(self, Pick { version: l.version.clone(), of: Some(l.clone()), text })? {
                return Ok(());
            }
        }
        let all = self.versions(&need.from, name)?;
        let mut good: Vec<(&String, &Release)> = all.iter().filter(|(v, _)| need.wish.takes(v)).collect();
        good.sort_by_key(|(v, _)| Reverse(pack::version(v)));
        if good.is_empty() {
            self.no(format!("{}, and {} has none that serves", need.said(), need.from))
        }
        for (version, r) in good {
            if stays.as_ref().is_some_and(|l| l.version == *version) {
                continue;
            }
            // who has a version that was withdrawn keeps it when no other serves
            let has = self.lock.packages.get(name).is_some_and(|l| l.version == *version) && !matches!(need.wish, Wish::Is(_));
            if let Some(why) = r.withdrawn.as_ref().filter(|_| !has) {
                self.no(format!("{}, and {name} {version} was withdrawn: {why}", need.said()));
                continue;
            }
            let of = Locked { version: version.clone(), sha256: r.sha256.clone(), from: need.from.clone(), needed: false };
            let text = self.text(name, &of)?;
            if each(self, Pick { version: version.clone(), of: Some(of), text })? {
                return Ok(());
            }
        }
        Ok(())
    }
    /// Takes a version for each need, and goes back to another where two do not agree.
    fn solve(&mut self, mut left: Vec<Need>, have: Picks) -> Result<Option<Picks>, String> {
        let need = loop {
            let Some(need) = left.pop() else { return Ok(Some(have)) };
            match have.get(&need.name) {
                None => break need,
                Some(p) if need.wish.takes(&p.version) => {}
                Some(p) => {
                    self.no(format!("{}, and the one that serves the others is \"{}\"", need.said(), p.version));
                    return Ok(None);
                }
            }
        };
        let mut found = None;
        self.take(&need, |me, pick| {
            me.tried += 1;
            if me.tried > MOST {
                return Err(format!("{}: no way was found in {MOST} to put the versions together", need.said()));
            }
            let from = pick.of.as_ref().map_or(&need.from, |l| &l.from);
            let mut next = left.clone();
            for (name, least) in pack::needs(&pick.text) {
                let from = me.lock.packages.get(&name).map_or(from, |l| &l.from).clone();
                next.push(Need { name, by: Some(need.name.clone()), wish: Wish::Serves(least), from })
            }
            let mut have = have.clone();
            have.insert(need.name.clone(), pick);
            found = me.solve(next, have)?;
            Ok(found.is_some())
        })?;
        Ok(found)
    }
}

fn is_name(n: &str) -> Result<(), String> {
    let why = || format!("\"{n}\" is not the name of a package: small letters, digits and \"_\", with dots between");
    if pack::is_name(n) { Ok(()) } else { Err(why()) }
}

/// The packages of the lock after a change, and what they need, with all that is new read. What was not asked to move stays as it is,
/// unless nothing serves with it there.
pub fn plan(lock: Lock, change: Change<'_>, from: &str, here: &dyn Kept, there: &dyn Published) -> Result<Plan, String> {
    let mut texts = BTreeMap::new();
    for (n, l) in &lock.packages {
        if let Some(t) = here.text(n)? {
            lock.accepts(n, &t).map_err(|e| format!("{n} {e}"))?;
            texts.insert((n.clone(), l.sha256.clone()), t);
        }
    }
    let kept: BTreeSet<String> = texts.keys().map(|(n, _)| n.clone()).collect();
    let locked = |n: &String| {
        is_name(n)?;
        if lock.packages.contains_key(n) { Ok(()) } else { Err(format!("{n} is not in psefo.lock")) }
    };
    let (mut moves, mut gone) = (BTreeSet::new(), BTreeSet::new());
    let mut asked: Option<Need> = None;
    match change {
        Change::Nothing => {}
        Change::Own(name) => asked = Some(Need { name: name.to_owned(), by: None, wish: Wish::Any, from: from.to_owned() }),
        Change::Add { name, version } => {
            is_name(name)?;
            if !lock.packages.contains_key(name) && here.text(name)?.is_some() {
                return Err(format!("{name} is here and did not come from psefo add: it is not written over"));
            }
            moves.insert(name.to_owned());
            let wish = version.map_or(Wish::Any, |v| Wish::Is(v.to_owned()));
            asked = Some(Need { name: name.to_owned(), by: None, wish, from: from.to_owned() })
        }
        Change::Remove(names) => {
            names.iter().try_for_each(locked)?;
            gone.extend(names.iter().cloned())
        }
        Change::Update(names) => {
            names.iter().try_for_each(locked)?;
            moves.extend(if names.is_empty() { lock.packages.keys().cloned().collect() } else { names.to_vec() })
        }
    }
    let others =
        lock.packages.iter().filter(|(n, l)| !l.needed && !gone.contains(*n) && asked.as_ref().is_none_or(|a| a.name != **n));
    let mut left: Vec<Need> = others
        .map(|(n, l)| Need { name: n.clone(), by: None, wish: Wish::Serves(l.version.clone()), from: l.from.clone() })
        .collect();
    // the last is the first to be taken: what was asked decides, and the others have to agree with it
    left.reverse();
    left.extend(asked);
    let roots: BTreeSet<String> = left.iter().map(|n| n.name.clone()).collect();
    let mut search = Search { lock: &lock, moves, here, there, versions: BTreeMap::new(), texts, tried: 0, why: None };
    let Some(picks) = search.solve(left, Picks::new())? else { return Err(search.why.unwrap_or_default()) };
    for n in &gone {
        if picks.contains_key(n) {
            let by = picks.iter().filter(|(_, p)| pack::needs(&p.text).iter().any(|(other, _)| other == n));
            let by: Vec<&str> = by.map(|(b, _)| b.as_str()).collect();
            return Err(format!("{n} stays: {} needs it", by.join(", ")));
        }
    }
    let mut out = Plan { lock: Lock::default(), texts: BTreeMap::new(), own: BTreeMap::new() };
    for (n, p) in picks {
        match p.of {
            Some(l) => {
                out.lock.packages.insert(n.clone(), Locked { needed: !roots.contains(&n), ..l });
                out.texts.insert(n, p.text);
            }
            None => {
                out.own.insert(n, p.text);
            }
        }
    }
    // a text that was here with its print was read when it came: what is new is read, over what it needs
    let is_new = |n: &String, l: &Locked| !kept.contains(n) || lock.packages[n].sha256 != l.sha256;
    let new: Vec<(&String, &Locked)> = out.lock.packages.iter().filter(|(n, l)| is_new(n, l)).collect();
    let text = |n: &str| out.texts.get(n).or_else(|| out.own.get(n));
    let mut over: BTreeSet<String> = BTreeSet::new();
    let mut next: Vec<String> = new.iter().map(|(n, _)| (*n).clone()).collect();
    while let Some(n) = next.pop() {
        if let Some(t) = text(&n).filter(|_| !over.contains(&n)) {
            next.extend(pack::needs(t).into_iter().map(|(n, _)| n));
            over.insert(n);
        }
    }
    let read = pack::read_all(over.iter().filter_map(|n| Some((n.clone(), text(n)?.clone()))).collect())?;
    for (n, l) in new {
        if read.get(n).is_none_or(|p| p.version != l.version) {
            return Err(format!("the text that came for {n} {} says another name or another version", l.version));
        }
    }
    Ok(out)
}

/// What a text that serves with the old version may lose with the new one: a version that has any of these changes its first
/// number.
pub fn breaks(old: &Package, new: &Package) -> Vec<String> {
    let mut out = vec![];
    for (id, was) in old.own() {
        match new.words.things.get(id).filter(|_| new.own.contains(id)) {
            None => out.push(format!("the thing {id} is not there any more")),
            Some(is) if is.kind != was.kind => out.push(format!("{id} was {} and is {}", was.kind, is.kind)),
            _ => {}
        }
    }
    let gone = |what: &str, n: &String| format!("the {what} {n} is not there any more");
    out.extend(old.words.kinds.keys().filter(|k| new.kind(k).is_none()).map(|k| gone("kind", k)));
    let ties = &new.words.relations;
    out.extend(old.words.relations.keys().filter(|r| !ties.contains_key(*r)).map(|r| gone("relation", r)));
    for (id, was) in &old.words.series {
        let Some(is) = new.words.series.get(id) else {
            out.push(gone("series", id));
            continue;
        };
        if (&is.of, &is.unit, &is.each) != (&was.of, &was.unit, &was.each) {
            out.push(format!(
                "series {id} was of {} in {} each {}, and is of {} in {} each {}",
                was.of, was.unit, was.each, is.of, is.unit, is.each
            ))
        }
        let lost = was.points.iter().flat_map(|(t, all)| all.keys().map(move |d| (t, d)));
        let lost = lost.filter(|(t, d)| !is.points.get(*t).is_some_and(|all| all.contains_key(*d)));
        out.extend(lost.map(|(t, d)| format!("series {id} has no {d} of {t} any more")));
    }
    for (n, was) in &old.needs {
        if let Some(is) = new.needs.get(n).filter(|is| pack::version(is).map(|v| v[0]) != pack::version(was).map(|v| v[0])) {
            out.push(format!("it needed {n} \"{was}\" and needs \"{is}\""))
        }
    }
    out
}
