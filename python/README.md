<!-- mcp-name: io.github.psefias/psefo -->
# psefo

Native Rust bindings (`PyO3`) for **Psefo** — the total, exact-rational verification compiler, microsecond RLVR reward oracle (`psefo neural`), and offline RFC 6962 + Ed25519 receipt verifier (`psefo ledger`).

Zero Python runtime dependencies. Exact `BigUint`/`Rat` arithmetic (no IEEE-754 float drift) with live `AffineRat` correlation cancellation, pre-rounded interval semantics (`±0.5 × 10^-N`), Strong Kleene `K3` & Belnap `FOUR` (`check_multi_source`) logic, bounded `join`s, whole-book readers (`read_tables`, `read_figures`, `read_dossiers`), hybrid FIPS 204/205 PQC + PROV-DM/C2PA/Sigstore receipts, and 41 diagnostic codes (`E001`–`E613`) running natively in-process with the Python GIL released.

## Install

```bash
pip install psefo
```

## Quickstart

### 1. Verify claims against Python dicts, JSONL, or pandas/polars DataFrames

```python
import psefo

vocab = """period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 4
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"
"""

claim = """claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
"""

tables = {
    "loans": [
        {"id": 1, "city": "Alfa", "people": 9000, "readers": 5500},
        {"id": 2, "city": "Beta", "people": 2000, "readers": 1240},
        {"id": 3, "city": "Gama", "people": 3000, "readers": 900},
        {"id": 4, "city": "Delta", "people": 1000, "readers": 100},
    ]
}

res = psefo.check(claim, tables, vocab=vocab)
assert res["ok"] is True
print(res["verdicts"]["beta.first"])
print(res["prints"]["beta.first"]["proof"])

# or ask: the answer comes with the claim that states it, already proved
question = """ask first
  ? is 1st highest
  of 4 cities
  by reading
"""
print(psefo.ask(question, tables, vocab=vocab)["first"]["answer"])  # Beta
```

### 2. Catch pre-rounded traps (`12.4` vs `12.5` → `unproven`, not `true`)

```python
vocab = """period p
  covers 2026
  name en "2026"

universe funds
  from "rates"
  key id
  label fund
  size 2
  name en "funds"

measure irr
  from "rates"
  value irr
  unit "%"
  base "committed capital"
  during p
  rounded 1
  name en "irr"
"""

claim = """claim b.above.a
  irr of "B" in funds
  is higher_than
  irr of "A" in funds
"""

res = psefo.check(
    claim,
    {"rates": [{"id": 1, "fund": "A", "irr": 12.4}, {"id": 2, "fund": "B", "irr": 12.5}]},
    vocab=vocab,
)
assert res["verdicts"]["b.above.a"]["verdict"] == "unproven"
```

### 3. Drop-in GRPO / RLVR Reward Oracle (~145.8 µs in-process, GIL-free)

```python
scores = psefo.score_rlvr_batch(
    candidates=[claim_a, claim_b, claim_c],
    vocab=vocab,
    tables=tables,
    expected="true",
)
rewards = [s["total"] for s in scores]
```

## Documentation & Links

- Live WASM playground & docs: https://psefo.psefia.com
- Rust crates (`psefo`, `psefo neural`, `psefo ledger`): https://crates.io/crates/psefo
- Source & RFC standard: https://github.com/psefias/psefo
- License: Apache-2.0
