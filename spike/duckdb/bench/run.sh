#!/bin/bash
# run.sh PROGRAM WORK KEY LEDGER_DIR: WORK/data/sales.jsonl from gen.py; everything else is made in WORK/db
B=$1; W=$2; K=$3; L=$4; H=$(cd "$(dirname "$0")" && pwd); D=$W/db; mkdir -p "$D"; rm -f "$D"/*.db*
part() { "$B" signed "$1" sales store 'Store 007' "$K" "$H/one.psefo" 2>&1; }
$B save $D/a.db $W/data; $B blocks $D/a.db sales store $K; $B keep-ledger $D/a.db $L; ls -l $D/a.db
for i in 1 2 3; do /usr/bin/time -l $B signed $D/a.db sales store 'Store 007' $K $H/one.psefo 2>&1 | grep -E 'rows|claims|maximum'; done
$B ledger $D/a.db $K; $B same $D/a.db $W/data sales store $K
T=b_$(grep -aoE 'r_[0-9a-f]{64}' $D/a.db | head -1 | cut -c3-)
try() { echo "-- $1"; cp $D/a.db $D/f.db; "$B" sql $D/f.db "$2" >/dev/null || echo "NOT APPLIED"; $3; }
rows() { part $D/f.db; }; ledger() { $B ledger $D/f.db $K $OUT 2>&1; }
try "one cell of the part altered" "update $T set units = 9999 where \"#\" = 307" rows
try "one row of the part deleted" "delete from $T where \"#\" = 307" rows
try "one row of the part moved to another block" "update $T set \"@\" = 900 where \"#\" = 307" rows
try "a row of another store passed off as this one, in its own block" "update $T set store = 'Store 007' where \"#\" = 350" rows
try "the list of blocks altered so that one is not read" "update blocks set list = regexp_replace(list, 'Store 007', 'Store 006', 'g')" rows
try "the signature erased" "update blocks set signed = replace(signed, '\"signature\":\"', '\"signature\":\"00')" rows
try "a ledger entry altered" "update ledger set entry = replace(entry, '\"true\"', '\"false\"') where n = 100" ledger
try "a ledger entry deleted" "delete from ledger where n = 854" ledger
OUT=$L/checkpoint.json
echo "-- untouched, with the head kept outside"; cp $D/a.db $D/f.db; ledger
