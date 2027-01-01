# The neural part: `psefo neural`

The part of [`psefo`](https://crates.io/crates/psefo) that finds claims in prose and scores what a model writes, in pure Rust. The verdict always comes from the verifier, and no command of the verifier reads this part.

Without `--model` each layer works by rules. `train-detector` and `train-align` train a small network on your own books, and no language model comes with the program: to have a model write claims, connect one through `GenerationBackend` or `psefo mcp`.

- **Layer 1 (`detector`, `nn`):** multilingual claim-span detection (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable sparse-embedding MLP.
- **Layer 2 (`reward`, `formalizer`):** microsecond in-process RLVR reward oracle (`144.2 µs` median on Apple M4 Pro) and closed-loop repair engine behind a pluggable `GenerationBackend` trait.
  A speech and a conclusion are found too, words bound to a claim (`{growth: almost tripled}`) count as covered, and a true claim does not pay for a conclusion drawn from what does not hold.
- **Layer 3 (`alignment`, `dataset`):** canonical reading synthesizer, 5-way hard-negative generator, pair alignment classifier, and JSONL dataset exporter.

## Install & Usage

```bash
cargo install psefo

psefo neural detect prose.txt
psefo neural reward candidate.psefo --vocab vocab.psefo --data data/ --expected true
psefo neural align  --sentence "..." --vocab vocab.psefo --claim claim.psefo --id id
psefo neural export book1/ --out dataset/
```

## Documentation

- **Full Neuro-Symbolic Architecture:** [psefo.psefia.com/docs.html#neural](https://psefo.psefia.com/docs.html#neural)
- **Interactive Architecture Player:** [psefo.psefia.com/architecture.html](https://psefo.psefia.com/architecture.html)
- **API Reference:** [docs.rs/psefo/latest/psefo/neural](https://docs.rs/psefo/latest/psefo/neural)

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
