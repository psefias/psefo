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
    let q1 = Claim::Quote {
        text: "hi".into(),
        doc: "d1".into(),
        text_sha256: h1.clone(),
        normalize: true,
        offset: None,
        said_by: None,
        on: None,
        translated: Default::default(),
    };
    let q2 = Claim::Quote {
        text: "hi".into(),
        doc: "d1".into(),
        text_sha256: h2.clone(),
        normalize: true,
        offset: None,
        said_by: None,
        on: None,
        translated: Default::default(),
    };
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
        joins: vec![],
        key: "id".into(),
        kinds: vec![],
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
        joins: vec![],
        column: Some(col.into()),
        sum: None,
        distinct: None,
        ratio: None,
        rows: false,
        leader: None,
        only: None,
        absent: None,
        rounded: None,
        partial: None,
        derived: None,
        unit: unit.into(),
        unit_names: Default::default(),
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
        storage: None,
        database: None,
        rows: 22,
        from: None,
        sha256: Some("a".repeat(64)),
        rows_sha256: None,
        made_by: None,
        reads: vec![],
        reach: None,
        controls: vec![],
        public: vec![],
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

#[test]
fn kill_value_biguint_rat_and_interval_mutants() {
    use psefo::value::{Exact, Interval};

    // Multi-limb BigUint subtraction borrow (`diff += 1i64 << 32`), multi-limb bit_len, and pow10 (`remaining -= 9`).
    let pow20 = Rat::parse_decimal("1e20").unwrap();
    assert_eq!(pow20.to_exact_string(), "100000000000000000000/1");
    let pow20_minus_1 = pow20.sub(&Rat::one());
    assert_eq!(pow20_minus_1.to_exact_string(), "99999999999999999999/1");
    assert_eq!(pow20_minus_1.add(&Rat::one()), pow20);

    // Multi-limb GCD / div_rem (exercises bit_len with len >= 2 and set_bit / shl1).
    let a = Rat::parse_decimal("340282366920938463463374607431768211456").unwrap(); // 2^128
    let b = Rat::parse_decimal("18446744073709551616").unwrap(); // 2^64
    assert_eq!(a.div(&b).unwrap(), b);
    let p18 = Rat::parse_decimal("1e18").unwrap();
    assert_eq!(p18.to_exact_string(), "1000000000000000000/1");

    // Exact MAX_DEC_EXP boundary (10_000 allowed, 10_001 rejected).
    assert!(Rat::parse_decimal("1e10000").is_some());
    assert!(Rat::parse_decimal("1e10001").is_none());
    assert!(Rat::parse_decimal("1e-10000").is_some());
    assert!(Rat::parse_decimal("1e-10001").is_none());

    // Rat::from_i64, is_pos, is_integer, to_exact_string (negative sign!), BigUint::is_one with multi-limb den.
    assert!(!Rat::from_i64(0).is_pos());
    assert!(!Rat::from_i64(0).is_neg());
    assert!(Rat::from_i64(1).is_pos());
    assert!(!Rat::from_i64(-1).is_pos());
    assert!(Rat::from_i64(-1).is_neg());
    assert_eq!(Rat::from_i64(-3).to_exact_string(), "-3/1");
    assert_eq!(Rat::zero().to_exact_string(), "0/1");
    assert!(Rat::from_i64(5).is_integer());
    assert!(!Rat::parse_decimal("1.5").unwrap().is_integer());
    let big_den = Rat::one().div(&Rat::from_u64((1u64 << 32) + 1)).unwrap();
    assert!(!big_den.is_integer());
    assert_eq!(Rat::zero().mul(&Rat::from_i64(5)), Rat::zero());
    assert_eq!(Rat::from_i64(5).mul(&Rat::zero()), Rat::zero());

    // Exact::is_infinite & Exact::is_integer.
    assert!(Exact::PosInf.is_infinite());
    assert!(Exact::NegInf.is_infinite());
    assert!(!Exact::Fin(Rat::zero()).is_infinite());
    assert!(Exact::PosInf.is_integer());
    assert!(Exact::NegInf.is_integer());
    assert!(Exact::Fin(Rat::from_i64(7)).is_integer());
    assert!(!Exact::Fin(Rat::parse_decimal("2.5").unwrap()).is_integer());

    // Interval::equal on touching intervals [0, 1] and [1, 2] must be None (kills `self.lo > b.hi` -> `>=`).
    let iv01 = Interval { lo: Exact::Fin(Rat::zero()), hi: Exact::Fin(Rat::one()) };
    let iv12 = Interval { lo: Exact::Fin(Rat::one()), hi: Exact::Fin(Rat::from_i64(2)) };
    let iv23 = Interval { lo: Exact::Fin(Rat::from_i64(2)), hi: Exact::Fin(Rat::from_i64(3)) };
    assert_eq!(iv01.equal(&iv12), None);
    assert_eq!(iv12.equal(&iv01), None);
    assert_eq!(iv01.equal(&iv23), Some(false));

    // Interval::over with zero-bounded numerators & positive denominator [2, 5].
    let iv_pos = Interval { lo: Exact::Fin(Rat::from_i64(2)), hi: Exact::Fin(Rat::from_i64(5)) };
    let iv_nonneg = Interval { lo: Exact::Fin(Rat::zero()), hi: Exact::Fin(Rat::from_i64(10)) };
    let iv_nonpos = Interval { lo: Exact::Fin(Rat::from_i64(-10)), hi: Exact::Fin(Rat::zero()) };
    let q1 = iv_nonneg.over(&iv_pos).unwrap();
    assert_eq!(q1.lo, Exact::Fin(Rat::zero()));
    assert_eq!(q1.hi, Exact::Fin(Rat::from_i64(5)));
    let q2 = iv_nonpos.over(&iv_pos).unwrap();
    assert_eq!(q2.lo, Exact::Fin(Rat::from_i64(-5)));
    assert_eq!(q2.hi, Exact::Fin(Rat::zero()));

    // Interval::plus / Interval::minus crossed infinities on specific lo/hi slots.
    let p_cross =
        Interval { lo: Exact::Fin(Rat::zero()), hi: Exact::PosInf }.plus(&Interval { lo: Exact::NegInf, hi: Exact::NegInf });
    assert_eq!(p_cross.lo, Exact::NegInf);
    assert_eq!(p_cross.hi, Exact::PosInf);
    let m_cross =
        Interval { lo: Exact::PosInf, hi: Exact::PosInf }.minus(&Interval { lo: Exact::Fin(Rat::zero()), hi: Exact::PosInf });
    assert_eq!(m_cross.lo, Exact::NegInf);
    assert_eq!(m_cross.hi, Exact::PosInf);
}

