//! The packages on the disk and at the place where they are published: what `psefo::resolve` decides is read and written here.
//! `packages/a/b.psefo` is the package a.b, in the folder of the text that imports it or in one above, and `psefo.lock` is
//! beside `packages/`.
//!
//! A place is a folder or an https address with `a/b/index.json`, the SHA-256 of each version, and `a/b/1.0.0.psefo`, a text
//! that never changes. Nothing that comes is executed: it is read as Psefo.
use psefo::pack;
use psefo::resolve::{self, Asked, Kept, Lock, Published};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};

const LOCK: &str = "psefo.lock";
const FROM: &str = "https://raw.githubusercontent.com/psefias/psefo-packages/main";

fn there(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}
fn lock_of(root: &Path) -> Result<Lock, String> {
    let path = root.join(LOCK);
    let read = |t: String| serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display()));
    there(&path)?.map_or_else(|| Ok(Lock::default()), read)
}
/// `packages/a/b.psefo`, of the package a.b.
fn place(root: &Path, name: &str) -> PathBuf {
    root.join("packages").join(name.replace('.', "/") + ".psefo")
}
fn kept(root: &Path, name: &str, lock: &Lock) -> Result<(String, String), String> {
    let file = place(root, name).display().to_string();
    let text = fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    lock.accepts(name, &text).map_err(|e| format!("{file} {e}"))?;
    Ok((file, text))
}

/// The packages that these texts import, and the others of the lock, for a name that is said and not imported.
pub fn beside(texts: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = vec![];
    let mut have: Vec<String> = texts.iter().filter_map(|(_, t)| pack::named(t)).map(str::to_owned).collect();
    let mut roots: Vec<PathBuf> = vec![];
    let mut at = 0;
    while let Some((file, text)) = texts.iter().chain(&out).nth(at).cloned() {
        at += 1;
        let file = fs::canonicalize(&file).or_else(|_| std::env::current_dir().map(|d| d.join(&file))).unwrap_or_default();
        for name in pack::imported(&text) {
            // of "a.b.c", the package a.b.c before a.b with the thing c
            let names = std::iter::successors(Some(name), |n| n.rsplit_once('.').map(|(whole, _)| whole));
            let names: Vec<&str> = names.filter(|n| pack::is_name(n)).collect();
            if names.iter().any(|n| have.iter().any(|h| h == n)) {
                continue;
            }
            let found = names.iter().find_map(|n| file.ancestors().skip(1).find(|d| place(d, n).is_file()).map(|d| (d, *n)));
            if let Some((root, name)) = found {
                out.push(kept(root, name, &lock_of(root)?)?);
                have.push(name.to_owned())
            }
        }
        if let Some(root) = file.ancestors().skip(1).find(|d| d.join(LOCK).is_file()).filter(|d| !roots.iter().any(|r| r == d)) {
            roots.push(root.to_owned());
            let lock = lock_of(root)?;
            for name in lock.packages.keys() {
                if !have.contains(name) {
                    if !place(root, name).is_file() {
                        return Err(format!("{name} is in {} and not in packages/: run psefo add", root.join(LOCK).display()));
                    }
                    out.push(kept(root, name, &lock)?);
                    have.push(name.clone())
                }
            }
        }
    }
    Ok(out)
}

struct Folder<'a>(&'a Path);
impl Kept for Folder<'_> {
    fn text(&self, name: &str) -> Result<Option<String>, String> {
        there(&place(self.0, name))
    }
}
struct Places;
impl Places {
    fn read(from: &str, path: &str) -> Result<String, String> {
        let address = format!("{}/{path}", from.trim_end_matches('/'));
        if !from.contains("://") {
            return fs::read_to_string(&address).map_err(|e| format!("{address}: {e}"));
        }
        if !from.starts_with("https://") {
            return Err(format!("{from}: packages come from a folder or from an https address"));
        }
        fetched(&address)
    }
}
#[cfg(feature = "source")]
fn fetched(address: &str) -> Result<String, String> {
    use psefo::source::web::{Get, Https};
    const LARGEST: u64 = 50_000_000;
    let page = Https::default().get(address, LARGEST)?;
    match page.status {
        200 if page.body.len() as u64 > LARGEST => Err(format!("{address} is larger than {LARGEST} bytes")),
        200 => String::from_utf8(page.body).map_err(|_| format!("{address} is not UTF-8")),
        404 => Err(format!("there is no {address}")),
        n => Err(format!("{address} answered {n}")),
    }
}
#[cfg(not(feature = "source"))]
fn fetched(_: &str) -> Result<String, String> {
    Err(crate::left_out("source"))
}
impl Published for Places {
    fn versions(&self, from: &str, name: &str) -> Result<BTreeMap<String, String>, String> {
        let index = Self::read(from, &format!("{}/index.json", name.replace('.', "/")))?;
        serde_json::from_str(&index).map_err(|e| format!("the index of {name}: {e}"))
    }
    fn text(&self, from: &str, name: &str, version: &str) -> Result<String, String> {
        Self::read(from, &format!("{}/{version}.psefo", name.replace('.', "/")))
    }
}

/// `psefo add [NAME [VERSION]]`: brings a package and the ones it needs, or, with no name, those of the lock.
pub fn add(here: &Path, asked: &[String], from: Option<&str>) -> Result<String, String> {
    let root = here.ancestors().find(|d| d.join(LOCK).is_file()).unwrap_or(here);
    let asked = match asked {
        [] => None,
        [name] => Some(Asked { name, version: None }),
        [name, version] => Some(Asked { name, version: Some(version) }),
        _ => return Err("add needs one package, and its version if not the newest: psefo add NAME 1.0.0".into()),
    };
    let plan = resolve::plan(lock_of(root)?, asked, from.unwrap_or(FROM), &Folder(root), &Places)?;
    let write = |path: &Path, t: &str| fs::write(path, t).map_err(|e| format!("{}: {e}", path.display()));
    let mut said = String::new();
    for (n, t) in &plan.texts {
        let path = place(root, n);
        if there(&path)?.as_ref() != Some(t) {
            fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| format!("{}: {e}", path.display()))?;
            write(&path, t)?;
            said += &format!("{n} {}  {}\n", plan.lock.packages[n].version, path.display())
        }
    }
    write(&root.join(LOCK), &(serde_json::to_string_pretty(&plan.lock).map_err(|e| e.to_string())? + "\n"))?;
    Ok(if said.is_empty() { format!("nothing to bring: {} package(s) in {LOCK}\n", plan.lock.packages.len()) } else { said })
}
