# Contributing to Psefo

Contributions are welcome. Psefo is an open-source, domain-neutral language and verification engine licensed under the Apache License 2.0.

## Principles

- **Deterministic and offline:** the engine reads no network, no clock, and no randomness; the same text and frozen rows must always produce the same verdict.
- **Specification first:** language behavior is defined in `spec/language.md`, `spec/grammar.ebnf`, `spec/psefo-1.schema.json`, and `conformance/cases.json`.
- **Neutral examples:** keep examples, error messages, and conformance cases domain-neutral and free of real-world political or regional bias.

## Local Checks

Run the full suite before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
cargo package --locked
```

If you change tree types, regenerate and verify `spec/psefo-1.schema.json`:

```sh
cargo test --features schema
```

To verify the WebAssembly crate:

```sh
rustup target add wasm32-unknown-unknown
cargo check --locked -p psefo-wasm --target wasm32-unknown-unknown
```

## Licensing

By submitting a contribution, you agree that your work will be licensed under the [Apache License, Version 2.0](LICENSE).
