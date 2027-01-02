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

#[test]
fn surface_psefo_join_grammar_roundtrips_and_evaluates() {
    use psefo::{Evaluator, format, parse, prints};

    let vocab = r#"period y2026
  covers 2026
  name en "2026"

universe cities
  from "cities"
  join "states" on state_id = code prefix "st_"
  key id
  label st_title
  size 2
  name en "cities"

measure votes
  from "cities"
  join "states" on state_id = code prefix "st_"
  only st_region "NE"
  value count
  unit "votes"
  during y2026
  name en "votes"
"#;
    let claims = "claim ba.votes\n  votes of \"Salvador-BA\" in cities\n  is 100\n";

    let mut tables = HashMap::new();
    tables.insert(
        "cities".into(),
        vec![
            [("id".into(), json!(1)), ("state_id".into(), json!("BA")), ("count".into(), json!(100))].into_iter().collect(),
            [("id".into(), json!(2)), ("state_id".into(), json!("SP")), ("count".into(), json!(200))].into_iter().collect(),
        ],
    );
    tables.insert(
        "states".into(),
        vec![
            [("code".into(), json!("BA")), ("title".into(), json!("Salvador-BA")), ("region".into(), json!("NE"))]
                .into_iter()
                .collect(),
            [("code".into(), json!("SP")), ("title".into(), json!("Campinas-SP")), ("region".into(), json!("SE"))]
                .into_iter()
                .collect(),
        ],
    );
    let rows = MemoryRows(tables);

    let pv = parse(vocab, &psefo::Vocabulary::default(), Some(&rows));
    assert_eq!(pv.problems, []);
    let formatted_v = format(&pv.document, &pv.document.vocabulary(), Some(&rows));
    assert!(formatted_v.contains("join \"states\" on state_id = code prefix \"st_\""), "{formatted_v}");
    let reparsed_v = parse(&formatted_v, &psefo::Vocabulary::default(), Some(&rows));
    assert_eq!(reparsed_v.problems, []);

    let v = reparsed_v.document.vocabulary();
    let pc = parse(claims, &v, Some(&rows));
    assert_eq!(pc.problems, []);
    let entries = pc.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);
    let c = &entries["ba.votes"];
    assert_eq!(ev.evaluate(c).verdict, Verdict::True);

    // `prints::tables` tracks BOTH the left table and the right joined table for provenance invalidation.
    let used_tables = prints::tables(&v, c.claim.as_ref().unwrap());
    assert!(used_tables.contains(&"cities".to_owned()) && used_tables.contains(&"states".to_owned()));

    // Non-unique right keys reject claim evaluation cleanly as Unproven with explicit collision reason.
    let mut bad_tables = rows.0.clone();
    bad_tables.get_mut("states").unwrap().push(
        [("code".into(), json!("BA")), ("title".into(), json!("Dup-BA")), ("region".into(), json!("NE"))].into_iter().collect(),
    );
    let bad_rows = MemoryRows(bad_tables);
    let bad_ev = Evaluator::new(&v, &entries, &bad_rows);
    let bad_eval = bad_ev.evaluate(c);
    assert_eq!(bad_eval.verdict, Verdict::Unproven);
}

