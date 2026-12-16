//! A book: many texts read together, checked, recorded and shown as one tree. No file and no network here either.
use crate::{
    Evaluation, Evaluator, Parsed, Problem, Rows, Verdict, Vocabulary,
    model::{Block, Body, Document, Filter, Names, Record},
    parse, parse_without_rows, prints,
};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::HashMap;

const ENGINE: &str = concat!("psefo ", env!("CARGO_PKG_VERSION"));

/// Rows that know their own sha256: an answer says which rows it read.
pub trait Frozen: Rows {
    fn sha(&self, data: &str) -> Option<String>;
}

/// The texts of a book, read together.
pub struct Book {
    pub files: Vec<(String, String)>,
    pub read: Vec<Parsed>,
    pub all: Document,
    pub vocabulary: Vocabulary,
}
/// The files of a book: the definitions of every file, then each file with the definitions of the others.
pub fn book(files: Vec<(String, String)>, rows: Option<&dyn Rows>, unread: bool) -> Result<Book, String> {
    let one = |t: &str, outer: &Vocabulary| if unread { parse_without_rows(t, outer) } else { parse(t, outer, rows) };
    let mut read: Vec<Parsed> = files.iter().map(|(_, t)| one(t, &Vocabulary::default())).collect();
    for _ in 0..if files.len() > 1 { 2 } else { 0 } {
        let own: Vec<Vocabulary> = read.iter().map(|p| p.document.vocabulary()).collect();
        read = files
            .iter()
            .enumerate()
            .map(|(i, (_, t))| {
                let mut outer = Vocabulary::default();
                for (k, v) in own.iter().enumerate() {
                    if k != i {
                        outer.extend(v)
                    }
                }
                one(t, &outer)
            })
            .collect();
    }
    let problems: Vec<(&String, &Problem)> =
        files.iter().zip(&read).flat_map(|((f, _), p)| p.problems.iter().map(move |x| (f, x))).collect();
    if !problems.is_empty() {
        return Err(problems
            .iter()
            .map(|(f, p)| format!("{f}:{}:{} {}: {}\n", p.line, p.column, p.code, p.message))
            .collect::<String>()
            + &format!("{} problem(s) in the text", problems.len()));
    }
    let all = Document { blocks: read.iter().flat_map(|p| p.document.blocks.clone()).collect(), trailing: vec![] };
    let mut seen = HashMap::new();
    for ((f, _), p) in files.iter().zip(&read) {
        for b in &p.document.blocks {
            let kind = match b.body {
                Body::Entry(_) => "claim",
                Body::Record(_) => "record",
                Body::Dataset(_) => "dataset",
                Body::Database(_) => "database",
                _ => continue,
            };
            if let Some(other) = seen.insert((kind, b.id.clone()), f) {
                return Err(format!("{f}:{}: {kind} {} is already in {other}", b.line, b.id));
            }
        }
    }
    let vocabulary = all.vocabulary();
    Ok(Book { files, read, all, vocabulary })
}

/// Puts the keys the engine recorded where the text has names.
fn resolve(v: &mut Value, entities: &IndexMap<String, Filter>) {
    if let (Some(Value::String(name)), Some(Value::String(universe))) = (v.get("name"), v.get("in")) {
        if let Some(key) = entities.get(universe).and_then(|names| names.get(name)) {
            *v = key.clone()
        }
        return;
    }
    match v {
        Value::Object(o) => o.values_mut().for_each(|x| resolve(x, entities)),
        Value::Array(a) => a.iter_mut().for_each(|x| resolve(x, entities)),
        _ => {}
    }
}

