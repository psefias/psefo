//! Deterministic, zero-dependency fuzzing and property-based invariant suite for the Psefo core engine.
//!
//! Runs thousands of seeded byte-level and grammar-aware mutated inputs across:
//! - Lexer (`lexer::tokens`)
//! - Parser & canonical formatter idempotence (`parse_without_rows`, `format`)
//! - Static checker & evaluator (`rules::diagnose`, `Evaluator::evaluate`, `exact_signature`)
//! - Exact rational & Kleene-K3 interval arithmetic (`Rat`, `Interval`)
//! - Calendar/timestamp validation & localization (`day::problem`, `day::moment_problem`, `day::print`)
//! - SQL rounding detector (`rounding::rounded_columns`)
//! - Canonical JSON & NFC invariance (`prints::canonical_json`)
use indexmap::IndexMap;
use psefo::{
    Claim, Entry, Evaluator, MemoryRows, Row, Vocabulary, day, format, lexer,
    model::*,
    parse_without_rows, prints, rounding, rules,
    value::{Exact, Interval, Rat},
};
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;

/// Deterministic xorshift64* PRNG so fuzz runs are 100% reproducible across platforms and CI.
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn gen_range(&mut self, upper: usize) -> usize {
        if upper == 0 { 0 } else { (self.next_u64() as usize) % upper }
    }
    fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.gen_range(slice.len())]
    }
    fn gen_bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

