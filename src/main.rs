//! psefo: the one program of the language: the command line, MCP and LSP (stdio JSON-RPC 2.0), the ledger and the neural part.
mod add;
mod lsp;
mod mcp;
mod package;
mod world;

#[cfg(feature = "source")]
use psefo::source::{self, cli::Access};
use psefo::{
    CHECK_SCHEMA, Row, Rows, SCHEMA, Verdict,
    book::{self, Frozen},
    multi::{Verdict4, evaluate_multi_source},
    prints,
    recheck::RecheckStatus,
    translate, trust, warning,
};
use serde_json::{Value, json};
use std::{
    cell::OnceCell,
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Mutex,
};

const HELP: &str = "psefo: claims checked against frozen data

Check
  psefo build DIR [--shelf DIR] [--strict] [--json] whether the folder of a book compiles, with every error at once; writes nothing.
                                                    --strict: also an error, a sentence that states something with nothing behind it
  psefo world DIR [--strict] [--json]               every book of a folder as one context: each is built, and what one says of
                                                    another, or two of one thing, is compared
  psefo coverage FILE... --data DIR [--json]        which sentences have a proof, a source, or nothing behind them
  psefo add [NAME [VERSION]] [--from PLACE]         brings a package and what it needs to packages/, and keeps the print of each in
                                                    psefo.lock; with no name, brings what the lock has
  psefo packages [WORDS]                            the packages that are here, and the import of what has these words
  psefo why CLAIM FILE... [--data DIR] [--json]     what the proof of a claim rests on, and what it takes on trust
  psefo trust FILE... [--json]                      all that the book takes on trust
  psefo check FILE... --data DIR [--json]           the verdict of every claim; DIR holds one <name>.parquet a dataset
  psefo check FILE... --host NAME [--json]          the same, over rows read now from the `source` each dataset declares
  psefo check FILE... --source NAME=DIR... [--json] each claim over rival folders: true, false, unproven, or both
  psefo check FILE... --data DIR --files DIR        also the pictures and source files the book names, by their print
  psefo check FILE... --data DIR --shelf DIR        also the volumes the book names and the claims it takes from them, in that folder
  psefo check FILE... --data DIR --brief [--kind KIND] [--page N] [--json]   counts, what is wrong, then warnings by kind
  psefo ask FILE... --data DIR [--json]             the answer of every `ask`, each as a claim proved over the rows
  psefo record FILE... --data DIR [--at MOMENT]     writes the answers and their prints into the files
  psefo translated FILE... --data DIR [--by NAME] [--again TEXT]...   writes what each translation was made from
  psefo missing FILE... [--into LANGUAGE]... [--like FILE]... [--words N] [--page N]   what is not translated, or was before its words changed
  psefo merge FILE... --data DIR --answer FILE|-... [--into LANGUAGE]... [--by NAME] [--write]   the translations in their places
  psefo refresh FILE... --data DIR --new DIR... [--database NAME] [--run COMMAND] [--skip DATASET]... [--write] [--json]
                                                 new rows: what changed, what is computed from them, the statements that moved
  psefo recheck FILE... --data DIR [--json]         compares the recorded answers with the ones of now, and says what changed

Write
  psefo draft ADDRESS --host NAME            a .psefo drafted from a CSV or JSON file of the web, with a ? where a person writes
  psefo pack FILE... --data DIR [--write]    moves every dataset to Zstd Parquet and removes old JSONL files
  psefo fmt FILE... [--data DIR] [--write]   the canonical text
  psefo lsp                                  the language in an editor (LSP, over the standard input and output)

Read, as JSON
  psefo tree FILE... [--data DIR]            the tree; without --data, values and verdicts come from the records
  psefo tree FILE... --published             the same without who wrote and who checked: what a reader of the package gets
  psefo tree --batch                         the same for many books: {\"book\": {\"file\": \"text\"}} in, {\"book\": tree} out
  psefo tables | figures | dossiers FILE... --data DIR   what each psefo shows, read from the data
  psefo narration FILE... LANGUAGE [--json]  what to record of a video: each name as its `pronunciation` says it
  psefo schema [--check]                     the JSON Schema of the tree, or of the answer of check --json

Where the rows are kept
  psefo sources FILE...                      the datasets kept outside the files: source and query
  psefo sql NAME FILE... [--set REGION=NORTH]...  the query of a dataset, ready to run; --setup: what the database runs before it
  psefo compare FILE... --host NAME          the declared print of each dataset beside the one its source gives now
  psefo fetch FILE... --host NAME            the rows, one JSON object a line, for `psefo check FILE... --rows -`

  Any command with --data also takes --rows FILE|-, or these, which read each source now:
  --host NAME         a host of the web, or a PostgreSQL server, that may be read; may be repeated. Without it, none is
  --allow DATASET     a BigQuery dataset that may be read, as data or project.data; may be repeated
  --project NAME      the BigQuery project that pays; or GOOGLE_CLOUD_PROJECT
  --max-bytes N (1000000000), --max-rows N (100000), --max-pages N (100)     refuse a source that gives more
  Who reads is GOOGLE_ACCESS_TOKEN or the service account of the machine; PGUSER, PGPASSWORD and PGSSLROOTCERT.

Around it
  psefo mcp [--host NAME] [--allow DATASET]  the tools for an agent (MCP); with a source, also psefo_query
  psefo ledger ...                           a signed record of what was checked, and its receipts: psefo ledger --help
  psefo neural ...                           finds claims in prose and scores what a model writes: psefo neural --help
  psefo --version

The definitions of all the files are read together. Exit code: 0 all true, 1 something is not, 2 the text or the data cannot be read.";
/// A part of the program that was left out when it was built.
#[allow(dead_code)]
fn left_out(part: &str) -> String {
    format!("this psefo was built without `{part}`: cargo install psefo --features {part}")
}
#[cfg(not(feature = "source"))]
#[derive(Default)]
struct Access {}
#[cfg(not(feature = "source"))]
impl Access {
    fn option<'a>(&mut self, name: &str, _: &mut impl Iterator<Item = &'a String>) -> Result<bool, String> {
        let of_source = ["--host", "--allow", "--project", "--max-bytes", "--max-rows", "--max-pages"].contains(&name);
        if of_source { Err(left_out("source")) } else { Ok(false) }
    }
    fn any(&self) -> bool {
        false
    }
}
type DataFile = (PathBuf, OnceCell<Vec<Row>>, OnceCell<String>);

