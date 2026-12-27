//! A question is a claim with a "?" in the place of what is not known. Its answer is a claim that the verifier proved.
use psefo::{MemoryRows, Row, Verdict, Vocabulary, ask::Answer, format, parse};
use serde_json::{Value, json};
use std::collections::HashMap;

struct World {
    v: Vocabulary,
    rows: MemoryRows,
    cases: Vec<Value>,
}
fn world() -> World {
    let all: Value = serde_json::from_str(include_str!("../conformance/cases.json")).unwrap();
    let data: HashMap<String, Vec<Row>> = serde_json::from_value(all["data"].clone()).unwrap();
    let v = parse(all["vocabulary"].as_str().unwrap(), &Vocabulary::default(), None).document.vocabulary();
    World { v, rows: MemoryRows(data), cases: all["cases"].as_array().unwrap().clone() }
}
impl World {
    fn ask(&self, question: &str) -> Answer {
        let text = format!("ask q\n  {question}\n");
        let read = parse(&text, &self.v, Some(&self.rows));
        assert!(read.problems.is_empty(), "{question}: {:?}", read.problems);
        // the canonical text asks the same
        let canonical = format(&read.document, &self.v, Some(&self.rows));
        let again = parse(&canonical, &self.v, Some(&self.rows));
        assert!(again.problems.is_empty(), "{canonical}: {:?}", again.problems);
        assert_eq!(again.document.blocks[0].body, read.document.blocks[0].body, "{canonical}");
        assert_eq!(format(&again.document, &self.v, Some(&self.rows)), canonical);
        let a = psefo::ask::answers(&read.document, &self.v, &self.rows).swap_remove("q").unwrap();
        // whatever is answered is a claim, or many, and the verifier finds them true
        if let Some(claim) = &a.claim {
            let read = parse(claim, &self.v, Some(&self.rows));
            assert!(read.problems.is_empty(), "{claim}: {:?}", read.problems);
            let entries = read.document.entries();
            assert!(!entries.is_empty());
            for entry in entries.values() {
                let e = psefo::Evaluator::new(&self.v, &entries, &self.rows).evaluate(entry);
                assert_eq!(e.verdict, Verdict::True, "{claim}\n{e:?}");
            }
        }
        a
    }
    fn is(&self, question: &str, answer: Value) {
        let a = self.ask(question);
        assert_eq!(a.answer, Some(answer), "{question}\n{a:?}");
        assert!(a.claim.is_some(), "{question}\n{a:?}");
    }
    fn none(&self, question: &str, verdict: Verdict, why: &str) {
        let a = self.ask(question);
        assert!(a.answer.is_none() && a.claim.is_none() && a.verdict == verdict, "{question}\n{a:?}");
        assert!(format!("{a:?}").contains(why), "{question}\n{a:?}");
    }
    fn refused(&self, question: &str) -> (&'static str, String) {
        let p = parse(&format!("ask q\n  {question}\n"), &self.v, Some(&self.rows)).problems;
        assert_eq!(p.len(), 1, "{question}: {p:?}");
        (p[0].code, p[0].message.clone())
    }
}

