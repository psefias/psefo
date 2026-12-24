//! A strong word with no statement behind it is a warning, never a refusal.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check},
    strong::{find, sentences},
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
const VOCAB: &str = "universe cities\n  from \"yearly\"\n  key city\n  size 1\n\nmeasure loans\n  from \"yearly\"\n  value loans\n  unit \"books\"\n  during each year\n\n";
fn warnings(psefo: &str) -> Vec<String> {
    let rows = [(2020, 10), (2021, 14), (2022, 6)]
        .map(|(y, n)| serde_json::from_str(&format!("{{\"city\":1,\"year\":{y},\"loans\":{n}}}")).unwrap());
    let d = Data(MemoryRows(HashMap::from([("yearly".to_owned(), rows.to_vec())])));
    let b = book(vec![("a.psefo".into(), format!("{VOCAB}{psefo}"))], Some(&d), false).unwrap();
    check(&b, &d).unwrap().1
}

#[test]
fn four_false_sentences_of_real_books_are_seen() {
    for (text, word) in [
        ("O estado lidera há mais de uma década.", "lidera"),
        ("Caiu pela primeira vez desde a crise.", "pela primeira vez"),
        ("É o maior instrumento setorial do país.", "o maior"),
        ("É o único bioma em que a área cresceu.", "único"),
    ] {
        assert!(find(text, "pt").iter().any(|s| s.word == word && !s.every_step), "{text}");
        let w = warnings(&format!("psefo a\n\n  pt\n    {text}\n"));
        assert!(w.iter().any(|w| w.contains("psefo a") && w.contains(word)), "{w:?}");
    }
}

#[test]
fn every_language_has_its_words() {
    for (language, text) in [
        ("en", "It fell For the First Time."),
        ("es", "Cayó por primera vez."),
        ("fr", "C’est le seul depuis plus d’une décennie."),
        ("de", "Das ist erstmals der größte Wert."),
    ] {
        assert!(!find(text, language).is_empty(), "{language}");
    }
    assert_eq!(find("C’est arrivé depuis plus d’une décennie.", "fr")[0].word, "plus d'une décennie");
}

#[test]
fn part_of_a_word_or_of_a_claim_is_not_the_word() {
    assert!(find("As sempreviva e o maioral de {sempre} chegaram.", "pt").is_empty());
    assert!(find("Era o {a.b} maior.", "pt").is_empty());
    assert!(find("It is new.", "en").is_empty() && find("sempre", "it").is_empty());
}

#[test]
fn a_statement_in_the_sentence_is_enough_and_a_gap_is_not() {
    let cited = "psefo a\n\n  cited a.first\n    source \"Library history\"\n\n  en\n    It opened for the first time in 1900.{=a.first}\n";
    assert!(warnings(cited).is_empty(), "{:?}", warnings(cited));
    // the statement of another sentence does not count
    let other = cited.replace("1900.{=a.first}", "1900. The library is old.{=a.first}");
    assert_eq!(warnings(&other).len(), 1, "{:?}", warnings(&other));
    let gap = "psefo a\n\n  gap a.first \"the year it opened\"\n\n  en\n    It opened for the first time in {a.first}.\n";
    assert_eq!(warnings(gap).len(), 1, "{:?}", warnings(gap));
}

#[test]
fn every_step_needs_a_statement_of_every_step() {
    let two_ends = "psefo a\n\n  claim a.fell\n    change in loans from year 2020 to year 2022 is -4\n\n  en\n    It fell year after year, by {a.fell}.\n";
    let w = warnings_of_steps(two_ends);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("year after year") && w[0].contains("previous"), "{w:?}");
    let steps = "psefo a\n\n  claim a.fell\n    no cities have fall in loans from the previous year > 100\n\n  en\n    It fell year after year.{=a.fell}\n";
    assert!(warnings_of_steps(steps).is_empty(), "{:?}", warnings_of_steps(steps));
}
fn warnings_of_steps(psefo: &str) -> Vec<String> {
    warnings(psefo).into_iter().filter(|w| w.contains("strong word")).collect()
}

#[test]
fn titles_are_read_too() {
    let w = warnings("section one\n  en \"The largest library\"\n  contains a\n\npsefo a\n\n  en\n    Words.\n");
    assert!(w.iter().any(|w| w.contains("section one") && w.contains("the largest")), "{w:?}");
}

#[test]
fn a_sentence_ends_where_a_reader_ends_it() {
    assert_eq!(sentences("See art. 5 of it. It is new! Is it?\n\nYes"), ["See art. 5 of it.", "It is new!", "Is it?", "Yes"]);
    assert_eq!(sentences("It is 1.5 of it.{=a} Next."), ["It is 1.5 of it.{=a}", "Next."]);
}
