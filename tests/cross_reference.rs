//! Things with a name of their own (a law, a party), how one relates to another, and the texts that say so.
use psefo::{Vocabulary, format, parse};

const ACTS: &str = r#"kind mp
  name pt "Medida Provisória" en "Provisional Measure"
  short "MP"
  number pt "nº" en "No."
  also "M.P."

kind lei
  name pt "Lei" en "Law"
  short pt "Lei" en "Law"

kind partido
  name pt "Partido" en "Party"

relation alterou
  from mp to mp, lei
  says pt "alterou" en "amended"
  inverse alterada_por pt "foi alterada por" en "was amended by"

thing mp_x is mp "1.000/2020"
  also "MP do Exemplo"
  source "Diário Oficial"
  link "https://example.org/x" accessed 2026-12-01
  alterou "Medida Provisória nº 900/2019", lei_z

thing mp_y is mp "900/2019"
  source "Diário Oficial"

thing lei_z is lei "14.026"
  source "Diário Oficial"

thing abc is partido "ABC"
  source "Registro"
"#;
fn text(pt: &str, en: &str) -> String {
    format!("{ACTS}\npsefo p\n\n  pt\n    {pt}\n\n  en\n    {en}\n")
}
fn codes(source: &str) -> Vec<(&'static str, String)> {
    parse(source, &Vocabulary::default(), None).problems.into_iter().map(|p| (p.code, p.message)).collect()
}
fn refused(source: &str, code: &str, says: &str) {
    let all = codes(source);
    assert!(all.iter().any(|(c, m)| *c == code && m.contains(says)), "{code} {says}: {all:?}");
}
fn tree(files: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let files = files.iter().map(|(f, t)| ((*f).to_owned(), (*t).to_owned())).collect();
    psefo::book::tree(&psefo::book::book(files, None, false)?)
}

