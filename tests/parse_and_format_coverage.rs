//! High-value parser, lexer, and canonical formatter tests covering error diagnostics, v0.2 documentary syntax,
//! boolean/range/derived/partial/sum constructs, `psefo` passages, and formatting round-trips.
use psefo::{Vocabulary, format, lexer, parse, parse_without_rows};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn base_header() -> String {
    format!(
        r#"period y2024
  covers 2024 to 2025
  name en "2024-2025"

period y2025
  covers 2025
  name en "2025"

dataset "t"
  source "src"
  rows 10
  sha256 "{SHA}"
  note "frozen snapshot"

universe items
  from "t"
  key id
  label name
  size 5
  key_in "t2" item_id
  lacks 99 "Missing" because "dropped"
  name en "items"

measure pts
  from "t"
  value pts
  unit "points"
  during y2025
  name en "pts"

measure pts24
  from "t"
  value pts24
  unit "points"
  during y2024
  name en "pts24"

measure pct
  from "t"
  ratio (a + b) / c
  unit "%"
  base "total"
  during y2025
  name en "pct"

measure cnt
  from "t"
  count_rows
  unit "rows"
  during y2025
  partial because "sample only" top_by pts
  name en "cnt"

measure winner
  from "t"
  leader_of cand by pts
  unit "text"
  base "valid"
  during y2025
  name en "winner"

measure series
  from "t"
  value v
  unit "units"
  during each year
  name en "series"

measure der_share
  is pts share_of pts24
  unit "%"
  base "pts24"
  name en "der_share"

measure der_ratio
  is series over 2 year / series
  unit "x"
  name en "der_ratio"

measure der_minus
  is pts - pts24
  unit "points"
  name en "der_minus"

term high
  means pts >= 10 or pts <= 2
  name en "high"
  wording en "high", "extreme"

defaults
  source "default source"
  written_by "editor"
"#
    )
}

fn parse_err_codes(src: &str) -> Vec<&'static str> {
    let p = parse_without_rows(src, &Vocabulary::default());
    p.problems.into_iter().map(|x| x.code).collect()
}

#[test]
fn lexer_backtick_identifiers_and_errors() {
    let (ok, _) = lexer::tokens("measure `my col`\n").unwrap();
    assert!(ok.iter().any(|t| t.text == "my col"));
    assert!(lexer::tokens("measure ``\n").is_err());
    assert!(lexer::tokens("measure `unclosed\n").is_err());
}

