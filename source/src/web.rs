//! Rows of a CSV or JSON file at an https address, as an office of statistics publishes it. Only the hosts that whoever runs
//! the program names are read, so that a text written by somebody else opens no other address.
use crate::select::Select;
use crate::{Answer, Reader};
use psefo::{Row, prints};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Read;
use std::time::Duration;

const LARGEST: u64 = 100_000_000;

/// What a server answered. A redirect gives `location` and is not followed: it may leave the allowed hosts.
#[derive(Clone, Default)]
pub struct Page {
    pub status: u16,
    pub location: Option<String>,
    pub charset: Option<String>,
    pub body: Vec<u8>,
}
/// What gets an address: the network, or a test. It reads no more than `most` bytes and one, which says there was more.
pub trait Get {
    fn get(&self, address: &str, most: u64) -> Result<Page, String>;
}

pub struct Https(ureq::Agent);
impl Default for Https {
    fn default() -> Self {
        let limits = ureq::Agent::config_builder().https_only(true).max_redirects(0).max_redirects_will_error(false);
        Self(limits.http_status_as_error(false).timeout_global(Some(Duration::from_secs(120))).build().into())
    }
}
impl Get for Https {
    fn get(&self, address: &str, most: u64) -> Result<Page, String> {
        let mut r = self.0.get(address).call().map_err(|e| format!("the address did not answer: {e}"))?;
        let header = |name| r.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let (status, location) = (r.status().as_u16(), header("location"));
        let charset = header("content-type")
            .and_then(|t| t.split_once("charset=").map(|(_, c)| c.trim_matches(|c| c == '"' || c == ' ').to_ascii_lowercase()));
        let mut body = vec![];
        r.body_mut().as_reader().take(most + 1).read_to_end(&mut body).map_err(|e| format!("the answer stopped: {e}"))?;
        Ok(Page { status, location, charset, body })
    }
}

/// The files of the web as a source.
pub struct Web<G> {
    pub get: G,
    pub hosts: Vec<String>,
    pub max_bytes: u64,
    pub max_rows: usize,
}

/// The host of an address that may be read. One that carries a user or a port is refused, for it may hide another host.
fn host(address: &str) -> Result<String, String> {
    let rest = address.strip_prefix("https://").ok_or("a source of kind web has an https address")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return Err(format!("\"{host}\" is not the plain name of a host"));
    }
    Ok(host.to_ascii_lowercase())
}

