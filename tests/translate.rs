//! What a book does not say yet in another language, and the answers put in their places.
use psefo::{
    MemoryRows, Row,
    book::{Book, book},
    desk,
    translate::{Answers, By, missing, page, told},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const BOOK: &str = r#"book small
  written_in pt
  contains first
  title pt "Pequeno"

section first as method
  pt "Um"
  contains loans

# who reads it
universe cities
  from "yearly"
  key city
  size 1
  name pt "municípios"

measure loans
  from "yearly"
  value loans
  unit "livros"
  during each year
  name pt "empréstimos"

psefo loans
  title pt "Empréstimos"

  claim a
    loans of city 1, year 2020
    is 4_799

  pt
    Foram {a} livros em 2020, e {a} de novo.

    Um parágrafo sem número.
"#;
fn data() -> MemoryRows {
    let row: Row = json!({"city": 1, "year": 2020, "loans": 4799}).as_object().unwrap().clone();
    MemoryRows(HashMap::from([("yearly".to_owned(), vec![row])]))
}
fn read(text: &str) -> Book {
    book(vec![("a.psefo".into(), text.to_owned())], Some(&data()), false).unwrap_or_else(|e| panic!("{text}\n{e}"))
}
fn merge(b: &Book, into: &[&str], answers: &Value, by: Option<&str>) -> Result<psefo::translate::Merged, String> {
    let answers: Answers = serde_json::from_value(answers.clone()).unwrap();
    let into: Vec<String> = into.iter().map(|l| (*l).to_owned()).collect();
    psefo::translate::merge(b, &data(), &into, &answers, by.map(|name| By { name, day: "2026-12-31" }).as_ref())
}
fn en() -> Vec<String> {
    vec!["en".to_owned()]
}
/// An answer to every segment: the same words with a mark of the language, and what is given for some of them.
fn all(b: &Book, language: &str) -> Value {
    let said = missing(b, &[language.to_owned()], &[]).unwrap();
    said.iter()
        .map(|s| (s.id.clone(), json!({ language: format!("{language} {}", s.text) })))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[test]
fn every_text_is_asked_once_with_the_value_of_its_slots() {
    let said = missing(&read(BOOK), &[], &[]).unwrap();
    let texts: Vec<_> = said.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Pequeno",
            "Um",
            "municípios",
            "empréstimos",
            "livros",
            "Empréstimos",
            "Foram {1:4.799} livros em 2020, e {1:4.799} de novo.",
            "Um parágrafo sem número."
        ]
    );
    assert!(said.iter().all(|s| s.into.iter().eq(["en", "es", "fr", "de"])));
    assert_eq!(said[6].at, "psefo loans texts");
    assert!(missing(&read(BOOK), &["pt".into()], &[]).is_err() && missing(&read(BOOK), &["xx".into()], &[]).is_err());
}

#[test]
fn a_language_enters_whole_and_nothing_else_of_the_book_moves() {
    let b = read(BOOK);
    let r = merge(&b, &["en"], &all(&b, "en"), None).unwrap();
    assert_eq!((r.refused.len(), r.waits.len(), r.entered, r.changed.len()), (0, 0, 8, 1));
    let text = &r.changed[0].1;
    assert!(text.contains("# who reads it") && text.contains("unit \"livros\" pt \"livros\" en \"en livros\""), "{text}");
    assert!(text.contains("en Foram {a} livros em 2020, e {a} de novo."), "{text}");
    let after = read(text);
    assert!(missing(&after, &en(), &[]).unwrap().is_empty());
    // without the new language it is the book it was
    let without = |v: Value| -> Value {
        fn cut(v: Value) -> Value {
            match v {
                Value::Object(o) => o.into_iter().filter(|(k, _)| k != "en").map(|(k, v)| (k, cut(v))).collect(),
                Value::Array(a) => a.into_iter().map(cut).collect(),
                v => v,
            }
        }
        cut(v)
    };
    let mut new = without(psefo::book::tree(&after).unwrap());
    let old = without(psefo::book::tree(&b).unwrap());
    // the unit now says that it is Portuguese
    assert!(new["measures"]["loans"].as_object_mut().unwrap().remove("unitNames").is_some(), "{new:#}");
    assert_eq!(new, old);
}

