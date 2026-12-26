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
- One row altered by hand in the file: the whole read refuses it, **the partial read does not** and gives a wrong verdict.
  A print for each block of rows, signed by the ledger, is what is missing.

`bench/gen.py DIR` makes the big table in `DIR/data`; `bench/one.psefo` is the claim over it.
