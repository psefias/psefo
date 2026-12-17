//! Runs every case in `conformance/recheck.json`: recheck attribution, print invariance, and revision propagation.
use indexmap::IndexMap;
use psefo::{
    Evaluator, MemoryRows, Row, Verdict, Vocabulary,
    model::Names,
    parse, prints,
    recheck::{Cause, RecheckStatus, SignatureState, Snapshot, compare, revise},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Deserialize)]
struct BaseCases {
    vocabulary: String,
    data: HashMap<String, Vec<Row>>,
}

#[derive(Deserialize)]
struct RecheckSuite {
    recheck: Vec<RecheckCase>,
    prints: Vec<PrintCase>,
    revise: ReviseSection,
}

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Ok(Some(Value::deserialize(d)?))
}

#[derive(Deserialize)]
struct RecheckCase {
    id: String,
    claim: String,
    #[serde(default)]
    change: Option<Change>,
    status: RecheckStatus,
    causes: Vec<Cause>,
    signature: Option<SignatureState>,
    error: Option<String>,
    #[serde(default, deserialize_with = "present")]
    recorded: Option<Value>,
}

#[derive(Deserialize)]
struct Change {
    data: Option<HashMap<String, Vec<Row>>>,
    vocabulary: Option<[String; 2]>,
    #[serde(default, deserialize_with = "present")]
    claim: Option<Value>,
    engine: Option<String>,
}

#[derive(Deserialize)]
struct PrintCase {
    id: String,
    a: String,
    b: String,
    differ: Vec<String>,
    vocabulary: Option<[String; 2]>,
}

#[derive(Deserialize)]
struct ReviseBook {
    states: IndexMap<String, Vec<String>>,
    quotes: IndexMap<String, Vec<String>>,
    languages: IndexMap<String, Vec<String>>,
}
#[derive(Deserialize)]
struct ReviseCase {
    id: String,
    statuses: IndexMap<String, RecheckStatus>,
    revise: IndexMap<String, Vec<String>>,
}
#[derive(Deserialize)]
struct ReviseSection {
    book: ReviseBook,
    cases: Vec<ReviseCase>,
}

fn data_hash(rows: &MemoryRows, table: &str) -> Option<String> {
    rows.0.get(table).map(|r| prints::sha256(serde_json::to_string(r).unwrap().as_bytes()))
}

fn eval_snapshot(vocab_src: &str, claim_src: &str, rows: &MemoryRows, engine: &str) -> Result<Snapshot, String> {
    let vp = parse(vocab_src, &Vocabulary::default(), Some(rows));
    assert_eq!(vp.problems, [], "vocab parse failed");
    let v = vp.document.vocabulary();
    let cp = parse(claim_src, &v, Some(rows));
    if let Some(p) = cp.problems.first() {
        return Err(p.code.to_owned());
    }
    let entries = cp.document.entries();
    let (_, entry) = entries.iter().next().expect("entry");
    let claim = entry.claim.as_ref().expect("claim");
    let ev = Evaluator::new(&v, &entries, rows);
    let answer = ev.evaluate(entry);
    let exact = ev.exact_signature(entry, &answer);
    let mut pr = Names::new();
    pr.insert("claim".into(), prints::claim(entry));
    pr.insert("measures".into(), prints::measures(&v, claim));
    if let Some(d) = prints::data(&prints::tables(&v, claim), |t| data_hash(rows, t)) {
        pr.insert("data".into(), d);
    }
    Ok(Snapshot::from_eval(&answer, engine, exact, pr))
}

fn merge_rows(base: &HashMap<String, Vec<Row>>, patch: &HashMap<String, Vec<Row>>) -> HashMap<String, Vec<Row>> {
    let mut out = base.clone();
    for (table, updates) in patch {
        let list = out.entry(table.clone()).or_default();
        for upd in updates {
            if let Some(id) = upd.get("id")
                && let Some(existing) = list.iter_mut().find(|r| r.get("id") == Some(id))
            {
                for (k, v) in upd {
                    existing.insert(k.clone(), v.clone());
                }
                continue;
            }
            list.push(upd.clone());
        }
    }
    out
}

#[test]
fn conformance_recheck_suite() {
    let base: BaseCases = serde_json::from_str(include_str!("../conformance/cases.json")).unwrap();
    let suite: RecheckSuite = serde_json::from_str(include_str!("../conformance/recheck.json")).unwrap();

    // 1. All 24 recheck cases
    for c in &suite.recheck {
        let base_rows = MemoryRows(base.data.clone());
        let mut was = match &c.recorded {
            Some(Value::Null) => None,
            _ => Some(eval_snapshot(&base.vocabulary, &c.claim, &base_rows, "1").expect("initial snapshot")),
        };
        if let (Some(w), Some(Value::Object(ov))) = (&mut was, &c.recorded) {
            if let Some(v) = ov.get("verdict").and_then(Value::as_str) {
                w.verdict = match v {
                    "true" => Verdict::True,
                    "false" => Verdict::False,
                    _ => Verdict::Unproven,
                };
            }
            if ov.get("prints").is_some_and(Value::is_null) {
                w.prints = None;
            }
        }

        let mut next_vocab = base.vocabulary.clone();
        let mut next_rows_map = base.data.clone();
        let mut next_claim = Some(c.claim.clone());
        let mut next_engine = "1".to_owned();

        if let Some(ch) = &c.change {
            if let Some([old, new]) = &ch.vocabulary {
                next_vocab = next_vocab.replacen(old, new, 1);
            }
            if let Some(patch) = &ch.data {
                next_rows_map = merge_rows(&next_rows_map, patch);
            }
            if let Some(cl) = &ch.claim {
                next_claim = cl.as_str().map(str::to_owned);
            }
            if let Some(eng) = &ch.engine {
                next_engine = eng.clone();
            }
        }

        let next_rows = MemoryRows(next_rows_map);
        let (now, refused) = match &next_claim {
            None => (None, None),
            Some(src) => match eval_snapshot(&next_vocab, src, &next_rows, &next_engine) {
                Ok(snap) => (Some(snap), None),
                Err(code) => (None, Some(code)),
            },
        };

        let got = compare(was.as_ref(), now.as_ref(), refused.as_deref());
        assert_eq!(got.status, c.status, "case {}: status", c.id);
        assert_eq!(got.causes, c.causes, "case {}: causes", c.id);
        assert_eq!(got.signature, c.signature, "case {}: signature", c.id);
        assert_eq!(got.error, c.error, "case {}: error", c.id);
    }

    // 2. All 12 print cases
    let rows = MemoryRows(base.data.clone());
    for p in &suite.prints {
        let snap_a = eval_snapshot(&base.vocabulary, &p.a, &rows, "1").expect("snap a");
        let vocab_b = match &p.vocabulary {
            Some([old, new]) => base.vocabulary.replacen(old, new, 1),
            None => base.vocabulary.clone(),
        };
        let snap_b = eval_snapshot(&vocab_b, &p.b, &rows, "1").expect("snap b");
        let pa = snap_a.prints.unwrap();
        let pb = snap_b.prints.unwrap();
        let mut differ = vec![];
        for key in ["claim", "measures", "data"] {
            if pa.get(key) != pb.get(key) {
                differ.push(key.to_owned());
            }
        }
        assert_eq!(differ, p.differ, "print case {}", p.id);
    }

    // 3. All 6 revise propagation cases
    for r in &suite.revise.cases {
        let got = revise(&suite.revise.book.states, &suite.revise.book.quotes, &suite.revise.book.languages, &r.statuses);
        assert_eq!(got, r.revise, "revise case {}", r.id);
    }
}