/// The frozen extracts of a folder, each read once and only when a claim needs it (.jsonl or .parquet).
pub(crate) struct Folder {
    dir: PathBuf,
    files: HashMap<String, DataFile>,
    docs: HashMap<String, (PathBuf, OnceCell<String>)>,
    broken: Mutex<Vec<String>>,
    /// Rows brought from a source, not from a file of the folder.
    brought: HashMap<String, Vec<Row>>,
    /// Optional column projection per dataset for Parquet column pruning.
    projected: HashMap<String, Vec<String>>,
}
impl Folder {
    /// Rows brought by whoever read the source, one JSON object a line: {"dataset": "name", "row": {…}}.
    fn bring(&mut self, text: &str) -> Result<(), String> {
        for (i, l) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let bad = |why: &str| format!("--rows, line {}: {why}", i + 1);
            let mut v: Value = serde_json::from_str(l).map_err(|e| bad(&e.to_string()))?;
            let row = v.get_mut("row").map(Value::take);
            match (v.get("dataset").and_then(Value::as_str), row) {
                (Some(d), Some(Value::Object(r))) => self.brought.entry(d.to_owned()).or_default().push(r),
                _ => return Err(bad("a line is {\"dataset\": \"name\", \"row\": {…}}")),
            }
        }
        Ok(())
    }
    fn empty(name: &str) -> Self {
        Self {
            dir: name.into(),
            files: HashMap::new(),
            docs: HashMap::new(),
            broken: Mutex::default(),
            brought: HashMap::new(),
            projected: HashMap::new(),
        }
    }
    pub(crate) fn open(dir: &Path) -> std::io::Result<Self> {
        let mut files: HashMap<String, DataFile> = HashMap::new();
        let mut docs = HashMap::new();
        for entry in fs::read_dir(dir)?.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            if let Some(stem) = name.strip_suffix(".jsonl") {
                files.insert(stem.to_owned(), (path, OnceCell::new(), OnceCell::new()));
            } else if let Some(stem) = name.strip_suffix(".parquet") {
                files.entry(stem.to_owned()).or_insert_with(|| (path, OnceCell::new(), OnceCell::new()));
            } else {
                docs.insert(name.clone(), (path.clone(), OnceCell::new()));
                for ext in [".txt", ".md", ".html", ".json"] {
                    if let Some(stem) = name.strip_suffix(ext) {
                        docs.entry(stem.to_owned()).or_insert_with(|| (path.clone(), OnceCell::new()));
                    }
                }
            }
        }
        Ok(Self { dir: dir.into(), files, docs, broken: Mutex::default(), brought: HashMap::new(), projected: HashMap::new() })
    }
    /// Restrict Parquet reads of each dataset to only the columns referenced by `b` (true column pruning).
    fn prune_for(&mut self, b: &book::Book) {
        for id in b.all.datasets().keys() {
            if let Some(cols) = book::parquet_columns(b, id) {
                self.projected.insert((*id).to_owned(), cols);
            }
        }
    }
    fn read(path: &Path, projected: Option<&[String]>) -> Result<Vec<Row>, String> {
        if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            #[cfg(feature = "parquet")]
            {
                let refs: Option<Vec<&str>> = projected.map(|v| v.iter().map(String::as_str).collect());
                return psefo::parquet::read_file(path, refs.as_deref());
            }
            #[cfg(not(feature = "parquet"))]
            {
                let _ = projected;
                return Err(left_out("parquet"));
            }
        }
        let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        BufReader::with_capacity(1 << 20, file)
            .lines()
            .enumerate()
            .filter(|(_, l)| l.as_ref().map_or(true, |l| !l.trim().is_empty()))
            .map(|(i, l)| {
                serde_json::from_str(&l.map_err(|e| e.to_string())?).map_err(|e| format!("{}:{}: {e}", path.display(), i + 1))
            })
            .collect()
    }
    /// What could not be read, if anything: an answer over missing rows is not an answer.
    pub(crate) fn whole(&self) -> Result<(), String> {
        let b = self.broken.lock().unwrap();
        if b.is_empty() { Ok(()) } else { Err(b.join("\n")) }
    }
    fn fail(&self, why: String) {
        let mut b = self.broken.lock().unwrap();
        if !b.contains(&why) {
            b.push(why)
        }
    }
}
impl Frozen for Folder {
    fn sha(&self, data: &str) -> Option<String> {
        if self.brought.contains_key(data) {
            return None;
        }
        self.files.get(data).and_then(|(path, _, sha)| {
            let s = sha.get_or_init(|| match fs::read(path) {
                Ok(b) => prints::sha256(&b),
                Err(e) => {
                    self.fail(format!("{}: {e}", path.display()));
                    String::new()
                }
            });
            (!s.is_empty()).then(|| s.clone())
        })
    }
}
impl Rows for Folder {
    fn rows(&self, data: &str) -> &[Row] {
        if let Some(rows) = self.brought.get(data) {
            return rows;
        }
        match self.files.get(data) {
            Some((path, rows, _)) => rows.get_or_init(|| {
                let cols = self.projected.get(data).map(Vec::as_slice);
                Self::read(path, cols).unwrap_or_else(|why| {
                    self.fail(why);
                    vec![]
                })
            }),
            None => {
                self.fail(format!("no dataset \"{data}\" in {}", self.dir.display()));
                &[]
            }
        }
    }
    fn document(&self, id: &str) -> Option<&str> {
        let (path, cell) = self.docs.get(id)?;
        let s = cell.get_or_init(|| match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                self.fail(format!("{}: {e}", path.display()));
                String::new()
            }
        });
        (!s.is_empty()).then_some(s.as_str())
    }
}

