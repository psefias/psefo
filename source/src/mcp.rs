//! An MCP server for agents, over the standard input and output. `query` reads a source and names the rows by their print;
//! `check` verifies what the agent wrote over those rows. The rows of a check never pass through the agent.
use crate::{Readers, check};
use psefo::Row;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};

/// How many queries keep their rows. An older one is read again from its source.
const KEPT: usize = 32;
/// How many rows the agent sees. All of them are checked.
const SHOWN: usize = 200;

/// A whole text over three rows of uf, name and total, as the tool shows it to the agent.
pub const EXAMPLE: &str = include_str!("example.psefo");

pub struct Server {
    readers: Readers,
    kept: HashMap<String, Vec<Row>>,
    order: VecDeque<String>,
}

fn tools() -> Value {
    json!([
        {
            "name": "query",
            "description": "Read rows: one read-only SELECT in BigQuery under a cost limit (`sql`), a CSV or JSON file, or one inside a zip, at an https address (`address`; to keep some columns and rows, also `sql` as select a, b from {{source}} where c = 'x'), or a SELECT in PostgreSQL (both, with the address as server/database). Only allowed hosts are read. Returns the rows, how many they are and their rows_sha256. Give every column the name and the type a claim needs; convert timestamps to DATE or STRING. To state something of the result, write a .psefo text whose dataset has these rows and rows_sha256, and call check.",
            "inputSchema": { "type": "object", "properties": {
                "sql": { "type": "string", "description": "A SELECT: GoogleSQL, or PostgreSQL when there is an address." },
                "address": { "type": "string", "description": "The https address of a CSV or JSON file, or server/database of PostgreSQL." }
            } }
        },
        {
            "name": "check",
            "description": format!(
                "Verify .psefo claims over the rows of a previous query, found by the rows_sha256 of the dataset, or over the source \
                 the dataset declares. Returns true, false or unproven for each claim, with the exact result. State in an answer only \
                 what is true. A claim names an entity by the `label` column of its universe; the query gives one row for each entity \
                 compared, not only the first; a `period` covers a year, a month or a day. For rows of uf, name and total:\n\n{EXAMPLE}"
            ),
            "inputSchema": {
                "type": "object",
                "required": ["files"],
                "properties": { "files": { "type": "object", "description": "File name to .psefo text.", "additionalProperties": { "type": "string" } } }
            }
        }
    ])
}

impl Server {
    pub fn new(readers: Readers) -> Self {
        Self { readers, kept: HashMap::new(), order: VecDeque::new() }
    }
    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "query" => {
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
            "check" => {
                let files = args["files"].as_object().ok_or("check needs \"files\"")?;
                let files = files
                    .iter()
                    .map(|(f, t)| Ok((f.clone(), t.as_str().ok_or_else(|| format!("{f} is not a text"))?.to_owned())))
                    .collect::<Result<Vec<_>, String>>()?;
                check(&self.readers, files, &self.kept)
            }
            other => Err(format!("no tool \"{other}\"")),
        }
    }
    /// The answer to one message; none to a notification.
    pub fn answer(&mut self, m: &Value) -> Option<Value> {
        let id = m.get("id").filter(|i| !i.is_null())?;
        let result = match m["method"].as_str().unwrap_or_default() {
            "initialize" => json!({
                "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "psefo-source", "version": env!("CARGO_PKG_VERSION") }
            }),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let p = &m["params"];
                let (payload, failed) = match self.call(p["name"].as_str().unwrap_or_default(), &p["arguments"]) {
                    Ok(v) => (v, false),
                    Err(why) => (json!({ "error": why }), true),
                };
                json!({ "content": [{ "type": "text", "text": payload.to_string() }], "structuredContent": payload, "isError": failed })
            }
            other => {
                let error = json!({ "code": -32601, "message": format!("no method \"{other}\"") });
                return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
            }
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str(&line) {
                Ok(m) => self.answer(&m),
                Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?
            }
        }
        Ok(())
    }
}
