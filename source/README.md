# `psefo-source`

Brings rows to [`psefo`](https://crates.io/crates/psefo) from where they are kept. The verifier opens no connection; this crate
reads the `source` blocks and brings the rows of the kinds it knows.

| `kind` | Reads | Who allows it |
|---|---|---|
| `bigquery` | a query, or a whole table | `--project`, `--allow` |
| `web` | a CSV or JSON file at an https address | `--host` |

## BigQuery

```psefo
source lake
  kind bigquery
  address "project.data.library"

dataset "loans"
  source "City libraries, yearly report"
  from lake
  rows 4
  rows_sha256 "…"
  sql
    select id, city, loans from `{{lake}}` where year = 2026
```

```bash
export GOOGLE_ACCESS_TOKEN="$(gcloud auth print-access-token)"   # or the service account of the machine
psefo-source check   book.psefo --project my-project --allow data   # the verdict of every claim
psefo-source compare book.psefo --project my-project               # what changed in the source since the text
psefo-source mcp --project my-project --allow data                 # for agents: the tools query and check
```

## A file of the web

```psefo
source bank
  kind web
  address "https://api.bcb.gov.br/dados/serie/bcdata.sgs.4390/dados?formato=json&dataInicial=01/01/2025&dataFinal=31/03/2025"

dataset "prices"
  source "Banco Central do Brasil, series 4390"
  from bank
  rows 3
  rows_sha256 "6fd06bec5837fd948e8c5567bfc071b6ba531beb0c1da9ff4c7efe074e0399f2"
```

```bash
psefo-source compare book.psefo --host api.bcb.gov.br   # gives the rows_sha256 to write, and says when it changed
```

- The dataset has no `sql`: all the rows of the file are its rows.
- A file is a list of JSON, JSON one object a line, or CSV with `,`, `;` or a tab. A cell of CSV stays the text it is, and an
  empty one has no value. **A decimal comma is not turned into a point**: ask the server for JSON when it has both.
- Only the hosts of `--host` are opened, over https and on its own port. A redirect is refused, with the address it gives.
- A file that is not UTF-8 is read only when its server says iso-8859-1.

## For an agent

1. `query` runs a `SELECT` (`sql`) or reads a file of the web (`address`) and returns the rows and their `rows_sha256`.
2. The agent writes what it wants to state as `.psefo`, in a dataset with that `rows_sha256`.
3. `check` verifies it over the rows the server kept. They do not pass through the agent again, so it cannot change them.

A check proves that a sentence follows from the rows. It does not prove that the query was the right one.

## Limits

- In BigQuery only a `SELECT` runs, after a dry run that says what it reads. `--allow` names the datasets; give the credential read access
  to these alone too.
- `--max-bytes` (1 GB; 100 MB for a file of the web) and `--max-rows` (100 000) refuse the rest.
- Timestamps, lists and structures are refused: the query converts them, so that their text does not depend on who reads it.
- `rows_sha256` says that rows changed; it does not bring the old ones back. Keep them in a file, or in a table that nobody
  writes to.
