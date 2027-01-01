//! `psefo build DIR`: whether the folder of a book compiles, with every error at once. It writes nothing.
use crate::Folder;
use psefo::{Verdict, book, desk, prints, reason, translate, trust};
use std::{fs, path::Path};

/// What a build found.
#[derive(Default)]
pub struct Built {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub said: String,
    pub proved: usize,
}
impl Built {
    fn fail(&mut self, why: String) {
        for line in why.lines().filter(|l| !l.trim().is_empty() && !l.ends_with("problem(s) in the text")) {
            if !self.errors.iter().any(|e| e == line) {
                self.errors.push(line.to_owned())
            }
        }
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({ "ok": self.errors.is_empty(), "errors": self.errors, "warnings": self.warnings, "summary": self.said })
    }
}

/// The files of a folder that end like this, in order.
pub(crate) fn ending(dir: &Path, end: &str) -> Result<Vec<String>, String> {
    let all = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path());
    // what starts with a dot is of the system, not of the book
    let hidden = |p: &Path| p.file_name().and_then(|n| n.to_str()).is_none_or(|n| n.starts_with('.'));
    let mut out: Vec<String> =
        all.filter(|p| p.is_file() && !hidden(p)).map(|p| p.display().to_string()).filter(|p| p.ends_with(end)).collect();
    out.sort();
    Ok(out)
}

/// Reads the folder of a book: its texts in `psefo/` or beside each other, its rows in `data/`.
/// `shelf`: the folder with the other books, for what this one takes from them.
/// `strict`: a sentence that states something has to have something behind it.
/// The book comes too when its text could be read.
pub fn read(dir: &Path, shelf: Option<&Path>, strict: bool) -> Result<(Built, Option<book::Book>), String> {
    let (texts, data) = (dir.join("psefo"), dir.join("data"));
    let files = ending(if texts.is_dir() { &texts } else { dir }, ".psefo")?;
    if files.is_empty() {
        return Err(format!("{} has no .psefo: a book is a folder with psefo/ and data/", dir.display()));
    }
    let mut out = Built::default();
    let texts = match crate::with_imports(files, || Err("a build reads files".into())) {
        Ok(t) => t,
        Err(why) => {
            out.fail(why);
            return Ok((out, None));
        }
    };
    let mut folder =
        if data.is_dir() { Folder::open(&data).map_err(|e| format!("{}: {e}", data.display()))? } else { Folder::empty("data/") };
    let b = match book::book(texts, Some(&folder), false) {
        Ok(b) => b,
        Err(why) => {
            out.fail(why);
            out.fail(folder.whole().err().unwrap_or_default());
            return Ok((out, None));
        }
    };
    // a build proves the whole file of each dataset, not only the columns that the claims read
    let datasets = b.all.datasets();
    for (id, d) in &datasets {
        match psefo::book::Frozen::sha(&folder, id) {
            None => out.fail(format!("E402: dataset {id} has no file in {}", data.display())),
            Some(is) if d.sha256.as_ref().is_some_and(|was| *was != is) => {
                out.fail(format!("E402: the file of dataset {id} is not the frozen one: it is {is}"))
            }
            _ => {}
        }
    }
    let kept: Vec<String> =
        b.all.desk().iter().filter(|(_, d)| ["file", "asset"].contains(&d.kind)).map(|(p, _)| p.to_string()).collect();
    let quoted: Vec<String> = b.all.entries().values().filter_map(|e| reason::document(e).map(str::to_owned)).collect();
    let print = |path: &str| fs::read(dir.join(path)).map(|b| prints::sha256(&b)).map_err(|e| e.to_string());
    for why in desk::each_file(&b, print).into_iter().filter_map(Result::err) {
        out.fail(why)
    }
    if let Some(shelf) = shelf {
        crate::against_shelf(&b, shelf)?.1.into_iter().for_each(|why| out.fail(why))
    }
    if data.is_dir() {
        for path in ending(&data, "")? {
            let path = Path::new(&path);
            let named = path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| datasets.contains_key(s));
            let own = path.strip_prefix(dir).map(|p| p.display().to_string()).unwrap_or_default();
            let quoted =
                [path.file_name(), path.file_stem()].iter().flatten().any(|n| quoted.iter().any(|d| n.to_str() == Some(d)));
            if !named && !quoted && !kept.contains(&own) {
                out.warnings.push(format!("{own} is in the folder and no text of the book names it"))
            }
        }
    }
    if let Some(l) = b.all.original() {
        let spoken: indexmap::IndexSet<String> =
            b.all.psefos().values().flat_map(|p| p.texts.keys().cloned()).filter(|x| x != l).collect();
        let into: Vec<String> = spoken.into_iter().collect();
        let waits = if into.is_empty() { vec![] } else { translate::missing(&b, &into, &[])? };
        if !waits.is_empty() {
            out.warnings.push(format!("{} text(s) wait for a translation: psefo missing", waits.len()))
        }
    }
    if !out.errors.is_empty() {
        // an answer over missing or other rows is not an answer
        return Ok((out, Some(b)));
    }
    folder.prune_for(&b);
    match book::checked(&b, &folder) {
        Err(why) => out.fail(why),
        Ok((answers, warnings)) => {
            let told = trust::told_open(&b);
            for (id, a) in answers.iter().filter(|(id, a)| a.verdict != Verdict::True && !told.contains(*id)) {
                let why = a.reasons.iter().chain(&a.evidence).next().map(|w| format!(" ({w})")).unwrap_or_default();
                let verdict = if a.verdict == Verdict::False { "false" } else { "unproven" };
                out.fail(format!("claim {id} is {verdict}: {}{}", a.result, why.replace('\n', " ")))
            }
            out.proved = answers.values().filter(|a| a.verdict == Verdict::True).count();
            if strict {
                for s in trust::coverage(&b, &answers).sentences.iter().filter(|s| s.behind == trust::Behind::Bare) {
                    out.fail(format!("nothing is behind this sentence of psefo {}: {}", s.psefo, s.text.replace('\n', " ")))
                }
            }
            for w in warnings {
                // a book that loses a value between its rows and its page is not whole, nor one that concludes from what is false
                if ["lost", "premise"].contains(&w.kind) {
                    out.fail(w.text)
                } else {
                    out.warnings.push(w.text.replace('\n', " "))
                }
            }
        }
    }
    for read in [book::tables(&b, &folder).map(drop), book::figures(&b, &folder).map(drop), book::dossiers(&b, &folder).map(drop)]
    {
        if let Err(why) = read {
            out.fail(why)
        }
    }
    if let Err(why) = folder.whole() {
        out.fail(why)
    }
    out.said = format!("{} file(s), {} dataset(s), {} claim(s) proved", b.files.len(), datasets.len(), out.proved);
    Ok((out, Some(b)))
}
