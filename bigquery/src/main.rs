use psefo::book;
use psefo_bigquery::{Google, Limits, check, compare, fetch, mcp::Server};
use serde_json::json;
use std::collections::HashMap;
use std::process::ExitCode;

const HELP: &str = "psefo-bigquery: rows of BigQuery for Psefo claims

  psefo-bigquery check FILE...      the verdict of every claim, over the rows read now
  psefo-bigquery compare FILE...    the declared print of each dataset beside the one its source gives now
  psefo-bigquery fetch FILE...      the rows, one JSON object a line, for `psefo check FILE... --rows -`
  psefo-bigquery mcp                an MCP server with the tools query and check

  --project NAME      the project that pays; or GOOGLE_CLOUD_PROJECT
  --allow DATASET     a dataset that may be read, as data or project.data; may be repeated
  --max-bytes N       refuse a query that reads more (1000000000)
  --max-rows N        refuse a query that gives more (100000)

The credential is GOOGLE_ACCESS_TOKEN or the service account of the machine. Exit code: 0 all true and the same, 1 something
is not, 2 the text or the data cannot be read.";

fn run(args: &[String]) -> Result<bool, String> {
    let command = args.first().map(String::as_str).unwrap_or_default();
    let (mut project, mut allowed, mut max_bytes, mut max_rows, mut files) =
        (std::env::var("GOOGLE_CLOUD_PROJECT").ok(), vec![], 1_000_000_000, 100_000, vec![]);
    let mut rest = args.iter().skip(1);
    while let Some(a) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--project" => project = Some(value()?),
            "--allow" => allowed.push(value()?),
            "--max-bytes" => max_bytes = value()?.parse().map_err(|_| "--max-bytes is a whole number")?,
            "--max-rows" => max_rows = value()?.parse().map_err(|_| "--max-rows is a whole number")?,
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            f => files.push((f.to_owned(), std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?)),
        }
    }
    if !["check", "compare", "fetch", "mcp"].contains(&command) || (command != "mcp" && files.is_empty()) {
        return Err(HELP.into());
    }
    let project = project.filter(|p| !p.is_empty()).ok_or("--project says which project pays for the queries")?;
    let (google, limits) = (Google::default(), Limits { project, allowed, max_bytes, max_rows });
    match command {
        "mcp" => Server::new(&google, limits)
            .serve(std::io::stdin().lock(), std::io::stdout().lock())
            .map(|()| true)
            .map_err(|e| e.to_string()),
        "check" => {
            let out = check(&google, &limits, files, &HashMap::new())?;
            println!("{out:#}");
            Ok(out["ok"] == true)
        }
        "compare" => {
            let out = compare(&google, &limits, &book::book(files, None, true)?)?;
            println!("{out:#}");
            Ok(out.as_object().is_some_and(|o| o.values().all(|d| d["same"] == true)))
        }
        _ => {
            let b = book::book(files, None, true)?;
            for (dataset, rows) in fetch(&google, &limits, &b, &HashMap::new())?.0 {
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
        println!("psefo-bigquery {}", env!("CARGO_PKG_VERSION"));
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