/// The tree a reader gets: every entry with its recorded answer. A claim changed after its record is stale and has none.
pub fn tree(b: &Book) -> Result<Value, String> {
    let records = b.all.records();
    let original = b.all.original();
    if original.is_none() && records.values().any(|r| !r.signatures.is_empty()) {
        return Err("there are signatures and no language they answer for: write book NAME written_in pt".into());
    }
    let entries = b.all.entries();
    let written: HashMap<&str, &String> =
        b.all.blocks.iter().filter_map(|x| Some((x.id.as_str(), x.written.as_ref()?))).collect();
    let datasets = b.all.datasets();
    let sha = |t: &str| datasets.get(t).map(|d| d.sha256.clone());
    // rows frozen again since the answer: it was about other data
    let other_data = |r: &Record, tables: &[String]| matches!((r.prints.get("data"), prints::data(tables, sha)), (Some(was), Some(is)) if *was != is);
    let mut numbers = serde_json::to_value(b.all.entries()).unwrap_or_default();
    for (id, e) in numbers.as_object_mut().into_iter().flatten() {
        if let (Some(r), Some(query)) = (records.get(id.as_str()), &entries[id].query) {
            let stale = r.prints.get("written") != Some(&prints::queried(&entries[id]))
                || other_data(r, &prints::tables_of_query(query, datasets.keys().copied()));
            e["record"] = if stale { "stale" } else { "recorded" }.into();
            if !stale {
                e["check"] = json!({ "by": r.engine, "at": r.at, "value": r.result.as_ref().map_or(e["value"].clone(), |x| serde_json::from_str(x).unwrap_or_else(|_| x.as_str().into())), "ok": r.verdict == Verdict::True });
                if let Some(n) = &r.note {
                    e["check"]["note"] = n.as_str().into()
                }
            }
            continue;
        }
        let Some(claim) = &entries[id].claim else { continue };
        let now = |k: &str| match k {
            "written" => written.get(id.as_str()).map(|w| w.to_string()),
            "measures" => Some(prints::measures(&b.vocabulary, claim)),
            _ => None,
        };
        let state = match records.get(id.as_str()) {
            None => "new",
            Some(r)
                if ["written", "measures"].iter().any(|k| r.prints.get(*k) != now(k).as_ref())
                    || other_data(r, &prints::tables(&b.vocabulary, claim)) =>
            {
                "stale"
            }
            Some(_) => "recorded",
        };
        e["record"] = state.into();
        if let (Some(r), "recorded") = (records.get(id.as_str()), state) {
            resolve(&mut e["claim"], &r.entities);
            e["evaluation"] = json!({ "verdict": r.verdict, "result": r.result });
            e["signatures"] = json!(r.signatures);
            if let Some(s) = original.and_then(|l| r.signatures.get(l)) {
                e["check"] = json!({ "by": s.by, "at": s.at, "value": e.get("value"), "ok": r.verdict == Verdict::True })
            }
        }
    }
    let v = &b.vocabulary;
    Ok(
        json!({ "version": "psefo/1", "original": original, "databases": b.all.databases(), "datasets": b.all.datasets(), "periods": v.periods, "universes": v.universes, "measures": v.measures, "terms": v.terms, "numbers": numbers }),
    )
}

/// Who wrote a claim and who checked it are for the people who make the book, not for its readers.
pub fn published(mut tree: Value) -> Value {
    for e in tree["numbers"].as_object_mut().into_iter().flat_map(|n| n.values_mut()).filter_map(Value::as_object_mut) {
        e.shift_remove("by");
        e.shift_remove("issue");
        if let Some(Value::Object(c)) = e.get_mut("check") {
            c.shift_remove("by");
            c.shift_remove("note");
        }
        for s in e
            .get_mut("signatures")
            .and_then(Value::as_object_mut)
            .into_iter()
            .flat_map(|s| s.values_mut())
            .filter_map(Value::as_object_mut)
        {
            s.shift_remove("by");
        }
    }
    tree
}

/// What was rounded before it was frozen and is not declared: refused where a claim compares it, else only said.
pub fn rounding(b: &Book, folder: &dyn Frozen) -> Result<Vec<String>, String> {
    let (refused, said): (Vec<_>, Vec<_>) =
        crate::rounding::undeclared(&b.vocabulary, &b.all.entries(), &b.all.datasets(), folder)
            .into_iter()
            .partition(|u| u.refused());
    if refused.is_empty() {
        Ok(said.iter().map(ToString::to_string).collect())
    } else {
        Err(refused.iter().map(|u| format!("E213 {u}")).collect::<Vec<_>>().join("\n"))
    }
}

/// The verdict of every claim, in the order of the files.
pub fn check(b: &Book, rows: &dyn Frozen) -> Result<(IndexMap<String, Evaluation>, Vec<String>), String> {
    let warnings = rounding(b, rows)?;
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    Ok((entries.iter().filter(|(_, e)| e.claim.is_some()).map(|(id, e)| (id.clone(), evaluator.evaluate(e))).collect(), warnings))
}

