//! New rows brought into a book: what changed in them, what is computed from them, and which statements moved. Nothing is
//! read from outside here, and no query is run: the caller brings the rows, and may bring who runs a query over them.
use crate::{
    book::{self, Book, Frozen},
    eval::Evaluation,
    model::{Body, Dataset},
    prints,
    rows::{Row, Rows, text},
    strong,
    value::Rat,
};
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// A query of the book, and the datasets it reads.
pub struct Job<'a> {
    pub dataset: &'a str,
    pub sql: String,
    pub reads: Vec<&'a str>,
}
/// Runs a query over the rows as they are now.
pub type Run<'a> = &'a dyn Fn(&Job, &dyn Rows) -> Result<Vec<Row>, String>;
/// Keeps the rows of a dataset in the format of the book, and gives the print of the file.
pub type Keep<'a> = &'a dyn Fn(&str, &[Row]) -> Result<String, String>;
/// What the caller does for the book.
pub struct Hands<'a> {
    /// Without it, a computed dataset waits for its rows.
    pub run: Option<Run<'a>>,
    pub keep: Keep<'a>,
}
/// A dataset with other rows than before.
#[derive(Clone, Debug, Serialize)]
pub struct Changed {
    pub computed: bool,
    pub rows: usize,
    pub differences: Vec<String>,
}
/// A statement with a new value, and the sentences that say it.
#[derive(Clone, Debug, Serialize)]
pub struct Moved {
    pub before: String,
    pub now: String,
    pub sentences: Vec<String>,
}
#[derive(Debug, Default, Serialize)]
pub struct Refreshed {
    pub datasets: IndexMap<String, Changed>,
    /// The datasets computed from rows that changed, in the order to compute them, and why each was not.
    pub waits: IndexMap<String, String>,
    /// The datasets whose rows of now nobody saw, and why: nothing is said about them.
    pub unread: IndexMap<String, String>,
    pub moved: IndexMap<String, Moved>,
    /// The statements that are not true over the new rows and have to be written again by a person.
    pub open: IndexMap<String, Evaluation>,
    /// Every dataset that is of the new moment, with other rows or with the same.
    #[serde(skip)]
    renewed: IndexSet<String>,
    #[serde(skip)]
    pub files: Vec<(String, String)>,
}
impl Refreshed {
    /// Whether the book may be written: every dataset is of the same moment.
    pub fn whole(&self) -> bool {
        self.waits.is_empty()
    }
    /// Whether every dataset that was not left out on purpose was compared with its rows of now.
    pub fn all_read(&self) -> bool {
        self.unread.is_empty()
    }
}

/// The most differences of a dataset that are written one by one.
const SHOWN: usize = 25;
impl std::fmt::Display for Refreshed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (id, d) in &self.datasets {
            writeln!(f, "{id}{}: {} difference(s)", if d.computed { " (computed)" } else { "" }, d.differences.len())?;
            d.differences.iter().take(SHOWN).try_for_each(|x| writeln!(f, "  {x}"))?;
            if d.differences.len() > SHOWN {
                writeln!(f, "  … all of them with --json")?
            }
        }
        self.waits.iter().try_for_each(|(id, why)| writeln!(f, "{id} waits: {why}"))?;
        self.unread.iter().try_for_each(|(id, why)| writeln!(f, "{id} was not read: {why}"))?;
        for (id, m) in &self.moved {
            writeln!(f, "{id}: {} → {}", m.before, m.now)?;
            m.sentences.iter().try_for_each(|s| writeln!(f, "  « {s} »"))?
        }
        for (id, e) in &self.open {
            writeln!(
                f,
                "{id} is {} now: {}",
                json_word(e),
                [&[e.result.clone()][..], &e.reasons, &e.evidence].concat().join("; ")
            )?
        }
        let (all, computed) = (self.datasets.len(), self.datasets.values().filter(|d| d.computed).count());
        writeln!(
            f,
            "{} dataset(s) with new rows, {computed} computed again, {} waiting; {} statement(s) with a new value, {} not true",
            all - computed,
            self.waits.len(),
            self.moved.len(),
            self.open.len()
        )?;
        if self.all_read() {
            return Ok(());
        }
        let names = self.unread.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
        writeln!(f, "{} dataset(s) NOT READ, which may have changed: {names}", self.unread.len())
    }
}
fn json_word(e: &Evaluation) -> String {
    serde_json::to_value(e.verdict).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The rows of the book, with the new ones in the place of the old.
struct Now<'a> {
    old: &'a dyn Frozen,
    new: HashMap<String, (Vec<Row>, String)>,
}
impl Rows for Now<'_> {
    fn rows(&self, data: &str) -> &[Row] {
        self.new.get(data).map_or_else(|| self.old.rows(data), |(rows, _)| rows)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.old.document(id)
    }
}
impl Frozen for Now<'_> {
    fn sha(&self, data: &str) -> Option<String> {
        self.new.get(data).map_or_else(|| self.old.sha(data), |(_, sha)| Some(sha.clone()))
    }
}
/// The old rows and the new ones together, only to find a name that is in one of them: the book may already say the new.
pub struct Names<'a> {
    old: &'a dyn Rows,
    both: HashMap<String, Vec<Row>>,
}
impl<'a> Names<'a> {
    pub fn new(old: &'a dyn Rows, fresh: &IndexMap<String, Vec<Row>>, known: impl Fn(&str) -> bool) -> Self {
        let join =
            |(name, rows): (&String, &Vec<Row>)| (name.clone(), old.rows(name).iter().chain(rows).cloned().collect::<Vec<_>>());
        Self { old, both: fresh.iter().filter(|(name, _)| known(name)).map(join).collect() }
    }
}
impl Rows for Names<'_> {
    fn rows(&self, data: &str) -> &[Row] {
        self.both.get(data).map_or_else(|| self.old.rows(data), Vec::as_slice)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.old.document(id)
    }
}