#[test]
fn parse_and_format_rich_constructs_roundtrip() {
    let src = format!(
        r#"{}
claim c.or_not
  most items have not (pts >= 5 or pts <= 1)

claim c.bool_filter
  pts of active true is 10

claim c.false_filter
  pts of active false is 5

claim c.key_filter
  pts of key 1 in items is 10

claim c.leader_one
  some items have winner is "Alice"

claim c.change_times
  change in times from pts24 of id 1 to pts of id 1 is 2

claim c.change_pct
  change in percent from pts24 of id 1 to pts of id 1 is 50%

claim c.compare_less_eq
  pts of id 1 is lower_than pts of id 2

claim c.compare_eq
  pts of id 1 is equal_to pts of id 2

claim c.move_change
  change in series from year 2024 to year 2025 is 5

claim c.cmp_moves_less
  rise in series from year 2023 to year 2024 is lower_than fall in series from year 2024 to year 2025

claim c.cmp_moves_eq
  rise in series from year 2023 to year 2024 is equal_to rise in series from year 2024 to year 2025

claim c.mean_median
  simple mean pts of all items is 10 decimals 1

claim c.median
  median pts of all items is 10

claim c.count_as_number
  number of 5 items have pts >= 1 is >= 3 as number

claim c.rank_ordinals
  key 1 is 3rd highest of items by pts without_ties

claim c.rank_11th
  key 1 is 11th highest of items by pts without_ties

claim c.rank_4th
  key 1 is 4th highest of items by pts without_ties

claim c.adj_agreed
  adjudication "case-1"
    coders "alice", "bob"
    agreed 2 of 2
    decision "yes"
    min_agreement 80

claim c.printed_num
  pts of id 1 is >= 5
  printed 10

record c.or_not
  false
  at 2026-01-01T00:00:00Z
  engine "0.2.0"

record c.bool_filter
  unproven
  at 2026-01-01T00:00:00Z
  engine "0.2.0"

psefo p1
  claim inner
    pts of id 1 is 10

  en "Escaped {{{{braces}}}} and {{inner}}"
"#,
        base_header()
    );
    let parsed = parse_without_rows(&src, &Vocabulary::default());
    assert!(parsed.problems.is_empty(), "unexpected problems: {:?}", parsed.problems);
    let vocab = parsed.document.vocabulary();
    let formatted = format(&parsed.document, &vocab, None);
    assert!(formatted.contains("ratio (a + b) / c"));
    assert!(formatted.contains("count_rows"));
    assert!(formatted.contains("top_by pts"));
    assert!(formatted.contains("share_of"));
    assert!(formatted.contains("over 2 year"));
    assert!(formatted.contains("agreed 2 of 2"));
    assert!(formatted.contains("lower_than"));
    assert!(formatted.contains("equal_to"));
    assert!(formatted.contains("3rd"));
    assert!(formatted.contains("11th"));
    assert!(formatted.contains("4th"));
    assert!(formatted.contains("defaults"));
    // Verify formatted output parses cleanly again.
    let reparsed = parse_without_rows(&formatted, &Vocabulary::default());
    assert!(reparsed.problems.is_empty(), "reparse problems: {:?}", reparsed.problems);
}

