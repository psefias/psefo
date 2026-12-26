//! Append-only Cryptographic Claim Transparency Ledger for Psefo (`psefo/1`).
//!
//! Combines RFC 6962 / RFC 9162 domain-separated Merkle trees (`merkle`), Ed25519 signed checkpoints
//! (`signing`), canonical JSON receipt formats (`schema`), and a local append-only store (`store`).
#[cfg(not(target_arch = "wasm32"))]
pub mod cli;
pub mod encoding;
pub mod export;
pub mod merkle;
pub mod schema;
pub mod signing;
pub mod store;
