# Changelog

All notable changes to `psefo` will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-16

### Added
- Initial release of the Psefo/1 Open Standard (`spec/STANDARD.md`, `spec/language.md`, `spec/grammar.ebnf`), JSON Schemas (`spec/psefo-1.schema.json`, `spec/psefo-check-1.schema.json`), and conformance suite (`conformance/cases.json`, `conformance/recheck.json`).
- Rust library (`psefo`) and single-binary CLI (`psefo check`, `record`, `tree`, `sql`, `fmt`, `schema`) plus built-in stdio Model Context Protocol server (`psefo mcp`).
- Support for series measures (`during each <column>`), differences between two amounts (`more_than`), calendar-validated dates (`unit "date"`, cited dates, and localized printing for `pt`, `en`, `es`, `fr`, `de`), gaps, queried tables, preludes, database version pinning, and cryptographic prints (`claim`, `measures`, `data`, `text`).
- WebAssembly bindings (`wasm/`) exposing `tree`, `check`, `put`, `day`, `schema`, and `codes`.
- Pure-Rust neuro-symbolic workspace crate (`neural/` — `psefo-neural`) implementing all 3 layers (claim detector, in-process RLVR oracle + closed-loop autoformalizer, semantic alignment checker + hard-negative generator + corpus dataset exporter) with a zero-dependency trainable pure-Rust MLP/Adam engine.
- Neuro-symbolic architecture analysis (`docs/neural-architecture.md`) and project emblem (`assets/logo.png`).
