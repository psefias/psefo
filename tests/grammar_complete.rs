//! End-to-end tests for derived measures, movements, Kleene `or`, `except`/`where`, `bottom`/`highest`/`lowest`,
//! passages (`psefo`, `section`, `figure`), and `import` declarations.
use psefo::{Evaluator, MemoryRows, Row, Verdict, Vocabulary, format, parse};
use serde_json::json;
use std::collections::HashMap;

fn rows() -> MemoryRows {
    let mut map: HashMap<String, Vec<Row>> = HashMap::new();
    let mk =
        |v: serde_json::Value| -> Vec<Row> { v.as_array().unwrap().iter().map(|o| o.as_object().unwrap().clone()).collect() };
    map.insert(
        "city".into(),
        mk(json!([
            { "id": 1, "name": "Alfa",    "region": "N", "pop": 1000, "books": 600, "grants": 100 },
            { "id": 2, "name": "Beta",    "region": "N", "pop": 500,  "books": 250, "grants": 50  },
            { "id": 3, "name": "Gama",    "region": "S", "pop": 200,  "books": 180, "grants": 20  },
            { "id": 4, "name": "Delta",   "region": "S", "pop": 800,  "books": 200, "grants": 80  },
            { "id": 5, "name": "Epsilon", "region": "S", "pop": 300,  "books": null, "grants": 30 }
        ])),
    );
    map.insert(
        "series".into(),
        mk(json!([
            { "year": 2020, "state": "X", "births": 100, "deaths": 40, "rate": 20.0 },
            { "year": 2021, "state": "X", "births": 120, "deaths": 45, "rate": 22.5 },
            { "year": 2022, "state": "X", "births": 90,  "deaths": 50, "rate": 18.0 },
            { "year": 2023, "state": "X", "births": 80,  "deaths": 55, "rate": 16.0 },
            { "year": 2020, "state": "Y", "births": 200, "deaths": 80, "rate": 30.0 },
            { "year": 2021, "state": "Y", "births": 195, "deaths": 82, "rate": 29.0 }
        ])),
    );
    MemoryRows(map)
}

const VOCAB: &str = r#"period p
  covers 2026
  name en "2026"

universe cities
  from "city"
  key id
  label name
  size 5
  sizes region "N" 2, "S" 3
  name en "cities"

universe years
  from "series"
  only state "X"
  key year
  size 4
  name en "years"

measure pop
  from "city"
  sum pop
  unit "people"
  during p
  name en "population"

measure books
  from "city"
  sum books
  unit "books"
  during p
  name en "books"

measure grants
  from "city"
  sum grants
  unit "grants"
  during p
  name en "grants"

measure books_per_person
  is books / pop
  unit "books"
  name en "books per person"

measure grant_share
  is grants share_of pop
  unit "%"
  base "population"
  name en "grant share"

measure non_grant_pop
  is pop - grants
  unit "people"
  name en "population without grants"

measure births
  from "series"
  sum births
  unit "births"
  during each year
  name en "births"

measure deaths
  from "series"
  sum deaths
  unit "deaths"
  during each year
  name en "deaths"

measure rate
  from "series"
  value rate
  unit "%"
  base "population"
  during each year
  name en "rate"

measure net_births_2y
  is births over 2 year - deaths over 2 year
  unit "people"
  name en "2-year net births"
"#;

fn eval_one(claim: &str) -> Verdict {
    let r = rows();
    let v_parsed = parse(VOCAB, &Vocabulary::default(), Some(&r));
    assert_eq!(v_parsed.problems, [], "vocab problems");
    let v = v_parsed.document.vocabulary();
    let p = parse(claim, &v, Some(&r));
    assert_eq!(p.problems, [], "parse problems for:\n{claim}");
    // Verify canonical round-trip invariant!
    let formatted = format(&p.document, &v, Some(&r));
    let reparsed = parse(&formatted, &v, Some(&r));
    assert_eq!(reparsed.problems, [], "reparse problems for:\n{formatted}");
    assert_eq!(reparsed.document.entries(), p.document.entries(), "round-trip mismatch for:\n{formatted}");
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &r);
    let (_, entry) = entries.iter().next().expect("at least one entry");
    ev.evaluate(entry).verdict
}

