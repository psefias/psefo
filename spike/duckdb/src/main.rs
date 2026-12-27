//! Prototype, to be thrown away: DuckDB keeps the rows, Psefo does the arithmetic and gives the verdict.
use duckdb::{Connection, params, params_from_iter};
use psefo::book::{self, Frozen};
use psefo::ledger::merkle::{Hash32, hash_leaf, merkle_root};
use psefo::ledger::schema::{LedgerEntry, SignedCheckpoint};
use psefo::ledger::signing::{KeyPair, verify_checkpoint};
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
fn row_of(r: &duckdb::Row, kinds: &[(String, String)], from: usize) -> R<Row> {
    let mut row = Row::new();
    for (i, (c, kind)) in kinds.iter().enumerate() {
        let Some(t) = r.get::<_, Option<String>>(from + i)? else { continue };
        row.insert(c.clone(), if kind == "text" { Value::String(t) } else { serde_json::from_str(&t)? });
    }
    Ok(row)
}
fn read(db: &Connection, k: &Kept, only: &str, with: &[&str]) -> R<Vec<Row>> {
    let cols: Vec<String> = k.kinds.iter().map(|(c, _)| format!("{}::varchar", quoted(c))).collect();
    let mut q = db.prepare(&format!("select {} from r_{} {only} order by \"#\"", cols.join(","), k.print))?;
    let mut found = q.query(params_from_iter(with))?;
    let mut out = vec![];
    while let Some(r) = found.next()? {
        out.push(row_of(r, &k.kinds, 0)?)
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

const BLOCK: usize = 1000;
/// A block of rows that are together: how many, the least and the greatest value of the column they are sorted by, their print.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Block(usize, usize, Option<String>, Option<String>, String);
fn root(blocks: &[Block]) -> Hash32 {
    merkle_root(&blocks.iter().map(|b| hash_leaf(serde_json::to_string(b).unwrap().as_bytes())).collect::<Vec<_>>())
}
fn hex(h: &Hash32) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}
/// What is signed with the root: which table, which version, sorted by what.
fn origin(name: &str, print: &str, by: &str) -> String {
    format!("psefo-rows/{name}/{print}/by/{by}")
}
/// A nothing goes last, and is in no question about a value.
fn sort_key(r: &Row, by: &str) -> (bool, Option<String>) {
    let t = r.get(by).filter(|v| !v.is_null()).map(psefo::rows::text);
    (t.is_none(), t)
}
/// The rows of a table again, sorted by a column, in signed blocks.
fn save_blocks(db: &mut Connection, name: &str, by: &str, key: &KeyPair) -> R<usize> {
    let k = latest(db)?.remove(name).ok_or("no such table")?;
    let mut rows: Vec<(usize, Row)> = read(db, &k, "", &[])?.into_iter().enumerate().collect();
    rows.sort_by_cached_key(|(i, r)| (sort_key(r, by), *i));
    let table = format!("b_{}", k.print);
    db.execute_batch(&format!(
        "create table if not exists blocks(rows_sha256 varchar, name varchar, by_column varchar, list varchar, signed varchar);
         create or replace temp table place(\"#\" bigint, \"@\" bigint);"
    ))?;
    let mut place = db.appender("place")?;
    let mut blocks = vec![];
    for (b, part) in rows.chunks(BLOCK).enumerate() {
        for (i, _) in part {
            place.append_row([*i as i64, b as i64])?;
        }
        let only: Vec<Row> = part.iter().map(|(_, r)| r.clone()).collect();
        let edge = |r: Option<&Row>| r.and_then(|r| sort_key(r, by).1);
        let last = only.iter().rfind(|r| !sort_key(r, by).0);
        blocks.push(Block(b, only.len(), edge(only.first()), edge(last), prints::rows(&only)));
    }
    place.flush()?;
    drop(place);
    let signed = key.sign_checkpoint(origin(name, &k.print, by), blocks.len() as u64, &root(&blocks), "2026-12-27T00:00:00Z");
    db.execute_batch(&format!(
        "create or replace table {table} as select r.*, p.\"@\" from r_{} r join place p using (\"#\") order by p.\"@\", \"#\"; checkpoint;",
        k.print
    ))?;
    db.execute(
        "insert into blocks values (?, ?, ?, ?, ?)",
        params![k.print, name, by, serde_json::to_string(&blocks)?, serde_json::to_string(&signed)?],
    )?;
    Ok(blocks.len())
}
/// The rows with that value, or a refusal: the list of blocks is the signed one, every block that may have the value is read
/// whole, and its rows are the ones of its print.
fn part(db: &Connection, name: &str, by: &str, value: &str, public: &str) -> R<Vec<Row>> {
    let k = latest(db)?.remove(name).ok_or("no such table")?;
    let (list, signed): (String, String) = db.query_row(
        "select list, signed from blocks where rows_sha256 = ? and name = ? and by_column = ?",
        params![k.print, name, by],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let blocks: Vec<Block> = serde_json::from_str(&list)?;
    let signed: SignedCheckpoint = serde_json::from_str(&signed)?;
    verify_checkpoint(&signed, Some(public))?;
    if signed.origin != origin(name, &k.print, by)
        || signed.root_hash != hex(&root(&blocks))
        || signed.tree_size != blocks.len() as u64
    {
        return Err("the list of blocks is not the signed one".into());
    }
    let wanted: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.2.as_deref().is_some_and(|lo| lo <= value) && b.3.as_deref().is_some_and(|hi| value <= hi))
        .collect();
    let (Some(first), Some(last)) = (wanted.first(), wanted.last()) else { return Ok(vec![]) };
    let cols: Vec<String> = k.kinds.iter().map(|(c, _)| format!("{}::varchar", quoted(c))).collect();
    let mut q = db.prepare(&format!("select \"@\", \"#\", {} from b_{} where \"@\" between ? and ?", cols.join(","), k.print))?;
    let mut found = q.query([first.0 as i64, last.0 as i64])?;
    let mut read: HashMap<usize, Vec<(i64, Row)>> = HashMap::new();
    while let Some(r) = found.next()? {
        read.entry(r.get::<_, i64>(0)? as usize).or_default().push((r.get(1)?, row_of(r, &k.kinds, 2)?));
    }
    let mut out = vec![];
    for b in wanted {
        let rows = read.remove(&b.0).unwrap_or_default();
        let only: Vec<Row> = rows.iter().map(|(_, r)| r.clone()).collect();
        if only.len() != b.1 || prints::rows(&only) != b.4 {
            return Err(format!("the rows of block {} of \"{name}\" are not the ones that were signed", b.0).into());
        }
        out.extend(rows.into_iter().filter(|(_, r)| sort_key(r, by).1.as_deref() == Some(value)))
    }
    out.sort_by_key(|(i, _)| *i);
    Ok(out.into_iter().map(|(_, r)| r).collect())
}

fn keep_ledger(db: &mut Connection, dir: &str) -> R<usize> {
    db.execute_batch(
        "create or replace table ledger(n bigint, entry varchar); create or replace table signed_ledger(head varchar)",
    )?;
    let text = fs::read_to_string(format!("{dir}/ledger.jsonl"))?;
    let lines: Vec<&str> = text.lines().collect();
    let mut app = db.appender("ledger")?;
    for (i, l) in lines.iter().enumerate() {
        app.append_row(params![i as i64, l])?;
    }
    app.flush()?;
    drop(app);
    db.execute("insert into signed_ledger values (?)", [fs::read_to_string(format!("{dir}/checkpoint.json"))?])?;
    Ok(lines.len())
}
/// The ledger inside the file is whole and signed; and it goes on from the head that someone keeps outside, when there is one.
fn check_ledger(db: &Connection, public: &str, outside: Option<&str>) -> R<usize> {
    let mut q = db.prepare("select entry from ledger order by n")?;
    let mut leaves = vec![];
    for (i, l) in q.query_map([], |r| r.get::<_, String>(0))?.enumerate() {
        let e: LedgerEntry = serde_json::from_str(&l?)?;
        if e.index != i as u64 {
            return Err(format!("entry {i} is missing").into());
        }
        leaves.push(hash_leaf(e.canonical_payload().as_bytes()));
    }
    let head: String = db.query_row("select head from signed_ledger", [], |r| r.get(0))?;
    let head: SignedCheckpoint = serde_json::from_str(&head)?;
    verify_checkpoint(&head, Some(public))?;
    if head.tree_size != leaves.len() as u64 || head.root_hash != hex(&merkle_root(&leaves)) {
        return Err("the entries are not the signed ones".into());
    }
    if let Some(f) = outside {
        let kept: SignedCheckpoint = serde_json::from_str(&fs::read_to_string(f)?)?;
        verify_checkpoint(&kept, Some(public))?;
        let n = kept.tree_size as usize;
        if n > leaves.len() || kept.root_hash != hex(&merkle_root(&leaves[..n])) {
            return Err("this ledger does not go on from the head that is kept outside: it is an older or another one".into());
        }
    }
    Ok(leaves.len())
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
        // blocks DB TABLE COLUMN KEY
        "blocks" => {
            let n = save_blocks(&mut Connection::open(&a[1])?, &a[2], &a[3], &KeyPair::load(a[4].as_ref())?)?;
            println!("{n} signed blocks: {}", ms(t))
        }
        // signed DB TABLE COLUMN VALUE KEY FILE...: only the blocks that matter, each one checked
        "signed" => {
            let db = Connection::open(&a[1])?;
            let mut s = Store::default();
            s.rows.insert(a[2].clone(), part(&db, &a[2], &a[3], &a[4], &KeyPair::load(a[5].as_ref())?.public_hex())?);
            println!("{} rows", s.rows[&a[2]].len());
            println!("{} in {}", verdicts(&check(&a[6..], &s)?), ms(t))
        }
        // same DB DIR TABLE COLUMN KEY: for every value of the column, the signed part and the filtered file give the same rows
        "same" => {
            let (db, all) = (Connection::open(&a[1])?, from_files(&a[2])?);
            let public = KeyPair::load(a[5].as_ref())?.public_hex();
            let mut by: HashMap<String, Vec<Row>> = HashMap::new();
            for r in all.rows(&a[3]) {
                if let Some(v) = sort_key(r, &a[4]).1 {
                    by.entry(v).or_default().push(r.clone())
                }
            }
            let (mut same, n) = (0, by.len());
            for (v, rows) in by {
                same += usize::from(prints::rows(&part(&db, &a[3], &a[4], &v, &public)?) == prints::rows(&rows));
            }
            println!("{same} of {n} values give the same rows");
        }
        "keep-ledger" => println!("{} entries kept", keep_ledger(&mut Connection::open(&a[1])?, &a[2])?),
        // ledger DB KEY [HEAD KEPT OUTSIDE]
        "ledger" => {
            let public = KeyPair::load(a[2].as_ref())?.public_hex();
            let n = check_ledger(&Connection::open(&a[1])?, &public, a.get(3).map(String::as_str))?;
            println!("{n} entries, whole and signed, in {}", ms(t))
        }
        "sql" => println!("{} rows changed", Connection::open(&a[1])?.execute(&a[2], [])?),
        other => return Err(format!("no command {other}").into()),
    }
    Ok(())
}
