//! Psefo: a claim is what a sentence states, as data, checked against frozen rows. Text → tree → rules → verdict.
//! The language is defined by spec and conformance (grammar, spec, cases.json); what checks reads no file and no network.
//!
//! The signed transparency ledger (`ledger`) and neuro-symbolic RLVR layers (`neural`) are built directly into the crate.
//! Native-only features `source` (BigQuery/PostgreSQL/HTTP allowlist readers) and `parquet` (Zstd Parquet storage with
//! column pruning) are enabled by default; `default-features = false` leaves the pure offline compiler, ledger, and neural
//! layers portable to `wasm32`.
pub use psefo_core::{eval, recheck, rounding, rows, typed, value};

pub mod ask;
pub mod book;
mod bound;
pub mod catalogue;
pub mod codes;
pub mod day;
/// What the people who make a book keep of it, and no reader sees.
pub mod desk;
pub mod format;
/// The human languages a text is written in, one file each.
pub mod language;
/// An append-only record of what was checked, signed, with receipts that a reader verifies alone.
pub mod ledger;
pub mod lexer;
pub mod model;
pub mod multi;
/// What finds claims in prose and scores what a model writes. It never gives a verdict.
pub mod neural;
/// What many texts share, for a text to import by name.
pub mod pack;
/// Columnar frozen datasets in Apache Parquet (Zstd compression, `psefo:*` footer metadata, and column pruning).
#[cfg(all(feature = "parquet", not(target_arch = "wasm32")))]
pub mod parquet;
pub mod parse;
pub mod prints;
/// What the tables, dossiers and figures of a book show.
pub mod read;
pub mod reason;
/// New rows brought into a book: what changed, what is computed from them, and the statements that moved.
pub mod refresh;
/// Which version of each package a book has.
pub mod resolve;
pub mod rules;
#[cfg(feature = "schema")]
pub mod schema;
pub mod size;
pub mod slot;
/// Rows from where they are kept: BigQuery, PostgreSQL, or a file of the web. The only part that opens a connection.
#[cfg(all(feature = "source", not(target_arch = "wasm32")))]
pub mod source;
/// How the words of a video are spoken.
pub mod speech;
pub mod strong;
mod thing;
/// What a book does not say yet in another language, and the answers of a translator put in their places.
pub mod translate;
/// What a book proves and what it takes on trust.
pub mod trust;
/// What is not wrong and somebody has to look at, by kind, and the short answer of a check.
pub mod warning;

pub use eval::{Evaluation, Evaluator, Verdict};
pub use format::format;
pub use lexer::Problem;
pub use model::{Claim, Document, Entry, Vocabulary};
pub use parse::{Parsed, parse, parse_without_rows};
pub use rows::{MemoryRows, MemoryStore, Row, Rows};

/// The JSON Schema of the tree (`psefo tree`), made from the types of this crate.
pub const SCHEMA: &str = include_str!("../spec/psefo-1.schema.json");

/// The JSON Schema of evaluation results (`psefo check --json`), made from the types of this crate.
pub const CHECK_SCHEMA: &str = include_str!("../spec/psefo-check-1.schema.json");

/// The normative Psefo/1 Standard document.
pub const STANDARD: &str = include_str!("../docs/spec/STANDARD.md");

/// The language semantics specification.
pub const LANGUAGE: &str = include_str!("../docs/spec/language.md");

/// The formal EBNF grammar.
pub const GRAMMAR: &str = include_str!("../spec/grammar.ebnf");
