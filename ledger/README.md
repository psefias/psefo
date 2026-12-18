# `psefo-ledger`

Append-only **Cryptographic Claim Transparency Ledger** for Psefo (`psefo/1`), built in 100% pure Rust.

Anchors Psefo's deterministic verification prints (`written`, `claim`, `measures`, `data`, `proof`) into an **RFC 6962 / RFC 9162 domain-separated Merkle tree** with **Ed25519 signed checkpoints** and **offline $O(\log N)$ inclusion & consistency receipts** verifiable in native Rust or WebAssembly.

## Formats

- `psefo-ledger/1` — Append-only JSONL entry binding claim ID, verdict, exact result, UTC timestamp, engine version, all prints, and RFC 6962 leaf hash (`SHA-256(0x00 || canonical_json(core))`).
- `psefo-checkpoint/1` — Ed25519-signed tree head (`origin`, `tree_size`, `root_hash`, `timestamp`, `public_key`, `signature`).
- `psefo-receipt/1` — Self-contained offline proof (`entry`, `checkpoint`, `inclusion_proof`) verifiable with zero server calls and only the publisher's public key.

## CLI Usage

```bash
cargo install --path ledger

psefo-ledger keygen  --out publisher.key.json
psefo-ledger init    --dir ledger/ --origin "psefia.com/psefo-log"
psefo-ledger commit  book.psefo chapter.psefo --data data/ --ledger ledger/ --key publisher.key.json
psefo-ledger prove   --ledger ledger/ --claim beta.first --out receipt.json
psefo-ledger verify  receipt.json [--pubkey <HEX>]
psefo-ledger inspect --ledger ledger/
```

## License

Licensed under the [Apache License, Version 2.0](https://github.com/psefias/psefo/blob/main/LICENSE).
