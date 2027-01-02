//! The packages on the disk and at the place where they are published: what `psefo::resolve` decides is read and written here.
//! `packages/a/b.psefo` is the package a.b, in the folder of the text that imports it or in one above, and `psefo.lock` is
//! beside `packages/`.
//!
//! A place is a folder or an https address with `a/b/index.psefo`, the SHA-256 of each version, and `a/b/1.0.0.psefo`, a text
//! that never changes. `psefo publish` writes in a folder, and sends nothing. Nothing that comes is executed: it is read as Psefo.
use psefo::model::Release;
use psefo::pack;
use psefo::resolve::{self, Change, Kept, Lock, Locked, Plan, Published};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    fn versions(&self, from: &str, name: &str) -> Result<BTreeMap<String, Release>, String> {
        pack::versions(name, &Self::read(from, &index_of(name))?)
    }
    fn text(&self, from: &str, name: &str, version: &str) -> Result<String, String> {
        Self::read(from, &format!("{}/{version}.psefo", name.replace('.', "/")))
    }
}
fn index_of(name: &str) -> String {
    format!("{}/index.psefo", name.replace('.', "/"))
}
/// Nothing is brought.
struct Closed;
impl Published for Closed {
    fn versions(&self, _: &str, name: &str) -> Result<BTreeMap<String, Release>, String> {
        Err(format!("{name} is needed, and psefo.lock has none that serves: psefo add"))
    }
    fn text(&self, _: &str, name: &str, version: &str) -> Result<String, String> {
        Err(format!("{name} {version} is in psefo.lock and not in packages/: psefo add"))
    }
}

fn root_of(here: &Path) -> &Path {
    here.ancestors().find(|d| d.join(LOCK).is_file()).unwrap_or(here)
}
/// A file is there whole, or as it was.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let wrong = |e: std::io::Error| format!("{}: {e}", path.display());
    fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(wrong)?;
    let part = path.with_extension(format!("part-{}", std::process::id()));
    fs::write(&part, text).and_then(|()| fs::rename(&part, path)).map_err(|e| {
        let _ = fs::remove_file(&part);
        wrong(e)
    })
}
/// Decides the change, and then writes the packages and the lock. What is said is each package that came, moved or went.
fn change(here: &Path, asked: Change<'_>, from: &str) -> Result<String, String> {
    let root = root_of(here);
    let was = lock_of(root)?;
    let plan = resolve::plan(was.clone(), asked, from, &Folder(root), &Places)?;
    let mut said = String::new();
    for (n, t) in &plan.texts {
        let path = place(root, n);
        if there(&path)?.as_ref() != Some(t) {
            write(&path, t)?;
            let is = &plan.lock.packages[n].version;
            let before = was.packages.get(n).map(|l| &l.version).filter(|v| *v != is);
            let before = before.map(|v| format!("{v} -> ")).unwrap_or_default();
            said += &format!("{n} {before}{is}  {}\n", path.display())
        }
    }
    for (n, l) in was.packages.iter().filter(|(n, _)| !plan.lock.packages.contains_key(*n)) {
        let path = place(root, n);
        if there(&path)?.is_some() {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?
        }
        said += &format!("{n} {} goes\n", l.version)
    }
    if plan.lock != was || !root.join(LOCK).is_file() {
        write(&root.join(LOCK), &(serde_json::to_string_pretty(&plan.lock).map_err(|e| e.to_string())? + "\n"))?
    }
    Ok(if said.is_empty() { format!("nothing to bring: {} package(s) in {LOCK}\n", plan.lock.packages.len()) } else { said })
}
/// `psefo add [NAME [VERSION]]`: brings a package and the ones it needs, or, with no name, those of the lock.
pub fn add(here: &Path, asked: &[String], from: Option<&str>) -> Result<String, String> {
    let (name, version) = match asked {
        [] => return change(here, Change::Nothing, from.unwrap_or(FROM)),
        [name] => (name, None),
        [name, version] => (name, Some(version.as_str())),
        _ => return Err("add needs one package, and its version if not the newest: psefo add NAME 1.0.0".into()),
    };
    // one that is here comes again from where it came
    let lock = lock_of(root_of(here))?;
    let from = from.or(lock.packages.get(name).map(|l| l.from.as_str())).unwrap_or(FROM);
    change(here, Change::Add { name, version }, from)
}
pub fn remove(here: &Path, names: &[String]) -> Result<String, String> {
    if names.is_empty() {
        return Err("remove needs a package: psefo remove NAME".into());
    }
    change(here, Change::Remove(names), FROM)
}
pub fn update(here: &Path, names: &[String]) -> Result<String, String> {
    change(here, Change::Update(names), FROM)
}

