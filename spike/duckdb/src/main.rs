//! Prototype, to be thrown away: DuckDB keeps the rows, Psefo does the arithmetic and gives the verdict.
use duckdb::{Connection, params, params_from_iter};
use psefo::book::{self, Frozen};
use psefo::{Row, Rows, prints};
use serde_json::Value;
use std::{collections::HashMap, fs, time::Instant};

type R<T> = Result<T, Box<dyn std::error::Error>>;

/// What the column is in DuckDB. `Json` keeps a cell as it was written, when no exact type fits the whole column.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Text,
    Int,
    Dec(u32),
    Bool,
    Json,
}
impl Kind {
    fn sql(self) -> String {
        match self {
            Kind::Text | Kind::Json => "VARCHAR".into(),
            Kind::Int => "BIGINT".into(),
            Kind::Dec(s) => format!("DECIMAL(38,{s})"),
            Kind::Bool => "BOOLEAN".into(),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Json => "json",
            Kind::Bool => "bool",
            Kind::Int | Kind::Dec(_) => "number",
        }
    }
}
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
fn kind_of<'a>(cells: impl Iterator<Item = &'a Value> + Clone) -> Kind {
    if cells.clone().all(Value::is_string) {
        return Kind::Text;
    }
    if cells.clone().all(Value::is_boolean) {
        return Kind::Bool;
    }
    if cells.clone().all(Value::is_i64) {
        return Kind::Int;
    }
    let (mut whole, mut after) = (0, 0);
    for c in cells {
        let Value::Number(n) = c else { return Kind::Json };
        let t = n.to_string();
        if t.contains(['e', 'E']) {
            return Kind::Json;
        }
        let (a, b) = t.trim_start_matches('-').split_once('.').unwrap_or((t.trim_start_matches('-'), ""));
        whole = whole.max(a.len());
        after = after.max(b.len());
    }
    if whole + after <= 38 { Kind::Dec(after as u32) } else { Kind::Json }
}

/// A table by the print of its rows: a new version never takes the place of an old one.
fn save(db: &mut Connection, name: &str, rows: &[Row], sha: &str) -> R<String> {
    let print = prints::rows(rows);
    let table = format!("r_{print}");
    db.execute_batch(
        "create table if not exists versions(n integer, name varchar, rows_sha256 varchar, sha256 varchar, kinds varchar)",
    )?;
    let mut columns: Vec<&String> = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in rows {
        for k in r.keys() {
            if seen.insert(k) {
                columns.push(k)
            }
        }
    }
    let kinds: Vec<Kind> =
        columns.iter().map(|c| kind_of(rows.iter().filter_map(|r| r.get(*c)).filter(|v| !v.is_null()))).collect();
    let tx = db.transaction()?;
    let known: i64 = tx.query_row("select count(*) from versions where rows_sha256 = ?", [&print], |r| r.get(0))?;
    if known == 0 {
        let cols: String = columns.iter().zip(&kinds).map(|(c, k)| format!(", {} {}", quoted(c), k.sql())).collect();
        tx.execute_batch(&format!("create table {table}(\"#\" bigint{cols})"))?;
        let mut app = tx.appender(&table)?;
        for (i, r) in rows.iter().enumerate() {
            let cells = std::iter::once(Some(i.to_string())).chain(columns.iter().zip(&kinds).map(|(c, k)| {
                r.get(*c).filter(|v| !v.is_null()).map(|v| match (k, v) {
                    (Kind::Text, Value::String(s)) => s.clone(),
                    (_, v) => v.to_string(),
                })
            }));
            app.append_row(duckdb::appender_params_from_iter(cells))?;
        }
        app.flush()?;
    }
    let kinds: Vec<Value> = columns.iter().zip(&kinds).map(|(c, k)| serde_json::json!([c, k.name()])).collect();
    tx.execute(
        "insert into versions select (select count(*) from versions), ?, ?, ?, ?",
        params![name, print, sha, Value::Array(kinds).to_string()],
    )?;
    tx.commit()?;
    Ok(print)
}
struct Kept {
    print: String,
    sha: String,
    kinds: Vec<(String, String)>,
}
fn latest(db: &Connection) -> R<HashMap<String, Kept>> {
    let mut q = db.prepare("select name, rows_sha256, sha256, kinds from versions order by n")?;
    let all = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?;
    let mut out = HashMap::new();
    for a in all {
        let (name, print, sha, kinds) = a?;
        out.insert(name, Kept { print, sha, kinds: serde_json::from_str(&kinds)? });
    }
    Ok(out)
}
fn read(db: &Connection, k: &Kept, only: &str, with: &[&str]) -> R<Vec<Row>> {
    let cols: Vec<String> = k.kinds.iter().map(|(c, _)| format!("{}::varchar", quoted(c))).collect();
    let mut q = db.prepare(&format!("select {} from r_{} {only} order by \"#\"", cols.join(","), k.print))?;
    let mut found = q.query(params_from_iter(with))?;
    let mut out = vec![];
    while let Some(r) = found.next()? {
        let mut row = Row::new();
        for (i, (c, kind)) in k.kinds.iter().enumerate() {
            let Some(t) = r.get::<_, Option<String>>(i)? else { continue };
            row.insert(c.clone(), if kind == "text" { Value::String(t) } else { serde_json::from_str(&t)? });
        }
        out.push(row)
    }
    Ok(out)
}

