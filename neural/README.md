# `psefo-neural`

Pure-Rust three-layer neuro-symbolic crate built directly on the in-process [`psefo`](https://crates.io/crates/psefo) compiler and exact-rational verifier:

- **Layer 1 (`detector`, `nn`):** multilingual claim-span detection (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable sparse-embedding MLP.
- **Layer 2 (`reward`, `formalizer`):** microsecond in-process RLVR reward oracle (`144.2 µs` median on Apple M4 Pro) and closed-loop repair engine behind a pluggable `GenerationBackend` trait.
- **Layer 3 (`alignment`, `dataset`):** canonical reading synthesizer, 5-way hard-negative generator, pair alignment classifier, and JSONL dataset exporter.

## Install & Usage

```bash
cargo install psefo-neural

psefo-neural detect prose.txt --lang en
psefo-neural reward candidate.psefo --vocab vocab.psefo --data data/ --expected true
psefo-neural align  --sentence "..." --vocab vocab.psefo --claim claim.psefo --id id
psefo-neural export book1/ --out dataset/
```

## Documentation

- **Full Neuro-Symbolic Architecture:** [psefo.psefia.com/?doc=neural#standard](https://psefo.psefia.com/?doc=neural#standard)
- **Interactive Architecture Player:** [psefo.psefia.com/architecture.html](https://psefo.psefia.com/architecture.html)
- **API Reference:** [docs.rs/psefo-neural](https://docs.rs/psefo-neural)

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
