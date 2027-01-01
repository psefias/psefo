//! What a book needs to say of its numbers: another scale, a place, a fall without its sign, a percent above or below, a
//! limit, a name with a number, the facts of its front, and the classes of a map.
use psefo::book::{Book, book, figures, tree};
use psefo::{Entry, MemoryRows, Row, Verdict, slot};
use serde_json::json;
use std::collections::HashMap;

const DATA: &str = "dataset \"yearly\"
  source \"City report\"
  rows 6
  sha256 \"0000000000000000000000000000000000000000000000000000000000000000\"

universe cities
  from \"yearly\"
  key city
  size 3

measure loans
  from \"yearly\"
  value loans
  unit \"books\"
  during each year

measure visits
  from \"yearly\"
  value visits
  unit \"books\"
  during each year

measure both
  is loans + visits
  unit \"books\"

measure part
  is loans share_of both
  unit \"%\"
  base \"loans and visits\"

measure per_visit
  is loans / visits
  unit \"loans per visit\"
";
fn data() -> MemoryRows {
    let row = |city: &str, year: i64, loans: i64, visits: i64| -> Row {
        [("city", json!(city)), ("year", json!(year)), ("loans", json!(loans)), ("visits", json!(visits))]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect()
    };
    let rows = vec![
        row("Alfa", 2020, 1_300_000_000, 700_000_000),
        row("Alfa", 2021, 1_249_950_000, 750_050_000),
        row("Beta", 2020, 600, 200),
        row("Beta", 2021, 900, 300),
        row("Gama", 2020, 900, 300),
        row("Gama", 2021, 900, 100),
    ];
    MemoryRows(HashMap::from([("yearly".to_owned(), rows)]))
}
fn read(text: &str) -> Result<Book, String> {
    book(vec![("a.psefo".into(), format!("{DATA}\n{text}"))], Some(&data()), false)
}
fn verdicts(text: &str) -> Vec<(String, Verdict, String)> {
    let b = read(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let once = psefo::format(&b.read[0].document, &b.vocabulary, Some(&data()));
    let again = book(vec![("a.psefo".into(), once.clone())], Some(&data()), false).unwrap_or_else(|e| panic!("{once}: {e}"));
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, Some(&data())), once);
    assert_eq!(tree(&again).unwrap(), tree(&b).unwrap(), "{once}");
    // what the tree says is read back as the same claim
    for e in b.all.entries().values() {
        let json = serde_json::to_value(e).unwrap();
        assert_eq!(&serde_json::from_value::<Entry>(json).unwrap(), e);
    }
    let rows = data();
    let entries = b.all.entries();
    let ev = psefo::Evaluator::new(&b.vocabulary, &entries, &rows);
    entries
        .iter()
        .map(|(id, e)| {
            let r = ev.evaluate(e);
            (id.clone(), r.verdict, r.result)
        })
        .collect()
}
fn verdict(claim: &str) -> Verdict {
    verdicts(&format!("claim x\n  {claim}\n")).remove(0).1
}
fn refused(text: &str, code: &str) -> String {
    let e = match read(text) {
        Err(e) => e,
        Ok(b) => b
            .all
            .entries()
            .values()
            .flat_map(|e| psefo::rules::diagnose(&b.vocabulary, &b.all.entries(), e))
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect(),
    };
    assert!(e.contains(code), "{text}: {e}");
    e
}

