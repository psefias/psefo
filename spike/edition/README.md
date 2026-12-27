# A published edition in a contract

Prototype, to be thrown away. It is not part of Psefo, and the contract was **not reviewed**: do not put it on a public network.

Only a published edition goes in. The program refuses a book whose `metadata.json` has another stage than `published`, a format
without ISBN, or a claim that is not true. The contract refuses it too: the first part of the tree says which book, number and
revision it is and that it is published, and `publish` asks for the proof of that part.

The parts are the files of the book (path and SHA-256) and each claim (verdict, result and prints). `PLANO.md` and `relatorios/`
are left out. The tree is the one of the ledger (RFC 6962, SHA-256), so the contract checks the proofs that Psefo makes.

What the contract does not know: whether the numbers are right. It believes the publisher's key, which could say `published` of a
draft. It never redoes the arithmetic; that is `psefo check`, with the data.

## Run in memory (revm 43, solc 0.9.0), 26 December 2026

| | Volume 100 of `main` | Volume 100 whole in Psefo (a branch), with one text file |
|---|---|---|
| Parts | 307 (246 claims) | 912 (855 claims) |
| Publishing | 113 472 gas | 114 949 gas |
| Correcting | 116 944 gas | 118 421 gas |
| The contract itself, once | 859 475 gas | the same |

Volume 100 as it is today is refused: its stage is `review` and it has no ISBN. The tests use a copy with the stage changed and
made-up ISBNs. Refused as well: a draft sent straight to the contract, another sender, the same edition again, a correction without
a reason, a claim altered, a claim in another place. A correction keeps the first revision.

Not done: the PDF and the EPUB (they are not in the repository), changing or losing the publisher's key, the choice of a network.
Someone with a proof can try to guess a neighbouring part that is short; a random value in each part would prevent it.

`contract/Editions.bin` comes from `solc --optimize --bin contract/Editions.sol`. `try.sh PROGRAM BOOK_DIR WORK` does it all again.
