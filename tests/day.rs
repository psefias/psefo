//! Differences and days, from the text to what a book prints.
use psefo::{book, day};
use serde_json::Value;

const WORDS: &str = "period now\n  covers 2026\n\nuniverse teams\n  from \"t\"\n  key id\n  label name\n  size 2\n\nmeasure points\n  from \"t\"\n  value points\n  unit \"points\"\n  during now\n";
fn tree(claims: &str) -> Result<Value, String> {
    book::tree(&book::book(vec![("w.psefo".into(), WORDS.into()), ("a.psefo".into(), claims.into())], None, true)?)
}
fn margin(a: &str, b: &str) -> psefo::Entry {
    let text = format!("claim x.margin\n  points of \"{a}\" in teams\n  is 1_041 more_than\n  points of \"{b}\" in teams\n");
    let words = psefo::parse(WORDS, &psefo::Vocabulary::default(), None).document.vocabulary();
    psefo::parse_without_rows(&text, &words).document.entries()["x.margin"].clone()
}

#[test]
fn a_day_has_the_form_of_each_language() {
    let all = |d: &str| day::LANGUAGES.map(|l| day::print(d, l).unwrap());
    assert_eq!(all("2026-11-13"), ["13/11/2026", "Nov. 13, 2026", "13/11/2026", "13/11/2026", "13.11.2026"]);
    assert_eq!(all("2026-05-04"), ["04/05/2026", "May 4, 2026", "04/05/2026", "04/05/2026", "04.05.2026"]);
    assert!(day::print("2026-11-13", "it").unwrap_err().contains("pt, en, es, fr, de"));
}
#[test]
fn only_the_days_of_the_calendar_exist() {
    for d in ["2026-12-31", "2024-02-29", "2000-02-29"] {
        assert_eq!(day::problem(d), None, "{d}")
    }
    for d in ["2026-02-29", "1900-02-29", "2026-04-31", "2026-13-01", "2026-00-10", "2026-10-00", "04/10/2026", "2026-1-2", ""] {
        assert!(day::problem(d).is_some_and(|why| why.contains(d)), "{d}")
    }
}
#[test]
fn an_impossible_day_says_its_file_and_line_wherever_it_is() {
    for (text, line) in [
        ("cited x.day 2026-02-30\n  source \"S\"\n", 1),
        ("period q\n  covers 2026-02-30\n", 2),
        ("cited x.a\n  source \"S\" link \"https://a.b\" accessed 2026-02-30\n", 2),
        ("database \"v\"\n  frozen_on 2026-02-30\n", 2),
    ] {
        let why = tree(text).unwrap_err();
        assert!(why.contains(&format!("a.psefo:{line}:")) && why.contains("E003") && why.contains("2026-02-30"), "{why}")
    }
}
#[test]
fn a_cited_day_is_in_the_tree_and_never_has_a_verdict() {
    let t = tree("cited x.day 2026-10-29\n  source \"Public Registry\"\n").unwrap();
    let e = &t["numbers"]["x.day"];
    assert_eq!((e["kind"].as_str(), e["value"].as_str()), (Some("cited"), Some("2026-10-29")));
    assert!(e.get("evaluation").is_none() && e.get("check").is_none() && e.get("record").is_none());
}
/// "Cobalt had 1,041 more than Dune" and "Dune had 1,041 fewer than Cobalt" are one claim, and both print its number: it has no
/// sign. The sides turned are another claim, so a signature given to one never stands for the other.
#[test]
fn the_number_of_a_difference_has_no_side_and_its_claim_has() {
    let (a, b) = (margin("Cobalt", "Dune"), margin("Dune", "Cobalt"));
    assert_eq!((a.number(), b.number()), (Some(1041.0), Some(1041.0)));
    assert_ne!(psefo::prints::claim(&a), psefo::prints::claim(&b));
}