#[test]
fn a_fall_between_two_quantities_is_said_without_its_sign_and_proved() {
    let q = |city: &str, year: u32| format!("loans of city \"{city}\", year {year}");
    let (a20, a21) = (q("Alfa", 2020), q("Alfa", 2021));
    let (b20, b21) = (q("Beta", 2020), q("Beta", 2021));
    assert_eq!(verdict(&format!("fall in percent from {a20} to {a21} is 3.85%")), Verdict::True);
    assert_eq!(verdict(&format!("fall in points from {a20} to {a21} is 50_050_000")), Verdict::True);
    assert_eq!(verdict(&format!("rise in percent from {b20} to {b21} is 50.0%")), Verdict::True);
    // a text that says a fall over a rise is false, whatever the number and whatever the limit
    assert_eq!(verdict(&format!("fall in percent from {b20} to {b21} is 50.0%")), Verdict::False);
    assert_eq!(verdict(&format!("fall in percent from {b20} to {b21} is < 60%")), Verdict::False);
    assert_eq!(verdict(&format!("rise in percent from {a20} to {a21} is < 1%")), Verdict::False);
    // more than in the year before, without how much
    assert_eq!(verdict(&format!("rise in points from {b20} to {b21} is > 0.0001")), Verdict::True);
    refused(&format!("claim x\n  fall in percent from {a20} to {a21} is -3.85%\n"), "E205");
    refused(&format!("claim x\n  fall in times from {a20} to {a21} is 2\n"), "E104");
    refused(&format!("claim x\n  fall in percent from {a21} to {a20} is 3%\n"), "E202");
}

#[test]
fn a_fall_is_between_two_columns_too() {
    let two = "period p20\n  covers 2020\n\nperiod p21\n  covers 2021\n
measure in20\n  from \"yearly\"\n  only year 2020\n  value loans\n  unit \"books\"\n  during p20\n
measure in21\n  from \"yearly\"\n  only year 2021\n  value loans\n  unit \"books\"\n  during p21\n";
    let v = verdicts(&format!(
        "{two}\nclaim down\n  fall in percent from in20 of city \"Alfa\" to in21 of city \"Alfa\" is 3.85%\n
claim up\n  fall in percent from in20 of city \"Beta\" to in21 of city \"Beta\" is 50%\n"
    ));
    assert_eq!((v[0].1, v[1].1), (Verdict::True, Verdict::False), "{v:?}");
}

#[test]
fn a_percent_above_or_below_says_which_side_is_the_larger() {
    let c = |city: &str, m: &str, year: u32| format!("{m} of city \"{city}\", year {year}");
    let (b, g) = (c("Beta", "loans", 2020), c("Gama", "loans", 2020));
    assert_eq!(verdict(&format!("{g} is 50% more_than {b}")), Verdict::True);
    assert_eq!(verdict(&format!("{b} is 33.3% less_than {g}")), Verdict::True);
    assert_eq!(verdict(&format!("{b} is 300 less_than {g}")), Verdict::True);
    assert_eq!(verdict(&format!("{g} is 50% less_than {b}")), Verdict::False);
    assert_eq!(verdict(&format!("{b} is < 60% more_than {g}")), Verdict::False);
    // two columns of one row
    assert_eq!(verdict(&format!("{} is 200% more_than {}", c("Beta", "loans", 2021), c("Beta", "visits", 2021))), Verdict::True);
    refused(&format!("claim x\n  {b} is 120% less_than {g}\n"), "E205");
    refused(&format!("claim x\n  {b} is -3% less_than {g}\n"), "E003");
    refused(&format!("claim x\n  {b} is 3% more_than {}\n", c("Gama", "loans", 2021)), "E202");
    refused(&format!("claim x\n  {} is 3% more_than {}\n", c("Beta", "part", 2021), c("Gama", "part", 2021)), "E201");
}

#[test]
fn two_measures_make_a_sum_a_share_or_a_ratio_of_one_year() {
    let v = verdicts(
        "claim s\n  both of city \"Beta\", year 2021 is 1_200\n
claim p\n  part of city \"Beta\", year 2021 is 75%\n
claim r\n  per_visit of city \"Beta\", year 2021 is 3.0\n
claim n\n  2 of 3 cities\n    have both for year 2021 <= 1_200\n
claim k\n  key \"Alfa\" is 1st highest of 3 cities by both for year 2021 without_ties\n",
    );
    assert!(v.iter().all(|x| x.1 == Verdict::True), "{v:?}");
}

