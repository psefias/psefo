//! Prototype, to be thrown away: a published edition of a book as one print, and the contract that keeps it.
use psefo::book::{self, Frozen};
use psefo::ledger::merkle::{Hash32, hash_leaf, inclusion_proof, merkle_root};
use psefo::{Row, Rows, prints};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::Path};

pub mod chain;
pub type R<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Data {
    rows: HashMap<String, Vec<Row>>,
    sha: HashMap<String, String>,
}
impl Rows for Data {
    fn rows(&self, table: &str) -> &[Row] {
        self.rows.get(table).map_or(&[], Vec::as_slice)
    }
}
impl Frozen for Data {
    fn sha(&self, table: &str) -> Option<String> {
        self.sha.get(table).cloned()
    }
}

/// Every part of an edition, in order. The first one says which edition it is, and that it is published.
#[derive(Clone)]
pub struct Edition {
    pub book: String,
    pub number: u32,
    pub revision: u32,
    pub parts: Vec<Vec<u8>>,
}
impl Edition {
    fn leaves(&self) -> Vec<Hash32> {
        self.parts.iter().map(|p| hash_leaf(p)).collect()
    }
    pub fn root(&self) -> Hash32 {
        merkle_root(&self.leaves())
    }
    pub fn proof(&self, index: usize) -> R<Vec<Hash32>> {
        Ok(inclusion_proof(&self.leaves(), index)?)
    }
    /// Where a claim or a file is.
    pub fn find(&self, kind: &str, name: &str) -> Option<usize> {
        self.parts
            .iter()
            .skip(1)
            .position(|p| {
                let v: Value = serde_json::from_slice(p).unwrap_or_default();
                v["kind"] == kind && v["name"] == name
            })
            .map(|i| i + 1)
    }
}
pub fn says(stage: &str, book: &str, number: u32, revision: u32) -> Vec<u8> {
    [b"psefo-edition/1\0", stage.as_bytes(), b"\0", &number.to_be_bytes(), &revision.to_be_bytes(), book.as_bytes()].concat()
}

/// The parts of the book in a directory, whatever its stage.
pub fn read(dir: &Path) -> R<Edition> {
    let meta: Value = serde_json::from_slice(&fs::read(dir.join("metadata.json"))?)?;
    let text = |k: &str| meta[k].as_str().map(str::to_owned).ok_or(format!("metadata.json has no {k}"));
    let count = |k: &str| {
        meta["edition"][k].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or(format!("metadata.json has no edition.{k}"))
    };
    let (book, number, revision) = (text("id")?, count("number")?, count("revision")?);
    let mut parts = vec![says(&text("stage")?, &book, number, revision)];
    let mut files = vec![];
    walk(dir, "", &mut files)?;
    files.sort();
    for f in &files {
        let part = json!({"kind": "file", "name": f, "sha256": prints::sha256(&fs::read(dir.join(f))?)});
        parts.push(prints::canonical_json(&part).into_bytes());
    }
    parts.extend(claims(dir)?);
    Ok(Edition { book, number, revision, parts })
}
/// Only a published edition goes in: its stage says so, every format has its ISBN, and every claim is true.
pub fn published(dir: &Path) -> R<Edition> {
    let meta: Value = serde_json::from_slice(&fs::read(dir.join("metadata.json"))?)?;
    let mut why = vec![];
    if meta["stage"] != "published" {
        why.push(format!("its stage is {}, not \"published\"", meta["stage"]));
    }
    let formats = meta["formats"].as_array().cloned().unwrap_or_default();
    let isbn = |f: &Value| f["isbn"].as_str().is_some_and(|s| s.chars().filter(char::is_ascii_digit).count() == 13);
    if formats.is_empty() || !formats.iter().all(isbn) {
        why.push("a format has no ISBN".into());
    }
    let e = read(dir)?;
    let claims: Vec<Value> =
        e.parts[1..].iter().filter_map(|p| serde_json::from_slice(p).ok()).filter(|v: &Value| v["kind"] == "claim").collect();
    let not = claims.iter().filter(|c| c["verdict"] != "true").count();
    if claims.is_empty() || not > 0 {
        why.push(format!("{not} of its {} claims are not true", claims.len()));
    }
    if why.is_empty() { Ok(e) } else { Err(format!("{} is not a published edition: {}", e.book, why.join("; ")).into()) }
}
/// The files of the edition; the plan and the reports of the work are not part of it.
fn walk(dir: &Path, at: &str, out: &mut Vec<String>) -> R<()> {
    for e in fs::read_dir(dir.join(at))? {
        let e = e?;
        let name = e.file_name().into_string().map_err(|_| "a file name is not UTF-8")?;
        let path = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
        if name.starts_with('.') || path == "PLANO.md" || path == "relatorios" {
            continue;
        }
        if e.file_type()?.is_dir() { walk(dir, &path, out)? } else { out.push(path) }
    }
    Ok(())
}
fn claims(dir: &Path) -> R<Vec<Vec<u8>>> {
    let mut data = Data::default();
    for e in fs::read_dir(dir.join("data"))? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "jsonl") {
            let bytes = fs::read(&p)?;
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            data.sha.insert(name.clone(), prints::sha256(&bytes));
            let rows = String::from_utf8(bytes)?
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(serde_json::from_str)
                .collect::<Result<_, _>>()?;
            data.rows.insert(name, rows);
        }
    }
    let mut files: Vec<_> = fs::read_dir(dir.join("psefo"))?.map(|e| Ok(e?.path())).collect::<R<_>>()?;
    files.sort();
    let texts = files.iter().map(|f| Ok((f.display().to_string(), fs::read_to_string(f)?))).collect::<R<Vec<_>>>()?;
    let b = book::book(texts, Some(&data), false)?;
    let (answers, _) = book::check(&b, &data)?;
    let entries = b.all.entries();
    let mut out = vec![];
    for (id, a) in &answers {
        let Some((e, claim)) = entries.get(id).and_then(|e| Some((e, e.claim.as_ref()?))) else { continue };
        let tables = prints::tables(&b.vocabulary, claim);
        out.push(
            prints::canonical_json(&json!({
                "kind": "claim",
                "name": id,
                "verdict": a.verdict,
                "result": a.result,
                "claim": prints::claim(e),
                "measures": prints::measures(&b.vocabulary, claim),
                "data": prints::data(&tables, |t| book::table_sha(&b, &data, t)),
            }))
            .into_bytes(),
        );
    }
    Ok(out)
}