fn columns(rows: &[Row]) -> IndexSet<&str> {
    rows.iter().flat_map(|r| r.keys().map(String::as_str)).collect()
}
/// The columns of a query that the book does not have yet: one without a value in any row says nothing.
fn gained<'a>(had: &IndexSet<&str>, new: &'a [Row]) -> IndexSet<&'a str> {
    let said = new.iter().flat_map(|r| r.iter().filter(|(_, v)| !v.is_null()).map(|(c, _)| c.as_str()));
    said.filter(|c| !had.contains(c)).collect()
}
/// A whole number has to be the same; one with decimals may differ in what a computer loses when it adds.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) if x.fract() == 0.0 && y.fract() == 0.0 => x == y,
            (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()),
            _ => x == y,
        },
        _ => a == b,
    }
}
/// The columns that name a row: of text first, then of whole numbers, as many as it takes for no two rows to be one.
fn key<'a>(old: &'a [Row], new: &'a [Row]) -> Option<Vec<&'a str>> {
    let all = columns(old);
    let of = |fits: fn(&Value) -> bool| {
        let fits = move |c: &&str| old.iter().chain(new).all(|r| r.get(*c).is_some_and(fits));
        all.iter().copied().filter(fits).collect::<Vec<_>>()
    };
    let mut key = vec![];
    for c in of(Value::is_string).into_iter().chain(of(|v| v.as_i64().is_some())) {
        key.push(c);
        let one = |rows: &[Row]| {
            let names: IndexSet<Vec<String>> = rows.iter().map(|r| key.iter().map(|k| text(&r[*k])).collect()).collect();
            names.len() == rows.len()
        };
        if one(old) && one(new) {
            return Some(key);
        }
    }
    None
}
/// What a person reads of two versions of a dataset: a cell that changed, a row that is gone, a new row, a
/// new column. An error when the
/// new rows are not rows of this dataset.
pub fn differences(old: &[Row], new: &[Row]) -> Result<Vec<String>, String> {
    if new.is_empty() {
        return Err("there is no row".into());
    }
    let (had, has) = (columns(old), columns(new));
    let lost: Vec<_> = had.iter().filter(|c| !has.contains(*c)).copied().collect();
    if !lost.is_empty() {
        return Err(format!("the new rows do not have {}", lost.join(", ")));
    }
    let shown = |r: &Row, k: &[&str]| k.iter().filter_map(|c| r.get(*c)).map(text).collect::<Vec<_>>();
    let cell = |r: &Row, c: &str| r.get(c).cloned().unwrap_or(Value::Null);
    let mut out: Vec<String> = gained(&had, new).into_iter().map(|c| format!("column new: {c}")).collect();
    let Some(key) = key(old, new) else {
        // nothing names a row: a row is the whole of its cells
        let all: Vec<&str> = had.into_iter().collect();
        let mut left: Vec<&Row> = new.iter().collect();
        for r in old {
            match left.iter().position(|n| all.iter().all(|c| same(&cell(r, c), &cell(n, c)))) {
                Some(i) => drop(left.remove(i)),
                None => out.push(format!("row gone: {}", shown(r, &all).join(" · "))),
            }
        }
        out.extend(left.iter().map(|r| format!("row new: {}", shown(r, &all).join(" · "))));
        return Ok(out);
    };
    let name = |r: &Row| shown(r, &key);
    let now: HashMap<Vec<String>, &Row> = new.iter().map(|r| (name(r), r)).collect();
    let before: IndexSet<Vec<String>> = old.iter().map(name).collect();
    for r in old {
        let said = name(r);
        let Some(n) = now.get(&said) else {
            out.push(format!("row gone: {}", said.join(" · ")));
            continue;
        };
        for c in had.iter().filter(|c| !same(&cell(r, c), &cell(n, c))) {
            out.push(format!("{} · {c}: {} → {}", said.join(" · "), text(&cell(r, c)), text(&cell(n, c))))
        }
    }
    out.extend(new.iter().map(name).filter(|n| !before.contains(n)).map(|n| format!("row new: {}", n.join(" · "))));
    Ok(out)
}

