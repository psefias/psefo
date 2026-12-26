//! Rows of BigQuery. A query is only a `SELECT`, over the datasets that are allowed, under a cost limit.
use crate::source::{Answer, Reader};
use crate::{Row, prints};
use serde_json::{Number, Value, json};
use std::time::{Duration, Instant};

const API: &str = "https://bigquery.googleapis.com/bigquery/v2";
const METADATA: &str = "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token";
const WAIT: Duration = Duration::from_secs(120);

/// What a query may read and cost.
#[derive(Clone, Debug)]
pub struct Limits {
    pub project: String,
    /// `project.dataset` or `dataset` of the project. Empty: whatever the credential can read.
    pub allowed: Vec<String>,
    pub max_bytes: u64,
    pub max_rows: usize,
}
/// What answers a request of the API: the network, or a test.
pub trait Api {
    fn post(&self, path: &str, body: &Value) -> Result<Value, String>;
    fn get(&self, path: &str) -> Result<Value, String>;
}

impl<A: Api> Api for std::rc::Rc<A> {
    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        (**self).post(path, body)
    }
    fn get(&self, path: &str) -> Result<Value, String> {
        (**self).get(path)
    }
}

/// BigQuery itself, with a token of the environment or of the service account of the machine.
pub struct Google {
    agent: ureq::Agent,
}
impl Default for Google {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(WAIT)).http_status_as_error(false).build();
        Self { agent: agent.into() }
    }
}
impl Google {
    fn token(&self) -> Result<String, String> {
        if let Some(t) = std::env::var("GOOGLE_ACCESS_TOKEN").ok().filter(|t| !t.trim().is_empty()) {
            return Ok(t.trim().to_owned());
        }
        let v: Value = self
            .agent
            .get(METADATA)
            .header("Metadata-Flavor", "Google")
            .config()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .call()
            .and_then(|mut r| r.body_mut().read_json())
            .map_err(|_| "no credential: set GOOGLE_ACCESS_TOKEN, or run where Google gives a service account")?;
        v["access_token"].as_str().map(str::to_owned).ok_or_else(|| "the metadata server gave no token".into())
    }
    fn read(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
        let mut r = r.map_err(|e| format!("BigQuery did not answer: {e}"))?;
        let v: Value = r
            .body_mut()
            .with_config()
            .limit(256 << 20)
            .read_json()
            .map_err(|e| format!("the answer of BigQuery is not JSON: {e}"))?;
        match v["error"]["message"].as_str() {
            Some(why) => Err(format!("BigQuery: {why}")),
            None => Ok(v),
        }
    }
}
impl Api for Google {
    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let token = self.token()?;
        Self::read(self.agent.post(format!("{API}/{path}")).header("Authorization", format!("Bearer {token}")).send_json(body))
    }
    fn get(&self, path: &str) -> Result<Value, String> {
        let token = self.token()?;
        Self::read(self.agent.get(format!("{API}/{path}")).header("Authorization", format!("Bearer {token}")).call())
    }
}

/// A cell of BigQuery as the type says it is. A type whose text depends on who reads it is refused: the query converts it.
fn cell(name: &str, field: &Value, v: &Value) -> Result<Value, String> {
    let kind = field["type"].as_str().unwrap_or_default();
    let turn = |into: &str| Err(format!("column \"{name}\" is {kind}: the query converts it, as in {into}"));
    if field["mode"] == "REPEATED" || matches!(kind, "RECORD" | "STRUCT") {
        return Err(format!("column \"{name}\" is a list or a structure: a frozen row has one value a column"));
    }
    let Some(text) = v.as_str() else {
        return if v.is_null() { Ok(Value::Null) } else { Err(format!("column \"{name}\" has a value that cannot be read")) };
    };
    let bad = || format!("column \"{name}\" has \"{text}\", which is not a finite number");
    match kind {
        "STRING" | "DATE" => Ok(text.into()),
        "BOOLEAN" | "BOOL" => Ok((text == "true").into()),
        "INTEGER" | "INT64" => text.parse::<i64>().map(Value::from).map_err(|_| bad()),
        "FLOAT" | "FLOAT64" => text.parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number).ok_or_else(bad),
        // more digits than a JSON number keeps stay as text, which the verifier reads exactly
        "NUMERIC" | "BIGNUMERIC" => {
            if text.bytes().filter(u8::is_ascii_digit).count() > 15 {
                Ok(text.into())
            } else {
                serde_json::from_str::<Number>(text).map(Value::Number).map_err(|_| bad())
            }
        }
        "TIMESTAMP" | "DATETIME" | "TIME" => turn("FORMAT_TIMESTAMP('%F', x, 'America/Sao_Paulo') or DATE(x)"),
        _ => turn("CAST(x AS STRING)"),
    }
}

