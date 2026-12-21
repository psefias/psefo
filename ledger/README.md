# `psefo-ledger`

Append-only **Cryptographic Claim Transparency Ledger** for [`psefo`](https://crates.io/crates/psefo) (`psefo/1`), built in pure Rust.

Anchors Psefo's canonical SHA-256 prints (`written`, `claim`, `measures`, `data`, `proof`) into an **RFC 6962 / RFC 9162 domain-separated Merkle tree** with **Ed25519** + **hybrid NIST Post-Quantum (`FIPS 204 ML-DSA-65` / `FIPS 205 SLH-DSA`)** signed checkpoints, self-contained offline receipts (`psefo-receipt/1`), and native **W3C PROV-DM, C2PA, and Sigstore Rekor** exporters verifiable natively or in browser WebAssembly.

## Install & Usage

```bash
cargo install psefo-ledger

psefo-ledger keygen  --out publisher.key.json          # includes ML-DSA-65 hybrid PQC key (--pq slh-dsa-sha2-128s or none)
psefo-ledger init    --dir ledger/ --origin "example.org/psefo-log"
psefo-ledger commit  book.psefo chapter.psefo --data data/ --ledger ledger/ --key publisher.key.json
psefo-ledger prove   --ledger ledger/ --claim beta.first --out receipt.json
psefo-ledger verify  receipt.json [--pubkey <HEX>]
psefo-ledger export  receipt.json --format prov-dm      # prov-dm | c2pa | sigstore
psefo-ledger inspect --ledger ledger/
```

## Documentation & Live Verifier

- **Offline Browser Receipt Verifier (WASM):** [psefo.psefia.com/schema-check.html?schema=receipt](https://psefo.psefia.com/schema-check.html?schema=receipt)
- **Claim Ledger Documentation:** [psefo.psefia.com/docs.html#ledger](https://psefo.psefia.com/docs.html#ledger)
- **Normative Standard (`psefo/1`):** [psefo.psefia.com/docs.html#standard](https://psefo.psefia.com/docs.html#standard)
- **API Reference:** [docs.rs/psefo-ledger](https://docs.rs/psefo-ledger)

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
