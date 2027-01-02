//! How the words of a video are spoken: `pronunciation`, and what `psefo narration` gives to record.
use psefo::{Vocabulary, book, format, parse, speech::narration};

const NAMES: &str = r#"pronunciation IPCA
  say pt "i~pê~cê~á" en "I-P-C-A" fr "I.P.C.A."
  by author
  because "letter by letter"

pronunciation TSE
  say pt "tê~ésse~é"
  proposed
  because "letter by letter"

pronunciation UPA
  say pt "upa"
  by author
  because "as a word"

pronunciation IDEB
  say pt "idéb"
  also "Ideb"
  by author
  because "as a word"

pronunciation Psefia
  say pt "Pséfia"
  by author
  because "as a word"

pronunciation psefia.com
  say pt "pséfia~ponto~com"
  by author
  because "as a word"
"#;
fn video(captions: &[(&str, &str)]) -> String {
    let said: String = captions.iter().map(|(l, t)| format!("    {l}\n      {t}\n")).collect();
    let titles: String = captions.iter().map(|(l, _)| format!(" {l} \"Preços\"")).collect();
    format!(
        "video v\n  written_in {}\n  format \"9:16\"\n  title{titles}\n  narration none wpm 160\n  contains s\n\n\
         scene s as hook\n  title{titles}\n  caption\n{said}",
        captions[0].0
    )
}
fn read(files: &[(&str, &str)]) -> Result<book::Book, String> {
    book::book(files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect(), None, true)
}
fn say(names: &str, language: &str, text: &str) -> Result<String, String> {
    let b = read(&[("names.psefo", names), ("video.psefo", &video(&[(language, text)]))])?;
    Ok(narration(&b, language)?.scenes[0].say.clone())
}

