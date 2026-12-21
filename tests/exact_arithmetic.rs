//! Tests proving Psefo's arbitrary-precision exact rational arithmetic eliminates all IEEE-754 floating-point drift.
use psefo::{Evaluator, MemoryRows, Row, Verdict, Vocabulary, format, parse, value::Rat};
use serde_json::json;
use std::collections::HashMap;

fn eval_claim(vocab: &str, claim: &str, data: serde_json::Value) -> Verdict {
    let mut map: HashMap<String, Vec<Row>> = HashMap::new();
    for (k, v) in data.as_object().unwrap() {
        map.insert(k.clone(), v.as_array().unwrap().iter().map(|r| r.as_object().unwrap().clone()).collect());
    }
    let rows = MemoryRows(map);
    let vp = parse(vocab, &Vocabulary::default(), Some(&rows));
    assert_eq!(vp.problems, []);
    let v = vp.document.vocabulary();
    let cp = parse(claim, &v, Some(&rows));
    assert_eq!(cp.problems, [], "parse problems for:\n{claim}");
    let formatted = format(&cp.document, &v, Some(&rows));
    let reparsed = parse(&formatted, &v, Some(&rows));
    assert_eq!(reparsed.problems, [], "reparse problems for:\n{formatted}");
    let entries = cp.document.entries();
    let ev = Evaluator::new(&v, &entries, &rows);
    ev.evaluate(entries.values().next().unwrap()).verdict
}

#[test]
fn classic_ieee754_traps_are_exact() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe items
  from "ledger"
  key id
  size 2
  name en "items"

measure amount
  from "ledger"
  sum cents
  unit "USD"
  during p
  name en "amount"
"#;
    // 0.1 + 0.2 == 0.3 exact (never 0.30000000000000004)
    let data = json!({
        "ledger": [
            { "id": 1, "cents": 0.1 },
            { "id": 2, "cents": 0.2 }
        ]
    });
    assert_eq!(eval_claim(vocab, "claim t\n  amount of all items is 0.3 exact\n", data.clone()), Verdict::True);
    assert_eq!(eval_claim(vocab, "claim t\n  amount of all items is = 0.3\n", data), Verdict::True);
}

#[test]
fn trillion_scale_exact_cents_accounting() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe accounts
  from "treasury"
  key id
  size 2
  name en "accounts"

measure balance
  from "treasury"
  sum amount
  unit "USD"
  during p
  name en "balance"
"#;
    // 999,999,999,999,999.01 + 0.02 = 999,999,999,999,999.03 (17 significant digits: completely lost in f64!)
    let data = json!({
        "treasury": [
            { "id": 1, "amount": "999999999999999.01" },
            { "id": 2, "amount": "0.02" }
        ]
    });
    assert_eq!(
        eval_claim(vocab, "claim t\n  balance of all accounts is 999_999_999_999_999.03 exact\n", data.clone()),
        Verdict::True
    );
    assert_eq!(
        eval_claim(vocab, "claim t\n  balance of all accounts is 999_999_999_999_999.02 exact\n", data.clone()),
        Verdict::False
    );
    assert_eq!(
        eval_claim(vocab, "claim t\n  balance of all accounts is > 999_999_999_999_999.02\n", data.clone()),
        Verdict::True
    );
    assert_eq!(eval_claim(vocab, "claim t\n  balance of all accounts is < 999_999_999_999_999.03\n", data), Verdict::False);
}

#[test]
fn sub_epsilon_ratio_distinction_is_exact() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe places
  from "votes"
  key id
  size 1
  name en "places"

measure share
  from "votes"
  ratio yes / total
  unit "%"
  base "valid votes"
  during p
  name en "share"
"#;
    // 499_999_999_999 / 1_000_000_000_000 = 49.9999999999% < 50% (within 1e-10 of 50%, beats old 1e-9 EPS!)
    let data = json!({
        "votes": [
            { "id": 1, "yes": 499999999999_i64, "total": 1000000000000_i64 }
        ]
    });
    assert_eq!(eval_claim(vocab, "claim t\n  share of all places is < 50%\n", data.clone()), Verdict::True);
    assert_eq!(eval_claim(vocab, "claim t\n  share of all places is = 50%\n", data), Verdict::False);
}

#[test]
fn exact_half_away_from_zero_rounding() {
    assert_eq!(Rat::parse_decimal("49.95").unwrap().format_fixed(1), "50.0");
    assert_eq!(Rat::parse_decimal("-0.05").unwrap().format_fixed(1), "-0.1");
    assert_eq!(Rat::parse_decimal("0.005").unwrap().format_fixed(2), "0.01");
    assert_eq!(Rat::parse_decimal("276").unwrap().div(&Rat::parse_decimal("1000").unwrap()).unwrap().to_exact_string(), "69/250");
    assert_eq!(Rat::parse_decimal("552").unwrap().div(&Rat::parse_decimal("2000").unwrap()).unwrap().to_exact_string(), "69/250");
}

