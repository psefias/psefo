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
