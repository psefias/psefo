//! Exhaustive trigger coverage for all 28 stable diagnostic codes (`E001`–`E501`)
//! plus regression tests for exact interval division, overflow guards, derived cycles,
//! NFC print canonicalization, `Condition::Previous` percentages, and AST panic guards.
use indexmap::IndexMap;
use psefo::{
    Claim, Entry, Evaluator, MemoryRows, Row, Verdict, Vocabulary,
    book::{self, Frozen},
    codes::CODES,
    format,
    model::{Bounds, Condition, Kind, Operand, Quantity, Scalar, Set, Top},
    parse, prints, rules,
    value::{Exact, Interval, Rat},
};
use serde_json::json;
use std::collections::{HashMap, HashSet};

fn base_vocab_and_rows() -> (Vocabulary, MemoryRows) {
    let vocab_src = r#"period p
  covers 2026
  name en "2026"

period before
  covers 2022
  name en "2022"

universe cities
  from "city"
  key id
  label name
  size 3
  sizes state "X" 2, "Y" 1
  name en "cities"

universe years
  from "yearly"
  key year
  size 3
  name en "years"

measure share
  from "city"
  ratio elected / valid
  unit "%"
  base "valid votes"
  during p
  name en "share"

measure share_before
  from "city"
  ratio elected / valid
  unit "%"
  base "valid votes"
  during before
  name en "share before"

measure pop
  from "city"
  sum population
  unit "people"
  during p
  name en "population"

measure rounded_pop
  from "city"
  value population
  unit "people"
  during p
  rounded 0
  name en "rounded population"

measure report_day
  from "city"
  value day
  unit "date"
  during p
  name en "report day"

measure yearly_pop
  from "yearly"
  sum population
  unit "people"
  during each year
  name en "yearly population"

measure yearly_share
  from "yearly"
  ratio elected / valid
  unit "%"
  base "valid votes"
  during each year
  name en "yearly share"

term big
  means pop >= 500
  name en "big"
"#;
    let mut data: HashMap<String, Vec<Row>> = HashMap::new();
    let row = |v: serde_json::Value| -> Row { v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect() };
    data.insert(
        "city".into(),
        vec![
            row(json!({"id": 1, "name": "Alfa", "state": "X", "population": 1000, "valid": 100, "elected": 60, "day": "2026-11-10"})),
            row(json!({"id": 2, "name": "Beta", "state": "X", "population": 500, "valid": 100, "elected": 40, "day": "2026-11-11"})),
            row(json!({"id": 3, "name": "Gama", "state": "Y", "population": 200, "valid": 100, "elected": 20, "day": "2026-11-12"})),
        ],
    );
    data.insert(
        "yearly".into(),
        vec![
            row(json!({"year": 2023, "population": 100, "valid": 100, "elected": 40})),
            row(json!({"year": 2024, "population": 100, "valid": 100, "elected": 50})),
            row(json!({"year": 2025, "population": 80, "valid": 100, "elected": 60})),
        ],
    );
    let rows = MemoryRows(data);
    let parsed = parse(vocab_src, &Vocabulary::default(), Some(&rows));
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    (parsed.document.vocabulary(), rows)
}

fn first_parse_code(src: &str, v: &Vocabulary, rows: &MemoryRows) -> &'static str {
    let r = parse(src, v, Some(rows));
    r.problems.first().unwrap_or_else(|| panic!("expected parse error for:\n{src}")).code
}

fn first_rule_code(src: &str, v: &Vocabulary, rows: &MemoryRows) -> &'static str {
    let r = parse(src, v, Some(rows));
    assert!(r.problems.is_empty(), "unexpected parse problems: {:?}", r.problems);
    let entries = r.document.entries();
    let diags: Vec<_> = entries.values().flat_map(|e| rules::diagnose(v, &entries, e)).collect();
    diags.first().unwrap_or_else(|| panic!("expected rules diagnostic for:\n{src}")).code
}