/// The files to write again, what to say, and what looks rounded.
pub struct Recorded {
    pub changed: Vec<(String, String)>,
    pub summary: String,
    pub warnings: Vec<String>,
}
/// Writes what the engine answers at the end of each file, in the order of its claims. An answer that did not change keeps
/// its moment, so recording twice changes nothing. A signature stands while the claim is true and neither it nor what it
/// measures changed.
pub fn record(b: &Book, folder: &dyn Frozen, at: &str) -> Result<Recorded, String> {
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, folder);
    for (id, d) in b.all.datasets() {
        if folder.sha(id).is_some_and(|s| s != d.sha256) {
            return Err(format!("the rows of \"{id}\" are not the frozen ones: their sha256 is not the one of its dataset"));
        }
    }
    let warnings = rounding(b, folder)?;
    let old = b.all.records();
    let (mut fallen, mut counts) = (vec![], [0; 3]);
    let mut out = vec![];
    for ((f, text), p) in b.files.iter().zip(&b.read) {
        // the answer to a query is not of this engine: its record stays
        let mut doc = Document {
            blocks: p
                .document
                .blocks
                .iter()
                .filter(|x| !matches!(x.body, Body::Record(_)) || entries.get(&x.id).is_some_and(|e| e.query.is_some()))
                .cloned()
                .collect(),
            trailing: p.document.trailing.clone(),
        };
        let mut records = vec![];
        for x in &doc.blocks {
            let (Body::Entry(_), Some(written)) = (&x.body, &x.written) else { continue };
            let e = &entries[&x.id];
            let Some(claim) = &e.claim else { continue };
            let a = evaluator.evaluate(e);
            counts[a.verdict as usize] += 1;
            let prints: Names = [
                ("written", Some(written.clone())),
                ("claim", Some(prints::claim(e))),
                ("measures", Some(prints::measures(&b.vocabulary, claim))),
                ("data", prints::data(&prints::tables(&b.vocabulary, claim), |t| folder.sha(t))),
            ]
            .into_iter()
            .filter_map(|(k, p)| Some((k, p?)))
            .map(|(k, p)| (k.to_owned(), p))
            .collect();
            let mut r = Record {
                verdict: a.verdict,
                at: at.into(),
                engine: ENGINE.into(),
                result: Some(a.result),
                note: None,
                prints,
                entities: x.entities.clone(),
                signatures: Default::default(),
            };
            if let Some(o) = old.get(x.id.as_str()) {
                let stands = r.verdict == Verdict::True
                    && o.verdict == Verdict::True
                    && ["claim", "measures"].iter().all(|k| o.prints.get(*k) == r.prints.get(*k));
                if stands {
                    r.signatures = o.signatures.clone()
                } else if !o.signatures.is_empty() {
                    fallen.push(x.id.clone())
                }
                if (&o.verdict, &o.engine, &o.result, &o.prints, &o.entities)
                    == (&r.verdict, &r.engine, &r.result, &r.prints, &r.entities)
                {
                    r.at = o.at.clone()
                }
            }
            records.push(Block {
                id: x.id.clone(),
                body: Body::Record(r),
                comments: vec![],
                line: 0,
                written: None,
                entities: Default::default(),
            });
        }
        doc.blocks.extend(records);
        out.push((f, text, crate::format(&doc, &b.vocabulary, Some(folder))));
    }
    let changed = out.into_iter().filter(|(_, text, new)| new != *text).map(|(f, _, new)| (f.clone(), new)).collect();
    Ok(Recorded {
        changed,
        warnings,
        summary: format!(
            "{} true, {} false, {} unproven{}",
            counts[0],
            counts[1],
            counts[2],
            if fallen.is_empty() {
                String::new()
            } else {
                format!("\n{} lost their signatures: {}", fallen.len(), fallen.join(", "))
            }
        ),
    })
}

/// A query with its parameters filled. The first line says where it is written, so an error of the database has an address.
pub fn sql(b: &Book, name: &str, setup: bool, set: &[(String, String)]) -> Result<String, String> {
    let datasets = b.all.datasets();
    let d = datasets
        .get(name)
        .ok_or_else(|| format!("no dataset \"{name}\"; there are {}", datasets.keys().copied().collect::<Vec<_>>().join(", ")))?;
    let (kind, id, query) = if setup {
        let id = d.database.as_deref().unwrap_or_default();
        ("database", id, b.all.databases().get(id).and_then(|l| l.sql.clone()))
    } else {
        ("dataset", name, d.sql.clone())
    };
    let mut query = query.ok_or_else(|| format!("{kind} \"{id}\" has no query"))?;
    let (file, start) = b
        .files
        .iter()
        .zip(&b.read)
        .find_map(|((f, t), p)| {
            let x = p.document.blocks.iter().find(|x| {
                x.id == id && matches!((&x.body, kind), (Body::Database(_), "database") | (Body::Dataset(_), "dataset"))
            })?;
            Some((f, x.line + t.lines().skip(x.line - 1).position(|l| l.trim_end() == "  sql")? + 1))
        })
        .ok_or("the query is not in these files")?;
    for (k, v) in set {
        query = query.replace(&format!("{{{{{k}}}}}"), v)
    }
    for (i, l) in query.lines().enumerate() {
        if let Some(rest) = l.split_once("{{").map(|x| x.1) {
            let name = rest.split("}}").next().unwrap_or_default();
            return Err(format!("{file}:{}: {{{{{name}}}}} has no value: --set {name}=…", start + i));
        }
    }
    Ok(format!("-- {file}:{start}: line n of this query is line {start} + n - 2 of the file\n{query}"))
}
