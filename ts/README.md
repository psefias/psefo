# psefo (TypeScript / JavaScript)

WebAssembly-backed TypeScript and JavaScript bindings for **Psefo** (`psefo/1`) — the total, exact-rational verification compiler, Level-3 causal `recheck` engine, and offline RFC 6962 + Ed25519 receipt verifier.

Zero runtime dependencies. Runs in **Node.js 18+**, **Deno**, **Bun**, **browsers**, **Next.js**, and **Edge runtimes** with exact `BigUint`/`Rat` arithmetic (zero IEEE-754 float drift) and pre-rounded interval semantics (`±0.5 × 10^-N`).

## Install

```bash
npm install psefo
```

## Quickstart

```ts
import { ask, check, checkMultiSource, diagnose, readTables, readFigures, readDossiers, recheck, verifyReceipt, exportReceipt } from 'psefo';

const vocab = `period y2026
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
`;

const claim = `claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
`;

const rows = [
  { id: 1, city: 'Alfa', people: 9000, readers: 5500 },
  { id: 2, city: 'Beta', people: 2000, readers: 1240 },
  { id: 3, city: 'Gama', people: 3000, readers: 900 },
  { id: 4, city: 'Delta', people: 1000, readers: 100 },
];

const res = await check(claim, { loans: rows }, { vocab });
console.log(res.ok, res.verdicts['beta.first'], res.prints['beta.first'].proof);
const answers = await ask('ask first\n  ? is 1st highest of 4 cities by reading\n', { loans: rows }, { vocab });
console.log(answers.first.answer, answers.first.claim); // Beta, and the claim already proved
const four = await checkMultiSource(claim, { ibge: { loans: rows }, tse: { loans: rows } }, { vocab });
console.log(four.verdicts['beta.first'].verdict4);
```

## Links

- Live WASM playground & docs: https://psefo.psefia.com
- Rust crates: https://crates.io/crates/psefo
- Python bindings (`pip install psefo`): https://github.com/psefias/psefo/tree/main/python
- License: Apache-2.0
