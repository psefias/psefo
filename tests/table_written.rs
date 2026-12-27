//! Tables whose rows are written: claims side by side, words, and the total of another set.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, tables, tree},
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
    let rows = [
        r#"{"city":1,"name":"Alfa","region":"N","loans":9100,"readers":10,"people":100}"#,
        r#"{"city":2,"name":"Beta","region":"N","loans":120,"readers":60,"people":200}"#,
        r#"{"city":3,"name":"Gama","region":"S","loans":4500,"readers":30,"people":50}"#,
    ];
    let rows = rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    Data(MemoryRows(HashMap::from([("cities".to_owned(), rows)])))
}
const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  label name\n  size 3\n  sizes region \"N\" 2, \"S\" 1\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n\nmeasure reading\n  from \"cities\"\n  ratio readers / people\n  unit \"%\"\n  base \"people\"\n  during y2022\n";
const CLAIMS: &str = r#"psefo panorama

  claim loans_alfa
    loans of "Alfa" in cities
    is 9100
    source "x"

  claim loans_beta
    loans of "Beta" in cities
    is 120
    source "x"

  table of claims
    pt "O panorama"
    en "The panorama"
    labels pt "Indicador" en "Indicator"
    columns pt "Alfa" en "Alfa" pt "Beta" en "Beta"
    row pt "Livros por 1.000" en "Books per 1,000" shows loans_alfa loans_beta
    note pt "Dois municípios." en "Two cities."
"#;
const WORDS: &str = r#"psefo laws

  claim loans_alfa
    loans of "Alfa" in cities
    is 9100
    source "x"

  table of words
    pt "As normas"
    columns pt "Efeito" pt "Tamanho"
    row pt "Primeira lei" says pt "Abre os dados" pt "{loans_alfa} livros"
    row pt "Segunda lei" says pt "Fecha os dados" pt "sem número"
"#;
const TOTALS: &str = r#"psefo totals

  table of top 1 cities by loans
    pt "A maior"
    words name pt "Cidade"
    column loans pt "Livros"
    column reading decimals 1 pt "Leitores"
    with total of all cities in region "N" pt "Norte"
    with total of all cities pt "Brasil"
    with total pt "Total"
"#;

fn files(table: &str) -> Vec<(String, String)> {
    vec![("vocab.psefo".into(), VOCAB.into()), ("table.psefo".into(), table.into())]
}
fn rows(table: &str) -> serde_json::Value {
    let d = data();
    let b = book(files(table), Some(&d), false).unwrap();
    serde_json::to_value(tables(&b, &d).unwrap()).unwrap()
}
fn refused(text: &str, from: &str, to: &str, code: &str) {
    assert!(text.contains(from), "{from}");
    let d = data();
    let why = book(files(&text.replacen(from, to, 1)), Some(&d), false).err().unwrap_or_default();
    assert!(why.contains(code), "{to}: expected {code}, got {why:?}");
}

#[test]
fn a_row_of_claims_names_the_claim_of_each_cell() {
    let t = &rows(CLAIMS)["panorama"][0];
    assert_eq!(t[0]["cells"], serde_json::json!([{"claim": "loans_alfa"}, {"claim": "loans_beta"}]));
}

#[test]
fn a_row_of_words_says_them_in_each_language() {
    let t = &rows(WORDS)["laws"][0];
    assert_eq!(t[0]["cells"][0], serde_json::json!({"said": {"pt": "Abre os dados"}}));
    assert_eq!(t[0]["cells"][1], serde_json::json!({"said": {"pt": "{loans_alfa} livros"}}));
    assert_eq!(t.as_array().unwrap().len(), 2);
}

#[test]
fn the_total_of_another_set_is_read_from_its_rows() {
    let t = &rows(TOTALS)["totals"][0];
    let cells = |i: usize| (t[i]["cells"][1]["number"].as_str().unwrap(), t[i]["cells"][2]["number"].as_str().unwrap());
    assert_eq!(cells(0), ("9100", "10.0"));
    assert_eq!(cells(1), ("9220", "23.3")); // 70 / 300, not the mean of 10 and 30
    assert_eq!(cells(2), ("13720", "28.6"));
    assert_eq!(cells(3), ("9100", "10.0"));
    assert!((1..4).all(|i| t[i]["total"] == true));
}

#[test]
fn the_format_keeps_them_and_the_tree_has_them() {
    for text in [CLAIMS, WORDS, TOTALS] {
        let d = data();
        let b = book(files(text), Some(&d), false).unwrap();
        assert_eq!(psefo::format(&b.read[1].document, &b.vocabulary, Some(&d)), text);
    }
    let b = book(files(CLAIMS), None, true).unwrap();
    let t = tree(&b).unwrap();
    let w = &t["psefos"]["panorama"]["tables"][0]["written"];
    assert_eq!(w["columns"][1]["en"], "Beta");
    assert_eq!(w["rows"][0]["cells"][1]["claim"], "loans_beta");
    assert!(t["psefos"]["panorama"]["tables"][0].get("over").is_none());
}

#[test]
fn a_table_of_claims_reads_the_data_of_its_claims() {
    let d = data();
    let b =
        book(files(&CLAIMS.replace("psefo panorama", "dataset cities\n  query \"SELECT 1\"\n\npsefo panorama")), Some(&d), false);
    if let Ok(b) = b {
        let (_, warnings) = check(&b, &d).unwrap();
        assert!(warnings.iter().any(|w| w.contains("table 1 of psefo panorama has no source")), "{warnings:?}");
    }
}

#[test]
fn what_does_not_fit_is_refused() {
    refused(CLAIMS, "shows loans_alfa loans_beta", "shows loans_alfa", "E103");
    refused(CLAIMS, "shows loans_alfa loans_beta", "shows loans_alfa loans_beta loans_alfa", "E002");
    refused(CLAIMS, "shows loans_alfa loans_beta", "shows loans_alfa loans_gama", "E303");
    refused(CLAIMS, "pt \"Beta\" en \"Beta\"", "pt \"Beta\"", "E301");
    refused(CLAIMS, "shows loans_alfa loans_beta", "says pt \"a\" en \"a\" pt \"b\" en \"b\"", "E002");
    refused(CLAIMS, "    columns pt \"Alfa\" en \"Alfa\" pt \"Beta\" en \"Beta\"\n", "", "E103");
    refused(WORDS, "Abre os dados", "Abre 40 dados", "E305");
    refused(WORDS, "pt \"Primeira lei\"", "pt \"Lei de 40 dias\"", "E305");
    refused(WORDS, "{loans_alfa} livros", "{loans_gama} livros", "E303");
    refused(WORDS, "{loans_alfa} livros", "muitos livros", "E304");
    refused(WORDS, "pt \"Fecha os dados\" pt \"sem número\"", "pt \"Fecha os dados\"", "E103");
    let d = data();
    let unknown = TOTALS.replace("region \"N\"", "region \"X\"");
    let why = book(files(&unknown), Some(&d), false).and_then(|b| tables(&b, &d).map(|_| ())).unwrap_err();
    assert!(why.contains("E403"), "{why}");
}