/// What each book in a folder says of itself, in whatever folder of it, with the folder its files are in.
pub(crate) fn books_in(dir: &Path) -> Result<Vec<(PathBuf, psefo::Document)>, String> {
    let (mut next, mut out) = (vec![dir.to_path_buf()], vec![]);
    while let Some(d) = next.pop() {
        for e in fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?.flatten() {
            let path = e.path();
            // a link may lead back here
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                next.push(path)
            } else if path.extension().is_some_and(|x| x == "psefo") {
                let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                if text.lines().any(|l| l.starts_with("book ")) {
                    out.push((d.clone(), psefo::parse_without_rows(&text, &psefo::Vocabulary::default()).document))
                }
            }
        }
    }
    Ok(out)
}
/// What the other books of a shelf say against this one: its volumes, and what it cites that they prove.
pub(crate) fn against_shelf(b: &book::Book, dir: &Path) -> Result<(usize, Vec<String>), String> {
    let (folders, others): (Vec<PathBuf>, Vec<psefo::Document>) = books_in(dir)?.into_iter().unzip();
    let mut wrong = book::shelf(b, &others);
    wrong.extend(book::lent(b, |name| {
        let own =
            |d: &psefo::Document| d.blocks.iter().any(|x| x.id == name && matches!(x.body, psefo::model::Body::Book { .. }));
        let Some(i) = others.iter().position(own) else { return Ok(None) };
        let files = package::ending(&folders[i], ".psefo")?;
        let texts = with_imports(files, || Err("a shelf has files".into()))?;
        book::book(texts, None, true).map(Some).map_err(|e| format!("the book {name} of the shelf: {e}"))
    })?);
    Ok((others.len(), wrong))
}

/// Writes the rows of a dataset as Parquet, in the place of its JSON lines, and gives the print of the file.
#[cfg(feature = "parquet")]
fn packed(dir: &Path, id: &str, rows: &[Row]) -> Result<String, String> {
    let (new, old) = (dir.join(format!("{id}.parquet")), dir.join(format!("{id}.jsonl")));
    psefo::parquet::write_file(&new, id, rows)?;
    let bytes = fs::read(&new).map_err(|e| format!("{}: {e}", new.display()))?;
    if old.exists() {
        fs::remove_file(&old).map_err(|e| format!("{}: {e}", old.display()))?
    }
    Ok(psefo::prints::sha256(&bytes))
}

/// Now, as 2026-12-16T13:58:19Z.
fn now() -> String {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, s) = ((seconds / 86400) as i64, seconds % 86400);
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", yoe + era * 400 + i64::from(m <= 2), s / 3600, s / 60 % 60, s % 60)
}