#[test]
fn every_error_code_has_a_trigger() {
    let (v, rows) = base_vocab_and_rows();
    let mut triggered: HashSet<&'static str> = HashSet::new();
    let mut hit = |code: &'static str, expected: &'static str| {
        assert_eq!(code, expected, "expected {expected}, got {code}");
        triggered.insert(code);
    };

    // Lexical / Syntax (E001-E003)
    hit(first_parse_code("claim t\n  pop of \"Alfa\" in cities is \"unclosed", &v, &rows), "E001");
    hit(first_parse_code("clam t\n  pop of all cities is 1700", &v, &rows), "E002");
    hit(first_parse_code("claim t\n  report_day of \"Alfa\" in cities\n  is 2026-02-30", &v, &rows), "E003");

    // Semantic completeness (E101-E105)
    hit(first_parse_code("claim t\n  \"Alfa\" is 1st highest\n  by pop\n  without_ties", &v, &rows), "E101");
    hit(first_parse_code("claim t\n  \"Alfa\" is 1st highest\n  of 3 cities\n  by pop", &v, &rows), "E102");
    hit(first_parse_code("claim t\n  pop of \"Alfa\" in cities", &v, &rows), "E103");
    hit(
        first_parse_code("claim t\n  change from share_before of all cities\n  to share of all cities\n  is 5", &v, &rows),
        "E104",
    );
    hit(first_parse_code("claim t\n  mean share of all cities\n  is 40%", &v, &rows), "E105");

    // Units, periods, names, duplicates, bounds, share, percent, scope, types, shapes, entities, sizes, rounding (E201-E213)
    hit(first_rule_code("claim t\n  share of all cities\n  is higher_than\n  pop of all cities", &v, &rows), "E201");
    hit(first_rule_code("claim t\n  share of all cities\n  is higher_than\n  share_before of all cities", &v, &rows), "E202");
    hit(first_parse_code("claim t\n  unknown_m of all cities\n  is 10", &v, &rows), "E203");
    hit(first_parse_code("claim t\n  pop of all cities is 1\n\nclaim t\n  pop of all cities is 2", &v, &rows), "E204");
    hit(first_rule_code("claim t\n  share of \"Alfa\" in cities\n  is >= 0%", &v, &rows), "E205");
    hit(first_rule_code("claim t\n  share of \"Alfa\" in cities\n  is 50% share_of\n  share of all cities", &v, &rows), "E206");
    hit(first_parse_code("claim t\n  rise in yearly_share from year 2023 to year 2024 is 10%", &v, &rows), "E207");
    hit(first_rule_code("claim t\n  yearly_pop of \"Alfa\" in cities\n  is 100", &v, &rows), "E208");
    hit(first_rule_code("claim t\n  report_day of \"Alfa\" in cities\n  is 2026", &v, &rows), "E209");
    {
        // E210: malformed entry shape (Kind::Number with a Fact-only claim like Rank)
        let bad_entry = Entry {
            kind: Kind::Number,
            value: Some(json!(1)),
            claim: Some(Claim::Every {
                set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
                conditions: vec![],
            }),
            ..Entry::default()
        };
        let diags = rules::diagnose(&v, &IndexMap::new(), &bad_entry);
        hit(diags[0].code, "E210");
    }
    hit(first_parse_code("claim t\n  \"Ghost\" is 1st highest\n  of 3 cities\n  by pop\n  without_ties", &v, &rows), "E211");
    hit(first_parse_code("claim t\n  2 of 5 cities\n  have pop > 100", &v, &rows), "E212");
    {
        // E213: pre-rounded column in SQL compared without declaring `rounded` on the measure
        struct NoSha<'a>(&'a MemoryRows);
        impl psefo::Rows for NoSha<'_> {
            fn rows(&self, data: &str) -> &[Row] {
                self.0.rows(data)
            }
        }
        impl Frozen for NoSha<'_> {
            fn sha(&self, _data: &str) -> Option<String> {
                None
            }
        }
        let doc_src = r#"database "v1"
  frozen_on 2026-11-18

dataset "city"
  source "Registry"
  database "v1"
  rows 3
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  sql
    select id, name, round(population, 0) as population from raw

period p
  covers 2026
  name en "2026"

universe cities
  from "city"
  key id
  label name
  size 3
  name en "cities"

measure pop_unmarked
  from "city"
  value population
  unit "people"
  during p
  name en "population"

claim c_round
  pop_unmarked of "Alfa" in cities
  is > 900
