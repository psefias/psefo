# Prototype: DuckDB keeps the rows, Psefo gives the verdict

To be thrown away. It is not part of `psefo` and is not published. DuckDB 2.0.1, embedded, on an M-series Mac under load, 2026-12-26.

| | Files | DuckDB |
|---|---|---|
| Volume 100: 855 claims, 39 tables, 188 KB | 0.36 s | 0.77 s, every answer identical |
| One claim over 10 000 of 1 000 000 rows (114 MB) | 1.8 to 2.0 s, 1.2 GB of memory | 0.04 s, 65 MB |
| The same, with the whole table read and its print checked | not measured | 12.4 s, 1.4 GB |

- Kept size: 1M regular, made-up rows take 7.8 MB; 188 KB in 39 small tables take 10.8 MB.
- Keeping the 1M rows took 15.7 s.
- The program has 48 MB (`psefo` 0.7.0 has 8.6 MB). The first build took 10 min 43 s on a busy machine.
- One row altered by hand in the file: the whole read refuses it, **a plain partial read does not** and gives a wrong verdict.

## Signed blocks, and the ledger in the same file

The rows are sorted by one column and cut in blocks of 1000. Each block has its print and its least and greatest value; the list
of them is a Merkle tree signed as the ledger signs. A partial read takes the signed list, reads every block that may have the value
and checks its print, so that no block can be left out.

- 10 000 of 1 000 000 rows, all checked: 0.12 s and 54 MB. For all the 100 values, the same rows as the file filtered.
- Refused: a cell altered, a row deleted, a row moved to another block, the list altered, the signature altered, a ledger entry
  altered or deleted. An older ledger is refused only against a head that is kept outside.
- A row altered in a block that is not read is not seen, and does not change the answer.
- Signing the blocks of the 1M rows took 11 s; the file has 17.8 MB, with two copies of the rows and the 855 entries.
- Only questions about one value of the sorted column gain from it. The others read the whole table.
- Missing: a dataset with `rows_sha256` in its text is checked over all its rows today (`E402`); a partial read must bring the print
  from the signed list instead.

`bench/run.sh PROGRAM WORK KEY LEDGER_DIR` does it all again.

`bench/gen.py DIR` makes the big table in `DIR/data`; `bench/one.psefo` is the claim over it.