#[test]
fn kill_rules_boundary_use_vacuous_and_semantic_mutants() {
    use psefo::rules;

    let mut v = Vocabulary::default();
    v.periods.insert("p24".into(), Period { covers: "2024".into(), data_as_of: None, name: IndexMap::new() });
    v.periods.insert("p25".into(), Period { covers: "2025".into(), data_as_of: None, name: IndexMap::new() });
    v.universes.insert(
        "u".into(),
        Universe {
            data: "t".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: None,
            only: None,
            size: 3,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    let mk_m = |unit: &str, period: When, base: Option<&str>| Measure {
        data: "t".into(),
        joins: vec![],
        column: Some("x".into()),
        sum: None,
        distinct: None,
        ratio: None,
        rows: false,
        leader: None,
        only: None,
        absent: None,
        rounded: None,
        partial: None,
        derived: None,
        unit: unit.into(),
        unit_names: Default::default(),
        base: base.map(str::to_owned),
        period,
        name: IndexMap::new(),
    };
    v.measures.insert("m24".into(), mk_m("pts", When::Named("p24".into()), None));
    v.measures.insert("m25".into(), mk_m("pts", When::Named("p25".into()), None));
    v.measures.insert("m_other".into(), mk_m("kg", When::Named("p25".into()), None));
    v.measures.insert("m_txt".into(), mk_m("text", When::Named("p25".into()), None));
    v.measures.insert("m_date".into(), mk_m("date", When::Named("p25".into()), None));
    v.measures.insert("m_each".into(), mk_m("pts", When::Each { each: "year".into() }, None));
    // Measure at exact MAX_DECIMALS (15) -> valid; 16 -> E401.
    let mut m_r15 = mk_m("pts", When::Named("p25".into()), None);
    m_r15.rounded = Some(rules::MAX_DECIMALS);
    v.measures.insert("m_r15".into(), m_r15.clone());
    assert!(rules::invalid(&Body::Measure(m_r15)).is_none());
    // Derived measure with unknown dependency (kills `Use::expand_derived -> ()`), and window == MAX_WINDOW (valid) vs MAX_WINDOW + 1 (E401).
    let mut m_der_bad = mk_m("pts", When::Named("p25".into()), None);
    m_der_bad.derived = Some(Derived {
        op: DerivedOp::Minus,
        left: DerivedPart { scalar: Scalar { measure: "ghost_dep".into(), only: None }, over: None },
        right: DerivedPart { scalar: Scalar { measure: "m25".into(), only: None }, over: None },
    });
    v.measures.insert("m_der_bad".into(), m_der_bad);
    let mut m_win_max = mk_m("pts", When::Named("p25".into()), None);
    m_win_max.derived = Some(Derived {
        op: DerivedOp::Minus,
        left: DerivedPart {
            scalar: Scalar { measure: "m25".into(), only: None },
            over: Some((rules::MAX_WINDOW, "year".into())),
        },
        right: DerivedPart { scalar: Scalar { measure: "m25".into(), only: None }, over: None },
    });
    v.measures.insert("m_win_max".into(), m_win_max);
    let mut m_win_over = mk_m("pts", When::Named("p25".into()), None);
    m_win_over.derived = Some(Derived {
        op: DerivedOp::Minus,
        left: DerivedPart {
            scalar: Scalar { measure: "m25".into(), only: None },
            over: Some((rules::MAX_WINDOW + 1, "year".into())),
        },
        right: DerivedPart { scalar: Scalar { measure: "m25".into(), only: None }, over: None },
    });
    v.measures.insert("m_win_over".into(), m_win_over);

    // `invalid`: Period non-digit year of length 4 (`"202a"` -> kills `&& -> ||`).
    assert!(rules::invalid(&Body::Period(Period { covers: "202a".into(), data_as_of: None, name: IndexMap::new() })).is_some());

    let entries = IndexMap::new();
    let codes = |e: &Entry| -> Vec<&'static str> { rules::diagnose(&v, &entries, e).into_iter().map(|d| d.code).collect() };
    let q = |m: &str| Quantity {
        summary: None,
        scalar: Scalar { measure: m.into(), only: None },
        at: Some([("id".to_owned(), json!(1))].into_iter().collect()),
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };
    let set = Set { over: "u".into(), scope: None, except: vec![], subset: vec![] };

    // `Use::of` arms for Rank (Value & Change), Movement, CompareMovements, and `expand_derived`.
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Rank {
                set: set.clone(),
                by: By::Value(Scalar { measure: "ghost".into(), only: None }),
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None
            }),
            ..Default::default()
        })
        .contains(&"E203")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Rank {
                set: set.clone(),
                by: By::Change {
                    from: Scalar { measure: "ghost".into(), only: None },
                    to: Scalar { measure: "m25".into(), only: None }
                },
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None
            }),
            ..Default::default()
        })
        .contains(&"E203")
    );
    let mv_ghost = Movement {
        direction: Direction::Rise,
        scalar: Scalar { measure: "ghost".into(), only: None },
        from: [("year".into(), json!(2024))].into_iter().collect(),
        to: [("year".into(), json!(2025))].into_iter().collect(),
    };
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Movement { movement: mv_ghost.clone(), unit: MoveUnit::Units, is: None }),
            ..Default::default()
        })
        .contains(&"E203")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::CompareMovements {
                left: mv_ghost.clone(),
                right: mv_ghost,
                is: Relation::Greater,
                decimals: None
            }),
            ..Default::default()
        })
        .contains(&"E203")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Value { of: q("m_der_bad"), is: None, text: None }),
            ..Default::default()
        })
        .contains(&"E203")
    );

    // Exact MAX_DECIMALS (15 valid, 16 E401) & MAX_WINDOW (10_000 valid, 10_001 E401).
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            decimals: Some(rules::MAX_DECIMALS),
            claim: Some(Claim::Value { of: q("m_r15"), is: None, text: None }),
            ..Default::default()
        })
        .is_empty()
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            decimals: Some(rules::MAX_DECIMALS + 1),
            claim: Some(Claim::Value { of: q("m_r15"), is: None, text: None }),
            ..Default::default()
        })
        .contains(&"E401")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Value { of: q("m_win_max"), is: None, text: None }),
            ..Default::default()
        })
        .is_empty()
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Value { of: q("m_win_over"), is: None, text: None }),
            ..Default::default()
        })
        .contains(&"E401")
    );

    // `vacuous` exact boundaries: Gt(-1) vacuous, Gt(0) NOT vacuous; Lt(101) vacuous on %, Lt(100) NOT; Share/Times/Count(non-%) vacuous.
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: Some(CountAs::Percent),
                is: Some(Bounds { gt: Some(Operand::Number(Num(-1.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: Some(CountAs::Percent),
                is: Some(Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .is_empty()
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: Some(CountAs::Percent),
                is: Some(Bounds { lt: Some(Operand::Number(Num(101.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: Some(CountAs::Percent),
                is: Some(Bounds { lt: Some(Operand::Number(Num(100.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .is_empty()
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: None,
                is: Some(Bounds { lte: Some(Operand::Number(Num(3.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: None,
                is: Some(Bounds { lte: Some(Operand::Number(Num(2.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .is_empty()
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Share {
                part: q("m25"),
                whole: q("m25"),
                is: Some(Bounds { lte: Some(Operand::Number(Num(100.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Times {
                left: q("m25"),
                right: q("m25"),
                is: Some(Bounds { gte: Some(Operand::Number(Num(0.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    // Count with empty bounds (gt: 3, lt: 1) -> kills deleting `Claim::Count { is: Some(b), .. }` arm.
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Count {
                set: set.clone(),
                conditions: vec![],
                unit: None,
                is: Some(Bounds {
                    gt: Some(Operand::Number(Num(3.0))),
                    lt: Some(Operand::Number(Num(1.0))),
                    ..Default::default()
                })
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );

    // `Check::bounds`: Exact empty bounds (gt: Exact("10"), lt: Exact("5")) -> E205; equal bounds (gte: 5, lte: 5) -> valid.
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Value {
                of: q("m25"),
                is: Some(Bounds {
                    gt: Some(Operand::Exact { exact: "10".into() }),
                    lt: Some(Operand::Exact { exact: "5".into() }),
                    ..Default::default()
                }),
                text: None
            }),
            ..Default::default()
        })
        .contains(&"E205")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Value {
                of: q("m25"),
                is: Some(Bounds {
                    gte: Some(Operand::Number(Num(5.0))),
                    lte: Some(Operand::Number(Num(5.0))),
                    ..Default::default()
                }),
                text: None
            }),
            ..Default::default()
        })
        .is_empty()
    );

    // `Check::numeric` ("text" & "date"), `Check::forward` (`Change` backward -> E202, non-numeric Movement forward valid / backward E202),
    // `Claim::Times` unit mismatch -> E201, `Claim::Share` with ONLY `whole.summary.is_some()` -> E206, `Check::time` array filter -> E208.
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Rank {
                set: set.clone(),
                by: By::Value(Scalar { measure: "m_txt".into(), only: None }),
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None
            }),
            ..Default::default()
        })
        .contains(&"E209")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Rank {
                set,
                by: By::Value(Scalar { measure: "m_date".into(), only: None }),
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None
            }),
            ..Default::default()
        })
        .contains(&"E209")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Change { from: q("m25"), to: q("m24"), unit: ChangeAs::Points, direction: None, is: None }),
            ..Default::default()
        })
        .contains(&"E202")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Times { left: q("m25"), right: q("m_other"), is: None }),
            ..Default::default()
        })
        .contains(&"E201")
    );
    let mut q_whole_mean = q("m25");
    q_whole_mean.at = None;
    q_whole_mean.over = Some("u".into());
    q_whole_mean.summary = Some(Summary::Mean);
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(50)),
            claim: Some(Claim::Share { part: q("m25"), whole: q_whole_mean, is: None }),
            ..Default::default()
        })
        .contains(&"E206")
    );
    let mut q_arr_time = q("m_each");
    q_arr_time.at = Some([("year".into(), json!([2024, 2025]))].into_iter().collect());
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Value { of: q_arr_time, is: None, text: None }),
            ..Default::default()
        })
        .contains(&"E208")
    );
    let mv_q_fwd = Movement {
        direction: Direction::Rise,
        scalar: Scalar { measure: "m_each".into(), only: None },
        from: [("year".into(), json!("2025-Q1"))].into_iter().collect(),
        to: [("year".into(), json!("2025-Q2"))].into_iter().collect(),
    };
    assert!(
        codes(&Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Movement { movement: mv_q_fwd, unit: MoveUnit::Units, is: None }),
            ..Default::default()
        })
        .is_empty()
    );

    // Documentary uppercase SHA-256 (len == 64 but uppercase -> E003), and Adjudication exact agreed/total boundaries.
    let upper_sha = "A".repeat(64);
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Quote {
                text: "a".into(),
                doc: "d".into(),
                text_sha256: upper_sha.clone(),
                normalize: true,
                offset: None,
                said_by: None,
                on: None,
                translated: Default::default()
            }),
            ..Default::default()
        })
        .contains(&"E003")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Absence {
                target: "a".into(),
                searches: vec![SearchLog {
                    url: "https://a".into(),
                    query: "q".into(),
                    at: "2026-01-01".into(),
                    sha256: upper_sha.clone(),
                    doc: None
                }],
                reason: None
            }),
            ..Default::default()
        })
        .contains(&"E003")
    );
    assert!(
        codes(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Reference {
                citation: "C".into(),
                doi: Some("10.1/a".into()),
                url: None,
                snapshot_sha256: upper_sha,
                accessed: None,
                doc: None
            }),
            ..Default::default()
        })
        .contains(&"E003")
    );

    let mk_adj = |a: u64, t: u64| Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Adjudication {
            subject: "s".into(),
            coders: vec!["a".into(), "b".into()],
            verdicts: vec![],
            decision: "y".into(),
            adjudicator: None,
            at: None,
            agreed: Some(a),
            total: Some(t),
            min_agreement: None,
        }),
        ..Default::default()
    };
    assert!(codes(&mk_adj(2, 2)).is_empty());
    assert!(codes(&mk_adj(1, 2)).is_empty());
    assert!(codes(&mk_adj(0, 0)).contains(&"E401"));
    assert!(codes(&mk_adj(3, 2)).contains(&"E401"));

    // `check_document` must report invalid top-level claim AND ignore non-claim entries (`cited`).
    let doc_src = "period y2025\n  covers 2025\n  name en \"2025\"\n\nmeasure a\n  from \"t\"\n  value a\n  unit \"u1\"\n  during y2025\n  name en \"a\"\n\nmeasure b\n  from \"t\"\n  value b\n  unit \"u2\"\n  during y2025\n  name en \"b\"\n\ncited ok_cited\n  source \"ext\"\n\nclaim bad_cmp\n  a of id 1 is higher_than b of id 1\n";
    let parsed = psefo::parse_without_rows(doc_src, &Vocabulary::default());
    let doc_probs = rules::check_document(&parsed.document, &Vocabulary::default());
    assert_eq!(doc_probs.len(), 1);
    assert_eq!(doc_probs[0].code, "E201");
}