#[test]
fn derived_measures_evaluate_and_round_trip() {
    // Alfa: 600 / 1000 = 0.6
    assert_eq!(eval_one("claim t\n  books_per_person of \"Alfa\" in cities is 0.6\n"), Verdict::True);
    // Alfa: 100 share_of 1000 = 10.0%
    assert_eq!(eval_one("claim t\n  grant_share of \"Alfa\" in cities is 10.0%\n"), Verdict::True);
    // Alfa: 1000 - 100 = 900
    assert_eq!(eval_one("claim t\n  non_grant_pop of \"Alfa\" in cities is 900\n"), Verdict::True);
    // Rolling 2-year window for state X at 2021: (120+100) - (45+40) = 220 - 85 = 135
    assert_eq!(eval_one("claim t\n  net_births_2y of state \"X\", year 2021 is 135\n"), Verdict::True);
}

#[test]
fn movements_and_previous_evaluate_and_round_trip() {
    // State X births: 2020=100 -> 2021=120 => rise of 20 (20.0%)
    assert_eq!(eval_one("claim t\n  rise in births for state \"X\" from year 2020 to year 2021 is 20\n"), Verdict::True);
    assert_eq!(eval_one("claim t\n  rise in births for state \"X\" from year 2020 to year 2021 is 20.0%\n"), Verdict::True);
    // Wrong direction: births fell from 2021 (120) to 2022 (90), so claiming rise is false!
    assert_eq!(eval_one("claim t\n  rise in births for state \"X\" from year 2021 to year 2022 is > 0\n"), Verdict::False);
    // Fall from 2021 (120) to 2022 (90) is 30 (25.0%)
    assert_eq!(eval_one("claim t\n  fall in births for state \"X\" from year 2021 to year 2022 is 25.0%\n"), Verdict::True);
    // Rate (%) moves in points: 2020=20.0 -> 2021=22.5 => rise of 2.5 points
    assert_eq!(eval_one("claim t\n  rise in rate for state \"X\" from year 2020 to year 2021 is 2.5 points\n"), Verdict::True);
    // Compare two movements: X fell 30 (2021->2022) vs Y fell 5 (2020->2021)
    assert_eq!(
        eval_one(
            "claim t\n  fall in births for state \"X\" from year 2021 to year 2022\n  is higher_than\n  fall in births for state \"Y\" from year 2020 to year 2021\n"
        ),
        Verdict::True
    );
    // Previous year condition: state X births fell in 2022 (120->90) and 2023 (90->80), rose in 2021 (100->120)
    assert_eq!(
        eval_one(
            "claim t\n  only year 2022, year 2023\n  of 3 years in year 2021 to 2023\n  have fall in births for state \"X\" from the previous year > 0\n"
        ),
        Verdict::True
    );
}

#[test]
fn kleene_or_disjunction_is_three_valued_sound() {
    // Epsilon has pop=300, books=null:
    // (pop < 400 or books > 500) => true or unproven => TRUE!
    // Cities satisfying (pop >= 800 or books >= 250): Alfa(1000,600)=T, Beta(500,250)=T, Gama(200,180)=F, Delta(800,200)=T, Epsilon(300,null)=F or U = U!
    // So "3 of 5 cities have pop >= 800 or books >= 250" is UNPROVEN (could be 3 or 4).
    assert_eq!(eval_one("claim t\n  3 of 5 cities\n  have pop >= 800 or books >= 250\n"), Verdict::Unproven);
    // Whereas with pop <= 300 on Epsilon: Epsilon is (T or U) = TRUE!
    // Alfa(T), Beta(T), Gama(T), Delta(T), Epsilon(T) => all 5 TRUE!
    assert_eq!(eval_one("claim t\n  all 5 cities\n  have pop <= 300 or books >= 200\n"), Verdict::True);
    // Parenthesized (A and B) or (C and D):
    // Alfa(1000,600): (T and T) = T; Beta(500,250): (F) or (F) = F; Gama(200,180): (F) or (T and T) = T;
    // Delta(800,200): F; Epsilon(300,null): F or (F and U) = F! => exact count = 2 (Alfa, Gama)!
    assert_eq!(
        eval_one("claim t\n  2 of 5 cities\n  have (pop >= 900 and books >= 500) or (pop <= 250 and books >= 150)\n"),
        Verdict::True
    );
}