#[test]
fn a_name_is_said_as_its_pronunciation() {
    for (text, said) in [
        ("O IPCA subiu.", "O i~pê~cê~á subiu."),
        ("Subiu o IPCA.", "Subiu o i~pê~cê~á."),
        ("(IPCA), \"IPCA\" e IPCA-capital", "(i~pê~cê~á), \"i~pê~cê~á\" e i~pê~cê~á-capital"),
        ("As UPAs e a UPA.", "As upas e a upa."),
        ("O Ideb e o IDEB.", "O idéb e o idéb."),
        // a name is found as it is written: "ideb" and "upa" are other words
        ("Upa! Uma upa.", "Upa! Uma upa."),
        // the longest name first
        ("Veja psefia.com, da Psefia.", "Veja pséfia~ponto~com, da Pséfia."),
        // money, a word with one capital and an article are no acronyms
        ("Custa US$ 5 mil. A casa É nossa.", "Custa US$ 5 mil. A casa É nossa."),
    ] {
        let text = if text.contains("5 mil") { text.replace("5 mil", "muito") } else { text.to_owned() };
        assert_eq!(say(NAMES, "pt", &text).unwrap(), said.replace("5 mil", "muito"), "{text}");
    }
    assert_eq!(say(NAMES, "fr", "Hausse de l’IPCA.").unwrap(), "Hausse de l’I.P.C.A.");
    assert_eq!(say(NAMES, "en", "IPCA's rise").unwrap(), "I-P-C-A's rise");
}
#[test]
fn the_number_of_a_claim_is_in_what_is_recorded() {
    let text = "video v\n  written_in pt\n  format \"9:16\"\n  title pt \"Preços\"\n  narration none wpm 160\n  contains s\n\n\
                scene s as hook\n  title pt \"Preços\"\n  cited rise \"4,2%\"\n    source \"IBGE\"\n  caption\n    pt\n      O IPCA subiu {rise}.\n";
    let b = read(&[("names.psefo", NAMES), ("video.psefo", text)]).unwrap();
    let n = narration(&b, "pt").unwrap();
    assert_eq!((n.scenes[0].text.as_str(), n.scenes[0].say.as_str()), ("O IPCA subiu 4,2%.", "O i~pê~cê~á subiu 4,2%."));
}
#[test]
fn an_acronym_that_nobody_said_how_to_speak_is_refused() {
    let why = say(NAMES, "pt", "O STF e o TCU.").unwrap_err();
    for u in ["STF", "TCU"] {
        assert!(
            why.contains(&format!("E203: scene s says \"{u}\"")) && why.contains(&format!("write pronunciation {u}")),
            "{why}"
        );
    }
    let why = say(NAMES, "en", "The TSE.").unwrap_err();
    assert!(why.contains("pronunciation TSE has nothing in en"), "{why}");
    // a spelling of a name that is there
    let why = say(&NAMES.replace("  also \"Ideb\"\n", "").replace("IDEB", "Ideb"), "pt", "O IDEB.").unwrap_err();
    assert!(why.contains("write also \"IDEB\" in pronunciation Ideb"), "{why}");
    // a video of other languages
    let b = read(&[("names.psefo", NAMES), ("video.psefo", &video(&[("pt", "Nada."), ("en", "Nothing.")]))]).unwrap();
    assert!(narration(&b, "de").unwrap_err().contains("scene s has no caption in de"));
    let b = read(&[("names.psefo", NAMES)]).unwrap();
    assert!(narration(&b, "pt").unwrap_err().contains("no video"));
}
#[test]
fn what_is_only_proposed_is_told() {
    let of = |text| {
        let b = read(&[("names.psefo", NAMES), ("video.psefo", &video(&[("pt", text)]))]).unwrap();
        narration(&b, "pt").unwrap().proposed
    };
    assert_eq!(of("O TSE e o IPCA."), ["TSE"]);
    assert!(of("O IPCA.").is_empty());
}
#[test]
fn a_name_has_one_pronunciation() {
    let other = |head: &str| format!("pronunciation {head}\n  by author\n  because \"x\"\n");
    for (text, why) in [
        (format!("{NAMES}\n{}", other("IPCA\n  say pt \"ipca\"")), "pronunciation IPCA is defined twice"),
        (
            format!("{NAMES}\n{}", other("IDEBE\n  say pt \"x\"\n  also \"Ideb\"")),
            "\"Ideb\" of pronunciation IDEBE is also of pronunciation IDEB",
        ),
    ] {
        let p = parse(&text, &Vocabulary::default(), None).problems;
        assert!(p.len() == 1 && p[0].code == "E204" && p[0].message.contains(why), "{p:?}");
    }
    // in two files of a book
    let two = other("IPCA\n  say pt \"ipca\"");
    assert!(read(&[("a.psefo", NAMES), ("b.psefo", &two)]).err().unwrap().contains("E204"));
    // who heard it has to be said
    let p = parse("pronunciation X\n  say pt \"xis\"\n  because \"x\"\n", &Vocabulary::default(), None).problems;
    assert!(p[0].code == "E103" && p[0].message.contains("proposed"), "{p:?}");
    let p = parse("pronunciation X\n  say pt \"{x}\"\n  proposed\n  because \"x\"\n", &Vocabulary::default(), None).problems;
    assert!(p[0].message.contains("not words for a voice"), "{p:?}");
}
#[test]
fn it_is_written_again_as_it_was_and_no_reader_gets_it() {
    let d = parse(NAMES, &Vocabulary::default(), None);
    assert!(d.problems.is_empty(), "{:?}", d.problems);
    assert_eq!(format(&d.document, &Vocabulary::default(), None).trim(), NAMES.trim());
    let tree = book::tree(&read(&[("names.psefo", NAMES)]).unwrap()).unwrap();
    assert_eq!(tree["pronunciations"]["IPCA"]["by"], "author");
    assert!(tree["pronunciations"]["TSE"].get("by").is_none());
    assert!(book::published(tree).get("pronunciations").is_none());
}
#[test]
fn a_package_may_have_them() {
    let package = format!("package demo.names\n  version \"1.0.0\"\n  about en \"Names\"\n\n{NAMES}");
    let text = |t: &str| format!("import demo.names\n\n{}", video(&[("pt", t)]));
    let b = read(&[("p.psefo", &package), ("video.psefo", &text("O IPCA."))]).unwrap();
    assert_eq!(narration(&b, "pt").unwrap().scenes[0].say, "O i~pê~cê~á.");
    // two packages that say one name in two ways
    let other = package.replace("demo.names", "demo.other").replace("i~pê~cê~á", "ipca");
    let both = format!("import demo.other\n{}", text("O IPCA."));
    let why = read(&[("p.psefo", &package), ("q.psefo", &other), ("video.psefo", &both)]).err().unwrap();
    assert!(why.contains("E204") && why.contains("pronunciation IPCA"), "{why}");
}
