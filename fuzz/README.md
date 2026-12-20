# Psefo Fuzzing (`cargo-fuzz` + Deterministic CI Fuzzers)

Psefo provides two complementary fuzzing layers:

1. **Deterministic in-workspace fuzz & property suites** (zero extra dependencies, run on every `cargo test --workspace` and in CI):
   - `tests/fuzz_invariants.rs` — seeded byte-level and grammar-aware fuzzing of `lexer`, `parse`, `format` (idempotence), `rules`, `eval`, `Rat`/`Interval` (field axioms & interval containment soundness), `day`, `rounding`, and `prints::canonical_json`.
   - `ledger/tests/fuzz_merkle.rs` — seeded fuzzing of RFC 6962 Merkle inclusion/consistency proofs, single-bit tamper rejection, hex codec, and Ed25519 checkpoint signatures.

2. **Continuous coverage-guided `libFuzzer` targets** (`fuzz/`, excluded from the main workspace so stable Rust / MSRV 1.88 builds stay dependency-free):
   - `fuzz_parse_format` — arbitrary UTF-8 through `lexer::tokens`, `parse_without_rows`, `rules::check_document`, and `format` idempotence.
   - `fuzz_rat_interval` — arbitrary decimal strings and rational/interval pairs through `Rat` and `Interval`.
   - `fuzz_rounding_day` — arbitrary SQL rounding detection, calendar/timestamp validation, and canonical JSON normalization.
   - `fuzz_ledger_verify` — arbitrary hex strings, `SignedCheckpoint`, and `ClaimReceipt` offline verification.

## Running `libFuzzer` locally

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run fuzz_parse_format -- -max_total_time=60
cargo +nightly fuzz run fuzz_rat_interval -- -max_total_time=60
cargo +nightly fuzz run fuzz_rounding_day -- -max_total_time=60
cargo +nightly fuzz run fuzz_ledger_verify -- -max_total_time=60
```
