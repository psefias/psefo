//! Rows of PostgreSQL. The query runs inside a `select`, in a read-only transaction, so it writes nothing. The address says
//! the server and the database; who reads is said by the environment, and only a server that was named receives it.
use crate::source::{Answer, Reader};
use crate::{Row, prints};
use postgres::config::SslMode;
use postgres::fallible_iterator::FallibleIterator;
use postgres::types::{Kind, Type};
use postgres::{Client, Config, NoTls};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use rustls::{ClientConfig, RootCertStore};
use serde_json::{Number, Value};
use std::time::Duration;
use tokio_postgres_rustls::MakeRustlsConnect;

/// Who reads, and what may be read.
#[derive(Clone, Default)]
pub struct Postgres {
    pub user: String,
    pub password: Option<String>,
    /// A file of certificates to trust in place of the public ones, as a database in the cloud gives.
    pub roots: Option<String>,
    /// The servers that may be read, with the port when the address has it.
    pub hosts: Vec<String>,
    pub max_bytes: u64,
    pub max_rows: usize,
}

fn why(e: postgres::Error) -> String {
    use std::error::Error;
    match (e.as_db_error(), e.source()) {
        (Some(d), _) => format!("PostgreSQL: {}", d.message()),
        (None, Some(s)) => format!("PostgreSQL: {e}: {s}"),
        _ => format!("PostgreSQL: {e}"),
    }
}

/// The server, as it is written, its name, its port and the database of `server/database`.
fn place(address: &str) -> Result<(String, &str, u16, &str), String> {
    let bad = || format!("the address of a source of kind postgres is \"server/database\", not \"{address}\"");
    let (server, database) = address.split_once('/').ok_or_else(bad)?;
    let (name, port) = match server.split_once(':') {
        Some((n, p)) => (n, p.parse().map_err(|_| bad())?),
        None => (server, 5432),
    };
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if plain(name) && plain(database) { Ok((server.to_ascii_lowercase(), name, port, database)) } else { Err(bad()) }
}

/// The text of a cell as the type says it is. A type whose text depends on who reads it is refused: the query converts it.
fn cell(name: &str, kind: &Type, text: Option<&str>) -> Result<Value, String> {
    let Some(text) = text else { return Ok(Value::Null) };
    let bad = || format!("column \"{name}\" has \"{text}\", which is not a finite number");
    match *kind {
        Type::BOOL => Ok((text == "true").into()),
        Type::INT2 | Type::INT4 | Type::INT8 => text.parse::<i64>().map(Value::from).map_err(|_| bad()),
        Type::FLOAT4 | Type::FLOAT8 => text.parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number).ok_or_else(bad),
        // more digits than a JSON number keeps stay as text, which the verifier reads exactly
        Type::NUMERIC => {
            let number = serde_json::from_str::<Number>(text).map_err(|_| bad())?;
            let long = text.bytes().filter(u8::is_ascii_digit).count() > 15;
            Ok(if long { text.into() } else { Value::Number(number) })
        }
        _ => Ok(text.into()),
    }
}
fn known(name: &str, kind: &Type) -> Result<(), String> {
    let text = matches!(*kind, Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::UUID | Type::DATE | Type::BOOL);
    let number = matches!(*kind, Type::INT2 | Type::INT4 | Type::INT8 | Type::FLOAT4 | Type::FLOAT8 | Type::NUMERIC);
    if text || number || matches!(kind.kind(), Kind::Enum(_)) {
        return Ok(());
    }
    Err(format!("column \"{name}\" is {}: the query converts it, as in x::date or to_char(x, 'YYYY-MM-DD')", kind.name()))
}

impl Postgres {
    fn connect(&self, name: &str, port: u16, database: &str) -> Result<Client, String> {
        if self.user.is_empty() {
            return Err("no user: PGUSER says who reads, and PGPASSWORD the password".into());
        }
        let mut c = Config::new();
        c.host(name).port(port).dbname(database).user(&self.user);
        c.application_name("psefo-source").connect_timeout(Duration::from_secs(30));
        if let Some(p) = &self.password {
            c.password(p);
        }
        // only this machine is spoken to without a certificate
        if self.roots.is_none() && matches!(name, "localhost" | "127.0.0.1") {
            return c.ssl_mode(SslMode::Disable).connect(NoTls).map_err(why);
        }
        let mut roots = RootCertStore::empty();
        match &self.roots {
            None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
            Some(file) => {
                for cert in CertificateDer::pem_file_iter(file).map_err(|e| format!("{file}: {e}"))? {
                    roots.add(cert.map_err(|e| format!("{file}: {e}"))?).map_err(|e| format!("{file}: {e}"))?
                }
            }
        }
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let tls = ClientConfig::builder_with_provider(provider.into())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        c.ssl_mode(SslMode::Require).connect(MakeRustlsConnect::new(tls)).map_err(why)
    }
}

impl Reader for Postgres {
    fn read(&self, address: &str, sql: Option<&str>) -> Result<Answer, String> {
        let (server, name, port, database) = place(address)?;
        let sql = sql.ok_or("a source of kind postgres has a query: its dataset has sql")?;
        if !self.hosts.contains(&server) {
            return Err(format!("the server {server} is not allowed: --host {server}"));
        }
        let mut client = self.connect(name, port, database)?;
        let mut t = client.build_transaction().read_only(true).start().map_err(why)?;
        t.batch_execute("set local statement_timeout = '120s'; set local datestyle = 'ISO'").map_err(why)?;
        // inside a select only a select fits, and a prepared text is one statement
        let inner = sql.trim_end().trim_end_matches(';');
        let columns = t.prepare(&format!("select * from (\n{inner}\n) q")).map_err(why)?;
        let columns: Vec<(String, Type)> = columns.columns().iter().map(|c| (c.name().to_owned(), c.type_().clone())).collect();
        columns.iter().try_for_each(|(n, k)| known(n, k))?;
        let texts: Vec<String> = columns.iter().map(|(n, _)| format!("q.\"{}\"::text", n.replace('"', "\"\""))).collect();
        let whole = format!("select {} from (\n{inner}\n) q limit {}", texts.join(", "), self.max_rows.saturating_add(1));
        let (mut rows, mut bytes) = (vec![], 0);
        let mut found = t.query_raw(&whole, std::iter::empty::<&str>()).map_err(why)?;
        while let Some(r) = found.next().map_err(why)? {
            let mut row = Row::new();
            for (i, (name, kind)) in columns.iter().enumerate() {
                let text: Option<&str> = r.try_get(i).map_err(why)?;
                bytes += text.map_or(0, |t| t.len() as u64);
                row.insert(name.clone(), cell(name, kind, text)?);
            }
            rows.push(row);
            if rows.len() > self.max_rows {
                return Err(format!("the query gives more than {} rows: group or filter in the query", self.max_rows));
            }
            if bytes > self.max_bytes {
                return Err(format!("the query gives more than {} bytes: name fewer columns, or filter", self.max_bytes));
            }
        }
        Ok(Answer { print: prints::rows(&rows), rows, bytes })
    }
}
