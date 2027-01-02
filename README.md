<p align="center">
  <img src="assets/logo.png" alt="Psefo" width="240" />
</p>

<p align="center">
  <strong>A total declarative claims language and Level-3 exact-rational Rust compiler.</strong><br/>
  Write what a sentence states; Psefo verifies it against frozen tabular snapshots and answers <code>true</code>, <code>false</code>, or <code>unproven</code>.
</p>

<p align="center">
  <a href="https://psefo.psefia.com/"><img src="https://img.shields.io/badge/docs-psefo.psefia.com-1f3f8f?style=flat-square" alt="Documentation" /></a>
  <a href="https://crates.io/crates/psefo"><img src="https://img.shields.io/crates/v/psefo?style=flat-square&color=d9a74e" alt="crates.io" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-111111?style=flat-square" alt="Apache-2.0" /></a>
  <img src="https://img.shields.io/badge/conformance-193%2F193%20%2B%2042%2F42-111111?style=flat-square" alt="Conformance" />
</p>

---

## Install

```bash
cargo install psefo
```

One program: the compiler, the readers of outside sources, the signed ledger, the neural layers, and the MCP and LSP servers.

Precompiled Linux, macOS, and Windows binaries with `SHA256SUMS.txt` are published on [GitHub Releases](https://github.com/psefias/psefo/releases).

## Minimal Example

```psefo
claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
```

A question is a claim with a `?` in the place of what is not known. The answer is a claim already proved:

```psefo
ask first
  ? is 1st highest
  of 4 cities
  by reading
```

```bash
cd examples/library
psefo check    book.psefo chapter.psefo --data data
psefo check    book.psefo chapter.psefo --source official=data --source audit=data_alt --json
psefo ask      book.psefo questions.psefo --data data
psefo tables   book.psefo chapter.psefo --data data
psefo figures  book.psefo chapter.psefo --data data
psefo dossiers book.psefo chapter.psefo --data data
psefo record   book.psefo chapter.psefo --data data
psefo recheck  book.psefo chapter.psefo --data data
psefo refresh  book.psefo chapter.psefo --data data --new rows --database lake@2026-12-31
psefo missing  book.psefo chapter.psefo --into en
psefo merge    book.psefo chapter.psefo --data data --answer en.json --write
```

A whole book, and all of them:

```bash
psefo build books/mine --strict   # every error at once, and nothing stated with nothing behind it
psefo world books                 # every book as one context
psefo trust book.psefo            # what it takes on trust
psefo add library.acts            # brings a package to packages/, and its print to psefo.lock
psefo packages 11.445             # the import of what has this number
psefo packages find laws brazil   # the published packages that have these words
psefo update                      # the newest version of each that breaks nothing
psefo narration video.psefo pt    # what to record, with each acronym as it is spoken
```

What somebody said is a `quote` over an archived text, and an idea is `concluded` from other statements: each falls with what it stands on. A `rule` is a step written once, and the program checks each conclusion that takes it. See [Proofs, Speech & Conclusions](https://psefo.psefia.com/docs.html#proofs), with what the program does not prove.

## Documentation & Interactive Tools

All full documentation, interactive verifiers, and the scientific paper are maintained in one place at **[psefo.psefia.com](https://psefo.psefia.com/)**:

| Topic | Direct Link |
|---|---|
| **Full Documentation Portal** | [psefo.psefia.com/docs.html](https://psefo.psefia.com/docs.html) |
| **Live Browser Compiler (WASM)** | [psefo.psefia.com](https://psefo.psefia.com/) |
| **Normative Standard (RFC 2119)** | [psefo.psefia.com/docs.html#standard](https://psefo.psefia.com/docs.html#standard) |
| **Language Reference &amp; Statements** | [psefo.psefia.com/docs.html#statements](https://psefo.psefia.com/docs.html#statements) |
| **Proofs, Speech &amp; Conclusions** | [psefo.psefia.com/docs.html#proofs](https://psefo.psefia.com/docs.html#proofs) |
| **47 Diagnostic Codes (`E001`–`E701`)** | [psefo.psefia.com/docs.html#diagnostics](https://psefo.psefia.com/docs.html#diagnostics) |
| **Formal Grammar (EBNF)** | [psefo.psefia.com/docs.html#grammar](https://psefo.psefia.com/docs.html#grammar) |
| **JSON Schemas &amp; Live Validator** | [psefo.psefia.com/schema-check.html](https://psefo.psefia.com/schema-check.html) |
| **Offline Claim Receipt Verifier (WASM)** | [psefo.psefia.com/schema-check.html?schema=receipt](https://psefo.psefia.com/schema-check.html?schema=receipt) |
| **Interactive Architecture Walkthrough** | [psefo.psefia.com/architecture.html](https://psefo.psefia.com/architecture.html) |
| **CLI, MCP (14 Tools) &amp; LSP Reference** | [psefo.psefia.com/docs.html#cli](https://psefo.psefia.com/docs.html#cli) |
| **Sources &amp; Drafts** | [psefo.psefia.com/docs.html#source](https://psefo.psefia.com/docs.html#source) |
| **Neuro-Symbolic RLVR (`psefo neural`)** | [psefo.psefia.com/docs.html#neural](https://psefo.psefia.com/docs.html#neural) |
| **Claim Transparency Ledger (`psefo ledger`)** | [psefo.psefia.com/docs.html#ledger](https://psefo.psefia.com/docs.html#ledger) |
| **Research Paper (PDF)** | [psefo.psefia.com/paper/psefo-arxiv.pdf](https://psefo.psefia.com/paper/psefo-arxiv.pdf) |

## What Is in It

| Command | In Rust | Role |
|---|---|---|
| `psefo check`, `ask`, `record`, `recheck`, `tree`, `fmt`, `show`, `help`, … | `psefo` | Level-3 compiler, exact-rational + `AffineRat` kernel, `join` projection, Belnap $\mathcal{FOUR}$ `--source` |
| `psefo build`, `world`, `coverage`, `why`, `trust` | `psefo::trust`, `psefo::reason` | What a book proves, and what it takes on trust |
| `psefo draft`, `compare`, `fetch`, `check --host` | `psefo::source` | Rows from BigQuery, PostgreSQL and CSV or JSON files of the web, only from the hosts you name ([docs/source.md](docs/source.md)) |
| `psefo ledger` | `psefo::ledger` | RFC 6962 Merkle + Ed25519 + hybrid PQC ledger, offline receipts, PROV-DM/C2PA/Sigstore export ([docs/ledger.md](docs/ledger.md)) |
| `psefo neural` | `psefo::neural` | Claim detector (L1), RLVR reward (L2), alignment (L3) ([docs/neural.md](docs/neural.md)) |
| `psefo mcp`, `psefo lsp` | | For agents and for editors |

`ledger` and `neural` are built directly into `psefo` (no separate crates). `source` and `parquet` are native-only features enabled by default: `default-features = false` leaves the offline compiler, ledger, and neural layers portable to `wasm32`.
The core reads no file and no network: it takes rows by two traits, `Rows` and `Frozen`, and a test keeps it so (`tests/architecture.rs`). `second/verify.py` is a second verifier with no code of the engine.
`wasm/` compiles the same crate for the browser and Node.js.

## Development

```bash
cargo test --workspace --all-features
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under the [Apache License, Version 2.0](LICENSE) — see [NOTICE](NOTICE).