#[test]
fn it_is_written_back_as_it_was() {
    let read = parse(ACTS, &Vocabulary::default(), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(format(&read.document, &Vocabulary::default(), None), ACTS);
}

#[test]
fn the_tree_has_the_words_of_each_language() {
    let pt =
        "A {mp_x} {mp_x.alterou.mp_y} a {mp_y in_full}; o {abc} é o {abc in_full}. A {lei_z} {lei_z.alterada_por.mp_x} a {mp_x}.";
    let en = "{mp_x} {mp_x.alterou.mp_y} {mp_y in_full}; {abc} is the {abc in_full}. {lei_z} {lei_z.alterada_por.mp_x} {mp_x}.";
    let t = tree(&[("a.psefo", &text(pt, en))]).unwrap();
    let said = &t["psefos"]["p"]["texts"];
    assert_eq!(
        said["pt"],
        "A MP 1.000/2020 alterou a Medida Provisória nº 900/2019; o ABC é o Partido ABC. A Lei 14.026 foi alterada por a MP 1.000/2020."
    );
    assert_eq!(
        said["en"],
        "MP 1.000/2020 amended Provisional Measure No. 900/2019; ABC is the Party ABC. Law 14.026 was amended by MP 1.000/2020."
    );
    // by text or by id, the tree says which thing it is
    assert_eq!(t["things"]["mp_x"]["relations"]["alterou"], serde_json::json!(["mp_y", "lei_z"]));
}

#[test]
fn the_vocabulary_may_be_in_another_file_in_any_order() {
    let (acts, rest) = (ACTS.split_at(ACTS.find("thing mp_y").unwrap()), "psefo p\n\n  pt\n    A {mp_x} e a {mp_y}.\n");
    let t = tree(&[("1.psefo", rest), ("2.psefo", acts.1), ("3.psefo", acts.0)]).unwrap();
    assert_eq!(t["psefos"]["p"]["texts"]["pt"], "A MP 1.000/2020 e a MP 900/2019.");
}

#[test]
fn a_title_says_a_thing_too() {
    let source = format!(
        "{ACTS}\nbook b written_in pt contains one\n  title pt \"A {{mp_x}}\"\n\npart one pt \"Da {{mp_y}}\" contains s\n\nsection s pt \"O que fez a {{mp_x}}\" question pt \"E a {{mp_y}}?\" contains p\n\npsefo p\n\n  pt\n    Nada.\n"
    );
    let t = tree(&[("a.psefo", &source)]).unwrap();
    assert_eq!(t["front"]["title"]["pt"], "A MP 1.000/2020");
    assert_eq!(t["parts"]["one"]["titles"]["pt"], "Da MP 900/2019");
    assert_eq!(t["sections"]["s"]["titles"]["pt"], "O que fez a MP 1.000/2020");
    assert_eq!(t["sections"]["s"]["question"]["pt"], "E a MP 900/2019?");
    let wrong = source.replace("O que fez a {mp_x}", "O que fez a {mp_x.alterou.abc}");
    assert!(tree(&[("a.psefo", &wrong)]).unwrap_err().contains("E303"));
}

#[test]
fn what_is_not_declared_is_refused() {
    refused(&text("A {mp_w}.", "{mp_w}."), "E303", "mp_w");
    refused(&text("A {mp_x.alterou.abc}.", "{mp_x.alterou.abc}."), "E303", "nobody declares");
    refused(&text("A {mp_y.alterou.mp_x}.", "{mp_y.alterou.mp_x}."), "E303", "other way round");
    refused(&text("A {mp_x.revogou.mp_y}.", "{mp_x.revogou.mp_y}."), "E303", "revogou");
    refused(&text("A {mp_x in_millions}.", "{mp_x in_millions}."), "E303", "in_full");
    refused(&ACTS.replace("is partido \"ABC\"", "is clube \"ABC\""), "E203", "clube");
    refused(&ACTS.replace("nº 900/2019\"", "nº 901/2019\""), "E203", "901/2019");
    refused(&ACTS.replace("\", lei_z", "\", abc"), "E209", "partido");
    refused(&ACTS.replace("\", lei_z", "\", mp_x"), "E003", "itself");
    refused(&ACTS.replace("\", lei_z", "\", mp_y"), "E204", "mp_y");
    refused(&ACTS.replace("to mp, lei", "to mp, norma"), "E203", "norma");
    refused(&ACTS.replace("is lei \"14.026\"", "is mp \"1000/2020\""), "E204", "mp_x");
    refused(&ACTS.replace("  alterou \"", "  revogou \""), "E203", "revogou");
    refused(&ACTS.replace("  alterou \"", "  alterada_por \""), "E003", "alterou");
    refused(
        &ACTS.replace("thing abc is partido \"ABC\"\n  source \"Registro\"", "thing abc is partido \"ABC\""),
        "E103",
        "source",
    );
}

#[test]
fn a_language_without_the_words_is_told() {
    let source = text("A {mp_x in_full}.", "{mp_x in_full}.").replace(" en \"Provisional Measure\"", "");
    refused(&source, "E301", "\"en\"");
    let source = text("A {mp_x.alterou.mp_y}.", "{mp_x.alterou.mp_y}.").replace("\"alterou\" en \"amended\"", "\"alterou\"");
    refused(&source, "E301", "\"en\"");
}

#[test]
fn languages_say_the_same_things() {
    refused(&text("A {mp_x} e a {mp_y}.", "{mp_x}."), "E301", "mp_y");
    // the two directions of one relation are one relation
    let both = text("A {mp_x} {mp_x.alterou.mp_y} a {mp_y}.", "{mp_y} {mp_y.alterada_por.mp_x} {mp_x}.");
    assert_eq!(codes(&both), vec![]);
}

#[test]
fn an_act_typed_by_hand_is_refused_and_told_its_slot() {
    for typed in ["MP 900/2019", "Medida Provisória nº 900/2019", "medida provisória 900/2019", "M.P. 900/2019"] {
        refused(&text(&format!("A {typed} caiu."), "It fell."), "E307", "{mp_y}");
    }
    refused(&text("A MP 7/2001 caiu.", "It fell."), "E307", "no thing");
    // a word that only ends like the name of a kind, and a kind named without a number
    assert_eq!(codes(&text("A MP caiu, e a lei também.", "It fell.")), vec![]);
    // declared as a plain name, it is one
    let named = text("A MP 7/2001 caiu.", "It fell.") + "\nnamed \"MP 7/2001\"\n";
    assert_eq!(codes(&named), vec![]);
    // no kind with things, nothing to hold the text to
    assert!(codes("psefo p\n\n  pt\n    A MP 900/2019 caiu.\n").iter().all(|(c, _)| *c == "E305"));
}

#[test]
fn a_thing_and_a_claim_do_not_share_a_name() {
    refused(&format!("{ACTS}\ncited mp_x 3\n  source \"R\"\n"), "E204", "mp_x");
}

#[test]
fn a_longer_name_and_braces_that_are_text_are_left_alone() {
    let source = text("O Projeto de Lei é {{mp_x}}.", "It is {{mp_x}}.");
    assert_eq!(codes(&source), vec![]);
    assert_eq!(tree(&[("a.psefo", &source)]).unwrap()["psefos"]["p"]["texts"]["en"], "It is {{mp_x}}.");
    // a kind without things is known, and its name is not the one inside it
    let bill = text("O Projeto de Lei {n} e o Projeto de Lei Z.", "{n}.")
        .replace("psefo p\n", "kind pl\n  name pt \"Projeto de Lei\"\n\npsefo p\n\n  cited n 5\n    source \"R\"\n");
    assert_eq!(codes(&bill), vec![]);
    let typed = bill.replace("Lei Z", "Lei 14.026");
    assert!(codes(&typed).iter().all(|(c, _)| *c == "E305"), "{:?}", codes(&typed));
    refused(&text("A{=mp_x}.", "A{=mp_x}."), "E303", "say it");
}

#[test]
fn a_translator_sees_the_words_and_the_names_to_translate() {
    let source = format!(
        "{ACTS}\nbook b written_in pt contains s\n\nsection s as method pt \"T\" contains p\n\npsefo p\n\n  pt\n    A {{mp_x}} {{mp_x.alterou.mp_y}} a {{mp_y}}.\n"
    );
    let b = psefo::book::book(vec![("a.psefo".into(), source)], None, false).unwrap();
    let all = psefo::translate::missing(&b, &["es".to_owned()], &[]).unwrap();
    assert!(all.iter().any(|s| s.text == "A {1:MP 1.000/2020} {2:alterou} a {3:MP 900/2019}."), "{all:?}");
    assert!(all.iter().any(|s| s.text == "Medida Provisória"));
    assert!(all.iter().any(|s| s.text == "foi alterada por"));
}
