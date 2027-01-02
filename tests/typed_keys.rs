//! `key code of city`: each entity of a universe is a thing, here or in a package.
use psefo::book::{self, Book};
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::{Value, json};

const PLACES: &str = r#"package demo.places
  version "1.0.0"

kind city
  name en "city"

kind state
  name en "state"

thing north is state "North"
  also "N"
  source "Gazette"
  link "https://example.org/n"

thing harbor_n is city "Harbor" of north
  also "101"
  source "Gazette"
  link "https://example.org/101"

thing harbor_s is city "Harbor"
  also "201"
  source "Gazette"
  link "https://example.org/201"

thing hill is city "Hill"
  also "102"
  source "Gazette"
  link "https://example.org/102"
  from 2019-06-01

thing ford is city "Ford"
  also "103"
  source "Gazette"
  link "https://example.org/103"
  until 2015-12-31
"#;
const BOOK: &str = r#"import demo.places.city

period y2020
  covers 2020

universe cities
  from "cities"
  key code of city
  size 3

measure people
  from "cities"
  value people
  unit "people"
  during y2020

measure each_people
  from "years"
  value people
  unit "people"
  during each year
"#;

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.rows(data)
    }
}
impl book::Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
fn rows(v: Value) -> Vec<Row> {
    serde_json::from_value(v).unwrap()
}
fn data(cities: Value) -> Data {
    let years = json!([{ "code": 102, "year": 2018, "people": 5 }, { "code": 102, "year": 2020, "people": 7 }]);
    Data(MemoryRows([("cities".to_owned(), rows(cities)), ("years".to_owned(), rows(years))].into()))
}
fn good() -> Value {
    json!([{ "code": 101, "people": 30 }, { "code": 201, "people": 20 }, { "code": 102, "people": 10 }])
}
fn read(text: &str, d: &Data) -> Result<Book, String> {
    let files = [("a.psefo", text), ("places.psefo", PLACES)].map(|(f, t)| (f.to_owned(), t.to_owned()));
    book::book(files.into(), Some(d), false)
}
fn answer(claim: &str, cities: Value) -> Result<String, String> {
    let d = data(cities);
    let b = read(&format!("{BOOK}\nclaim x\n  {claim}\n"), &d)?;
    let all = serde_json::to_value(book::check(&b, &d)?.0).unwrap();
    Ok(all["x"].to_string())
}
fn written(b: &Book, d: Option<&Data>) -> String {
    psefo::format(&b.read[0].document, &b.vocabulary, d.map(|d| d as &dyn Rows))
}
fn says(got: Result<String, String>, what: &[&str]) {
    let got = got.unwrap_or_else(|e| e);
    for w in what {
        assert!(got.contains(w), "{w}: {got}");
    }
}

#[test]
fn a_claim_says_an_entity_by_the_name_of_the_thing() {
    says(answer("people of harbor_s in cities is 20", good()), &["\"verdict\":\"true\""]);
    says(answer("people of harbor_s in cities is 21", good()), &["\"verdict\":\"false\""]);
    says(answer("harbor_n is 1st highest of 3 cities by people without_ties", good()), &["\"verdict\":\"true\""]);
    says(answer("people of harbour_s in cities is 20", good()), &["E203", "harbor_s"]);
    says(answer("people of north in cities is 20", good()), &["E203", "no city"]);
    says(answer("people of ford in cities is 20", good()), &["E211", "cities has no ford"]);
}

#[test]
fn a_key_that_is_no_thing_is_refused_in_the_rows_and_in_a_claim() {
    let bad = json!([{ "code": 101, "people": 30 }, { "code": 201, "people": 20 }, { "code": 999, "people": 10 }]);
    says(answer("people of harbor_s in cities is 20", bad), &["E406", "no city is \"999\""]);
    says(answer("people of code 999 is 20", good()), &["E203", "999"]);
    // a name that two have: by the label of the rows, and by the key
    let d = data(json!([{ "code": 101, "name": "Harbor" }, { "code": 201, "name": "Harbor" }, { "code": 102, "name": "Hill" }]));
    let text = BOOK.replace("of city\n", "of city\n  label name\n") + "\nclaim x\n  people of \"Harbor\" in cities is 20\n";
    assert!(read(&text, &d).err().unwrap().contains("write harbor_n or harbor_s"));
    let names = json!([{ "code": "Harbor", "people": 30 }]);
    says(answer("people of code \"Harbor\" is 30", names), &["E211", "harbor_n or harbor_s"]);
}

#[test]
fn a_code_that_became_another_is_seen_by_its_label() {
    let d =
        data(json!([{ "code": 101, "name": "harbor" }, { "code": 201, "name": "Harbor City" }, { "code": 102, "name": "Ford" }]));
    let b = read(&BOOK.replace("of city\n", "of city\n  label name\n"), &d).unwrap();
    says(book::verify_datasets(&b, &d).map(|()| String::new()), &["E406", "\"102\" is hill", "\"Ford\", which is ford"]);
}

#[test]
fn a_thing_is_not_said_at_a_time_it_was_not_there() {
    says(answer("each_people for year 2020 of hill in cities is 7", good()), &["\"verdict\":\"true\""]);
    says(
        answer("each_people for year 2018 of hill in cities is 5", good()),
        &["E202", "hill was not there in 2018", "2019-06-01"],
    );
}

#[test]
fn a_value_of_the_years_between_two_times_is_refused() {
    let places = PLACES.replace("  from 2019-06-01\n", "  from 2010-01-01 until 2017-03-01\n  from 2019-06-01\n");
    let why = |year: u16| {
        let claim = format!("{BOOK}\nclaim x\n  each_people for year {year} of hill in cities is 5\n");
        let files = [("a.psefo", claim), ("places.psefo", places.clone())].map(|(f, t)| (f.to_owned(), t));
        book::book(files.to_vec(), Some(&data(good())), false).err().unwrap_or_default()
    };
    assert!(why(2018).contains("it ended on 2017-03-01, and began again on 2019-06-01"), "{}", why(2018));
    assert!(why(2009).contains("it began on 2010-01-01"), "{}", why(2009));
    assert!(!why(2017).contains("E202") && !why(2020).contains("E202"));
}

#[test]
fn a_kind_that_nobody_declares_is_refused() {
    let d = data(good());
    let why = |t: &str| read(t, &d).err().unwrap();
    assert!(why(&BOOK.replace("of city", "of citi")).contains("there is no kind \"citi\": did you mean \"city\"?"));
    assert!(why(&BOOK.replace("import demo.places.city\n", "")).contains("write import demo.places.city"));
}

#[test]
fn the_text_is_written_back_and_the_import_is_of_use() {
    let d = data(good());
    let text = format!(
        "{BOOK}\nclaim x\n  people of harbor_s in cities\n  is 20\n\nclaim y\n  harbor_n is 1st highest\n  of 3 cities\n  by people\n  without_ties\n"
    );
    let b = read(&text, &d).unwrap();
    assert_eq!(written(&b, Some(&d)), text);
    let b = book::book(vec![("a.psefo".into(), text.clone()), ("p".into(), PLACES.into())], None, true).unwrap();
    assert_eq!(written(&b, None), text);
    let tree = book::tree(&b).unwrap();
    assert_eq!(tree["universes"]["cities"]["kinds"], json!(["city"]));
    assert!(tree.get("things").is_none(), "importing a kind brings no thing: {}", tree["things"]);
    let warnings = book::checked(&b, &d).unwrap().1;
    assert!(warnings.iter().all(|w| w.kind != "import"));
}
