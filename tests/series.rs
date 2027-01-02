//! `series`: an indicator of the things of a kind over time, each value with where it is read.
use psefo::book::{self, Book, NoRows};
use serde_json::{Value, json};

const WORDS: &str = r#"kind city
  name pt "cidade" en "city"

thing harbor is city "Harbor"
  source "List of cities"

thing hill is city "Hill"
  source "List of cities"

"#;
const SERIES: &str = r#"series population of city
  unit pt "habitantes" en "people"
  each year
  source "Census"
  link "https://example.org/census" accessed 2026-12-01

  harbor
    2010 1000
    2022 1250
    2025 1300
      source "Estimates of 2025"
      link "https://example.org/2025" accessed 2027-01-02
      note "an estimate, and not a count"

  hill
    2022 90.5
"#;
fn whole(rest: &str) -> String {
    format!("{WORDS}{SERIES}\n{rest}")
}
fn files(all: &[&str]) -> Result<Book, String> {
    let all = all.iter().enumerate().map(|(i, t)| (format!("{i}.psefo"), t.to_string())).collect();
    book::book(all, Some(&NoRows), false)
}
fn read(rest: &str) -> Result<Book, String> {
    files(&[&whole(rest)])
}
fn refused(rest: &str) -> String {
    match read(rest) {
        Ok(_) => panic!("it was taken: {rest}"),
        Err(why) => why,
    }
}
fn ask(question: &str) -> Value {
    let b = read(&format!("ask q\n  {question}\n")).unwrap();
    let all = book::ask(&b, &NoRows).unwrap();
    all["q"].answer.clone().unwrap_or_else(|| json!({ "none": all["q"].reasons }))
}

