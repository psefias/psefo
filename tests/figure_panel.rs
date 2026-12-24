//! A figure and a panel say everything in the words of the reader: no name of a column, no unit of another language.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, tree},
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
fn data() -> Data {
    let rows = [r#"{"city":1,"kind":"LARGE","year":2022,"loans":10}"#, r#"{"city":2,"kind":"SMALL","year":2022,"loans":4}"#];
    Data(MemoryRows(HashMap::from([("cities".to_owned(), rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect())])))
}
const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  size 2\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\" pt \"livros\" en \"books\"\n  during y2022\n  name pt \"Empréstimos\"\n  name en \"Loans\"\n";
const PSEFO: &str = "psefo loans.shown\n\n  claim loans.first\n    loans of city 1\n    is 10\n\n  claim loans.second\n    loans of city 2\n    is 4\n\n  figure shows loans by kind over year\n    pt \"Quem empresta\"\n    en \"Who lends\"\n    words kind pt \"Porte\" en \"Size\"\n    words year pt \"Ano\" en \"Year\"\n    says \"LARGE\" pt \"Grande\" en \"Large\"\n    says \"SMALL\" pt \"Pequena\" en \"Small\"\n    note pt \"Só bibliotecas públicas.\" en \"Public libraries only.\"\n\n  panel\n    pt \"Em resumo\"\n    en \"At a glance\"\n    shows loans.first pt \"Livros da primeira\" en \"Books of the first\"\n    shows loans.second pt \"Livros da segunda\" en \"Books of the second\"\n";
fn run(vocabulary: &str, psefo: &str) -> Result<(serde_json::Value, Vec<String>), String> {
    let d = data();
    let b = book(vec![("v.psefo".into(), vocabulary.into()), ("p.psefo".into(), psefo.into())], Some(&d), false)?;
    let warnings = check(&b, &d)?.1;
    Ok((tree(&b)?, warnings))
}

#[test]
fn the_tree_has_every_word() {
    let (t, warnings) = run(VOCAB, PSEFO).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    let p = &t["psefos"]["loans.shown"];
    let f = &p["figures"][0];
    assert_eq!(f["words"]["kind"]["pt"], "Porte");
    assert_eq!(f["says"]["SMALL"]["en"], "Small");
    assert_eq!(f["note"]["en"], "Public libraries only.");
    assert_eq!(t["measures"]["loans"]["unit"], "books");
    assert_eq!(t["measures"]["loans"]["unitNames"]["pt"], "livros");
    assert_eq!(p["panels"][0]["titles"]["pt"], "Em resumo");
    assert_eq!(p["panels"][0]["shows"]["loans.second"]["en"], "Books of the second");
}

#[test]
fn a_raw_word_is_said() {
    let warned = |vocabulary: &str, psefo: &str, why: &str| {
        let (_, w) = run(vocabulary, psefo).unwrap();
        assert!(w.iter().any(|w| w.contains("figure 1 of psefo loans.shown") && w.contains(why)), "{why}: {w:?}");
    };
    warned(&VOCAB.replace("  name en \"Loans\"\n", ""), PSEFO, "measure \"loans\" has no name in \"en\"");
    warned(&VOCAB.replace(" pt \"livros\" en \"books\"", ""), PSEFO, "unit \"books\" of \"loans\" has no words in \"pt\"");
    warned(VOCAB, &PSEFO.replace("    words year pt \"Ano\" en \"Year\"\n", ""), "column \"year\" has no words");
    warned(VOCAB, &PSEFO.replace("    says \"SMALL\" pt \"Pequena\" en \"Small\"\n", ""), "\"SMALL\" is not said");
    // the sign of a percentage is the same in every language
    let (_, w) = run(
        &VOCAB.replace("unit \"books\" pt \"livros\" en \"books\"", "unit \"%\"\n  base \"people\""),
        PSEFO.replace("is 10", "is 10%").replace("is 4", "is 4%").as_str(),
    )
    .unwrap();
    assert!(!w.iter().any(|w| w.contains("unit")), "{w:?}");
}

#[test]
fn a_figure_and_a_panel_speak_every_language_and_type_no_number() {
    let refused = |from: &str, to: &str, code: &str| {
        assert!(PSEFO.contains(from), "{from}");
        let e = run(VOCAB, &PSEFO.replace(from, to)).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused(" en \"Size\"", "", "E301");
    refused(" en \"Small\"", "", "E301");
    refused(" en \"Books of the second\"", "", "E301");
    refused("    en \"At a glance\"\n", "", "E301");
    refused("At a glance", "At a glance, 14", "E305");
    refused("Public libraries only.", "Only 2.", "E305");
    refused("Public libraries only.", "See loans.jsonl.", "E003");
    refused("shows loans.second", "shows loans.third", "E303");
    refused("shows loans.second", "shows loans.first", "E204");
    refused("words kind", "words size", "E203");
    refused("    shows loans.second pt \"Livros da segunda\" en \"Books of the second\"\n", "", "E304");
}

#[test]
fn a_panel_shows_something() {
    let e = run(VOCAB, "psefo p\n\n  panel\n    en \"At a glance\"\n").unwrap_err();
    assert!(e.contains("E103"), "{e}");
}

#[test]
fn the_format_keeps_them_and_words_change_no_print() {
    let d = data();
    let read = |v: &str| book(vec![("v".into(), v.into()), ("p".into(), PSEFO.into())], Some(&d), false).unwrap();
    let b = read(VOCAB);
    assert_eq!(psefo::format(&b.read[0].document, &b.vocabulary, None), VOCAB);
    assert_eq!(psefo::format(&b.read[1].document, &b.vocabulary, None), PSEFO);
    let bare = read(&VOCAB.replace(" pt \"livros\" en \"books\"", ""));
    let entries = b.all.entries();
    let claim = entries["loans.first"].claim.as_ref().unwrap();
    assert_eq!(psefo::prints::measures(&b.vocabulary, claim), psefo::prints::measures(&bare.vocabulary, claim));
}

#[test]
fn a_panel_is_credited() {
    let public = format!(
        "dataset \"cities\"\n  source \"x\"\n  rows 2\n  sha256 \"{}\"\n  public\n    institution pt \"B\" en \"B\"\n    survey pt \"R\" en \"R\"\n    covers 2022\n\n{VOCAB}",
        "a".repeat(64)
    );
    let (t, _) = run(&public, PSEFO).unwrap();
    assert_eq!(t["psefos"]["loans.shown"]["panels"][0]["source"]["en"], "B, R, 2022");
}