#[derive(Default)]
struct Store {
    rows: HashMap<String, Vec<Row>>,
    sha: HashMap<String, String>,
}
impl Rows for Store {
    fn rows(&self, d: &str) -> &[Row] {
        self.rows.get(d).map_or(&[], Vec::as_slice)
    }
}
impl Frozen for Store {
    fn sha(&self, d: &str) -> Option<String> {
        self.sha.get(d).cloned()
    }
}
fn from_files(dir: &str) -> R<Store> {
    let mut s = Store::default();
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "jsonl") {
            let bytes = fs::read(&p)?;
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            s.sha.insert(name.clone(), prints::sha256(&bytes));
            let text = String::from_utf8(bytes)?;
            s.rows
                .insert(name, text.lines().filter(|l| !l.trim().is_empty()).map(serde_json::from_str).collect::<Result<_, _>>()?);
        }
    }
    Ok(s)
}
/// Every table whole, refused when its rows are not the ones that were kept.
fn from_db(db: &Connection) -> R<Store> {
    let mut s = Store::default();
    for (name, k) in latest(db)? {
        let rows = read(db, &k, "", &[])?;
        if prints::rows(&rows) != k.print {
            return Err(format!("the rows of \"{name}\" are not the ones that were kept").into());
        }
        s.sha.insert(name.clone(), k.sha);
        s.rows.insert(name, rows);
    }
    Ok(s)
}
fn check(files: &[String], s: &Store) -> R<Value> {
    let texts = files.iter().map(|f| Ok((f.clone(), fs::read_to_string(f)?))).collect::<R<Vec<_>>>()?;
    let b = book::book(texts, Some(s), false)?;
    Ok(serde_json::to_value(book::check(&b, s)?.0)?)
}
fn verdicts(v: &Value) -> String {
    let all = v.as_object().unwrap();
    let n = |w: &str| all.values().filter(|a| a["verdict"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(w))).count();
    format!("{} claims: {} true, {} false, {} unproven", all.len(), n("true"), n("false"), n("unproven"))
}

fn main() -> R<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let ms = |t: Instant| format!("{:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    match a[0].as_str() {
        "version" => println!("{}", Connection::open_in_memory()?.query_row("select version()", [], |r| r.get::<_, String>(0))?),
        // save DB DIR
        "save" => {
            let s = from_files(&a[2])?;
            println!("files read: {}", ms(t));
            let (t, mut db) = (Instant::now(), Connection::open(&a[1])?);
            for (name, rows) in &s.rows {
                save(&mut db, name, rows, &s.sha[name])?;
            }
            println!("{} tables kept: {}", s.rows.len(), ms(t));
            let json = latest(&db)?.values().flat_map(|k| &k.kinds).filter(|(_, k)| k == "json").count();
            println!("columns with no exact type, kept as written: {json}");
        }
        // both DB DIR FILE...: every answer whole, not only the verdict
        "both" => {
            let one = check(&a[3..], &from_files(&a[2])?)?;
            println!("files:  {} in {}", verdicts(&one), ms(t));
            let t = Instant::now();
            let two = check(&a[3..], &from_db(&Connection::open(&a[1])?)?)?;
            println!("duckdb: {} in {}", verdicts(&two), ms(t));
            println!("every answer is the same: {}", one == two);
        }
        // files DIR FILE... | whole DB FILE... | part DB COLUMN VALUE FILE...
        "files" => println!("{} in {}", verdicts(&check(&a[2..], &from_files(&a[1])?)?), ms(t)),
        "whole" => println!("{} in {}", verdicts(&check(&a[2..], &from_db(&Connection::open(&a[1])?)?)?), ms(t)),
        "part" => {
            let db = Connection::open(&a[1])?;
            let mut s = Store::default();
            for (name, k) in latest(&db)? {
                s.rows.insert(name, read(&db, &k, &format!("where {} = ?", quoted(&a[2])), &[&a[3]])?);
            }
            println!("{} rows", s.rows.values().map(Vec::len).sum::<usize>());
            println!("{} in {}", verdicts(&check(&a[4..], &s)?), ms(t))
        }
        "sql" => println!("{} rows changed", Connection::open(&a[1])?.execute(&a[2], [])?),
        other => return Err(format!("no command {other}").into()),
    }
    Ok(())
}