#[test]
fn a_series_is_asked_as_data_are() {
    assert_eq!(ask("population for year 2022 of harbor is ?"), json!("1250"));
    assert_eq!(ask("population for year 2022 of \"Hill\" is ?"), json!("90.5"));
    let rise = "rise in percent from population for year 2010 of harbor to population for year 2022 of harbor is ?%";
    assert_eq!(ask(rise), json!("25%"));
    assert_eq!(ask("only ? of 2 population have population for year 2022 > 100"), json!(["Harbor"]));
    // what nobody says is not decided
    assert!(ask("population for year 2010 of hill is ?").get("none").is_some());
    assert!(ask("population for year 2011 of harbor is ?").get("none").is_some());
}
#[test]
fn a_text_says_a_value_with_its_own_source() {
    let text = r#"psefo p
  pt "Eram {harbor.population.2022} pessoas, e {harbor.population.2025} depois."
"#;
    let b = read(text).unwrap();
    let t = book::tree(&b).unwrap();
    let (old, new) = (&t["numbers"]["harbor.population.2022"], &t["numbers"]["harbor.population.2025"]);
    assert_eq!((&old["kind"], &old["value"], &old["source"]), (&json!("cited"), &json!(1250.0), &json!("Census")));
    assert_eq!((&old["link"], &old["accessed"]), (&json!("https://example.org/census"), &json!("2026-12-01")));
    assert_eq!((&new["source"], &new["link"]), (&json!("Estimates of 2025"), &json!("https://example.org/2025")));
    assert_eq!(new["notes"], json!(["an estimate, and not a count"]));
    // who is not said is not among the numbers
    assert!(t["numbers"].get("harbor.population.2010").is_none());
    // the slot is still there for who prints it, and not the name of the thing
    assert!(t["psefos"]["p"]["texts"]["pt"].as_str().unwrap().contains("{harbor.population.2022}"));
    assert_eq!(psefo::slot::print(&b.all.entries()["harbor.population.2022"], "", "pt").unwrap(), "1.250");
}
#[test]
fn a_value_that_is_not_there_is_refused() {
    let why = refused("psefo p\n  pt \"Eram {harbor.population.2011}.\"\n");
    assert!(why.contains("series population has no 2011 of harbor: it has 3 date(s), from 2010 to 2025"), "{why}");
}
#[test]
fn what_is_computed_cites_both_sources_and_warns() {
    let of = |to: u32, is: &str, note: &str| {
        format!(
            "claim c\n  rise in percent from population for year 2010 of harbor to population for year {to} of harbor is {is}%\n{note}"
        )
    };
    let run = |text: &str| {
        let b = read(text).unwrap();
        let (answers, warnings) = book::check(&b, &NoRows).unwrap();
        assert_eq!(json!(answers["c"].verdict), json!("true"));
        (book::tree(&b).unwrap()["numbers"]["c"].clone(), warnings.iter().any(|w| w.contains("two sources")))
    };
    let (one, warned) = run(&of(2022, "25", ""));
    assert_eq!((&one["source"], &one["link"], warned), (&json!("Census"), &json!("https://example.org/census"), false));
    let (two, warned) = run(&of(2025, "30", ""));
    assert_eq!((&two["source"], warned), (&json!("Census; Estimates of 2025"), true));
    assert!(!run(&of(2025, "30", "  note \"both count who lives there\"\n")).1);
}
#[test]
fn a_series_that_is_wrong_says_where() {
    let with = |a: &str, b: &str| {
        let text = whole("");
        assert!(text.contains(a), "{a}");
        files(&[&text.replacen(a, b, 1)]).err().unwrap_or_default()
    };
    for (a, b, why) in [
        ("    2010 1000", "    2010-05 1000", "a value each year has a date as 2022"),
        ("    2010 1000", "    2022 1000", "harbor has 2022 twice"),
        ("    2010 1000", "    2010 10%", "the series says its unit"),
        ("  hill\n    2022", "  harbor\n    2022", "harbor is given twice"),
        ("  hill\n    2022", "  hell\n    2022", "\"hell\" is no city"),
        ("population of city", "population of town", "there is no kind \"town\""),
        ("unit pt \"habitantes\" en \"people\"", "unit \"%\"", "needs its base"),
        ("each year", "each week", "each year, month or day"),
        ("  hill\n    2022 90.5\n", "  hill\n", "hill has no value"),
        ("  source \"Census\"\n  link \"https://example.org/census\" accessed 2026-12-01\n", "", "has no source"),
    ] {
        let said = with(a, b);
        assert!(said.contains(why), "{b}: {said}");
    }
    let twice = refused("measure population\n  from \"x\"\n  value v\n  unit \"people\"\n  during each year\n");
    assert!(twice.contains("E204"), "{twice}");
}
#[test]
fn it_is_written_back_as_it_was() {
    let text = whole(
        "claim c\n  rise in percent from population for year 2010 of harbor to population for year 2022 of harbor is 25%\n",
    );
    let b = files(&[&text]).unwrap();
    let out = psefo::format(&b.read[0].document, &b.vocabulary, Some(&b.catalogue.over(&NoRows)));
    assert!(!out.lines().any(|l| l.ends_with(' ')), "{out}");
    assert!(
        out.contains("\n  harbor\n    2010 1000\n    2022 1250\n    2025 1300\n      source \"Estimates of 2025\"\n"),
        "{out}"
    );
    assert!(out.contains("  to population for year 2022 of harbor\n"), "{out}");
    let again = files(&[&out]).unwrap();
    assert_eq!(again.vocabulary.series, b.vocabulary.series);
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, Some(&again.catalogue.over(&NoRows))), out);
}
#[test]
fn months_days_and_one_value_alone() {
    let text = |each: &str, points: &str| {
        format!(
            "{WORDS}series rate of city\n  unit \"%\"\n  base \"a year\"\n  each {each}\n  source \"Bank\"\n\n  harbor\n{points}\n"
        )
    };
    for (each, points, when, is) in
        [("month", "    2026-11 -0.25", "\"2026-11\"", "-0.25%"), ("day", "    2026-11-30 14.75", "\"2026-11-30\"", "14.75%")]
    {
        let b = files(&[&format!("{}ask q\n  rate for {each} {when} of harbor is ?%\n", text(each, points))]).unwrap();
        let all = book::ask(&b, &NoRows).unwrap();
        assert_eq!(all["q"].answer, Some(json!(is)), "{:?}", all["q"].reasons);
    }
    assert!(files(&[&text("day", "    2026-02-30 1")]).is_err());
}
#[test]
fn a_package_has_a_series_of_the_things_of_another() {
    let cities = format!("package demo.cities\n  version \"1.0.0\"\n\n{WORDS}");
    let counts = whole("")
        .replace(WORDS, "package demo.counts\n  version \"1.0.0\"\n  needs demo.cities \"1.0.0\"\n\nimport demo.cities\n\n");
    let text = "import demo.counts.population\n\npsefo p\n  pt \"Eram {harbor.population.2022}.\"\n\nask q\n  population for year 2022 of harbor is ?\n";
    let b = files(&[text, &cities, &counts]).unwrap();
    assert_eq!(book::ask(&b, &NoRows).unwrap()["q"].answer, Some(json!("1250")));
    assert!(book::tree(&b).unwrap()["numbers"]["harbor.population.2022"]["source"] == "Census");
    let (_, warnings) = book::check(&b, &NoRows).unwrap();
    assert!(!warnings.iter().any(|w| w.contains("of no use")), "{warnings:?}");
    // who imports it and says nothing of it is told
    let b = files(&["import demo.counts.population\n", &cities, &counts]).unwrap();
    assert!(book::check(&b, &NoRows).unwrap().1.iter().any(|w| w.contains("of no use")));
    // who forgets the import is told which
    let why = files(&["import demo.cities\n\npsefo p\n  pt \"Eram {harbor.population.2022}.\"\n", &cities, &counts]);
    assert!(why.err().unwrap().contains("write import demo.counts.population"));
}
#[test]
fn a_version_that_loses_a_value_breaks_who_reads_it() {
    let text = whole("").replace(WORDS, &format!("package demo.counts\n  version \"1.0.0\"\n\n{WORDS}"));
    let of = |t: &str| psefo::pack::read("a.psefo", t, &Default::default()).unwrap();
    let old = of(&text);
    let less = of(&text.replace("    2010 1000\n", ""));
    assert_eq!(psefo::resolve::breaks(&old, &less), ["series population has no 2010 of harbor any more"]);
    // a value that was revised is a new version, and not another series
    assert!(psefo::resolve::breaks(&old, &of(&text.replace("1250", "1251"))).is_empty());
}
#[test]
fn a_series_is_data_for_a_wider_set() {
    let b = read(
        "universe places\n  from series population\n  key id of city\n  label is\n  size 2\n\nask q\n  population for year 2022 of hill in places is ?\n",
    )
    .unwrap();
    assert_eq!(book::ask(&b, &NoRows).unwrap()["q"].answer, Some(json!("90.5")));
    assert!(refused("universe places\n  from series peple\n  key id\n  size 2\n").contains("there is no series \"peple\""));
}
#[test]
fn nobody_gives_data_to_a_series() {
    let claim =
        "claim c\n  population for year 2022 of harbor is 1250\n\nclaim d\n  population for year 2022 of \"Hill\" is 90.5\n";
    let b = book::book(vec![("a.psefo".into(), whole(claim))], None, false).unwrap();
    let (answers, _) = book::check(&b, &NoRows).unwrap();
    assert!(answers.values().all(|a| json!(a.verdict) == "true"), "{answers:?}");
}

