use psefo_source::web::{Get, Page, Web, rows};
use psefo_source::{Reader, Readers, check, mcp::Server};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;

struct Fake(Page);
impl Get for Fake {
    fn get(&self, _: &str, _: u64) -> Result<Page, String> {
        Ok(self.0.clone())
    }
}
/// A fake that fails the test when it is reached.
struct Never;
impl Get for Never {
    fn get(&self, address: &str, _: u64) -> Result<Page, String> {
        panic!("{address} was opened")
    }
}
fn web<G>(get: G) -> Web<G> {
    Web { get, hosts: vec!["api.example.org".into()], max_bytes: 200, max_rows: 3, max_pages: 9 }
}
fn page(body: &str) -> Page {
    Page { status: 200, body: body.into(), ..Page::default() }
}
const AT: &str = "https://api.example.org/series?format=json";
const SERIES: &str = r#"[{"day":"01/01/2025","rate":"1.01"},{"day":"01/02/2025","rate":"0.99"}]"#;

#[test]
fn json_and_csv_give_the_same_rows() {
    let list = rows(SERIES, None).unwrap();
    assert_eq!(json!(list), serde_json::from_str::<Value>(SERIES).unwrap());
    assert_eq!(
        rows("{\"day\":\"01/01/2025\",\"rate\":\"1.01\"}\n{\"day\":\"01/02/2025\",\"rate\":\"0.99\"}\n", None).unwrap(),
        list
    );
    for by in [",", ";", "\t"] {
        let csv = format!("\"day\"{by}\"rate\"\r\n\"01/01/2025\"{by}\"1.01\"\r\n\"01/02/2025\"{by}\"0.99\"\r\n");
        assert_eq!(rows(&csv, None).unwrap(), list, "{by:?}");
    }
    assert_eq!(json!(rows("code,name\n0012,\"A, B\"\n", None).unwrap()), json!([{ "code": "0012", "name": "A, B" }]));
    assert_eq!(json!(rows("a;b\n1,5;\n", None).unwrap()), json!([{ "a": "1,5", "b": null }]));
}

