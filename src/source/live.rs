//! What an agent asks of the sources: `query` reads one and names the rows by their print, and `check` verifies what the agent
//! wrote over those rows, which never pass through it.
use crate::Row;
use crate::source::{Readers, check};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};

/// How many queries keep their rows. An older one is read again from its source.
const KEPT: usize = 32;
/// How many rows the agent sees. All of them are checked.
const SHOWN: usize = 200;

/// A whole text over three rows of uf, name and total, as the tool shows it to the agent.
pub const EXAMPLE: &str = include_str!("example.psefo");

/// The sources that may be read, and the rows of the last queries.
pub struct Live {
    readers: Readers,
    kept: HashMap<String, Vec<Row>>,
    order: VecDeque<String>,
}

/// The tool `psefo_query`, as an agent sees it.
pub fn tool() -> Value {
    json!({
        "name": "psefo_query",
        "description": format!("Read rows: one read-only SELECT in BigQuery under a cost limit (`sql`), a CSV or JSON file, or one inside a zip, at an https address (`address`; to keep some columns and rows, also `sql` as select a, b from {{{{source}}}} where c = 'x'), or a SELECT in PostgreSQL (both, with the address as server/database). Only allowed hosts are read. Returns the rows, how many they are and their rows_sha256. Give every column the name and the type a claim needs; convert timestamps to DATE or STRING. To state something of the result, write a .psefo text whose dataset has these rows and rows_sha256, and call psefo_check with it and no data: the rows are kept, and do not pass through you again. State in an answer only what is true. A claim names an entity by the `label` column of its universe; the query gives one row for each entity compared, not only the first; a `period` covers a year, a month or a day. For rows of uf, name and total:\n\n{EXAMPLE}"),
        "inputSchema": { "type": "object", "properties": {
            "sql": { "type": "string", "description": "A SELECT: GoogleSQL, or PostgreSQL when there is an address." },
            "address": { "type": "string", "description": "The https address of a CSV or JSON file, or server/database of PostgreSQL." }
        } }
    })
}

impl Live {
    pub fn new(readers: Readers) -> Self {
        Self { readers, kept: HashMap::new(), order: VecDeque::new() }
    }
    /// The rows of a query, kept by their print.
    pub fn query(&mut self, args: &Value) -> Result<Value, String> {
        let of_file;
        let (kind, address, sql) = match (args["sql"].as_str(), args["address"].as_str()) {
            (Some(sql), None) => ("bigquery", "", Some(sql)),
            (None, Some(address)) => ("web", address, None),
            (Some(sql), Some(address)) if address.starts_with("https://") => {
                of_file = sql.replace("{{source}}", address);
                ("web", address, Some(of_file.as_str()))
            }
            (Some(sql), Some(address)) => ("postgres", address, Some(sql)),
            _ => return Err("query needs \"sql\" or \"address\"".into()),
        };
        let a = self.readers.get(kind).ok_or_else(|| format!("no source of kind {kind}"))?.read(address, sql)?;
        let shown: Vec<&Row> = a.rows.iter().take(SHOWN).collect();
        let out = json!({
            "rows": a.rows.len(), "rows_sha256": a.print, "bytes": a.bytes,
            "shown": shown.len(), "data": shown
        });
        if self.kept.insert(a.print.clone(), a.rows).is_none() {
            self.order.push_back(a.print);
            if self.order.len() > KEPT
                && let Some(old) = self.order.pop_front()
            {
                self.kept.remove(&old);
            }
        }
        Ok(out)
    }
    /// The verdict of every claim, over the rows that were kept or the sources that the text declares.
    pub fn check(&self, files: Vec<(String, String)>) -> Result<Value, String> {
        check(&self.readers, files, &self.kept)
    }
}
