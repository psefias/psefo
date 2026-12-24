//! The structure of a book: what it contains in order, its parts, and what opens each chapter.
use psefo::book::{book, tree};

const BOOK: &str = "book libraries\n  written_in en\n  contains opening, readers, how\n\npart readers\n  en \"Who reads\"\n  pt \"Quem lê\"\n  contains cities, loans\n\nsection opening as presentation\n  en \"Presentation\"\n  pt \"Apresentação\"\n  contains a\n\nsection cities\n  en \"The cities\"\n  pt \"As cidades\"\n  question en \"Where do people read?\" pt \"Onde se lê?\"\n  contains b\n\nsection loans\n  en \"The loans\"\n  pt \"Os empréstimos\"\n  contains c\n\nsection how as method\n  en \"How it was made\"\n  pt \"Como foi feito\"\n  contains d\n";
fn texts() -> String {
    ["a", "b", "c", "d"].map(|p| format!("psefo {p}\n\n  en\n    Words.\n\n  pt\n    Palavras.\n")).join("\n")
}
fn read(structure: &str) -> Result<serde_json::Value, String> {
    let files = vec![("book.psefo".to_owned(), structure.to_owned()), ("texts.psefo".to_owned(), texts())];
    book(files, None, true).and_then(|b| tree(&b))
}

#[test]
fn the_tree_has_the_book_in_order() {
    let t = read(BOOK).unwrap();
    assert_eq!(t["contents"], serde_json::json!(["opening", "readers", "how"]));
    assert_eq!(t["parts"]["readers"]["contains"], serde_json::json!(["cities", "loans"]));
    assert_eq!(t["parts"]["readers"]["titles"]["pt"], "Quem lê");
    assert_eq!(t["sections"]["opening"]["role"], "presentation");
    assert_eq!(t["sections"]["how"]["role"], "method");
    assert!(t["sections"]["cities"].get("role").is_none(), "a section is a chapter unless it says otherwise");
    assert_eq!(t["sections"]["cities"]["question"]["en"], "Where do people read?");
}

#[test]
fn a_book_without_contents_keeps_its_tree() {
    let t = read("book libraries\n  written_in en\n\nsection cities\n  en \"The cities\"\n  contains b\n").unwrap();
    assert!(t.get("contents").is_none() && t.get("parts").is_none());
}

#[test]
fn the_format_keeps_it() {
    let b = book(vec![("b".into(), BOOK.into()), ("t".into(), texts())], None, true).unwrap();
    assert_eq!(psefo::format(&b.read[0].document, &b.vocabulary, None), BOOK);
}

#[test]
fn what_is_written_is_in_the_book_once() {
    let refused = |from: &str, to: &str, why: &str| {
        assert!(BOOK.contains(from), "{from}");
        let e = read(&BOOK.replace(from, to)).unwrap_err();
        assert!(e.contains(why), "{why}: {e}");
    };
    refused("contains cities, loans", "contains cities, lonas", "no section \"lonas\"");
    refused("contains opening, readers, how", "contains opening, readers, haw", "\"haw\"");
    refused("contains opening, readers, how", "contains opening, readers", "section how is not in the book");
    refused("contains cities, loans", "contains cities", "section loans is not in the book");
    refused("contains opening, readers, how", "contains opening, readers, how, loans", "loans is twice in the book");
    refused("  contains d\n", "  contains d, a\n", "psefo a is twice in the book");
    refused("  contains d\n", "  contains a\n", "psefo");
    refused("part readers", "part cities", "cities");
}

#[test]
fn what_opens_a_chapter_speaks_every_language() {
    let refused = |from: &str, to: &str, code: &str| {
        let e = read(&BOOK.replace(from, to)).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused(" pt \"Onde se lê?\"", "", "E301");
    refused("  pt \"Os empréstimos\"\n", "", "E301");
    refused("  pt \"Quem lê\"\n", "", "E301");
    refused("Where do people read?", "Why do 40% read?", "E305");
    refused("as method", "as methods", "E002");
    refused("  pt \"Os empréstimos\"\n", "  it \"I prestiti\"\n", "E002");
}
