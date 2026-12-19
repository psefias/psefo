//! psefo: the language from the command line, over MCP, and over LSP (stdio JSON-RPC 2.0).
mod lsp;
mod mcp;

use psefo::{
    CHECK_SCHEMA, Evaluator, Row, Rows, SCHEMA, Verdict,
    book::{self, Frozen},
    model::Names,
    prints,
    recheck::{RecheckStatus, Snapshot, compare},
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

  psefo check FILE... --data DIR [--json]    the verdict of every claim; DIR holds one <name>.jsonl a dataset
  psefo record FILE... --data DIR [--at MOMENT] writes the answers and their prints into the files
  psefo recheck FILE... --data DIR [--json]  compare recorded answers against fresh evaluation and attribute causes
  psefo tree FILE... [--data DIR]            the tree, as JSON; without --data, values and verdicts come from the records
  psefo tree FILE... --published             the same without who wrote and who checked: what a reader of the package gets
  psefo tree --batch                         the same for many books: {\"book\": {\"file\": \"text\"}} in, {\"book\": tree} out
  psefo sql NAME FILE... [--set REGION=NORTH]... the query of a dataset, ready to run; --setup: what the database runs before it
  psefo fmt FILE... [--data DIR] [--write]   the canonical text
  psefo schema [--check]                     print the psefo/1 tree JSON Schema (or --check for evaluation output)
  psefo mcp                                  start the Model Context Protocol (MCP) validation server over stdio
  psefo lsp                                  start the Language Server Protocol (LSP) server over stdio
  psefo --version                            print the version

The definitions of all the files are read together. Exit code: 0 all true, 1 something is not, 2 the text or the data cannot be read.";
/// The frozen extracts of a folder, each read once and only when a claim needs it.
pub(crate) struct Folder {
    dir: PathBuf,
    files: HashMap<String, (OnceCell<Vec<Row>>, OnceCell<String>)>,
    broken: Mutex<Vec<String>>,
}
impl Folder {
    pub(crate) fn open(dir: &Path) -> std::io::Result<Self> {
        let files = fs::read_dir(dir)?
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".jsonl").map(str::to_owned))
            .map(|n| (n, Default::default()))
            .collect();
        Ok(Self { dir: dir.into(), files, broken: Mutex::default() })
    }
    fn path(&self, data: &str) -> PathBuf {
        self.dir.join(format!("{data}.jsonl"))
    }
    fn read(path: &Path) -> Result<Vec<Row>, String> {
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
        self.files.get(data).and_then(|(_, sha)| {
            let s = sha.get_or_init(|| match fs::read(self.path(data)) {
                Ok(b) => prints::sha256(&b),
                Err(e) => {
                    self.fail(format!("{}: {e}", self.path(data).display()));
                    String::new()
                }
            });
            (!s.is_empty()).then(|| s.clone())
        })
    }
}
impl Rows for Folder {
    fn rows(&self, data: &str) -> &[Row] {
        match self.files.get(data) {
            Some((rows, _)) => rows.get_or_init(|| {
                Self::read(&self.path(data)).unwrap_or_else(|why| {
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

fn run(args: &[String]) -> Result<bool, String> {
    let (mut files, mut data, mut at, mut set, mut flags) = (vec![], None, None, vec![], vec![]);
    let command = args.first().map(String::as_str).unwrap_or_default();
    let mut rest = args.iter().skip(1);
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--data" => data = Some(rest.next().ok_or("--data needs a folder")?),
            "--at" => at = Some(rest.next().ok_or("--at needs a moment")?.clone()),
            "--set" => {
                let (k, v) = rest.next().and_then(|s| s.split_once('=')).ok_or("--set needs NAME=value")?;
                set.push((k.to_owned(), v.to_owned()))
            }
            "--published" | "--json" | "--write" | "--batch" | "--setup" | "--check" => flags.push(a.as_str()),
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            f => files.push(f.to_owned()),
        }
    }
    let flag = |f: &str| flags.contains(&f);
    let stdin = || {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map(|_| s).map_err(|e| e.to_string())
    };
    if command == "mcp" {
        mcp::serve()?;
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
    if command == "tree" && flag("--batch") {
        let books: indexmap::IndexMap<String, indexmap::IndexMap<String, String>> =
            serde_json::from_str(&stdin()?).map_err(|e| format!("--batch reads {{\"book\": {{\"file\": \"text\"}}}}: {e}"))?;
        let show = |t: Value| if flag("--published") { book::published(t) } else { t };
        let out = books
            .into_iter()
            .map(|(name, texts)| {
                Ok((
                    name.clone(),
                    book::book(texts.into_iter().collect(), None, true)
                        .and_then(|b| book::tree(&b))
                        .map(show)
                        .map_err(|e| format!("{name}: {e}"))?,
                ))
            })
            .collect::<Result<serde_json::Map<_, _>, String>>()?;
        println!("{}", Value::Object(out));
        return Ok(true);
    }
    let name = if command == "sql" && !files.is_empty() { files.remove(0) } else { String::new() };
    if !["check", "recheck", "fmt", "tree", "record", "sql"].contains(&command) || files.is_empty() {
        return Err(HELP.into());
    }
    let folder = data.map(|d| Folder::open(Path::new(d)).map_err(|e| format!("{d}: {e}"))).transpose()?;
    let rows = folder.as_ref().map(|f| f as &dyn Rows);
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
    let b = book::book(texts, rows, rows.is_none() && ["tree", "sql"].contains(&command))?;
    match command {
        "sql" => println!("{}", book::sql(&b, &name, flag("--setup"), &set)?),
        "tree" => println!("{:#}", if flag("--published") { book::published(book::tree(&b)?) } else { book::tree(&b)? }),
        "record" => {
            let folder = folder.as_ref().ok_or("record needs --data")?;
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
        "recheck" => {
            let folder = folder.as_ref().ok_or("recheck needs --data")?;
            let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));
            let entries = b.all.entries();
            let records = b.all.records();
            let ev = Evaluator::new(&b.vocabulary, &entries, folder);
            let mut report = indexmap::IndexMap::new();
            let mut all_ids: indexmap::IndexSet<String> = entries.keys().cloned().collect();
            all_ids.extend(records.keys().map(|k| (*k).to_owned()));
            for id in all_ids {
                let was = records.get(id.as_str()).map(|r| Snapshot::from_record(r));
                let now = entries.get(&id).and_then(|e| {
                    let claim = e.claim.as_ref()?;
                    let eval = ev.evaluate(e);
                    let mut pr = Names::new();
                    pr.insert("claim".into(), prints::claim(e));
                    pr.insert("measures".into(), prints::measures(&b.vocabulary, claim));
                    if let Some(d) = prints::data(&prints::tables(&b.vocabulary, claim), |t| folder.sha(t)) {
                        pr.insert("data".into(), d);
                    }
                    Some(Snapshot::from_eval(&eval, engine.clone(), eval.result.clone(), pr))
                });
                if was.is_some() || now.is_some() {
                    report.insert(id, compare(was.as_ref(), now.as_ref(), None));
                }
            }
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
            let folder = folder.as_ref().ok_or("check needs --data")?;
            let (answers, warnings) = book::check(&b, folder)?;
            folder.whole()?;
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
    if args.iter().any(|a| a == "--version" || a == "-V" || a == "version") {
        println!("psefo {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}
