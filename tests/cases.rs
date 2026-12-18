//! The conformance cases of the language (conformance/cases.json), from the text to the answer. They belong to the
//! language: every engine runs the same file.
use psefo::{Evaluator, MemoryRows, Row, Verdict, Vocabulary, format, parse};
use serde::Deserialize;
use std::collections::HashMap;

/// Every conformance case runs: zero waiting.
const WAITING: [&str; 0] = [];

#[derive(Deserialize)]
struct Case {
    id: String,
    kind: String,
    claim: String,
    verdict: Option<String>,
    canonical: Option<String>,
    error: Option<String>,
    at: Option<String>,
    #[serde(default)]
    says: Vec<String>,
    by: Option<String>,
}
#[derive(Deserialize)]
struct Cases {
    vocabulary: String,
    data: HashMap<String, Vec<Row>>,
    cases: Vec<Case>,
}

fn run(c: &Case, v: &Vocabulary, rows: &MemoryRows) -> Result<(), String> {
    let same = |what: &str, got: &str, want: &str| {
        if got == want { Ok(()) } else { Err(format!("{what}\n    got  {got:?}\n    want {want:?}")) }
    };
    let read = parse(&c.claim, v, Some(rows));
    if c.kind == "refused" && c.by.as_deref() != Some("rules") {
        let p = read.problems.first().ok_or("no problem found")?;
        same("code", p.code, c.error.as_deref().unwrap_or_default())?;
        if let Some(at) = c.at.as_deref() {
            same("place", &format!("{}:{}", p.line, p.column), at)?;
        }
        return match c.says.iter().find(|s| !p.message.contains(*s)) {
            Some(s) => Err(format!("{:?} does not say {s:?}", p.message)),
            None => Ok(()),
        };
    }
    if !read.problems.is_empty() {
        return Err(format!("{:?}", read.problems));
    }
    if c.kind == "format" {
        let text = format(&read.document, v, Some(rows));
        same("text", &text, c.canonical.as_deref().unwrap_or_default())?;
        let back = parse(&text, v, Some(rows));
        return if back.problems.is_empty()
            && back.document.entries() == read.document.entries()
            && back.document.datasets() == read.document.datasets()
            && back.document.databases() == read.document.databases()
            && back.document.records() == read.document.records()
            && format(&back.document, v, Some(rows)) == text
        {
            Ok(())
        } else {
            Err("the canonical text reads as another tree".into())
        };
    }
    let entries = read.document.entries();
    // the JSON of a tree reads back as the same tree
    let back: indexmap::IndexMap<String, psefo::Entry> =
        serde_json::from_value(serde_json::to_value(&entries).unwrap()).map_err(|e| e.to_string())?;
    if back != entries {
        return Err("the JSON reads as another tree".into());
    }
    let evaluator = Evaluator::new(v, &entries, rows);
    let answers: Vec<_> = entries.values().map(|e| evaluator.evaluate(e)).collect();
    if c.kind == "refused" {
        let diags: Vec<_> = entries.values().flat_map(|e| psefo::rules::diagnose(v, &entries, e)).collect();
        let d = diags.first().ok_or_else(|| format!("not refused by rules: {answers:?}"))?;
        if let Some(want_code) = c.error.as_deref() {
            same("code", d.code, want_code)?;
        }
        if let Some(s) = c.says.iter().find(|s| !d.message.contains(*s)) {
            return Err(format!("{:?} does not say {s:?}", d.message));
        }
        return if answers.iter().any(|a| a.result == "refused") { Ok(()) } else { Err(format!("not refused: {answers:?}")) };
    }
    let want = match c.verdict.as_deref() {
        Some("true") => Verdict::True,
        Some("false") => Verdict::False,
        _ => Verdict::Unproven,
    };
    if answers.len() == 1 && answers[0].verdict == want { Ok(()) } else { Err(format!("want {want:?}, got {answers:?}")) }
}

#[test]
fn conformance() {
    let all: Cases = serde_json::from_str(include_str!("../conformance/cases.json")).unwrap();
    let rows = MemoryRows(all.data);
    let dictionary = parse(&all.vocabulary, &Vocabulary::default(), Some(&rows));
    assert_eq!(dictionary.problems, []);
    assert_eq!(format(&dictionary.document, &Vocabulary::default(), Some(&rows)), all.vocabulary);
    let v = dictionary.document.vocabulary();
    let (mut passed, mut waiting, mut failed) = (0, vec![], vec![]);
    for c in &all.cases {
        if WAITING.contains(&c.id.as_str()) {
            waiting.push(c.id.as_str());
            continue;
        }
        match run(c, &v, &rows) {
            Ok(()) => passed += 1,
            Err(why) => failed.push(format!("{}: {why}", c.id)),
        }
    }
    println!("{passed} passed, {} failed, {} waiting: {}", failed.len(), waiting.len(), waiting.join(", "));
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}