#[test]
fn except_where_bottom_highest_lowest_work() {
    // Exclude Epsilon (which has null books): remaining 4 cities all have books >= 180
    assert_eq!(eval_one("claim t\n  all 4 cities except \"Epsilon\"\n  have books >= 180\n"), Verdict::True);
    // Sum of pop over cities where pop >= 500: Alfa(1000) + Beta(500) + Delta(800) = 2300
    assert_eq!(eval_one("claim t\n  pop of all cities where pop >= 500 is 2300\n"), Verdict::True);
    // Bottom 2 cities by pop: Gama(200) + Epsilon(300) = 500
    assert_eq!(eval_one("claim t\n  pop of bottom 2 cities by pop is 500\n"), Verdict::True);
    // Highest & lowest summaries:
    assert_eq!(eval_one("claim t\n  highest pop of all cities is 1000\n"), Verdict::True);
    assert_eq!(eval_one("claim t\n  lowest pop of all cities is 200\n"), Verdict::True);
    // Highest books with Epsilon missing -> interval [600, +inf) -> >= 500 is TRUE, = 600 is UNPROVEN!
    assert_eq!(eval_one("claim t\n  highest books of all cities is >= 500\n"), Verdict::True);
    assert_eq!(eval_one("claim t\n  highest books of all cities is 600\n"), Verdict::Unproven);
}

#[test]
fn section_figure_import_and_psefo_passages_work() {
    let r = rows();
    let v_parsed = parse(VOCAB, &Vocabulary::default(), Some(&r));
    let v = v_parsed.document.vocabulary();
    let src = r#"import "vocab.psefo"

section intro
  en "Introduction"
  pt "Introdução"
  contains overview

psefo overview

  claim drop
    fall in births for state "X" from year 2021 to year 2022 is 30

  figure shows births by year from 2020 to 2023

  pt
    # Queda recente

    Em 2022, houve {drop} nascimentos a menos.

  en
    # Recent decline

    In 2022, there were {drop} fewer births.
"#;
    let p = parse(src, &v, Some(&r));
    assert_eq!(p.problems, []);
    let formatted = format(&p.document, &v, Some(&r));
    let reparsed = parse(&formatted, &v, Some(&r));
    assert_eq!(reparsed.problems, [], "reparse problems for:\n{formatted}");
    assert_eq!(format(&reparsed.document, &v, Some(&r)), formatted);
    let entries = p.document.entries();
    assert!(entries.contains_key("drop"));
    let ev = Evaluator::new(&v, &entries, &r);
    assert_eq!(ev.evaluate(&entries["drop"]).verdict, Verdict::True);
}

#[test]
fn boolean_precedence_is_unified_and_roundtrips_without_corruption() {
    let r = rows();
    let v = parse(VOCAB, &Vocabulary::default(), Some(&r)).document.vocabulary();

    // 1. Top-level and parenthesized precedence must agree: `and` binds tighter than `or`.
    let top = parse("claim t\n  all 5 cities\n  have pop >= 900 or pop <= 250 and books >= 500\n", &v, Some(&r));
    let par = parse("claim t\n  all 5 cities\n  have (pop >= 900 or pop <= 250 and books >= 500)\n", &v, Some(&r));
    assert_eq!(top.problems, []);
    assert_eq!(par.problems, []);
    assert_eq!(top.document.entries(), par.document.entries());

    // 2. ((A or B) and C) or D must preserve exact AST across format -> reparse!
    let nested = "claim t\n  all 5 cities\n  have ((pop >= 900 or books >= 250) and grants >= 50) or pop <= 200\n";
    let p1 = parse(nested, &v, Some(&r));
    assert_eq!(p1.problems, []);
    let fmt1 = format(&p1.document, &v, Some(&r));
    let p2 = parse(&fmt1, &v, Some(&r));
    assert_eq!(p2.problems, [], "reparse failed:\n{fmt1}");
    assert_eq!(p2.document.entries(), p1.document.entries(), "AST drifted on round-trip:\n{fmt1}");
    assert_eq!(format(&p2.document, &v, Some(&r)), fmt1);

    // 3. Top-level `(A or B) and C` in `have` and `where` must keep parens on format -> reparse!
    let top_or_and = "claim t\n  pop of all cities where (pop >= 900 or pop <= 200) and grants >= 20 is 1200\n";
    assert_eq!(eval_one(top_or_and), Verdict::True);
}

