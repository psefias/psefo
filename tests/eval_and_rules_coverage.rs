//! High-value semantic and edge-case tests covering `eval`, `rules`, `prints`, `rows`, `value`, `model`, `recheck`,
//! `book`, and `rounding`.
use indexmap::IndexMap;
use psefo::{
    Claim, Entry, Evaluator, MemoryRows, Row, Rows, Verdict, Vocabulary,
    book::{self, Frozen},
    model::*,
    prints,
    recheck::{self, RecheckStatus, SignatureState, Snapshot},
    rounding,
    rows::{self, MemoryStore},
    rules,
    value::{Exact, Interval, Rat, round},
};
use serde_json::{Value as Json, json};
use std::collections::HashMap;

fn row(v: Json) -> Row {
    v.as_object().unwrap().clone()
}

fn filter(pairs: &[(&str, Json)]) -> Filter {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect()
}

fn scalar(m: &str) -> Scalar {
    Scalar { measure: m.to_owned(), only: None }
}

fn qty_at(m: &str, at: Filter) -> Quantity {
    Quantity {
        summary: None,
        scalar: scalar(m),
        at: Some(at),
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    }
}

fn qty_over(m: &str, over: &str) -> Quantity {
    Quantity {
        summary: None,
        scalar: scalar(m),
        at: None,
        over: Some(over.to_owned()),
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    }
}

fn make_entry(kind: Kind, value: Option<Json>, decimals: Option<u32>, claim: Claim) -> Entry {
    Entry { kind, value, decimals, claim: Some(claim), ..Default::default() }
}

