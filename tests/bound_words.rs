//! Words bound to a claim, `{growth: almost tripled}`: the text is refused when the claim does not prove them.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, published, tree, words},
    translate,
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
const VOCAB: &str = r#"period now
  covers 2022

universe cities
  from "city"
  key id
  label name
  size 3

universe years
  from "yearly"
  key year
  size 3

measure books
  from "city"
  value books
  unit "books"
  during now

measure loans
  from "yearly"
  value loans
  unit "books"
  during each year

book library written_in pt
  title
    pt "Biblioteca"

"#;
/// Loans: 10, 20, 29. Books: North 60, South 30, East 10.
fn data() -> Data {
    let row = |s: String| serde_json::from_str::<Row>(&s).unwrap();
    let years = [(2020, 10), (2021, 20), (2022, 29)].map(|(y, n)| row(format!("{{\"city\":1,\"year\":{y},\"loans\":{n}}}")));
    let cities = [(1, "North", 60), (2, "South", 30), (3, "East", 10)]
        .map(|(i, n, b)| row(format!("{{\"id\":{i},\"name\":\"{n}\",\"books\":{b}}}")));
    Data(MemoryRows(HashMap::from([("yearly".to_owned(), years.to_vec()), ("city".to_owned(), cities.to_vec())])))
}
const CLAIMS: &str = r#"
  claim growth
    change in times from loans for year 2020 of city 1 to loans for year 2022 of city 1 is 2.9

  claim rise
    rise in percent from loans for year 2020 of city 1 to loans for year 2021 of city 1 is 100%

  claim steps
    all years except 2020 have rise in loans from the previous year > 0

  claim top
    "North" is 1st highest of cities by books without_ties

  claim second
    "South" is 2nd highest of cities by books without_ties

  claim all
    all cities have books > 5

  claim none
    no cities have books > 100
"#;
fn psefo(claim: &str, language: &str, text: &str) -> String {
    let own = CLAIMS.split("\n\n").find(|c| c.contains(&format!("claim {claim}\n"))).expect(claim).trim_matches('\n');
    let title = format!("    {language} \"Biblioteca\"");
    let vocab = VOCAB.replace("    pt \"Biblioteca\"", &title).replace("written_in pt", &format!("written_in {language}"));
    format!("{vocab}psefo a\n\n{own}\n\n  {language}\n    {text}\n")
}
fn read(text: String) -> Result<psefo::book::Book, String> {
    book(vec![("a.psefo".into(), text)], Some(&data()), false)
}
fn refused(claim: &str, language: &str, text: &str) -> String {
    read(psefo(claim, language, text)).err().unwrap_or_else(|| panic!("accepted: {text}"))
}

#[test]
fn words_the_claim_proves_are_accepted_in_every_language() {
    for (claim, language, text) in [
        ("growth", "pt", "O acervo emprestado {growth: quase triplicou}."),
        ("growth", "pt", "Foi {growth: quase o triplo}."),
        ("growth", "pt", "Cresceu {growth: quase três vezes}."),
        ("growth", "en", "Loans {growth: almost tripled}."),
        ("growth", "es", "Fue {growth: casi el triple}."),
        ("growth", "fr", "C’était {growth: presque le triple}."),
        ("growth", "de", "Es war {growth: fast das Dreifache}."),
        ("rise", "pt", "O número {rise: dobrou}."),
        ("rise", "pt", "O número {rise: subiu}."),
        ("rise", "de", "Die Zahl {rise: stieg}."),
        ("steps", "pt", "O número {steps: cresceu todo ano}."),
        ("steps", "en", "Loans {steps: rose every year}."),
        ("top", "pt", "Norte tem {top: o maior} acervo."),
        ("top", "fr", "Nord a {top: le plus grand} fonds."),
        ("second", "pt", "Sul tem {second: o segundo maior} acervo."),
        ("second", "en", "South has {second: the second-largest} stock."),
        ("second", "de", "Süd hat den {second: zweitgrößten} Bestand."),
        ("all", "pt", "O piso vale em {all: todas} as cidades."),
        ("none", "en", "{none: None} of the cities has more."),
    ] {
        let b = read(psefo(claim, language, text)).unwrap_or_else(|e| panic!("{text}: {e}"));
        let (answers, warnings) = check(&b, &data()).unwrap();
        assert!(answers.values().all(|a| a.verdict == psefo::Verdict::True), "{text}: {answers:?}");
        assert!(!warnings.iter().any(|w| w.contains("strong word") || w.contains("size in")), "{text}: {warnings:?}");
    }
}