#[test]
fn parse_error_cases_general_and_clauses() {
    let hdr = base_header();
    let cases: Vec<(String, &str)> = vec![
        // Duplicate filter column
        ("claim x\n  pts of id 1, id 2 is 5\n".into(), "E204"),
        // top 0
        ("claim x\n  simple mean pts of top 0 items by pts is 5\n".into(), "E401"),
        // Expected number / limit
        ("claim x\n  pts of id 1 is foo\n".into(), "E103"),
        // Double not
        ("claim x\n  some items have not not pts >= 1\n".into(), "E002"),
        // % in non-% measure
        ("claim x\n  some items have pts >= 10%\n".into(), "E201"),
        // Wrong total in count
        ("claim x\n  3 of 99 items have pts >= 1\n".into(), "E212"),
        // Undeclared scope total in count
        ("claim x\n  3 of 4 items in region \"N\" have pts >= 1\n".into(), "E212"),
        // % in count without percent of
        ("claim x\n  number of items have pts >= 1 is >= 10%\n".into(), "E201"),
        // Rank errors: bad ordinal, 0th ordinal, bad order
        ("claim x\n  key 1 is foo highest of items by pts without_ties\n".into(), "E002"),
        ("claim x\n  key 1 is 0th highest of items by pts without_ties\n".into(), "E003"),
        ("claim x\n  key 1 is 1st middle of items by pts without_ties\n".into(), "E002"),
        // Movement & change missing is
        ("claim x\n  rise in series from year 2024 to year 2025\n".into(), "E103"),
        ("claim x\n  change in points from pts24 of id 1 to pts of id 1\n".into(), "E103"),
        // Empty claim
        ("claim x\n".into(), "E103"),
        // Measure errors: bad op in derived, unknown body, absent != 0
        ("measure bad_d\n  is pts plus pts24\n  unit \"u\"\n".into(), "E002"),
        ("measure bad_m\n  from \"t\"\n  bogus x\n  unit \"u\"\n  during y2025\n".into(), "E002"),
        ("measure bad_a\n  from \"t\"\n  value x\n  unit \"u\"\n  during y2025\n  absent is 5 because \"x\"\n".into(), "E003"),
        // Term with disallowed `not`
        ("term bad_t\n  means not pts >= 1\n  name en \"bad\"\n".into(), "E003"),
        // Period bad date
        ("period bad_p\n  covers foo\n".into(), "E002"),
        // Record bad verdict
        ("record c1\n  maybe\n  at 2026-01-01T00:00:00Z\n  engine \"0.2.0\"\n".into(), "E002"),
        // Missing required clauses on cited / unchecked / queried / editorial / prelude
        ("cited c1\n  2026-01-01\n".into(), "E103"),
        ("unchecked u1\n".into(), "E103"),
        ("queried q1 1\n  source \"s\"\n".into(), "E103"),
        ("editorial e1 1\n".into(), "E103"),
        ("prelude \"p1\"\n".into(), "E103"),
        // Dataset duplicate clauses
        (
            format!("dataset \"d2\"\n  source \"s\"\n  rows 1\n  sha256 \"{SHA}\"\n  sql\n    SELECT 1\n  sql\n    SELECT 2\n"),
            "E204",
        ),
        (
            format!("dataset \"d3\"\n  source \"s\"\n  rows 1\n  sha256 \"{SHA}\"\n  collection \"a\"\n  collection \"b\"\n"),
            "E204",
        ),
        (format!("dataset \"d4\"\n  source \"s\"\n  rows 1\n  sha256 \"{SHA}\"\n  rule \"a\"\n  rule \"b\"\n"), "E204"),
        (format!("dataset \"d5\"\n  source \"s\"\n  rows 1\n  sha256 \"{SHA}\"\n  query \"a\"\n  query \"b\"\n"), "E204"),
        // Psefo passage errors: duplicate language, duplicate inner claim, unexpected block, trailing token
        ("psefo px\n  en \"hi\"\n  en \"dup\"\n".into(), "E204"),
        ("psefo px2\n  claim a\n    pts of id 1 is 1\n\n  claim a\n    pts of id 1 is 2\n\n  en \"hi {a}\"\n".into(), "E204"),
        ("psefo px3\n  period bogus\n    covers 2025\n".into(), "E002"),
        ("psefo px4\n  en \"hi\" extra\n".into(), "E002"),
        // Unexpected trailing token on block
        ("period y99\n  covers 2025\n  bogus_token\n".into(), "E002"),
        // Non-whole integer where integer expected
        (format!("dataset \"d6\"\n  source \"s\"\n  rows 1.5\n  sha256 \"{SHA}\"\n"), "E002"),
        (format!("dataset \"d7\"\n  source \"s\"\n  rows foo\n  sha256 \"{SHA}\"\n"), "E002"),
    ];
    for (snippet, expected_code) in cases {
        let full = format!("{hdr}\n{snippet}");
        let codes = parse_err_codes(&full);
        assert!(codes.contains(&expected_code), "snippet:\n{snippet}\nexpected {expected_code}, got {codes:?}");
    }
    // Entity name lookup without rows using strict `parse(..., None)` triggers E211.
    let need_rows = format!("{hdr}\nclaim x\n  \"Alpha\" is 1st highest of items by pts without_ties\n");
    let p_strict = parse(&need_rows, &Vocabulary::default(), None);
    assert!(p_strict.problems.iter().any(|p| p.code == "E211"), "got: {:?}", p_strict.problems);
}

