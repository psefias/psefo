//! Regression tests covering systemic soundness, security, overflow, and DoS fixes.
use indexmap::IndexMap;
use psefo::{
    Evaluator, MemoryRows, Row, Verdict, book,
    model::*,
    parse, rules,
    value::{Exact, Interval, Rat},
};
use serde_json::{Value, json};
use std::collections::HashMap;

fn rows_from(entries: &[(&str, Vec<Value>)]) -> MemoryRows {
    let mut map: HashMap<String, Vec<Row>> = HashMap::new();
    for (name, vals) in entries {
        let rows = vals.iter().map(|v| v.as_object().unwrap().clone()).collect();
        map.insert((*name).to_owned(), rows);
    }
    MemoryRows(map)
}

#[test]
fn p0_1_exact_claim_on_prerounded_column_is_unproven() {
    let src = r#"
period y2026
  covers 2026
  name en "2026"

universe cities
  from "t"
  key id
  label city
  size 2
  name en "cities"

measure rate
  from "t"
  value rate
  unit "%"
  base "all"
  during y2026
  rounded 1
  name en "rate"

claim exact_check
  rate of "Alfa" in cities
  is 10.0% exact

claim rounded_check
  rate of "Alfa" in cities
  is 10.0%
"#;
    let rows =
        rows_from(&[("t", vec![json!({"id": 1, "city": "Alfa", "rate": 10.0}), json!({"id": 2, "city": "Beta", "rate": 20.0})])]);
    let p = parse(src, &Vocabulary::default(), Some(&rows));
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let v = p.document.vocabulary();
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);

    // Exact claim against a pre-rounded 1-decimal column [9.95, 10.05] MUST be Unproven!
    assert_eq!(ev.evaluate(&entries["exact_check"]).verdict, Verdict::Unproven);
    // 1-decimal claim matching stored rounding precision (1 == 1) is True!
    assert_eq!(ev.evaluate(&entries["rounded_check"]).verdict, Verdict::True);
}

#[test]
fn p0_2_lacking_entity_in_rank_and_only_is_unproven_not_false() {
    let src = r#"
period y2026
  covers 2026
  name en "2026"

universe cities
  from "t"
  key id
  label city
  size 3
  lacks 3 "Gama" because "missing from snapshot"
  name en "cities"

measure score
  from "t"
  value score
  unit "points"
  during y2026
  name en "score"

claim rank_lacking
  id 3 is 1st highest
  of 3 cities
  by score
  without_ties

claim only_lacking
  only "Alfa", id 3 of 3 cities
  have score >= 50
"#;
    let rows =
        rows_from(&[("t", vec![json!({"id": 1, "city": "Alfa", "score": 80}), json!({"id": 2, "city": "Beta", "score": 20})])]);
    let p = parse(src, &Vocabulary::default(), Some(&rows));
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let v = p.document.vocabulary();
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);

    assert_eq!(ev.evaluate(&entries["rank_lacking"]).verdict, Verdict::Unproven);
    assert_eq!(ev.evaluate(&entries["only_lacking"]).verdict, Verdict::Unproven);
}

#[test]
fn p0_3_direction_enforced_on_previous_and_compare_movements() {
    let src = r#"
period y2026
  covers 2026
  name en "2026"

universe years
  from "t"
  key year
  size 3
  name en "years"

measure pop
  from "t"
  value pop
  unit "people"
  during each year
  name en "pop"

claim wrong_dir_previous
  2 of 3 years
  have fall in pop from the previous year >= -50

claim wrong_dir_compare
  fall in pop from year 2024 to year 2025
  is lower_than
  rise in pop from year 2025 to year 2026
"#;
    // Population RISES every year (100 -> 120 -> 150), so `fall in pop` is NEVER true!
    let rows = rows_from(&[(
        "t",
        vec![json!({"year": 2024, "pop": 100}), json!({"year": 2025, "pop": 120}), json!({"year": 2026, "pop": 150})],
    )]);
    let p = parse(src, &Vocabulary::default(), Some(&rows));
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let v = p.document.vocabulary();
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);

    // Direction::Fall failed for 2025 & 2026, so count cannot be 2 (0 yes, 1 unproven at 2024 -> [0,1] != 2 -> False).
    assert_eq!(ev.evaluate(&entries["wrong_dir_previous"]).verdict, Verdict::False);
    // Left side declares `fall` when pop actually rose -> False!
    assert_eq!(ev.evaluate(&entries["wrong_dir_compare"]).verdict, Verdict::False);
}

#[test]
fn p0_4_rolling_window_preserves_universe_and_caps_width() {
    let src = r#"
period y2026
  covers 2026
  name en "2026"

universe cities
  from "t"
  key id
  label city
  size 2
  name en "cities"

measure sales
  from "t"
  sum sales
  unit "USD"
  during each year
  name en "sales"

measure sales_2y
  is sales over 2 year / sales
  unit "x"
  name en "2y ratio"

claim ratio_over_cities
  sales_2y for year 2025 of all cities
  is 3
"#;
    // City 1: 2024=20, 2025=10. City 2: 2024=40, 2025=20.
    // Over 2 cities at 2025: 2y sum = (20+40)+(10+20) = 90; 2025 sum = 30 -> 90/30 = 3!
    let rows = rows_from(&[(
        "t",
        vec![
            json!({"id": 1, "city": "Alfa", "year": 2024, "sales": 20}),
            json!({"id": 1, "city": "Alfa", "year": 2025, "sales": 10}),
            json!({"id": 2, "city": "Beta", "year": 2024, "sales": 40}),
            json!({"id": 2, "city": "Beta", "year": 2025, "sales": 20}),
        ],
    )]);
    let p = parse(src, &Vocabulary::default(), Some(&rows));
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let v = p.document.vocabulary();
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);
    assert_eq!(ev.evaluate(&entries["ratio_over_cities"]).verdict, Verdict::True);

    // Huge rolling window rejected at parse time with E401 (no DoS).
    let dos = r#"
