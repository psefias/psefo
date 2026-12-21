//! Integration tests for Belnap FOUR multi-source conflict adjudication and deterministic joins.
use psefo::{
    MemoryRows, Row, Verdict,
    book::{Book, Frozen, book},
    multi::{JoinSpec, Verdict4, evaluate_multi_source, join_tables},
};
use serde_json::json;
use std::collections::HashMap;

struct SimpleFrozen {
    rows: MemoryRows,
    shas: HashMap<String, String>,
}
impl psefo::Rows for SimpleFrozen {
    fn rows(&self, data: &str) -> &[Row] {
        self.rows.rows(data)
    }
}
impl Frozen for SimpleFrozen {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

fn make_frozen(table: &str, list: Vec<Row>) -> SimpleFrozen {
    let mut map = HashMap::new();
    let mut shas = HashMap::new();
    let mut buf = String::new();
    for r in &list {
        buf.push_str(&serde_json::to_string(r).unwrap());
        buf.push('\n');
    }
    shas.insert(table.to_owned(), psefo::prints::sha256(buf.as_bytes()));
    map.insert(table.to_owned(), list);
    SimpleFrozen { rows: MemoryRows(map), shas }
}

fn build_book(vocab: &str, claims: &str, rows: &SimpleFrozen) -> Book {
    book(vec![("vocab.psefo".into(), vocab.into()), ("claims.psefo".into(), claims.into())], Some(rows), false).unwrap()
}

#[test]
fn belnap_four_lattice_and_multi_source_conflict_adjudication() {
    assert_eq!(Verdict4::from_sources([Verdict::True, Verdict::True]), Verdict4::True);
    assert_eq!(Verdict4::from_sources([Verdict::False, Verdict::False]), Verdict4::False);
    assert_eq!(Verdict4::from_sources([Verdict::True, Verdict::Unproven]), Verdict4::True);
    assert_eq!(Verdict4::from_sources([Verdict::True, Verdict::False]), Verdict4::Both);
    assert_eq!(Verdict4::Both.negate(), Verdict4::Both);
    assert_eq!(Verdict4::Unproven.truth_and(Verdict4::Both), Verdict4::False);
    assert_eq!(Verdict4::Unproven.truth_or(Verdict4::Both), Verdict4::True);

    let vocab = r#"period p
  covers 2026
  name en "2026"

universe cities
  from "stats"
  key id
  label city
  size 2
  name en "cities"

measure turnout
  from "stats"
  value v
  unit "%"
  base "electors"
  during p
  name en "turnout"
"#;
    let claims = r#"claim a.above.b
  turnout of "Alfa" in cities
  is higher_than
  turnout of "Beta" in cities

claim b.positive
  turnout of "Beta" in cities
  is > 40%
"#;

    let ibge = make_frozen(
        "stats",
        vec![
            [("id".into(), json!(1)), ("city".into(), json!("Alfa")), ("v".into(), json!(60))].into_iter().collect(),
            [("id".into(), json!(2)), ("city".into(), json!("Beta")), ("v".into(), json!(50))].into_iter().collect(),
        ],
    );
    let tse = make_frozen(
        "stats",
        vec![
            [("id".into(), json!(1)), ("city".into(), json!("Alfa")), ("v".into(), json!(45))].into_iter().collect(),
            [("id".into(), json!(2)), ("city".into(), json!("Beta")), ("v".into(), json!(55))].into_iter().collect(),
        ],
    );

    let b = build_book(vocab, claims, &ibge);
    let res = evaluate_multi_source(&b, &[("ibge", &ibge), ("tse", &tse)]).unwrap();
    // Claim 1: IBGE says True (60 > 50), TSE says False (45 > 55) -> Contradictory (Both)!
    assert_eq!(res["a.above.b"].verdict4, Verdict4::Both, "got={:?}", res["a.above.b"]);
    assert!(res["a.above.b"].contradictory);
    assert_eq!(res["a.above.b"].by_source["ibge"], Verdict::True);
    assert_eq!(res["a.above.b"].by_source["tse"], Verdict::False);
    // Claim 2: both agree Beta turnout > 40% -> True!
    assert_eq!(res["b.positive"].verdict4, Verdict4::True);
    assert!(!res["b.positive"].contradictory);
}

#[test]
fn deterministic_restricted_join_prevents_cartesian_blowup() {
    let left: Vec<Row> = vec![
        [("id".into(), json!(1)), ("state_id".into(), json!("BA")), ("votes".into(), json!(1000))].into_iter().collect(),
        [("id".into(), json!(2)), ("state_id".into(), json!("SP")), ("votes".into(), json!(2000))].into_iter().collect(),
    ];
    let right_unique: Vec<Row> = vec![
        [("code".into(), json!("BA")), ("pop".into(), json!(14_000_000))].into_iter().collect(),
        [("code".into(), json!("SP")), ("pop".into(), json!(44_000_000))].into_iter().collect(),
    ];
    let spec = JoinSpec { left_key: "state_id".into(), right_key: "code".into(), right_prefix: "st_".into() };
    let proj = join_tables(&left, &right_unique, &spec).unwrap();
    assert_eq!(proj.rows.len(), 2);
    assert_eq!(proj.rows[0]["st_pop"], json!(14_000_000));
    assert_eq!(proj.sha256.len(), 64);

    // Duplicate key in right lookup table MUST be rejected statically to forbid Cartesian blow-up
    let mut dup_right = right_unique.clone();
    dup_right.push([("code".into(), json!("BA")), ("pop".into(), json!(99))].into_iter().collect());
    assert!(join_tables(&left, &dup_right, &spec).is_err());
}