/// The list of what a place publishes: a package as the others, with a thing for each.
const LIST: &str = "psefo.packages";
fn newest(from: &str, name: &str) -> Result<(BTreeMap<String, Release>, String, String), String> {
    if !pack::is_name(name) {
        return Err(format!("\"{name}\" is not the name of a package"));
    }
    let all = Places.versions(from, name)?;
    let version = resolve::newest(&all, |_| true).ok_or_else(|| format!("every version of {name} was withdrawn"))?.to_owned();
    let of = Locked { version: version.clone(), sha256: all[&version].sha256.clone(), from: from.to_owned(), needed: false };
    let text = resolve::bring(&Places, name, &of)?;
    Ok((all, version, text))
}
/// The published packages that have these words, each with what it has.
pub fn find(words: &str, from: Option<&str>) -> Result<Value, String> {
    let from = from.unwrap_or(FROM);
    let (_, _, text) = newest(from, LIST).map_err(|e| format!("{from} has no list of its packages, {LIST}: {e}"))?;
    let list = pack::read(LIST, &text, &pack::Packages::new())?;
    let found = list.own().filter(|(id, t)| pack::has(words, id, t));
    Ok(found.map(|(_, t)| json!({ "name": t.is, "about": t.full })).collect())
}
pub fn info(name: &str, from: Option<&str>) -> Result<Value, String> {
    let (all, version, text) = newest(from.unwrap_or(FROM), name)?;
    let mut versions: Vec<_> = all.iter().collect();
    versions.sort_by_key(|(v, _)| std::cmp::Reverse(pack::version(v)));
    let versions = versions.into_iter().map(|(v, r)| match &r.withdrawn {
        None => json!({ "version": v, "sha256": r.sha256 }),
        Some(why) => json!({ "version": v, "sha256": r.sha256, "withdrawn": why }),
    });
    let count = |block: &str| text.lines().filter(|l| l.starts_with(block)).count();
    Ok(json!({
        "name": name, "version": version, "about": pack::about(&text),
        "needs": pack::needs(&text).into_iter().collect::<BTreeMap<_, _>>(),
        "kinds": count("kind "), "relations": count("relation "), "things": count("thing "),
        "versions": versions.collect::<Vec<_>>(),
    }))
}
/// What is published and is not here. `new` is what `psefo update` brings, and `newest` may need a change in the texts.
pub fn outdated(here: &Path) -> Result<Value, String> {
    let mut out = vec![];
    for (n, l) in lock_of(root_of(here))?.packages {
        let all = Places.versions(&l.from, &n)?;
        let new = resolve::newest(&all, |v| pack::serves(v, &l.version)).filter(|v| *v != l.version);
        let last = resolve::newest(&all, |v| pack::version(v) > pack::version(&l.version)).filter(|v| Some(*v) != new);
        let withdrawn = all.get(&l.version).and_then(|r| r.withdrawn.as_ref());
        if new.is_some() || last.is_some() || withdrawn.is_some() {
            out.push(json!({ "name": n, "version": l.version, "new": new, "newest": last, "withdrawn": withdrawn }))
        }
    }
    Ok(json!(out))
}
/// Who needs whom, from the packages that somebody asked for.
pub fn tree(here: &Path) -> Result<String, String> {
    fn of(n: &str, deep: usize, plan: &Plan, seen: &mut BTreeSet<String>, out: &mut String) {
        let (version, text) = match (plan.lock.packages.get(n), plan.texts.get(n).or_else(|| plan.own.get(n))) {
            (Some(l), Some(t)) => (l.version.as_str(), t),
            (None, Some(t)) => (pack::says_version(t).unwrap_or_default(), t),
            _ => return,
        };
        let again = !seen.insert(n.to_owned());
        let needs = pack::needs(text);
        let more = if again && !needs.is_empty() { "  (above)" } else { "" };
        *out += &format!("{}{n} {version}{more}\n", "  ".repeat(deep));
        for (other, _) in needs.iter().filter(|_| !again) {
            of(other, deep + 1, plan, seen, out)
        }
    }
    let root = root_of(here);
    let plan = resolve::plan(lock_of(root)?, Change::Nothing, FROM, &Folder(root), &Closed)?;
    let (mut seen, mut out) = (BTreeSet::new(), String::new());
    for (n, _) in plan.lock.packages.iter().filter(|(_, l)| !l.needed) {
        of(n, 0, &plan, &mut seen, &mut out)
    }
    Ok(out)
}
/// Whether what is here is what the lock says, whole and with nothing more. It opens no connection.
pub fn check(here: &Path) -> Result<String, String> {
    let root = root_of(here);
    let lock = lock_of(root)?;
    let plan = resolve::plan(lock.clone(), Change::Nothing, FROM, &Folder(root), &Closed)?;
    if plan.lock != lock {
        let more: Vec<&str> = lock.packages.keys().filter(|n| !plan.lock.packages.contains_key(*n)).map(String::as_str).collect();
        return Err(format!("nobody needs {}: psefo add", more.join(", ")));
    }
    Ok(format!("{} package(s), each with the text of its print and with what it needs\n", lock.packages.len()))
}