/// What a measure made of others reads is credited as if it were read directly.
#[test]
fn a_measure_made_of_others_credits_its_sources() {
    let public =
        "  public\n    institution en \"City hall\"\n    survey en \"Loans\"\n    covers 2020 to 2021\n\nuniverse cities";
    let text = format!(
        "{}\npsefo p\n  figure shows both for city \"Beta\" by year\n    en \"Both\"\n  en\n    See {{figure p}}.\n",
        DATA.replacen("\nuniverse cities", public, 1)
    );
    let b = book(vec![("a.psefo".into(), text)], Some(&data()), false).unwrap();
    let t = tree(&b).unwrap();
    assert!(
        t["psefos"]["p"]["figures"][0]["source"]["en"].as_str().is_some_and(|s| s.contains("City hall")),
        "{}",
        t["psefos"]["p"]
    );
}

#[test]
fn a_figure_shows_a_measure_made_of_others_and_only_the_points_asked_for() {
    let b = read(
        "psefo p
  figure shows part for city \"Beta\" by year
    en \"Part\"
  figure shows loans for city \"Beta\" by year from 2021 to 2021
    en \"Loans\"
  en
    See {figure p}.
",
    )
    .unwrap();
    struct Whole(MemoryRows);
    impl psefo::Rows for Whole {
        fn rows(&self, data: &str) -> &[Row] {
            self.0.rows(data)
        }
    }
    impl psefo::book::Frozen for Whole {
        fn sha(&self, _: &str) -> Option<String> {
            Some("0".repeat(64))
        }
    }
    let f = serde_json::to_value(figures(&b, &Whole(data())).unwrap()).unwrap();
    let points =
        |n: usize| f["p"][n].as_array().unwrap().iter().map(|x| (x["by"].clone(), x["value"].clone())).collect::<Vec<_>>();
    assert_eq!(points(0), [(json!("2020"), json!({"number": "75"})), (json!("2021"), json!({"number": "75"}))], "{f}");
    assert_eq!(points(1), [(json!("2021"), json!({"number": "900"}))], "{f}");
}

const NAMED: &str = "named \"BR-101\", \"covid-19\", \"Apollo 11\"\n\npsefo p\n  title en \"The BR-101\"\n  en\n    The BR-101 after covid-19 and Apollo 11.\n";
#[test]
fn a_name_carries_its_own_number() {
    let b = read(NAMED).unwrap();
    assert!(psefo::format(&b.read[0].document, &b.vocabulary, None).contains("named\n  \"BR-101\", \"covid-19\", \"Apollo 11\""));
    assert_eq!(tree(&b).unwrap()["named"], json!(["BR-101", "covid-19", "Apollo 11"]));
    // declared in one file, said in another
    let (names, text) = NAMED.split_once("\n\n").unwrap();
    book(vec![("a.psefo".into(), text.into()), ("b.psefo".into(), format!("{names}\n"))], None, true).unwrap();
    for other in ["BR-1015", "BR-101.5", "BR-101%", "ABR-101", "BR-101-2", "BR-116", "COVID-19"] {
        refused(&NAMED.replace("The BR-101 after", &format!("The {other} after")), "E305");
    }
    for bad in ["12 million", "BR", " BR-101", "R$ 5", "A 5%", "12"] {
        refused(&NAMED.replace("\"covid-19\"", &format!("\"{bad}\"")), "E003");
    }
    refused(&NAMED.replace("\"covid-19\"", "\"BR-101\""), "E204");
}

