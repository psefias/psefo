//! The print cases of the language (spec and conformance/recheck.json): which print changes when something changes.
use psefo::{MemoryRows, Row, Vocabulary, parse, prints};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Case {
    id: String,
    a: String,
    b: String,
    differ: Vec<String>,
    vocabulary: Option<(String, String)>,
}

#[test]
fn prints_change_with_what_they_cover() {
    let base: Value = serde_json::from_str(include_str!("../conformance/cases.json")).unwrap();
    let data: HashMap<String, Vec<Row>> = serde_json::from_value(base["data"].clone()).unwrap();
    let cases: Value = serde_json::from_str(include_str!("../conformance/recheck.json")).unwrap();
    let cases: Vec<Case> = serde_json::from_value(cases["prints"].clone()).unwrap();
    let rows = MemoryRows(data);
    let of = |text: &str, change: Option<(&str, &str)>| {
        let mut words = base["vocabulary"].as_str().unwrap().to_owned();
        if let Some((a, b)) = change {
            assert!(words.contains(a), "{a}");
            words = words.replacen(a, b, 1)
        }
        let v = parse(&words, &Vocabulary::default(), Some(&rows)).document.vocabulary();
        let read = parse(text, &v, Some(&rows));
        assert_eq!(read.problems, []);
        let entries = read.document.entries();
        let e = &entries[0];
        let claim = e.claim.as_ref().unwrap();
        [
            prints::claim(e),
            prints::measures(&v, claim),
            prints::data(&prints::tables(&v, claim), |t| Some(prints::sha256(t.as_bytes()))).unwrap(),
        ]
    };
    for c in &cases {
        // a size is checked against the rows only when the claim holds the universe
        let (a, b) = (of(&c.a, None), of(&c.b, c.vocabulary.as_ref().map(|(a, b)| (a.as_str(), b.as_str()))));
        let differ: Vec<&str> = ["claim", "measures", "data"]
            .into_iter()
            .zip(a.iter().zip(&b))
            .filter(|(_, (x, y))| x != y)
            .map(|(k, _)| k)
            .collect();
        assert_eq!(differ, c.differ, "{}", c.id);
    }
}
