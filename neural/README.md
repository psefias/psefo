# `psefo-neural`

A **100% pure-Rust** neuro-symbolic crate built directly on top of the in-process `psefo` compiler and exact-rational verifier.

## Three Neuro-Symbolic Layers

| Layer | Modules | Role |
|---|---|---|
| **Layer 1 — Claim Detection** | `detector`, `nn` | Multilingual claim-span detection (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable pure-Rust sparse-embedding MLP (`train-detector`, `detect`). |
| **Layer 2 — RLVR & Autoformalization** | `reward`, `formalizer` | Microsecond in-process RLVR reward oracle (`parse +0.20`, `type +0.30`, `eval +0.50/-0.20`, `canonical +0.10`) and closed-loop repair engine with pluggable `GenerationBackend` trait. |
| **Layer 3 — Alignment & Dataset Export** | `alignment`, `dataset` | Canonical reading synthesizer from `psefo/1` ASTs, 5-way semantic-drift hard-negative generator, structural + trainable pure-Rust neural pair classifier (`train-align`, `align`), and JSONL corpus exporter (`export`). |

## CLI Usage

```bash
cargo install --path neural

psefo-neural detect prose.txt [--model detector.json]
psefo-neural train-detector detection.jsonl --out detector.json --epochs 25
psefo-neural reward candidate.psefo --vocab vocab.psefo --data data/ --expected true
psefo-neural align --sentence "..." --vocab vocab.psefo --claim claim.psefo --id id [--model align.json]
psefo-neural train-align alignment.jsonl --out align.json --epochs 30
psefo-neural export book1/ book2/ --out dataset/
```

See [`docs/neural-architecture.md`](https://github.com/psefias/psefo/blob/main/docs/neural-architecture.md) for the full design rationale.

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