#[test]
fn parse_error_cases_documentary_claims() {
    let cases: Vec<(String, &str)> = vec![
        // Quote duplicates & missing required clauses
        (format!("claim q1\n  quote \"a\" in \"d\" in \"d2\" text_sha256 \"{SHA}\"\n"), "E204"),
        (format!("claim q2\n  quote \"a\" in \"d\" text_sha256 \"{SHA}\" text_sha256 \"{SHA}\"\n"), "E204"),
        (format!("claim q3\n  quote \"a\" in \"d\" text_sha256 \"{SHA}\" normalize normalize\n"), "E204"),
        (format!("claim q4\n  quote \"a\" in \"d\" text_sha256 \"{SHA}\" offset 1 offset 2\n"), "E204"),
        (format!("claim q5\n  quote \"a\" text_sha256 \"{SHA}\"\n"), "E103"),
        ("claim q6\n  quote \"a\" in \"d\"\n".into(), "E103"),
        // Absence duplicates, missing fields, bad URL
        (format!("claim a1\n  absence \"x\"\n    searched \"q\" url \"https://a\" url \"https://b\" sha256 \"{SHA}\" at 2026-01-01\n"), "E204"),
        (format!("claim a2\n  absence \"x\"\n    searched \"q\" url \"https://a\" sha256 \"{SHA}\" sha256 \"{SHA}\" at 2026-01-01\n"), "E204"),
        (format!("claim a3\n  absence \"x\"\n    searched \"q\" url \"https://a\" sha256 \"{SHA}\" at 2026-01-01 at 2026-01-02\n"), "E204"),
        (format!("claim a4\n  absence \"x\"\n    searched \"q\" url \"https://a\" sha256 \"{SHA}\" at 2026-01-01 in \"d1\" in \"d2\"\n"), "E204"),
        (format!("claim a5\n  absence \"x\"\n    searched \"q\" sha256 \"{SHA}\" at 2026-01-01\n"), "E103"),
        (format!("claim a6\n  absence \"x\"\n    searched \"q\" url \"ftp://bad\" sha256 \"{SHA}\" at 2026-01-01\n"), "E003"),
        ("claim a7\n  absence \"x\"\n    searched \"q\" url \"https://a\" at 2026-01-01\n".into(), "E103"),
        (format!("claim a8\n  absence \"x\"\n    searched \"q\" url \"https://a\" sha256 \"{SHA}\"\n"), "E103"),
        (format!("claim a9\n  absence \"x\"\n    searched \"q\" url \"https://a\" sha256 \"{SHA}\" at 2026-01-01\n    reason \"r1\"\n    reason \"r2\"\n"), "E204"),
        ("claim a10\n  absence \"x\"\n    reason \"no searches\"\n".into(), "E103"),
        // Reference duplicates, missing fields, bad URL
        (format!("claim r1\n  reference \"C\" doi \"10.1/a\" doi \"10.1/b\" snapshot_sha256 \"{SHA}\"\n"), "E204"),
        (format!("claim r2\n  reference \"C\" url \"https://a\" url \"https://b\" snapshot_sha256 \"{SHA}\"\n"), "E204"),
        (format!("claim r3\n  reference \"C\" url \"ftp://bad\" snapshot_sha256 \"{SHA}\"\n"), "E003"),
        (format!("claim r4\n  reference \"C\" doi \"10.1/a\" snapshot_sha256 \"{SHA}\" snapshot_sha256 \"{SHA}\"\n"), "E204"),
        (format!("claim r5\n  reference \"C\" doi \"10.1/a\" snapshot_sha256 \"{SHA}\" accessed 2026-01-01 accessed 2026-01-02\n"), "E204"),
        (format!("claim r6\n  reference \"C\" doi \"10.1/a\" snapshot_sha256 \"{SHA}\" in \"d1\" in \"d2\"\n"), "E204"),
        (format!("claim r7\n  reference \"C\" snapshot_sha256 \"{SHA}\"\n"), "E103"),
        ("claim r8\n  reference \"C\" doi \"10.1/a\"\n".into(), "E103"),
        // Adjudication duplicates, missing fields, bad min_agreement
        ("claim j1\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    coders \"c\", \"d\"\n    decision \"y\"\n".into(), "E204"),
        ("claim j2\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    verdicts \"y\", \"y\"\n    verdicts \"n\", \"n\"\n    decision \"y\"\n".into(), "E204"),
        ("claim j3\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    decision \"y\"\n    decision \"n\"\n".into(), "E204"),
        ("claim j4\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    decision \"y\"\n    by \"lead1\"\n    by \"lead2\"\n".into(), "E204"),
        ("claim j5\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    decision \"y\"\n    at 2026-01-01\n    at 2026-01-02\n".into(), "E204"),
        ("claim j6\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    agreed 2 of 2\n    agreed 1 of 2\n    decision \"y\"\n".into(), "E204"),
        ("claim j7\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    decision \"y\"\n    min_agreement 50\n    min_agreement 80\n".into(), "E204"),
        ("claim j8\n  adjudication \"s\"\n    coders \"a\", \"b\"\n    decision \"y\"\n    min_agreement 150\n".into(), "E401"),
        ("claim j9\n  adjudication \"s\"\n    coders \"a\"\n    decision \"y\"\n".into(), "E103"),
        ("claim j10\n  adjudication \"s\"\n    coders \"a\", \"b\"\n".into(), "E103"),
    ];
    for (snippet, expected_code) in cases {
        let codes = parse_err_codes(&snippet);
        assert!(codes.contains(&expected_code), "snippet:\n{snippet}\nexpected {expected_code}, got {codes:?}");
    }
}

