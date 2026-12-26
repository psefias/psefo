# Sources: rows from where they are kept

The verifier opens no connection. This part of [`psefo`](https://crates.io/crates/psefo) reads the `source` blocks and brings the
rows of the kinds it knows, from the hosts and datasets that whoever runs it names.

| `kind` | Reads | Who allows it |
|---|---|---|
| `bigquery` | a query, or a whole table | `--project`, `--allow` |
| `postgres` | a query | `--host` |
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
psefo check   book.psefo --project my-project --allow data   # the verdict of every claim
psefo compare book.psefo --project my-project               # what changed in the source since the text
psefo mcp     --project my-project --allow data                            # for agents: the tool psefo_query too
```

## A file of the web

```psefo
source bank
  kind web
  address "https://api.bcb.gov.br/dados/serie/bcdata.sgs.433/dados?formato=json&dataInicial=01/01/2025&dataFinal=31/03/2025"

dataset "prices"
  source "Banco Central do Brasil, series 433, IPCA"
  from bank
  rows 3
  rows_sha256 "2d4d46c400684c5ec768fca0c2a84a9db32e4f3faa5dc2a5af5dba1ca6f9ceb1"
```

```bash
psefo compare book.psefo --host api.bcb.gov.br   # gives the rows_sha256 to write, and says when it changed
```

- Without `sql`, all the rows of the file are the rows of the dataset. With it, some: see below.
- When the list of rows is inside the file, the end of the address says where: `…/deputados?siglaUf=AC&itens=100#/dados`. It is a
  JSON Pointer, and the server does not receive it.
- A column with parts gives a column to each, named between backquotes in a measure: `` value `regiao.nome` ``. A list inside a
  row is refused.
- **A list in pages is read whole.** The next page is the one the server gives (a link `next`, `_links`, `@odata.nextLink`, the
  header `Link`), or the next number of a `pagina`, `page`, `offset` or `startIndex` that the address has. The rows are kept only
  if they close: a total that is not reached, a row that comes in two pages, an empty page or a list that changes meanwhile is
  refused. Begin at the first page.
- **Ask for large pages**, as `itens=100` in the address: `--max-pages` (100) refuses more, at the first page when the server says
  how many there are. A server that does not say there is another page is caught only by `rows` and by who writes them.
- A file is a list of JSON, JSON one object a line, or CSV with `,`, `;` or a tab. A cell of CSV stays the text it is, and an
  empty one has no value. **A decimal comma is not turned into a point**: ask the server for JSON when it has both.
- Only the hosts of `--host` are opened, over https and on its own port. A redirect is refused, with the address it gives.
- A file that is not UTF-8 is read as ISO-8859-1, unless its server says another alphabet or it has a byte that one does not use.

### A draft from any address

```bash
psefo draft "https://api.bcb.gov.br/dados/serie/bcdata.sgs.433/dados?formato=json" --host api.bcb.gov.br > ipca.psefo
```

The draft finds the list of rows inside the file and writes the `source`, the `dataset` with its print, who the rows are about
(`universe`), their time (`during each`), what is measured, and claims of the highest and the lowest, which are checked before
the draft is given. It says in comments what it left out and why: lists, links, data of people, codes, flags of yes or no, and
what is the same in every row, as the hour a file was made.

**A person writes each `?`**, a unit and a period, and the text is refused until then: open data rarely says them. A person also
reads what the draft chose: it goes by the names and the values of the columns, and may be wrong.

Not drafted: a page of HTML, XML, a list that does not come whole, and rows that no column names, alone or with a time; the draft of these last
says which two columns do.

### A file inside a zip, and the columns that are asked

```psefo
source seats_2022
  kind web
  address "https://cdn.tse.jus.br/estatistica/sead/odsele/consulta_vagas/consulta_vagas_2022.zip#consulta_vagas_2022_BRASIL.csv"

dataset "seats"
  source "TSE, seats of 2022"
  from seats_2022
  rows 27
  rows_sha256 "…"
  sql
    select SG_UF as uf, NM_UE as state, QT_VAGA as seats
    from {{seats_2022}}
    where DS_CARGO = 'Deputado Federal'
```

- The end of the address is the name of the file in the zip. Without it, the refusal lists the names. `--max-bytes` holds for the
  open file too.
- Over a file, `sql` knows only this: columns, `as`, and `where` with `=` and `and`. There is no sum and no order: what is
  counted or compared is said by a claim.
- **Ask only the columns you need.** Many files carry the hour they were made, and with it `rows_sha256` changes every day while
  no fact does. Others carry data of people, such as the CPF of a candidate, that no book needs to keep.

Read in December 2026, each with its address: Banco Central (SGS and PTAX), IBGE (SIDRA and localities), Câmara dos Deputados,
Tesouro Nacional (Siconfi), TSE, Ipeadata, INPE, BrasilAPI, World Bank and Our World in Data. Not read: the list of the Senado,
which has lists inside its rows.

## PostgreSQL

```psefo
source base
  kind postgres
  address "db.example.org/library"

dataset "loans"
  source "City libraries, yearly report"
  from base
  rows 4
  rows_sha256 "…"
  sql
    select id, city, loans from yearly where year = 2026
```

```bash
export PGUSER=reader PGPASSWORD=…          # never in the .psefo
psefo check book.psefo --host db.example.org
```

- The address is `server/database`, or `server:port/database`; then `--host` has the port too.
- The query runs inside a `select`, in a read-only transaction that ends in two minutes. Give the user read access to the
  tables of the book and to nothing else: a function of the database still does what its owner allows.
- The connection is under TLS with a certificate that is checked. `PGSSLROOTCERT` is the file of certificates of a database
  whose authority is not public. Only `localhost` is spoken to without one.

## For an agent

`psefo mcp --host NAME` (or `--allow DATASET`) has the tools of `psefo mcp`, and `psefo_query`.

1. `psefo_query` runs a `SELECT` (`sql`) reads a file of the web (`address`, with `sql` over `{{source}}` to choose) or queries PostgreSQL (both) and returns the rows and their `rows_sha256`.
2. The agent writes what it wants to state as `.psefo`, in a dataset with that `rows_sha256`.
3. `psefo_check`, called without data, verifies it over the rows the server kept. They do not pass through the agent again, so it cannot change them.

A check proves that a sentence follows from the rows. It does not prove that the query was the right one.

## Limits

- Every command with `--data` reads the sources with `--host` or `--allow`: `check`, `record`, `recheck`, `tables`, `figures`, `dossiers`.
- In BigQuery only a `SELECT` runs, after a dry run that says what it reads. `--allow` names the datasets; give the credential read access
  to these alone too.
- `--max-bytes` (1 GB; 100 MB for a file of the web, with all its pages) and `--max-rows` (100 000) refuse the rest.
- Timestamps, lists and structures are refused: the query converts them, so that their text does not depend on who reads it.
- `rows_sha256` says that rows changed; it does not bring the old ones back. Keep them in a file, or in a table that nobody
  writes to.