"#;
        let frozen = NoSha(&rows);
        let b = book::book(vec![("round.psefo".into(), doc_src.into())], Some(&frozen), false).unwrap();
        let err = book::check(&b, &frozen).unwrap_err();
        assert!(err.contains("E213"), "expected E213, got: {err}");
        hit("E213", "E213");
    }

    // Passages & slots (E301-E305)
    hit(
        first_parse_code(
            "psefo p1\n\n  claim a\n    pop of all cities is 1700\n\n  en\n    Total is {a}.\n\n  pt\n    Total.\n",
            &v,
            &rows,
        ),
        "E301",
    );
    hit(
        first_parse_code(
            "psefo p2\n\n  claim a\n    pop of all cities is 1700\n\n  en\n    First {a}.\n\n    Second.\n\n  pt\n    Primeiro {a}.\n",
            &v,
            &rows,
        ),
        "E302",
    );
    hit(
        first_parse_code(
            "psefo p3\n\n  claim a\n    pop of all cities is 1700\n\n  en\n    Total is {missing_slot}.\n",
            &v,
            &rows,
        ),
        "E303",
    );
    hit(
        first_parse_code("psefo p4\n\n  claim a\n    pop of all cities is 1700\n\n  en\n    Nothing cited here.\n", &v, &rows),
        "E304",
    );
    hit(
        first_parse_code("psefo p5\n\n  claim a\n    pop of all cities is 1700\n\n  en\n    Total is {a}, or 99%.\n", &v, &rows),
        "E305",
    );

    // Out-of-range parameter (E401)
    hit(first_parse_code("claim t\n  percentile 101 pop of all cities\n  is 100", &v, &rows), "E401");

    // Dataset sha256 mismatch (E402)
    {
        struct MismatchFrozen(MemoryRows);
        impl psefo::Rows for MismatchFrozen {
            fn rows(&self, data: &str) -> &[Row] {
                self.0.rows(data)
            }
        }
        impl psefo::book::Frozen for MismatchFrozen {
            fn sha(&self, _data: &str) -> Option<String> {
                Some("b".repeat(64))
            }
        }
        let ds_src = format!("dataset \"cities\"\n  source \"Test\"\n  rows 2\n  sha256 \"{}\"\n", "a".repeat(64));
        let frozen = MismatchFrozen(MemoryRows::default());
        let b = psefo::book::book(vec![("ds.psefo".into(), ds_src)], Some(&frozen), false).unwrap();
        let err = psefo::book::check(&b, &frozen).unwrap_err();
        assert!(err.contains("E402"), "expected E402, got {err}");
        hit("E402", "E402");
    }

    // A table that cannot be read (E403): there is no row for the universe it lists
    {
        let text = "period y\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  size 2\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y\n\npsefo t\n\n  table of all cities\n    en \"Loans\"\n    column loans en \"Books\"\n";
        struct Empty(MemoryRows);
        impl psefo::Rows for Empty {
            fn rows(&self, data: &str) -> &[psefo::Row] {
                self.0.rows(data)
            }
        }
        impl psefo::book::Frozen for Empty {
            fn sha(&self, _: &str) -> Option<String> {
                None
            }
        }
        let frozen = Empty(MemoryRows::default());
        let b = psefo::book::book(vec![("t.psefo".into(), text.into())], Some(&frozen), false).unwrap();
        let err = psefo::book::check(&b, &frozen).unwrap_err();
        assert!(err.contains("E403"), "expected E403, got {err}");
        hit("E403", "E403");
    }

    // Rows that do not add up to the total somebody else published (E404)
    {
        struct Cities(MemoryRows);
        impl psefo::Rows for Cities {
            fn rows(&self, data: &str) -> &[psefo::Row] {
                self.0.rows(data)
            }
        }
        impl psefo::book::Frozen for Cities {
            fn sha(&self, _: &str) -> Option<String> {
                None
            }
        }
        let text = format!(
            "dataset \"cities\"\n  source \"Survey\"\n  rows 1\n  sha256 \"{}\"\n  control total people is 10\n    source \"Census\"\n",
            "a".repeat(64)
        );
        let row = json!({ "people": 11 }).as_object().unwrap().clone();
        let frozen = Cities(MemoryRows(HashMap::from([("cities".to_owned(), vec![row])])));
        let b = psefo::book::book(vec![("c.psefo".into(), text)], Some(&frozen), false).unwrap();
        let err = psefo::book::check(&b, &frozen).unwrap_err();
        assert!(err.contains("E404"), "expected E404, got {err}");
        hit("E404", "E404");
    }

    // Engine drift (E501): identical prints and engine, divergent verdict
    {
        use psefo::recheck::{Snapshot, compare};
        let prints_map = IndexMap::from([
            ("claim".into(), "a".repeat(64)),
            ("measures".into(), "b".repeat(64)),
            ("data".into(), "c".repeat(64)),
        ]);
        let old = Snapshot {
            verdict: Verdict::True,
            exact: "1000".into(),
            engine: "psefo 0.1.0".into(),
            prints: Some(prints_map.clone()),
        };
        let now =
            Snapshot { verdict: Verdict::False, exact: "999".into(), engine: "psefo 0.1.0".into(), prints: Some(prints_map) };
        let res = compare(Some(&old), Some(&now), None);
        assert_eq!(res.error.as_deref(), Some("E501"));
        hit("E501", "E501");
    }

    // E307: a thing that is declared, typed by hand
    {
        let acts = "kind mp\n  name pt \"Medida Provisória\"\n  short \"MP\"\n\nthing x is mp \"900/2019\"\n  source \"DOU\"\n\npsefo p\n\n  pt\n    A MP 900/2019 caiu.\n";
        let read = parse(acts, &Vocabulary::default(), None);
        assert!(read.problems.iter().any(|p| p.code == "E307"), "{:?}", read.problems);
        hit("E307", "E307");
    }

    // E308: words bound to a claim that does not prove them
    {
        let text = "psefo p\n\n  cited x 62\n    source \"report\"\n\n  pt\n    Foi {x: o dobro}.\n";
        let read = parse(text, &Vocabulary::default(), None);
        assert!(read.problems.iter().any(|p| p.code == "E308"), "{:?}", read.problems);
        hit("E308", "E308");
    }

    // Book compilation invariants (E306, E601, E602, E604, E606, E607)
    {
        struct Mem(MemoryRows);
        impl psefo::Rows for Mem {
            fn rows(&self, data: &str) -> &[psefo::Row] {
                self.0.rows(data)
            }
        }
        impl psefo::book::Frozen for Mem {
            fn sha(&self, _: &str) -> Option<String> {
                None
            }
        }

        let b_vocab = "period y\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  size 2\n\nmeasure pop\n  from \"cities\"\n  value pop\n  unit \"people\"\n  during y\n";

        // E309: a conclusion by a rule, from what does not have its form
        let e309 = "rule more\n  when pop of city \"?a\" is higher_than pop of city \"?b\"\n  says en \"{a} has more than {b}\"\n  because \"so\"\n\ncited x 62\n  source \"report\"\n\nconcluded y by more from x\n";
        let err = psefo::book::book(vec![("v".into(), b_vocab.into()), ("b".into(), e309.into())], None, true).err().unwrap();
        assert!(err.contains("E309"), "expected E309, got {err}");
        hit("E309", "E309");

        // E306: reference to a table/figure outside chapters (e.g. in presentation)
        let e306 = "book b\n  written_in en\n  contains intro, p1\n\npart p1\n  en \"Part\"\n  contains ch1\n\nsection intro as presentation\n  en \"Intro\"\n  contains a\n\nsection ch1\n  en \"Chapter\"\n  contains c\n\npsefo a\n\n  figure shows pop by city\n    en \"Fig\"\n\n  en\n    Intro.\n\npsefo c\n\n  en\n    See {figure a}.\n";
        let err = psefo::book::book(vec![("v".into(), b_vocab.into()), ("b".into(), e306.into())], None, true).err().unwrap();
        assert!(err.contains("E306"), "expected E306, got {err}");
        hit("E306", "E306");

        // E601: invalid book compilation metadata (bad trim format)
        let e601 = "book b\n  written_in en\n  title en \"T\"\n  format \"wide\"\n";
        let err = psefo::book::book(vec![("b".into(), e601.into())], None, true).err().unwrap();
        assert!(err.contains("E601"), "expected E601, got {err}");
        hit("E601", "E601");

        // E602: compiled pageId collision (`a_b` vs `a-b`)
        let e602 = "book b\n  written_in en\n  contains p1\n\npart p1\n  en \"Part\"\n  contains ch1\n\nsection ch1\n  en \"Chapter\"\n  contains a_b, a-b\n\npsefo a_b\n\n  en\n    One.\n\npsefo a-b\n\n  en\n    Two.\n";
        let err = psefo::book::book(vec![("b".into(), e602.into())], None, true).err().unwrap();
        assert!(err.contains("E602"), "expected E602, got {err}");
        hit("E602", "E602");

        // E604: negative value in a non-negative chart form (treemap)
        let neg_rows = vec![json!({"city": "A", "pop": -5}).as_object().unwrap().clone()];
        let frozen_neg = Mem(MemoryRows(HashMap::from([("cities".to_owned(), neg_rows)])));
        let e604 = format!("{b_vocab}\npsefo p\n\n  figure shows pop by city as treemap\n    en \"Parts\"\n\n  en\n    Shown.\n");
        let b = psefo::book::book(vec![("f".into(), e604)], Some(&frozen_neg), false).unwrap();
        let err = psefo::book::check(&b, &frozen_neg).unwrap_err();
        assert!(err.contains("E604"), "expected E604, got {err}");
        hit("E604", "E604");

        // E606: invalid UF code in `as map "br-uf"`
        let bad_uf = vec![json!({"city": "Brasil", "pop": 10}).as_object().unwrap().clone()];
        let frozen_uf = Mem(MemoryRows(HashMap::from([("cities".to_owned(), bad_uf)])));
        let e606 =
            format!("{b_vocab}\npsefo p\n\n  figure shows pop by city as map \"br-uf\"\n    en \"Map\"\n\n  en\n    Shown.\n");
        let b = psefo::book::book(vec![("m".into(), e606)], Some(&frozen_uf), false).unwrap();
        let err = psefo::book::check(&b, &frozen_uf).unwrap_err();
        assert!(err.contains("E606"), "expected E606, got {err}");
        hit("E606", "E606");

        // E607: editorial verdict contradicts evaluated claim verdict
        let ok_rows = vec![
            json!({"city": "A", "pop": 1000}).as_object().unwrap().clone(),
            json!({"city": "B", "pop": 700}).as_object().unwrap().clone(),
        ];
        let frozen_v = Mem(MemoryRows(HashMap::from([("cities".to_owned(), ok_rows)])));
        let e607 = format!(
            "{b_vocab}\npsefo p\n\n  claim total_pop\n    pop of all cities is 1700\n\n  verdict\n    statement en \"Population is high.\"\n    of total_pop\n    state refuted\n\n  en\n    Total is {{total_pop}}.\n"
        );
        let b = psefo::book::book(vec![("v".into(), e607)], Some(&frozen_v), false).unwrap();
        let err = psefo::book::check(&b, &frozen_v).unwrap_err();
        assert!(err.contains("E607"), "expected E607, got {err}");
        hit("E607", "E607");

        // E610: video scene missing required property (`hook` without `title`)
        let e610 = format!(
            "{b_vocab}\nvideo v\n  written_in en\n  format \"9:16\"\n  narration none\n  contains h\n\nscene h as hook\n  caption\n    en\n      Missing title.\n"
        );
        let err = psefo::book::book(vec![("v610".into(), e610)], Some(&frozen_v), false).err().unwrap();
        assert!(err.contains("E610"), "expected E610, got {err}");
        hit("E610", "E610");

        // E611: video scene verdict contradicts evaluated claim
        let e611 = format!(
            "{b_vocab}\nvideo v\n  written_in en\n  format \"9:16\"\n  narration none\n  contains vd\n\nscene vd as verdict\n  claim total_pop\n    pop of all cities is 1700\n  statement en \"Population is {{total_pop}}.\"\n  of total_pop\n  state refuted\n  caption\n    en\n      Total is {{total_pop}}.\n"
        );
        let b = psefo::book::book(vec![("v611".into(), e611)], Some(&frozen_v), false).unwrap();
        let err = psefo::book::check(&b, &frozen_v).unwrap_err();
        assert!(err.contains("E611"), "expected E611, got {err}");
        hit("E611", "E611");

        // E612: limit cue not present in scene caption
        let e612 = format!(
            "{b_vocab}\nvideo v\n  written_in en\n  format \"9:16\"\n  narration none\n  contains lim\n\nscene lim as limits\n  item en \"No cause\" because en \"observational\" cue en \"missingword\"\n  caption\n    en\n      Observed counts only.\n"
        );
        let err = psefo::book::book(vec![("v612".into(), e612)], Some(&frozen_v), false).err().unwrap();
        assert!(err.contains("E612"), "expected E612, got {err}");
        hit("E612", "E612");

        // E613: data-bearing scene without public source on dataset
        let e613 = format!(
            "{b_vocab}\nvideo v\n  written_in en\n  format \"9:16\"\n  narration none\n  contains sc\n\nscene sc as chart\n  label en \"Share\"\n  figure shows pop by city as donut\n    en \"Pop\"\n  caption\n    en\n      Chart caption.\n"
        );
        let err = psefo::book::book(vec![("v613".into(), e613)], Some(&frozen_v), false).err().unwrap();
        assert!(err.contains("E613"), "expected E613, got {err}");
        hit("E613", "E613");

        // E405: a computed dataset read other rows than those its base has now
        let (one, two) = ("a".repeat(64), "b".repeat(64));
        let e405 = format!(
            "dataset \"base\"\n  source \"x\"\n  rows 1\n  rows_sha256 \"{one}\"\n\ndataset \"made\"\n  source \"x\"\n  rows 1\n  rows_sha256 \"{two}\"\n  reads \"base\" print \"{two}\"\n"
        );
        let err = psefo::book::book(vec![("v405".into(), e405)], None, true).err().unwrap();
        assert!(err.contains("E405"), "expected E405, got {err}");
        hit("E405", "E405");

        // E406: a key of the rows that is no thing of its kind
        let e406 = "kind city\n  name en \"city\"\n\nuniverse u\n  from \"cities\"\n  key code of city\n  size 1\n";
        let mut rows = MemoryRows::default();
        rows.0.insert("cities".into(), vec![serde_json::from_value(serde_json::json!({ "code": 9 })).unwrap()]);
        struct Kept(MemoryRows);
        impl psefo::rows::Rows for Kept {
            fn rows(&self, data: &str) -> &[psefo::rows::Row] {
                self.0.rows(data)
            }
        }
        impl psefo::book::Frozen for Kept {
            fn sha(&self, _: &str) -> Option<String> {
                None
            }
        }
        let b = psefo::book::book(vec![("v406".into(), e406.into())], None, true).unwrap();
        let err = psefo::book::verify_datasets(&b, &Kept(rows)).unwrap_err();
        assert!(err.contains("E406"), "expected E406, got {err}");
        hit("E406", "E406");

        // E701: a text prints a word its house never prints
        let e701 = "psefo p\n  en \"We delve.\"\n\nhouse h\n  never \"delve\" because \"Nobody says it.\"\n";
        let err = psefo::book::book(vec![("v701".into(), e701.into())], None, true).err().unwrap();
        assert!(err.contains("E701"), "expected E701, got {err}");
        hit("E701", "E701");
    }

    let all_codes: HashSet<&'static str> = CODES.iter().map(|(c, _)| *c).collect();
    assert_eq!(triggered, all_codes, "missing codes: {:?}", all_codes.difference(&triggered).collect::<Vec<_>>());
}

