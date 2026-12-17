<p align="center">
  <img src="assets/logo.png" alt="Psefo" width="260" />
</p>

<p align="center">
  <strong>A deterministic, verifiable claims language and Level-3 Rust compiler.</strong><br/>
  Write what a sentence states; Psefo checks it against frozen tabular data and answers <code>true</code>, <code>false</code>, or <code>unproven</code>.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-111111?style=flat-square" alt="Apache-2.0 License" /></a>
  <a href="spec/STANDARD.md"><img src="https://img.shields.io/badge/standard-psefo%2F1%20Level%203-d9a74e?style=flat-square" alt="Psefo/1 Level 3 Standard" /></a>
  <a href="conformance/cases.json"><img src="https://img.shields.io/badge/conformance-156%2F156%20%2B%2042%2F42-111111?style=flat-square" alt="Conformance 156/156 + 42/42" /></a>
  <img src="https://img.shields.io/badge/stack-100%25%20Rust%20%7C%20WASM-111111?style=flat-square" alt="100% Rust" />
</p>

---

## Why Psefo?

Data-driven articles, books, reports, and LLM outputs routinely fail in silent ways: premature rounding, undeclared ties, mismatched denominators, missing rows treated as zero, or prose numbers that drift out of sync when data are revised.

**Psefo** turns every factual sentence into a compact, human-readable, machine-checked claim evaluated over frozen JSONL snapshots:

> *In Beta, 62.0% of the people borrowed a book in 2026, the highest share of the four cities.*

```psefo
claim beta.share
  reading of "Beta" in cities
  is 62.0%

claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
```

If the prose had named Alfa instead of Beta, Psefo returns a structured counterexample—never a bare "no":

```text
false    beta.first: position 2 of 4, Alfa with 50
           before it: Beta (62)
```

If a claim omits required context (*highest of which set?*, *percentage of what base?*, *simple or weighted mean?*, *which year of a series?*, *was this column pre-rounded?*), the static type checker refuses it with a stable diagnostic code (`E001`–`E501`) **before reading a single row**.

---

## Guarantees

| Property | How Psefo enforces it |
|---|---|
| **Deterministic & Total** | No loops, recursion, user functions, wall-clock reads, randomness, SQL execution, or network calls. Every check terminates and returns the exact same verdict across platforms. |
| **Exact + Interval Arithmetic** | Arithmetic uses exact values; rounding (half away from zero) happens once at comparison time. Pre-rounded columns (`rounded N`) and missing rows propagate sound intervals—if a bound falls inside uncertainty, the verdict is `unproven`. |
| **Kleene Three-Valued Logic** | `false` dominates `unproven` in `and`; `true` dominates `unproven` in `or`. Missing rows, `null`, and zero denominators are never silently coerced to zero unless explicitly declared (`absent is 0 because "…"`). |
| **Cryptographic Provenance** | Four canonical SHA-256 prints (`claim`, `measures`, `data`, `text`) detect staleness, attribute exact causes on `recheck`, catch engine drift (`E501`), and compute which passages/languages need revision. |
| **Canonical Round-Trip** | `parse(format(parse(doc))) == parse(doc)` is a tested normative invariant; `.psefo` text and `psefo/1` JSON AST are lossless dual notations. |

---

## Compiler & Workspace Architecture

```text
  .psefo source
       │
       ▼
  ┌──────────┐   ┌──────────┐   ┌────────────────┐   ┌────────────────────┐
  │  Lexer   │──▶│  Parser  │──▶│ Canonical AST  │──▶│ Static Type Checker│
  │ off-side │   │  LL(1/2) │   │ psefo/1 schema │   │    E001 – E501     │
  └──────────┘   └──────────┘   └───────┬────────┘   └─────────┬──────────┘
                                        │                      │
                          ┌─────────────┴─────────────┐        ▼
                          ▼                           ▼   ┌────────────────┐
                 ┌─────────────────┐       ┌────────────┐ │   Evaluator    │
                 │ Canonical Fmt   │       │  4 Prints  │ │ Interval/Kleene│
                 │  (round-trip)   │       │  SHA-256   │ └───────┬────────┘
                 └─────────────────┘       └─────┬──────┘         │
                                                 └────────┬───────┘
                                                          ▼
                       ┌────────────────────────────────────────────────────┐
                       │  CLI · MCP Server · LSP Server · WASM · psefo-neural│
                       └────────────────────────────────────────────────────┘
```

