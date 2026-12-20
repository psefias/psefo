//! Targeted tests derived directly from `cargo-mutants` analysis on the Psefo verification kernel
//! (`day`, `prints`, `rows`, `rounding`, `recheck`), killing boundary and logic-inversion mutants
//! that line coverage alone did not catch.
use indexmap::IndexMap;
use psefo::{
    Claim, Entry, MemoryRows, Row, Verdict, Vocabulary, day,
    model::*,
    prints,
    recheck::Snapshot,
    rounding,
    rows::{self, MemoryStore},
    value::Rat,
};
use serde_json::json;
use std::collections::HashMap;

#[test]
fn kill_day_and_moment_problem_mutants() {
    // Valid & invalid parts lengths (`digits(y, 4) && digits(m, 2) && digits(d, 2)`).
    assert!(day::problem("2026-11-18").is_none());
    assert!(day::problem("2026-11-1").is_some());
    assert!(day::problem("2026-1-18").is_some());
    assert!(day::problem("206-11-18").is_some());

    // Valid UTC moments (20-byte & 24-byte fractional milliseconds) at exact upper/lower bounds.
    assert_eq!(day::moment_problem("2026-01-01T00:00:00Z"), None);
    assert_eq!(day::moment_problem("2026-12-31T23:59:59Z"), None);
    assert_eq!(day::moment_problem("2026-12-16T13:58:19.026Z"), None);
    assert_eq!(day::moment_problem("2026-12-16T23:59:59.999Z"), None);

    // Every single field/separator/length/range boundary failure in `moment_problem`.
    let invalid_moments = [
        "2026-12-16T13:58:19",       // missing Z (len 19)
        "2026-12-16T13:58:19X",      // wrong trailing marker
        "2026-12-16T13:58:19.02Z",   // 2 ms digits (len 23)
        "2026-12-16T13:58:19.0260Z", // 4 ms digits (len 25)
        "2026-12-16T13:58:19,026Z",  // comma instead of dot
        "2026-12-16T13:58:19.02aZ",  // non-digit millisecond
        "2026-12-16T13:58:19.026X",  // missing Z on 24-byte form
        "202a-12-16T13:58:19Z",      // non-digit year
        "2026/12-16T13:58:19Z",      // bad month separator
        "2026-1a-16T13:58:19Z",      // non-digit month
        "2026-a2-16T13:58:19Z",      // non-digit month tens
        "2026-13-16T13:58:19Z",      // month > 12
        "2026-12/16T13:58:19Z",      // bad day separator
        "2026-12-32T13:58:19Z",      // day > 31
        "2026-02-29T13:58:19Z",      // calendar invalid date inside moment
        "2026-12-16 13:58:19Z",      // space instead of T
        "2026-12-16T24:00:00Z",      // hour > 23
        "2026-12-16T1a:00:00Z",      // non-digit hour
        "2026-12-16T13-58:19Z",      // bad minute separator
        "2026-12-16T13:60:19Z",      // minute > 59
        "2026-12-16T13:58-19Z",      // bad second separator
        "2026-12-16T13:58:60Z",      // second > 59
        "2026-12-16T13:58:1aZ",      // non-digit second
    ];
    for bad in invalid_moments {
        assert!(day::moment_problem(bad).is_some(), "expected moment_problem to reject {bad:?}");
    }
}