/// How a dataset gets its rows again.
enum From {
    /// Its query reads only datasets of the book.
    Book,
    /// Its query reads none of them: the database has all it needs.
    Database,
    /// Nobody can run it, and why.
    Nobody(&'static str),
}
/// The datasets that one is computed from, and who can compute it.
fn bases<'a>(id: &str, d: &'a Dataset, all: &IndexMap<&'a str, &'a Dataset>) -> (IndexSet<&'a str>, From) {
    let known = |n: &str| all.get_key_value(n).map(|(k, _)| *k).filter(|k| *k != id);
    let mut out: IndexSet<&str> = d.reads.iter().filter_map(|r| known(&r.name)).collect();
    let read = d.sql.as_deref().and_then(book::reads).unwrap_or_default();
    let of_book = read.iter().filter(|n| known(n).is_some()).count();
    let from = match () {
        () if d.sql.is_none() => From::Nobody("it has no query"),
        () if read.is_empty() => From::Nobody("its query reads a file or a function, not a table with a name"),
        () if read.iter().any(|n| n == id) => From::Nobody("its query reads the dataset itself"),
        () if of_book == read.len() => From::Book,
        () if of_book == 0 && out.is_empty() => From::Database,
        () => From::Nobody("its query reads the book and the database together"),
    };
    if matches!(from, From::Book) {
        out.extend(read.iter().filter_map(|n| known(n)))
    }
    (out, from)
}
/// The columns of the book, in its order, and then the ones its query gained.
fn cut(old: &[Row], new: Vec<Row>) -> Vec<Row> {
    let had = columns(old);
    let all: Vec<String> = had.iter().copied().chain(gained(&had, &new)).map(str::to_owned).collect();
    let of = |r: Row| all.iter().map(|c| (c.clone(), r.get(c).cloned().unwrap_or(Value::Null))).collect();
    if old.is_empty() { new } else { new.into_iter().map(of).collect() }
}