#[test]
fn signed_interval_division_and_negative_percentage_movements() {
    let i = |a: i64, b: i64| Interval { lo: Exact::Fin(Rat::from_i64(a)), hi: Exact::Fin(Rat::from_i64(b)) };
    // [-10, 20] / [2, 5] = [-5, 10]
    let r1 = i(-10, 20).over(&i(2, 5)).unwrap();
    assert_eq!(r1, i(-5, 10));
    // [-10, -2] / [2, 5] = [-5, -2/5]
    let r2 = i(-10, -2).over(&i(2, 5)).unwrap();
    assert_eq!(r2.lo, Exact::Fin(Rat::from_i64(-5)));
    assert_eq!(r2.hi, Exact::Fin(Rat::from_i64(-2).div(&Rat::from_i64(5)).unwrap()));
    // [-10, -2] / [-5, -1] = [2/5, 10]
    let r3 = i(-10, -2).over(&i(-5, -1)).unwrap();
    assert_eq!(r3.lo, Exact::Fin(Rat::from_i64(2).div(&Rat::from_i64(5)).unwrap()));
    assert_eq!(r3.hi, Exact::Fin(Rat::from_i64(10)));
    // Crossing zero -> None
    assert!(i(1, 2).over(&i(-1, 1)).is_none());
    assert!(i(1, 2).over(&i(0, 5)).is_none());

    // End-to-end: yearly_pop fell from 100 (2024) to 80 (2025):
    // 1. False rise claim in percent must be Verdict::False (not Unproven!).
    // 2. True negative change claim in percent must be Verdict::True!
    let (v, rows) = base_vocab_and_rows();
    let src = "claim bad_rise\n  rise in yearly_pop from year 2024 to year 2025 is 20%\n\nclaim neg_change\n  change in yearly_pop from year 2024 to year 2025 is -20%\n";
    let parsed = parse(src, &v, Some(&rows));
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    let entries = parsed.document.entries();
    let eval = Evaluator::new(&v, &entries, &rows);
    assert_eq!(eval.evaluate(&entries["bad_rise"]).verdict, Verdict::False);
    assert_eq!(eval.evaluate(&entries["neg_change"]).verdict, Verdict::True);
}