#[test]
fn parse_and_format_remaining_clauses_and_idempotence() {
    let mut rows_map = std::collections::HashMap::new();
    rows_map.insert(
        "t".into(),
        vec![
            serde_json::json!({"id": 1, "name": "Alpha", "pts": 10}).as_object().unwrap().clone(),
            serde_json::json!({"id": 2, "name": "Beta", "pts": 20}).as_object().unwrap().clone(),
        ],
    );
    let mem = psefo::MemoryRows(rows_map);

    let src = format!(
        r#"{}
term both_conds
  means pts >= 5 and pts <= 20
  name en "both"

claim c.frac_bound
  pts of id 1 is >= 1 / 2

claim c.prev_change
  some items have change in series from the previous year >= 1

claim c.dec_printed
  pts of id 1 is 10 decimals 2

psefo p_with_entity
  claim inner_ent
    pts of "Alpha" in items is 10

  en "Entity {{inner_ent}}"

psefo p_no_text
  claim inner_only
    pts of id 1 is 10
"#,
        base_header()
    );

    let parsed = parse(&src, &Vocabulary::default(), Some(&mem));
    assert!(parsed.problems.is_empty(), "problems: {:?}", parsed.problems);
    let vocab = parsed.document.vocabulary();
    let fmt1 = format(&parsed.document, &vocab, Some(&mem));
    // Formatting must be strictly idempotent: format(parse(fmt1)) == fmt1.
    let reparsed = parse(&fmt1, &Vocabulary::default(), Some(&mem));
    assert!(reparsed.problems.is_empty(), "reparse problems: {:?}", reparsed.problems);
    let fmt2 = format(&reparsed.document, &reparsed.document.vocabulary(), Some(&mem));
    assert_eq!(fmt1, fmt2);

    // Remaining parser error branches: wrong total with `except`, bad change basis, bad `figure` trailing token,
    // expected string/number error paths.
    let hdr = base_header();
    let extra_errs = [
        ("claim x\n  2 of 5 items except key 1 have pts >= 1\n", "E212"),
        ("claim x\n  change in bogus from pts24 of id 1 to pts of id 1 is 1\n", "E203"),
        ("psefo pf\n  figure shows pts by year extra_tok\n", "E002"),
        ("period bad_name\n  covers 2025\n  name en 123\n", "E002"),
        ("claim bad_pct\n  percentile foo pts of all items is 10\n", "E002"),
    ];
    for (snippet, code) in extra_errs {
        let full = format!("{hdr}\n{snippet}");
        let codes = parse_err_codes(&full);
        assert!(codes.contains(&code), "snippet:\n{snippet}\nexpected {code}, got {codes:?}");
    }
}
