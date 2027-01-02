# Neuro-Symbolic Architecture (`psefo neural`)

## Short Answer

- **The Psefo verification kernel MUST remain strictly symbolic.**
- **Neural models belong in the interface layers around the kernel** — multilingual claim detection, autoformalization (prose → `.psefo`), and semantic-alignment review — following the same neuro-symbolic paradigm as Lean 4 + AlphaProof / DeepSeek-Prover for formal mathematics.

---

## 1. Why the Verification Kernel Remains Symbolic

Psefo's core guarantee is mathematical and cryptographic soundness over finite frozen tables:

| Property | Symbolic Psefo Kernel (Rust) | Pure Neural Network |
|---|---|---|
| Exact rational & threshold arithmetic (`49.96% < 50%`) | Exact `BigUint`/`Rat`, zero floating-point drift | Approximate; prone to tokenization and rounding errors |
| Three-valued logic (`true` / `false` / `unproven`) | Sound Kleene logic; missing cells never become `0` | Probabilistic; tends to hallucinate plausible values |
| Cryptographic provenance (`SHA-256` prints & Merkle receipts) | Bit-exact, verifiable offline in Rust or WASM | Impossible to guarantee |
| Determinism & auditability | Identical input → identical verdict forever | Sensitive to weights, temperature, hardware, batching |
| Runtime cost | `145.8 µs` median on CPU, single native binary | GPU / high latency |

Replacing the evaluator with a neural network would break the core invariant ("true in this frozen version of these data, proven deterministically").

---

What this part has today: rules in the three layers, and two small networks that learn from your own books when you ask (`train-detector`, `train-align`). No trained model and no language model comes with the program. A model that writes claims is connected from outside, by `GenerationBackend` or by `psefo mcp`.

---

## 2. Three-Layer Neuro-Symbolic Pipeline

Writing `.psefo` claims by hand for hundreds of pages is slow, and checking whether a natural-language sentence actually matches its formal `.psefo` block otherwise relies purely on human `signed` review. Neural models excel at these **three interface layers** around the deterministic kernel:

```text
  Prose / Document
         │
         ▼
  [Layer 1] Multilingual Claim-Span Detector (en · pt · es · fr · de)
         │  flagged quantitative spans
         ▼
  [Layer 2] Autoformalizer + Closed-Loop RLVR  ◄── Vocabulary & Frozen JSONL
         │  candidate .psefo block                      ▲
         ▼                                              │
  [Symbolic Kernel] psefo (parse · 46 diagnostic codes · BigUint/Rat · 4 SHA-256 prints)
         │                                              │
         ├──► E001–E501 / false / unproven ─────────────┘  (exact RLVR reward in ~146 µs)
         │
         ▼  true + canonical reading
  [Layer 3] Prose ↔ Claim Semantic Alignment Checker
         │  verified pair or drift flag
         ▼
  Human Editorial Sign-Off (signed record) + Optional psefo ledger Receipt
```

### Layer 1: Multilingual Claim-Span Detector (Prose → Spans)

- **Task:** Scan raw prose across English, Portuguese, Spanish, French, and German to flag every quantitative figure, ranking, superlative, comparison, share, trend, date, speech, or conclusion that requires a `.psefo` claim.
- **Implementation:** `psefo::neural::detector` provides rule-assisted span detection, prose coverage auditing against `{slot}` bindings, and a trainable pure-Rust `nn::BinaryMlp` classifier (`psefo neural train-detector` / `psefo neural detect`) with sparse hashed n-gram embeddings, analytic backpropagation, and Adam.

### Layer 2: Autoformalizer & Microsecond RLVR Reward Oracle

- **Task:** Translate natural-language prose plus document vocabulary (`universe`, `measure`, `period`) into canonical `.psefo` syntax and repair diagnostics in a closed loop.
- **Measured Performance:** In-process `PsefoOracle::score` evaluates candidates in **145.8 µs median** (`6,792 evals/s` on a single Apple M4 Pro core) with zero IPC overhead.
- **Exact Verifiable Reward Components:**
  - `R_parse = +0.20` when the candidate parses cleanly without `E001`–`E003`.
  - `R_type  = +0.30` when all static completeness, unit, period, and rounding checks (`E101`–`E213`) pass.
  - `R_eval  = +0.50` when `psefo check` matches ground truth (`-0.20` for spurious `unproven` or refused checks; `0.00` on concrete false mismatch). A true claim does not pay for a conclusion drawn from what does not hold.
  - `R_fmt   = +0.10` canonical formatting bonus when output matches `psefo fmt`.
- **Agentic Tool Loop:** At inference time, external LLMs or local Rust models can also iterate over **`psefo mcp`** (14 tools including `psefo_diagnose` with mechanical `suggested_fix`, `psefo_check`, `psefo_check_multi_source`, `psefo_recheck`, `psefo_record`, `psefo_fmt`, and `psefo_sql`).

### Layer 3: Prose ↔ Claim Semantic Alignment Checker

- **Task:** Catch claims that are *data-true* (`true` against frozen rows) yet **semantically misaligned** with the prose sentence (e.g., prose says "rose by `{drop}`" while the claim evaluates a fall, or swapped comparison sides).
- **Implementation:** `psefo::neural::alignment` and `psefo::neural::dataset` provide canonical reading synthesis directly from `psefo/1` ASTs, a 5-way semantic-drift hard-negative generator, structural + trainable pure-Rust neural pair scoring (`psefo neural train-align` / `psefo neural align`), and JSONL corpus export (`psefo neural export`).

---

## 3. Built-in Training Data Flywheel

Every repository using Psefo automatically generates verified, high-signal training data:

- `psefo tree` exports every verified `claim`, its `vocabulary`, its `evaluation` verdict, and its `signatures` (`pair` linking sentence and canonical reading) as `psefo/1` JSON.
- Positive examples come from `true` + `signed` claims; real-world hard negatives come from revision commits where `psefo recheck` flagged `broken`, `moved`, or `unsettled` claims and editors updated the prose or claim.

---

## 4. One Part of `psefo` (`psefo neural`)

All three layers are the part `neural` of the crate `psefo` (`psefo::neural`, a feature on by default) and the command `psefo neural`:

```sh
cargo install psefo
psefo neural detect  manuscript.txt
psefo neural reward  candidate.psefo --vocab vocab.psefo --data data/
psefo neural align   --vocab vocab.psefo --claim claim.psefo --id drop --sentence "Between 2024 and 2025, population fell by 5,045."
psefo neural export  book/ --out dataset/
```

To connect 3B–8B open-weight autoformalizers directly in Rust, implement `psefo::neural::formalizer::GenerationBackend` with [Candle](https://github.com/huggingface/candle) (Metal/CUDA/CPU) or [Burn](https://burn.dev), or point it at any OpenAI-compatible inference endpoint while calling `PsefoOracle::score_batch` inside GRPO/RLVR rollouts.