#[test]
fn rat_parse_decimal_rejects_huge_exponents() {
    assert!(Rat::parse_decimal("1e999999999").is_none());
    assert!(Rat::parse_decimal("1e-999999999").is_none());
    assert!(Rat::parse_decimal("1.23e2147483647").is_none());
    assert!(Rat::parse_decimal("1.23e-2147483648").is_none());
    assert_eq!(Rat::parse_decimal("1.25e2"), Some(Rat::from_i64(125)));
}

#[test]
fn count_percent_on_empty_set_is_unproven() {
    let (v, rows) = base_vocab_and_rows();
    // All 3 cities excluded via `where pop > 99999` -> empty filtered set -> total == 0
    let src = "claim empty_pct\n  0% of cities where pop > 99999\n  have pop > 0\n";
    let parsed = parse(src, &v, Some(&rows));
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    let entries = parsed.document.entries();
    let eval = Evaluator::new(&v, &entries, &rows);
    let ans = eval.evaluate(&entries["empty_pct"]);
    assert_eq!(ans.verdict, Verdict::Unproven, "empty set percentage must be Unproven, not 0%: {ans:?}");
}

#[test]
fn condition_previous_percent_evaluates_and_roundtrips() {
    let (v, rows) = base_vocab_and_rows();
    // 2023->2024: 100->100 (0%), 2024->2025: 100->80 (fall 20%)
    let src = "claim prev_pct\n  some years\n  have fall in yearly_pop from the previous year >= 20%\n";
    let parsed = parse(src, &v, Some(&rows));
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    let formatted = format(&parsed.document, &v, Some(&rows));
    assert!(formatted.contains(">= 20%"), "formatted lost %: {formatted}");
    let reparsed = parse(&formatted, &v, Some(&rows));
    assert_eq!(reparsed.document.entries(), parsed.document.entries());
    let entries = parsed.document.entries();
    let eval = Evaluator::new(&v, &entries, &rows);
    assert_eq!(eval.evaluate(&entries["prev_pct"]).verdict, Verdict::True);

    // 25% fall did not occur -> False (2023 is open because no previous year, 2024 is 0%, 2025 is 20%)
    // Using `%` on a `%` measure in Condition::Previous must be refused with E207
    assert_eq!(
        first_parse_code("claim bad_prev\n  some years\n  have rise in yearly_share from the previous year > 5%\n", &v, &rows),
        "E207"
    );
}