#[test]
fn affine_rational_arithmetic_eliminates_dependency_widening() {
    use psefo::value::{AffineRat, Exact};

    let lo = Rat::parse_decimal("9.95").unwrap();
    let hi = Rat::parse_decimal("10.05").unwrap();
    let x = AffineRat::from_bounds(1, &lo, &hi);
    let y = AffineRat::from_bounds(2, &Rat::parse_decimal("4.95").unwrap(), &Rat::parse_decimal("5.05").unwrap());

    // Classical interval subtraction widens [9.95, 10.05] - [9.95, 10.05] to [-0.10, +0.10].
    let classical_diff = x.to_interval().minus(&x.to_interval());
    assert_ne!(classical_diff.lo, classical_diff.hi);

    // AffineRat preserves symbol correlation so x - x == [0, 0] exact!
    let affine_self_diff = x.sub(&x);
    assert_eq!(affine_self_diff.to_interval().lo, Exact::Fin(Rat::zero()));
    assert_eq!(affine_self_diff.to_interval().hi, Exact::Fin(Rat::zero()));

    // (x + y) - x collapses identically to y's exact bounds [4.95, 5.05]
    let canceled = x.add(&y).sub(&x).to_interval();
    assert_eq!(canceled, y.to_interval());

    // Affine multiplication & non-zero division keep sound enclosures
    let prod = x.mul(&y).to_interval();
    assert!(prod.lo <= Exact::Fin(Rat::from_i64(50)));
    assert!(prod.hi >= Exact::Fin(Rat::from_i64(50)));
    assert!(x.over(&y).is_some());
    assert!(x.over(&x.sub(&x)).is_none());
}

#[test]
fn evaluator_tracks_affine_correlation_through_derived_measures_and_claims() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe items
  from "ledger"
  key id
  label city
  size 2
  name en "items"

measure gross
  from "ledger"
  value gross
  unit "USD"
  during p
  rounded 1
  name en "gross"

measure tax
  from "ledger"
  value tax
  unit "USD"
  during p
  rounded 1
  name en "tax"

measure net
  is gross - tax
  unit "USD"
  name en "net"

measure diff_tax
  is gross - net
  unit "USD"
  name en "diff tax"

measure identity_zero
  is diff_tax - tax
  unit "USD"
  name en "identity zero"
"#;
    let data = json!({
        "ledger": [
            { "id": 1, "city": "A", "gross": 100.0, "tax": 20.0 },
            { "id": 2, "city": "B", "gross": 50.0, "tax": 10.0 }
        ]
    });
    // Without AffineRat, `(gross - (gross - tax)) - tax` on rounded-1 inputs widens to [-0.2, +0.2] -> Unproven.
    // With AffineRat + single-file derived resolution, noise symbols cancel identically to [0, 0] -> True!
    assert_eq!(eval_claim(vocab, "claim t\n  identity_zero of \"A\" in items is 0\n", data.clone()), Verdict::True);
    // Identical self-comparison resolves to True/False (instead of overlapping Unproven).
    assert_eq!(
        eval_claim(vocab, "claim t\n  net of \"A\" in items is equal_to net of \"A\" in items\n", data.clone()),
        Verdict::True
    );
    assert_eq!(
        eval_claim(vocab, "claim t\n  net of \"A\" in items is higher_than net of \"A\" in items\n", data.clone()),
        Verdict::False
    );
    // In `Claim::Difference`, `gross - net` = `(100 + e_g) - (80 + e_g - e_t)` = `[19.95, 20.05]`:
    // `e_g` cancels completely so `19.85` is proven `False` (without AffineRat, `[19.80, 20.20]` would give `Unproven`!).
    assert_eq!(
        eval_claim(vocab, "claim t\n  gross of \"A\" in items is = 19.85 more_than net of \"A\" in items\n", data.clone()),
        Verdict::False
    );
    // Cross-city difference remains sound (uncorrelated uncertainty stays [39.8, 40.2] -> Unproven against exact = 40)
    assert_eq!(
        eval_claim(vocab, "claim t\n  net of \"A\" in items is = 40 more_than net of \"B\" in items\n", data),
        Verdict::Unproven
    );
}

#[test]
fn derived_plus_and_overlapping_rolling_windows_cancel_affine_noise() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe items
  from "ledger"
  key id
  label city
  size 1
  name en "items"

universe years
  from "series"
  only city "A"
  key year
  size 3
  name en "years"

measure gross
  from "ledger"
  value gross
  unit "USD"
  during p
  rounded 1
  name en "gross"

measure tax
  from "ledger"
  value tax
  unit "USD"
  during p
  rounded 1
  name en "tax"

measure combined
  is gross + tax
  unit "USD"
  name en "combined"

measure cancel_plus
  is combined - tax
  unit "USD"
  name en "cancel plus"

measure yval
  from "series"
  value val
  unit "USD"
  during each year
  rounded 1
  name en "annual value"

measure window_step
  is yval over 2 year - yval over 2 year
  unit "USD"
  name en "self window zero"
"#;
    let data = json!({
        "ledger": [
            { "id": 1, "city": "A", "gross": 100.0, "tax": 20.0 }
        ],
        "series": [
            { "year": 2024, "city": "A", "val": 10.0 },
            { "year": 2025, "city": "A", "val": 20.0 },
            { "year": 2026, "city": "A", "val": 30.0 }
        ]
    });
    // `combined = gross + tax = [119.9, 120.1]`; `cancel_plus = combined - tax = gross = [99.95, 100.05]`.
    assert_eq!(eval_claim(vocab, "claim t\n  combined of \"A\" in items is 120\n", data.clone()), Verdict::True);
    // `cancel_plus` equals `gross` identically ([99.95, 100.05] vs same noise symbol -> True, never Unproven).
    assert_eq!(
        eval_claim(vocab, "claim t\n  cancel_plus of \"A\" in items is equal_to gross of \"A\" in items\n", data.clone()),
        Verdict::True
    );
    // Rolling window subtraction over correlated pre-rounded series cells cancels identically to 0.
    assert_eq!(eval_claim(vocab, "claim t\n  window_step of city \"A\", year 2026 is 0\n", data), Verdict::True);
}
