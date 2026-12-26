//! Pure-Rust neuro-symbolic layers around the deterministic Psefo verification engine.
//!
//! - `nn`: zero-dependency pure-Rust trainable neural network engine (sparse hashed n-gram MLP + Adam).
//! - `detector`: Layer 1 — multilingual claim-span detector and trainable neural classifier.
//! - `reward` & `formalizer`: Layer 2 — in-process RLVR reward oracle and closed-loop autoformalizer.
//! - `alignment` & `dataset`: Layer 3 — canonical reading, hard-negative synthesis, alignment checker, and dataset exporter.
pub mod alignment;
pub mod bench;
#[cfg(not(target_arch = "wasm32"))]
pub mod cli;
pub mod dataset;
pub mod detector;
pub mod formalizer;
pub mod nn;
pub mod reward;
