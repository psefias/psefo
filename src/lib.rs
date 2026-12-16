//! Psefo: a claim is what a sentence states, as data, checked against frozen rows. Text → tree → rules → verdict.
//! The language is defined by spec and conformance (grammar, spec, cases.json); this crate reads no file and no network.
pub mod book;
pub mod eval;
pub mod format;
pub mod lexer;
pub mod model;
pub mod parse;
pub mod prints;
pub mod rounding;
pub mod rows;
pub mod rules;
pub mod value;

pub use eval::{Evaluation, Evaluator, Verdict};
pub use format::format;
pub use lexer::Problem;
pub use model::{Claim, Document, Entry, Vocabulary};
pub use parse::{Parsed, parse, parse_without_rows};
pub use rows::{MemoryRows, Row, Rows};
