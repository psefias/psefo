//! A `.psefo` drafted from the rows of a file: which column names the rows, which is their time, what is measured. What the
//! file does not say, a unit or a period, is left as a `?`, which Psefo refuses until a person writes it.
use crate::source::Brought;
use crate::{Row, book, prints};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// The words that say a column is a code, a place or a date, even when it is a number.
const CODES: &str = " id data date timestamp cod codigo code cd nr num numero number sq seq sequencial cep zip ddd cnpj ibge siafi lat latitude lon long lng \
    longitude versao version ordem order legislatura ano year mes month dia day hora hour page pagina matricula isbn ispb \
    fid gid dv processo protocolo periodo period agencia ";
/// What surely names a thing, and is not a count of things as `numero` may be.
const SURE: &str = " id cod codigo code cd ibge siafi cnpj ";
/// What is of a person, and no draft keeps.
const PEOPLE: &str = " cpf email telefone phone celular fax titulo_eleitoral nascimento birth ";
/// What says a name. The first that is found gives the label.
const NAMES: &str = " nome name titulo title municipio descricao description ente label sigla ";
/// The words that Psefo reserves, so the name of a column in a draft may not be one.
const TAKEN: &str = " psefo defaults import section contains figure shows over period universe measure each term claim cited unchecked gap \
    issue ran_at columns fills prelude covers data_as_of name from key label only size sizes key_in lacks because value \
    ratio sum count_rows count_distinct leader_of by unit base during rounded absent partial top_by means wording computed_in source \
    written_by of in for have and or not is to all some no most number percent points times more_than less_than share_of \
    higher_than lower_than equal_to change rise fall previous the lowest highest without_ties tied_with tied among one_of \
    row meets decimals exact printed prints value_of as true false link accessed note database frozen_on table snapshot \
    dataset rows sha256 sql record at engine result print signed pair unproven queried editorial book written_in after \
    entity simple mean median percentile weighted_by total top bottom except where ";

/// The words of a name: `codIbge`, `COD_IBGE` and `cod.ibge` have the same two.
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut small = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && small) {
            out.push(String::new())
        }
        if c.is_alphanumeric() {
            out.last_mut().unwrap().extend(plain(c).to_lowercase())
        }
        small = c.is_lowercase()
    }
    out.retain(|w| !w.is_empty());
    out
}
fn plain(c: char) -> char {
    let of = |all: &str, to| all.contains(c).then_some(to);
    [
        ("áàâãä", 'a'),
        ("éèêë", 'e'),
        ("íìîï", 'i'),
        ("óòôõö", 'o'),
        ("úùûü", 'u'),
        ("ç", 'c'),
        ("ñ", 'n'),
        ("ÁÀÂÃÄ", 'A'),
        ("ÉÈÊË", 'E'),
        ("ÍÌÎÏ", 'I'),
        ("ÓÒÔÕÖ", 'O'),
        ("ÚÙÛÜ", 'U'),
        ("Ç", 'C'),
        ("Ñ", 'N'),
    ]
    .iter()
    .find_map(|(all, to)| of(all, *to))
    .unwrap_or(c)
}
fn any(name: &str, known: &str) -> bool {
    let w = words(name);
    w.iter().chain([&w.join("_")]).any(|w| known.contains(&format!(" {w} ")))
}
/// A name that needs no quotes, and that no other column took.
fn identifier(name: &str, taken: &mut HashSet<String>) -> String {
    let mut id = words(name).join("_");
    id.retain(|c| c.is_ascii_alphanumeric() || c == '_');
    if id.is_empty() || id.starts_with(|c: char| c.is_ascii_digit()) || TAKEN.contains(&format!(" {id} ")) {
        id.insert_str(0, "c_")
    }
    let base = id.clone();
    let mut n = 2;
    while !taken.insert(id.clone()) {
        id = format!("{base}_{n}");
        n += 1
    }
    id
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
/// A number as Psefo reads one in a text: `-0.11`, not `007`, which is a code.
fn number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let (whole, part) = s.split_once('.').map_or((s, "0"), |(w, p)| (w, p));
    digits(whole) && digits(part) && (whole == "0" || !whole.starts_with('0'))
}
/// A number of Brazilian writing, as `1.234,56`.
fn comma(s: &str) -> bool {
    let s = s.strip_prefix("R$").unwrap_or(s).trim().trim_start_matches('-');
    s.split_once(',').is_some_and(|(w, p)| digits(p) && w.split('.').all(digits))
}
fn year(s: &str) -> bool {
    s.len() == 4 && digits(s) && ("1500".."2101").contains(&s)
}
fn day(s: &str) -> bool {
    let of = |s: &str, by: char, lens: &[usize]| {
        let p: Vec<&str> = s.split(by).collect();
        p.len() == lens.len() && p.iter().zip(lens).all(|(p, n)| p.len() == *n && digits(p))
    };
    let s = s.split(['T', ' ']).next().unwrap_or_default();
    of(s, '-', &[4, 2, 2]) || of(s, '/', &[2, 2, 4]) || of(s, '-', &[4, 2]) || of(s, '/', &[2, 4])
}

