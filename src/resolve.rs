//! Which version of each package a book has. This part decides, and opens nothing: what is kept beside the book and what is
//! published come by two ports, `Kept` and `Published`.
use crate::pack;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
}

/// The packages beside a book.
pub trait Kept {
    /// The text in the place of a package; none when there is nothing there.
    fn text(&self, name: &str) -> Result<Option<String>, String>;
}
/// The packages that others published, at a place that `from` names.
pub trait Published {
    /// The SHA-256 of each version.
    fn versions(&self, from: &str, name: &str) -> Result<BTreeMap<String, String>, String>;
    fn text(&self, from: &str, name: &str, version: &str) -> Result<String, String>;
}

/// What is asked: a package, its version when it is not the newest, and where it is.
#[derive(Clone, Copy)]
pub struct Asked<'a> {
    pub name: &'a str,
    pub version: Option<&'a str>,
}
/// What a book will have: nothing was written yet.
#[derive(Debug)]
pub struct Plan {
    pub lock: Lock,
    /// The text of each package of the lock.
    pub texts: BTreeMap<String, String>,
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

/// The newest version that `serves`, with its print.
fn choose(there: &dyn Published, from: &str, name: &str, serves: impl Fn(&str) -> bool) -> Result<Option<Locked>, String> {
    let all = there.versions(from, name)?.into_iter();
    let good = all.filter_map(|(v, sha)| Some((pack::version(&v)?, v, sha))).filter(|(_, v, _)| serves(v));
    Ok(good.max().map(|(_, version, sha256)| Locked { version, sha256, from: from.to_owned() }))
}
fn bring(there: &dyn Published, name: &str, of: &Locked) -> Result<String, String> {
    let text = there.text(&of.from, name, &of.version)?;
    if crate::prints::sha256(text.as_bytes()) != of.sha256 {
        return Err(format!("E402: {name} {} from {} is not the text that its print says", of.version, of.from));
    }
    Ok(text)
}

/// The packages of the lock, the one that is asked, and what they need, all of them read.
pub fn plan(
    mut lock: Lock,
    asked: Option<Asked<'_>>,
    from: &str,
    here: &dyn Kept,
    there: &dyn Published,
) -> Result<Plan, String> {
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for (n, l) in &lock.packages {
        let text = match here.text(n)? {
            Some(t) => lock.accepts(n, &t).map(|()| t).map_err(|e| format!("{n} {e}"))?,
            None => bring(there, n, l)?,
        };
        texts.insert(n.clone(), text);
    }
    if let Some(Asked { name: n, version }) = asked {
        if !pack::is_name(n) {
            return Err(format!("\"{n}\" is not the name of a package: small letters, digits and \"_\", with dots between"));
        }
        if !lock.packages.contains_key(n) && here.text(n)?.is_some() {
            return Err(format!("{n} is here and did not come from psefo add: it is not written over"));
        }
        let l = choose(there, from, n, |v| version.is_none_or(|asked| asked == v))?;
        let l = l.ok_or_else(|| format!("{from} has no {n} {}", version.unwrap_or_default()))?;
        texts.insert(n.to_owned(), bring(there, n, &l)?);
        lock.packages.insert(n.to_owned(), l);
    }
    // what the packages need, and what these need in turn. `own`: one that the author wrote, which is read and not written
    let mut own: BTreeMap<String, String> = BTreeMap::new();
    let mut next: Vec<String> = texts.keys().cloned().collect();
    while let Some(n) = next.pop() {
        for (other, least) in pack::needs(texts.get(&n).unwrap_or_else(|| &own[&n])) {
            if let Some(l) = lock.packages.get(&other) {
                if !pack::serves(&l.version, &least) {
                    return Err(format!(
                        "{n} needs {other} \"{least}\", and psefo.lock has \"{}\": psefo add {other}",
                        l.version
                    ));
                }
                continue;
            }
            if own.contains_key(&other) {
                continue;
            }
            if let Some(t) = here.text(&other)? {
                lock.accepts(&other, &t).map_err(|e| format!("{other} {e}"))?;
                own.insert(other.clone(), t);
            } else {
                let from = lock.packages.get(&n).map_or(from, |l| &l.from).to_owned();
                let l = choose(there, &from, &other, |v| pack::serves(v, &least))?;
                let l = l.ok_or_else(|| format!("{n} needs {other} \"{least}\", and {from} has none that serves"))?;
                texts.insert(other.clone(), bring(there, &other, &l)?);
                lock.packages.insert(other.clone(), l);
            }
            next.push(other)
        }
    }
    let read = pack::read_all(texts.iter().chain(&own).map(|(n, t)| (n.clone(), t.clone())).collect())?;
    for (n, l) in &lock.packages {
        if read.get(n).is_none_or(|p| p.version != l.version) {
            return Err(format!("the text that came for {n} {} says another name or another version", l.version));
        }
    }
    Ok(Plan { lock, texts })
}