const FRONT: &str = "claim cities_n\n  3 cities\n
psefo p\n  en\n    There are cities.\n
book b\n  written_in en\n  contains s\n  title en \"T\"\n  fact en \"{cities_n}\" label en \"cities\"\n  audience en \"Who reads\"\n  cover en \"C\"\n  cover_alt en \"A map of the cities\"\n
section s as method\n  en \"S\"\n  contains p\n";
#[test]
fn the_front_says_its_audience_its_facts_and_what_the_cover_shows() {
    let b = read(FRONT).unwrap();
    let t = tree(&b).unwrap();
    let front = &t["front"];
    assert_eq!(front["facts"], json!([{ "value": { "en": "{cities_n}" }, "label": { "en": "cities" } }]), "{t}");
    assert_eq!((&front["audience"]["en"], &front["coverAlt"]["en"]), (&json!("Who reads"), &json!("A map of the cities")));
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    assert!(once.contains("  fact en \"{cities_n}\" label en \"cities\"\n  audience en \"Who reads\""), "{once}");
    refused(&FRONT.replace("fact en \"{cities_n}\"", "fact en \"three\""), "E103");
    refused(&FRONT.replace("fact en \"{cities_n}\"", "fact en \"{nothing}\""), "E203");
    refused(&FRONT.replace("Who reads", "Who is 12"), "E305");
    refused(&FRONT.replace("{cities_n}\" label", "{cities_n in_millions}\" label"), "E210");
    refused(&FRONT.replace("audience en \"Who reads\"", "audience pt \"Quem\""), "E301");
}

#[test]
fn a_table_may_be_only_words() {
    let b = read("psefo p\n  table of all cities\n    en \"T\"\n    words city en \"City\"\n  en\n    See {table p}.\n").unwrap();
    assert_eq!(tree(&b).unwrap()["psefos"]["p"]["tables"][0]["columns"].as_array().unwrap().len(), 1);
}

#[test]
fn one_database_is_told_twice_only_in_the_same_words() {
    let db = "database \"v1\"\n  frozen_on 2026-01-01\n  table t snapshot \"1\"\n";
    let two = |a: &str, b: &str| book(vec![("a.psefo".into(), a.into()), ("b.psefo".into(), b.into())], None, true);
    assert_eq!(two(db, db).unwrap().all.databases().len(), 1);
    assert!(two(db, &db.replace("\"1\"", "\"2\"")).err().unwrap().contains("database v1 is already in a.psefo"));
}

#[test]
fn the_author_chooses_where_the_classes_of_a_map_turn() {
    let map = |c: &str| {
        format!(
            "psefo p\n  figure shows loans for year 2021 by city as choropleth \"cities\"{c}\n    en \"M\"\n  en\n    See {{figure p}}.\n"
        )
    };
    let b = read(&map(" classes 500, 12_000, 1_000_000.5")).unwrap();
    assert_eq!(tree(&b).unwrap()["psefos"]["p"]["figures"][0]["classes"], json!([500, 12_000, 1_000_000.5]));
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    assert!(once.contains("as choropleth \"cities\" classes 500, 12_000, 1_000_000.5\n"), "{once}");
    assert!(tree(&read(&map("")).unwrap()).unwrap()["psefos"]["p"]["figures"][0].get("classes").is_none());
    refused(&map(" classes 500, 500"), "E003");
    refused(&map(" classes 500, 20"), "E003");
    refused(&map(" classes 500").replace("choropleth \"cities\"", "line"), "E002");
}

// ---- what a slot prints

fn number(v: &str, decimals: Option<u32>) -> Entry {
    let mut e: Entry = serde_json::from_value(json!({ "kind": "number", "value": v.parse::<f64>().unwrap() })).unwrap();
    e.exact = Some(v.into());
    e.decimals = decimals;
    e
}
fn all(e: &Entry, mods: &str) -> Vec<String> {
    ["pt", "en", "es", "fr", "de"].map(|l| slot::print(e, mods, l).unwrap_or_else(|r| format!("{}: {}", r.code, r.why))).into()
}
fn why(e: &Entry, mods: &str) -> String {
    slot::print(e, mods, "pt").map_or_else(|r| format!("{} {}", r.code, r.why), |s| panic!("{mods}: {s}"))
}

