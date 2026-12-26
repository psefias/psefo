//! Rows of a CSV or JSON file at an https address, as an office of statistics publishes it. Only the hosts that whoever runs
//! the program names are read, so that a text written by somebody else opens no other address.
use crate::source::draft::{Draft, draft};
use crate::source::pages::{self, Says};
use crate::source::select::Select;
use crate::source::{Answer, Reader};
use crate::{Row, prints};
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
    /// The header `Link`, where some servers say the next page.
    pub link: Option<String>,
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
        let ask = || self.0.get(address).call().map_err(|e| format!("the address did not answer: {e}"));
        let mut r = ask()?;
        // a server that is busy for a moment is asked once more
        if matches!(r.status().as_u16(), 429 | 502..=504) {
            std::thread::sleep(Duration::from_secs(3));
            r = ask()?
        }
        let header = |name| r.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let (status, location) = (r.status().as_u16(), header("location"));
        let link = header("link");
        let charset = header("content-type")
            .and_then(|t| t.split_once("charset=").map(|(_, c)| c.trim_matches(|c| c == '"' || c == ' ').to_ascii_lowercase()));
        let mut body = vec![];
        r.body_mut().as_reader().take(most + 1).read_to_end(&mut body).map_err(|e| format!("the answer stopped: {e}"))?;
        Ok(Page { status, location, charset, link, body })
    }
}

/// The files of the web as a source.
pub struct Web<G> {
    pub get: G,
    pub hosts: Vec<String>,
    pub max_bytes: u64,
    pub max_rows: usize,
    pub max_pages: u64,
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

/// Refuses a list inside a row. A query may leave its column out before.
fn plain(rows: Vec<Row>) -> Result<Vec<Row>, String> {
    match rows.iter().flatten().find(|(_, v)| v.is_array()) {
        Some((name, _)) => Err(format!("column \"{name}\" is a list: a row has one value a column, and sql may leave it out")),
        None => Ok(rows),
    }
}

/// Every list of rows inside a file, with how many it has.
fn places(v: &Value, at: &str, out: &mut Vec<(String, usize)>) {
    let inner = |k: &str| format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
    match v {
        Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_object) => out.push((at.to_owned(), a.len())),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| places(v, &inner(&i.to_string()), out)),
        // CKAN describes the columns in "fields", beside the rows, and may have more of them than of rows
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| *k != "links" && !(*k == "fields" && o.contains_key("records")))
            .for_each(|(k, v)| places(v, &inner(k), out)),
        _ => {}
    }
}

/// The list of rows at a place inside the file, as in `#/dados`.
fn inside(mut file: Value, at: &str) -> Result<Vec<Value>, String> {
    let given = file.pointer(at).and_then(Value::as_array).map_or(0, |l| l.len() as u64);
    let says = Says::of(&file, at, None);
    if let Some(why) = says.lacks(says.total, 1, given, given) {
        return Err(part(&why));
    }
    list(&mut file, at)
}
fn part(why: &str) -> String {
    format!("the file has only a part of the rows, and {why}: ask for all of them in the address")
}
fn list(file: &mut Value, at: &str) -> Result<Vec<Value>, String> {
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
        (Some('<'), _) if text.trim_start().starts_with("<?xml") => {
            Err("the address gives XML: ask its server for JSON or CSV".into())
        }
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

/// A file that was opened: its text, the place that its address says inside it, how many bytes were read, and the next page
/// that its server gives.
struct File<'a> {
    text: String,
    at: Option<&'a str>,
    bytes: u64,
    next: Option<String>,
}