/// The text of a file. One that is not UTF-8 is read as ISO-8859-1, which old files of the government are, when nobody says
/// otherwise and it has none of the bytes that only a neighbour of that alphabet has.
fn text(body: Vec<u8>, charset: Option<&str>) -> Result<String, String> {
    let latin = |b: &[u8]| b.iter().map(|b| *b as char).collect::<String>();
    let text = match charset {
        Some("iso-8859-1" | "latin1") => latin(&body),
        _ => match String::from_utf8(body) {
            Ok(t) => t,
            Err(e) if charset.is_none() && !e.as_bytes().iter().any(|b| (0x80..0xa0).contains(b)) => latin(e.as_bytes()),
            Err(_) => return Err("the file is neither UTF-8 nor ISO-8859-1".into()),
        },
    };
    Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

/// One file of a zip, by its name, which the end of the address says. It is opened up to `most` bytes.
fn unzip(body: Vec<u8>, name: Option<&str>, most: u64) -> Result<Vec<u8>, String> {
    let bad = |e: zip::result::ZipError| format!("the zip cannot be read: {e}");
    let mut all = zip::ZipArchive::new(std::io::Cursor::new(body)).map_err(bad)?;
    let Some(i) = name.and_then(|n| all.index_for_name(n)) else {
        let mut names: Vec<_> = all.file_names().flatten().filter(|n| !n.ends_with('/')).collect();
        names.sort_unstable();
        let what = name.map_or("which file of the zip is read".into(), |n| format!("the zip has no \"{n}\""));
        return Err(format!("{what}: say it at the end of the address, as #{}", names.join(", #")));
    };
    let mut out = vec![];
    all.by_index(i).map_err(bad)?.take(most + 1).read_to_end(&mut out).map_err(|e| format!("the zip cannot be read: {e}"))?;
    Ok(out)
}

/// Puts the values of an object in a row. A structure gives a column to each of its parts, as in `region.name`.
fn put(row: &mut Row, before: &str, from: Row) -> Result<(), String> {
    for (name, v) in from {
        let name = format!("{before}{name}");
        match v {
            Value::Object(parts) => put(row, &format!("{name}."), parts)?,
            Value::Array(_) => return Err(format!("column \"{name}\" is a list: a row has one value a column")),
            _ if row.contains_key(&name) => return Err(format!("the row has two columns \"{name}\"")),
            _ => _ = row.insert(name, v),
        }
    }
    Ok(())
}
fn flat(v: Value) -> Result<Row, String> {
    let Value::Object(from) = v else { return Err("a row of JSON is an object, with the names of the columns".into()) };
    let mut row = Row::new();
    put(&mut row, "", from)?;
    Ok(row)
}

/// Whether the file says that it is one page of many, in the ways servers of open data say it.
fn partial(file: &Value) -> bool {
    let next = |l: &Value| l["rel"] == "next";
    file["hasMore"] == true
        || file.get("@odata.nextLink").is_some()
        || file["links"].as_array().is_some_and(|l| l.iter().any(next))
        || matches!((file[0]["page"].as_u64(), file[0]["pages"].as_u64()), (Some(_), Some(n)) if n > 1)
}
/// The list of rows at a place inside the file, as in `#/dados`.
fn inside(mut file: Value, at: &str) -> Result<Vec<Value>, String> {
    if partial(&file) {
        return Err(
            "the file has only a part of the rows, and says there is another page: ask for all of them in the address".into()
        );
    }
    match file.pointer_mut(at).map(Value::take) {
        Some(Value::Array(rows)) => Ok(rows),
        Some(_) => Err(format!("what is at #{at} is not a list of rows")),
        None => Err(format!("the file has nothing at #{at}")),
    }
}

/// The rows of CSV. A cell stays the text it is, so that no zero of a code and no digit is lost; an empty one has no value.
fn csv(text: &str) -> Result<Vec<Row>, String> {
    let head = text.lines().next().unwrap_or_default();
    let count = |c: char| head.matches(c).count();
    let by = [',', ';', '\t'].into_iter().rev().max_by_key(|c| count(*c)).unwrap_or(',');
    let mut file = csv::ReaderBuilder::new().delimiter(by as u8).from_reader(text.as_bytes());
    let names = file.headers().map_err(|e| e.to_string())?.clone();
    let mut seen = HashSet::new();
    if let Some(n) = names.iter().find(|n| n.trim().is_empty() || !seen.insert(*n)) {
        return Err(format!("the first line names the columns, each once: \"{n}\""));
    }
    file.records()
        .map(|r| {
            let r = r.map_err(|e| e.to_string())?;
            let cell = |c: &str| if c.is_empty() { Value::Null } else { c.into() };
            Ok(names.iter().zip(&r).map(|(n, c)| (n.to_owned(), cell(c))).collect())
        })
        .collect()
}

/// The rows of a file: a list of JSON, or the one `at` a place inside it, JSON one object a line, or CSV with `,`, `;` or a tab.
pub fn rows(text: &str, at: Option<&str>) -> Result<Vec<Row>, String> {
    let json = |e: serde_json::Error| format!("the JSON cannot be read: {e}");
    let first = text.trim_start().chars().next();
    match (first, at) {
        (None, _) => Err("the file is empty".into()),
        (Some('<'), _) => Err("the address gives a page, not a CSV or JSON file".into()),
        (Some('[' | '{'), Some(at)) => inside(serde_json::from_str(text).map_err(json)?, at)?.into_iter().map(flat).collect(),
        (_, Some(at)) => Err(format!("#{at} is a place inside a file, and there is one only in JSON")),
        (Some('['), None) => serde_json::from_str::<Vec<Value>>(text).map_err(json)?.into_iter().map(flat).collect(),
        (Some('{'), None) => {
            let all: Vec<Value> = serde_json::Deserializer::from_str(text).into_iter().collect::<Result<_, _>>().map_err(json)?;
            if let [Value::Object(file)] = &all[..] {
                let lists: Vec<String> = file.iter().filter(|(_, v)| v.is_array()).map(|(n, _)| format!("#/{n}")).collect();
                if !lists.is_empty() {
                    return Err(format!(
                        "the file is one object: a list of rows is at {}, at the end of the address",
                        lists.join(", ")
                    ));
                }
            }
            all.into_iter().map(flat).collect()
        }
        (Some(_), None) => csv(text),
    }
}

impl<G: Get> Reader for Web<G> {
    fn read(&self, address: &str, sql: Option<&str>) -> Result<Answer, String> {
        let select = sql.map(|q| Select::read(q, address)).transpose()?;
        let host = host(address)?;
        let (address, mut at) = address.split_once('#').map_or((address, None), |(a, at)| (a, Some(at)));
        if !self.hosts.contains(&host) {
            return Err(format!("the host {host} is not allowed: --host {host}"));
        }
        let most = self.max_bytes.min(LARGEST);
        let page = self.get.get(address, most)?;
        match (page.status, &page.location) {
            (200, _) => {}
            (300..400, Some(to)) => return Err(format!("the address sends to {to}: write that one")),
            (s, _) => return Err(format!("the address answered {s}")),
        }
        let bytes = page.body.len() as u64;
        let fits = |b: &[u8]| {
            if b.len() as u64 > most { Err(format!("the file has more than {most} bytes, which is the limit")) } else { Ok(()) }
        };
        fits(&page.body)?;
        let (mut body, mut charset) = (page.body, page.charset);
        if body.starts_with(b"PK\x03\x04") {
            body = unzip(body, at.take(), most)?;
            charset = None;
            fits(&body)?
        }
        let mut rows = rows(&text(body, charset.as_deref())?, at)?;
        if let Some(s) = select {
            rows = s.of(rows)?
        }
        if rows.len() > self.max_rows {
            return Err(format!("the file has {} rows, and the limit is {}", rows.len(), self.max_rows));
        }
        Ok(Answer { print: prints::rows(&rows), rows, bytes })
    }
}
