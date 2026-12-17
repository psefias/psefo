# Changelog

All notable changes to `psefo` will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-16

### Added
- Initial release of the Psefo language specification (`spec/language.md`, `spec/grammar.ebnf`), JSON Schema (`spec/psefo-1.schema.json`), and conformance suite (`conformance/cases.json`, `conformance/recheck.json`).
- Rust library (`psefo`) and CLI (`psefo check`, `record`, `tree`, `sql`, `fmt`) with deterministic three-valued evaluation (`true`, `false`, `unproven`) over frozen JSONL datasets.
- Support for series measures (`during each <column>`), differences between two amounts (`more_than`), calendar-validated dates (`unit "date"`, cited dates, and localized printing for `pt`, `en`, `es`, `fr`, `de`), gaps, queried tables, preludes, database version pinning, and cryptographic prints (`claim`, `measures`, `data`, `text`).
- WebAssembly bindings (`wasm/`) exposing `tree`, `check`, `put`, `day`, `schema`, and `codes`.