struct Column {
    name: String,
    /// The text of each cell; none where there is no value.
    cells: Vec<Option<String>>,
    different: usize,
    full: bool,
    number: bool,
    time: bool,
    list: bool,
}
impl Column {
    fn new(name: &str, rows: &[Row]) -> Self {
        let cells: Vec<Option<String>> = rows
            .iter()
            .map(|r| match r.get(name) {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) if s.trim().is_empty() => None,
                Some(Value::String(s)) => Some(s.clone()),
                Some(v) => Some(v.to_string()),
            })
            .collect();
        let all = |f: &dyn Fn(&str) -> bool| cells.iter().flatten().next().is_some() && cells.iter().flatten().all(|c| f(c));
        let typed = rows.iter().all(|r| matches!(r.get(name), None | Some(Value::Null | Value::Number(_))));
        let different = cells.iter().flatten().collect::<HashSet<_>>().len();
        Self {
            different,
            full: cells.iter().all(Option::is_some),
            number: cells.iter().any(Option::is_some) && (typed || all(&number)),
            time: all(&day) || (all(&year) && (different > 1 || rows.len() == 1)),
            list: rows.iter().any(|r| matches!(r.get(name), Some(Value::Array(_)))),
            name: name.to_owned(),
            cells,
        }
    }
    fn one_each(&self) -> bool {
        self.full && self.different == self.cells.len()
    }
    fn code(&self) -> bool {
        any(&self.name, CODES)
    }
    /// Whether it only says yes or no.
    fn flag(&self) -> bool {
        self.number && self.cells.iter().flatten().all(|c| c == "0" || c == "1")
    }
    fn comma(&self) -> bool {
        !self.number && self.cells.iter().flatten().all(|v| comma(v))
    }
    fn link(&self) -> bool {
        self.cells.iter().flatten().all(|c| c.starts_with("http"))
    }
    /// Whether each value of one is always with the same value of the other, as a code and its name are.
    fn same_as(&self, o: &Column) -> bool {
        let pairs: HashSet<_> = self.cells.iter().zip(&o.cells).collect();
        pairs.len() == self.different && pairs.len() == o.different
    }
}

/// The name of who publishes, from the host: `api.bcb.gov.br` is `bcb`.
fn publisher(address: &str) -> String {
    let host = address.trim_start_matches("https://").split(['/', '?', '#']).next().unwrap_or_default();
    let common = ["api", "www", "gov", "br", "com", "org", "leg", "jus", "net", "dados", "dadosabertos", "servicodados", "cdn"];
    let name = host.split('.').find(|p| !common.contains(p)).unwrap_or("data");
    identifier(name, &mut HashSet::new())
}

/// What a draft is made of: the text with `?`, and the rows it is about.
pub struct Draft {
    pub text: String,
    /// The claims that were written and are true over the rows.
    pub claims: usize,
    pub measures: usize,
}