#[test]
fn indirect_derived_measure_cycle_caught_by_rules_and_eval_guarded() {
    use psefo::model::{Derived, DerivedOp, DerivedPart, Measure, When};
    let (mut v, rows) = base_vocab_and_rows();
    let make_derived = |dep: &str| Measure {
        data: String::new(),
        joins: vec![],
        only: None,
        column: None,
        ratio: None,
        sum: None,
        distinct: None,
        rows: false,
        leader: None,
        derived: Some(Derived {
            left: DerivedPart { scalar: Scalar { measure: dep.into(), only: None }, over: None },
            op: DerivedOp::Minus,
            right: DerivedPart { scalar: Scalar { measure: dep.into(), only: None }, over: None },
        }),
        unit: "people".into(),
        unit_names: Default::default(),
        base: None,
        period: When::Named("p".into()),
        rounded: None,
        absent: None,
        partial: None,
        name: IndexMap::from([("en".into(), dep.into())]),
    };
    v.measures.insert("m_a".into(), make_derived("m_b"));
    v.measures.insert("m_b".into(), make_derived("m_a"));
    let claim = parse("claim cyc\n  m_a of \"Alfa\" in cities\n  is 0", &v, Some(&rows));
    assert!(claim.problems.is_empty(), "{:?}", claim.problems);
    let entries = claim.document.entries();
    let diags = rules::diagnose(&v, &entries, &entries["cyc"]);
    assert!(diags.iter().any(|d| d.code == "E209"), "expected E209 cycle diagnostic, got {diags:?}");
    let ans = Evaluator::new(&v, &entries, &rows).evaluate(&entries["cyc"]);
    assert_eq!(ans.result, "refused");
}

