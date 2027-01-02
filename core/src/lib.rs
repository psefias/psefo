//! What decides in Psefo: a claim and the frozen rows in, a verdict out.
//!
//! Nothing here reads a text, a file or the network, and nothing here knows a book, a table, a figure or a video: these are
//! of the crate `psefo`, which gives claims to this one. So a mistake in them does not make a false claim true.
pub mod day;
pub mod eval;
/// Joins of one table to another.
pub mod join;
pub mod model;
pub mod order;
/// Names that many texts share.
pub mod pack;
pub mod prints;
pub mod recheck;
pub mod rounding;
pub mod rows;
/// What a claim is refused by, before anything is computed.
pub mod rules;
/// A key that is a thing.
pub mod series;
pub mod typed;
pub mod value;

pub use eval::{Evaluation, Evaluator, Verdict};
pub use model::{Claim, Entry, Vocabulary};
pub use rows::{MemoryRows, MemoryStore, Row, Rows};