#[test]
fn grammar_review_edge_cases_and_hardening() {
    let r = rows();
    let v = parse(VOCAB, &Vocabulary::default(), Some(&r)).document.vocabulary();

    // `row` at column 3 inside a claim is no longer hijacked by legacy inline row lexing.
    let p_row = parse("claim t\n  some cities have some\n  row (pop >= 100)\n", &v, Some(&r));
    assert_eq!(p_row.problems, [], "col-3 row should parse cleanly: {:?}", p_row.problems);

    // `limits = operand "to" operand` directly after `is` with `value_of` and `(quantity)`.
    let p_range = parse(
        "claim lo\n  pop of \"Gama\" in cities is 200\n\nclaim hi\n  pop of \"Alfa\" in cities is 1000\n\nclaim mid\n  pop of \"Beta\" in cities is value_of lo to value_of hi\n\nclaim mid2\n  pop of \"Beta\" in cities is (pop of \"Gama\" in cities) to (pop of \"Alfa\" in cities)\n",
        &v,
        Some(&r),
    );
    assert_eq!(p_range.problems, [], "operand range failed: {:?}", p_range.problems);
    let fmt_r = format(&p_range.document, &v, Some(&r));
    assert_eq!(parse(&fmt_r, &v, Some(&r)).document.entries(), p_range.document.entries());

    // Lexer: grouped ordinal (`1_000th`), uppercase scientific notation (`1E3`), reject trailing/double underscores.
    assert_eq!(eval_one("claim t\n  pop of \"Alfa\" in cities is 1E3\n"), Verdict::True);
    assert!(parse("claim t\n  pop of \"Alfa\" in cities is 1_000_\n", &v, Some(&r)).problems.iter().any(|p| p.code == "E001"));
    assert!(parse("claim t\n  pop of \"Alfa\" in cities is 1__000\n", &v, Some(&r)).problems.iter().any(|p| p.code == "E001"));
    assert_eq!(parse("claim t\n  \"Alfa\" is 1_000th highest of 5 cities by pop without_ties\n", &v, Some(&r)).problems, []);

    // Empty `sql`/`query` strings refused (`E103`) so `fmt` never emits unparseable raw blocks.
    let sha = "a".repeat(64);
    assert!(
        parse(&format!("dataset \"d\"\n  source \"S\"\n  rows 1\n  sha256 \"{sha}\"\n  sql \"\"\n"), &v, None)
            .problems
            .iter()
            .any(|p| p.code == "E103")
    );
    assert!(
        parse(&format!("dataset \"d\"\n  source \"S\"\n  rows 1\n  sha256 \"{sha}\"\n  query \"\\n\"\n"), &v, None)
            .problems
            .iter()
            .any(|p| p.code == "E103")
    );
    // `book written_in` validates language tag (`E002`).
    assert!(parse("book b\n  written_in `my lang`\n", &v, None).problems.iter().any(|p| p.code == "E002"));

    // `scene` hardening: verdict requires explicit `state` (`E610`), panel rejects trailing garbage (`E002`), duplicate props (`E204`).
    let no_state = "scene s as verdict\n  claim x\n    pop of \"Alfa\" in cities is 1000\n  statement en \"{x}\"\n  of x\n  caption\n    en\n      Hi {x}\n";
    assert!(parse(no_state, &v, Some(&r)).problems.iter().any(|p| p.code == "E610"));

    let bad_panel = "scene s as hook\n  title en \"Hi\"\n  claim x\n    pop of \"Alfa\" in cities is 1000\n  panel\n    en \"P\"\n    shows x en \"X\"\n    garbage 123\n  caption\n    en\n      Hi {x}\n";
    assert!(parse(bad_panel, &v, Some(&r)).problems.iter().any(|p| p.code == "E002"));

    let dup_title = "scene s as hook\n  title en \"First\"\n  title en \"Second\"\n  caption\n    en\n      Hi\n";
    assert!(parse(dup_title, &v, Some(&r)).problems.iter().any(|p| p.code == "E204"));

    // `Condition::Change` rejects `%` (`E201` on non-`%`, `E207` on `%`); `Claim::Change` rejects `change in percent` on `%` (`E207`).
    assert!(
        parse("claim t\n  some cities have change from pop to books > 10%\n", &v, Some(&r))
            .problems
            .iter()
            .any(|p| p.code == "E201")
    );
    let pct_change = parse(
        "claim t\n  change in percent from rate for state \"X\", year 2020 of state \"X\" to rate for state \"X\", year 2021 of state \"X\" is 10%\n",
        &v,
        Some(&r),
    );
    assert_eq!(pct_change.problems, []);
    let diags = psefo::rules::diagnose(&v, &pct_change.document.entries(), &pct_change.document.entries()["t"]);
    assert!(diags.iter().any(|d| d.code == "E207"), "expected E207, got {diags:?}");
}