| Crate / Component | Purpose |
|---|---|
| `psefo` (root crate & CLI) | Full Level-3 compiler, evaluator, recheck engine, formatter, JSON Schema generator, zero-dependency **MCP** (`psefo mcp`) and **LSP** (`psefo lsp`) servers. |
| `wasm/` (`psefo-wasm`) | WebAssembly bindings (`tree`, `check`, `put`, `day`, `schema`, `codes`) for browsers and Node.js. |
| `neural/` (`psefo-neural`) | **100% pure-Rust, zero-Python** 3-layer neuro-symbolic crate: claim detection (Layer 1), in-process RLVR reward oracle & autoformalizer (Layer 2), and prose↔claim alignment verifier & dataset exporter (Layer 3). |

---

## Quickstart

### Install

```bash
# From crates.io (once published)
cargo install psefo

# Or from a local checkout
cargo install --path .
cargo install --path neural   # optional: pure-Rust psefo-neural CLI
```

### Run on the included example

```bash
cd examples/library

psefo check   book.psefo chapter.psefo --data data     # verify claims (exit 0=true, 1=false/unproven, 2=error)
psefo record  book.psefo chapter.psefo --data data     # write verdicts, UTC timestamp, and SHA-256 prints
psefo recheck book.psefo chapter.psefo --data data     # compare recorded vs fresh verdicts with causal attribution
psefo tree    book.psefo chapter.psefo                 # emit canonical psefo/1 AST JSON (works without --data)
psefo tree    book.psefo chapter.psefo --published     # strip internal author/issue metadata for publication
psefo fmt     chapter.psefo --write                    # format to canonical style
psefo sql     loans book.psefo                         # print frozen dataset SQL with {{PARAMETERS}}
psefo schema  [--check]                                # print psefo/1 AST or check-output JSON Schema
```

---

## Language Tour

### 1. Vocabulary & Derived Measures

```psefo
period y2026
  covers 2026
  name en "2026"

universe cities
  from "city"
  key id
  label name
  size 4
  name en "cities"

measure population
  from "city"
  sum people
  unit "people"
  during y2026
  name en "population"

measure books
  from "city"
  sum books
  unit "books"
  during y2026
  name en "books"

measure books_per_person
  is books / population
  unit "books"
  name en "books per person"
```

### 2. Claims, Quantifiers, Kleene `or`, Exclusions, Summaries, and Movements

```psefo
# Kleene three-valued disjunction + explicit universe exclusion
claim active.cities
  all 3 cities except "Zeta"
  have reading >= 50% or books >= 200

# Summaries: simple mean, weighted_by, median, percentile, highest, lowest, top/bottom N
claim bottom.share
  population of bottom 2 cities by population
  is 17.9% share_of
  population of all cities

# Series movements (units, percent, points, or comparing two movements)
claim recent.drop
  fall in births for region "North"
  from year 2024 to year 2025
  is 9.0%
```

### 3. Multilingual Literary Passages (`psefo`, `section`, `figure`, `import`)

Claims and multilingual prose can live together in one verified passage. The compiler rejects missing spans (`E301`), mismatched paragraph counts (`E302`), typos in spans (`E303` with Damerau-Levenshtein suggestion), unused claims (`E304`), and unbacked loose numbers in prose (`E305`):

```psefo
psefo plateau

  claim drop
    fall in population from year 2024 to year 2025 is 5045

  pt
    # O platô

    Em 2025, {drop} a menos.

  en
    # The plateau

    In 2025, {drop} fewer.
```

