# Can Psefo Be a Neural Network? (Neuro-Symbolic Architecture)

## Short Answer

- **The Psefo verification kernel MUST NOT be a neural network.**
- **Psefo SHOULD be the symbolic verifier inside a neuro-symbolic system**, paired with neural models for claim detection, autoformalization (prose → `.psefo`), and semantic-alignment review — the same paradigm used by Lean 4 + AlphaProof / DeepSeek-Prover for formal mathematics.

---

## 1. Why the Verification Kernel Must Remain Symbolic

Psefo's core value proposition is mathematical and cryptographic soundness over finite frozen data:

| Property | Symbolic Psefo Kernel (Rust) | Pure Neural Network |
|---|---|---|
| Exact rational & threshold arithmetic (`49.96% < 50%`) | Exact, zero rounding drift | Approximate; prone to tokenization/arithmetic errors |
| Three-valued logic (`true` / `false` / `unproven`) | Sound Kleene logic; missing cells never become `0` | Probabilistic; tends to hallucinate plausible values |
| Cryptographic provenance (`sha256` prints) | Bit-exact, verifiable offline | Impossible to guarantee |
| Determinism & auditability | Same input → identical verdict forever | Sensitive to weights, temperature, hardware, batching |
| Runtime cost | Sub-millisecond on CPU, single native binary | GPU / high latency |

Replacing the evaluator with a neural network would destroy the very guarantee that makes Psefo useful ("true in this version of these data, proven deterministically").

---

## 2. Where Neural Networks Fit: A Neuro-Symbolic Pipeline

Writing `.psefo` claims by hand for hundreds of pages of prose is slow, and checking whether a natural-language sentence actually says the same thing as its formal `.psefo` block currently requires human review (`signed`). Neural networks excel at exactly these **interface layers** around the deterministic kernel:

```mermaid
flowchart LR
    Prose["Prose / Document"] --> Detector["1. Neural Claim Detector\n(Encoder / Tagger)"]
    Detector --> Formalizer["2. Neural Autoformalizer\n(Small LM + RLVR)"]
    Vocab["Vocabulary & Frozen Data\n(.psefo + .jsonl)"] --> Formalizer
    Formalizer -->|".psefo candidate"| Kernel["3. Psefo Symbolic Kernel\n(CLI / MCP: parse + typecheck + check)"]
    Kernel -->|"E001-E501 / false / unproven\n(verifiable reward / feedback)"| Formalizer
    Kernel -->|"true + canonical reading"| Aligner["4. Neural Alignment Checker\n(NLI Cross-Encoder)"]
    Prose --> Aligner
    Aligner -->|"verified pair / drift flag"| Human["Human Sign-off\n(signed record)"]
```

### Layer 1: Neural Claim Detector (Prose → Spans)
- **Task:** Scan raw prose and identify every sentence containing a quantitative figure, ranking, superlative, comparison, share, trend, or date that requires a `.psefo` claim.
- **Model class:** Lightweight bidirectional encoder (e.g. ModernBERT / DeBERTa-v3, 150M–400M parameters) fine-tuned for token/sentence span classification.
- **Goal:** Prevent unverified numbers or superlatives from slipping into published prose without a corresponding `claim`, `queried`, `cited`, or `gap` block.

### Layer 2: Neural Autoformalizer (Prose + Schema → `.psefo`) with RLVR
- **Task:** Translate a natural-language sentence plus the document's `universe`/`measure`/`period` vocabulary into valid `.psefo` syntax.
- **Why Psefo is ideal for RLVR (Reinforcement Learning with Verifiable Rewards):**
  - Psefo compiles and evaluates in **< 5 ms** on CPU with structured diagnostics (`E001`–`E501`, `true`, `false`, `unproven`).
  - During reinforcement learning (e.g. GRPO / PPO), `psefo` acts as an exact, unhackable reward oracle:
    - $R_{\text{parse}} = +0.2$ if the candidate parses cleanly without `E001`–`E003`.
    - $R_{\text{type}} = +0.3$ if all static type rules (`E101`–`E213`) pass.
    - $R_{\text{eval}} = +0.5$ if `psefo check` returns a decisive verdict matching ground truth (and $-0.2$ for spurious `unproven` or mismatched entity/universe).
    - $R_{\text{fmt}} = +0.1$ bonus if output matches canonical `psefo fmt`.
  - At inference time, the model can iterate with **`psefo mcp`** (`psefo_tree`, `psefo_check`, `psefo_fmt`) in a closed repair loop until every syntax and type error is resolved.
- **Model class:** Small open-weight code/reasoning model (3B–8B parameters with LoRA/QLoRA) — small enough to run locally on a workstation.

### Layer 3: Neural Semantic Alignment Checker (Sentence ↔ Claim)
- **Task:** Detect when a `.psefo` claim is *data-true* (`true` against the frozen rows) yet **does not match what the prose sentence actually asserts** (e.g., prose says "highest share" while the claim checks "highest count", or swapped comparison sides).
- **Model class:** Cross-encoder / NLI model trained on `(sentence, canonical_psefo_reading)` pairs, with synthetic hard negatives (swapped operands, wrong period, rounded vs exact thresholds, omitted qualifiers).
- **Role:** Pre-screens every claim before human `signed` approval, flagging subtle semantic drift.

---

## 3. Built-in Training Data Flywheel

Every repository that uses Psefo naturally accumulates high-signal, verified training data:

- `psefo tree` exports every verified `claim`, its `vocabulary` definitions, its `evaluation` verdict, and its `signatures` (`pair` linking sentence and canonical reading) as structured `psefo/1` JSON.
- Positive examples come from `true` + `signed` claims; hard negative examples come directly from real revision history (commits where `record` turned `false` or `stale` and the prose or claim was corrected).

---

## 4. Pure-Rust Implementation (`psefo-neural`) & Roadmap

All three layers are implemented in **100% pure Rust (zero Python)** in the workspace crate [`neural/`](../neural/) (`psefo-neural`), linking directly to `psefo` in-process for microsecond RLVR evaluation:

1. **Layer 1 (`psefo-neural detect` / `train-detector`):** Multilingual claim-span detector + coverage audit + zero-dependency pure-Rust neural MLP classifier (`nn::BinaryMlp` with sparse hashed n-gram embeddings, analytic backpropagation, and Adam).
2. **Layer 2 (`psefo-neural reward` / `Autoformalizer`):** In-process `PsefoOracle` computing exact RLVR rewards (`parse +0.20`, `type +0.30`, `eval +0.50/-0.20`, `canonical +0.10`) and a closed-loop repair engine with a pluggable `GenerationBackend` trait (compatible with pure-Rust Candle/Burn local weights, llama.cpp, or any OpenAI-compatible server).
3. **Layer 3 (`psefo-neural align` / `train-align` / `export`):** Canonical reading synthesizer from `psefo/1` ASTs, 5-way hard-negative mutation generator, structural + pure-Rust neural pair alignment checker, and one-command corpus JSONL dataset exporter (`autoformalization.jsonl`, `alignment.jsonl`, `detection.jsonl`).

For scaling Layer 2 to 3B–8B parameter open-weight autoformalizers in pure Rust without Python, plug [Candle](https://github.com/huggingface/candle) (Metal/CUDA/CPU SafeTensors/GGUF) or [Burn](https://burn.dev) directly into `psefo_neural::formalizer::GenerationBackend` and call `PsefoOracle::score_batch` inside the GRPO/RLVR reward loop.
