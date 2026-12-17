<p align="center">
  <img src="assets/logo.png" alt="Psefo logo" width="128" height="128" />
</p>

# Psefo

A language for verifiable claims. You write what a sentence states; Psefo checks it against a frozen copy of the data and
answers `true`, `false` or `unproven`.

> In Beta, 62.0% of the people borrowed a book in 2026, the highest share of the four cities.

```
claim beta.share
  reading of "Beta" in cities
  is 62.0%

claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
```

If the sentence had said Alfa, the answer would not be a plain "no":

```
false    beta.first: position 2 of 4, Alfa with 50
           before it: Beta (62)
```

A claim that leaves out what it needs (the highest of which set? a percentage of what? in which year?) is refused before any
data is read.

**Status: 0.1, the syntax can still change.**

## Try it

Install from crates.io (`cargo install psefo`) or from a local checkout:

```
cargo install --path .
cd examples/library
psefo check  book.psefo chapter.psefo --data data     # the verdicts
psefo record book.psefo chapter.psefo --data data     # writes them into the files, with the moment and the sha256 of the rows
psefo tree   book.psefo chapter.psefo                 # everything as JSON, for another program; no data needed
psefo fmt    chapter.psefo                            # the canonical text
psefo schema [--check]                                # print the psefo/1 or check-output JSON Schema
psefo mcp                                             # run the MCP (Model Context Protocol) validation server over stdio
```

`check` ends with 0 when every claim is true, 1 when one is not, and 2 when the text or the data cannot be read, so it
fits a CI.

## What is in a file

| block | says |
|---|---|
| `database`, `dataset` | where the rows come from: the version, the whole query, how many rows and their sha256 |
| `period`, `universe`, `measure`, `term` | the words of the book: of when, of which closed set, by which formula, with which unit |
| `claim` | what one sentence states |
| `cited`, `unchecked` | what no data can prove, and the source or the reason; a cited day can be printed |
| `queried`, `editorial` | a value with a query of its own; a number that is a choice of the text |
| `record` | the answer, when it was given and over which rows. Only the engine writes it |

Psefo runs no query and opens no connection: you freeze the rows as JSON lines, with any database, and keep the query in the
text. When the rows, the claim or a definition change, the old answer is `stale` and is not shown.

## What `true` means

True in this version of these data. Psefo does not prove that the source is right, that the right measure was chosen, or
that the sentence says the same as its claim: a person reads and signs that.

## As a library

```rust
use psefo::{Evaluator, MemoryRows, parse};
```

The library reads no file and no network; the caller brings the rows (`Rows`). `wasm/` builds the same engine for
JavaScript, with `tree`, `check`, `put`, `day`, `schema` and `codes`. `put` writes entries and checks back into the texts.

## Pin a version

Until 1.0 the syntax and the tree can change, so pin an exact crate version or commit, never a moving branch.

Rust (crates.io):

```toml
psefo = "=0.1.0"
```

Or from Git:

```toml
psefo = { git = "https://github.com/psefias/psefo", rev = "<full commit hash>" }
```

JavaScript: there is no package in a registry yet. Build it from that same commit, with the same `wasm-bindgen` as `wasm/Cargo.toml`:

```
git checkout <full commit hash>
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cargo build --locked --release -p psefo-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/psefo_wasm.wasm --target nodejs --out-dir wasm/pkg
```

Keep the hash beside the build. Check `version` in the tree (`psefo/1`): another number is another shape. The conformance
cases live only here: read them from the pinned commit, do not copy them.

## As an MCP server

The same Rust binary includes a zero-dependency stdio [Model Context Protocol (MCP)](https://modelcontextprotocol.io) server (`psefo mcp`) so coding agents and editors can validate claims deterministically without writing custom glue:

```json
{
  "mcpServers": {
    "psefo": {
      "command": "psefo",
      "args": ["mcp"]
    }
  }
}
```

Exposed tools: `psefo_check`, `psefo_tree`, `psefo_fmt`, `psefo_day`, `psefo_codes`, `psefo_standard`.  
Exposed resources: `psefo://spec/standard`, `psefo://spec/language`, `psefo://spec/grammar`, `psefo://spec/schema`, `psefo://spec/check-schema`.

## Pure-Rust Neuro-Symbolic Crate (`psefo-neural`)

The workspace includes [`neural/`](neural/), a **100% pure-Rust, zero-Python** crate (`psefo-neural`) implementing all three layers around the in-process `psefo` engine:

- **Layer 1 (`psefo_neural::detector`):** multilingual claim-span detector (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable pure-Rust neural classifier (`psefo-neural train-detector` / `detect`).
- **Layer 2 (`psefo_neural::reward`, `psefo_neural::formalizer`):** microsecond in-process RLVR reward oracle (`parse + type + eval + canonical`) and closed-loop autoformalizer with pluggable `GenerationBackend` trait.
- **Layer 3 (`psefo_neural::alignment`, `psefo_neural::dataset`):** canonical reading synthesizer, semantic-drift hard-negative generator, structural + trainable pure-Rust neural pair alignment checker (`psefo-neural train-align` / `align`), and JSONL dataset exporter (`psefo-neural export`).

## The standard

- `spec/STANDARD.md`: normative RFC-style specification (`psefo/1`), determinism rules, prints, and conformance levels.
- `spec/language.md`: what each statement means and when it is true.
- `spec/grammar.ebnf`: the concrete syntax.
- `spec/psefo-1.schema.json`: JSON Schema of the `psefo/1` tree, generated from the engine types.
- `spec/psefo-check-1.schema.json`: JSON Schema of `psefo check --json` verdicts, generated from the engine types.
- `conformance/cases.json`: the cases any conforming engine must pass (`cargo test` runs them here).
- `docs/neural-architecture.md`: why the verification kernel remains symbolic and how Psefo pairs with neural networks (autoformalization + RLVR).

Written down but not running yet: the sentences themselves inside `.psefo`, in several languages side by side;
`rise in` and `fall in` between years; measures made of other measures.

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) for copyright attribution.