#[test]
fn join_static_guards_chaining_and_row_consistency() {
    use psefo::{
        model::{Body, Join, Universe},
        parse, rules,
    };

    // Empty fields on Join are refused statically by rules::invalid
    let bad_u = Universe {
        data: "a".into(),
        joins: vec![Join { table: String::new(), on_left: "id".into(), on_right: "id".into(), prefix: String::new() }],
        only: None,
        key: "id".into(),
        kinds: vec![],
        label: None,
        size: 1,
        sizes: Default::default(),
        key_in: Default::default(),
        lacks: vec![],
        name: Default::default(),
    };
    assert!(rules::invalid(&Body::Universe(bad_u)).is_some());

    // `some row (...)` refuses mixing measures on the same left table with DIFFERENT join projections (E209)
    let src = r#"period p
  covers 2026
  name en "2026"

universe u
  from "left"
  key id
  size 1
  name en "u"

measure m1
  from "left"
  join "r1" on rid = id prefix "a_"
  value a_x
  unit "pts"
  during p
  name en "m1"

measure m2
  from "left"
  join "r2" on rid = id prefix "b_"
  value b_y
  unit "pts"
  during p
  name en "m2"

claim mixed_joins
  some u have some row (m1 > 0 and m2 > 0)
"#;
    let p = parse(src, &psefo::Vocabulary::default(), None);
    assert_eq!(p.problems, []);
    let diags = rules::check_document(&p.document, &p.document.vocabulary());
    assert!(diags.iter().any(|d| d.code == "E209"), "expected E209, got {diags:?}");

    // Chained multi-join & unmatched right key cleanly produce Unproven (no panic, no silent zero)
    let chained_vocab = r#"period p
  covers 2026
  name en "2026"

universe items
  from "left"
  key id
  size 1
  name en "items"

measure grand_val
  from "left"
  join "mid" on mid_id = id prefix "m_"
  join "top" on m_top_id = id prefix "t_"
  value t_score
  unit "pts"
  during p
  name en "grand val"
"#;
    let mut map = HashMap::new();
    map.insert("left".into(), vec![[("id".into(), json!(1)), ("mid_id".into(), json!(10))].into_iter().collect()]);
    map.insert("mid".into(), vec![[("id".into(), json!(10)), ("top_id".into(), json!(99))].into_iter().collect()]);
    map.insert("top".into(), vec![[("id".into(), json!(100)), ("score".into(), json!(42))].into_iter().collect()]);
    let mr = MemoryRows(map);
    let vp = parse(chained_vocab, &psefo::Vocabulary::default(), Some(&mr));
    assert_eq!(vp.problems, []);
    let v = vp.document.vocabulary();
    let cp = parse("claim t\n  grand_val of id 1 is 42\n", &v, Some(&mr));
    assert_eq!(cp.problems, []);
    let entries = cp.document.entries();
    let ev = psefo::Evaluator::new(&v, &entries, &mr);
    assert_eq!(ev.evaluate(&entries["t"]).verdict, Verdict::Unproven);
}

#[test]
fn multi_source_edge_cases_and_join_collision_errors() {
    use psefo::multi::JoinSpec;

    // Empty sources rejected
    let empty = MemoryRows(HashMap::new());
    struct DummyFrozen(MemoryRows);
    impl psefo::Rows for DummyFrozen {
        fn rows(&self, data: &str) -> &[Row] {
            self.0.rows(data)
        }
    }
    impl Frozen for DummyFrozen {
        fn sha(&self, _: &str) -> Option<String> {
            None
        }
    }
    let dummy = DummyFrozen(empty);
    let b = book(vec![("v.psefo".into(), "period p\n  covers 2026\n".into())], None, true).unwrap();
    assert!(evaluate_multi_source(&b, &[]).is_err());
    assert!(evaluate_multi_source(&b, &[("s", &dummy)]).is_ok());

    // Remaining Verdict4 lattice arms
    assert_eq!(Verdict4::from_k3(Verdict::Unproven), Verdict4::Unproven);
    assert_eq!(Verdict4::True.negate(), Verdict4::False);
    assert_eq!(Verdict4::False.negate(), Verdict4::True);
    assert_eq!(Verdict4::Unproven.negate(), Verdict4::Unproven);
    assert_eq!(Verdict4::Both.truth_and(Verdict4::Both), Verdict4::Both);
    assert_eq!(Verdict4::Both.truth_and(Verdict4::True), Verdict4::Both);
    assert_eq!(Verdict4::Both.truth_and(Verdict4::False), Verdict4::False);
    assert_eq!(Verdict4::Both.knowledge_join(Verdict4::True), Verdict4::Both);
    assert_eq!(Verdict4::False.knowledge_join(Verdict4::True), Verdict4::Both);

    // Join errors: missing right key & column collision without prefix
    let left: Vec<Row> = vec![[("id".into(), json!(1)), ("pop".into(), json!(10))].into_iter().collect()];
    let missing_rk: Vec<Row> = vec![[("other".into(), json!(1))].into_iter().collect()];
    let spec_no_prefix = JoinSpec { left_key: "id".into(), right_key: "rk".into(), right_prefix: String::new() };
    assert!(join_tables(&left, &missing_rk, &spec_no_prefix).is_err());

    let collide_r: Vec<Row> = vec![[("rk".into(), json!(1)), ("pop".into(), json!(20))].into_iter().collect()];
    let err = join_tables(&left, &collide_r, &spec_no_prefix).unwrap_err();
    assert!(err.contains("collision"), "{err}");

    // Empty prefix succeeds when columns don't collide
    let clean_r: Vec<Row> = vec![[("rk".into(), json!(1)), ("city".into(), json!("Alfa"))].into_iter().collect()];
    let ok = join_tables(&left, &clean_r, &spec_no_prefix).unwrap();
    assert_eq!(ok.rows[0]["city"], json!("Alfa"));
}