measure base
  from "t"
  value v
  unit "x"
  during each year
  name en "base"

measure huge
  is base over 999999999 year - base
  unit "x"
  name en "huge"
"#;
    let dp = parse(dos, &Vocabulary::default(), None);
    assert!(dp.problems.iter().any(|prob| prob.code == "E401"), "{:?}", dp.problems);
}

#[test]
fn p0_5_overflow_infinity_cycles_and_indeterminate_interval_arithmetic() {
    // 1. Indeterminate infinity subtraction widens upper bound to +inf (sound enclosure!)
    let pos_unbounded = Interval { lo: Exact::Fin(Rat::zero()), hi: Exact::PosInf };
    let diff = pos_unbounded.minus(&pos_unbounded);
    assert_eq!(diff.lo, Exact::NegInf);
    assert_eq!(diff.hi, Exact::PosInf);

    // 2. Universe::expected range i64::MIN..=i64::MAX does not panic
    let u = Universe {
        data: "t".into(),
        joins: vec![],
        only: None,
        key: "k".into(),
        kinds: vec![],
        label: None,
        size: 10,
        sizes: IndexMap::new(),
        key_in: IndexMap::new(),
        lacks: vec![],
        name: IndexMap::new(),
    };
    let mut f = IndexMap::new();
    f.insert("k".into(), json!({"from": i64::MIN, "to": i64::MAX}));
    assert_eq!(u.expected(Some(&f)), None); // u64::MAX + 1 overflows cleanly to None

    // 3. Cyclic Condition::Term caught by rules (E209) without stack overflow
    let mut v = Vocabulary::default();
    v.universes.insert("u".into(), u);
    v.terms.insert(
        "loop_a".into(),
        Term {
            conditions: vec![Condition::Term { term: "loop_b".into() }],
            computed_in: None,
            wording: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.terms.insert(
        "loop_b".into(),
        Term {
            conditions: vec![Condition::Term { term: "loop_a".into() }],
            computed_in: None,
            wording: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    let entry: Entry = serde_json::from_value(json!({
        "kind": "fact",
        "claim": {
            "op": "every",
            "over": "u",
            "where": [{ "term": "loop_a" }]
        }
    }))
    .unwrap();
    let diags = rules::diagnose(&v, &IndexMap::new(), &entry);
    assert!(diags.iter().any(|d| d.code == "E209"), "{diags:?}");

    // 4. Parser rejects non-finite f64 literal (`1e500`)
    let non_finite = "period y\n  covers 2026\n  name en \"y\"\nmeasure m\n  from \"t\"\n  value v\n  unit \"x\"\n  during y\n  name en \"m\"\nclaim c\n  m at id 1\n  is 1e500\n";
    let np = parse(non_finite, &Vocabulary::default(), None);
    assert!(!np.problems.is_empty());
}

#[test]
fn p1_numeric_period_order_keep_top_bounds_and_timestamp_validation() {
    // Numeric period 9 < 10 must NOT fail E202 (previously failed lexicographically "9" >= "10")!
    let src = r#"
measure score
  from "t"
  value score
  unit "points"
  during each month
  name en "score"

claim rise_9_to_10
  rise in score from month 9 to month 10
  is 5
"#;
    let rows = rows_from(&[("t", vec![json!({"month": 9, "score": 10}), json!({"month": 10, "score": 15})])]);
    let p = parse(src, &Vocabulary::default(), Some(&rows));
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let v = p.document.vocabulary();
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);
    assert_eq!(ev.evaluate(&entries["rise_9_to_10"]).verdict, Verdict::True);

    // keep_top when filtered subset has fewer than n entities returns Unproven (not partial True)
    let top_src = r#"
period y2026
  covers 2026
  name en "2026"

universe cities
  from "t"
  key id
  label city
  size 3
  name en "cities"

measure score
  from "t"
  sum score
  unit "points"
  during y2026
  name en "score"

claim top_two_of_one
  score of top 2 cities where score >= 80 by score
  is 90
"#;
    let top_rows = rows_from(&[(
        "t",
        vec![
            json!({"id": 1, "city": "A", "score": 90}),
            json!({"id": 2, "city": "B", "score": 10}),
            json!({"id": 3, "city": "C", "score": 5}),
        ],
    )]);
    let tp = parse(top_src, &Vocabulary::default(), Some(&top_rows));
    assert!(tp.problems.is_empty(), "{:?}", tp.problems);
    let tv = tp.document.vocabulary();
    let tentries = tp.document.entries();
    let tev = Evaluator::new(&tv, &tentries, &top_rows);
    assert_eq!(tev.evaluate(&tentries["top_two_of_one"]).verdict, Verdict::Unproven);

    // book::record rejects invalid --at timestamps cleanly
    let b = book::book(vec![("a.psefo".into(), top_src.into())], Some(&top_rows), false).unwrap();
    struct DummyFrozen(MemoryRows);
    impl psefo::Rows for DummyFrozen {
        fn rows(&self, data: &str) -> &[Row] {
            self.0.rows(data)
        }
    }
    impl book::Frozen for DummyFrozen {
        fn sha(&self, _data: &str) -> Option<String> {
            Some("0".repeat(64))
        }
    }
    let df = DummyFrozen(top_rows);
    assert!(book::record(&b, &df, "not-a-timestamp").is_err());
    assert!(book::record(&b, &df, "2026-02-30T00:00:00Z").is_err());
    assert!(book::record(&b, &df, "2026-12-18T12:00:00Z").is_ok());
}