#[test]
fn kill_eval_core_semantic_mutants() {
    use psefo::Evaluator;

    let mut v = Vocabulary::default();
    v.periods.insert("p24".into(), Period { covers: "2024".into(), data_as_of: None, name: IndexMap::new() });
    v.periods.insert("p25".into(), Period { covers: "2025".into(), data_as_of: None, name: IndexMap::new() });
    v.universes.insert(
        "u".into(),
        Universe {
            data: "t".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: Some("name".into()),
            only: None,
            size: 4,
            sizes: IndexMap::new(),
            lacks: vec![Lack { key: json!(4), name: "Lacking4".into(), scope: None, because: "absent".into() }],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.universes.insert(
        "u3".into(),
        Universe {
            data: "t".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: Some("name".into()),
            only: None,
            size: 3,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.universes.insert(
        "u12".into(),
        Universe {
            data: "t12".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: Some("name".into()),
            only: None,
            size: 12,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.universes.insert(
        "u13".into(),
        Universe {
            data: "t13".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: Some("name".into()),
            only: None,
            size: 13,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.universes.insert(
        "u4".into(),
        Universe {
            data: "t4".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: None,
            only: None,
            size: 4,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );

    let mk_m = |data: &str, col: &str, unit: &str, period: When, base: Option<&str>| Measure {
        data: data.into(),
        joins: vec![],
        column: Some(col.into()),
        sum: None,
        distinct: None,
        ratio: None,
        rows: false,
        leader: None,
        only: None,
        absent: None,
        rounded: None,
        partial: None,
        derived: None,
        unit: unit.into(),
        unit_names: Default::default(),
        base: base.map(str::to_owned),
        period,
        name: IndexMap::new(),
    };
    v.measures.insert("score".into(), mk_m("t", "score", "pts", When::Named("p25".into()), None));
    v.measures.insert("score24".into(), mk_m("t", "score24", "pts", When::Named("p24".into()), None));
    v.measures.insert("pct".into(), mk_m("t", "pct", "%", When::Named("p25".into()), Some("total")));
    let mut m_rnd1 = mk_m("t", "r", "pts", When::Named("p25".into()), None);
    m_rnd1.rounded = Some(1);
    v.measures.insert("rnd1".into(), m_rnd1);
    let mut m_part = mk_m("t", "score", "pts", When::Named("p25".into()), None);
    m_part.partial = Some(Partial { because: "partial extract".into(), top_by: None });
    v.measures.insert("part_m".into(), m_part);
    v.measures.insert("s_val".into(), mk_m("t", "score", "pts", When::Each { each: "year".into() }, None));
    v.measures.insert("v12".into(), mk_m("t12", "v", "pts", When::Named("p25".into()), None));
    v.measures.insert("v13".into(), mk_m("t13", "v", "pts", When::Named("p25".into()), None));
    v.measures.insert("v4".into(), mk_m("t4", "v", "pts", When::Named("p25".into()), None));
    v.measures.insert(
        "winner".into(),
        Measure {
            data: "votes".into(),
            joins: vec![],
            column: None,
            sum: None,
            distinct: None,
            ratio: None,
            rows: false,
            leader: Some(Leader { by: "v".into(), of: "cand".into() }),
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "text".into(),
            unit_names: Default::default(),
            base: Some("valid".into()),
            period: When::Named("p25".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "der_share".into(),
        Measure {
            data: String::new(),
            joins: vec![],
            column: None,
            sum: None,
            distinct: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: Some(Derived {
                op: DerivedOp::ShareOf,
                left: DerivedPart { scalar: Scalar { measure: "score".into(), only: None }, over: None },
                right: DerivedPart { scalar: Scalar { measure: "score24".into(), only: None }, over: None },
            }),
            unit: "%".into(),
            unit_names: Default::default(),
            base: Some("score24".into()),
            period: When::Named("p25".into()),
            name: IndexMap::new(),
        },
    );

    let mut map: HashMap<String, Vec<Row>> = HashMap::new();
    map.insert(
        "t".into(),
        vec![
            // id 1: name is null -> falls back to key "1"; score=0, score24=10, pct=49.96, r=10.0, year=2024
            json!({"id": 1, "name": null, "score": 0, "score24": 10, "pct": 49.96, "r": 10.0, "year": 2024})
                .as_object()
                .unwrap()
                .clone(),
            // id 2: score=-5, score24=10, pct=50.0, r=10.1, year=2025
            json!({"id": 2, "name": "B", "score": -5, "score24": 10, "pct": 50.0, "r": 10.1, "year": 2025})
                .as_object()
                .unwrap()
                .clone(),
            // id 3: score=10, score24=3, pct=80.0, r=20.0, year=2026
            json!({"id": 3, "name": "C", "score": 10, "score24": 3, "pct": 80.0, "r": 20.0, "year": 2026})
                .as_object()
                .unwrap()
                .clone(),
        ],
    );
    map.insert(
        "votes".into(),
        vec![
            json!({"id": 1, "cand": "Alice", "v": 10}).as_object().unwrap().clone(),
            json!({"id": 2, "cand": "Alice", "v": 10}).as_object().unwrap().clone(),
            json!({"id": 2, "cand": "Bob", "v": 10}).as_object().unwrap().clone(),
            json!({"id": 3, "cand": "Alice", "v": 10}).as_object().unwrap().clone(),
            json!({"id": 3, "cand": "Bob", "v": 10}).as_object().unwrap().clone(),
            json!({"id": 3, "cand": "Carol", "v": 10}).as_object().unwrap().clone(),
        ],
    );
    map.insert(
        "t12".into(),
        (1..=12).map(|i| json!({"id": i, "name": format!("N{i}"), "v": 1}).as_object().unwrap().clone()).collect(),
    );
    map.insert(
        "t13".into(),
        (1..=13).map(|i| json!({"id": i, "name": format!("N{i}"), "v": 1}).as_object().unwrap().clone()).collect(),
    );
    map.insert(
        "t4".into(),
        [10, 20, 30, 40]
            .into_iter()
            .enumerate()
            .map(|(i, x)| json!({"id": i + 1, "v": x}).as_object().unwrap().clone())
            .collect(),
    );

    let mem = MemoryRows(map);
    let entries = IndexMap::new();
    let ev = Evaluator::new(&v, &entries, &mem);
    let q_at = |m: &str, id: i64| Quantity {
        summary: None,
        scalar: Scalar { measure: m.into(), only: None },
        at: Some([("id".to_owned(), json!(id))].into_iter().collect()),
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };

    // 1. `exact_signature` exact unrounded fractions for Difference, Times, Share, Change (Points/Percent/Times).
    let e_diff = Entry {
        kind: Kind::Number,
        value: Some(json!(10)),
        claim: Some(Claim::Difference { left: q_at("score", 3), right: q_at("score", 1), less: false, unit: None, is: None }),
        ..Default::default()
    };
    assert!(ev.exact_signature(&e_diff, &ev.evaluate(&e_diff)).contains("10/1..10/1"));
    let e_times = Entry {
        kind: Kind::Number,
        value: Some(json!(3.33)),
        decimals: Some(2),
        claim: Some(Claim::Times { left: q_at("score", 3), right: q_at("score24", 3), is: None }),
        ..Default::default()
    };
    assert!(ev.exact_signature(&e_times, &ev.evaluate(&e_times)).contains("10/3..10/3"));
    let e_share = Entry {
        kind: Kind::Number,
        value: Some(json!(30)),
        claim: Some(Claim::Share { part: q_at("score24", 3), whole: q_at("score24", 1), is: None }),
        ..Default::default()
    };
    assert!(ev.exact_signature(&e_share, &ev.evaluate(&e_share)).contains("30/1..30/1"));
    let e_chg_pct = Entry {
        kind: Kind::Number,
        value: Some(json!(233.33)),
        decimals: Some(2),
        claim: Some(Claim::Change {
            from: q_at("score24", 3),
            to: q_at("score", 3),
            unit: ChangeAs::Percent,
            direction: None,
            is: None,
        }),
        ..Default::default()
    };
    assert!(ev.exact_signature(&e_chg_pct, &ev.evaluate(&e_chg_pct)).contains("700/3..700/3"));

    // 2. `Share` at exact 0% (allowed) and 100% (allowed) and negative part (blocked); `DerivedOp::ShareOf` at 0% (allowed) and negative (blocked).
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(0)),
            claim: Some(Claim::Share { part: q_at("score", 1), whole: q_at("score", 3), is: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(100)),
            claim: Some(Claim::Share { part: q_at("score", 3), whole: q_at("score", 3), is: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(0)),
            claim: Some(Claim::Share { part: q_at("score", 2), whole: q_at("score", 3), is: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::Unproven
    );
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(0)),
            claim: Some(Claim::Value { of: q_at("der_share", 1), is: None, text: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(0)),
            claim: Some(Claim::Value { of: q_at("der_share", 2), is: None, text: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::Unproven
    );
    // `combine_derived` preserves underlying `Found::Nothing(why)` reason.
    let r_der_miss = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(0)),
        claim: Some(Claim::Value { of: q_at("der_share", 99), is: None, text: None }),
        ..Default::default()
    });
    assert!(r_der_miss.reasons.iter().any(|r| r.contains("no row") && r.contains("{\"id\":99}")));

    // 3. `AffineRat` proves `rnd1(1) == rnd1(1)` identically, while comparing distinct cells `rnd1(1)` ([9.95, 10.05]) against exact `score(3)` (10, same `p25` period) at decimals 2 remains `Unproven` (kills `s.decimals != d` mutant).
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Compare { left: q_at("rnd1", 1), right: q_at("rnd1", 1), is: Relation::Equal, decimals: Some(2) }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Compare {
                left: q_at("rnd1", 1),
                right: q_at("score", 3),
                is: Relation::Equal,
                decimals: Some(2)
            }),
            ..Default::default()
        })
        .verdict,
        Verdict::Unproven
    );

    // 4. `keep_top`: clear `bottom 2` cut (scores -5, 0, 10 -> bottom 2 is -5 & 0, mean -2.5), and exact `all.len() == n` after subset.
    let mut q_bot2 = Quantity {
        summary: Some(Summary::Mean),
        scalar: Scalar { measure: "score".into(), only: None },
        at: None,
        over: Some("u3".into()),
        scope: None,
        except: vec![],
        subset: vec![],
        top: Some(Top { n: 2, bottom: true, by: Scalar { measure: "score".into(), only: None } }),
    };
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(-2.5)),
            decimals: Some(1),
            claim: Some(Claim::Value { of: q_bot2.clone(), is: None, text: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );
    q_bot2.subset = vec![Condition::Measured(Measured {
        scalar: Scalar { measure: "score".into(), only: None },
        bounds: Bounds { gte: Some(Operand::Number(Num(0.0))), ..Default::default() },
        decimals: None,
        is: None,
        among: None,
        tied: false,
        against: None,
    })];
    // subset leaves exactly 2 entities (0 and 10) for bottom 2 -> mean 5.0!
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Number,
            value: Some(json!(5.0)),
            decimals: Some(1),
            claim: Some(Claim::Value { of: q_bot2, is: None, text: None }),
            ..Default::default()
        })
        .verdict,
        Verdict::True
    );

    // 5. `on_value` named conditions (`is`, `among`, `tied` on 1-way, 2-way, 3-way) + `Claim::Value` Names evidence & mismatch.
    let set3 = Set { over: "u3".into(), scope: None, except: vec![], subset: vec![] };
    // `is "Alice"` matches ONLY id 1 (1-way), NOT id 2 (2-way tie) or id 3 (3-way tie).
    let r_is_one = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(1)),
        claim: Some(Claim::Count {
            set: set3.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "winner".into(), only: None },
                bounds: Bounds::default(),
                decimals: None,
                is: Some(OneOrMore::One("Alice".into())),
                among: None,
                against: None,
                tied: false,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_is_one.verdict, Verdict::True);
    // `tied: true` matches id 2 (len 2) and id 3 (len 3), NOT id 1 (len 1) -> count == 2.
    let r_tied = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(2)),
        claim: Some(Claim::Count {
            set: set3.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "winner".into(), only: None },
                bounds: Bounds::default(),
                decimals: None,
                is: None,
                among: Some("Bob".into()),
                against: None,
                tied: true,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_tied.verdict, Verdict::True);
    // Single winner `Value` has empty evidence (no "a tie"); wrong single name is False.
    let r_win1 = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Value { of: q_at("winner", 1), is: None, text: Some(OneOrMore::One("Alice".into())) }),
        ..Default::default()
    });
    assert_eq!(r_win1.verdict, Verdict::True);
    assert!(r_win1.evidence.is_empty());
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Value { of: q_at("winner", 1), is: None, text: Some(OneOrMore::One("Bob".into())) }),
            ..Default::default()
        })
        .verdict,
        Verdict::False
    );

    // 6. `Difference` evidence ("the two are equal" vs "the second side is the larger"), `larger == None` with `False` bounds stays False,
    //    and `Movement` (`Rise`) when falling with loose bound -> False!
    let r_eq_diff = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(5)),
        claim: Some(Claim::Difference { left: q_at("score", 3), right: q_at("score", 3), less: false, unit: None, is: None }),
        ..Default::default()
    });
    assert!(r_eq_diff.evidence.iter().any(|s| s == "the two are equal"));
    let r_less_diff = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(5)),
        claim: Some(Claim::Difference { left: q_at("score", 1), right: q_at("score", 3), less: false, unit: None, is: None }),
        ..Default::default()
    });
    assert!(r_less_diff.evidence.iter().any(|s| s == "the second side is the larger"));
    // Overlapping `rnd1` id 2 [10.05, 10.15] minus id 1 [9.95, 10.05] is [0.0, 0.2] (`larger == None`), bound `>= 50` is False -> stays False!
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Difference {
                left: q_at("rnd1", 2),
                right: q_at("rnd1", 1),
                less: false,
                unit: None,
                is: Some(Bounds { gte: Some(Operand::Number(Num(50.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .verdict,
        Verdict::False
    );
    // Movement Rise on 2024 (0) -> 2025 (-5) fell, even with `is: lte 100` -> MUST be False!
    let mv_fell = Movement {
        direction: Direction::Rise,
        scalar: Scalar { measure: "s_val".into(), only: None },
        from: [("year".into(), json!(2024))].into_iter().collect(),
        to: [("year".into(), json!(2025))].into_iter().collect(),
    };
    assert_eq!(
        ev.evaluate(&Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Movement {
                movement: mv_fell,
                unit: MoveUnit::Units,
                is: Some(Bounds { lte: Some(Operand::Number(Num(100.0))), ..Default::default() })
            }),
            ..Default::default()
        })
        .verdict,
        Verdict::False
    );

    // 7. `near_cut` exact guards: `equals` must NOT trigger; `gte` with `Number` triggers for `49.96%` (name fallback "1") and NOT `50.0%`; `decimals: Some(1)` must NOT trigger.
    let r_nc_eq = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(1)),
        claim: Some(Claim::Count {
            set: set3.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "pct".into(), only: None },
                bounds: Bounds { equals: Some(Operand::Number(Num(50.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert!(!r_nc_eq.evidence.iter().any(|s| s.contains("at the cut")));
    let r_nc_gte = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(2)),
        claim: Some(Claim::Count {
            set: set3.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "pct".into(), only: None },
                bounds: Bounds { gte: Some(Operand::Number(Num(50.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert!(r_nc_gte.evidence.iter().any(|s| s == "at the cut: 1 (49.96%)"));
    // `yes` (2) > `no` (1) -> evidence has "missing 1" (and NOT "they are ...").
    assert!(r_nc_gte.evidence.iter().any(|s| s == "missing 1"));
    assert!(!r_nc_gte.evidence.iter().any(|s| s.starts_with("they are ")));
    // `decimals: Some(1)` disables `near_cut`.
    let r_nc_dec = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(3)),
        claim: Some(Claim::Count {
            set: set3.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "pct".into(), only: None },
                bounds: Bounds { gte: Some(Operand::Number(Num(50.0))), ..Default::default() },
                decimals: Some(1),
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert!(!r_nc_dec.evidence.iter().any(|s| s.contains("at the cut")));

    // 8. `list` exact boundary 12 vs 13 items, `Condition::Not` false branch, `Only` with lacking entity, `except` removing lacking before `where`.
    let r12 = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(0)),
        claim: Some(Claim::Count {
            set: Set { over: "u12".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Not {
                not: Box::new(Condition::Measured(Measured {
                    scalar: Scalar { measure: "v12".into(), only: None },
                    bounds: Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                    against: None,
                })),
            }],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert_eq!(r12.verdict, Verdict::True);
    let r12_none = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::None {
            set: Set { over: "u12".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "v12".into(), only: None },
                bounds: Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
        }),
        ..Default::default()
    });
    assert!(!r12_none.evidence[0].contains("more"));
    let r13_none = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::None {
            set: Set { over: "u13".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "v13".into(), only: None },
                bounds: Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
        }),
        ..Default::default()
    });
    assert!(r13_none.evidence[0].contains("and 1 more"));

    // `Only` with lacking entity id=4 -> must NOT say "not in the universe".
    let r_only_lack = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Only {
            set: Set { over: "u".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "score".into(), only: None },
                bounds: Bounds { gte: Some(Operand::Number(Num(10.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
            who: vec![json!(3), json!(4)],
        }),
        ..Default::default()
    });
    assert_eq!(r_only_lack.verdict, Verdict::Unproven);
    assert!(!r_only_lack.evidence.iter().any(|s| s.contains("not in the universe")));

    // `except` excluding lacking entity id=4 allows `where` filter to run cleanly.
    let r_exc_where = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(1)),
        claim: Some(Claim::Count {
            set: Set {
                over: "u".into(),
                scope: None,
                except: vec![json!(4)],
                subset: vec![Condition::Measured(Measured {
                    scalar: Scalar { measure: "score".into(), only: None },
                    bounds: Bounds { gte: Some(Operand::Number(Num(0.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                    against: None,
                })],
            },
            conditions: vec![Condition::Measured(Measured {
                scalar: Scalar { measure: "score".into(), only: None },
                bounds: Bounds { gt: Some(Operand::Number(Num(5.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
                against: None,
            })],
            unit: None,
            is: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_exc_where.verdict, Verdict::True);

    // 9. `rank`: total with lacking (`of 4`), sorting of `better` for Highest vs Lowest, `wrong_tie` when at != position has no wrong_tie reason.
    let r_rk_total = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Rank {
            set: Set { over: "u".into(), scope: None, except: vec![], subset: vec![] },
            by: By::Value(Scalar { measure: "score".into(), only: None }),
            order: Order::Highest,
            who: json!(2),
            position: 3,
            ties: vec![],
            decimals: None,
        }),
        ..Default::default()
    });
    assert!(r_rk_total.result.contains("of 4"));
    let r_rk_hi = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Rank {
            set: set3.clone(),
            by: By::Value(Scalar { measure: "score".into(), only: None }),
            order: Order::Highest,
            who: json!(2),
            position: 3,
            ties: vec![],
            decimals: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_rk_hi.evidence[0], "before it: C (10), 1 (0)");
    let r_rk_lo = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Rank {
            set: set3.clone(),
            by: By::Value(Scalar { measure: "score".into(), only: None }),
            order: Order::Lowest,
            who: json!(3),
            position: 3,
            ties: vec![],
            decimals: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_rk_lo.evidence[0], "before it: B (-5), 1 (0)");
    let r_rk_wrong_pos = ev.evaluate(&Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Rank {
            set: set3,
            by: By::Value(Scalar { measure: "score".into(), only: None }),
            order: Order::Highest,
            who: json!(2),
            position: 1,
            ties: vec![json!(1)],
            decimals: None,
        }),
        ..Default::default()
    });
    assert_eq!(r_rk_wrong_pos.verdict, Verdict::False);
    assert!(r_rk_wrong_pos.reasons.is_empty());

    // 10. `summary` quantiles on 4 values [10, 20, 30, 40]: p25=17.5, p50=25, p100=40; and `value_of` partial empty reason.
    for (p, want) in [(25.0, 17.5), (50.0, 25.0), (100.0, 40.0)] {
        let q_p = Quantity {
            summary: Some(Summary::Percentile(Num(p))),
            scalar: Scalar { measure: "v4".into(), only: None },
            at: None,
            over: Some("u4".into()),
            scope: None,
            except: vec![],
            subset: vec![],
            top: None,
        };
        assert_eq!(
            ev.evaluate(&Entry {
                kind: Kind::Number,
                value: Some(json!(want)),
                decimals: Some(1),
                claim: Some(Claim::Value { of: q_p, is: None, text: None }),
                ..Default::default()
            })
            .verdict,
            Verdict::True
        );
    }
    let r_part_empty = ev.evaluate(&Entry {
        kind: Kind::Number,
        value: Some(json!(0)),
        claim: Some(Claim::Value { of: q_at("part_m", 99), is: None, text: None }),
        ..Default::default()
    });
    assert!(r_part_empty.reasons.iter().any(|s| s.contains("the row is not in the extract")));
}