/// Drafts a `.psefo` from the rows of an address. `other` are the lists of the file that were not chosen.
pub fn draft(address: &str, rows: &[Row], other: &[String]) -> Result<Draft, String> {
    let mut names: Vec<&String> = vec![];
    let mut seen = HashSet::new();
    rows.iter().flat_map(Row::keys).for_each(|k| {
        if seen.insert(k) {
            names.push(k)
        }
    });
    if rows.is_empty() || names.is_empty() {
        return Err("the file has no rows".into());
    }
    let all: Vec<Column> = names.into_iter().map(|n| Column::new(n, rows)).collect();
    let (mut kept, mut same, mut left): (Vec<&Column>, Vec<String>, [Vec<&str>; 4]) = (vec![], vec![], Default::default());
    for c in &all {
        if c.list {
            left[0].push(&c.name)
        } else if any(&c.name, PEOPLE) {
            left[1].push(&c.name)
        } else if c.different == 0 {
            left[2].push(&c.name)
        } else if rows.len() > 1 && c.full && c.different == 1 {
            let text: String = c.cells[0].as_deref().unwrap_or_default().chars().take(80).collect();
            same.push(format!("{} = {}", c.name, text.replace(['\n', '\r'], " ")))
        } else if c.link() {
            left[3].push(&c.name)
        } else {
            kept.push(c)
        }
    }

    // who the rows are about: one column that names each, or one that does so at each time
    let rank = |c: &Column| match (c.code() && !c.time, c.time, c.number) {
        _ if c.comma() => 9,
        (true, ..) => 0,
        (_, true, _) => 1,
        (.., false) => 2,
        _ => 9,
    };
    let mut keys: Vec<&&Column> = kept.iter().filter(|c| c.one_each() && rank(c) < 9).collect();
    keys.sort_by_key(|c| rank(c));
    let mut key = keys.first().map(|c| **c);
    let mut time = key.filter(|c| c.time);
    if key.is_none() {
        let times: Vec<&&Column> = kept.iter().filter(|c| c.time && c.full).collect();
        let whose = kept.iter().filter(|c| c.full && !c.time && (!c.number || any(&c.name, SURE)) && !c.comma());
        let pair = |a: &Column, b: &Column| a.cells.iter().zip(&b.cells).collect::<HashSet<_>>().len() == rows.len();
        if let Some((k, t)) = whose.flat_map(|k| times.iter().map(move |t| (*k, **t))).find(|(k, t)| pair(k, t)) {
            (key, time) = (Some(k), Some(t))
        }
    }
    let size = key.map_or(0, |k| k.different);
    let single = size == rows.len();
    let named = |c: &&&Column| {
        let text = !c.number && !c.time && !c.code() && !c.comma();
        text && c.full && c.different == size && key.is_some_and(|k| single || k.same_as(c))
    };
    let called = |n: &str| kept.iter().filter(named).find(|c| words(&c.name).iter().any(|w| w == n));
    let label = NAMES.split_whitespace().find_map(called).or_else(|| kept.iter().find(named)).copied().or(key);
    let is = |c: &Column, o: Option<&Column>| o.is_some_and(|o| o.name == c.name);
    let coded = |c: &Column| c.different < rows.len() && kept.iter().any(|o| !o.number && !o.time && c.same_as(o));
    let quantity = |c: &Column| c.number && !c.time && !c.flag() && !c.code() && !any(&c.name, NAMES);
    let measured = |c: &Column| quantity(c) && !is(c, key) && !coded(c);

    let mut taken = HashSet::new();
    let ids: HashMap<&str, String> = kept.iter().map(|c| (c.name.as_str(), identifier(&c.name, &mut taken))).collect();
    let id = |c: &Column| ids[c.name.as_str()].as_str();
    let measures: Vec<&&Column> = kept.iter().filter(|c| measured(c)).collect();
    let who = publisher(address);
    let host = address.trim_start_matches("https://").split(['/', '?', '#']).next().unwrap_or_default();

    let mut select = Vec::new();
    let mut frozen: Vec<Row> = vec![Row::new(); rows.len()];
    for c in &kept {
        let quoted = c.name.replace('`', "``");
        let bare = c.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !["from", "as", "select"].contains(&id(c));
        let column = if bare { quoted } else { format!("`{quoted}`") };
        select.push(if c.name == id(c) { column } else { format!("{column} as {}", id(c)) });
        for (to, from) in frozen.iter_mut().zip(rows) {
            to.insert(id(c).to_owned(), from.get(&c.name).cloned().unwrap_or(Value::Null));
        }
    }
    let mut out =
        String::from("# Drafted from the file. Write each ? before it is read: a unit and a period are not in the data.\n");
    for (why, columns) in ["lists inside a row", "data of people", "without any value", "links"].iter().zip(&left) {
        if !columns.is_empty() {
            let _ = writeln!(out, "# Left out, {why}: {}", columns.join(", "));
        }
    }
    let commas: Vec<&str> = kept.iter().filter(|c| c.comma()).map(|c| c.name.as_str()).collect();
    if !commas.is_empty() {
        let _ = writeln!(out, "# Not measured, for a decimal comma is not read: {}", commas.join(", "));
    }
    let codes: Vec<&str> =
        kept.iter().filter(|c| c.number && !c.time && !measured(c) && !is(c, key)).map(|c| c.name.as_str()).collect();
    if !codes.is_empty() {
        let _ = writeln!(out, "# Not measured, for they look like a code, a date or a yes or no: {}", codes.join(", "));
    }
    same.iter().for_each(|s| _ = writeln!(out, "# The same in every row: {s}"));
    if !other.is_empty() {
        let _ = writeln!(out, "# Other lists of the file: {}", other.join(", "));
    }
    let query = address.split_once('?').map_or("", |(_, q)| q);
    let count = rows.len().to_string();
    if rows.len() > 1 && query.split(['&', '#']).filter_map(|p| p.split_once('=')).any(|(_, v)| v == count) {
        let _ = writeln!(out, "# The address asks for {count} rows and there are {count}: the server may have more.");
    }
    if key.is_none() {
        out.push_str("# No column names each row, alone or with a time.\n");
        let some: Vec<&&Column> = kept.iter().filter(|c| c.full && !measured(c)).collect();
        let two = |a: &Column, b: &Column| a.cells.iter().zip(&b.cells).collect::<HashSet<_>>().len() == rows.len();
        let mut pairs = some.iter().enumerate().flat_map(|(i, a)| some[i + 1..].iter().map(move |b| (a, b)));
        if let Some((a, b)) = pairs.find(|(a, b)| two(a, b)) {
            let (few, many) = if a.different <= b.different { (a, b) } else { (b, a) };
            let _ =
                writeln!(out, "# {} and {} do together: choose one {} in the query, with where.", few.name, many.name, few.name);
        }
    }
    let print = prints::rows(&frozen);
    let _ = write!(
        out,
        "\nsource {who}_web\n  kind web\n  address \"{address}\"\n\ndataset \"{who}\"\n  source \"{host}\"\n  from {who}_web\n  \
         rows {}\n  rows_sha256 \"{print}\"\n  sql\n    select {}\n    from {{{{{who}_web}}}}\n",
        rows.len(),
        select.join(",\n      ")
    );
    let mut claims = String::new();
    let mut written = 0;
    if let (Some(k), Some(l)) = (key, label) {
        let each = time.map(|t| format!("each {}", id(t)));
        if each.is_none() && !measures.is_empty() {
            out.push_str("\nperiod when\n  covers ?\n  name en ?\n")
        }
        let _ = write!(
            out,
            "\nuniverse {who}_rows\n  from \"{who}\"\n  key {}\n  label {}\n  size {size}\n  name en \"{}\"\n",
            id(k),
            id(l),
            id(k)
        );
        for m in &measures {
            let (m, name) = (id(m), &m.name);
            let during = each.as_deref().unwrap_or("when");
            let _ = write!(
                out,
                "\nmeasure {m}\n  from \"{who}\"\n  value {m}\n  unit ?\n  during {during}\n  name en \"{}\"\n",
                name.replace(['"', '\\'], "'")
            );
        }
        for m in measures.iter().filter(|m| single && size > 1 && m.full) {
            let value = |i: usize| m.cells[i].as_deref().and_then(|c| c.parse::<f64>().ok()).unwrap_or(f64::NAN);
            for (word, sign) in [("highest", 1.0), ("lowest", -1.0)] {
                let mut order: Vec<usize> = (0..size).collect();
                order.sort_by(|a, b| (sign * value(*b)).total_cmp(&(sign * value(*a))));
                let first = l.cells[order[0]].as_deref().unwrap_or_default();
                if value(order[0]) == value(order[1]) || first.contains(['"', '\\', '\n']) || (l.number && first.len() > 15) {
                    continue;
                }
                written += 1;
                let _ = write!(
                    claims,
                    "\nclaim {0}_{word}\n  \"{first}\" is 1st {word}\n  of {size} {who}_rows\n  by {0}\n  without_ties\n",
                    id(m)
                );
            }
        }
    }
    out.push_str(&claims);
    proved(&out, &who, frozen, written)?;
    Ok(Draft { text: out, claims: written, measures: measures.len() })
}

/// Fills the `?` with anything that is read, and checks the draft over its rows: what is given to a person is known to work.
fn proved(text: &str, data: &str, rows: Vec<Row>, claims: usize) -> Result<(), String> {
    let text = text.replace("covers ?", "covers 2000").replace("unit ?", "unit \"units\"").replace("name en ?", "name en \"x\"");
    let wrong = |e: String| format!("the draft does not hold, and this is a fault of psefo-source: {e}");
    let rows = Brought(HashMap::from([(data.to_owned(), rows)]));
    let b = book::book(vec![("draft.psefo".into(), text)], Some(&rows), false).map_err(wrong)?;
    let (answers, _) = book::check(&b, &rows).map_err(wrong)?;
    match answers.iter().find(|(_, a)| a.verdict != crate::Verdict::True) {
        Some((id, a)) => Err(wrong(format!("{id} is {:?}: {} {:?}", a.verdict, a.result, a.reasons))),
        None if answers.len() != claims => Err(wrong("a claim was lost".into())),
        None => Ok(()),
    }
}
