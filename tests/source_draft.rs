#![cfg(feature = "source")]
use psefo::source::web::{Get, Page, Web};
use psefo::source::{Reader, Readers, check};
use std::collections::HashMap;

#[derive(Clone)]
struct Fake(String);
impl Get for Fake {
    fn get(&self, _: &str, _: u64) -> Result<Page, String> {
        Ok(Page { status: 200, body: self.0.clone().into(), ..Page::default() })
    }
}
fn web(body: &str) -> Web<Fake> {
    Web { get: Fake(body.into()), hosts: vec!["api.bank.gov.br".into()], max_bytes: 100_000, max_rows: 100, max_pages: 9 }
}
fn draft(body: &str) -> String {
    web(body).draft("https://api.bank.gov.br/series?limit=2").unwrap().text
}
fn has(text: &str, all: &[&str]) {
    all.iter().for_each(|x| assert!(text.contains(x), "no {x:?} in\n{text}"))
}

const CITIES: &str = r#"{"meta":[{"v":1}],"data":[
  {"cod_ibge":11,"nome":"Alfa","region":{"name":"North"},"people":100,"value":"1.5","beach":1,"cpf":"1","tags":[1],"made":"today"},
  {"cod_ibge":12,"nome":"Beta","region":{"name":"South"},"people":300,"value":"0.5","beach":0,"cpf":"2","tags":[],"made":"today"},
  {"cod_ibge":13,"nome":"Gama","region":{"name":"South"},"people":200,"beach":1,"cpf":"3","tags":[],"made":"today"}]}"#;

#[test]
fn a_table_gives_who_what_and_what_is_true_of_it() {
    let t = draft(CITIES);
    has(
        &t,
        &[
            "#/data\"",
            "rows 3",
            "key cod_ibge",
            "label nome",
            "size 3",
            "measure people\n",
            "measure c_value\n",
            "covers ?",
            "unit ?",
        ],
    );
    has(&t, &["\"Beta\" is 1st highest\n  of 3 bank_rows\n  by people", "\"Alfa\" is 1st lowest"]);
    has(
        &t,
        &["lists inside a row: tags", "data of people: cpf", "in every row: made = today", "Other lists of the file: #/meta (1)"],
    );
    has(&t, &["`region.name` as region_name", "a yes or no: beach"]);
    assert!(!t.contains("measure cod_ibge") && !t.contains("measure beach") && !t.contains("by c_value"), "{t}");
}

#[test]
fn what_a_person_has_to_write_is_refused_until_it_is_written() {
    let t = draft(CITIES);
    let readers = Readers::from([("web", Box::new(web(CITIES)) as Box<dyn Reader>)]);
    let run = |t: String| check(&readers, vec![("a.psefo".into(), t)], &HashMap::new());
    let e = run(t.clone()).unwrap_err();
    assert!(e.contains("\"?\"") || e.contains("'?'"), "{e}");
    let t = t.replace("covers ?", "covers 2026").replace("unit ?", "unit \"people\"").replace("name en ?", "name en \"2026\"");
    let r = run(t).unwrap();
    assert!(r["ok"] == true && r["summary"]["total"] == 2, "{r}");
}

#[test]
fn a_column_of_time_makes_a_series() {
    let t = draft("[{\"data\":\"01/01/2025\",\"valor\":\"0.16\"},{\"data\":\"01/02/2025\",\"valor\":\"1.31\"}]");
    has(&t, &["key data", "during each data", "\"01/02/2025\" is 1st highest", "asks for 2 rows and there are 2"]);
    assert!(!t.contains("covers ?"), "the time is in the data");
    let t = draft("uf;ano;casos\nAC;2023;5\nAC;2024;7\nSP;2023;50\nSP;2024;40\n");
    has(&t, &["rows 4", "key uf", "size 2", "measure casos", "during each ano"]);
}

#[test]
fn what_is_not_understood_is_said_and_not_guessed() {
    let t = draft("conta;coluna;valor\nA;bruta;1,50\nA;deduzida;2,00\nB;bruta;1.000,00\nB;deduzida;3,00\n");
    has(&t, &["a decimal comma is not read: valor", "No column names each row", "conta and coluna do together", "with where"]);
    assert!(!t.contains("universe") && !t.contains("measure "), "{t}");
    assert!(web("[]").draft("https://api.bank.gov.br/a").is_err_and(|e| e.contains("no rows")));
}
