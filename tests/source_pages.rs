//! A list that a server gives in pages is read whole, or refused.
#![cfg(feature = "source")]
use psefo::source::{
    Answer, Reader,
    web::{Get, Page, Web},
};
use serde_json::{Value, json};
use std::cell::RefCell;

/// A server of seven rows that answers by the address, and what was asked of it.
struct Server<F>(F, RefCell<Vec<String>>);
impl<F: Fn(&str) -> (Value, Option<String>)> Get for Server<F> {
    fn get(&self, address: &str, _: u64) -> Result<Page, String> {
        self.1.borrow_mut().push(address.into());
        let (body, link) = self.0(address);
        Ok(Page { status: 200, link, body: body.to_string().into_bytes(), ..Page::default() })
    }
}
fn server<F: Fn(&str) -> (Value, Option<String>)>(f: F) -> Web<Server<F>> {
    let hosts = vec!["api.example.org".into()];
    Web { get: Server(f, RefCell::default()), hosts, max_bytes: 100_000, max_rows: 100, max_pages: 9 }
}
fn number(address: &str, name: &str) -> usize {
    let value = address.split(['?', '&']).find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    value.map_or(0, |v| v.parse().unwrap())
}
/// Three rows of the seven.
fn from(start: usize) -> Vec<Value> {
    (start..7).take(3).map(|i| json!({ "id": i })).collect()
}
const AT: &str = "https://api.example.org/list";
fn seven(a: Result<Answer, String>) {
    let ids: Vec<_> = a.unwrap().rows.iter().map(|r| r["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, [0, 1, 2, 3, 4, 5, 6])
}

#[test]
fn every_way_of_saying_the_next_page_gives_the_whole_list() {
    let to = |a: &str| format!("{AT}?pagina={}", number(a, "pagina") + 1);
    let links = server(|a| {
        let p = number(a, "pagina");
        let next = if p < 3 {
            json!([{ "rel": "next", "href": to(a) }, { "rel": "last", "href": format!("{AT}?pagina=3") }])
        } else {
            json!([])
        };
        (json!({ "dados": from((p - 1) * 3), "links": next }), None)
    });
    seven(links.read(&format!("{AT}?pagina=1#/dados"), None));
    assert_eq!(links.get.1.borrow().len(), 3);

    // CKAN: from the root of the server, and a next page after the last one
    let ckan = |total: Option<u64>| {
        server(move |a| {
            let o = number(a, "offset");
            let next = format!("/list?limit=3&offset={}", o + 3);
            (json!({ "result": { "records": from(o), "_links": { "next": next }, "total": total } }), None)
        })
    };
    seven(ckan(Some(7)).read(&format!("{AT}?limit=3#/result/records"), None));
    seven(ckan(None).read(&format!("{AT}?limit=3#/result/records"), None));

    // the number of the page, from one or from zero
    for first in [1, 0] {
        let numbered = server(|a| {
            (json!({ "data": from((number(a, "pagina") - first) * 3), "totalPaginas": 3, "totalRegistros": 7 }), None)
        });
        seven(numbered.read(&format!("{AT}?pagina={first}&tamanhoPagina=3#/data"), None));
        let counted = server(|a| (json!({ "data": from((number(a, "page") - first) * 3), "totalPages": 3 }), None));
        seven(counted.read(&format!("{AT}?size=3&page={first}#/data"), None));
    }
    // a map server, whose total is the only thing it says
    let wfs = server(|a| (json!({ "features": from(number(a, "startIndex")), "numberMatched": 7, "numberReturned": 3 }), None));
    seven(wfs.read(&format!("{AT}?service=WFS&count=3#/features"), None));
    assert_eq!(wfs.get.1.borrow()[2], format!("{AT}?service=WFS&count=3&startIndex=6"));
    // the header of the answer, and a link that a server behind another writes
    let header = server(|a| {
        let p = number(a, "p");
        let link = format!("<{AT}?p=0>; rel=\"first\", <{}?p={}>; rel=\"next\"", AT.replace("https", "http"), p + 1);
        (json!(from(p * 3)), (p < 2).then_some(link))
    });
    seven(header.read(AT, None));
    let next = server(|a| {
        let p = number(a, "p");
        (json!({ "count": 7, "next": (p < 2).then(|| format!("?p={}", p + 1)), "results": from(p * 3) }), None)
    });
    seven(next.read(&format!("{AT}#/results"), None));
    assert!(next.draft(AT).is_ok(), "a draft reads the pages too");
    let described = server(|_| {
        let fields: Vec<_> = (0..9).map(|i| json!({ "id": format!("c{i}"), "type": "text" })).collect();
        (json!({ "result": { "fields": fields, "records": from(4), "total": 3 } }), None)
    });
    assert!(described.draft(AT).unwrap().text.contains("#/result/records"), "the columns are not the rows")
}

#[test]
fn a_list_that_does_not_come_whole_is_refused() {
    let why = |w: Result<Answer, String>, says: &str| {
        let e = w.unwrap_err();
        assert!(e.contains(says), "{says}: {e}")
    };
    let numbered = |f: fn(usize) -> Value| server(move |a| (f(number(a, "page")), None));
    let at = format!("{AT}?page=1#/data");
    let same = numbered(|_| json!({ "data": from(0), "total": 7 }));
    why(same.read(&at, None), "page 2 has a row of a page before it");
    let empty = numbered(|p| json!({ "data": if p == 1 { from(0) } else { vec![] }, "total": 7 }));
    why(empty.read(&at, None), "page 2 has no rows");
    let from_zero = numbered(|p| json!({ "data": from(p * 3), "pages": 3 }));
    why(from_zero.read(&at, None), "page 3 has no rows");
    let moving = numbered(|p| json!({ "data": from((p - 1) * 3), "total": 6 + p }));
    why(moving.read(&at, None), "changed while");
    let over = numbered(|p| json!({ "data": from((p - 1) * 3), "total": 5 }));
    why(over.read(&at, None), "says there are 5 rows, and its pages have 6");
    let fine = numbered(|p| json!({ "data": from(p.saturating_sub(1) * 3), "total": 7 }));
    why(fine.read(&format!("{AT}?page=2#/data"), None), "not the first");
    why(fine.read(&format!("{AT}#/data"), None), "only a part of the rows");
}

#[test]
fn a_list_too_long_is_refused_at_the_first_page_and_no_other_host_is_opened() {
    let one = |body: Value, at: &str, says: &str| {
        let web = server(move |_| (body.clone(), None));
        let e = web.read(&format!("{AT}?page=1#{at}"), None).unwrap_err();
        assert!(e.contains(says) && web.get.1.borrow().len() == 1, "{says}: {e}")
    };
    one(json!({ "data": from(0), "total": 90 }), "/data", "30 pages, and the limit is 9");
    one(json!({ "data": from(0), "total": 2_403_396 }), "/data", "2403396 rows, and the limit is 100");
    let far = json!([{ "rel": "next", "href": format!("{AT}?page=2") }, { "rel": "last", "href": format!("{AT}?page=1757") }]);
    one(json!({ "data": from(0), "links": far }), "/data", "1757 pages");
    let other = json!([{ "rel": "next", "href": "https://other.example.org/list?page=2" }]);
    one(json!({ "data": from(0), "links": other }), "/data", "other.example.org is not allowed");
    let endless = server(|a| {
        let p = number(a, "page");
        (json!({ "data": [{ "id": p }], "hasMore": true }), None)
    });
    assert!(endless.read(&format!("{AT}?page=1#/data"), None).unwrap_err().contains("more than 9 pages"));
    assert_eq!(endless.get.1.borrow().len(), 9);
    let heavy = Web { max_bytes: 80, ..server(|a| (json!({ "data": from(number(a, "page") * 3 - 3), "total": 7 }), None)) };
    assert!(heavy.read(&format!("{AT}?page=1#/data"), None).unwrap_err().contains("more than 80 bytes"));
}