#[test]
fn the_word_of_a_scale_is_the_one_of_each_language() {
    let e = number("1234567890123", Some(0));
    assert_eq!(all(&e, "in_trillions"), ["1,2 trilhão", "1.2 trillion", "1.2 billones", "1,2 billion", "1,2 Billionen"]);
    assert_eq!(
        all(&e, "in_billions 0"),
        ["1.235 bilhões", "1,235 billion", "1235 mil millones", "1\u{202f}235 milliards", "1.235 Milliarden"]
    );
    let e = number("1200000000", None);
    assert_eq!(all(&e, "in_billions"), ["1,2 bilhão", "1.2 billion", "1.2 mil millones", "1,2 milliard", "1,2 Milliarden"]);
    assert_eq!(all(&e, "compact"), all(&e, "in_billions"));
    let e = number("1000000000", None);
    assert_eq!(all(&e, "in_billions 0"), ["1 bilhão", "1 billion", "mil millones", "1 milliard", "1 Milliarde"]);
    let e = number("19752632", Some(0));
    assert_eq!(
        all(&e, "in_millions 2"),
        ["19,75 milhões", "19.75 million", "19.75 millones", "19,75 millions", "19,75 Millionen"]
    );
    let e = number("1794", Some(0));
    assert_eq!(all(&e, "in_thousands"), ["1,8 mil", "1.8 thousand", "1.8 mil", "1,8 mille", "1,8 Tausend"]);
    assert_eq!(all(&e, ""), ["1.794", "1,794", "1794", "1\u{202f}794", "1.794"]);
    assert_eq!(all(&number("1000", None), "in_thousands 0"), ["mil", "1 thousand", "mil", "mille", "1 Tausend"]);
}

#[test]
fn the_claim_decides_the_digits() {
    // the zeros at the end are proved, so they are printed
    assert_eq!(all(&number("73.80", Some(2)), "")[0], "73,80");
    assert_eq!(all(&number("0.0086", Some(4)), "as_percent"), ["0,86", "0.86", "0.86", "0,86", "0,86"]);
    assert_eq!(all(&number("-3.85", Some(2)), "abs")[0], "3,85");
    assert_eq!(all(&number("3.85", Some(2)), "signed")[0], "+3,85");
}

#[test]
fn a_slot_refuses_what_the_claim_does_not_decide() {
    // 1 250 thousand rounded: the true value may be 1 249.6, which is 1.2 million, or 1 250.4, which is 1.3
    assert!(why(&number("1.25", Some(2)), "1").contains("rounded"));
    assert_eq!(slot::print(&number("1.25", None), "1", "pt").unwrap(), "1,3");
    assert!(why(&number("12", Some(0)), "2").contains("after them"));
    assert!(why(&number("1234", None), "in_billions").contains("print as 0"));
    assert!(why(&number("3.85", Some(2)), "abs").contains("fall in"));
    for (mods, code) in [
        ("in_dozens", "E303"),
        ("7", "E210"),
        ("12", "E303"),
        ("in_millions compact", "E210"),
        ("signed signed", "E210"),
        ("signed abs", "E210"),
        ("in_full", "E210"),
        ("place", "E210"),
        ("feminine", "E210"),
        ("upper_limit", "E210"),
        ("1 2", "E210"),
    ] {
        assert!(why(&number("-1234.5", None), mods).starts_with(code), "{mods}");
    }
    assert_eq!(slot::print(&number("1", None), "", "it").unwrap_err().code, "E210");
}

/// Printing in a scale is rounding the exact value once: the digits read back differ from it by at most half a step.
#[test]
fn a_printed_number_reads_back_as_the_value() {
    use psefo::value::Rat;
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..20_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let whole = x % 10u64.pow((x >> 32) as u32 % 14 + 1);
        let places = (x >> 40) as u32 % 4;
        let raw = Rat::from_u64(whole).mul(&Rat::half_ulp(places)).mul(&Rat::from_u64(2)).format_fixed(places);
        let decimals = (x >> 48) as u32 % 4;
        let (power, name) =
            [(0, ""), (3, "in_thousands"), (6, "in_millions"), (9, "in_billions"), (12, "in_trillions")][(x >> 56) as usize % 5];
        let known = (x & 1 == 0).then_some(places);
        let Ok(s) = slot::print(&number(&raw, known), &format!("{name} {decimals}"), "en") else { continue };
        let back = Rat::parse_decimal(&s.split(' ').next().unwrap().replace(',', "")).unwrap();
        let unit = Rat::from_u64(10u64.pow(power));
        let away = back.mul(&unit).sub(&Rat::parse_decimal(&raw).unwrap()).abs();
        assert!(away <= Rat::half_ulp(decimals).mul(&unit), "{raw} {name} {decimals}: {s}");
        // a value known to its last decimal prints the same digits from both ends of what it may be
        if let Some(d) = known {
            let near = Rat::half_ulp(d).mul(&Rat::parse_decimal("0.99").unwrap());
            for end in [Rat::parse_decimal(&raw).unwrap().add(&near), Rat::parse_decimal(&raw).unwrap().sub(&near)] {
                if !end.is_neg() {
                    let ends = slot::print(&number(&end.format_fixed(8), None), &format!("{name} {decimals}"), "en");
                    assert_eq!(ends.as_deref().ok().unwrap_or(&s), s, "{raw} {name} {decimals}");
                }
            }
        }
    }
}

