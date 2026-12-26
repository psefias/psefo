use psefo::book;
use psefo_source::bigquery::{BigQuery, Google, Limits};
use psefo_source::pg::Postgres;
use psefo_source::web::{Https, Web};
use psefo_source::{Reader, Readers, check, compare, fetch, mcp::Server};
use serde_json::json;
use std::collections::HashMap;
use std::process::ExitCode;

const HELP: &str = "psefo-source: rows for Psefo claims, from where they are kept

  psefo-source check FILE...      the verdict of every claim, over the rows read now
  psefo-source compare FILE...    the declared print of each dataset beside the one its source gives now
  psefo-source fetch FILE...      the rows, one JSON object a line, for `psefo check FILE... --rows -`
  psefo-source draft ADDRESS      a .psefo drafted from a CSV or JSON file of the web, with a ? where a person writes
  psefo-source mcp                an MCP server with the tools query and check

  --max-bytes N       refuse a source that reads more (1000000000; a file of the web, 100000000 at most)
  --max-rows N        refuse a source that gives more (100000)

kind bigquery
  --project NAME      the project that pays; or GOOGLE_CLOUD_PROJECT
  --allow DATASET     a dataset that may be read, as data or project.data; may be repeated
  The credential is GOOGLE_ACCESS_TOKEN or the service account of the machine.

kind web              a CSV or JSON file at an https address
  --host NAME         a host that may be read, as api.bcb.gov.br; may be repeated. Without it, none is
  --max-pages N       refuse a list in more pages than this, all of which are read (100)

kind postgres         a query in a database at server/database, or server:port/database
  --host NAME         a server that may be read, with its port when the address has it
  Who reads is PGUSER and PGPASSWORD. PGSSLROOTCERT is a file of certificates to trust in place of the public ones.

Exit code: 0 all true and the same, 1 something is not, 2 the text or the data cannot be read.";

fn run(args: &[String]) -> Result<bool, String> {
    let command = args.first().map(String::as_str).unwrap_or_default();
    let (mut project, mut allowed, mut hosts, mut max_bytes, mut max_rows, mut max_pages, mut files) =
        (std::env::var("GOOGLE_CLOUD_PROJECT").ok(), vec![], vec![], 1_000_000_000, 100_000, 100, vec![]);
    let mut rest = args.iter().skip(1);
    while let Some(a) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--project" => project = Some(value()?),
            "--allow" => allowed.push(value()?),
            "--host" => hosts.push(value()?.to_ascii_lowercase()),
            "--max-bytes" => max_bytes = value()?.parse().map_err(|_| "--max-bytes is a whole number")?,
            "--max-rows" => max_rows = value()?.parse().map_err(|_| "--max-rows is a whole number")?,
            "--max-pages" => max_pages = value()?.parse().map_err(|_| "--max-pages is a whole number")?,
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            address if command == "draft" => files.push((address.to_owned(), String::new())),
            f => files.push((f.to_owned(), std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?)),
        }
    }
    if !["check", "compare", "fetch", "draft", "mcp"].contains(&command) || (command != "mcp" && files.is_empty()) {
        return Err(HELP.into());
    }
    let limits = Limits { project: project.unwrap_or_default(), allowed, max_bytes, max_rows };
    let var = |n| std::env::var(n).ok().filter(|v| !v.is_empty());
    let (user, password, roots) = (var("PGUSER").unwrap_or_default(), var("PGPASSWORD"), var("PGSSLROOTCERT"));
    let postgres = Postgres { user, password, roots, hosts: hosts.clone(), max_bytes, max_rows };
    let readers: Readers = [
        ("bigquery", Box::new(BigQuery { api: Google::default(), limits }) as Box<dyn Reader>),
        ("postgres", Box::new(postgres)),
        ("web", Box::new(Web { get: Https::default(), hosts, max_bytes, max_rows, max_pages })),
    ]
    .into();
    match command {
        "mcp" => Server::new(readers)
            .serve(std::io::stdin().lock(), std::io::stdout().lock())
            .map(|()| true)
            .map_err(|e| e.to_string()),
        "check" => {
            let out = check(&readers, files, &HashMap::new())?;
            println!("{out:#}");
            Ok(out["ok"] == true)
        }
        "draft" => {
            for (address, _) in files {
                print!("{}", readers["web"].draft(&address)?.text)
            }
            Ok(true)
        }
        "compare" => {
            let out = compare(&readers, &book::book(files, None, true)?)?;
            println!("{out:#}");
            Ok(out.as_object().is_some_and(|o| o.values().all(|d| d["same"] == true)))
        }
        _ => {
            let b = book::book(files, None, true)?;
            for (dataset, rows) in fetch(&readers, &b, &HashMap::new())?.0 {
                for row in rows {
                    println!("{}", json!({ "dataset": dataset, "row": row }))
                }
            }
            Ok(true)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version") {
        println!("psefo-source {}", env!("CARGO_PKG_VERSION"));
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