#[test]
fn words_the_claim_does_not_prove_are_refused() {
    for (claim, text) in [
        ("growth", "O acervo {growth: dobrou}."),
        ("growth", "Foi {growth: mais que o triplo}."),
        ("rise", "O número {rise: caiu}."),
        ("rise", "O número {rise: subiu todo ano}."),
        ("steps", "O número {steps: caiu todo ano}."),
        ("second", "Sul tem {second: o maior} acervo."),
        ("top", "Norte tem {top: o menor} acervo."),
        ("top", "Norte tem {top: um dos maiores} acervos."),
        ("top", "O piso vale em {top: todas} as cidades."),
        ("all", "O teto vale em {all: nenhuma} cidade."),
    ] {
        let why = refused(claim, "pt", text);
        assert!(why.contains("E308"), "{text}: {why}");
    }
}

#[test]
fn a_word_it_cannot_judge_stays_outside() {
    let why = refused("top", "pt", "Foi {top: o maior fracasso}.");
    assert!(why.contains("E308") && why.contains("\"fracasso\""), "{why}");
    assert!(refused("top", "pt", "Foi {top: a cidade}.").contains("E308"));
    assert!(refused("top", "pt", "Foi {top: }.").contains("E308"));
    assert!(refused("rise", "pt", "O número {rise: não caiu}.").contains("E308"));
    // a number of the words is a number of the text
    assert!(refused("rise", "pt", "O número {rise: subiu 50}.").contains("E30"));
}

#[test]
fn a_word_before_the_braces_does_not_change_what_they_say() {
    for text in [
        "Foi mais que {growth: quase o triplo}.",
        "O número não {rise: dobrou}.",
        "O número quase {rise: dobrou}.",
        "Norte tem o segundo {top: maior} acervo.",
    ] {
        let claim = ["growth", "rise", "top"].into_iter().find(|c| text.contains(&format!("{{{c}:"))).unwrap();
        assert!(refused(claim, "pt", text).contains("E308"), "{text}");
    }
}

#[test]
fn an_unknown_claim_and_one_without_proof_bind_nothing() {
    assert!(refused("top", "pt", "Foi {tops: o maior} de {top}.").contains("E303"));
    let gap = format!("{VOCAB}psefo a\n\n  unchecked x\n    because \"nobody measured it\"\n\n  pt\n    Foi {{x: o maior}}.\n");
    assert!(read(gap).err().unwrap().contains("E308"));
}

#[test]
fn the_reader_gets_the_words_tied_to_their_claim() {
    let b = read(psefo("growth", "pt", "O acervo {growth: quase triplicou} aqui.")).unwrap();
    let want = "O acervo quase triplicou{=growth} aqui.";
    assert_eq!(published(tree(&b).unwrap())["psefos"]["a"]["texts"]["pt"], want);
    let d = words(&b).unwrap();
    assert_eq!(d.psefos()[0].texts["pt"], want);
}

#[test]
fn every_language_binds_the_same_claims() {
    let text = psefo("growth", "pt", "Quase {growth}.").replace("Quase {growth}.", "Foi {growth: quase o triplo}.");
    let why = read(format!("{text}\n  en\n    It was large.\n")).err().unwrap();
    assert!(why.contains("E301"), "{why}");
    let text = text.replace("    pt \"Biblioteca\"", "    pt \"Biblioteca\"\n    en \"Library\"");
    read(format!("{text}\n  en\n    It was {{growth: almost triple}}.\n")).unwrap();
}

#[test]
fn a_translator_gives_the_words_and_the_claim_stays() {
    let b = read(psefo("growth", "pt", "Foi {growth: quase o triplo}.")).unwrap();
    let all = translate::missing(&b, &["en".into()], &[]).unwrap();
    let told = serde_json::to_string(&translate::told(&all, 1000, 1).unwrap()).unwrap();
    assert!(told.contains("{1:quase o triplo}"), "{told}");
    let id = all.iter().find(|s| format!("{s:?}").contains("triplo")).map(|s| s.id.clone()).unwrap();
    let merge = |words: &str| {
        let answer = HashMap::from([(id.clone(), HashMap::from([("en".to_owned(), words.to_owned())]))]);
        let answers: translate::Answers = serde_json::from_value(serde_json::json!(answer)).unwrap();
        translate::merge(&b, &data(), &["en".into()], &answers, None)
    };
    let good = merge("It was {1:almost triple}.").unwrap();
    assert!(good.refused.is_empty(), "{:?}", good.refused);
    assert!(
        good.changed.is_empty() || good.changed.iter().any(|(_, t)| t.contains("{growth: almost triple}")),
        "{:?}",
        good.changed
    );
}