/// `psefo new NAME`: the text of a package, for a person to go on with.
pub fn new(here: &Path, name: &str) -> Result<String, String> {
    if !pack::is_name(name) {
        return Err(format!("\"{name}\" is not the name of a package: small letters, digits and \"_\", with dots between"));
    }
    let path = place(root_of(here), name);
    if there(&path)?.is_some() {
        return Err(format!("{} is there already", path.display()));
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    write(
        &path,
        &format!(
            "package {name}\n  version \"0.1.0\"\n  about en \"{last}\"\n\nkind {last}_kind\n  name en \"{last}\"\n\n\
             thing {last}_1 is {last}_kind \"1\"\n  source \"where it is read\"\n"
        ),
    )?;
    Ok(format!("{name} 0.1.0  {}\n", path.display()))
}
struct One<'a>(&'a str, &'a str);
impl Kept for One<'_> {
    fn text(&self, name: &str) -> Result<Option<String>, String> {
        Ok((name == self.0).then(|| self.1.to_owned()))
    }
}
/// A package with the ones it needs, as a book that imports only it has them.
fn whole(name: &str, text: &str, from: &str) -> Result<Arc<pack::Package>, String> {
    let all = resolve::plan(Lock::default(), Change::Own(name), from, &One(name, text), &Places)?.read()?;
    all.get(name).cloned().ok_or_else(|| format!("{name} was not read"))
}
fn published(to: &str, name: &str) -> Result<(PathBuf, BTreeMap<String, Release>), String> {
    if to.contains("://") {
        return Err(format!("{to}: a package is published in a folder, and who owns the address sends it there"));
    }
    let path = Path::new(to).join(index_of(name));
    let all = there(&path)?.map_or_else(|| Ok(BTreeMap::new()), |t| pack::versions(name, &t))?;
    Ok((path, all))
}
/// `psefo publish FILE --to DIR`: a version that stays. One that takes away what the version before it has is refused, when its
/// first number says that nothing was broken.
pub fn publish(file: &str, to: &str, from: Option<&str>) -> Result<String, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let name =
        pack::named(&text).filter(|n| pack::is_name(n)).ok_or_else(|| format!("{file} E003: it does not say package NAME"))?;
    let from = from.unwrap_or(to);
    let new = whole(name, &text, from)?;
    let (index, mut all) = published(to, name)?;
    let version = new.version.clone();
    if let Some(r) = all.get(&version) {
        return match r.sha256 == new.sha256 {
            true => Ok(format!("{name} {version} is published already, with this text\n")),
            false => {
                Err(format!("{name} {version} is published with another text, and does not change: give this one a new version"))
            }
        };
    }
    let before = all.keys().filter(|v| pack::serves(&version, v)).max_by_key(|v| pack::version(v));
    if let Some(before) = before {
        let old = resolve::bring(
            &Places,
            name,
            &Locked { version: before.clone(), sha256: all[before].sha256.clone(), from: to.to_owned(), needed: false },
        )?;
        let broken = resolve::breaks(&*whole(name, &old, from)?, &new);
        if !broken.is_empty() {
            let next = pack::version(&version).map_or(1, |v| v[0] + 1);
            return Err(format!(
                "{name} {version} does not serve who has {before}, so it is {next}.0.0:\n  {}",
                broken.join("\n  ")
            ));
        }
    }
    let path = index.with_file_name(format!("{version}.psefo"));
    write(&path, &text)?;
    all.insert(version.clone(), Release { sha256: new.sha256.clone(), withdrawn: None });
    write(&index, &pack::index(name, &all))?;
    Ok(format!("{name} {version}  {}\n", path.display()))
}
/// `psefo withdraw NAME VERSION --to DIR --because WHY`: nobody takes it any more. Its text stays, for who has it.
pub fn withdraw(name: &str, version: &str, to: &str, because: &str) -> Result<String, String> {
    if !pack::is_name(name) {
        return Err(format!("\"{name}\" is not the name of a package"));
    }
    if because.trim().is_empty() || because.contains('\n') {
        return Err("--because says in one line why nobody is to take it".into());
    }
    let (index, mut all) = published(to, name)?;
    let r = all.get_mut(version).ok_or_else(|| format!("{to} has no {name} {version}"))?;
    r.withdrawn = Some(because.to_owned());
    write(&index, &pack::index(name, &all))?;
    Ok(format!("{name} {version} is withdrawn: {because}\n"))
}

