//! The prose of a book reaches the tree: chapters, their psefos in order, and every language.
use psefo::book::{book, published, tree};

const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  label city\n  size 2\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n";
const LOANS: &str = "psefo loans.alfa\n\n  claim alfa\n    loans of \"Alfa\" in cities\n    is 9100\n\n  pt\n    Alfa emprestou {alfa} livros.\n\n    Foi em 2022.\n\n  en\n    Alfa lent {alfa} books.\n\n    That was in 2022.\n";
const INTRO: &str = "section intro\n  en \"Introduction\"\n  pt \"Introdução\"\n  contains loans.alfa\n";

fn read(files: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    book(files.iter().map(|(f, t)| (f.to_string(), t.to_string())).collect(), None, true).and_then(|b| tree(&b))
}

#[test]
fn chapters_and_texts_are_in_the_tree() {
    let t = read(&[("vocab.psefo", VOCAB), ("intro.psefo", INTRO), ("alfa.psefo", LOANS)]).unwrap();
    assert_eq!(t["sections"]["intro"]["contains"], serde_json::json!(["loans.alfa"]));
    assert_eq!(t["sections"]["intro"]["titles"]["pt"], "Introdução");
    let p = &t["psefos"]["loans.alfa"];
    assert_eq!(p["claims"], serde_json::json!(["alfa"]));
    assert_eq!(p["texts"]["pt"], "Alfa emprestou {alfa} livros.\n\nFoi em 2022.");
    assert_eq!(p["texts"]["en"], "Alfa lent {alfa} books.\n\nThat was in 2022.");
    assert_eq!(t["numbers"]["alfa"]["value"], 9100);
    assert_eq!(published(t.clone())["psefos"], t["psefos"]);
}

#[test]
fn claims_without_prose_keep_their_tree() {
    let t = read(&[("vocab.psefo", VOCAB)]).unwrap();
    assert!(t.get("sections").is_none() && t.get("psefos").is_none());
}

#[test]
fn a_claim_named_in_two_psefos_is_refused() {
    let again = LOANS.replace("psefo loans.alfa", "psefo loans.again");
    let e = read(&[("vocab.psefo", VOCAB), ("alfa.psefo", LOANS), ("again.psefo", &again)]).unwrap_err();
    assert!(e.contains("claim alfa of psefo loans.again is already in alfa.psefo"), "{e}");
}

#[test]
fn a_chapter_names_only_psefos_that_exist() {
    let e = read(&[("intro.psefo", INTRO)]).unwrap_err();
    assert!(e.contains("there is no psefo \"loans.alfa\""), "{e}");
}

fn law(cited: &str, title_en: &str) -> String {
    format!(
        "psefo law\n\n  cited law.number {cited}\n    source \"Law 12.527, of 2011\"\n\n  figure shows loans by city\n    pt \"Livros, Lei {{law.number}}\"{title_en}\n\n  pt\n    A Lei {{law.number}} vale.\n\n  en\n    Law {{law.number}} is in force.\n"
    )
}

#[test]
fn the_words_of_a_source_are_kept_as_written() {
    let text = law("\"12.527\"", "\n    en \"Books, Law {law.number}\"");
    let files = [("vocab.psefo", VOCAB), ("law.psefo", text.as_str())];
    let t = read(&files).unwrap();
    assert_eq!(t["numbers"]["law.number"]["value"], "12.527");
    assert_eq!(t["psefos"]["law"]["figures"][0]["titles"]["en"], "Books, Law {law.number}");
    let b = book(files.iter().map(|(f, t)| (f.to_string(), t.to_string())).collect(), None, true).unwrap();
    assert_eq!(psefo::format(&b.read[1].document, &b.vocabulary, None), text);
    assert!(psefo::book::not_checked(&b).unwrap().contains("1 cited"));
    assert!(!psefo::book::not_checked(&b).unwrap().contains("date"));
}

#[test]
fn a_figure_speaks_every_language_and_types_no_number() {
    let missing = law("\"12.527\"", "");
    assert!(read(&[("vocab.psefo", VOCAB), ("law.psefo", &missing)]).unwrap_err().contains("E301"));
    let typed = law("\"12.527\"", "\n    en \"Books, 9100\"");
    assert!(read(&[("vocab.psefo", VOCAB), ("law.psefo", &typed)]).unwrap_err().contains("E305"));
    // nothing, and a day written as words, which may be two days
    for cited in ["\" \"", "\"04/10/2026\"", "\"2026-10-04\"", "\"4.10.2026\""] {
        assert!(read(&[("vocab.psefo", VOCAB), ("law.psefo", &law(cited, ""))]).unwrap_err().contains("E002"), "{cited}");
    }
}
