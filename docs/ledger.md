# The ledger: `psefo ledger`

Append-only **Cryptographic Claim Transparency Ledger**, a part of [`psefo`](https://crates.io/crates/psefo).

Anchors Psefo's canonical SHA-256 prints (`written`, `claim`, `measures`, `data`, `proof`) into an **RFC 6962 / RFC 9162 domain-separated Merkle tree** with **Ed25519** + **hybrid NIST Post-Quantum (`FIPS 204 ML-DSA-65` / `FIPS 205 SLH-DSA`)** signed checkpoints, self-contained offline receipts (`psefo-receipt/1`), and native **W3C PROV-DM, C2PA, and Sigstore Rekor** exporters verifiable natively or in browser WebAssembly.

## Install & Usage

```bash
cargo install psefo

psefo ledger keygen  --out publisher.key.json          # includes ML-DSA-65 hybrid PQC key (--pq slh-dsa-sha2-128s or none)
psefo ledger init    --dir ledger/ --origin "example.org/psefo-log"
psefo ledger commit  book.psefo chapter.psefo --data data/ --ledger ledger/ --key publisher.key.json
psefo ledger prove   --ledger ledger/ --claim beta.first --out receipt.json
psefo ledger verify  receipt.json --pubkey <HEX> [--pq-pubkey <HEX>]
psefo ledger export  receipt.json --format prov-dm      # prov-dm | c2pa | sigstore
psefo ledger inspect --ledger ledger/
```

## What it proves, and what it does not

- **The past is checked before it is signed again.** `commit` and `prove` stop when an entry was altered, taken out or added by hand, or when another key signed the ledger.
- **A receipt needs the key of its publisher.** Anyone can sign a receipt with a key of their own: take the key from the publisher, never from the receipt. `verify --any-signer` only says that a receipt is whole.
- **The post-quantum signature cannot be taken out** of a `psefo-checkpoint/2`: both signatures cover it. One of version 1 is still read, with a warning. Against someone who can forge Ed25519, pin the second key too: `--pq-pubkey`.
- **The holder of the key can write another history**, and an older copy of the whole folder is still a signed ledger. Only a checkpoint kept by someone else shows it: publish each `checkpoint.json` where you cannot change it.
- **The origin of the data is not proved**: a claim was checked over those rows, and nothing says that the rows are right.
- **A quote is signed with the print of the archived text** it was read in. Who said it is as good as that text.
- **A conclusion gets no receipt**: it is not a verdict, and the claims it is drawn from have theirs.

It was not reviewed by an independent security auditor.

## Documentation & Live Verifier

- **Offline Browser Receipt Verifier (WASM):** [psefo.psefia.com/schema-check.html?schema=receipt](https://psefo.psefia.com/schema-check.html?schema=receipt)
- **Claim Ledger Documentation:** [psefo.psefia.com/docs.html#ledger](https://psefo.psefia.com/docs.html#ledger)
- **Normative Standard (`psefo/1`):** [psefo.psefia.com/docs.html#standard](https://psefo.psefia.com/docs.html#standard)
- **API Reference:** [docs.rs/psefo/latest/psefo/ledger](https://docs.rs/psefo/latest/psefo/ledger)

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