/// The dataset of a table is allowed when the list is empty, or has it with its project or, in the project of the query, alone.
fn allowed(limits: &Limits, table: &Value) -> bool {
    let (p, d) = (table["projectId"].as_str().unwrap_or_default(), table["datasetId"].as_str().unwrap_or_default());
    limits.allowed.is_empty()
        || limits.allowed.iter().any(|a| match a.rsplit_once('.') {
            Some((project, dataset)) => project == p && dataset == d,
            None => p == limits.project && a == d,
        })
}

/// Runs one `SELECT`. It is tried first without running, which costs nothing and says what it reads.
pub fn query(api: &impl Api, limits: &Limits, sql: &str) -> Result<Answer, String> {
    let project = &limits.project;
    let settings = json!({ "query": sql, "useLegacySql": false, "maximumBytesBilled": limits.max_bytes.to_string() });
    let plan =
        api.post(&format!("projects/{project}/jobs"), &json!({ "configuration": { "dryRun": true, "query": settings } }))?;
    let plan = &plan["statistics"]["query"];
    if plan["statementType"] != "SELECT" {
        return Err("only a SELECT is run".into());
    }
    if let Some(t) = plan["referencedTables"].as_array().into_iter().flatten().find(|t| !allowed(limits, t)) {
        return Err(format!(
            "the query reads {}.{}, which is not allowed",
            t["projectId"].as_str().unwrap_or_default(),
            t["datasetId"].as_str().unwrap_or_default()
        ));
    }
    let bytes = plan["totalBytesProcessed"].as_str().and_then(|b| b.parse().ok()).unwrap_or(0);
    if bytes > limits.max_bytes {
        return Err(format!(
            "the query reads {bytes} bytes, and the limit is {}: name fewer columns, or filter",
            limits.max_bytes
        ));
    }
    let start = Instant::now();
    let mut body = settings.clone();
    body["timeoutMs"] = json!(30_000);
    let mut page = api.post(&format!("projects/{project}/queries"), &body)?;
    let job = page["jobReference"].clone();
    let next = |token: Option<&str>| {
        let (id, place) = (job["jobId"].as_str().unwrap_or_default(), job["location"].as_str().unwrap_or("US"));
        let token = token.map(|t| format!("&pageToken={t}")).unwrap_or_default();
        api.get(&format!("projects/{project}/queries/{id}?location={place}&timeoutMs=30000{token}"))
    };
    while page["jobComplete"] != true {
        if start.elapsed() > WAIT {
            return Err("the query did not end in two minutes".into());
        }
        page = next(None)?;
    }
    let total: usize = page["totalRows"].as_str().and_then(|n| n.parse().ok()).unwrap_or(0);
    if total > limits.max_rows {
        return Err(format!("the query gives {total} rows, and the limit is {}: group or filter in the query", limits.max_rows));
    }
    let fields = page["schema"]["fields"].as_array().cloned().unwrap_or_default();
    let mut rows = Vec::with_capacity(total);
    loop {
        for r in page["rows"].as_array().into_iter().flatten() {
            let row = fields
                .iter()
                .zip(r["f"].as_array().into_iter().flatten())
                .map(|(f, c)| {
                    let name = f["name"].as_str().unwrap_or_default();
                    Ok((name.to_owned(), cell(name, f, &c["v"])?))
                })
                .collect::<Result<Row, String>>()?;
            rows.push(row);
        }
        match page["pageToken"].as_str().map(str::to_owned) {
            Some(t) => page = next(Some(&t))?,
            None => break,
        }
    }
    if rows.len() != total {
        return Err(format!("BigQuery announced {total} rows and gave {}", rows.len()));
    }
    Ok(Answer { print: prints::rows(&rows), rows, bytes })
}

/// BigQuery as a source: the network or a test, and what may be read.
pub struct BigQuery<A> {
    pub api: A,
    pub limits: Limits,
}
impl<A: Api> Reader for BigQuery<A> {
    fn read(&self, address: &str, sql: Option<&str>) -> Result<Answer, String> {
        if self.limits.project.is_empty() {
            return Err("--project says which project pays for the queries".into());
        }
        let whole = || format!("select * from `{}`", address.replace('`', ""));
        query(&self.api, &self.limits, &sql.map_or_else(whole, str::to_owned))
    }
}