fn mutate_bytes(rng: &mut Rng, seed: &[u8]) -> String {
    let mut buf = seed.to_vec();
    let ops = 1 + rng.gen_range(6);
    const TOKENS: &[&[u8]] = &[
        b" ",
        b"\n",
        b"  ",
        b"\t",
        b"\"",
        b"`",
        b"#",
        b"(",
        b")",
        b"+",
        b"-",
        b"/",
        b",",
        b":",
        b".",
        b"%",
        b">=",
        b"<=",
        b">",
        b"<",
        b"=",
        b"is",
        b"of",
        b"in",
        b"all",
        b"some",
        b"no",
        b"most",
        b"only",
        b"claim",
        b"measure",
        b"universe",
        b"period",
        b"dataset",
        b"record",
        b"psefo",
        b"quote",
        b"absence",
        b"reference",
        b"adjudication",
        b"0",
        b"1",
        b"-1",
        b"99999999999999999999",
        b"1e999",
        b"true",
        b"false",
        b"2026-02-30",
        b"2026-11-18T00:00:00Z",
        b"\xc3\xa9",
        b"e\xcc\x81",
        b"\0",
    ];
    for _ in 0..ops {
        match rng.gen_range(4) {
            0 if !buf.is_empty() => {
                let i = rng.gen_range(buf.len());
                buf.remove(i);
            }
            1 => {
                let i = rng.gen_range(buf.len() + 1);
                let tok = rng.pick(TOKENS);
                buf.splice(i..i, tok.iter().copied());
            }
            2 if !buf.is_empty() => {
                let i = rng.gen_range(buf.len());
                buf[i] = (rng.next_u64() & 0x7f) as u8;
            }
            _ if buf.len() > 2 => {
                let a = rng.gen_range(buf.len());
                let b = rng.gen_range(buf.len());
                buf.swap(a, b);
            }
            _ => {}
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

#[test]
fn fuzz_lexer_parser_and_formatter_idempotence() {
    let mut rng = Rng::new(0x5EED_CAFE_0001);
    let seeds: &[&str] = &[
        "period y2026\n  covers 2026\n  name en \"2026\"\n",
        "universe cities\n  from \"t\"\n  key id\n  label name\n  size 3\n  name en \"cities\"\n",
        "measure m\n  from \"t\"\n  ratio (a + b) / c\n  unit \"%\"\n  base \"c\"\n  during y2026\n  name en \"m\"\n",
        "claim c1\n  m of id 1 is >= 10.5%\n",
        "claim c2\n  quote \"hello\" in \"d\" text_sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" normalize offset 0\n",
        "claim c3\n  absence \"x\"\n    searched \"q\" url \"https://example.org\" sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" at 2026-01-01\n",
        "claim c4\n  reference \"C\" doi \"10.1/x\" snapshot_sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n",
        "claim c5\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    verdicts \"y\", \"y\"\n    decision \"y\"\n",
        "psefo p1\n  claim a\n    m of id 1 is 1\n  en \"Value {a} and {{literal}}\"\n",
    ];
    let base_vocab = parse_without_rows(&seeds[0..3].join("\n"), &Vocabulary::default()).document.vocabulary();

    // 1,500 byte/token-mutated inputs: lexer, parser, rules, and formatter must never panic,
    // and every error-free parse must satisfy strict formatting idempotence.
    for _ in 0..1500 {
        let seed = rng.pick(seeds);
        let mutated = mutate_bytes(&mut rng, seed.as_bytes());
        let lex1 = lexer::tokens(&mutated);
        let lex2 = lexer::tokens(&mutated);
        assert_eq!(lex1.is_ok(), lex2.is_ok(), "non-deterministic lexer on {mutated:?}");

        let parsed = parse_without_rows(&mutated, &base_vocab);
        let _ = rules::check_document(&parsed.document, &base_vocab);
        if parsed.problems.is_empty() && !parsed.document.blocks.is_empty() {
            let mut vocab = base_vocab.clone();
            vocab.extend(&parsed.document.vocabulary());
            let fmt1 = format(&parsed.document, &vocab, None);
            let reparsed = parse_without_rows(&fmt1, &base_vocab);
            if reparsed.problems.is_empty() {
                let mut v2 = base_vocab.clone();
                v2.extend(&reparsed.document.vocabulary());
                let fmt2 = format(&reparsed.document, &v2, None);
                assert_eq!(fmt1, fmt2, "formatter not idempotent on:\n{fmt1}");
            }
        }
    }
}

#[test]
fn fuzz_rat_and_interval_soundness() {
    let mut rng = Rng::new(0x5EED_CAFE_0002);

    // 3,000 random decimal-like strings must never panic in Rat::parse_decimal.
    let alphabet = b"0123456789+-._eE \t\nabc/";
    for _ in 0..3000 {
        let len = rng.gen_range(28);
        let s: String = (0..len).map(|_| *rng.pick(alphabet) as char).collect();
        if let Some(r) = Rat::parse_decimal(&s) {
            let _ = r.format_short(4);
            let _ = r.format_fixed(2);
            let _ = r.to_exact_string();
        }
    }

    // 500 random rational & interval pairs: verify field axioms and interval containment soundness.
    let gen_rat = |rng: &mut Rng| -> Rat {
        let sign = if rng.gen_bool() { "-" } else { "" };
        let whole = rng.next_u64() % 100_000;
        let frac = rng.next_u64() % 10_000;
        Rat::parse_decimal(&format!("{sign}{whole}.{frac:04}")).unwrap()
    };
    let contains = |iv: &Interval, x: &Rat| -> bool {
        let fx = Exact::Fin(x.clone());
        iv.lo <= fx && fx <= iv.hi
    };
    for _ in 0..500 {
        let x1 = gen_rat(&mut rng);
        let x2 = gen_rat(&mut rng);
        let y1 = gen_rat(&mut rng);
        let y2 = gen_rat(&mut rng);

        // Exact rational axioms
        assert_eq!(x1.add(&y1), y1.add(&x1));
        assert_eq!(x1.mul(&y1), y1.mul(&x1));
        assert_eq!(x1.sub(&y1).add(&y1), x1);
        if !y1.is_zero() {
            assert_eq!(x1.div(&y1).unwrap().mul(&y1), x1);
        }

        // Interval containment soundness: if x ∈ A and y ∈ B, then x+y ∈ A+B, x-y ∈ A-B, x/y ∈ A/B.
        let (ax_lo, ax_hi) = if x1 <= x2 { (x1.clone(), x2.clone()) } else { (x2.clone(), x1.clone()) };
        let (by_lo, by_hi) = if y1 <= y2 { (y1.clone(), y2.clone()) } else { (y2.clone(), y1.clone()) };
        let a = Interval { lo: Exact::Fin(ax_lo.clone()), hi: Exact::Fin(ax_hi.clone()) };
        let b = Interval { lo: Exact::Fin(by_lo.clone()), hi: Exact::Fin(by_hi.clone()) };

        let sum_iv = a.plus(&b);
        let diff_iv = a.minus(&b);
        for x in [&ax_lo, &ax_hi] {
            for y in [&by_lo, &by_hi] {
                assert!(contains(&sum_iv, &x.add(y)), "interval plus broke containment");
                assert!(contains(&diff_iv, &x.sub(y)), "interval minus broke containment");
            }
        }
        if let Some(div_iv) = a.over(&b) {
            for x in [&ax_lo, &ax_hi] {
                for y in [&by_lo, &by_hi] {
                    if let Some(q) = x.div(y) {
                        assert!(contains(&div_iv, &q), "interval over broke containment");
                    }
                }
            }
        }
    }
}

#[test]
fn fuzz_day_rounding_and_canonical_json() {
    let mut rng = Rng::new(0x5EED_CAFE_0003);

    // 2,000 random date & timestamp strings.
    for _ in 0..2000 {
        let y = rng.gen_range(2500);
        let m = rng.gen_range(16);
        let d = rng.gen_range(35);
        let day_s = format!("{y:04}-{m:02}-{d:02}");
        if day::problem(&day_s).is_none() {
            for lang in day::LANGUAGES {
                assert!(day::print(&day_s, lang).is_ok(), "valid day {day_s} failed to print in {lang}");
            }
        }
        let h = rng.gen_range(28);
        let mi = rng.gen_range(65);
        let se = rng.gen_range(65);
        let ts = format!("{day_s}T{h:02}:{mi:02}:{se:02}Z");
        let _ = day::moment_problem(&ts);
    }

    // 1,500 mutated SQL rounding snippets must never panic.
    let sql_seeds = [
        "SELECT ROUND(a / b, 2) AS share, ROUND(c) d FROM t -- comment\n",
        "SELECT CAST(ROUND(x, 1) AS DOUBLE) AS y FROM (SELECT ROUND(z, 3) z FROM u)",
        "SELECT 'ROUND(fake, 1)' AS txt, ROUND(v, 0) AS \"quoted\" FROM t",
    ];
    for _ in 0..1500 {
        let seed = *rng.pick(&sql_seeds);
        let s = mutate_bytes(&mut rng, seed.as_bytes());
        let _ = rounding::rounded_columns(&s);
    }

    // 500 random nested JSON objects: canonical_json must be invariant to key insertion order and NFC/NFD forms.
    for _ in 0..500 {
        let mut m1 = Map::new();
        let mut m2 = Map::new();
        let keys = [("caf\u{00e9}", "cafe\u{0301}"), ("b", "b"), ("a", "a"), ("z", "z")];
        let vals: Vec<Json> = (0..keys.len()).map(|_| json!(rng.next_u64() % 1000)).collect();
        for (i, (nfc, _)) in keys.iter().enumerate() {
            m1.insert((*nfc).to_owned(), vals[i].clone());
        }
        for (i, (_, nfd)) in keys.iter().enumerate().rev() {
            m2.insert((*nfd).to_owned(), vals[i].clone());
        }
        assert_eq!(prints::canonical_json(&Json::Object(m1)), prints::canonical_json(&Json::Object(m2)));
    }
}

#[test]
fn fuzz_evaluator_random_tables_never_panics_and_is_deterministic() {
    let mut rng = Rng::new(0x5EED_CAFE_0004);
    let mut v = Vocabulary::default();
    v.periods.insert("p".into(), Period { covers: "2026".into(), data_as_of: None, name: IndexMap::new() });
    v.universes.insert(
        "u".into(),
        Universe {
            data: "t".into(),
            joins: vec![],
            key: "id".into(),
            kinds: vec![],
            label: Some("name".into()),
            only: None,
            size: 5,
            sizes: IndexMap::new(),
            lacks: vec![],
            key_in: IndexMap::new(),
            name: IndexMap::new(),
        },
    );
    v.measures.insert(
        "m".into(),
        Measure {
            data: "t".into(),
            joins: vec![],
            column: Some("val".into()),
            sum: None,
            distinct: None,
            ratio: None,
            rows: false,
            leader: None,
            only: None,
            absent: None,
            rounded: Some(1),
            partial: None,
            derived: None,
            unit: "pts".into(),
            unit_names: Default::default(),
            base: None,
            period: When::Named("p".into()),
            name: IndexMap::new(),
        },
    );

    let set = Set { over: "u".into(), scope: None, except: vec![], subset: vec![] };
    let scalar_m = Scalar { measure: "m".into(), only: None };
    let q_at = |id: u64| Quantity {
        summary: None,
        scalar: scalar_m.clone(),
        at: Some([("id".to_owned(), json!(id))].into_iter().collect()),
        over: None,
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };
    let q_sum = |s: Summary| Quantity {
        summary: Some(s),
        scalar: scalar_m.clone(),
        at: None,
        over: Some("u".into()),
        scope: None,
        except: vec![],
        subset: vec![],
        top: None,
    };

    let entries = IndexMap::new();
    let test_claims: Vec<Entry> = vec![
        Entry {
            kind: Kind::Number,
            value: Some(json!(10.0)),
            decimals: Some(1),
            claim: Some(Claim::Value { of: q_sum(Summary::Median), is: None, text: None }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Number,
            value: Some(json!(10.0)),
            decimals: Some(1),
            claim: Some(Claim::Value { of: q_sum(Summary::Mean), is: None, text: None }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Compare { left: q_at(1), right: q_at(2), is: Relation::Greater, decimals: None }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Number,
            value: Some(json!(2.0)),
            claim: Some(Claim::Difference { less: false, unit: None, left: q_at(1), right: q_at(2), is: None }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Number,
            value: Some(json!(50.0)),
            claim: Some(Claim::Share { part: q_at(1), whole: q_at(2), is: None }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Rank {
                set: set.clone(),
                by: By::Value(scalar_m.clone()),
                order: Order::Highest,
                who: json!(1),
                position: 1,
                ties: vec![],
                decimals: None,
            }),
            ..Default::default()
        },
        Entry {
            kind: Kind::Fact,
            claim: Some(Claim::Most {
                set,
                conditions: vec![Condition::Measured(Measured {
                    scalar: scalar_m,
                    bounds: Bounds { gte: Some(Operand::Number(Num(0.0))), ..Default::default() },
                    decimals: None,
                    is: None,
                    among: None,
                    tied: false,
                    against: None,
                })],
            }),
            ..Default::default()
        },
    ];

    // 300 randomized tables (nulls, strings, negatives, zeros, huge numbers, edge decimals).
    for _ in 0..300 {
        let mut rows: Vec<Row> = Vec::new();
        for id in 1..=5u64 {
            let cell = match rng.gen_range(7) {
                0 => Json::Null,
                1 => json!("not-a-number"),
                2 => json!(0),
                3 => json!(-((rng.next_u64() % 100) as f64) / 10.0),
                4 => json!(((rng.next_u64() % 100) as f64) / 10.0),
                5 => json!("1e20"),
                _ => json!(format!("{}.{}", rng.next_u64() % 50, rng.next_u64() % 10)),
            };
            rows.push(json!({"id": id, "name": format!("E{id}"), "val": cell}).as_object().unwrap().clone());
        }
        let mut map = HashMap::new();
        map.insert("t".into(), rows);
        let mem = MemoryRows(map);
        let ev = Evaluator::new(&v, &entries, &mem);
        for e in &test_claims {
            let r1 = ev.evaluate(e);
            let r2 = ev.evaluate(e);
            assert_eq!(r1, r2);
            let _ = ev.exact_signature(e, &r1);
        }
    }
}