fn words(names: &Value) -> String {
    let all = names.as_object().into_iter().flatten().filter_map(|(l, t)| Some(format!("{l} \"{}\"", t.as_str()?)));
    all.collect::<Vec<_>>().join(" ")
}
/// `psefo packages …`, as a person reads it or as JSON. `None`: it is none of these, and the words are of what is here.
pub fn packages(here: &Path, asked: &[String], from: Option<&str>, json: bool) -> Option<Result<String, String>> {
    let (what, rest) = asked.split_first()?;
    let said = |v: Value, show: &dyn Fn(&Value) -> String| match json {
        true => format!("{v:#}\n"),
        false => show(&v),
    };
    let none = |r: String| if rest.is_empty() { Ok(r) } else { Err(format!("psefo packages {what} takes nothing more")) };
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    Some(match (what.as_str(), rest) {
        ("find", []) => Err("find needs words: psefo packages find federal laws".into()),
        ("find", rest) => find(&rest.join(" "), from).map(|v| {
            said(v, &|v| {
                let all = v.as_array().into_iter().flatten();
                let all: String = all.map(|p| format!("psefo add {}  # {}\n", s(p, "name"), words(&p["about"]))).collect();
                if all.is_empty() { format!("no package has \"{}\"\n", rest.join(" ")) } else { all }
            })
        }),
        ("info", [name]) => info(name, from).map(|v| {
            said(v, &|v| {
                let mut out = format!("{} {}\n", s(v, "name"), s(v, "version"));
                if v["about"].as_object().is_some_and(|a| !a.is_empty()) {
                    out += &format!("  about {}\n", words(&v["about"]))
                }
                out += &format!("  {} kinds, {} relations, {} things\n", v["kinds"], v["relations"], v["things"]);
                for (n, least) in v["needs"].as_object().into_iter().flatten() {
                    out += &format!("  needs {n} {least}\n")
                }
                for r in v["versions"].as_array().into_iter().flatten() {
                    let why = r["withdrawn"].as_str().map(|w| format!("  withdrawn: {w}")).unwrap_or_default();
                    out += &format!("  version {}  sha256 {}{why}\n", s(r, "version"), s(r, "sha256"))
                }
                out
            })
        }),
        ("info", _) => Err("info needs one package: psefo packages info library.acts".into()),
        ("outdated", _) => outdated(here).and_then(|v| {
            none(said(v, &|v| {
                let mut out = String::new();
                for p in v.as_array().into_iter().flatten() {
                    let n = s(p, "name");
                    out += &format!("{n} {}", s(p, "version"));
                    if let Some(v) = p["new"].as_str() {
                        out += &format!("  {v}: psefo update {n}")
                    }
                    if let Some(v) = p["newest"].as_str() {
                        out += &format!("  {v} may change what a text says: psefo add {n} {v}")
                    }
                    if let Some(why) = p["withdrawn"].as_str() {
                        out += &format!("  withdrawn: {why}")
                    }
                    out.push('\n')
                }
                if out.is_empty() { "every package is the newest\n".into() } else { out }
            }))
        }),
        ("tree", _) => tree(here).and_then(none),
        ("check", _) => check(here).and_then(none),
        _ => return None,
    })
}