#[test]
fn a_file_that_is_not_a_table_is_refused() {
    for (text, why) in [
        ("", "empty"),
        ("<html>", "gives a page"),
        ("[1]", "is an object"),
        (r#"[{"a":1}"#, "cannot be read"),
        ("a,a\n1,2\n", "each once"),
        ("a,b\n1\n", "CSV"),
    ] {
        let e = rows(text, None).unwrap_err();
        assert!(e.contains(why), "{text}: {e}");
    }
}

#[test]
fn the_address_says_where_the_rows_are_inside_the_file() {
    let file = r#"{"dados":[{"id":1},{"id":2}],"links":[{"rel":"self"},{"rel":"last"}],"a/b":{"c":[{"x":1}]}}"#;
    assert_eq!(json!(rows(file, Some("/dados")).unwrap()), json!([{ "id": 1 }, { "id": 2 }]));
    assert_eq!(json!(rows(file, Some("/a~1b/c")).unwrap()), json!([{ "x": 1 }]));
    for (text, at, why) in [
        (file, None, "a list of rows is at #/dados, #/links"),
        (file, Some("/items"), "nothing at #/items"),
        (r#"{"a":{"b":1}}"#, Some("/a"), "not a list of rows"),
        ("a,b\n1,2\n", Some("/a"), "only in JSON"),
    ] {
        let e = rows(text, at).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    let whole = Web { max_bytes: 500, ..web(Fake(page(file))) };
    let lists = web(Fake(page(r#"[{"a":[1],"b":2}]"#)));
    assert!(lists.read(AT, None).unwrap_err().contains("one value a column"));
    assert_eq!(json!(lists.read(AT, Some(&format!("select b from {AT}"))).unwrap().rows), json!([{ "b": 2 }]));
    assert_eq!(whole.read("https://api.example.org/a?b=1#/dados", None).unwrap().rows.len(), 2);
}

#[test]
fn one_page_of_many_is_not_taken_for_the_whole() {
    for (text, at) in [
        (r#"{"items":[{"a":1}],"hasMore":true}"#, "/items"),
        (r#"{"value":[{"a":1}],"@odata.nextLink":"https://x"}"#, "/value"),
        (r#"{"dados":[{"a":1}],"links":[{"rel":"self"},{"rel":"next","href":"https://x"}]}"#, "/dados"),
        (r#"[{"page":1,"pages":14},[{"a":1}]]"#, "/1"),
        (r#"{"data":[{"a":1}],"totalPaginas":3}"#, "/data"),
        (r#"{"result":{"records":[{"a":1}],"total":20}}"#, "/result/records"),
        (r#"{"features":[{"a":1}],"numberMatched":9}"#, "/features"),
    ] {
        let e = rows(text, Some(at)).unwrap_err();
        assert!(e.contains("only a part of the rows"), "{text}: {e}");
    }
    for (text, at) in [
        (r#"{"data":[{"a":1}],"total":1,"totalPaginas":1}"#, "/data"),
        (r#"{"items":[{"a":1}],"hasMore":false}"#, "/items"),
        (r#"[{"page":1,"pages":1},[{"a":1}]]"#, "/1"),
    ] {
        assert_eq!(rows(text, Some(at)).unwrap().len(), 1);
    }
}

#[test]
fn a_structure_gives_a_column_to_each_of_its_parts() {
    let r = rows(r#"[{"id":11,"region":{"id":1,"of":{"name":"North"}}}]"#, None).unwrap();
    assert_eq!(json!(r), json!([{ "id": 11, "region.id": 1, "region.of.name": "North" }]));
    let e = rows(r#"[{"a.b":1,"a":{"b":2}}]"#, None).unwrap_err();
    assert!(e.contains("two columns \"a.b\""), "{e}");
}

#[test]
fn only_a_named_host_is_opened() {
    for (address, why) in [
        ("http://api.example.org/a", "https address"),
        ("file:///etc/passwd", "https address"),
        ("https://other.org/a", "--host other.org"),
        ("https://api.example.org.other.org/a", "not allowed"),
        ("https://api.example.org@other.org/a", "plain name"),
        ("https://api.example.org:8443/a", "plain name"),
        ("https://other.org\\@api.example.org/a", "plain name"),
    ] {
        let e = web(Never).read(address, None).unwrap_err();
        assert!(e.contains(why), "{address}: {e}");
    }
}

#[test]
fn an_answer_that_is_not_the_file_is_refused() {
    let to = Page { status: 302, location: Some("https://other.org/a".into()), ..Page::default() };
    let latin = Page { body: b"name\nS\xe3o\n".into(), ..page("") };
    for (answer, why) in [
        (to, "sends to https://other.org/a"),
        (Page { status: 404, ..page("{}") }, "answered 404"),
        (page(&"a".repeat(201)), "more than 200 bytes"),
        (page("a\n1\n2\n3\n4\n"), "has 4 rows"),
        (Page { charset: Some("utf-8".into()), ..latin.clone() }, "neither UTF-8"),
        (Page { body: b"name\n\x93S\xe3o\x94\n".into(), ..page("") }, "neither UTF-8"),
    ] {
        let e = web(Fake(answer)).read(AT, None).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    for charset in [Some("iso-8859-1".into()), None] {
        let said = Page { charset, ..latin.clone() };
        assert_eq!(web(Fake(said)).read(AT, None).unwrap().rows[0]["name"], "São");
    }
}

fn zipped(files: &[(&str, &[u8])]) -> Page {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, body) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body).unwrap()
    }
    Page { body: z.finish().unwrap().into_inner(), ..page("") }
}
#[test]
fn one_file_of_a_zip_is_read_by_its_name() {
    let all = zipped(&[("AC.csv", b"uf;name\nAC;Jo\xe3o\n"), ("read me.pdf", b"%PDF"), ("big.csv", &[b'a'; 5000])]);
    let web = Web { max_bytes: 1000, ..web(Fake(all)) };
    let read = |at: &str| web.read(&format!("https://api.example.org/all.zip{at}"), None);
    assert_eq!(json!(read("#AC.csv").unwrap().rows), json!([{ "uf": "AC", "name": "João" }]));
    assert!(read("").unwrap_err().contains("#AC.csv, #big.csv"));
    assert!(read("#SP.csv").unwrap_err().contains("no \"SP.csv\""));
    assert!(read("#big.csv").unwrap_err().contains("more than 1000 bytes"), "it is small only while it is closed");
}

#[test]
fn a_query_over_a_file_chooses_columns_and_rows() {
    let file = r#"[{"made":"today","uf":"AC","seats":8,"a b":"x"},{"made":"today","uf":"SP","seats":70,"a b":null}]"#;
    let web = web(Fake(page(file)));
    let read = |sql: &str| web.read(AT, Some(&sql.replace("{{s}}", AT))).map(|a| json!(a.rows));
    assert_eq!(
        read("-- a.psefo:9\nSELECT uf, seats AS n FROM {{s}}").unwrap(),
        json!([{ "uf": "AC", "n": 8 }, { "uf": "SP", "n": 70 }])
    );
    assert_eq!(read("select `a b` as x from `{{s}}`\nwhere uf = 'AC' and seats = 8;").unwrap(), json!([{ "x": "x" }]));
    assert_eq!(read("select * from {{s}} where uf = 'it''s'").unwrap(), json!([]));
    for (sql, why) in [
        ("select sum(seats) from {{s}}", "only this is known"),
        ("select uf from {{s}} where uf = 'AC' or uf = 'SP'", "only this is known"),
        ("select uf from {{s}} where seats > 8", "only this is known"),
        ("select uf from {{s}} order by uf", "only this is known"),
        ("select uf from {{s}} where uf = SP", "only this is known"),
        ("select uf from {{s}} where uf = 'AC", "not closed"),
        ("select uf seats from {{s}}", "only this is known"),
        ("select uf, from {{s}}", "a column is expected"),
        ("delete from {{s}}", "only this is known"),
        ("select uf from other", "not over its source"),
        ("select city from {{s}}", "no column \"city\": it has made, uf"),
        ("select uf from {{s}} where city = 'x'", "no column \"city\""),
        ("select uf, seats as uf from {{s}}", "two columns are named"),
    ] {
        let e = read(sql).unwrap_err();
        assert!(e.contains(why), "{sql}: {e}");
    }
}

fn text(print: &str) -> String {
    format!(
        "source bank\n  kind web\n  address \"{AT}\"\n
dataset \"prices\"\n  source \"The bank\"\n  from bank\n  rows 2\n  rows_sha256 \"{print}\"\n
period q1\n  covers 2025\n  name en \"2025\"\n
universe months\n  from \"prices\"\n  key day\n  label day\n  size 2\n  name en \"months\"\n
measure rate\n  from \"prices\"\n  value rate\n  unit \"points\"\n  during q1\n  name en \"rate\"\n
claim first\n  \"01/01/2025\" is 1st highest\n  of 2 months\n  by rate\n  without_ties\n"
    )
}
#[test]
fn a_claim_is_checked_over_the_file_and_a_change_in_it_is_refused() {
    let readers = || Readers::from([("web", Box::new(web(Fake(page(SERIES)))) as Box<dyn Reader>)]);
    let mut s = Server::new(readers());
    let q = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "query", "arguments": { "address": AT } } });
    let print = s.answer(&q).unwrap()["result"]["structuredContent"]["rows_sha256"].as_str().unwrap().to_owned();
    let run = |print: &str| check(&readers(), vec![("a.psefo".into(), text(print))], &HashMap::new());
    assert_eq!(run(&print).unwrap()["ok"], true);
    assert!(run(&"0".repeat(64)).unwrap_err().contains("E402"));
}
