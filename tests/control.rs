//! A dataset states a total that somebody else published. Rows that do not add up to it are refused before any claim.
use psefo::{
    MemoryRows, Row, Rows, Verdict,
    book::{Frozen, book, check, recheck, record, tables, tree},
};
use std::collections::HashMap;

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.rows(data)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
const GOOD: [&str; 4] = [
    r#"{"city":1,"year":2022,"people":1000,"area":0.1}"#,
    r#"{"city":2,"year":2022,"people":500,"area":0.2}"#,
    r#"{"city":1,"year":2010,"people":900,"area":0.1}"#,
    r#"{"city":3,"year":2022,"people":null,"area":0.3}"#,
];
fn data(rows: &[&str]) -> Data {
    let cities = rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    let loans = vec![serde_json::from_str(r#"{"city":1,"rate":12}"#).unwrap()];
    Data(MemoryRows(HashMap::from([("cities".to_owned(), cities), ("loans".to_owned(), loans)])))
}
/// The claim reads "loans", which has no people in it: the wrong total is of another table of the same book.
fn text(controls: &str) -> String {
    let sha = "a".repeat(64);
    format!(
        "dataset \"cities\"\n  source \"Library survey\"\n  rows 4\n  sha256 \"{sha}\"\n{controls}  note \"Frozen once.\"\n\nperiod y2022\n  covers 2022\n\nuniverse libraries\n  from \"loans\"\n  key city\n  size 1\n\nmeasure rate\n  from \"loans\"\n  value rate\n  unit \"books\"\n  during y2022\n\nclaim rate.one\n  rate of key 1 in libraries\n  is 12\n"
    )
}
const CONTROL: &str = "  control total people for year 2022 is 1500\n    source \"Census 2022\" link \"https://example.org/census\" accessed 2026-12-24\n";

fn run(controls: &str, rows: &[&str]) -> Result<Verdict, String> {
    let d = data(rows);
    let b = book(vec![("a.psefo".into(), text(controls))], Some(&d), false)?;
    check(&b, &d).map(|(answers, _)| answers["rate.one"].verdict)
}

#[test]
fn rows_that_add_up_are_read() {
    assert_eq!(run(CONTROL, &GOOD), Ok(Verdict::True));
    // decimals are added exactly: 0.1 + 0.2 + 0.3 is 0.6
    let area = "  control total area for year 2022 is 0.6\n    source \"Land office\"\n";
    assert_eq!(run(area, &GOOD), Ok(Verdict::True));
}

#[test]
fn a_wrong_total_refuses_the_whole_book() {
    let wrong = GOOD.map(|r| r.replace("500", "620"));
    let wrong = wrong.each_ref().map(String::as_str);
    assert_eq!(run("", &wrong), Ok(Verdict::True), "without a control nobody sees it");
    let e = run(CONTROL, &wrong).unwrap_err();
    for part in ["E404", "\"cities\"", "people for year 2022", "1620", "1500", "120 more", "Census 2022"] {
        assert!(e.contains(part), "{part}: {e}");
    }
    let less = GOOD.map(|r| r.replace("500", "480"));
    assert!(run(CONTROL, &less.each_ref().map(String::as_str)).unwrap_err().contains("20 less"));

    let d = data(&wrong);
    let b = book(vec![("a.psefo".into(), text(CONTROL))], Some(&d), false).unwrap();
    assert!(tables(&b, &d).unwrap_err().contains("E404"));
    assert!(recheck(&b, &d).unwrap_err().contains("E404"));
    assert!(record(&b, &d, "2026-12-24T12:00:00Z").err().unwrap().contains("E404"));
}

#[test]
fn every_wrong_total_is_said() {
    let e = run(
        "  control total people for year 2022 is 1\n    source \"A\"\n  control total people for year 2010 is 2\n    source \"B\"\n",
        &GOOD,
    )
    .unwrap_err();
    assert_eq!(e.matches("E404").count(), 2, "{e}");
}

#[test]
fn a_total_that_cannot_be_made_is_refused() {
    let refused = |control: &str, rows: &[&str], why: &str| {
        let e = run(control, rows).unwrap_err();
        assert!(e.contains("E404") && e.contains(why), "{why}: {e}");
    };
    refused(&CONTROL.replace("people", "persons"), &GOOD, "no number");
    refused(&CONTROL.replace("2022 is", "1991 is"), &GOOD, "no row");
    refused(CONTROL, &[], "no row");
    refused(CONTROL, &[GOOD[0], r#"{"city":2,"year":2022,"people":"many"}"#], "not a number");
}

#[test]
fn a_control_says_its_number_and_its_source_once() {
    let refused = |control: &str, code: &str| {
        let e = run(control, &GOOD).unwrap_err();
        assert!(e.contains(code), "{control}: {e}");
    };
    refused("  control total people is 1500\n", "E103");
    refused("  control people is 1500\n    source \"Census\"\n", "E002");
    refused("  control total people 1500\n    source \"Census\"\n", "E002");
    refused(&CONTROL.repeat(2), "E204");
    refused(&CONTROL.replace("1500", "0.12345678901234567890123"), "E401");
}

#[test]
fn the_format_and_the_tree_keep_it() {
    let source = text(&CONTROL.replace("1500", "203080756"));
    let b = book(vec![("a.psefo".into(), source)], None, true).unwrap();
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    assert!(once.contains(
        "  control total people for year 2022 is 203_080_756\n    source \"Census 2022\" link \"https://example.org/census\" accessed 2026-12-24\n"
    ), "{once}");
    let again = book(vec![("a.psefo".into(), once.clone())], None, true).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, None), once);
    assert_eq!(
        tree(&b).unwrap()["datasets"]["cities"]["controls"],
        serde_json::json!([{ "column": "people", "only": { "year": 2022 }, "is": 203080756, "source": "Census 2022", "link": "https://example.org/census", "accessed": "2026-12-24" }])
    );
    // a dataset without a control keeps the tree it had
    let plain = book(vec![("a.psefo".into(), text(""))], None, true).unwrap();
    assert!(tree(&plain).unwrap()["datasets"]["cities"].get("controls").is_none());
}
