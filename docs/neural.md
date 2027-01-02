# The neural part: `psefo neural`

The part of [`psefo`](https://crates.io/crates/psefo) that finds claims in prose and scores what a model writes, in pure Rust. The verdict always comes from the verifier, and no command of the verifier reads this part.

Without `--model` each layer works by rules. `train-detector` and `train-align` train a small network on your own books, and no language model comes with the program: to have a model write claims, connect one through `GenerationBackend` or `psefo mcp`.

- **Layer 1 (`detector`, `nn`):** multilingual claim-span detection (`en`, `pt`, `es`, `fr`, `de`), prose coverage audit, and trainable sparse-embedding MLP.
- **Layer 2 (`reward`, `formalizer`):** microsecond in-process RLVR reward oracle (`144.2 µs` median on Apple M4 Pro) and closed-loop repair engine behind a pluggable `GenerationBackend` trait.
  A speech and a conclusion are found too, words bound to a claim (`{growth: almost tripled}`) count as covered, and a true claim does not pay for a conclusion drawn from what does not hold.
- **Layer 3 (`alignment`, `dataset`):** canonical reading synthesizer, hard-negative generator, pair alignment classifier, and JSONL dataset exporter.

## Install & Usage

```bash
cargo install psefo

psefo neural detect prose.txt
psefo neural reward candidate.psefo --vocab vocab.psefo --data data/ --expected true
psefo neural align  --sentence "..." --vocab vocab.psefo --claim claim.psefo --id id
psefo neural export book1/ --out dataset/
```

## What `export` writes

Three files of JSONL, in which each book is whole in `train`, `validation` or `test` (`split`):

- **`autoformalization.jsonl`**: a line for each claim, language and sentence that says it. `sentence` is the one that the reader sees, and `says` what the claim prints in it; `vocabulary` has the blocks that the claim needs and no other; `completion` is the claim. `expected_verdict` is the one that the rows of `BOOK_DIR/data` give (`verdict_from` is `data`), or the recorded one (`record`), or `null` when nobody knows. A claim that no sentence says has a reading made by the program, and `sentence_from` is `reading`.
- **`alignment.jsonl`**: the same sentence with its claim (`label` 1), and with claims that it does not say (`label` 0): another claim of the book, another measure of the same unit, another year, value, rank or direction.
- **`detection.jsonl`**: sentences that say a claim, and prose that says none.

The counts come on the standard output, with `skipped`, the books that do not compile, and `unchecked`, those whose data were not read, each with why. The command exits with 1 when a book was skipped.

## Documentation

- **Full Neuro-Symbolic Architecture:** [psefo.psefia.com/docs.html#neural](https://psefo.psefia.com/docs.html#neural)
- **Interactive Architecture Player:** [psefo.psefia.com/architecture.html](https://psefo.psefia.com/architecture.html)
- **API Reference:** [docs.rs/psefo/latest/psefo/neural](https://docs.rs/psefo/latest/psefo/neural)

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