#[test]
fn prints_include_exact_and_sort_after_nfc_and_format_preserves_decimals() {
    // 1. prints::claim distinguishes differing `exact` strings even when f64 rounds identically
    let base = Entry {
        kind: Kind::Number,
        value: Some(json!(1e20)),
        exact: Some("100000000000000000001".into()),
        decimals: Some(0),
        ..Entry::default()
    };
    let other = Entry { exact: Some("100000000000000000002".into()), ..base.clone() };
    assert_ne!(prints::claim(&base), prints::claim(&other));

    // 2. NFC vs NFD keys that invert raw byte order ("e\u{0301}" < "f" in UTF-8, "\u{00e9}" > "f")
    let (v, rows) = base_vocab_and_rows();
    let mut at_nfc = IndexMap::new();
    at_nfc.insert("f".into(), json!("1"));
    at_nfc.insert("\u{00e9}".into(), json!("2"));
    let mut at_nfd = IndexMap::new();
    at_nfd.insert("f".into(), json!("1"));
    at_nfd.insert("e\u{0301}".into(), json!("2"));
    let e_nfc = Entry {
        kind: Kind::Number,
        value: Some(json!(1)),
        claim: Some(Claim::Value {
            of: Quantity {
                summary: None,
                scalar: Scalar { measure: "pop".into(), only: None },
                at: Some(at_nfc),
                over: None,
                scope: None,
                except: vec![],
                subset: vec![],
                top: None,
            },
            is: None,
            text: None,
        }),
        ..Entry::default()
    };
    let e_nfd = Entry {
        claim: Some(Claim::Value {
            of: Quantity {
                summary: None,
                scalar: Scalar { measure: "pop".into(), only: None },
                at: Some(at_nfd),
                over: None,
                scope: None,
                except: vec![],
                subset: vec![],
                top: None,
            },
            is: None,
            text: None,
        }),
        ..e_nfc.clone()
    };
    assert_eq!(prints::claim(&e_nfc), prints::claim(&e_nfd));

    // 3. Use::bounds expands terms inside Quantity bounds
    let parsed_bound =
        parse("claim b\n  pop of \"Alfa\" in cities\n  is >= (pop of all cities where meets big)\n", &v, Some(&rows));
    assert!(parsed_bound.problems.is_empty(), "{:?}", parsed_bound.problems);
    let used = rules::Use::of(parsed_bound.document.entries()["b"].claim.as_ref().unwrap(), &v.terms);
    assert!(used.terms.contains("big"), "Use::bounds must collect terms inside Quantity bounds: {used:?}");

    // 4. format preserves explicit `decimals` alongside `exact`
    let parsed_dec = parse("claim d\n  pop of all cities\n  is 100000000000000000001 decimals 2\n", &v, Some(&rows));
    assert!(parsed_dec.problems.is_empty(), "{:?}", parsed_dec.problems);
    let text = format(&parsed_dec.document, &v, Some(&rows));
    assert!(text.contains("decimals 2"), "format dropped decimals on exact number: {text}");
}

