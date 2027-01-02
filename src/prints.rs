//! The prints of the core, and the one of a passage.
use crate::model::Passage;
pub use psefo_core::prints::*;

/// Canonical SHA-256 of the multilingual prose texts inside a `psefo` passage.
pub fn text(passage: &Passage) -> String {
    let v = serde_json::to_value(&passage.texts).unwrap_or_else(|_| serde_json::json!({}));
    print(&v)
}