#[test]
fn panel_note_and_multi_series_line_figure_roundtrip_and_evaluate() {
    let r = rows();
    let extra_vocab = format!(
        "{VOCAB}\nmeasure births_p\n  from \"series\"\n  sum births\n  unit \"people\"\n  during each year\n  name en \"births\"\n  name pt \"nascimentos\"\n\nmeasure deaths_p\n  from \"series\"\n  sum deaths\n  unit \"people\"\n  during each year\n  name en \"deaths\"\n  name pt \"óbitos\"\n"
    );
    let v = parse(&extra_vocab, &Vocabulary::default(), Some(&r)).document.vocabulary();
    let src = r#"psefo overview
  claim c_births
    births_p for state "X" of year 2020 is 100

  claim c_deaths
    deaths_p for state "X" of year 2020 is 40

  figure shows births_p for state "X" and deaths_p for state "X" by year from 2020 to 2023 as line
    pt "Nascimentos e óbitos"
    en "Births and deaths"

  panel
    pt "Resumo"
    en "Summary"
    shows c_births pt "Nascimentos" en "Births"
    shows c_deaths pt "Óbitos" en "Deaths"
    note pt "Em 2020 foram {c_births} nascimentos." en "In 2020 there were {c_births} births."

  pt
    Em 2020 houve {c_births} nascimentos e {c_deaths} óbitos.

  en
    In 2020 there were {c_births} births and {c_deaths} deaths.
"#;
    let p = parse(src, &v, Some(&r));
    assert_eq!(p.problems, [], "problems: {:?}", p.problems);
    let fmt = format(&p.document, &v, Some(&r));
    assert!(fmt.contains("as line"));
    assert!(fmt.contains("note pt "));
    let reparsed = parse(&fmt, &v, Some(&r));
    assert_eq!(reparsed.problems, [], "reparse problems:\n{fmt}");
    assert_eq!(format(&reparsed.document, &v, Some(&r)), fmt);

    // Multi-series line figure evaluates both series with distinct `Point.measure`.
    let passage = match &p.document.blocks[0].body {
        psefo::model::Body::Psefo(ps) => ps,
        _ => panic!("expected psefo"),
    };
    let entries = p.document.entries();
    let ev = Evaluator::new(&v, &entries, &r);
    let pts = psefo::read::Shows::new(&ev).read_figure(&passage.figures[0]).unwrap();
    assert_eq!(pts.len(), 8);
    assert!(pts.iter().any(|pt| pt.measure.as_deref() == Some("births_p")));
    assert!(pts.iter().any(|pt| pt.measure.as_deref() == Some("deaths_p")));

    // Different units on a multi-series line figure are refused with `E201`.
    let bad_unit = "psefo u\n  figure shows births for state \"X\" and deaths for state \"X\" by year as line\n    en \"Bad\"\n";
    assert!(parse(bad_unit, &v, Some(&r)).problems.iter().any(|x| x.code == "E201"));

    // Panel note rejects loose number with `E305`.
    let bad_note = src.replace("{c_births} nascimentos.", "999 nascimentos.");
    assert!(parse(&bad_note, &v, Some(&r)).problems.iter().any(|x| x.code == "E305"));
}