/// A folder for what is being made, gone with it.
struct Bench(PathBuf);
impl Bench {
    fn new() -> Result<Self, String> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("psefo-refresh-{}-{nanos}", std::process::id()));
        fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Self(dir))
    }
}
impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn json_lines(rows: &[Row]) -> Result<String, String> {
    rows.iter().map(|r| serde_json::to_string(r).map(|l| l + "\n").map_err(|e| e.to_string())).collect()
}
/// Runs the command of `--run` in a folder that has the rows the query reads, one `NAME.jsonl` each. The names are in
/// `PSEFO_READS`, the query is its input, and the rows are its output, one JSON object a line.
fn run_query(command: &str, job: &psefo::refresh::Job, rows: &dyn Rows) -> Result<Vec<Row>, String> {
    let bench = Bench::new()?;
    for name in &job.reads {
        let path = bench.0.join(format!("{name}.jsonl"));
        fs::write(&path, json_lines(rows.rows(name))?).map_err(|e| format!("{}: {e}", path.display()))?
    }
    let query = bench.0.join("query.sql");
    fs::write(&query, &job.sql).map_err(|e| format!("{}: {e}", query.display()))?;
    let out = std::process::Command::new("sh")
        .args(["-c", command])
        .current_dir(&bench.0)
        .env("PSEFO_DATASET", job.dataset)
        .env("PSEFO_READS", job.reads.join(" "))
        .stdin(fs::File::open(&query).map_err(|e| e.to_string())?)
        .output()
        .map_err(|e| format!("--run: {e}"))?;
    if !out.status.success() {
        return Err(format!("its query did not run: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let text = String::from_utf8(out.stdout).map_err(|e| format!("--run: {e}"))?;
    let lines = text.lines().filter(|l| !l.trim().is_empty());
    lines.map(|l| serde_json::from_str(l).map_err(|e| format!("--run gives one JSON object a line: {e}"))).collect()
}
#[allow(clippy::too_many_arguments)]
fn refreshed(
    texts: Vec<(String, String)>,
    folder: &Folder,
    fresh: indexmap::IndexMap<String, Vec<Row>>,
    database: Option<&str>,
    skip: &[String],
    with: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<bool, String> {
    let names = psefo::refresh::Names::new(folder, &fresh, |n| folder.files.contains_key(n));
    let b = book::book(texts, Some(&names), false)?;
    let known = b.all.datasets();
    let (fresh, others): (indexmap::IndexMap<_, _>, indexmap::IndexMap<_, _>) =
        fresh.into_iter().partition(|(n, _)| known.contains_key(n.as_str()));
    if !others.is_empty() {
        eprintln!("not a dataset of this book: {}", others.keys().cloned().collect::<Vec<_>>().join(", "))
    }
    if fresh.is_empty() && with.is_none() {
        return Err("refresh needs the new rows: --new DIR, with one NAME.jsonl or NAME.parquet for each dataset".into());
    }
    let bench = Bench::new()?;
    // in the format the book keeps the dataset
    let file = |id: &str| {
        let old = folder.files.get(id).and_then(|(path, ..)| path.extension()).and_then(|e| e.to_str());
        format!("{id}.{}", old.unwrap_or("jsonl"))
    };
    let keep = |id: &str, rows: &[Row]| {
        let path = bench.0.join(file(id));
        if file(id).ends_with(".parquet") {
            #[cfg(not(feature = "parquet"))]
            return Err(left_out("parquet"));
            #[cfg(feature = "parquet")]
            psefo::parquet::write_file(&path, id, rows).map(drop)?
        } else {
            fs::write(&path, json_lines(rows)?).map_err(|e| format!("{}: {e}", path.display()))?
        }
        fs::read(&path).map(|b| prints::sha256(&b)).map_err(|e| format!("{}: {e}", path.display()))
    };
    let run = with.map(|command| move |job: &psefo::refresh::Job, rows: &dyn Rows| run_query(command, job, rows));
    let run = run.as_ref().map(|f| f as psefo::refresh::Run);
    let r = psefo::refresh::refresh(&b, folder, &names, fresh, database, skip, &psefo::refresh::Hands { run, keep: &keep })?;
    folder.whole()?;
    if as_json {
        println!("{:#}", json!(r))
    } else {
        print!("{r}")
    }
    if !r.whole() {
        return Ok(false);
    }
    if write {
        for id in r.datasets.keys() {
            let (from, to) = (bench.0.join(file(id)), folder.dir.join(file(id)));
            fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        for (f, text) in &r.files {
            fs::write(f, text).map_err(|e| format!("{f}: {e}"))?
        }
    }
    if !as_json {
        let done = if write { "written" } else { "to write, with --write" };
        println!("{} dataset(s) and {} file(s) {done}", r.datasets.len(), r.files.len());
    }
    Ok(r.open.is_empty() && r.all_read())
}

/// The files and the ones they import, each once.
pub(crate) fn with_imports(
    files: Vec<String>,
    stdin: impl Fn() -> Result<String, String>,
) -> Result<Vec<(String, String)>, String> {
    let mut texts = vec![];
    let mut visited = std::collections::HashSet::new();
    let mut queue: std::collections::VecDeque<String> = files.into_iter().collect();
    while let Some(f) = queue.pop_front() {
        let key = if f == "-" {
            "-".to_owned()
        } else {
            fs::canonicalize(&f).map(|p| p.display().to_string()).unwrap_or_else(|_| f.clone())
        };
        if !visited.insert(key) {
            continue;
        }
        let t = if f == "-" { stdin()? } else { fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))? };
        if f != "-" {
            let base = Path::new(&f).parent().unwrap_or_else(|| Path::new("."));
            for line in t.lines() {
                if let Some(rest) = line.strip_prefix("import ")
                    && let Ok(rel) = serde_json::from_str::<String>(rest.trim())
                {
                    queue.push_back(base.join(rel).display().to_string());
                }
            }
        }
        texts.push((f, t));
    }
    let packages = add::beside(&texts)?;
    texts.extend(packages);
    Ok(texts)
}

/// The texts of a book that came by name, and the files they import: one of the others, or a file beside the one that names it.
fn with_batch_imports(texts: indexmap::IndexMap<String, String>) -> Result<Vec<(String, String)>, String> {
    let known: Vec<String> = texts.keys().cloned().collect();
    let (mut out, mut at): (Vec<(String, String)>, usize) = (texts.into_iter().collect(), 0);
    while at < out.len() {
        let (file, text) = out[at].clone();
        for rel in text.lines().filter_map(|l| serde_json::from_str::<String>(l.strip_prefix("import ")?.trim()).ok()) {
            let path = Path::new(&file).parent().unwrap_or_else(|| Path::new("")).join(&rel);
            let real = fs::canonicalize(&path).ok();
            let same = |f: &str| Path::new(f) == path || f == rel || real.is_some() && fs::canonicalize(f).ok() == real;
            if known.iter().any(|f| same(f)) || out.iter().any(|(f, _)| same(f)) {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|e| {
                format!("E203: {file} imports \"{rel}\", which did not come with it and is not at {}: {e}", path.display())
            })?;
            out.push((path.display().to_string(), text))
        }
        at += 1
    }
    out.extend(add::beside(&out)?);
    Ok(out)
}

fn run(args: &[String]) -> Result<bool, String> {
    let (mut files, mut data, mut brought, mut sources, mut at, mut set, mut flags) =
        (vec![], None, None, vec![], None, vec![], vec![]);
    let (mut kept, mut shelf, mut by, mut again, mut from) = (None, None, None, vec![], None::<String>);
    let mut asked = warning::Asked::default();
    let (mut new, mut skip, mut database, mut with) = (vec![], vec![], None, None);
    let (mut into, mut like, mut replies, mut words) = (vec![], vec![], vec![], 2200);
    let command = args.first().map(String::as_str).unwrap_or_default();
    let mut access = Access::default();
    let mut rest = args.iter().skip(1);
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--data" => data = Some(rest.next().ok_or("--data needs a folder")?),
            "--rows" => brought = Some(rest.next().ok_or("--rows needs a file, or - for the standard input")?),
            "--source" => {
                let (k, v) = rest.next().and_then(|s| s.split_once('=')).ok_or("--source needs NAME=DIR")?;
                sources.push((k.to_owned(), v.to_owned()));
            }
            "--files" => kept = Some(rest.next().ok_or("--files needs a folder")?),
            "--kind" => asked.kind = Some(rest.next().ok_or("--kind needs a kind of warning")?.clone()),
            "--page" => {
                let n = rest.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0);
                asked.page = n.ok_or("--page needs a number from 1")?
            }
            "--new" => new.push(rest.next().ok_or("--new needs a folder of new rows")?.clone()),
            "--skip" => skip.push(rest.next().ok_or("--skip needs the name of a dataset")?.clone()),
            "--database" => database = Some(rest.next().ok_or("--database needs the name of a freeze")?.clone()),
            "--run" => with = Some(rest.next().ok_or("--run needs a command that reads a query and writes JSON lines")?.clone()),
            "--into" => into.push(rest.next().ok_or("--into needs a language")?.clone()),
            "--shelf" => shelf = Some(rest.next().ok_or("--shelf needs a folder with the other books")?),
            "--like" => like.push(rest.next().ok_or("--like needs a file of another book")?.clone()),
            "--answer" => replies.push(rest.next().ok_or("--answer needs a file, or - for the standard input")?.clone()),
            "--words" => {
                let n = rest.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0);
                words = n.ok_or("--words needs a number from 1")?
            }
            "--by" => by = Some(rest.next().ok_or("--by needs who translated")?.clone()),
            "--again" => again.push(rest.next().ok_or("--again needs the name of a text")?.clone()),
            "--from" => from = Some(rest.next().ok_or("--from needs a folder or an https address with packages")?.clone()),
            "--at" => at = Some(rest.next().ok_or("--at needs a moment")?.clone()),
            "--set" => {
                let (k, v) = rest.next().and_then(|s| s.split_once('=')).ok_or("--set needs NAME=value")?;
                set.push((k.to_owned(), v.to_owned()))
            }
            "--published" | "--strict" | "--brief" | "--json" | "--write" | "--batch" | "--setup" | "--check" => {
                flags.push(a.as_str())
            }
            f if access.option(f, &mut rest)? => {}
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            f => files.push(f.to_owned()),
        }
    }
    let flag = |f: &str| flags.contains(&f);
    if (asked.kind.is_some() || asked.page > 0 && command != "missing") && !flag("--brief") {
        return Err("--kind and --page are of `psefo check --brief`, and --page of `psefo missing`".into());
    }
    if flag("--brief") && (command != "check" || !sources.is_empty()) {
        return Err("--brief is only for `psefo check`, over one folder of rows".into());
    }
    let stdin = || {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map(|_| s).map_err(|e| e.to_string())
    };
    if command == "mcp" {
        mcp::serve(access)?;
        return Ok(true);
    }
    if command == "lsp" {
        lsp::serve()?;
        return Ok(true);
    }
    if command == "schema" {
        print!("{}", if flag("--check") { CHECK_SCHEMA } else { SCHEMA });
        return Ok(true);
    }
    if command == "packages" {
        let here = std::env::current_dir().map_err(|e| e.to_string())?.join("-").display().to_string();
        // a text that is no package makes the others be read as packages
        let mut texts = vec![(here, String::new())];
        texts.extend(add::beside(&texts)?);
        print!("{}", psefo::pack::list(&files.join(" "), &psefo::pack::apart(texts)?.0));
        return Ok(true);
    }
    if from.is_some() && command != "add" {
        return Err("--from is of `psefo add`".into());
    }
    if command == "add" {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        print!("{}", add::add(&here, &files, from.as_deref())?);
        return Ok(true);
    }
    if command == "world" {
        let [dir] = &files[..] else { return Err("world needs the folder with the books: psefo world books".into()) };
        let w = world::world(Path::new(dir), flag("--strict"))?;
        if flag("--json") {
            println!("{:#}", w.json());
            return Ok(w.ok());
        }
        w.warnings.iter().for_each(|x| eprintln!("warning: {x}"));
        for (name, b) in &w.books {
            b.errors.iter().for_each(|e| println!("error: {name}: {e}"))
        }
        w.errors.iter().for_each(|e| println!("error: {e}"));
        let whole = w.books.values().filter(|b| b.errors.is_empty()).count();
        let proved: usize = w.books.values().map(|b| b.proved).sum();
        println!(
            "{whole} of {} book(s) compile, {proved} claim(s) proved; between the books: {} answer(s) that agree, {} error(s), {} warning(s)",
            w.books.len(),
            w.shared,
            w.errors.len(),
            w.warnings.len()
        );
        return Ok(w.ok());
    }
    if command == "build" {
        let [dir] = &files[..] else { return Err("build needs the folder of one book: psefo build books/mine".into()) };
        let built = package::read(Path::new(dir), shelf.map(Path::new), flag("--strict"))?.0;
        if flag("--json") {
            println!("{:#}", built.json())
        } else {
            built.warnings.iter().for_each(|w| eprintln!("warning: {w}"));
            built.errors.iter().for_each(|e| println!("error: {e}"));
            match built.errors.len() {
                0 => println!("{dir} compiles: {}; {} warning(s)", built.said, built.warnings.len()),
                n => println!("{dir} does not compile: {n} error(s), {} warning(s)", built.warnings.len()),
            }
        }
        return Ok(built.errors.is_empty());
    }
    if command == "tree" && flag("--batch") {
        let books: indexmap::IndexMap<String, indexmap::IndexMap<String, String>> =
            serde_json::from_str(&stdin()?).map_err(|e| format!("--batch reads {{\"book\": {{\"file\": \"text\"}}}}: {e}"))?;
        let show = |t: Value| if flag("--published") { book::published(t) } else { t };
        let out = books
            .into_iter()
            .map(|(name, texts)| {
                let texts = with_batch_imports(texts).map_err(|e| format!("{name}: {e}"))?;
                Ok((
                    name.clone(),
                    book::book(texts, None, true).and_then(|b| book::tree(&b)).map(show).map_err(|e| format!("{name}: {e}"))?,
                ))
            })
            .collect::<Result<serde_json::Map<_, _>, String>>()?;
        println!("{}", Value::Object(out));
        return Ok(true);
    }
    #[cfg(feature = "source")]
    if command == "draft" && !files.is_empty() {
        let readers = access.readers();
        for address in files {
            print!("{}", readers["web"].draft(&address)?.text)
        }
        return Ok(true);
    }
    let name = if ["sql", "why"].contains(&command) && !files.is_empty() { files.remove(0) } else { String::new() };
    let language = if command == "narration" { files.pop().unwrap_or_default() } else { String::new() };
    if command == "narration" && !(psefo::day::LANGUAGES.contains(&language.as_str()) && !files.is_empty()) {
        return Err(format!(
            "narration ends with a language, {}: psefo narration video.psefo pt",
            psefo::day::LANGUAGES.join(", ")
        ));
    }
    if ![
        "check",
        "ask",
        "recheck",
        "fmt",
        "pack",
        "tree",
        "tables",
        "figures",
        "dossiers",
        "record",
        "translated",
        "refresh",
        "missing",
        "merge",
        "sql",
        "sources",
        "narration",
        "coverage",
        "trust",
        "why",
        "compare",
        "fetch",
    ]
    .contains(&command)
        || files.is_empty()
    {
        return Err(HELP.into());
    }
    let outside = ["compare", "fetch"].contains(&command);
    if outside && !access.any() {
        return Err(format!("{command} reads the sources: say which with --host or --allow"));
    }
    if !sources.is_empty() && (command != "check" || data.is_some() || brought.is_some() || access.any()) {
        return Err("--source is only for `psefo check` and cannot be combined with --data, --rows or --host".into());
    }
    let source_folders: Vec<(String, Folder)> = sources
        .iter()
        .map(|(name, dir)| Ok((name.clone(), Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut fresh: indexmap::IndexMap<String, Vec<Row>> = indexmap::IndexMap::new();
    for dir in &new {
        let f = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
        let mut names: Vec<&String> = f.files.keys().collect();
        names.sort();
        fresh.extend(names.into_iter().map(|n| (n.clone(), f.rows(n).to_vec())));
        f.whole()?
    }
    let refreshes = command == "refresh";
    if !refreshes && (!new.is_empty() || !skip.is_empty() || database.is_some() || with.is_some()) {
        return Err("--new, --skip, --database and --run are of `psefo refresh`".into());
    }
    let mut folder = data.map(|d| Folder::open(Path::new(d)).map_err(|e| format!("{d}: {e}"))).transpose()?;
    if let Some(f) = brought {
        let text = if f == "-" { stdin()? } else { fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))? };
        if refreshes {
            let mut f = Folder::empty("the rows that were brought");
            f.bring(&text)?;
            fresh.extend(f.brought)
        } else {
            folder.get_or_insert_with(|| Folder::empty("the rows that were brought")).bring(&text)?
        }
    }
    let texts = with_imports(files, stdin)?;
    #[cfg(feature = "source")]
    if access.any() && !["sql", "sources"].contains(&command) {
        let read = book::book(texts.clone(), None, true)?;
        let readers = access.readers();
        if command == "compare" {
            let out = source::compare(&readers, &read)?;
            println!("{out:#}");
            // a dataset that nobody can read again is not one that is the same
            let mut read = out.as_object().into_iter().flat_map(|o| o.values()).filter(|d| !d["same"].is_null()).peekable();
            return Ok(read.peek().is_some() && read.all(|d| d["same"] == true));
        }
        let rows = source::fetch(&readers, &read, &HashMap::new())?.0;
        if command == "fetch" {
            for (dataset, row) in rows.iter().flat_map(|(d, rows)| rows.iter().map(move |r| (d, r))) {
                println!("{}", json!({ "dataset": dataset, "row": row }))
            }
            return Ok(true);
        }
        if refreshes {
            fresh.extend(rows)
        } else {
            folder.get_or_insert_with(|| Folder::empty("the rows that were read")).brought.extend(rows)
        }
    }
    if refreshes {
        let folder = folder.as_ref().ok_or("refresh needs --data")?;
        return refreshed(texts, folder, fresh, database.as_deref(), &skip, with.as_deref(), flag("--write"), flag("--json"));
    }
    // what is asked only of the things of packages needs no folder
    let line = |w: &str| texts.iter().flat_map(|(_, t)| t.lines()).any(|l| l.trim_start().starts_with(w));
    let of_things = (line("from things ") || line("from relation ")) && !line("from \"");
    if folder.is_none() && source_folders.is_empty() && of_things {
        folder = Some(Folder::empty("the packages"))
    }
    let parse_rows = folder.as_ref().or_else(|| source_folders.first().map(|(_, f)| f)).map(|f| f as &dyn Rows);
    let unread = parse_rows.is_none() && ["tree", "sql", "sources", "narration", "missing", "trust", "why"].contains(&command);
    let b = book::book(texts, parse_rows, unread)?;
    if let Some(f) = &mut folder {
        let datasets = b.all.datasets();
        if let Some(d) = f.brought.keys().find(|d| datasets.get(d.as_str()).is_none_or(|x| x.rows_sha256.is_none())) {
            return Err(format!("E402: rows were brought for \"{d}\", and no dataset of that name gives their rows_sha256"));
        }
        if command != "pack" {
            f.prune_for(&b);
        }
    }
    if let Some(dir) = shelf {
        if command != "check" {
            return Err("--shelf is only for `psefo check`".into());
        }
        let (others, wrong) = against_shelf(&b, Path::new(dir))?;
        if !wrong.is_empty() {
            return Err(wrong.join("\n"));
        }
        eprintln!("the volumes the book names and the claims it takes from them are right, in a shelf of {others} book(s)");
    }
    if let Some(dir) = kept {
        if command != "check" {
            return Err("--files is only for `psefo check`".into());
        }
        let print = |path: &str| fs::read(Path::new(dir).join(path)).map(|b| prints::sha256(&b)).map_err(|e| e.to_string());
        eprintln!("{} file(s) and picture(s) are the ones the book names", psefo::desk::files(&b, print)?);
    }
    let data_folder = folder.as_ref();
    match command {
        "sql" => println!("{}", book::sql(&b, &name, flag("--setup"), &set)?),
        "sources" => println!("{:#}", book::sources(&b)?),
        "narration" => {
            let n = psefo::speech::narration(&b, &language)?;
            if !n.proposed.is_empty() {
                eprintln!("warning: nobody heard these and approved, they are only proposed: {}", n.proposed.join(", "))
            }
            if flag("--json") {
                println!("{:#}", json!(n))
            } else {
                println!("{}", n.scenes.iter().map(|s| s.say.as_str()).collect::<Vec<_>>().join("\n\n"))
            }
        }
        "coverage" => {
            let folder = data_folder.ok_or("coverage needs --data: a claim proves a sentence when the rows say so")?;
            let c = trust::coverage(&b, &book::checked(&b, folder)?.0);
            folder.whole()?;
            if flag("--json") {
                println!("{:#}", json!(c))
            } else {
                print!("{c}")
            }
            return Ok(c.open().next().is_none());
        }
        "trust" => {
            let all = trust::trusts(&b);
            if flag("--json") { println!("{:#}", json!(all)) } else { all.iter().for_each(|t| println!("{t}")) }
        }
        "why" => {
            let answers = match data_folder {
                Some(f) => book::checked(&b, f)?.0,
                None => Default::default(),
            };
            data_folder.map_or(Ok(()), |f| f.whole())?;
            let Some(r) = trust::rests(&b, &name, &answers) else {
                return Err(format!("there is no statement \"{name}\" in these files"));
            };
            if flag("--json") { println!("{:#}", json!(r)) } else { print!("{r}") }
        }
        "tree" => println!("{:#}", if flag("--published") { book::published(book::tree(&b)?) } else { book::tree(&b)? }),
        "pack" => {
            #[cfg(not(feature = "parquet"))]
            return Err(left_out("parquet"));
            #[cfg(feature = "parquet")]
            {
                let folder = folder.as_ref().ok_or("pack needs --data")?;
                let r = book::pack_datasets(&b, folder, |id, rows| {
                    if flag("--write") { packed(&folder.dir, id, rows) } else { Ok("0".repeat(64)) }
                })?;
                folder.whole()?;
                if flag("--write") {
                    for (f, text) in &r.changed {
                        fs::write(f, text).map_err(|e| format!("{f}: {e}"))?
                    }
                    println!("packed {} dataset(s) ({} rows) as Parquet in {} file(s)", r.datasets, r.rows, r.changed.len());
                } else {
                    for (_, text) in &r.changed {
                        print!("{text}");
                    }
                }
            }
        }
        "ask" => {
            let folder = data_folder.ok_or("ask needs --data")?;
            let answers = book::ask(&b, folder)?;
            folder.whole()?;
            if answers.is_empty() {
                return Err(
                    "no question in the files: a question is a block `ask NAME` with a \"?\" in the place of what is asked"
                        .into(),
                );
            }
            if flag("--json") {
                println!("{:#}", json!(answers))
            } else {
                for (id, a) in &answers {
                    println!("{id}: {}", a.said());
                    if let Some(claim) = &a.claim {
                        println!("{}", claim.trim_end().lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n"))
                    }
                }
            }
            return Ok(answers.values().all(|a| a.whole()));
        }
        "tables" => {
            let folder = data_folder.ok_or("tables needs --data")?;
            let read = book::tables(&b, folder)?;
            folder.whole()?;
            println!("{}", serde_json::to_string_pretty(&read).map_err(|e| e.to_string())?)
        }
        "figures" => {
            let folder = data_folder.ok_or("figures needs --data")?;
            let read = book::figures(&b, folder)?;
            folder.whole()?;
            println!("{}", serde_json::to_string_pretty(&read).map_err(|e| e.to_string())?)
        }
        "dossiers" => {
            let folder = data_folder.ok_or("dossiers needs --data")?;
            let read = book::dossiers(&b, folder)?;
            folder.whole()?;
            println!("{}", serde_json::to_string_pretty(&read).map_err(|e| e.to_string())?)
        }
        "record" => {
            let folder = data_folder.ok_or("record needs --data")?;
            let r = book::record(&b, folder, &at.unwrap_or_else(now))?;
            folder.whole()?;
            for w in r.warnings {
                eprintln!("warning: {w}")
            }
            for (f, text) in r.changed {
                fs::write(&f, text).map_err(|e| format!("{f}: {e}"))?
            }
            println!("{}", r.summary);
            if let Some(rest) = book::not_checked(&b) {
                println!("{rest}")
            }
        }
        "translated" => {
            let folder = data_folder.ok_or("translated needs --data")?;
            let at = at.unwrap_or_else(now);
            let day = at.get(..10).filter(|d| psefo::day::problem(d).is_none()).ok_or("--at needs a day")?;
            let r = psefo::desk::translated(&b, folder, by.as_deref(), day, &again)?;
            for (f, text) in &r.changed {
                fs::write(f, text).map_err(|e| format!("{f}: {e}"))?
            }
            println!("{} translation(s) told in {} file(s)", r.told, r.changed.len());
        }
        "missing" => {
            // a book is every file of one folder
            let mut books: indexmap::IndexMap<PathBuf, Vec<(String, String)>> = indexmap::IndexMap::new();
            for f in like {
                let text = fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
                let of = Path::new(&f).parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
                books.entry(of).or_default().push((f, text))
            }
            let like = books.into_values().map(|files| book::book(files, None, true)).collect::<Result<Vec<_>, _>>()?;
            let all = translate::missing(&b, &into, &like)?;
            println!("{:#}", translate::told(&all, words, asked.page.max(1))?);
            return Ok(all.is_empty());
        }
        "merge" => {
            let folder = data_folder.ok_or("merge needs --data")?;
            let mut answers = translate::Answers::new();
            for f in &replies {
                let text = if f == "-" { stdin()? } else { fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))? };
                let own: translate::Answers =
                    serde_json::from_str(&text).map_err(|e| format!("{f}: an answer is {{\"id\": {{\"en\": \"…\"}}}}: {e}"))?;
                own.into_iter().for_each(|(id, said)| answers.entry(id).or_default().extend(said))
            }
            if answers.is_empty() {
                return Err("merge needs --answer FILE: what `psefo missing` gave, translated".into());
            }
            let at = at.unwrap_or_else(now);
            let day = at.get(..10).filter(|d| psefo::day::problem(d).is_none()).ok_or("--at needs a day")?;
            let by = by.as_deref().map(|name| translate::By { name, day });
            let r = translate::merge(&b, folder, &into, &answers, by.as_ref())?;
            folder.whole()?;
            r.refused.iter().for_each(|w| println!("refused {w}"));
            r.waits.iter().for_each(|(l, n)| println!("{l} waits for {n} segment(s)"));
            if flag("--write") {
                for (f, text) in &r.changed {
                    fs::write(f, text).map_err(|e| format!("{f}: {e}"))?
                }
            }
            let done = if flag("--write") { "written" } else { "to write, with --write" };
            println!("{} translation(s) entered, {} file(s) {done}", r.entered, r.changed.len());
            return Ok(r.refused.is_empty() && r.waits.is_empty());
        }
        "recheck" => {
            let folder = data_folder.ok_or("recheck needs --data")?;
            let report = book::recheck(&b, folder)?;
            folder.whole()?;
            let clean = report.values().all(|r| {
                matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New)
            });
            if flag("--json") {
                println!("{:#}", json!(report));
            } else {
                for (id, r) in &report {
                    println!("{:?}\t{id}\tcauses={:?}", r.status, r.causes);
                }
            }
            return Ok(clean);
        }
        "fmt" => {
            let rows = folder.as_ref().or_else(|| source_folders.first().map(|(_, f)| f)).map(|f| f as &dyn Rows);
            for ((f, t), p) in b.files.iter().zip(&b.read) {
                let out = psefo::format(&p.document, &b.vocabulary, rows);
                if !flag("--write") {
                    print!("{out}")
                } else if out != *t {
                    fs::write(f, out).map_err(|e| format!("{f}: {e}"))?
                }
            }
        }
        _ => {
            if !source_folders.is_empty() {
                let refs: Vec<(&str, &dyn Frozen)> =
                    source_folders.iter().map(|(name, f)| (name.as_str(), f as &dyn Frozen)).collect();
                let answers = evaluate_multi_source(&b, &refs)?;
                for (_, f) in &source_folders {
                    f.whole()?;
                }
                let count4 = |v| answers.values().filter(|a| a.verdict4 == v).count();
                if flag("--json") {
                    println!("{:#}", json!(answers));
                } else {
                    for (id, a) in answers.iter().filter(|(_, a)| a.verdict4 != Verdict4::True) {
                        let tag = match a.verdict4 {
                            Verdict4::False => "false   ",
                            Verdict4::Unproven => "unproven",
                            Verdict4::Both => "both    ",
                            Verdict4::True => unreachable!(),
                        };
                        let detail =
                            a.by_source.iter().map(|(s, v)| format!("{s}={v:?}").to_lowercase()).collect::<Vec<_>>().join(", ");
                        println!("{tag} {id}: [{detail}]");
                    }
                    println!(
                        "{} true, {} false, {} unproven, {} both",
                        count4(Verdict4::True),
                        count4(Verdict4::False),
                        count4(Verdict4::Unproven),
                        count4(Verdict4::Both),
                    );
                    if let Some(rest) = book::not_checked(&b) {
                        println!("{rest}")
                    }
                }
                return Ok(count4(Verdict4::True) == answers.len());
            }
            let folder = data_folder.ok_or("check needs --data")?;
            let (answers, warnings) = book::checked(&b, folder)?;
            folder.whole()?;
            if flag("--brief") {
                let brief = warning::brief(&answers, &warnings, &asked)?;
                if flag("--json") {
                    println!("{:#}", brief.json())
                } else {
                    print!("{brief}")
                }
                if let Some(rest) = book::not_checked(&b).filter(|_| !flag("--json")) {
                    println!("{rest}")
                }
                return Ok(brief.ok);
            }
            for w in warnings {
                eprintln!("warning: {w}")
            }
            let count = |v| answers.values().filter(|a| a.verdict == v).count();
            if flag("--json") {
                println!("{:#}", json!(answers))
            } else {
                for (id, a) in answers.iter().filter(|(_, a)| a.verdict != Verdict::True) {
                    println!(
                        "{} {id}: {}{}",
                        if a.verdict == Verdict::False { "false   " } else { "unproven" },
                        a.result,
                        a.reasons.iter().chain(&a.evidence).map(|r| format!("\n           {r}")).collect::<String>()
                    )
                }
                println!("{} true, {} false, {} unproven", count(Verdict::True), count(Verdict::False), count(Verdict::Unproven));
                if let Some(rest) = book::not_checked(&b) {
                    println!("{rest}")
                }
            }
            return Ok(count(Verdict::True) == answers.len());
        }
    }
    Ok(true)
}
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((part @ ("ledger" | "neural"), rest)) = args.split_first().map(|(p, rest)| (p.as_str(), rest)) {
        return within(part, rest);
    }
    if args.iter().any(|a| a == "--version" || a == "-V" || a == "version") {
        println!("psefo {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    exit(run(&args))
}
/// A command of a part that has its own.
fn within(part: &str, args: &[String]) -> ExitCode {
    type Run = fn(&[String]) -> Result<bool, String>;
    let (help, run): (&str, Run) = match part {
        "ledger" => (psefo::ledger::cli::HELP, psefo::ledger::cli::run),
        "neural" => (psefo::neural::cli::HELP, psefo::neural::cli::run),
        _ => return exit(Err(format!("unknown subcommand `{part}`"))),
    };
    if args.is_empty() || args.iter().any(|a| ["--help", "-h", "help"].contains(&a.as_str())) {
        println!("{help}");
        return ExitCode::SUCCESS;
    }
    exit(run(args))
}
fn exit(done: Result<bool, String>) -> ExitCode {
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}
