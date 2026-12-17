# Changelog

All notable changes to `psefo` will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-17

### Added
- **Psefo/1 Open Standard (Level 3)** (`spec/STANDARD.md`, `spec/language.md`, `spec/grammar.ebnf`), contract-tested JSON Schemas (`spec/psefo-1.schema.json`, `spec/psefo-check-1.schema.json`), and full conformance suites (`conformance/cases.json` 156/156 passing, `conformance/recheck.json` 42/42 passing).
- **Exact arbitrary-precision rational kernel** (`src/value.rs`, `src/eval.rs`, `tests/exact_arithmetic.rs`): zero-dependency `BigUint`, `Rat`, `Exact`, and `Interval` eliminating IEEE-754 floating-point drift, epsilon tolerances, and rounding errors even at trillion-scale exact cents.
- **Complete Psefo/1 grammar & evaluator**:
  - Series measures (`during each <col>`), movements (`rise`, `fall`, `change in <scalar> from <col> to <col>`, `from the previous <col>`), movement comparisons, inclusive range filters (`cell to cell`), and typed entity literals (`year 2021`).
  - Derived measures (`measure X is A (share_of | / | -) B [over N col]`) with rolling windows and transitive print closure.
  - Kleene three-valued disjunction (`or`) and parenthesized boolean grouping (`(A and B) or (C and D)`), universe qualifiers (`except`, `where`), `bottom N` alongside `top N`, and interval-sound `highest` / `lowest` summaries.
  - Multilingual passages (`psefo`, `section`, `figure`) with prose validation codes `E301`–`E305` and live `import "file.psefo"` resolution.
  - Differences (`more_than`), calendar-validated ISO dates (`unit "date"`, cited dates, localized printing for `pt`, `en`, `es`, `fr`, `de`), gaps, queried tables, preludes, and cryptographic SHA-256 prints (`claim`, `measures`, `data`, `text`).
- **Unified static type checker** (`src/codes.rs`, `src/rules.rs`) with 28 stable diagnostic codes (`E001`–`E501`).
- **Level-3 incremental `recheck` & revision propagation engine** (`src/recheck.rs`, `psefo recheck`) with causal attribution (`claim`, `measures`, `data`, `engine`, `unknown`) and engine-drift detection (`E501`).
- **Single-binary Rust CLI + built-in zero-dependency servers**:
  - CLI: `psefo check`, `record`, `recheck`, `tree`, `sql`, `fmt`, `schema`.
  - Model Context Protocol server (`psefo mcp`, stdio JSON-RPC 2.0).
  - Language Server Protocol server (`psefo lsp`, stdio JSON-RPC 2.0 with live diagnostics, hover, definition, completion, and formatting).
- **Pure-Rust neuro-symbolic workspace crate** (`neural/` — `psefo-neural`) implementing all 3 layers (multilingual claim detector, in-process RLVR reward oracle + closed-loop autoformalizer, semantic alignment checker + hard-negative generator + corpus JSONL exporter) with a zero-dependency pure-Rust MLP/Adam engine.
- **Editorial stone-and-turnstile brand identity** (`assets/logo.png`, `assets/logo-mark.svg`) and neuro-symbolic architecture guide (`docs/neural-architecture.md`).