#[test]
fn deserialized_ast_edge_cases_do_not_panic() {
    let (v, rows) = base_vocab_and_rows();
    // Top.n == 0
    let top_zero = Entry {
        kind: Kind::Number,
        value: Some(json!(1000)),
        decimals: Some(0),
        claim: Some(Claim::Value {
            of: Quantity {
                summary: None,
                scalar: Scalar { measure: "pop".into(), only: None },
                at: None,
                over: Some("cities".into()),
                scope: None,
                except: vec![],
                subset: vec![],
                top: Some(Top { n: 0, by: Scalar { measure: "pop".into(), only: None }, bottom: false }),
            },
            is: None,
            text: None,
        }),
        ..Entry::default()
    };
    let mut entries = IndexMap::new();
    entries.insert("tz".into(), top_zero.clone());
    assert!(rules::diagnose(&v, &entries, &top_zero).iter().any(|d| d.code == "E401"));
    let ans = Evaluator::new(&v, &entries, &rows).evaluate(&top_zero);
    assert_eq!(ans.result, "refused");

    // Empty Condition::Row
    let empty_row = Entry {
        kind: Kind::Fact,
        claim: Some(Claim::Some {
            set: Set { over: "cities".into(), scope: None, except: vec![], subset: vec![] },
            conditions: vec![Condition::Row { row: vec![] }],
        }),
        ..Entry::default()
    };
    entries.insert("er".into(), empty_row.clone());
    assert!(rules::diagnose(&v, &entries, &empty_row).iter().any(|d| d.code == "E210"));
    let ans2 = Evaluator::new(&v, &entries, &rows).evaluate(&empty_row);
    assert_eq!(ans2.result, "refused");
    let _ = Bounds::default();
    let _ = Operand::Exact { exact: "1".into() };
}
