# `psefo-bigquery`

Brings rows of BigQuery to [`psefo`](https://crates.io/crates/psefo). The verifier opens no connection; this crate reads the
`source` blocks of kind `bigquery`, runs their queries and brings the rows.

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
psefo-bigquery check   book.psefo --project my-project --allow data   # the verdict of every claim
psefo-bigquery compare book.psefo --project my-project               # what changed in the source since the text
psefo-bigquery mcp --project my-project --allow data                 # for agents: the tools query and check
```

## For an agent

1. `query` runs a `SELECT` and returns the rows and their `rows_sha256`.
2. The agent writes what it wants to state as `.psefo`, in a dataset with that `rows_sha256`.
3. `check` verifies it over the rows the server kept. They do not pass through the agent again, so it cannot change them.

A check proves that a sentence follows from the rows. It does not prove that the query was the right one.

## Limits

- Only a `SELECT` runs, after a dry run that says what it reads. `--allow` names the datasets; give the credential read access
  to these alone too.
- `--max-bytes` (1 GB) and `--max-rows` (100 000) refuse the rest.
- Timestamps, lists and structures are refused: the query converts them, so that their text does not depend on who reads it.
- `rows_sha256` says that rows changed; it does not bring the old ones back. Keep them in a file, or in a table that nobody
  writes to.