impl<G: Get> Web<G> {
    fn open<'a>(&self, address: &'a str, most: u64) -> Result<File<'a>, String> {
        let host = host(address)?;
        let (address, mut at) = address.split_once('#').map_or((address, None), |(a, at)| (a, Some(at)));
        if !self.hosts.contains(&host) {
            return Err(format!("the host {host} is not allowed: --host {host}"));
        }
        let page = self.get.get(address, most)?;
        match (page.status, &page.location) {
            (200, _) => {}
            (300..400, Some(to)) => return Err(format!("the address sends to {to}: write that one")),
            (s, _) => return Err(format!("the address answered {s}")),
        }
        let bytes = page.body.len() as u64;
        let fits = |b: &[u8]| {
            if b.len() as u64 > most {
                Err(format!("the file has more than {} bytes, which is the limit", self.most()))
            } else {
                Ok(())
            }
        };
        fits(&page.body)?;
        let (mut body, mut charset) = (page.body, page.charset);
        if body.starts_with(b"PK\x03\x04") {
            body = unzip(body, at.take(), most)?;
            charset = None;
            fits(&body)?
        }
        Ok(File { text: text(body, charset.as_deref())?, at, bytes, next: page.link.as_deref().and_then(pages::header) })
    }
    fn most(&self) -> u64 {
        self.max_bytes.min(LARGEST)
    }
    /// The rows of a file and of the pages after it, and how many bytes they are. What the pages say of the whole is held
    /// against what came: a list that lacks a row, or has one twice, is refused.
    fn whole(&self, address: &str, first: File, at: Option<&str>, few: bool) -> Result<(Vec<Row>, u64), String> {
        let list_at = at.or(first.text.trim_start().starts_with('[').then_some(""));
        let Some(at) = list_at.filter(|_| first.text.trim_start().starts_with(['[', '{'])) else {
            return match first.next {
                Some(_) => Err(part("its server says there is another page")),
                None => Ok((rows(&first.text, at)?, first.bytes)),
            };
        };
        let mut address = address.split('#').next().unwrap_or_default().to_owned();
        let (mut file, mut all, mut bytes) = (first, vec![], 0);
        let (mut total, mut seen) = (None, HashSet::new());
        for read in 1.. {
            bytes += file.bytes;
            let mut json: Value = serde_json::from_str(&file.text).map_err(|e| format!("the JSON cannot be read: {e}"))?;
            let says = Says::of(&json, at, file.next.as_deref());
            let page = list(&mut json, at)?.into_iter().map(flat).collect::<Result<Vec<_>, _>>()?;
            let given = page.len() as u64;
            if read == 1 {
                total = says.total
            } else if total.is_some() && says.total.is_some_and(|n| Some(n) != total) {
                return Err("the list changed while its pages were read: read it again".into());
            }
            let before = all.len() as u64 + given;
            let lacks = says.lacks(total, read, before, given);
            if read > 1 || lacks.is_some() {
                let new: Vec<_> = page.iter().map(|r| prints::rows(std::slice::from_ref(r))).collect();
                if new.iter().any(|r| seen.contains(r)) {
                    return Err(format!("page {read} has a row of a page before it, so another may be missing: {FEWER}"));
                }
                seen.extend(new)
            }
            all.extend(page);
            if total.is_some_and(|n| before > n) {
                return Err(format!("the file says there are {} rows, and its pages have {before}", total.unwrap_or_default()));
            }
            // a server that counts its pages from zero, asked from one, gives the last of them empty
            if read > 1 && given == 0 && total.is_none() && says.pages.is_some_and(|n| n >= read) {
                return Err(format!("page {read} has no rows, and the file says it has: its pages may begin at 0"));
            }
            let Some(why) = lacks else { return Ok((all, bytes)) };
            if read == 1 {
                if pages::begins_late(&address) {
                    return Err("the address asks for a page that is not the first: the ones before it would be missing".into());
                }
                if let Some(n) = total.filter(|n| few && *n > self.max_rows as u64) {
                    return Err(self.too_many(n));
                }
                if let Some(n) = says.count(given).filter(|n| *n > self.max_pages) {
                    return Err(format!("the list has {n} pages, and the limit is {}: {FEWER}", self.max_pages));
                }
            }
            if given == 0 {
                return Err(format!("page {read} has no rows, and the file {why}"));
            }
            if read >= self.max_pages {
                return Err(format!("the list has more than {read} pages, which is the limit: {FEWER}"));
            }
            address = says.after(&address, given).ok_or_else(|| part(&why))?;
            let next = self.open(&address, self.most().saturating_sub(bytes)).map_err(|e| format!("page {}: {e}", read + 1))?;
            file = File { at: None, text: next.text, bytes: next.bytes, next: next.next };
        }
        unreachable!("the pages have a limit")
    }
    fn too_many(&self, n: u64) -> String {
        format!("the file has {n} rows, and the limit is {}", self.max_rows)
    }
    fn few(&self, rows: Vec<Row>) -> Result<Vec<Row>, String> {
        if rows.len() > self.max_rows { Err(self.too_many(rows.len() as u64)) } else { Ok(rows) }
    }
}
const FEWER: &str = "ask in the address for more rows a page, or for a part of the list";

impl<G: Get> Reader for Web<G> {
    fn read(&self, address: &str, sql: Option<&str>) -> Result<Answer, String> {
        let select = sql.map(|q| Select::read(q, address)).transpose()?;
        let file = self.open(address, self.most())?;
        let at = file.at;
        let (mut rows, bytes) = self.whole(address, file, at, select.is_none())?;
        if let Some(s) = select {
            rows = s.of(rows)?
        }
        let rows = plain(self.few(rows)?)?;
        Ok(Answer { print: prints::rows(&rows), rows, bytes })
    }
    /// The place of the rows is found when the address does not say it: the longest list.
    fn draft(&self, address: &str) -> Result<Draft, String> {
        let file = self.open(address, self.most())?;
        let at = file.at;
        let mut found = vec![];
        if at.is_none()
            && let Ok(v) = serde_json::from_str::<Value>(&file.text)
        {
            places(&v, "", &mut found);
            found.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        }
        let mut address = address.to_owned();
        let mut place = at.map(str::to_owned);
        if let Some((at, _)) = found.first().filter(|(at, _)| !at.is_empty()) {
            address = format!("{address}#{at}");
            place = Some(at.clone())
        }
        let other: Vec<String> = found.iter().skip(1).map(|(at, n)| format!("#{at} ({n})")).collect();
        let (rows, _) = self.whole(&address, file, place.as_deref(), true)?;
        draft(&address, &self.few(rows)?, &other)
    }
}