#[test]
fn kill_prints_canonical_tables_claim_data_and_proof_mutants() {
    // Exact canonical JSON output for objects, arrays, and NFC strings (catches missing commas & arm deletion).
    assert_eq!(prints::canonical_json(&json!({"b": 2, "a": 1, "c": 3})), r#"{"a":1,"b":2,"c":3}"#);
    assert_eq!(prints::canonical_json(&json!([1, 2, 3])), "[1,2,3]");
    assert_eq!(prints::canonical_json(&json!("cafe\u{0301}")), "\"caf\u{00e9}\"");
    assert_eq!(prints::canonical_json(&json!({"arr": ["e\u{0301}", "x"]})), "{\"arr\":[\"\u{00e9}\",\"x\"]}");

    // `tables_of_query` exact return values.
    let ds = ["cities", "votes", "extra"];
    assert_eq!(
        prints::tables_of_query(r#"SELECT * FROM "cities" JOIN "votes" ON id"#, ds.iter().copied()),
        vec!["cities".to_owned(), "votes".to_owned()]
    );
    assert!(prints::tables_of_query("SELECT 1", ds.iter().copied()).is_empty());

    // `claim_data` sensitivity across all 4 documentary variants (Quote, Absence, Reference, Adjudication).
    let v = Vocabulary::default();
    let h1 = prints::sha256(b"doc-v1");
    let h2 = prints::sha256(b"doc-v2");
    let q1 = Claim::Quote { text: "hi".into(), doc: "d1".into(), text_sha256: h1.clone(), normalize: true, offset: None };
    let q2 = Claim::Quote { text: "hi".into(), doc: "d1".into(), text_sha256: h2.clone(), normalize: true, offset: None };
    let p1 = prints::claim_data(&v, &q1, |_| None, |_| None).unwrap();
    let p2 = prints::claim_data(&v, &q2, |_| None, |_| None).unwrap();
    assert_eq!(p1.len(), 64);
    assert_ne!(p1, p2);
    let p1_override = prints::claim_data(&v, &q1, |_| None, |_| Some(h2.clone())).unwrap();
    assert_eq!(p1_override, p2);

    let abs1 = Claim::Absence {
        target: "x".into(),
        searches: vec![SearchLog {
            url: "https://a".into(),
            query: "q".into(),
            at: "2026-01-01".into(),
            sha256: h1.clone(),
            doc: None,
        }],
        reason: None,
    };
    let abs2 = Claim::Absence {
        target: "x".into(),
        searches: vec![SearchLog {
            url: "https://a".into(),
            query: "q".into(),
            at: "2026-01-01".into(),
            sha256: h2.clone(),
            doc: None,
        }],
        reason: None,
    };
    assert_ne!(prints::claim_data(&v, &abs1, |_| None, |_| None), prints::claim_data(&v, &abs2, |_| None, |_| None));

    let ref1 = Claim::Reference {
        citation: "C".into(),
        doi: Some("10.1/a".into()),
        url: None,
        snapshot_sha256: h1.clone(),
        accessed: None,
        doc: None,
    };
    let ref2 = Claim::Reference {
        citation: "C".into(),
        doi: Some("10.1/a".into()),
        url: None,
        snapshot_sha256: h2.clone(),
        accessed: None,
        doc: None,
    };
    assert_ne!(prints::claim_data(&v, &ref1, |_| None, |_| None), prints::claim_data(&v, &ref2, |_| None, |_| None));

    let adj1 = Claim::Adjudication {
        subject: "s".into(),
        coders: vec!["a".into(), "b".into()],
        verdicts: vec!["yes".into(), "yes".into()],
        decision: "yes".into(),
        adjudicator: None,
        at: None,
        agreed: None,
        total: None,
        min_agreement: None,
    };
    let adj2 = Claim::Adjudication {
        subject: "s".into(),
        coders: vec!["a".into(), "b".into()],
        verdicts: vec!["no".into(), "no".into()],
        decision: "no".into(),
        adjudicator: None,
        at: None,
        agreed: None,
        total: None,
        min_agreement: None,
    };
    assert_ne!(prints::claim_data(&v, &adj1, |_| None, |_| None), prints::claim_data(&v, &adj2, |_| None, |_| None));

    // `queried` sensitivity to value, query, prelude, and rows.
    let qe1 = Entry { value: Some(json!(1)), query: Some("SELECT 1".into()), ..Default::default() };
    let qe2 = Entry { value: Some(json!(2)), query: Some("SELECT 1".into()), ..Default::default() };
    let qh1 = prints::queried(&qe1, Some("SET a = 1"));
    assert_eq!(qh1.len(), 64);
    assert_ne!(qh1, prints::queried(&qe2, Some("SET a = 1")));
    assert_ne!(qh1, prints::queried(&qe1, Some("SET a = 2")));

    // `prints::text` sensitivity to multilingual passage text.
    let mut t1 = IndexMap::new();
    t1.insert("en".into(), "Hello".into());
    let mut t2 = IndexMap::new();
    t2.insert("en".into(), "World".into());
    let th1 = prints::text(&Passage { texts: t1, ..Default::default() });
    assert_eq!(th1.len(), 64);
    assert_ne!(th1, prints::text(&Passage { texts: t2, ..Default::default() }));

    // `proof` must be 64-hex and sensitive to every single input (claim, measures, data, engine).
    let base = prints::proof("c1", "m1", "d1", "0.2.0");
    assert_eq!(base.len(), 64);
    assert_ne!(base, prints::proof("c2", "m1", "d1", "0.2.0"));
    assert_ne!(base, prints::proof("c1", "m2", "d1", "0.2.0"));
    assert_ne!(base, prints::proof("c1", "m1", "d2", "0.2.0"));
    assert_ne!(base, prints::proof("c1", "m1", "d1", "0.2.1"));
}

#[test]
fn kill_rows_text_exact_and_cell_is_mutants() {
    // `rows::text` integer formatting vs scientific/huge numbers (`x.abs() < 9e15`).
    assert_eq!(rows::text(&json!(5.0)), "5");
    assert_eq!(rows::text(&json!(-42.0)), "-42");
    assert_eq!(rows::text(&json!(9e15)), (9e15_f64).to_string());
    assert_eq!(rows::text(&json!(1e16)), (1e16_f64).to_string());
    assert_eq!(rows::text(&json!(8_999_999_999_999_999.0)), "8999999999999999");

    // `rows::exact` on JSON String decimal.
    assert_eq!(rows::exact(&json!("123.45")), Rat::parse_decimal("123.45"));
    assert_eq!(rows::exact(&json!("bad")), None);

    // `rows::cell_is` numeric range bounds (`x >= a && x <= b`), incomplete range objects, and value equality.
    let range = json!({"from": 10, "to": 20});
    assert!(!rows::cell_is(Some(&json!(9)), &range));
    assert!(rows::cell_is(Some(&json!(10)), &range));
    assert!(rows::cell_is(Some(&json!(15)), &range));
    assert!(rows::cell_is(Some(&json!(20)), &range));
    assert!(!rows::cell_is(Some(&json!(21)), &range));

    // Partial object with only `"from"` or only `"to"` must NOT be treated as a range.
    let only_from = json!({"from": 10});
    let only_to = json!({"to": 20});
    assert!(!rows::cell_is(Some(&json!(15)), &only_from));
    assert!(!rows::cell_is(Some(&json!(15)), &only_to));
    assert!(rows::cell_is(Some(&only_from), &only_from));

    // Equality by text when JSON types differ (int 5 vs string "5") and by value when same.
    assert!(rows::cell_is(Some(&json!(5)), &json!("5")));
    assert!(rows::cell_is(Some(&json!(true)), &json!(true)));
    assert!(!rows::cell_is(Some(&json!(true)), &json!(false)));

    // MemoryStore document returning None vs Some, plus `name_of` and `keys_of` (dedup, null label, filter).
    let mut store = MemoryStore::default();
    assert_eq!(psefo::Rows::document(&store, "d"), None);
    store.documents.insert("d".into(), "body".into());
    assert_eq!(psefo::Rows::document(&store, "d"), Some("body"));
    store.tables.insert(
        "u".into(),
        vec![
            json!({"id": 1, "name": "Alpha", "active": true}).as_object().unwrap().clone(),
            json!({"id": 1, "name": "Alpha", "active": true}).as_object().unwrap().clone(),
            json!({"id": 2, "name": null, "active": true}).as_object().unwrap().clone(),
            json!({"id": 3, "name": "Alpha", "active": false}).as_object().unwrap().clone(),
        ],
    );
    let u = Universe {
        data: "u".into(),
        key: "id".into(),
        label: Some("name".into()),
        only: Some([("active".to_owned(), json!(true))].into_iter().collect()),
        size: 2,
        sizes: IndexMap::new(),
        lacks: vec![],
        key_in: IndexMap::new(),
        name: IndexMap::new(),
    };
    assert_eq!(rows::name_of(&store, &u, &json!(1)), Some("Alpha".into()));
    assert_eq!(rows::name_of(&store, &u, &json!(2)), None);
    assert_eq!(rows::name_of(&store, &u, &json!(3)), None);
    assert_eq!(rows::keys_of(&store, &u, "Alpha", None), vec![json!(1)]);
    assert!(rows::keys_of(&store, &u, "Missing", None).is_empty());
}

#[test]
fn kill_rounding_sql_looks_rounded_and_undeclared_mutants() {
    // `rounded_columns`: word-boundary guards on `select ` / `from `, subqueries, nested parens, bare alias before `from `.
    let sql_sub = "SELECT a, ROUND(b, 1) bare_b FROM (SELECT ROUND(x, 2) AS x FROM my_from_table) sub";
    let rc = rounding::rounded_columns(sql_sub);
    assert_eq!(rc.get("bare_b"), Some(&1));
    assert_eq!(rc.get("x"), Some(&2));
    assert!(!rc.contains_key("a"));

    // Column names containing `select` or `from` as suffix must NOT trigger keyword flush.
    let sql_word = "SELECT ROUND(my_from_col, 2) AS my_select_col, ROUND(z, 1) AS z FROM tbl";
    let rc2 = rounding::rounded_columns(sql_word);
    assert_eq!(rc2.get("my_select_col"), Some(&2));
    assert_eq!(rc2.get("z"), Some(&1));

    // `ROUND(x)` (0 decimals) vs `ROUND(x, 2)` (2 decimals) and stray closing paren safety.
    let rc3 = rounding::rounded_columns("SELECT ROUND(a) AS a, ROUND(b, 3) AS b) FROM t");
    assert_eq!(rc3.get("a"), Some(&0));
    assert_eq!(rc3.get("b"), Some(&3));

    // `looks_rounded` exact boundary: 3 decimal places accepted (20 distinct values), 4 decimal places rejected, integers ignored.
    let mut v = Vocabulary::default();
    v.periods.insert("p".into(), Period { covers: "2026".into(), data_as_of: None, name: IndexMap::new() });
    let mk_m = |col: &str, unit: &str| Measure {
        data: "t".into(),
        column: Some(col.into()),
        sum: None,
        ratio: None,
        rows: false,
        leader: None,
        only: None,
        absent: None,
        rounded: None,
        partial: None,
        derived: None,
        unit: unit.into(),
        base: None,
        period: When::Named("p".into()),
        name: IndexMap::new(),
    };
    v.measures.insert("m3".into(), mk_m("c3", "u"));
    v.measures.insert("m4".into(), mk_m("c4", "u"));
    v.measures.insert("m_int".into(), mk_m("c0", "u"));
    v.measures.insert("m_txt".into(), mk_m("ctxt", "text"));
    v.measures.insert("m_sql".into(), mk_m("csql", "u"));

    let mut rows: Vec<Row> = Vec::new();
    for i in 1..=22 {
        rows.push(
            json!({
                "id": i,
                "c3": format!("{i}.125").parse::<f64>().unwrap(),
                "c4": format!("{i}.1234").parse::<f64>().unwrap(),
                "c0": i,
                "ctxt": format!("{i}.25"),
                "csql": i as f64 + 0.1
            })
            .as_object()
            .unwrap()
            .clone(),
        );
    }
    let mut map = HashMap::new();
    map.insert("t".into(), rows);
    let mem = MemoryRows(map);

    let ds = Dataset {
        origin: Origin { source: Some("s".into()), link: None, accessed: None },
        database: None,
        rows: 22,
        sha256: "a".repeat(64),
        notes: vec![],
        sql: Some("SELECT ROUND(csql, 1) AS csql FROM t".into()),
        collection: None,
        rule: None,
        query: None,
    };
    let mut dsets = IndexMap::new();
    dsets.insert("t", &ds);

    let q_at = |m: &str| Quantity {
        summary: None,
        scalar: Scalar { measure: m.into(), only: None },
        at: Some([("id".to_owned(), json!(1))].into_iter().collect()),
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };
    let mut entries = IndexMap::new();
    // Compared claim on SQL-rounded `m_sql` -> `refused() == true`!
    entries.insert(
        "c_sql_cmp".into(),
        Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Value {
                of: q_at("m_sql"),
                is: Some(Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() }),
                text: None,
            }),
            ..Default::default()
        },
    );
    // Uncompared printed-only claim on `m3` -> `claim == None`, `refused() == false`, decimals == 3.
    entries.insert(
        "c_m3_print".into(),
        Entry {
            kind: Kind::Number,
            value: Some(json!(1.125)),
            claim: Some(Claim::Value { of: q_at("m3"), is: None, text: None }),
            ..Default::default()
        },
    );
    entries.insert(
        "c_m4".into(),
        Entry {
            kind: Kind::Number,
            value: Some(json!(1.1234)),
            claim: Some(Claim::Value { of: q_at("m4"), is: None, text: None }),
            ..Default::default()
        },
    );
    entries.insert(
        "c_int".into(),
        Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Value { of: q_at("m_int"), is: None, text: None }),
            ..Default::default()
        },
    );
    entries.insert(
        "c_txt".into(),
        Entry {
            kind: Kind::Label,
            value: Some(json!("a")),
            claim: Some(Claim::Value { of: q_at("m_txt"), is: None, text: None }),
            ..Default::default()
        },
    );

    let und = rounding::undeclared(&v, &entries, &dsets, &mem);
    let u_sql = und.iter().find(|u| u.measure == "m_sql").expect("m_sql must be flagged");
    assert!(u_sql.by_query);
    assert_eq!(u_sql.claim.as_deref(), Some("c_sql_cmp"));
    assert!(u_sql.refused());
    assert!(u_sql.to_string().contains("the query rounds it"));
    assert!(u_sql.to_string().contains("c_sql_cmp compares it"));

    // Verify `Undeclared::refused()` requires BOTH `by_query == true` AND `claim.is_some()`.
    let u_query_only = rounding::Undeclared { measure: "m".into(), column: "c".into(), decimals: 1, by_query: true, claim: None };
    let u_claim_only =
        rounding::Undeclared { measure: "m".into(), column: "c".into(), decimals: 1, by_query: false, claim: Some("c1".into()) };
    assert!(!u_query_only.refused());
    assert!(!u_claim_only.refused());

    let u_m3 = und.iter().find(|u| u.measure == "m3").expect("m3 (3 decimals) must be flagged");
    assert!(!u_m3.by_query);
    assert_eq!(u_m3.decimals, 3);
    assert_eq!(u_m3.claim, None);
    assert!(!u_m3.refused());

    // m4 (4 decimals), m_int (0 decimals), and m_txt (text unit) must NOT be flagged.
    assert!(und.iter().all(|u| u.measure != "m4" && u.measure != "m_int" && u.measure != "m_txt"));
}

#[test]
fn kill_recheck_snapshot_from_record_mutant() {
    let empty_rec = Record {
        verdict: Verdict::True,
        at: "2026-01-01T00:00:00Z".into(),
        engine: "0.2.0".into(),
        result: Some("10".into()),
        note: None,
        database: None,
        prints: IndexMap::new(),
        entities: IndexMap::new(),
        signatures: IndexMap::new(),
    };
    assert_eq!(Snapshot::from_record(&empty_rec).prints, None);

    let mut prints_map = IndexMap::new();
    prints_map.insert("claim".into(), "aaa".into());
    let full_rec = Record { prints: prints_map.clone(), ..empty_rec };
    assert_eq!(Snapshot::from_record(&full_rec).prints, Some(prints_map));
}