#[test]
fn many_texts_share_what_a_package_brings() {
    let package = "package demo.club\n  version \"1.0.0\"\n\nkind city\n  name en \"city\"\n\nthing harbor is city \"Harbor\"\n  source \"List\"\n\n\
                   series population of city\n  unit en \"people\"\n  each year\n  source \"Census\"\n\n  harbor\n    2022 1250\n";
    let text = |n: u8| {
        format!(
            "import demo.club\n\npsefo p{n}\n  en \"It had {{c{n}}}.\"\n\n  claim c{n}\n    population for year 2022 of harbor is 1250\n"
        )
    };
    let mut files = vec![("demo/club.psefo".to_owned(), package.to_owned())];
    files.extend((1..4).map(|n| (format!("{n}.psefo"), text(n))));
    let b = psefo::book::book(files, Some(&psefo::book::NoRows), false).unwrap();
    let p = &b.vocabulary.packages["demo.club"];
    assert!(std::sync::Arc::ptr_eq(&b.vocabulary.things["harbor"], &p.words.things["harbor"]));
    let series = &b.vocabulary.series["population"];
    let rows = || p.rows("population", series).unwrap();
    assert!(std::sync::Arc::ptr_eq(&rows(), &rows()));
    assert_eq!(rows().len(), 1);
}