/// Brings `fresh` into the book. `b` was read with `Names`. `database`: the freeze the new rows are of. `skip`: the datasets
/// that stay as they are.
pub fn refresh(
    b: &Book,
    old: &dyn Frozen,
    names: &dyn Rows,
    fresh: IndexMap<String, Vec<Row>>,
    database: Option<&str>,
    skip: &[String],
    hands: &Hands,
) -> Result<Refreshed, String> {
    let all = b.all.datasets();
    if let Some(x) = skip.iter().chain(fresh.keys()).find(|x| !all.contains_key(x.as_str())) {
        return Err(format!("no dataset \"{x}\": there are {}", all.keys().copied().collect::<Vec<_>>().join(", ")));
    }
    let mut out = Refreshed::default();
    let mut now = Now { old, new: HashMap::new() };
    let given: IndexSet<String> = fresh.keys().cloned().collect();
    let put = |id: &str, rows: Vec<Row>, computed: bool, now: &mut Now, out: &mut Refreshed| -> Result<(), String> {
        let differences = differences(old.rows(id), &rows)?;
        out.renewed.insert(id.to_owned());
        if !differences.is_empty() {
            let rows = cut(old.rows(id), rows);
            let sha = (hands.keep)(id, &rows)?;
            out.datasets.insert(id.to_owned(), Changed { computed, rows: rows.len(), differences });
            now.new.insert(id.to_owned(), (rows, sha));
        }
        Ok(())
    };
    for (id, rows) in fresh.into_iter().filter(|(id, _)| !skip.contains(id)) {
        put(&id, rows, false, &mut now, &mut out).map_err(|why| format!("the new rows of \"{id}\" are refused: {why}"))?
    }
    let open = all.iter().filter(|(id, _)| !given.contains(**id) && !skip.iter().any(|s| s == *id));
    let mut left: IndexMap<&str, (IndexSet<&str>, From)> = open.map(|(id, d)| (*id, bases(id, d, &all))).collect();
    while !left.is_empty() {
        let ready: Vec<&str> =
            left.iter().filter(|(_, (from, _))| !from.iter().any(|f| left.contains_key(f))).map(|(id, _)| *id).collect();
        if ready.is_empty() {
            return Err(format!(
                "these datasets are computed from each other: {}",
                left.keys().copied().collect::<Vec<_>>().join(", ")
            ));
        }
        for id in ready {
            let Some((from, who)) = left.swap_remove(id) else { continue };
            let behind: Vec<&str> = from.iter().copied().filter(|f| out.waits.contains_key(*f)).collect();
            let changed: Vec<&str> = from.iter().copied().filter(|f| out.datasets.contains_key(*f)).collect();
            if !behind.is_empty() {
                out.waits.insert(id.to_owned(), format!("computed from {}, which waits", behind.join(", ")));
                continue;
            }
            // also when its bases are the ones of before: they may have changed once, and nobody computed this one again
            let why = match (&who, hands.run) {
                (From::Book | From::Database, Some(run)) => {
                    let job = Job { dataset: id, sql: book::sql(b, id, false, &[])?, reads: from.iter().copied().collect() };
                    let computed = matches!(who, From::Book);
                    run(&job, &now).and_then(|rows| put(id, rows, computed, &mut now, &mut out)).err()
                }
                _ if !changed.is_empty() => Some(format!("computed from {}: bring its rows too", changed.join(", "))),
                (From::Nobody(why), _) => Some(format!("{why}: bring its rows, or leave it out with --skip")),
                (_, None) => Some("bring its rows, or run its query with --run".to_owned()),
            };
            // computed from what changed, or not computed again, it may be of another moment, and the book is not written
            let late = !changed.is_empty() || (hands.run.is_some() && matches!(who, From::Book));
            let list = if late { &mut out.waits } else { &mut out.unread };
            list.extend(why.map(|w| (id.to_owned(), w)));
        }
    }
    if out.datasets.is_empty() || !out.whole() {
        return Ok(out);
    }
    let mut files = rewritten(b, names, &now, &out, database)?;
    let read = |files: &[(String, String)]| {
        let b = book::book(files.to_vec(), Some(&now), false).map_err(|e| {
            format!("{e}\nThe text says something that is not in the new rows: correct it in the book, then refresh it again")
        })?;
        let answers = book::check(&b, &now)?.0;
        Ok::<_, String>((b, answers))
    };
    let wrong = |answers: IndexMap<String, Evaluation>| -> IndexMap<String, Evaluation> {
        answers.into_iter().filter(|(_, e)| !matches!(e.verdict, crate::Verdict::True)).collect()
    };
    let (after, answers) = read(&files)?;
    let moved = corrected(&mut files, &wrong(answers));
    for (id, (before, now)) in moved {
        let sentences = said(&after, &id);
        out.moved.insert(id, Moved { before, now, sentences });
    }
    out.open = wrong(read(&files)?.1);
    out.files = files.into_iter().zip(&b.files).filter(|(new, old)| new.1 != old.1).map(|(new, _)| new).collect();
    Ok(out)
}
/// The blocks of the datasets that changed, with their new prints.
fn rewritten(
    b: &Book,
    names: &dyn Rows,
    now: &Now,
    out: &Refreshed,
    database: Option<&str>,
) -> Result<Vec<(String, String)>, String> {
    let all = b.all.datasets();
    let prints: HashMap<&str, String> = now
        .new
        .iter()
        .filter_map(|(id, (rows, sha))| {
            Some((id.as_str(), if all.get(id.as_str())?.rows_sha256.is_some() { prints::rows(rows) } else { sha.clone() }))
        })
        .collect();
    let mut files = b.files.clone();
    for ((_, text), p) in files.iter_mut().zip(&b.read) {
        let mut doc = p.document.clone();
        for x in &mut doc.blocks {
            let Body::Dataset(d) = &mut x.body else { continue };
            if !out.renewed.contains(&x.id) {
                continue;
            }
            for r in &mut d.reads {
                if let (Some(print), Some(new)) = (&mut r.print, prints.get(r.name.as_str())) {
                    print.clone_from(new)
                }
            }
            let Some((rows, sha)) = now.new.get(&x.id) else { continue };
            d.rows = rows.len() as u64;
            if d.sha256.is_some() {
                d.sha256 = Some(sha.clone())
            }
            if d.rows_sha256.is_some() {
                d.rows_sha256 = Some(prints::rows(rows))
            }
            if d.database.is_some() && !out.datasets[&x.id].computed {
                let of = database.ok_or_else(|| {
                    format!("the rows of \"{}\" are of another moment than its database: say which, with --database NAME", x.id)
                })?;
                d.database = Some(of.to_owned())
            }
        }
        if doc != p.document {
            *text = crate::format(&doc, &b.vocabulary, Some(names))
        }
    }
    Ok(files)
}
/// Writes the new value of each statement that is one number and is not true: the same decimals, the same sign of
/// percentage. Any other statement is for a person.
fn corrected(files: &mut [(String, String)], wrong: &IndexMap<String, Evaluation>) -> IndexMap<String, (String, String)> {
    let mut out = IndexMap::new();
    for (_, text) in files {
        let mut claim = None;
        let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        for line in &mut lines {
            let plain = line.trim_start();
            let indent = &line[..line.len() - plain.len()];
            if let Some(id) = plain.strip_prefix("claim ") {
                claim = wrong.get_key_value(id.trim());
                continue;
            }
            if plain.is_empty() {
                claim = None
            }
            let (Some((id, e)), Some(rest)) = (claim, plain.strip_prefix("is ")) else { continue };
            let (old, more) = rest.split_once(' ').unwrap_or((rest, ""));
            if !(more.is_empty() || more.starts_with("share_of ")) {
                continue;
            }
            if let Some(new) = written(old, &e.result).filter(|n| n != old) {
                let more = if more.is_empty() { String::new() } else { format!(" {more}") };
                let changed = format!("{indent}is {new}{more}");
                out.insert(id.clone(), (old.to_owned(), new));
                *line = changed
            }
        }
        *text = lines.join("\n")
    }
    out
}
/// `result` as the book writes the number `old`.
fn written(old: &str, result: &str) -> Option<String> {
    let parts = |s: &str| {
        let percent = s.ends_with('%');
        let plain = s.trim_end_matches('%').replace('_', "");
        Some((Rat::parse_decimal(&plain)?, plain.split_once('.').map_or(0, |(_, d)| d.len() as u32), percent))
    };
    let ((_, decimals, percent), (new, _, same)) = (parts(old)?, parts(result)?);
    if percent != same {
        return None;
    }
    let text = new.round(decimals).format_fixed(decimals);
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), None), |(w, r)| (w, Some(r)));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) && (digits.len() > 4 || old.contains('_')) {
            grouped.push('_')
        }
        grouped.push(c)
    }
    Some(format!("{sign}{grouped}{}{}", rest.map(|r| format!(".{r}")).unwrap_or_default(), if percent { "%" } else { "" }))
}
/// The sentences of the first language that say a statement.
fn said(b: &Book, id: &str) -> Vec<String> {
    let says = |t: &str| t.match_indices(&format!("{{{id}")).any(|(i, m)| t[i + m.len()..].starts_with([' ', '}', ':']));
    let original = b.all.original();
    let texts = b.all.psefos().into_iter().filter_map(|(_, p)| match original {
        Some(l) => p.texts.get(l),
        None => p.texts.values().next(),
    });
    texts.flat_map(|t| strong::sentences(t)).filter(|s| says(s)).map(|s| s.trim().to_owned()).collect()
}
