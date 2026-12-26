//! The pages of a list that a server gives in parts: what each one says of the others, and the address of the next.
use serde_json::Value;

/// What a page says of the whole list, in the ways servers of open data say it.
#[derive(Default)]
pub struct Says {
    /// How many rows there are in all the pages.
    pub total: Option<u64>,
    pub pages: Option<u64>,
    /// It says there is another page, with its address or without it.
    more: bool,
    next: Option<String>,
    last: Option<String>,
    /// CKAN gives the address of a next page after the last one too.
    ckan: Option<String>,
    wfs: bool,
}

/// The name of a parameter or of a field, however a server writes it: `$skip`, `total_pages`, `totalPages`.
fn plain(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()
}
const PAGE: &[&str] = &["pagina", "page", "numeropagina", "pagenumber", "pageindex"];
const OFFSET: &[&str] = &["offset", "startindex", "skip"];

/// A parameter of an address by any of its names: where its value is, and the number it has.
fn param(address: &str, names: &[&str]) -> Option<(std::ops::Range<usize>, u64)> {
    let mut from = address.find('?')? + 1;
    for part in address[from..].split('&') {
        if let Some((name, value)) = part.split_once('=')
            && names.contains(&plain(name).as_str())
            && let Ok(n) = value.parse()
        {
            let at = from + name.len() + 1;
            return Some((at..at + value.len(), n));
        }
        from += part.len() + 1;
    }
    None
}
fn with(address: &str, (at, _): (std::ops::Range<usize>, u64), n: u64) -> String {
    format!("{}{n}{}", &address[..at.start], &address[at.end..])
}

/// The whole address of a link, which may be written from the root of its server or as a query alone. A server behind another
/// says `http` of itself: the page is asked over https, as the first was.
fn whole(link: &str, from: &str) -> Option<String> {
    let rest = from.strip_prefix("https://")?;
    let host = rest.split(['/', '?']).next()?;
    Some(match link {
        l if l.starts_with("https://") => l.to_owned(),
        l if l.strip_prefix("http://").is_some_and(|l| l.split(['/', '?']).next() == Some(host)) => {
            l.replacen("http", "https", 1)
        }
        l if l.starts_with('/') && !l.starts_with("//") => format!("https://{host}{l}"),
        l if l.starts_with('?') => format!("{}{l}", from.split('?').next()?),
        _ => return None,
    })
}

/// The next page in a header `Link`: `<https://…>; rel="next", <https://…>; rel="last"`.
pub fn header(link: &str) -> Option<String> {
    link.split('<').filter_map(|l| l.split_once('>')).find_map(|(to, of)| {
        let next = of.split([';', ',']).any(|p| matches!(p.trim(), "rel=\"next\"" | "rel=next"));
        next.then(|| to.to_owned())
    })
}

impl Says {
    /// `link` is the next page that the header of the answer gives, and `at` is where the list is in the file.
    pub fn of(file: &Value, at: &str, link: Option<&str>) -> Self {
        let text = |v: Option<&Value>| v.and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_owned);
        let rel = |name: &str| file["links"].as_array().and_then(|all| all.iter().find(|l| l["rel"] == name));
        let odata = file.get("@odata.nextLink");
        let mut s = Says {
            more: file["hasMore"] == true || rel("next").is_some() || odata.is_some(),
            next: text(rel("next").and_then(|l| l.get("href"))).or(text(odata)).or(link.map(str::to_owned)),
            last: text(rel("last").and_then(|l| l.get("href"))),
            ..Says::default()
        };
        // what is said of the list is beside it, at the top, or in the first of two parts
        let beside = at.rsplit_once('/').and_then(|(up, _)| file.pointer(up));
        for of in [beside, Some(file), file.get(0)].into_iter().flatten().filter_map(Value::as_object) {
            s.next = s.next.or(text(of.get("next")).filter(|n| n.contains(['/', '?'])));
            s.ckan = s.ckan.or(text(of.get("_links").and_then(|l| l.get("next"))));
            for (name, n) in of.iter().filter_map(|(k, v)| Some((plain(k), v.as_u64()?))) {
                match name.as_str() {
                    "pages" | "totalpages" | "totalpaginas" => s.pages = s.pages.max(Some(n)),
                    "total" | "totalregistros" | "totalelements" | "totalcount" | "totalfeatures" | "numbermatched" => {
                        s.wfs |= name == "numbermatched";
                        s.total = s.total.max(Some(n))
                    }
                    _ => {}
                }
            }
        }
        s.more |= s.next.is_some();
        // a total that is not more than this page has is of the page, when there are others
        let given = file.pointer(at).and_then(Value::as_array).map_or(0, |l| l.len() as u64);
        s.total = s.total.filter(|n| *n > given || (*n == given && !s.more && s.pages.is_none_or(|p| p < 2)));
        s
    }
    /// Why the list is not whole, after `read` pages with `rows` rows. The total is the one that the first page said.
    pub fn lacks(&self, total: Option<u64>, read: u64, rows: u64, given: u64) -> Option<String> {
        match total {
            Some(n) => (rows < n).then(|| format!("says there are {n}, and gives {rows}")),
            None => (self.more || self.pages.is_some_and(|p| p > read) || (self.ckan.is_some() && given > 0))
                .then(|| "says there is another page".into()),
        }
    }
    /// The address of the page after the one at `address`, where `given` rows were.
    pub fn after(&self, address: &str, given: u64) -> Option<String> {
        if let Some(link) = self.next.as_ref().or(self.ckan.as_ref()) {
            return whole(link, address);
        }
        if let Some(p) = param(address, PAGE) {
            let n = p.1 + 1;
            return Some(with(address, p, n));
        }
        if let Some(p) = param(address, OFFSET) {
            let n = p.1 + given;
            return Some(with(address, p, n));
        }
        self.wfs.then(|| format!("{address}&startIndex={given}"))
    }
    /// How many pages there are, by what the first one says.
    pub fn count(&self, given: u64) -> Option<u64> {
        let last = self.last.as_ref().and_then(|l| param(l, PAGE)).map(|(_, n)| n);
        self.pages.or(last).or(self.total.filter(|_| given > 0).map(|n| n.div_ceil(given)))
    }
}

/// Whether an address asks for a page that is not the first, so that the ones before it would be missing.
pub fn begins_late(address: &str) -> bool {
    param(address, PAGE).is_some_and(|(_, n)| n > 1) || param(address, OFFSET).is_some_and(|(_, n)| n > 0)
}