---

## Agent & IDE Integration

### Model Context Protocol (`psefo mcp`)

Zero-dependency stdio JSON-RPC 2.0 MCP server built into the `psefo` binary:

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

- **Tools:** `psefo_check`, `psefo_tree`, `psefo_fmt`, `psefo_day`, `psefo_codes`, `psefo_standard`
- **Resources:** `psefo://spec/standard`, `psefo://spec/language`, `psefo://spec/grammar`, `psefo://spec/schema`, `psefo://spec/check-schema`

### Language Server Protocol (`psefo lsp`)

Zero-dependency stdio LSP server built into the same binary for VS Code, Neovim, Zed, and Helix:

- Live lexical, syntactic, and unified static type diagnostics (`E001`–`E501`) on open/change
- Canonical document formatting (`textDocument/formatting`)
- Symbol hover documentation (`textDocument/hover`)
- Go-to-definition (`textDocument/definition`)
- Vocabulary & keyword completion (`textDocument/completion`)

---

## Pure-Rust Neuro-Symbolic Layers (`psefo-neural`)

Psefo keeps its verification kernel 100% symbolic and deterministic, while [`neural/`](neural/) pairs it with three **pure-Rust, zero-Python** neuro-symbolic layers:

- **Layer 1 (`psefo_neural::detector`):** Multilingual claim-span detection (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable sparse-embedding MLP (`psefo-neural train-detector` / `detect`).
- **Layer 2 (`psefo_neural::reward`, `psefo_neural::formalizer`):** Microsecond in-process RLVR verifier reward (`parse + type + eval + canonical`) and closed-loop autoformalizer with pluggable `GenerationBackend` trait.
- **Layer 3 (`psefo_neural::alignment`, `psefo_neural::dataset`):** Canonical reading synthesizer, 5-way semantic-drift hard-negative generator, structural + trainable neural pair alignment checker (`psefo-neural train-align` / `align`), and JSONL dataset exporter (`psefo-neural export`).

See [`docs/neural-architecture.md`](docs/neural-architecture.md) for the architectural rationale.

---

## Library & WebAssembly

### Rust crate

```toml
[dependencies]
psefo = "=0.1.0"
```

```rust
use psefo::{Evaluator, MemoryRows, Vocabulary, parse};
```

The core library performs **no filesystem I/O and no network calls**; callers supply rows via the `Rows` trait.

### WebAssembly (`wasm/`)

```bash
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cargo build --locked --release -p psefo-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/psefo_wasm.wasm --target nodejs --out-dir wasm/pkg
```

---

## Open Standard & Conformance

| Artifact | Path | Description |
|---|---|---|
| Normative Standard | [`spec/STANDARD.md`](spec/STANDARD.md) | RFC-2119 `psefo/1` specification, determinism rules, prints, and conformance levels (Level 1–3) |
| Language Semantics | [`spec/language.md`](spec/language.md) | Exact rules for definitions, claims, intervals, Kleene logic, and recheck |
| Formal Grammar | [`spec/grammar.ebnf`](spec/grammar.ebnf) | EBNF concrete syntax, off-side layout rules, and reserved/contextual keywords |
| AST JSON Schema | [`spec/psefo-1.schema.json`](spec/psefo-1.schema.json) | Draft 2020-12 schema for `psefo tree`, contract-tested against Rust AST types |
| Check JSON Schema | [`spec/psefo-check-1.schema.json`](spec/psefo-check-1.schema.json) | Draft 2020-12 schema for `psefo check --json` evaluation output |
| Core Conformance | [`conformance/cases.json`](conformance/cases.json) | 156 language test vectors (`verdict`, `format`, `refused`) — **156/156 passing** |
| Recheck Conformance | [`conformance/recheck.json`](conformance/recheck.json) | 42 Level-3 vectors (`recheck`, `prints`, `revise`, `E501` drift) — **42/42 passing** |

---

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) for copyright attribution.