#[test]
fn how_much() {
    let w = world();
    w.is("population of \"Alfa\" in cities is ?", json!("9000"));
    w.is("share of \"Alfa\" in cities is ?", json!("49.96%"));
    w.is("share of \"Alfa\" in cities is ? decimals 1", json!("50.0%"));
    w.is("total population of all cities is ?", json!("18400"));
    // (49.96 + 27.6 + 27.6) / 3 does not end: it is rounded, and the claim says to how many decimals
    w.is("simple mean share of all cities in state \"X\" is ?", json!("35.0533%"));
}
#[test]
fn who_and_in_what_place() {
    let w = world();
    w.is("? is 1st highest of 6 cities by population", json!("Alfa"));
    w.is("? is 2nd lowest of 6 cities by population", json!("Gama"));
    w.is("\"Delta\" is ? highest of 6 cities by population", json!("2"));
    // Beta and Gama have the same share: the answer has both, and the claim says the tie
    let a = w.ask("? is 1st lowest of 5 cities_with_votes by share");
    assert_eq!(a.answer, Some(json!(["Beta", "Gama"])));
    assert!(a.claim.unwrap().contains("tied_with \"Gama\""));
    w.none("? is 2nd lowest of 5 cities_with_votes by share", Verdict::False, "tie");
    w.none("? is 9th highest of 6 cities by population", Verdict::False, "6");
    // Zeta has no votes: nobody can say who is first
    w.none("? is 1st highest of 6 cities by share", Verdict::Unproven, "Zeta");
}
#[test]
fn the_first_ones_with_their_values() {
    let w = world();
    let a = w.ask("? are 1st to 2nd highest of 6 cities by population");
    let two = json!([
        {"place": 1, "who": "Alfa", "value": "9000", "unit": "people"},
        {"place": 2, "who": "Delta", "value": "8000", "unit": "people"}
    ]);
    assert_eq!((a.answer.as_ref(), a.verdict), (Some(&two), Verdict::True), "{a:?}");
    let claim = a.claim.unwrap();
    assert!(claim.contains("claim q.place_1") && claim.contains("claim q.value_2"), "{claim}");
    // a tie at the edge brings all the tied: two are the 1st, and nobody is the 2nd
    let a = w.ask("? are 1st to 2nd lowest of 5 cities_with_votes by share");
    let who: Vec<_> =
        a.answer.as_ref().unwrap().as_array().unwrap().iter().map(|l| (l["place"].clone(), l["who"].clone())).collect();
    assert_eq!(who, [(json!(1), json!("Beta")), (json!(1), json!("Gama"))], "{a:?}");
    w.none("? are 2nd to 2nd lowest of 5 cities_with_votes by share", Verdict::False, "tie");
    w.none("? are 5th to 9th highest of 6 cities by population", Verdict::False, "6");
    w.none("? are 1st to 2nd highest of 6 cities by share", Verdict::Unproven, "Zeta");
    assert_eq!(w.refused("? are 3rd to 1st highest of 6 cities by population").0, "E003");
    assert_eq!(w.refused("? are 0th to 1st highest of 6 cities by population").0, "E003");
}
#[test]
fn the_value_of_each_one() {
    let w = world();
    let a = w.ask("population of each cities in state \"X\" is ?");
    let lines = a.answer.as_ref().unwrap().as_array().unwrap();
    assert!(lines.len() == 3 && lines[0]["who"] == "Alfa" && lines[0]["value"] == "9000", "{a:?}");
    assert_eq!(a.verdict, Verdict::True);
    // who has no value is said, with the reason, and the list is not whole
    let a = w.ask("share of each cities is ? decimals 1");
    let lines = a.answer.as_ref().unwrap().as_array().unwrap();
    let zeta = lines.iter().find(|l| l["who"] == "Zeta").unwrap();
    assert!(lines.len() == 6 && zeta.get("value").is_none() && zeta["why"].is_string(), "{a:?}");
    assert!(a.verdict == Verdict::Unproven && !a.whole(), "{a:?}");
    assert_eq!(lines[0]["value"], "50.0%");
    // names and days are values too
    let a = w.ask("made_with of each items is ?");
    assert!(a.answer.unwrap().as_array().unwrap().iter().any(|l| l["who"] == "Mug" && l["value"] == "m1"));
    assert_eq!(w.refused("population of each cities is ?%").0, "E201");
    assert!(w.refused("population of each cities is 9000").1.contains('?'));
    assert_eq!(parse("claim c\n  population of each cities is 3", &w.v, Some(&w.rows)).problems.len(), 1);
}
#[test]
fn how_many_and_which() {
    let w = world();
    w.is("? of 6 cities have population < 1000", json!("4"));
    w.is("?% of 3 cities in state \"X\" have share < 50%", json!("100%"));
    w.none("? of 6 cities have share > 50%", Verdict::Unproven, "Zeta");
    w.is("only ? of 6 cities have population > 5000", json!(["Alfa", "Delta"]));
    w.is("only ? of 6 cities have population > 50_000", json!([]));
    w.none("only ? of 6 cities have share > 50%", Verdict::Unproven, "Zeta");
}
#[test]
fn between_two() {
    let w = world();
    let (a, b) = ("population of \"Alfa\" in cities", "population of \"Gama\" in cities");
    w.is(&format!("{a} is ? times {b}"), json!("30"));
    w.is(&format!("{a} is ? more_than {b}"), json!("8700"));
    w.is(&format!("{a} is ?% more_than {b}"), json!("2900%"));
    w.is(&format!("{b} is ?% share_of {a}"), json!("3.3333%"));
    let year = |y: u16| format!("enrolled of state \"X\", year {y}");
    w.is(&format!("change in percent from {} to {} is ?", year(2019), year(2020)), json!("20%"));
    w.is(&format!("fall in points from {} to {} is ?", year(2020), year(2021)), json!("30"));
    // the question supposes what is not so: there is no number to give
    w.none(&format!("{b} is ? more_than {a}"), Verdict::False, "larger");
    w.none(&format!("rise in points from {} to {} is ?", year(2020), year(2021)), Verdict::False, "");
}
#[test]
fn a_name_and_a_day() {
    let w = world();
    w.is("made_with of \"Mug\" in items is ?", json!("m1"));
    w.is("report_day of region \"North\" is ?", json!("2026-11-13"));
    w.none("current of \"Nail\" in items is ?", Verdict::Unproven, "");
    w.none("report_day of region \"South\" is ?", Verdict::Unproven, "");
}
#[test]
fn yes_or_no() {
    let w = world();
    let yes = w.ask("all 6 cities have population > 100");
    assert_eq!((yes.answer, yes.verdict), (Some(json!(true)), Verdict::True));
    let no = w.ask("all 6 cities have population > 1000");
    assert_eq!((no.answer, no.verdict, no.claim), (Some(json!(false)), Verdict::False, None));
    w.none("all 6 cities have share > 1%", Verdict::Unproven, "Zeta");
}
#[test]
fn a_question_has_one_place_and_a_claim_has_none() {
    let w = world();
    assert!(w.refused("? is ? highest of 6 cities by population").1.contains("one \"?\""));
    assert!(w.refused("? is 1st highest of 6 cities by population without_ties").1.contains("tie"));
    assert!(w.refused("population of ? in cities is 9000").1.contains('?'));
    for text in
        ["claim c\n  population of \"Alfa\" in cities is ?", "claim c\n  ? is 1st highest of 6 cities by population without_ties"]
    {
        assert_eq!(parse(text, &w.v, Some(&w.rows)).problems.len(), 1, "{text}");
    }
}
/// Every true claim of the conformance cases with one printed number: ask for the number, and it is the one printed.
#[test]
fn the_cases_of_the_language_asked_back() {
    let (w, mut asked) = (world(), 0);
    for c in w.cases.iter().filter(|c| c["kind"] == "verdict" && c["verdict"] == "true") {
        let text = c["claim"].as_str().unwrap();
        let read = parse(text, &w.v, Some(&w.rows));
        let entries = read.document.entries();
        let Some(e) = entries.values().next().filter(|e| entries.len() == 1 && e.number().is_some() && e.decimals.is_some())
        else {
            continue;
        };
        if e.claim.as_ref().is_some_and(|c| c.limits().is_some()) {
            continue;
        }
        let answers =
            psefo::ask::answer(&w.v, &w.rows, "t", &psefo::Entry { value: None, exact: None, printed: None, ..e.clone() });
        let got = answers.answer.as_ref().and_then(Value::as_str).unwrap_or_else(|| panic!("{text}\n{answers:?}"));
        assert_eq!(got.trim_end_matches('%').parse::<f64>().ok(), e.number(), "{text}\n{answers:?}");
        asked += 1;
    }
    assert!(asked >= 14, "only {asked}");
}
/// The same with who is in a place, in what place someone is, and which ones: the claim that answers is the one of the case.
#[test]
fn the_places_and_the_lists_of_the_cases_asked_back() {
    use psefo::Claim;
    let (w, mut asked) = (world(), 0);
    for c in w.cases.iter().filter(|c| c["kind"] == "verdict" && c["verdict"] == "true") {
        let text = c["claim"].as_str().unwrap();
        let entries = parse(text, &w.v, Some(&w.rows)).document.entries();
        for e in entries.values() {
            let questions: Vec<Claim> = match e.claim.clone() {
                Some(Claim::Rank { set, by, order, who, position, decimals, .. }) => [(Value::Null, position), (who, 0)]
                    .into_iter()
                    .map(|(who, position)| Claim::Rank {
                        set: set.clone(),
                        by: by.clone(),
                        order,
                        who,
                        position,
                        ties: vec![],
                        decimals,
                    })
                    .collect(),
                Some(Claim::Only { set, conditions, .. }) => vec![Claim::Only { set, conditions, who: vec![] }],
                _ => continue,
            };
            for q in questions {
                let a = psefo::ask::answer(&w.v, &w.rows, "t", &psefo::Entry { claim: Some(q), ..e.clone() });
                let said = a.claim.clone().unwrap_or_else(|| panic!("{text}\n{a:?}"));
                let back = parse(&said, &w.v, Some(&w.rows)).document.entries();
                match (back["t"].claim.as_ref().unwrap(), e.claim.as_ref().unwrap()) {
                    (Claim::Rank { position: a, .. }, Claim::Rank { position: b, .. }) => assert_eq!(a, b, "{text}\n{said}"),
                    (Claim::Only { who: a, .. }, Claim::Only { who: b, .. }) => {
                        let sorted = |x: &[Value]| {
                            let mut x: Vec<String> = x.iter().map(Value::to_string).collect();
                            x.sort();
                            x
                        };
                        assert_eq!(sorted(a), sorted(b), "{text}\n{said}")
                    }
                    x => panic!("{x:?}"),
                }
                asked += 1;
            }
        }
    }
    assert!(asked >= 5, "only {asked}");
}
#[test]
fn the_conformance_questions() {
    let w = world();
    let all: Value = serde_json::from_str(include_str!("../conformance/ask.json")).unwrap();
    for c in all["cases"].as_array().unwrap() {
        let a = w.ask(c["question"].as_str().unwrap());
        assert_eq!(a.answer.clone().unwrap_or(Value::Null), c["answer"], "{c}\n{a:?}");
        if let Some(v) = c.get("verdict") {
            assert_eq!(&serde_json::to_value(a.verdict).unwrap(), v, "{c}\n{a:?}");
        }
    }
}
/// The command answers, and an agent has the same answers.
#[test]
fn the_command_and_the_agent() {
    use std::{io::Write, process::Command, process::Stdio};
    let dir = std::env::temp_dir().join(format!("psefo-ask-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let vocabulary = "period p\n  covers 2026\n  name en \"2026\"\n\nuniverse cities\n  from \"city\"\n  key id\n  label name\n  size 2\n  name en \"cities\"\n\nmeasure people\n  from \"city\"\n  sum people\n  unit \"people\"\n  during p\n  name en \"people\"\n";
    let asked =
        format!("{vocabulary}\nask who\n  ? is 1st highest of 2 cities by people\n\nask all\n  all 2 cities have people > 5\n");
    let rows = "{\"id\":1,\"name\":\"Alfa\",\"people\":9}\n{\"id\":2,\"name\":\"Beta\",\"people\":3}\n";
    std::fs::write(dir.join("data/city.jsonl"), rows).unwrap();
    let file = dir.join("q.psefo");
    let run = |text: &str, more: &[&str]| {
        std::fs::write(&file, text).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_psefo"))
            .arg("ask")
            .arg(&file)
            .arg("--data")
            .arg(dir.join("data"))
            .args(more)
            .output()
            .unwrap();
        (o.status.code(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
    };
    let (code, out) = run(&asked, &[]);
    assert!(
        code == Some(0) && out.contains("who: Alfa") && out.contains("without_ties") && out.contains("all: no: 1 of 2"),
        "{out}"
    );
    let (_, out) = run(&asked, &["--json"]);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["who"]["answer"], "Alfa");
    let (code, out) = run(&format!("{vocabulary}\nask who\n  ? is 3rd highest of 2 cities by people\n"), &[]);
    assert!(code == Some(1) && out.contains("there are 2 in the set"), "{out}");
    let (code, out) = run(vocabulary, &[]);
    assert!(code == Some(2) && out.contains("no question"), "{out}");
    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"psefo_ask","arguments":{"files":{"q.psefo":asked},"data_dir":dir.join("data")}}});
    let mut p =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(p.stdin.take().unwrap(), "{call}").unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let reply: Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(reply["result"]["structuredContent"]["answers"]["who"]["answer"], "Alfa", "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}
