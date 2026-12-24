//! A day inside a sentence is written in full in each language, and it still has its source.
use psefo::book::{book, tree};

const TEXT: &str = "psefo law.signed\n\n  cited law.day 2026-01-01\n    source \"Official Gazette\"\n\n  pt\n    A lei é de {law.day in_full}.\n\n  en\n    The law is of {law.day in_full}.\n";
fn read(text: &str) -> Result<serde_json::Value, String> {
    book(vec![("a.psefo".into(), text.into())], None, true).and_then(|b| tree(&b))
}

#[test]
fn a_cited_day_is_written_in_full() {
    let t = read(TEXT).unwrap();
    assert_eq!(t["psefos"]["law.signed"]["texts"]["pt"], "A lei é de {law.day in_full}.");
    let b = book(vec![("a".into(), TEXT.into())], None, true).unwrap();
    assert_eq!(psefo::format(&b.read[0].document, &b.vocabulary, None), TEXT);
}

#[test]
fn only_a_day_is_written_in_full() {
    let refused = |from: &str, to: &str, code: &str| {
        assert!(TEXT.contains(from), "{from}");
        let e = read(&TEXT.replace(from, to)).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused("cited law.day 2026-01-01", "cited law.day \"art. 5\"", "E210");
    refused("cited law.day 2026-01-01", "cited law.day", "E210");
    refused("The law is of {law.day in_full}", "The law is of {other in_full}", "E303");
    refused("The law is of {law.day in_full}", "The law is of January 1", "E305");
    refused("The law is of {law.day in_full}", "The law is new", "E301");
    refused("{law.day in_full}.\n\n  en", "{law.day in_ful}.\n\n  en", "E303");
}

#[test]
fn a_title_may_have_a_day_too() {
    let table = "\n  figure shows x by y\n    pt \"Até {law.day in_full}\"\n    en \"Until {law.day in_full}\"\n";
    let vocabulary = "period p\n  covers 2026\n\nmeasure x\n  from \"d\"\n  value x\n  unit \"books\"\n  during p\n\n";
    let text = format!("{vocabulary}{}", TEXT.replace("\n  pt\n", &format!("{table}\n  pt\n")));
    read(&text).unwrap();
    assert!(read(&text.replace("2026-01-01", "\"art. 5\"")).unwrap_err().contains("E210"));
}