fn entry(claim: &str) -> Entry {
    read(&format!("claim x\n  {claim}\n")).unwrap().all.entries().shift_remove("x").unwrap()
}
#[test]
fn a_place_prints_its_ordinal_in_each_language() {
    let e = entry("key \"Alfa\" is 1st highest of 3 cities by loans for year 2021 without_ties");
    assert_eq!(all(&e, "place"), ["1º", "1st", "1.º", "1er", "1."]);
    assert_eq!(all(&e, "place feminine"), ["1ª", "1st", "1.ª", "1re", "1."]);
    let second = entry("key \"Beta\" is 2nd highest of 3 cities by loans for year 2021 tied_with key \"Gama\"");
    assert_eq!(all(&second, "place feminine in_words")[..4], ["segunda", "second", "segunda", "deuxième"]);
    assert!(all(&second, "place in_words")[4].starts_with("E210"));
    assert!(slot::print(&e, "place in_words", "es").unwrap_err().why.contains("before a noun"));
    let v = verdicts("claim x\n  key \"Beta\" is 2nd highest of 3 cities by loans for year 2021 without_ties\n");
    assert_eq!(v[0].1, Verdict::False);
    read("psefo p\n  claim r\n    key \"Alfa\" is 1st highest of 3 cities by loans for year 2021 without_ties\n  en\n    Alfa is {r place in_words}.\n").unwrap();
}

#[test]
fn a_percentage_is_not_made_a_percentage_again() {
    let text = |m: &str, n: &str| {
        format!("psefo p\n  claim x\n    {m} of city \"Beta\", year 2021 is {n}\n  en\n    It is {{x as_percent}}%.\n")
    };
    assert!(refused(&text("part", "75%"), "E210").contains("already in"));
    read(&text("per_visit", "3.00")).unwrap();
}

#[test]
fn a_limit_prints_its_threshold() {
    let e = entry("part of city \"Beta\", year 2021 is < 80%");
    assert_eq!(all(&e, "upper_limit")[0], "80");
    assert!(why(&e, "lower_limit").contains("one lower limit"));
    let e = entry("loans of city \"Alfa\", year 2021 is 1_200_000_000 to 1_300_000_000");
    assert_eq!(all(&e, "lower_limit in_billions")[0], "1,2 bilhão");
    assert_eq!(all(&e, "upper_limit in_billions")[2], "1.3 mil millones");
}

#[test]
fn a_claim_that_says_a_name_prints_it() {
    let fact = |text: &str| -> Entry {
        serde_json::from_str(&format!(
            r#"{{"kind":"fact","claim":{{"op":"value","of":{{"measure":"name","at":{{"id":"first"}}}}{text}}}}}"#
        ))
        .unwrap()
    };
    let name = fact(r#","text":"Roraima""#);
    assert!(["pt", "en", "es", "fr", "de"].iter().all(|l| slot::print(&name, "", l).unwrap() == "Roraima"));
    assert!(why(&name, "signed").contains("only apply to numeric claims"));
    // several names, or none: nothing says which one the text prints
    for other in [r#","text":["Roraima","Acre"]"#, ""] {
        assert!(why(&fact(other), "").contains("prints no value"), "{other}");
    }
}