#[test]
fn a_language_that_is_not_whole_waits() {
    let b = read(BOOK);
    let mut some = all(&b, "en");
    let last = some.as_object().unwrap().keys().next_back().unwrap().clone();
    some.as_object_mut().unwrap().remove(&last);
    let r = merge(&b, &["en"], &some, None).unwrap();
    assert_eq!((r.waits["en"], r.entered, r.changed.len()), (1, 0, 0));
}

#[test]
fn an_answer_with_another_slot_or_another_number_is_refused() {
    let b = read(BOOK);
    let id = &missing(&b, &en(), &[]).unwrap()[6].id.clone();
    for (said, why) in [
        ("There were {1} books in 2020, and {1} again.", ""),
        ("There were {1:4,799} books in 2020, and {1} again.", ""),
        ("There were {1} books in 2020.", "slots"),
        ("There were {1} books in 2020, and {2} again.", "not a slot"),
        ("There were {1} books in 2021, and {1} again.", "numbers"),
        ("There were {1} books in 2020, and {1} again.\n\nMore.", "paragraph"),
        (" ", "empty"),
    ] {
        let mut answers = all(&b, "en");
        answers[id] = json!({ "en": said });
        let r = merge(&b, &["en"], &answers, None).unwrap();
        if why.is_empty() {
            assert!(r.refused.is_empty() && r.waits.is_empty(), "{said}: {:?}", r.refused);
            assert!(r.changed[0].1.contains("There were {a} books in 2020, and {a} again."));
        } else {
            assert!(r.refused.len() == 1 && r.refused[0].contains(why) && r.changed.is_empty(), "{said}: {:?}", r.refused);
        }
    }
    let unknown = merge(&b, &["en"], &json!({ "000000000000": { "en": "x" } }), None).unwrap();
    assert!(unknown.refused[0].contains("does not ask for it"));
}

#[test]
fn a_text_that_changed_is_asked_again_with_what_it_said() {
    let b = read(BOOK);
    let told_by = merge(&b, &["en"], &all(&b, "en"), Some("Tradução")).unwrap().changed.remove(0).1;
    assert!(told_by.contains("translation loans\n  into en from \""), "{told_by}");
    assert!(missing(&read(&told_by), &en(), &[]).unwrap().is_empty());
    let changed = read(&told_by.replace("    Um parágrafo sem número.", "    Outro parágrafo sem número."));
    let asked = missing(&changed, &en(), &[]).unwrap();
    // the print is of the whole text: each of its parts comes back, with the words of now and the translation of before
    let again = asked.iter().find(|s| s.text == "Outro parágrafo sem número.").unwrap();
    assert_eq!(again.said["en"], "en Um parágrafo sem número.");
    assert!(asked.iter().all(|s| s.at.starts_with("psefo loans")), "{asked:?}");
    let answers: Value = asked
        .iter()
        .map(|s| (s.id.clone(), json!({ "en": format!("new {}", s.text) })))
        .collect::<serde_json::Map<_, _>>()
        .into();
    assert!(merge(&changed, &["en"], &answers, None).err().unwrap().contains("--by"));
    let after = merge(&changed, &["en"], &answers, Some("Revisão")).unwrap().changed.remove(0).1;
    let after = read(&after);
    assert!(missing(&after, &en(), &[]).unwrap().is_empty() && desk::warnings(&after).is_empty());
}

#[test]
fn what_other_books_agree_on_is_shown() {
    let other = |title: &str| read(&BOOK.replace("pt \"municípios\"", &format!("pt \"municípios\"\n  name en \"{title}\"")));
    let of = |like: &[Book]| {
        let said = missing(&read(BOOK), &en(), like).unwrap();
        said.into_iter().find(|s| s.text == "municípios").unwrap().said.get("en").cloned()
    };
    assert_eq!(of(&[other("municipalities"), other("municipalities")]).as_deref(), Some("municipalities"));
    assert_eq!(of(&[other("municipalities"), other("cities")]), None);
}

#[test]
fn a_page_has_the_words_asked_for() {
    let said = missing(&read(BOOK), &en(), &[]).unwrap();
    let (first, pages) = page(&said, 4, 1);
    assert_eq!((first.len(), pages), (4, 4));
    let last = told(&said, 4, 4).unwrap();
    assert_eq!((last["segments_left"].as_u64(), last["segments"].as_array().unwrap().len()), (Some(8), 1));
    assert!(told(&said, 4, 5).is_err());
}
