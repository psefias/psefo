use psefo_source::web::{Get, Page, Web, rows};
use psefo_source::{Reader, Readers, check, mcp::Server};
use serde_json::{Value, json};
use std::collections::HashMap;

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
    Web { get, hosts: vec!["api.example.org".into()], max_bytes: 200, max_rows: 3 }
}
fn page(body: &str) -> Page {
    Page { status: 200, body: body.into(), ..Page::default() }
}
const AT: &str = "https://api.example.org/series?format=json";
const SERIES: &str = r#"[{"day":"01/01/2025","rate":"1.01"},{"day":"01/02/2025","rate":"0.99"}]"#;

#[test]
fn json_and_csv_give_the_same_rows() {
    let list = rows(SERIES).unwrap();
    assert_eq!(json!(list), serde_json::from_str::<Value>(SERIES).unwrap());
    assert_eq!(rows("{\"day\":\"01/01/2025\",\"rate\":\"1.01\"}\n{\"day\":\"01/02/2025\",\"rate\":\"0.99\"}\n").unwrap(), list);
    for by in [",", ";", "\t"] {
        let csv = format!("\"day\"{by}\"rate\"\r\n\"01/01/2025\"{by}\"1.01\"\r\n\"01/02/2025\"{by}\"0.99\"\r\n");
        assert_eq!(rows(&csv).unwrap(), list, "{by:?}");
    }
    assert_eq!(json!(rows("code,name\n0012,\"A, B\"\n").unwrap()), json!([{ "code": "0012", "name": "A, B" }]));
    assert_eq!(json!(rows("a;b\n1,5;\n").unwrap()), json!([{ "a": "1,5", "b": null }]));
}

#[test]
fn a_file_that_is_not_a_table_is_refused() {
    for (text, why) in [
        ("", "empty"),
        ("<html>", "gives a page"),
        ("[1]", "is an object"),
        (r#"[{"a":[1]}]"#, "one value a column"),
        (r#"[{"a":1}"#, "cannot be read"),
        ("a,a\n1,2\n", "each once"),
        ("a,b\n1\n", "CSV"),
    ] {
        let e = rows(text).unwrap_err();
        assert!(e.contains(why), "{text}: {e}");
    }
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
    assert!(web(Never).read(AT, Some("select 1")).unwrap_err().contains("has no query"));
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
        (latin.clone(), "not UTF-8"),
    ] {
        let e = web(Fake(answer)).read(AT, None).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    let said = Page { charset: Some("iso-8859-1".into()), ..latin };
    assert_eq!(web(Fake(said)).read(AT, None).unwrap().rows[0]["name"], "São");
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
