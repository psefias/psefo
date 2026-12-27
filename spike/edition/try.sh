#!/bin/bash
# try.sh PROGRAM BOOK_DIR WORK: the book as it is, a copy marked as published with made-up ISBNs, and a corrected copy.
set -e; B=$1; V=$2; W=$3; mkdir -p "$W"; rm -rf "$W/published" "$W/corrected"
cp -R "$V" "$W/published"
sed -i '' -e 's/"stage": "[a-z]*"/"stage": "published"/' -e 's/"isbn": "PENDENTE"/"isbn": "0000000000000"/' "$W/published/metadata.json"
cp -R "$W/published" "$W/corrected"
sed -i '' 's/"revision": 0/"revision": 1/' "$W/corrected/metadata.json"
echo "Uma palavra corrigida." >> "$W/corrected/textos/cap01.md"
time "$B" "$V" "$W/published" "$W/corrected"