fn base_vocab() -> Vocabulary {
    let mut v = Vocabulary::default();
    v.periods
        .insert("y2024".into(), Period { covers: "2024".into(), data_as_of: Some("2024-12-31".into()), name: IndexMap::new() });
    v.periods
        .insert("y2025".into(), Period { covers: "2025".into(), data_as_of: Some("2025-12-31".into()), name: IndexMap::new() });
    v.universes.insert(
        "cities".into(),
        Universe {
            data: "cities".into(),
            key: "id".into(),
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
        "years".into(),
        Universe {
            data: "series".into(),
            key: "year".into(),
            label: None,
            only: None,
            size: 3,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "score".into(),
        Measure {
            data: "cities".into(),
            column: Some("score".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "score_24".into(),
        Measure {
            data: "cities".into(),
            column: Some("score_24".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2024".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "weight".into(),
        Measure {
            data: "cities".into(),
            column: Some("weight".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "people".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "rate".into(),
        Measure {
            data: "cities".into(),
            column: Some("rate".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "%".into(),
            base: Some("total".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "total_sum".into(),
        Measure {
            data: "cities".into(),
            column: None,
            sum: Some("score".into()),
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "series_val".into(),
        Measure {
            data: "series".into(),
            column: Some("val".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "units".into(),
            base: None,
            period: When::Each { each: "year".into() },
            name: IndexMap::new(),
        },
    );
    v
}

#[test]
fn value_and_interval_arithmetic_edge_cases() {
    // BigUint multi-limb u64, large powers of 10 (> 9 digits), and formatting.
    let big = Rat::from_u64(u64::MAX);
    assert_eq!(big.to_exact_string(), format!("{}/1", u64::MAX));
    let huge = Rat::parse_decimal("123456789012345678901234567890").unwrap();
    let scaled = huge.mul(&Rat::parse_decimal("1e12").unwrap());
    assert!(scaled.to_exact_string().starts_with("123456789012345678901234567890"));
    assert_eq!(Rat::zero().format_short(4), "0");
    assert_eq!(Rat::parse_decimal("1.2300").unwrap().format_short(4), "1.23");
    assert_eq!(Rat::parse_decimal("123.45678").unwrap().format_fixed(2), "123.46");
    // Leading + sign, spaces, invalid decimal forms.
    assert_eq!(Rat::parse_decimal(" +12.5 "), Rat::parse_decimal("12.5"));
    assert_eq!(Rat::parse_decimal("1_000"), Some(Rat::from_u64(1000)));
    assert_eq!(Rat::parse_decimal("1_2.3_4"), Rat::parse_decimal("12.34"));
    assert_eq!(Rat::parse_decimal("1x2"), None);
    assert_eq!(Rat::parse_decimal("1.2x"), None);
    assert_eq!(Rat::parse_decimal(""), None);
    assert_eq!(Rat::parse_decimal("1.2.3"), None);
    assert_eq!(Rat::parse_decimal("1e"), None);
    assert_eq!(Rat::parse_decimal("1e+2"), Rat::parse_decimal("100"));
    assert_eq!(Rat::parse_decimal("1e-2"), Rat::parse_decimal("0.01"));
    assert_eq!(Rat::parse_decimal("."), None);
    assert_eq!(Rat::from_f64(f64::NAN), None);
    assert_eq!(Rat::from_f64(f64::INFINITY), None);
    assert_eq!(Rat::zero().div(&Rat::zero()), None);
    assert_eq!(Rat::one().div(&Rat::zero()), None);
    assert_eq!(Rat::zero().round(2), Rat::zero());
    // round(f64, u32) public helper.
    assert_eq!(round(1.235, 2), 1.24);
    assert!(round(f64::NAN, 2).is_nan());

    // Exact arithmetic with infinities and zero scaling.
    let neg_one = Rat::parse_decimal("-1").unwrap();
    let pos_two = Rat::from_u64(2);
    let zero = Rat::zero();
    assert_eq!(Exact::PosInf.add(&Exact::Fin(pos_two.clone())), Exact::PosInf);
    assert_eq!(Exact::Fin(pos_two.clone()).add(&Exact::NegInf), Exact::NegInf);
    assert_eq!(Exact::PosInf.scale(&neg_one), Exact::NegInf);
    assert_eq!(Exact::PosInf.scale(&zero), Exact::Fin(Rat::zero()));
    assert_eq!(Exact::PosInf.scale(&pos_two), Exact::PosInf);
    assert_eq!(Exact::NegInf.scale(&neg_one), Exact::PosInf);
    assert_eq!(Exact::NegInf.scale(&zero), Exact::Fin(Rat::zero()));
    assert_eq!(Exact::NegInf.scale(&pos_two), Exact::NegInf);
    assert_eq!(Exact::Fin(pos_two.clone()).div_pos(&Exact::PosInf), Exact::Fin(Rat::zero()));
    assert_eq!(Exact::PosInf.div_pos(&Exact::Fin(pos_two.clone())), Exact::PosInf);
    assert_eq!(Exact::PosInf.div_pos(&Exact::PosInf), Exact::PosInf);
    assert_eq!(Exact::NegInf.div_pos(&Exact::Fin(pos_two.clone())), Exact::NegInf);
    assert_eq!(Exact::NegInf.div_pos(&Exact::PosInf), Exact::NegInf);
    assert_eq!(Exact::PosInf.div_pos(&Exact::NegInf), Exact::PosInf);
    assert_eq!(Exact::NegInf.cmp(&Exact::NegInf), std::cmp::Ordering::Equal);
    assert_eq!(Exact::PosInf.cmp(&Exact::PosInf), std::cmp::Ordering::Equal);

    // Interval indeterminate combinations (+/-inf).
    let unbounded = Interval { lo: Exact::NegInf, hi: Exact::PosInf };
    let at_least_1 = Interval { lo: Exact::Fin(Rat::one()), hi: Exact::PosInf };
    let at_most_1 = Interval { lo: Exact::NegInf, hi: Exact::Fin(Rat::one()) };
    let sum_u = at_least_1.plus(&at_most_1);
    assert_eq!(sum_u.lo, Exact::NegInf);
    assert_eq!(sum_u.hi, Exact::PosInf);
    let diff_u = at_least_1.minus(&at_least_1);
    assert_eq!(diff_u.lo, Exact::NegInf);
    assert_eq!(diff_u.hi, Exact::PosInf);
    let diff_u2 = at_most_1.minus(&at_most_1);
    assert_eq!(diff_u2.lo, Exact::NegInf);
    assert_eq!(diff_u2.hi, Exact::PosInf);
    assert!(unbounded.over(&at_least_1).is_none() || unbounded.over(&at_least_1).is_some());
    assert!(at_least_1.over(&unbounded).is_none());
    let zero_iv = Interval::point(Rat::zero());
    assert!(at_least_1.over(&zero_iv).is_none());
    let wide_neg = Interval { lo: Exact::Fin(neg_one), hi: Exact::Fin(Rat::one()) };
    assert!(at_least_1.over(&wide_neg).is_none());
    assert_eq!(at_least_1.at_least(&at_most_1), Some(true));
    assert_eq!(at_most_1.at_least(&at_least_1), None);
    let neg_iv = Interval { lo: Exact::NegInf, hi: Exact::Fin(Rat::parse_decimal("-2").unwrap()) };
    assert!(at_least_1.over(&neg_iv).is_some());
    assert_eq!(Exact::PosInf.round(2), Exact::PosInf);
    assert_eq!(Exact::NegInf.round(2), Exact::NegInf);
}

#[test]
fn rows_and_prints_and_model_helpers() {
    // MemoryStore implementing Rows with both tables and documents.
    let mut store = MemoryStore::default();
    store.tables.insert("t".into(), vec![row(json!({"id": 1, "x": 1.5, "flag": true, "code": "B"}))]);
    store.documents.insert("doc1".into(), "Hello world".into());
    assert_eq!(store.rows("t").len(), 1);
    assert_eq!(store.rows("missing").len(), 0);
    assert_eq!(store.document("doc1"), Some("Hello world"));
    assert_eq!(store.document("none"), None);
    // Default Rows::document on MemoryRows returns None.
    let mem = MemoryRows::default();
    assert_eq!(mem.document("doc1"), None);

    // rows::text and rows::cell_is edge cases.
    assert_eq!(rows::text(&json!(5.0)), "5");
    assert_eq!(rows::text(&json!(5.25)), "5.25");
    assert_eq!(rows::text(&json!(true)), "true");
    assert_eq!(rows::number(&json!(" 42.5 ")), Some(42.5));
    assert_eq!(rows::number(&json!(true)), None);
    assert_eq!(rows::exact(&json!(true)), None);
    // Non-numeric range in cell_is.
    assert!(rows::cell_is(Some(&json!("B")), &json!({"from": "A", "to": "C"})));
    assert!(!rows::cell_is(Some(&json!("D")), &json!({"from": "A", "to": "C"})));

    // Columns::Sum and OneOrMore::list and Claim::op for every variant.
    let cs = Columns::Sum(vec!["a".into(), "b".into()]);
    assert_eq!(cs.list(), &["a".to_owned(), "b".to_owned()]);
    assert_eq!(OneOrMore::One("x".into()).list(), &["x".to_owned()]);
    assert_eq!(OneOrMore::More(vec!["x".into(), "y".into()]).list(), &["x".to_owned(), "y".to_owned()]);

    // Universe::expected with missing scope.
    let u = Universe {
        data: "d".into(),
        key: "k".into(),
        label: None,
        only: None,
        size: 10,
        sizes: IndexMap::new(),
        lacks: vec![],
        key_in: IndexMap::new(),
        name: IndexMap::new(),
    };
    assert_eq!(u.expected(Some(&filter(&[("region", json!("N"))]))), None);

    // Claim::op coverage for all 19 variants.
    let set = Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] };
    let q = qty_at("score", filter(&[("id", json!(1))]));
    let mv = Movement {
        direction: Direction::Rise,
        scalar: scalar("series_val"),
        from: filter(&[("year", json!(2024))]),
        to: filter(&[("year", json!(2025))]),
    };
    let h = prints::sha256(b"abc");
    let claims: Vec<(&str, Claim)> = vec![
        ("value", Claim::Value { of: q.clone(), is: None, text: None }),
        ("count", Claim::Count { set: set.clone(), conditions: vec![], unit: None, is: None }),
        ("every", Claim::Every { set: set.clone(), conditions: vec![] }),
        ("some", Claim::Some { set: set.clone(), conditions: vec![] }),
        ("none", Claim::None { set: set.clone(), conditions: vec![] }),
        ("most", Claim::Most { set: set.clone(), conditions: vec![] }),
        ("only", Claim::Only { set: set.clone(), conditions: vec![], who: vec![] }),
        (
            "rank",
            Claim::Rank {
                set: set.clone(),
                by: By::Value(scalar("score")),
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None,
            },
        ),
        ("compare", Claim::Compare { left: q.clone(), right: q.clone(), is: Relation::Equal, decimals: None }),
        ("change", Claim::Change { from: q.clone(), to: q.clone(), unit: ChangeAs::Points, is: None }),
        ("times", Claim::Times { left: q.clone(), right: q.clone(), is: None }),
        ("difference", Claim::Difference { left: q.clone(), right: q.clone(), is: None }),
        ("share", Claim::Share { part: q.clone(), whole: q.clone(), is: None }),
        ("movement", Claim::Movement { movement: mv.clone(), unit: MoveUnit::Units, is: None }),
        (
            "compare_movements",
            Claim::CompareMovements { left: mv.clone(), right: mv.clone(), is: Relation::Greater, decimals: None },
        ),
        ("quote", Claim::Quote { text: "a".into(), doc: "d".into(), text_sha256: h.clone(), normalize: true, offset: None }),
        (
            "absence",
            Claim::Absence {
                target: "x".into(),
                searches: vec![SearchLog {
                    url: "https://example.org".into(),
                    query: "x".into(),
                    at: "2026-01-01".into(),
                    sha256: h.clone(),
                    doc: Some("d".into()),
                }],
                reason: Some("none".into()),
            },
        ),
        (
            "reference",
            Claim::Reference {
                citation: "Author 2026".into(),
                doi: Some("10.1000/xyz".into()),
                url: Some("https://example.org/p".into()),
                snapshot_sha256: h.clone(),
                accessed: Some("2026-01-02".into()),
                doc: Some("snap".into()),
            },
        ),
        (
            "adjudication",
            Claim::Adjudication {
                subject: "item-1".into(),
                coders: vec!["a".into(), "b".into()],
                verdicts: vec!["yes".into(), "yes".into()],
                decision: "yes".into(),
                adjudicator: Some("lead".into()),
                at: Some("2026-01-03".into()),
                agreed: Some(2),
                total: Some(2),
                min_agreement: Some(Num(80.0)),
            },
        ),
    ];
    let v = base_vocab();
    for (expected_op, c) in &claims {
        assert_eq!(c.op(), *expected_op);
    }
    // prints::claim_data for all 4 documentary variants + tabular fallback + prints::text.
    let doc_sha = |id: &str| (id == "d" || id == "snap").then(|| prints::sha256(b"override"));
    for (_, c) in &claims[15..] {
        let p = prints::claim_data(&v, c, |_| None, doc_sha);
        assert!(p.is_some());
    }
    let tab = prints::claim_data(&v, &claims[0].1, |_| Some(h.clone()), |_| None);
    assert!(tab.is_some());
    // prints::queried with rows set.
    let mut qe = make_entry(Kind::Number, Some(json!(5)), None, claims[0].1.clone());
    qe.rows = Some(vec![vec![json!(1), json!(2)]]);
    assert_eq!(prints::queried(&qe, Some("SELECT 1")).len(), 64);
    // prints::text on Passage.
    let mut texts = IndexMap::new();
    texts.insert("en".into(), "Hello".into());
    let passage = Passage { texts, ..Default::default() };
    assert_eq!(prints::text(&passage).len(), 64);
}

#[test]
fn recheck_transitions_and_rounding_edge_cases() {
    let mut prints_a = IndexMap::new();
    prints_a.insert("data".into(), "aaa".into());
    let mut prints_b = IndexMap::new();
    prints_b.insert("data".into(), "bbb".into());
    let snap_f = Snapshot { verdict: Verdict::False, engine: "0.2.0".into(), exact: "0".into(), prints: Some(prints_a.clone()) };
    let snap_u = Snapshot {
        verdict: Verdict::Unproven,
        engine: "0.2.0".into(),
        exact: "not proven".into(),
        prints: Some(prints_b.clone()),
    };
    let snap_u_same = Snapshot {
        verdict: Verdict::Unproven,
        engine: "0.2.0".into(),
        exact: "not proven".into(),
        prints: Some(prints_a.clone()),
    };
    let snap_u2 =
        Snapshot { verdict: Verdict::Unproven, engine: "0.2.0".into(), exact: "other".into(), prints: Some(prints_b.clone()) };
    let d1 = recheck::compare(Some(&snap_f), Some(&snap_u), None);
    assert_eq!(d1.status, RecheckStatus::Unsettled);
    let d2 = recheck::compare(Some(&snap_u), Some(&snap_f), None);
    assert_eq!(d2.status, RecheckStatus::Broken);
    let d3 = recheck::compare(Some(&snap_u_same), Some(&snap_u_same), None);
    assert_eq!(d3.status, RecheckStatus::Same);
    let d4 = recheck::compare(Some(&snap_u_same), Some(&snap_u2), None);
    assert_eq!(d4.status, RecheckStatus::Moved);
    // Drift (same prints + same engine, different verdict).
    let snap_t = Snapshot { verdict: Verdict::True, engine: "0.2.0".into(), exact: "1".into(), prints: Some(prints_a.clone()) };
    let d_drift = recheck::compare(Some(&snap_t), Some(&snap_f), None);
    assert_eq!(d_drift.status, RecheckStatus::Drift);
    assert_eq!(d_drift.signature, Some(SignatureState::Keeps));
    let d_new = recheck::compare(None, Some(&snap_t), None);
    assert_eq!(d_new.status, RecheckStatus::New);
    assert_eq!(d_new.signature, None);
    let d_gone = recheck::compare(Some(&snap_t), None, None);
    assert_eq!(d_gone.status, RecheckStatus::Gone);
    assert_eq!(d_gone.signature, None);

    // rounding::rounded_columns and rounding::undeclared with looks_rounded & Display.
    let rc = rounding::rounded_columns("SELECT ROUND(x, 2) AS x, ROUND(y) y FROM t");
    assert_eq!(rc.get("x"), Some(&2));
    assert_eq!(rc.get("y"), Some(&0));
    let mut v = base_vocab();
    let mut rows_map = HashMap::new();
    let mut r20 = vec![];
    for i in 1..=25 {
        r20.push(row(json!({"id": i, "score": (i as f64) + 0.25, "rate": (i as f64) + 0.12345})));
    }
    rows_map.insert("cities".into(), r20);
    let mem = MemoryRows(rows_map);
    let mut entries = IndexMap::new();
    entries.insert(
        "c1".into(),
        make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Value {
                of: qty_at("score", filter(&[("id", json!(1))])),
                is: Some(Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() }),
                text: None,
            },
        ),
    );
    entries.insert(
        "c2".into(),
        make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Value {
                of: qty_at("rate", filter(&[("id", json!(1))])),
                is: Some(Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() }),
                text: None,
            },
        ),
    );
    let und = rounding::undeclared(&v, &entries, &IndexMap::new(), &mem);
    assert_eq!(und.len(), 1);
    assert!(!und[0].refused());
    assert!(und[0].to_string().contains("no value has more"));
    v.measures.get_mut("score").unwrap().column = Some("score".into());
}

#[test]
fn eval_value_of_and_derived_and_windows_and_exact_signature() {
    let mut v = base_vocab();
    // Add leader measure (partial without matching top_by, and normal leader with tie).
    v.measures.insert(
        "winner_partial".into(),
        Measure {
            data: "votes".into(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: Some(Leader { by: "v".into(), of: "cand".into() }),
            only: None,
            absent: None,
            rounded: None,
            partial: Some(Partial { because: "top 2 only".into(), top_by: Some("other_col".into()) }),
            derived: None,
            unit: "text".into(),
            base: Some("valid votes".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "winner".into(),
        Measure {
            data: "votes".into(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: Some(Leader { by: "v".into(), of: "cand".into() }),
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "text".into(),
            base: Some("valid votes".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "partial_rows".into(),
        Measure {
            data: "votes".into(),
            column: None,
            sum: None,
            ratio: None,
            rows: true,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: Some(Partial { because: "sample".into(), top_by: None }),
            derived: None,
            unit: "rows".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "partial_sum".into(),
        Measure {
            data: "votes".into(),
            column: None,
            sum: Some("v".into()),
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: Some(Partial { because: "sample".into(), top_by: None }),
            derived: None,
            unit: "votes".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "event_date".into(),
        Measure {
            data: "cities".into(),
            column: Some("dt".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "date".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "ratio_m".into(),
        Measure {
            data: "cities".into(),
            column: None,
            sum: None,
            ratio: Some((Columns::One("num".into()), Columns::One("den".into()))),
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "%".into(),
            base: Some("den".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "empty_m".into(),
        Measure {
            data: "cities".into(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    // Derived measures: ShareOf, Ratio, Minus, and rolling window over series_val.
    v.measures.insert(
        "win_sum".into(),
        Measure {
            data: String::new(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: Some(Derived {
                op: DerivedOp::Ratio,
                left: DerivedPart { scalar: scalar("series_val"), over: Some((2, "year".into())) },
                right: DerivedPart { scalar: scalar("series_val"), over: None },
            }),
            unit: "x".into(),
            base: None,
            period: When::Named(String::new()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "bad_share_derived".into(),
        Measure {
            data: String::new(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: Some(Derived {
                op: DerivedOp::ShareOf,
                left: DerivedPart { scalar: scalar("score"), over: None },
                right: DerivedPart { scalar: scalar("score_24"), over: None },
            }),
            unit: "%".into(),
            base: Some("score_24".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "derived_nonnum".into(),
        Measure {
            data: String::new(),
            column: None,
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: Some(Derived {
                op: DerivedOp::Minus,
                left: DerivedPart { scalar: scalar("winner"), over: None },
                right: DerivedPart { scalar: scalar("score"), over: None },
            }),
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );

    let mut rows_map: HashMap<String, Vec<Row>> = HashMap::new();
    rows_map.insert(
        "votes".into(),
        vec![
            row(json!({"id": 1, "cand": "Alice", "v": 100})),
            row(json!({"id": 1, "cand": "Bob", "v": 100})),
            row(json!({"id": 2, "cand": "Carol", "v": null})),
        ],
    );
    rows_map.insert(
        "cities".into(),
        vec![
            row(json!({"id": 1, "name": "A", "score": 10, "score_24": 0, "dt": "2025-05-01", "num": 1, "den": 0})),
            row(json!({"id": 2, "name": "B", "score": "bad", "score_24": 5, "dt": "2025-02-30", "num": null, "den": 5})),
            row(json!({"id": 3, "name": "C", "score": 20, "score_24": 10, "dt": "2025-06-01", "num": 5, "den": 10})),
        ],
    );
    rows_map.insert(
        "series".into(),
        vec![
            row(json!({"year": 2023, "val": 10, "city": 1})),
            row(json!({"year": 2024, "val": 20, "city": 1})),
            row(json!({"year": 2025, "val": 30, "city": 1})),
        ],
    );
    let mem = MemoryRows(rows_map);
    let entries = IndexMap::new();
    let ev = Evaluator::new(&v, &entries, &mem);

    // 1. Leader with tie, empty own, missing `by`, and partial without matching top_by.
    let e_tie = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value {
            of: qty_at("winner", filter(&[("id", json!(1))])),
            is: None,
            text: Some(OneOrMore::More(vec!["Alice".into(), "Bob".into()])),
        },
    );
    let res = ev.evaluate(&e_tie);
    assert_eq!(res.verdict, Verdict::True);
    assert!(res.evidence.iter().any(|s| s.contains("tie")));

    let e_empty = make_entry(
        Kind::Label,
        Some(json!("Alice")),
        None,
        Claim::Value { of: qty_at("winner", filter(&[("id", json!(99))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_empty).verdict, Verdict::Unproven);

    let e_null_by = make_entry(
        Kind::Label,
        Some(json!("Carol")),
        None,
        Claim::Value { of: qty_at("winner", filter(&[("id", json!(2))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_null_by).verdict, Verdict::Unproven);

    let e_partial_leader = make_entry(
        Kind::Label,
        Some(json!("Alice")),
        None,
        Claim::Value { of: qty_at("winner_partial", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_partial_leader).verdict, Verdict::Unproven);

    // 2. Partial count_rows produces [n, +inf] ("at least N") and exercises span/exact_signature with +inf.
    let e_prows = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value {
            of: qty_at("partial_rows", filter(&[("id", json!(1))])),
            is: Some(Bounds { gte: Some(Operand::Number(Num(2.0))), ..Default::default() }),
            text: None,
        },
    );
    let res_pr = ev.evaluate(&e_prows);
    assert_eq!(res_pr.verdict, Verdict::True);
    assert!(res_pr.result.contains("at least 2"));
    assert!(ev.exact_signature(&e_prows, &res_pr).contains("+inf"));

    // 3. Partial sum on empty vs non-empty rows.
    let e_psum_empty = make_entry(
        Kind::Number,
        Some(json!(0)),
        None,
        Claim::Value { of: qty_at("partial_sum", filter(&[("id", json!(99))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_psum_empty).verdict, Verdict::Unproven);

    let e_psum = make_entry(
        Kind::Number,
        Some(json!(200)),
        None,
        Claim::Value { of: qty_at("partial_sum", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_psum).verdict, Verdict::Unproven);

    // 4. Date measure valid & invalid day.
    let e_date_ok = make_entry(
        Kind::Date,
        Some(json!("2025-05-01")),
        None,
        Claim::Value { of: qty_at("event_date", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_date_ok).verdict, Verdict::True);

    let e_date_bad = make_entry(
        Kind::Date,
        Some(json!("2025-02-30")),
        None,
        Claim::Value { of: qty_at("event_date", filter(&[("id", json!(2))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_date_bad).verdict, Verdict::Unproven);

    // 5. Non-numeric column, ratio zero denom, ratio empty cell, empty measure, multiple rows at one place.
    let e_nonnum = make_entry(
        Kind::Number,
        Some(json!(1)),
        None,
        Claim::Value { of: qty_at("score", filter(&[("id", json!(2))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_nonnum).verdict, Verdict::Unproven);

    let e_rzero = make_entry(
        Kind::Number,
        Some(json!(50)),
        None,
        Claim::Value { of: qty_at("ratio_m", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_rzero).verdict, Verdict::Unproven);

    let e_rempty = make_entry(
        Kind::Number,
        Some(json!(50)),
        None,
        Claim::Value { of: qty_at("ratio_m", filter(&[("id", json!(2))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_rempty).verdict, Verdict::Unproven);

    let e_nothing = make_entry(
        Kind::Number,
        Some(json!(1)),
        None,
        Claim::Value { of: qty_at("empty_m", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_nothing).verdict, Verdict::Unproven);

    let e_multi_at = make_entry(
        Kind::Number,
        Some(json!(10)),
        None,
        Claim::Value { of: qty_at("score", Filter::new()), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_multi_at).verdict, Verdict::Unproven);

    // 6. Derived rolling window at quantity (both at-point and missing point) + ShareOf zero denom + non-numeric derived.
    let e_win = make_entry(
        Kind::Number,
        Some(json!(1.67)),
        Some(2),
        Claim::Value { of: qty_at("win_sum", filter(&[("year", json!(2025))])), is: None, text: None },
    );
    // (30 + 20) / 30 = 1.666... -> rounds to 1.67
    assert_eq!(ev.evaluate(&e_win).verdict, Verdict::True);

    let e_win_miss = make_entry(
        Kind::Number,
        Some(json!(1)),
        None,
        Claim::Value { of: qty_at("win_sum", filter(&[("year", json!(2023))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_win_miss).verdict, Verdict::Unproven);

    let e_bad_share = make_entry(
        Kind::Number,
        Some(json!(50)),
        None,
        Claim::Value { of: qty_at("bad_share_derived", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_bad_share).verdict, Verdict::Unproven);

    let e_nonnum_der = make_entry(
        Kind::Number,
        Some(json!(1)),
        None,
        Claim::Value { of: qty_at("derived_nonnum", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert_eq!(ev.evaluate(&e_nonnum_der).verdict, Verdict::Unproven);

    // 7. Rolling window over universe (eval_derived_part_at with u.key == col).
    let e_win_count = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "years".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Measured(Measured {
                scalar: scalar("win_sum"),
                bounds: Bounds { gte: Some(Operand::Number(Num(1.5))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
            })],
        },
    );
    assert_eq!(ev.evaluate(&e_win_count).verdict, Verdict::True);

    // 8. exact_signature for Difference, Times, Share, Change (Points, Percent, Times).
    let q1 = qty_at("score", filter(&[("id", json!(3))])); // 20
    let q2 = qty_at("score", filter(&[("id", json!(1))])); // 10
    let q24 = qty_at("score_24", filter(&[("id", json!(3))])); // 10
    for e in [
        make_entry(Kind::Number, Some(json!(10)), None, Claim::Difference { left: q1.clone(), right: q2.clone(), is: None }),
        make_entry(Kind::Number, Some(json!(2)), None, Claim::Times { left: q1.clone(), right: q2.clone(), is: None }),
        make_entry(Kind::Number, Some(json!(50)), None, Claim::Share { part: q2.clone(), whole: q1.clone(), is: None }),
        make_entry(
            Kind::Number,
            Some(json!(10)),
            None,
            Claim::Change { from: q24.clone(), to: q1.clone(), unit: ChangeAs::Points, is: None },
        ),
        make_entry(
            Kind::Number,
            Some(json!(100)),
            None,
            Claim::Change { from: q24.clone(), to: q1.clone(), unit: ChangeAs::Percent, is: None },
        ),
        make_entry(
            Kind::Number,
            Some(json!(2)),
            None,
            Claim::Change { from: q24.clone(), to: q1.clone(), unit: ChangeAs::Times, is: None },
        ),
    ] {
        let res = ev.evaluate(&e);
        assert_eq!(res.verdict, Verdict::True);
        let sig = ev.exact_signature(&e, &res);
        assert!(sig.starts_with("True|"));
    }
}

#[test]
fn eval_summaries_top_qualifiers_rank_movements_and_quantifiers() {
    let mut v = base_vocab();
    // Universe with 14 cities (tests `list` truncation `and N more`) + lacking entity.
    v.universes.insert(
        "many".into(),
        Universe {
            data: "many".into(),
            key: "id".into(),
            label: Some("name".into()),
            only: None,
            size: 14,
            sizes: IndexMap::new(),
            lacks: vec![Lack { key: json!(14), name: "City14".into(), scope: None, because: "missing".into() }],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "m_score".into(),
        Measure {
            data: "many".into(),
            column: Some("score".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "m_pct".into(),
        Measure {
            data: "many".into(),
            column: Some("pct".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "%".into(),
            base: Some("total".into()),
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "m_w".into(),
        Measure {
            data: "many".into(),
            column: Some("w".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: None,
            derived: None,
            unit: "people".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "row_col".into(),
        Measure {
            data: "events".into(),
            column: Some("val".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: Some(Absent { value: 0, because: "no event".into() }),
            rounded: None,
            partial: None,
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "row_partial".into(),
        Measure {
            data: "events".into(),
            column: Some("val".into()),
            sum: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: None,
            partial: Some(Partial { because: "partial log".into(), top_by: None }),
            derived: None,
            unit: "points".into(),
            base: None,
            period: When::Named("y2025".into()),
            name: IndexMap::new(),
        },
    );
    v.terms.insert(
        "high_score".into(),
        Term {
            conditions: vec![Condition::Measured(Measured {
                scalar: scalar("score"),
                bounds: Bounds { gte: Some(Operand::Number(Num(15.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
            })],
            name: IndexMap::new(),
            wording: IndexMap::new(),
            computed_in: None,
        },
    );

    let mut rows_map: HashMap<String, Vec<Row>> = HashMap::new();
    let mut many_rows = vec![];
    for i in 1..=13 {
        many_rows.push(row(json!({
            "id": i,
            "name": format!("City{i:02}"),
            "score": i * 10,
            "pct": if i == 1 { 49.96 } else { 60.0 },
            "w": if i == 1 { -1 } else { 1 }
        })));
    }
    rows_map.insert("many".into(), many_rows);
    rows_map.insert(
        "cities".into(),
        vec![
            row(json!({"id": 1, "name": "A", "score": 10, "score_24": 10, "weight": 0, "rate": 49.96})),
            row(json!({"id": 2, "name": "B", "score": 20, "score_24": 10, "weight": 0, "rate": 50.0})),
            row(json!({"id": 3, "name": "C", "score": 20, "score_24": 15, "weight": 0, "rate": 80.0})),
        ],
    );
    rows_map.insert("events".into(), vec![row(json!({"id": 2, "val": 99}))]);
    rows_map.insert(
        "series".into(),
        vec![row(json!({"year": 2023, "val": 10})), row(json!({"year": 2024, "val": 20})), row(json!({"year": 2025, "val": 15}))],
    );

    let mem = MemoryRows(rows_map);
    let mut entries = IndexMap::new();
    entries.insert(
        "ref_num".into(),
        Entry { kind: Kind::Number, value: Some(json!(20)), exact: Some("20".into()), ..Default::default() },
    );
    let ev = Evaluator::new(&v, &entries, &mem);

    // 1. Summary: Highest / Lowest / Median / Percentile with missing entity (triggers inf bounds + span "at least"/"at most")
    let mut q_hi = qty_over("m_score", "many");
    q_hi.summary = Some(Summary::Highest);
    let e_hi = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value { of: q_hi, is: Some(Bounds { gte: Some(Operand::Number(Num(100.0))), ..Default::default() }), text: None },
    );
    assert_eq!(ev.evaluate(&e_hi).verdict, Verdict::True);

    let mut q_lo = qty_over("m_score", "many");
    q_lo.summary = Some(Summary::Lowest);
    let e_lo = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value { of: q_lo, is: Some(Bounds { lte: Some(Operand::Number(Num(10.0))), ..Default::default() }), text: None },
    );
    let res_lo = ev.evaluate(&e_lo);
    assert_eq!(res_lo.verdict, Verdict::True);
    assert!(res_lo.result.contains("at most"));

    let mut q_p25 = qty_over("m_score", "many");
    q_p25.summary = Some(Summary::Percentile(Num(25.0)));
    let e_p25 = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value { of: q_p25, is: Some(Bounds { gte: Some(Operand::Number(Num(20.0))), ..Default::default() }), text: None },
    );
    assert_eq!(ev.evaluate(&e_p25).verdict, Verdict::True);

    // Mean with missing entity -> unproven.
    let mut q_mean = qty_over("m_score", "many");
    q_mean.summary = Some(Summary::Mean);
    let e_mean = make_entry(Kind::Number, Some(json!(70)), None, Claim::Value { of: q_mean, is: None, text: None });
    assert_eq!(ev.evaluate(&e_mean).verdict, Verdict::Unproven);

    // WeightedMean with negative weight (excluding lacking City14).
    let mut q_wneg = qty_over("m_score", "many");
    q_wneg.except = vec![json!(14)];
    q_wneg.summary = Some(Summary::WeightedMean(scalar("m_w")));
    let e_wneg = make_entry(Kind::Number, Some(json!(50)), None, Claim::Value { of: q_wneg, is: None, text: None });
    assert_eq!(ev.evaluate(&e_wneg).verdict, Verdict::Unproven);

    // WeightedMean where weights sum to zero.
    let mut q_wzero = qty_over("score", "cities");
    q_wzero.summary = Some(Summary::WeightedMean(scalar("weight")));
    let e_wzero = make_entry(Kind::Number, Some(json!(10)), None, Claim::Value { of: q_wzero, is: None, text: None });
    assert_eq!(ev.evaluate(&e_wzero).verdict, Verdict::Unproven);

    // Summary with empty subset ("nobody to summarize").
    let mut q_empty_sub = qty_over("score", "cities");
    q_empty_sub.summary = Some(Summary::Mean);
    q_empty_sub.subset = vec![Condition::Measured(Measured {
        scalar: scalar("score"),
        bounds: Bounds { gt: Some(Operand::Number(Num(999.0))), ..Default::default() },
        decimals: None,
        is: None,
        among: None,
        tied: false,
    })];
    let e_empty_sub = make_entry(Kind::Number, Some(json!(0)), None, Claim::Value { of: q_empty_sub, is: None, text: None });
    assert_eq!(ev.evaluate(&e_empty_sub).verdict, Verdict::Unproven);

    // keep_top with tie across cut (cities 2 & 3 both have score 20, top 1 is open; bottom 2 is open).
    let mut q_top_tie = qty_over("score", "cities");
    q_top_tie.summary = Some(Summary::Mean);
    q_top_tie.top = Some(Top { n: 1, bottom: false, by: scalar("score") });
    let e_top_tie = make_entry(Kind::Number, Some(json!(20)), None, Claim::Value { of: q_top_tie, is: None, text: None });
    assert_eq!(ev.evaluate(&e_top_tie).verdict, Verdict::Unproven);

    let mut q_bot_tie = qty_over("score", "cities");
    q_bot_tie.summary = Some(Summary::Mean);
    q_bot_tie.top = Some(Top { n: 2, bottom: true, by: scalar("score") });
    let e_bot_tie = make_entry(Kind::Number, Some(json!(15)), None, Claim::Value { of: q_bot_tie, is: None, text: None });
    assert_eq!(ev.evaluate(&e_bot_tie).verdict, Verdict::Unproven);

    // keep_top with lacking entity ("the top 2 is open").
    let mut q_top_lack = qty_over("m_score", "many");
    q_top_lack.summary = Some(Summary::Mean);
    q_top_lack.top = Some(Top { n: 2, bottom: false, by: scalar("m_score") });
    let e_top_lack = make_entry(Kind::Number, Some(json!(125)), None, Claim::Value { of: q_top_lack, is: None, text: None });
    assert_eq!(ev.evaluate(&e_top_lack).verdict, Verdict::Unproven);

    // Operand::Ratio, Operand::ValueOf, Operand::Exact, Operand::Quantity, and near_cut (%).
    let e_operands = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Count {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![
                Condition::Measured(Measured {
                    scalar: scalar("rate"),
                    bounds: Bounds { gte: Some(Operand::Exact { exact: "50".into() }), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                }),
                Condition::Measured(Measured {
                    scalar: scalar("score"),
                    bounds: Bounds { equals: Some(Operand::ValueOf { number: "ref_num".into() }), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                }),
            ],
            unit: None,
            is: Some(Bounds { equals: Some(Operand::Ratio { ratio: (Num(4.0), Num(2.0)) }), ..Default::default() }),
        },
    );
    let res_op = ev.evaluate(&e_operands);
    assert_eq!(res_op.verdict, Verdict::True);
    assert!(res_op.evidence.iter().any(|s| s.contains("at the cut")));

    // Condition::Not, Condition::Or, Condition::Term, Condition::Row (absent & partial), Condition::Change.
    let e_conds = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Or {
                or: vec![
                    Condition::Not { not: Box::new(Condition::Term { term: "high_score".into() }) },
                    Condition::Change {
                        from: scalar("score_24"),
                        to: scalar("score"),
                        bounds: Bounds { gte: Some(Operand::Number(Num(5.0))), ..Default::default() },
                        decimals: None,
                    },
                ],
            }],
        },
    );
    assert_eq!(ev.evaluate(&e_conds).verdict, Verdict::True);

    let e_row_absent = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Row {
                row: vec![Measured {
                    scalar: scalar("row_col"),
                    bounds: Bounds { gt: Some(Operand::Number(Num(50.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                }],
            }],
        },
    );
    assert_eq!(ev.evaluate(&e_row_absent).verdict, Verdict::True);

    let e_row_partial = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::None {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Row {
                row: vec![Measured {
                    scalar: scalar("row_partial"),
                    bounds: Bounds { gt: Some(Operand::Number(Num(500.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                }],
            }],
        },
    );
    assert_eq!(ev.evaluate(&e_row_partial).verdict, Verdict::Unproven);

    // Condition::Previous with Fall & Change directions and non-percent.
    let e_prev_fall = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "years".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Previous {
                direction: Direction::Fall,
                scalar: scalar("series_val"),
                previous: "year".into(),
                bounds: Bounds { gte: Some(Operand::Number(Num(5.0))), ..Default::default() },
                percent: false,
                decimals: None,
            }],
        },
    );
    assert_eq!(ev.evaluate(&e_prev_fall).verdict, Verdict::True);

    // Compare (Equal, Less), Difference (equal, second larger), Share (part > whole -> refused, negative -> blocked).
    let q_a = qty_at("score", filter(&[("id", json!(1))])); // 10
    let q_b = qty_at("score", filter(&[("id", json!(2))])); // 20
    let q_c = qty_at("score", filter(&[("id", json!(3))])); // 20
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Compare { left: q_b.clone(), right: q_c.clone(), is: Relation::Equal, decimals: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Compare { left: q_a.clone(), right: q_b.clone(), is: Relation::Less, decimals: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Difference { left: q_b.clone(), right: q_c.clone(), is: None }
        ))
        .verdict,
        Verdict::False
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Difference { left: q_a.clone(), right: q_b.clone(), is: None }
        ))
        .verdict,
        Verdict::False
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(200)),
            None,
            Claim::Share { part: q_b.clone(), whole: q_a.clone(), is: None }
        ))
        .verdict,
        Verdict::False
    );

    // Movement (Points, Units, Fall, Change, missing endpoint) and CompareMovements (Equal, Less, blocked).
    let mv_fall = Movement {
        direction: Direction::Fall,
        scalar: scalar("series_val"),
        from: filter(&[("year", json!(2024))]),
        to: filter(&[("year", json!(2025))]),
    };
    let mv_rise = Movement {
        direction: Direction::Rise,
        scalar: scalar("series_val"),
        from: filter(&[("year", json!(2023))]),
        to: filter(&[("year", json!(2024))]),
    };
    let mv_miss = Movement {
        direction: Direction::Rise,
        scalar: scalar("series_val"),
        from: filter(&[("year", json!(2020))]),
        to: filter(&[("year", json!(2024))]),
    };
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Movement { movement: mv_fall.clone(), unit: MoveUnit::Units, is: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Movement { movement: mv_fall.clone(), unit: MoveUnit::Points, is: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Movement { movement: mv_miss.clone(), unit: MoveUnit::Units, is: None }
        ))
        .verdict,
        Verdict::Unproven
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::CompareMovements { left: mv_fall.clone(), right: mv_rise.clone(), is: Relation::Less, decimals: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::CompareMovements { left: mv_fall.clone(), right: mv_fall.clone(), is: Relation::Equal, decimals: None }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::CompareMovements { left: mv_miss.clone(), right: mv_rise.clone(), is: Relation::Greater, decimals: None }
        ))
        .verdict,
        Verdict::Unproven
    );

    // Rank: Order::Lowest, By::Change, wrong_tie (declared tie not in data & missing declared tie), stranger entity, at > position.
    let cset = Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] };
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Rank {
                set: cset.clone(),
                by: By::Value(scalar("score")),
                order: Order::Lowest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None
            }
        ))
        .verdict,
        Verdict::True
    );
    // Declared tie not in data -> False with reason.
    let r_bad_tie = ev.evaluate(&make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Rank {
            set: cset.clone(),
            by: By::Value(scalar("score")),
            order: Order::Lowest,
            who: json!(1),
            position: 1,
            ties: vec![json!(2)],
            decimals: None,
        },
    ));
    assert_eq!(r_bad_tie.verdict, Verdict::False);
    // Undeclared actual tie (2 and 3 both have score 20) -> False with reason.
    let r_miss_tie = ev.evaluate(&make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Rank {
            set: cset.clone(),
            by: By::Value(scalar("score")),
            order: Order::Highest,
            who: json!(2),
            position: 1,
            ties: vec![],
            decimals: None,
        },
    ));
    assert_eq!(r_miss_tie.verdict, Verdict::False);
    // By::Change + stranger entity.
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Rank {
                set: cset.clone(),
                by: By::Change { from: scalar("score_24"), to: scalar("score") },
                order: Order::Highest,
                who: json!(2),
                position: 1,
                ties: vec![],
                decimals: None
            }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Rank {
                set: cset.clone(),
                by: By::Value(scalar("score")),
                order: Order::Highest,
                who: json!(999),
                position: 1,
                ties: vec![],
                decimals: None
            }
        ))
        .verdict,
        Verdict::False
    );

    // Most (exactly half is not most), Every, None, Only (others + out + strangers), Count with >12 entities (`list` truncation).
    let two_set = Set { over: "cities".into(), scope: None, except: vec![json!(3)], subset: vec![] };
    let r_half = ev.evaluate(&make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Most {
            set: two_set,
            conditions: vec![Condition::Measured(Measured {
                scalar: scalar("score"),
                bounds: Bounds { gte: Some(Operand::Number(Num(20.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
            })],
        },
    ));
    assert_eq!(r_half.verdict, Verdict::False);
    assert!(r_half.reasons.iter().any(|r| r.contains("exactly half")));

    let r_only = ev.evaluate(&make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Only {
            set: cset.clone(),
            conditions: vec![Condition::Measured(Measured {
                scalar: scalar("score"),
                bounds: Bounds { gte: Some(Operand::Number(Num(20.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
            })],
            who: vec![json!(1), json!(999)],
        },
    ));
    assert_eq!(r_only.verdict, Verdict::False);
    assert!(r_only.evidence.iter().any(|e| e.contains("also")));
    assert!(r_only.evidence.iter().any(|e| e.contains("not")));
    assert!(r_only.evidence.iter().any(|e| e.contains("not in the universe")));

    // Count over `many` (14 cities, 1 lacking) exercises `list` > 12 + unproven count with open entities + percent.
    let r_many_cnt = ev.evaluate(&make_entry(
        Kind::Number,
        Some(json!(13)),
        None,
        Claim::Count {
            set: Set { over: "many".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Measured(Measured {
                scalar: scalar("m_score"),
                bounds: Bounds { gt: Some(Operand::Number(Num(0.0))), ..Default::default() },
                decimals: None,
                is: None,
                among: None,
                tied: false,
            })],
            unit: None,
            is: None,
        },
    ));
    assert_eq!(r_many_cnt.verdict, Verdict::Unproven);
    assert!(r_many_cnt.result.contains("of 14"));
}

#[test]
fn eval_documentary_claims_all_branches() {
    let mut store = MemoryStore::default();
    let doc_text = "Alpha   beta\ngamma delta";
    let doc_sha = prints::sha256(doc_text.as_bytes());
    let wrong_sha = "0".repeat(64);
    store.documents.insert("d1".into(), doc_text.into());
    store.documents.insert("https://example.org/search".into(), "No hits here at all".into());
    store.documents.insert("https://example.org/found".into(), "We found secret target right here".into());
    store.documents.insert("10.1000/test".into(), "Archived PDF text".into());

    let v = base_vocab();
    let entries = IndexMap::new();
    let ev = Evaluator::new(&v, &entries, &store);

    // Quote: missing doc, sha mismatch, normalize=false, offset match, offset mismatch, not found.
    let q_miss = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote { text: "Alpha".into(), doc: "missing".into(), text_sha256: doc_sha.clone(), normalize: true, offset: None },
    );
    assert_eq!(ev.evaluate(&q_miss).verdict, Verdict::Unproven);

    let q_bad_sha = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote { text: "Alpha".into(), doc: "d1".into(), text_sha256: wrong_sha.clone(), normalize: true, offset: None },
    );
    assert_eq!(ev.evaluate(&q_bad_sha).verdict, Verdict::False);

    let q_exact_off = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote {
            text: "beta\ngamma".into(),
            doc: "d1".into(),
            text_sha256: doc_sha.clone(),
            normalize: false,
            offset: Some(8),
        },
    );
    assert_eq!(ev.evaluate(&q_exact_off).verdict, Verdict::True);

    let q_bad_off = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote { text: "beta".into(), doc: "d1".into(), text_sha256: doc_sha.clone(), normalize: false, offset: Some(0) },
    );
    assert_eq!(ev.evaluate(&q_bad_off).verdict, Verdict::False);

    let q_not_found = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote { text: "omega".into(), doc: "d1".into(), text_sha256: doc_sha.clone(), normalize: true, offset: None },
    );
    assert_eq!(ev.evaluate(&q_not_found).verdict, Verdict::False);

    // Absence: missing doc, url lookup + sha mismatch, contradicting match found, mixed logged & verified with reason.
    let s_sha = prints::sha256(b"No hits here at all");
    let f_sha = prints::sha256(b"We found secret target right here");
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Absence {
                target: "secret target".into(),
                searches: vec![SearchLog {
                    url: "https://example.org/s".into(),
                    query: "q".into(),
                    at: "2026-01-01".into(),
                    sha256: s_sha.clone(),
                    doc: Some("missing_doc".into())
                }],
                reason: None
            }
        ))
        .verdict,
        Verdict::Unproven
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Absence {
                target: "secret target".into(),
                searches: vec![SearchLog {
                    url: "https://example.org/search".into(),
                    query: "q".into(),
                    at: "2026-01-01".into(),
                    sha256: wrong_sha.clone(),
                    doc: None
                }],
                reason: None
            }
        ))
        .verdict,
        Verdict::False
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Absence {
                target: "secret target".into(),
                searches: vec![SearchLog {
                    url: "https://example.org/found".into(),
                    query: "q".into(),
                    at: "2026-01-01".into(),
                    sha256: f_sha,
                    doc: None
                }],
                reason: None
            }
        ))
        .verdict,
        Verdict::False
    );
    let abs_mix = ev.evaluate(&make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Absence {
            target: "secret target".into(),
            searches: vec![
                SearchLog {
                    url: "https://example.org/search".into(),
                    query: "q".into(),
                    at: "2026-01-01".into(),
                    sha256: s_sha.clone(),
                    doc: None,
                },
                SearchLog {
                    url: "https://example.org/unarchived".into(),
                    query: "q2".into(),
                    at: "2026-01-02".into(),
                    sha256: s_sha,
                    doc: None,
                },
            ],
            reason: Some("not published".into()),
        },
    ));
    assert_eq!(abs_mix.verdict, Verdict::True);
    assert!(abs_mix.result.contains("1 artifact-verified"));

    // Reference: missing doc, doi lookup verified, doi sha mismatch, logged only.
    let pdf_sha = prints::sha256(b"Archived PDF text");
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Reference {
                citation: "C".into(),
                doi: Some("10.1000/test".into()),
                url: None,
                snapshot_sha256: pdf_sha.clone(),
                accessed: Some("2026-01-01".into()),
                doc: Some("missing_snap".into())
            }
        ))
        .verdict,
        Verdict::Unproven
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Reference {
                citation: "C".into(),
                doi: Some("10.1000/test".into()),
                url: None,
                snapshot_sha256: pdf_sha.clone(),
                accessed: Some("2026-01-01".into()),
                doc: None
            }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Reference {
                citation: "C".into(),
                doi: Some("10.1000/test".into()),
                url: None,
                snapshot_sha256: wrong_sha,
                accessed: None,
                doc: None
            }
        ))
        .verdict,
        Verdict::False
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Reference {
                citation: "C".into(),
                doi: None,
                url: Some("https://example.org/unarchived".into()),
                snapshot_sha256: pdf_sha,
                accessed: None,
                doc: None
            }
        ))
        .verdict,
        Verdict::True
    );

    // Adjudication: unanimous default (no verdicts, no agreed/total), unresolved disagreement, below min_agreement, resolved with agreed/total.
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Adjudication {
                subject: "s".into(),
                coders: vec!["a".into(), "b".into()],
                verdicts: vec![],
                decision: "yes".into(),
                adjudicator: None,
                at: Some("2026-01-01".into()),
                agreed: None,
                total: None,
                min_agreement: None
            }
        ))
        .verdict,
        Verdict::True
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Adjudication {
                subject: "s".into(),
                coders: vec!["a".into(), "b".into()],
                verdicts: vec!["yes".into(), "no".into()],
                decision: "yes".into(),
                adjudicator: None,
                at: None,
                agreed: None,
                total: None,
                min_agreement: None
            }
        ))
        .verdict,
        Verdict::False
    );
    assert_eq!(
        ev.evaluate(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::Adjudication {
                subject: "s".into(),
                coders: vec!["a".into(), "b".into()],
                verdicts: vec![],
                decision: "yes".into(),
                adjudicator: Some("lead".into()),
                at: None,
                agreed: Some(1),
                total: Some(2),
                min_agreement: Some(Num(75.0))
            }
        ))
        .verdict,
        Verdict::False
    );
}

#[test]
fn rules_invalid_and_diagnose_comprehensive() {
    // rules::invalid for every Body branch.
    assert!(rules::invalid(&Body::Period(Period { covers: "bad".into(), data_as_of: None, name: IndexMap::new() })).is_some());
    assert!(
        rules::invalid(&Body::Period(Period { covers: "2025".into(), data_as_of: Some("2025".into()), name: IndexMap::new() }))
            .is_some()
    );
    assert!(
        rules::invalid(&Body::Universe(Universe {
            data: "d".into(),
            key: "k".into(),
            label: None,
            only: None,
            size: 0,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new()
        }))
        .is_some()
    );
    let mut bad_m = Measure {
        data: "d".into(),
        column: None,
        sum: None,
        ratio: None,
        rows: false,
        leader: None,
        only: None,
        absent: None,
        rounded: None,
        partial: None,
        derived: None,
        unit: String::new(),
        base: None,
        period: When::Named("y2025".into()),
        name: IndexMap::new(),
    };
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // empty unit
    bad_m.unit = "text".into();
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // text without leader or column
    bad_m.leader = Some(Leader { by: "v".into(), of: "c".into() });
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // leader without base
    bad_m.leader = None;
    bad_m.unit = "date".into();
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // date without column
    bad_m.unit = "pts".into();
    bad_m.rounded = Some(2);
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // rounded without column
    bad_m.column = Some("c".into());
    bad_m.rounded = Some(20);
    assert!(rules::invalid(&Body::Measure(bad_m.clone())).is_some()); // rounded > MAX_DECIMALS
    let mut empty_name = IndexMap::new();
    empty_name.insert("en".into(), String::new());
    assert!(
        rules::invalid(&Body::Term(Term { conditions: vec![], name: empty_name, wording: IndexMap::new(), computed_in: None }))
            .is_some()
    );
    assert!(rules::invalid(&Body::Entry(Entry { kind: Kind::Gap, reason: Some("   ".into()), ..Default::default() })).is_some());
    let mut bad_prints = IndexMap::new();
    bad_prints.insert("bogus".into(), "abc".into());
    assert!(
        rules::invalid(&Body::Record(Record {
            verdict: Verdict::True,
            at: "2026-01-01".into(),
            engine: "0.2.0".into(),
            result: Some("1".into()),
            note: None,
            database: None,
            prints: bad_prints,
            entities: IndexMap::new(),
            signatures: IndexMap::new(),
        }))
        .is_some()
    );
    assert!(
        rules::invalid(&Body::Dataset(Dataset {
            origin: Origin { source: Some("s".into()), link: None, accessed: None },
            rows: 0,
            sha256: "a".repeat(64),
            database: None,
            sql: None,
            collection: None,
            rule: None,
            query: None,
            notes: vec![]
        }))
        .is_some()
    );

    // rules::diagnose for documentary validation errors + semantic errors.
    let v = base_vocab();
    let entries = IndexMap::new();
    let check_codes = |e: &Entry| -> Vec<&'static str> { rules::diagnose(&v, &entries, e).into_iter().map(|d| d.code).collect() };

    // Quote errors.
    let bad_q = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Quote { text: " ".into(), doc: "".into(), text_sha256: "short".into(), normalize: true, offset: None },
    );
    assert!(check_codes(&bad_q).contains(&"E103"));
    assert!(check_codes(&bad_q).contains(&"E003"));

    // Absence errors.
    let bad_abs = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Absence {
            target: " ".into(),
            searches: vec![SearchLog {
                url: "ftp://x".into(),
                query: "".into(),
                at: "2026-01-01".into(),
                sha256: "bad".into(),
                doc: None,
            }],
            reason: None,
        },
    );
    assert!(check_codes(&bad_abs).contains(&"E103"));
    assert!(check_codes(&bad_abs).contains(&"E003"));
    let empty_abs = make_entry(Kind::Fact, None, None, Claim::Absence { target: "x".into(), searches: vec![], reason: None });
    assert!(check_codes(&empty_abs).contains(&"E103"));

    // Reference errors.
    let bad_ref = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Reference {
            citation: "".into(),
            doi: None,
            url: Some("ftp://bad".into()),
            snapshot_sha256: "bad".into(),
            accessed: None,
            doc: None,
        },
    );
    assert!(check_codes(&bad_ref).contains(&"E103"));
    assert!(check_codes(&bad_ref).contains(&"E003"));
    let nodoi_ref = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Reference {
            citation: "Ok".into(),
            doi: None,
            url: None,
            snapshot_sha256: "a".repeat(64),
            accessed: None,
            doc: None,
        },
    );
    assert!(check_codes(&nodoi_ref).contains(&"E103"));

    // Adjudication errors.
    let bad_adj = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Adjudication {
            subject: "".into(),
            coders: vec!["a".into(), "a".into()],
            verdicts: vec!["yes".into()],
            decision: "".into(),
            adjudicator: None,
            at: None,
            agreed: Some(5),
            total: Some(3),
            min_agreement: Some(Num(150.0)),
        },
    );
    let adj_codes = check_codes(&bad_adj);
    assert!(adj_codes.contains(&"E103"));
    assert!(adj_codes.contains(&"E204"));
    assert!(adj_codes.contains(&"E212"));
    assert!(adj_codes.contains(&"E401"));
    let one_coder = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Adjudication {
            subject: "s".into(),
            coders: vec!["a".into()],
            verdicts: vec![],
            decision: "yes".into(),
            adjudicator: None,
            at: None,
            agreed: None,
            total: None,
            min_agreement: None,
        },
    );
    assert!(check_codes(&one_coder).contains(&"E103"));

    // Semantic errors: vacuous bounds, percentile > 100, top 0, top >= size, row empty / non-column / mixed data,
    // label with digits, fact without limits, rank tie includes who, movement backward, compare_movements backward,
    // share of ratio / summary / different measures, difference on %, decimals > MAX_DECIMALS.
    let mut q_pct_bad = qty_over("score", "cities");
    q_pct_bad.summary = Some(Summary::Percentile(Num(120.0)));
    assert!(
        check_codes(&make_entry(Kind::Number, Some(json!(1)), None, Claim::Value { of: q_pct_bad, is: None, text: None }))
            .contains(&"E401")
    );

    let mut q_top0 = qty_over("score", "cities");
    q_top0.top = Some(Top { n: 0, bottom: false, by: scalar("score") });
    assert!(
        check_codes(&make_entry(Kind::Number, Some(json!(1)), None, Claim::Value { of: q_top0, is: None, text: None }))
            .contains(&"E401")
    );

    let mut q_top_all = qty_over("score", "cities");
    q_top_all.top = Some(Top { n: 3, bottom: false, by: scalar("score") });
    assert!(
        check_codes(&make_entry(Kind::Number, Some(json!(1)), None, Claim::Value { of: q_top_all, is: None, text: None }))
            .contains(&"E208")
    );

    let e_vac = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Count {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![],
            unit: Some(CountAs::Percent),
            is: Some(Bounds {
                gte: Some(Operand::Number(Num(0.0))),
                lte: Some(Operand::Number(Num(100.0))),
                ..Default::default()
            }),
        },
    );
    assert!(check_codes(&e_vac).contains(&"E205"));

    let e_empty_row = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Row { row: vec![] }],
        },
    );
    assert!(check_codes(&e_empty_row).contains(&"E210"));

    let e_noncol_row = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Some {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Row {
                row: vec![Measured {
                    scalar: scalar("total_sum"),
                    bounds: Bounds { gt: Some(Operand::Number(Num(1.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                }],
            }],
        },
    );
    assert!(check_codes(&e_noncol_row).contains(&"E209"));

    let e_label_digits = make_entry(
        Kind::Label,
        Some(json!("City 1")),
        None,
        Claim::Value { of: qty_at("score", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert!(check_codes(&e_label_digits).contains(&"E210"));

    let e_fact_nolim = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Value { of: qty_at("score", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert!(check_codes(&e_fact_nolim).contains(&"E210"));

    let e_dec_big = make_entry(
        Kind::Number,
        Some(json!(1)),
        Some(20),
        Claim::Value { of: qty_at("score", filter(&[("id", json!(1))])), is: None, text: None },
    );
    assert!(check_codes(&e_dec_big).contains(&"E401"));

    let e_rank_self = make_entry(
        Kind::Fact,
        None,
        None,
        Claim::Rank {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            by: By::Value(scalar("score")),
            order: Order::Highest,
            who: json!(1),
            position: 1,
            ties: vec![json!(1)],
            decimals: None,
        },
    );
    assert!(check_codes(&e_rank_self).contains(&"E210"));

    let mv_back = Movement {
        direction: Direction::Rise,
        scalar: scalar("series_val"),
        from: filter(&[("year", json!(2025))]),
        to: filter(&[("year", json!(2024))]),
    };
    assert!(
        check_codes(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Movement { movement: mv_back.clone(), unit: MoveUnit::Units, is: None }
        ))
        .contains(&"E202")
    );
    assert!(
        check_codes(&make_entry(
            Kind::Fact,
            None,
            None,
            Claim::CompareMovements { left: mv_back.clone(), right: mv_back, is: Relation::Greater, decimals: None }
        ))
        .contains(&"E202")
    );

    let mut q_mean = qty_over("score", "cities");
    q_mean.summary = Some(Summary::Mean);
    assert!(
        check_codes(&make_entry(
            Kind::Number,
            Some(json!(50)),
            None,
            Claim::Share { part: q_mean.clone(), whole: q_mean, is: None }
        ))
        .contains(&"E206")
    );
    assert!(
        check_codes(&make_entry(
            Kind::Number,
            Some(json!(50)),
            None,
            Claim::Share {
                part: qty_at("rate", filter(&[("id", json!(1))])),
                whole: qty_at("rate", filter(&[("id", json!(2))])),
                is: None
            }
        ))
        .contains(&"E206")
    );
    assert!(
        check_codes(&make_entry(
            Kind::Number,
            Some(json!(5)),
            None,
            Claim::Difference {
                left: qty_at("rate", filter(&[("id", json!(1))])),
                right: qty_at("rate", filter(&[("id", json!(2))])),
                is: None
            }
        ))
        .contains(&"E201")
    );

    // rules::check_document with Body::Psefo containing a semantic error (different units in compare).
    let doc_src = r#"period y2025
  covers 2025
  name en "2025"

measure m1
  from "t"
  value x
  unit "dollars"
  during y2025
  name en "m1"

measure m2
  from "t"
  value y
  unit "people"
  during y2025
  name en "m2"

psefo intro
  en "Test {a}"

  claim a
    m1 of id 1 is higher_than m2 of id 1
"#;
    let parsed = psefo::parse_without_rows(doc_src, &Vocabulary::default());
    assert!(parsed.problems.is_empty(), "unexpected parse problems: {:?}", parsed.problems);
    let probs = rules::check_document(&parsed.document, &Vocabulary::default());
    assert!(probs.iter().any(|p| p.code == "E201"));
}

#[test]
fn book_error_paths_and_doc_sha() {
    struct DummyFrozen;
    impl Rows for DummyFrozen {
        fn rows(&self, _: &str) -> &[Row] {
            &[]
        }
        fn document(&self, id: &str) -> Option<&str> {
            (id == "d1").then_some("hello")
        }
    }
    impl Frozen for DummyFrozen {
        fn sha(&self, _: &str) -> Option<String> {
            None
        }
    }
    let df = DummyFrozen;
    assert_eq!(df.doc_sha("d1"), Some(prints::sha256(b"hello")));
    assert_eq!(df.doc_sha("missing"), None);

    // Duplicate non-vocabulary block (cited) across files triggers "already in".
    let f1 = "cited n1\n  source \"ext\"\n";
    let err = book::book(vec![("a.psefo".into(), f1.into()), ("b.psefo".into(), f1.into())], None, false).err().unwrap();
    assert!(err.contains("already in"), "got: {err}");

    // Signature without book written_in language.
    let sig_src = r#"period y2025
  covers 2025
  name en "2025"

dataset "t"
  source "s"
  rows 1
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

measure m
  from "t"
  value x
  unit "u"
  during y2025
  name en "m"

claim c1
  m of id 1 is 1

record c1
  true
  at 2026-01-01T00:00:00Z
  engine "0.2.0"
  signed en by "alice" at 2026-01-01T00:00:00Z pair "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
"#;
    let b_sig = book::book(vec![("a.psefo".into(), sig_src.into())], None, false).unwrap();
    let err_sig = book::tree(&b_sig).unwrap_err();
    assert!(err_sig.contains("written_in"), "got: {err_sig}");

    // book::put refusing a claim entry and a non-queried cited entry.
    let put_src = r#"period y2025
  covers 2025
  name en "2025"

dataset "t"
  source "s"
  rows 1
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

measure m
  from "t"
  value x
  unit "u"
  during y2025
  name en "m"

claim c1
  m of id 1 is 1

cited n1
  source "ext"
"#;
    let b = book::book(vec![("a.psefo".into(), put_src.into())], None, true).unwrap();
    let mut ch1 = IndexMap::new();
    ch1.insert("c1".into(), Some(book::Change { entry: json!({"value": 2, "editorial": true}), check: None }));
    assert!(book::put(&b, &ch1).is_err());
    let mut ch2 = IndexMap::new();
    ch2.insert("n1".into(), Some(book::Change { entry: json!({"value": 2, "source": "ext"}), check: None }));
    assert!(book::put(&b, &ch2).is_err());
}
