//! Psefo: a claim is what a sentence states, as data, checked against frozen rows. Text → tree → rules → verdict.
//! The language is defined by spec and conformance (grammar, spec, cases.json); this crate reads no file and no network.
pub mod book;
pub mod codes;
pub mod day;
pub mod eval;
pub mod format;
pub mod lexer;
pub mod model;
pub mod multi;
pub mod parse;
pub mod prints;
pub mod recheck;
pub mod rounding;
pub mod rows;
pub mod rules;
#[cfg(feature = "schema")]
pub mod schema;
pub mod slot;
pub mod strong;
pub mod value;

pub use eval::{Evaluation, Evaluator, Verdict};
pub use format::format;
pub use lexer::Problem;
pub use model::{Claim, Document, Entry, Vocabulary};
pub use parse::{Parsed, parse, parse_without_rows};
pub use rows::{MemoryRows, Row, Rows};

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
