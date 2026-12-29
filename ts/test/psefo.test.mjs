import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import {
  VERSION,
  PsefoError,
  ask,
  check,
  checkMultiSource,
  diagnose,
  format,
  tree,
  readTables,
  readFigures,
  readDossiers,
  recheck,
  recheckDiff,
  seal,
  buildReceipts,
  signReceipt,
  derivePubkey,
  verifyReceipt,
  exportReceipt,
  formatDay,
  codes,
  schema,
  printSlot,
} from '../src/index.mjs';

const CITIES_VOCAB = `period y2026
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

const CITIES_ROWS = [
  { id: 1, city: 'Alfa', people: 9000, readers: 5500 },
  { id: 2, city: 'Beta', people: 2000, readers: 1240 },
  { id: 3, city: 'Gama', people: 3000, readers: 900 },
  { id: 4, city: 'Delta', people: 1000, readers: 100 },
];

const RANK_CLAIM = `claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties
`;

test('version, diagnostic codes, and JSON schema', async () => {
  assert.equal(VERSION, '0.11.0');
  const c = await codes();
  assert.ok(c.E101);
  assert.ok(c.E305);
  assert.ok(c.E402);
  assert.ok(c.E501);
  const s = await schema();
  assert.equal(s.$schema, 'https://json-schema.org/draft/2020-12/schema');
});

test('check verifies ranking and returns 64-hex SHA-256 prints', async () => {
  const res = await check(RANK_CLAIM, { loans: CITIES_ROWS }, { vocab: CITIES_VOCAB });
  assert.equal(res.ok, true);
  assert.equal(res.verdicts['beta.first'].verdict, 'true');
  for (const key of ['claim', 'measures', 'data', 'proof']) {
    assert.equal(res.prints['beta.first'][key].length, 64);
  }
});

test('exact trillion cents arithmetic without IEEE-754 drift', async () => {
  const vocab = `period p
  covers 2026
  name en "2026"

universe items
  from "ledger"
  key id
  size 2
  name en "items"

measure amount
  from "ledger"
  sum cents
  unit "USD"
  during p
  name en "amount"
`;
  const claim = `claim trillion.exact
  amount of all items is 999_999_999_999_999.03 exact
`;
  const rows = [
    { id: 1, cents: '999999999999999.01' },
    { id: 2, cents: '0.02' },
  ];
  const res = await check(claim, { ledger: rows }, { vocab });
  assert.equal(res.ok, true);
  assert.equal(res.verdicts['trillion.exact'].verdict, 'true');
});

test('pre-rounded 12.4 vs 12.5 returns unproven (Kleene K3 interval)', async () => {
  const vocab = `period p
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
`;
  const claim = `claim b.above.a
  irr of "B" in funds
  is higher_than
  irr of "A" in funds
`;
  const rows = [
    { id: 1, fund: 'A', irr: 12.4 },
    { id: 2, fund: 'B', irr: 12.5 },
  ];
  const res = await check(claim, { rates: rows }, { vocab });
  assert.equal(res.ok, false);
  assert.equal(res.verdicts['b.above.a'].verdict, 'unproven');
});

test('static diagnose catches E101 without data', async () => {
  const bad = `claim missing.universe
  "Beta" is 1st highest
  by reading
  without_ties
`;
  const diag = await diagnose(bad, { vocab: CITIES_VOCAB });
  assert.equal(diag.ok, false);
  assert.ok(diag.diagnostics.some((d) => d.code === 'E101'));
});

test('format, tree, recheck, and formatDay', async () => {
  const formatted = await format(RANK_CLAIM, { vocab: CITIES_VOCAB });
  assert.match(formatted['claim.psefo'], /claim beta\.first/);

  const ast = await tree(RANK_CLAIM, { vocab: CITIES_VOCAB });
  assert.equal(ast.version, 'psefo/1');
  assert.ok(ast.numbers['beta.first']);

  const rep = await recheck(RANK_CLAIM, { loans: CITIES_ROWS }, { vocab: CITIES_VOCAB });
  assert.equal(rep.clean, true);
  assert.equal(rep.recheck['beta.first'].status, 'new');

  assert.equal(await formatDay('2026-11-18', 'pt'), '18/11/2026');
  assert.equal(await formatDay('2026-11-18', 'en'), 'Nov. 18, 2026');
});

test('invalid receipt throws PsefoError', async () => {
  await assert.rejects(() => verifyReceipt({ bad: 'receipt' }), PsefoError);
});

const sha256 = (s) => createHash('sha256').update(Buffer.from(s, 'utf8')).digest('hex');

test('strict dataset.sha256 mismatch fails check and recheck with E402', async () => {
  const jsonl = '{"id":1,"city":"Alfa","cases":12}\n{"id":2,"city":"Beta","cases":8}\n';
  const makeDoc = (hash) => `period y2025
  covers 2025
  name en "2025"

database "firestore-v1"
  frozen_on 2026-04-01

dataset "cases"
  source "Firestore census"
  database "firestore-v1"
  rows 2
  sha256 "${hash}"
  collection "census_cases"
  rule "stage-rule-v2"

universe items
  from "cases"
  key id
  label city
  size 2
  name en "items"

measure cases
  from "cases"
  sum cases
  unit "cases"
  during y2025
  name en "cases"

claim total.cases
  cases of all items is 20
`;

  const ok = await check(makeDoc(sha256(jsonl)), { cases: jsonl });
  assert.equal(ok.ok, true);

  await assert.rejects(
    () => check(makeDoc('a'.repeat(64)), { cases: jsonl }),
    (err) => err instanceof PsefoError && err.message.includes('E402')
  );
  await assert.rejects(
    () => recheck(makeDoc('a'.repeat(64)), { cases: jsonl }),
    (err) => err instanceof PsefoError && err.message.includes('E402')
  );
});

test('documentary claims (quote, absence, reference, adjudication) verify in WASM', async () => {
  const filing = 'Relato\u0301rio:\n  412   casos confirmados.';
  const searchClean = 'Busca concluida: nenhum dado disponivel.';
  const snap = 'Snapshot oficial IBGE 2022';
  const src = `claim d.quote
  quote "Relatório: 412 casos confirmados."
  in "filing_1"
  text_sha256 "${sha256(filing)}"
  normalize
  offset 0

claim d.absence
  not_informed "socio oculto"
  searched "empresa socio oculto" url "https://registry.example/q" sha256 "${sha256(searchClean)}" at 2026-04-01 in "s1"

claim d.ref
  reference "IBGE 2022"
  doi "10.1234/ibge"
  snapshot_sha256 "${sha256(snap)}"
  accessed 2026-04-01
  in "snap_1"

claim d.adj
  adjudication "stage-2"
  coders "alice", "bob"
  verdicts "confirmed", "excluded"
  decision "confirmed"
  by "carol"
  min_agreement 50%
`;
  const res = await check(src, {}, { documents: { filing_1: filing, s1: searchClean, snap_1: snap } });
  assert.equal(res.ok, true);
  for (const id of ['d.quote', 'd.absence', 'd.ref', 'd.adj']) {
    assert.equal(res.verdicts[id].verdict, 'true');
    assert.equal(res.prints[id].proof.length, 64);
  }
});

test('buildReceipts (signed & unsigned), signReceipt, derivePubkey, and verifyReceipt round-trip in WASM', async () => {
  const sk = '22'.repeat(32);
  const pk = await derivePubkey(sk);
  assert.equal(pk.length, 64);

  const built = await buildReceipts(RANK_CLAIM, { loans: CITIES_ROWS }, {
    vocab: CITIES_VOCAB,
    origin: 'baufaker.dev',
    timestamp: '2026-04-01T12:00:00Z',
    secretKeyHex: sk,
  });
  assert.equal(built.signed, true);
  assert.equal(built.tree_size, 1);
  const report = await verifyReceipt(built.receipts['beta.first'], pk);
  assert.equal(report.valid, true);
  assert.equal(report.signature_valid, true);
  assert.equal(report.pubkey_pinned, true);

  // Unsigned -> sign afterwards
  const unsigned = await buildReceipts(RANK_CLAIM, { loans: CITIES_ROWS }, {
    vocab: CITIES_VOCAB,
    origin: 'baufaker.dev',
    timestamp: '2026-04-01T12:00:00Z',
  });
  assert.equal(unsigned.signed, false);
  const signed = await signReceipt(unsigned.receipts['beta.first'], sk);
  const report2 = await verifyReceipt(signed, pk);
  assert.equal(report2.valid, true);
});

test('seal and recheckDiff between two unrecorded snapshots', async () => {
  const rowsV2 = CITIES_ROWS.map((r) => (r.city === 'Beta' ? { ...r, readers: 200 } : r));
  const diff = await recheckDiff(RANK_CLAIM, { loans: CITIES_ROWS }, RANK_CLAIM, { loans: rowsV2 }, {
    vocab: CITIES_VOCAB,
  });
  assert.equal(diff.clean, false);
  assert.equal(diff.recheck['beta.first'].status, 'broken');
  assert.deepEqual(diff.recheck['beta.first'].causes, ['data']);

  const sealed = await seal(RANK_CLAIM, { loans: CITIES_ROWS }, {
    vocab: CITIES_VOCAB,
    at: '2026-04-01T12:00:00Z',
  });
  assert.match(sealed.files['claim.psefo'], /record beta\.first/);
  const rec = await recheck(sealed.files, { loans: CITIES_ROWS });
  assert.equal(rec.clean, true);
  assert.equal(rec.recheck['beta.first'].status, 'same');
});

test('hybrid PQC receipts (ML-DSA-65 / SLH-DSA) and PROV-DM / C2PA / Sigstore export', async () => {
  const sk = '55'.repeat(32);
  const built = await buildReceipts(RANK_CLAIM, { loans: CITIES_ROWS }, {
    vocab: CITIES_VOCAB,
    origin: 'psefia.com/ts-pqc',
    timestamp: '2026-12-21T09:00:00Z',
    secretKeyHex: sk,
    pqAlgorithm: 'ml-dsa-65',
  });
  const receipt = built.receipts['beta.first'];
  assert.equal(receipt.checkpoint.pq_algorithm, 'ml-dsa-65');
  const rep = await verifyReceipt(receipt);
  assert.equal(rep.valid, true);
  assert.equal(rep.pq_algorithm, 'ml-dsa-65');
  assert.equal(rep.pq_signature_valid, true);

  const prov = await exportReceipt(receipt, 'prov-dm');
  assert.equal(prov.prefix.prov, 'http://www.w3.org/ns/prov#');
  const c2pa = await exportReceipt(receipt, 'c2pa', 'c'.repeat(64));
  assert.equal(c2pa.label, 'com.psefia.psefo.receipt.v1');
  const sigstore = await exportReceipt(receipt, 'sigstore');
  assert.equal(sigstore.kind, 'hashedrekord');
});

test('checkMultiSource Belnap FOUR and surface join + DerivedOp::Plus in WASM', async () => {
  const vocab = `period p
  covers 2026
  name en "2026"

universe cities
  from "c"
  join "s" on st = code prefix "st_"
  key id
  label st_name
  size 1
  name en "cities"

measure v
  from "c"
  value v
  unit "pts"
  during p
  name en "v"

measure dv
  is v + v
  unit "pts"
  name en "double"
`;
  const claims = `claim c1
  dv of "Salvador" in cities is 20
`;
  const out = await checkMultiSource(claims, {
    ibge: { c: [{ id: 1, st: 'BA', v: 10 }], s: [{ code: 'BA', name: 'Salvador' }] },
    tse: { c: [{ id: 1, st: 'BA', v: 25 }], s: [{ code: 'BA', name: 'Salvador' }] },
  }, { vocab });
  assert.equal(out.ok, false);
  assert.equal(out.summary.both, 1);
  assert.equal(out.verdicts.c1.verdict4, 'both');
});

test('readTables (with total & order by), readFigures (box/diverging), and readDossiers in WASM', async () => {
  const src = `psefo report

  table of all cities order by reading desc as ranking
    en "Cities ranked"
    words city en "City"
    column reading decimals 1 en "Share"
    with total en "Total"

  figure shows reading by city as diverging
    en "City shares"
    words city en "City"

  dossier of all cities order by reading desc
    en "City profiles"
    first "Beta"
    words city en "City"
    field reading decimals 1 en "Share"

  en
    See every city.
`;
  const tbls = await readTables(src, { loans: CITIES_ROWS }, { vocab: CITIES_VOCAB });
  assert.equal(tbls.report[0].length, 5);
  assert.equal(tbls.report[0][0].name, 'Beta');
  assert.equal(tbls.report[0][4].total, true);

  const figs = await readFigures(src, { loans: CITIES_ROWS }, { vocab: CITIES_VOCAB });
  assert.equal(figs.report[0].length, 4);

  const doss = await readDossiers(src, { loans: CITIES_ROWS }, { vocab: CITIES_VOCAB });
  assert.equal(doss.report[0].length, 4);
  assert.equal(doss.report[0][0].name, 'Beta');
});

test('printSlot prints a slot from an entry of the tree', async () => {
  const src = 'claim reading\n  4 cities\n';
  const { numbers } = await tree(src, { vocab: CITIES_VOCAB });
  assert.equal(await printSlot(numbers.reading, '', 'pt'), '4');
  const entry = { kind: 'number', value: 1200000000, decimals: 0 };
  assert.equal(await printSlot(entry, 'in_billions 1', 'pt'), '1,2 bilhão');
  assert.equal(await printSlot({ kind: 'number', value: 73.8, decimals: 2 }, '', 'pt'), '73,80');
  await assert.rejects(() => printSlot(entry, 'abs', 'pt'), /E210/);
});

test('ask answers a question with a claim already proved', async () => {
  const vocab = `period p
  covers 2026
  name en "2026"

universe cities
  from "city"
  key id
  label name
  size 2
  name en "cities"

measure people
  from "city"
  sum people
  unit "people"
  during p
  name en "people"
`;
  const city = [{ id: 1, name: 'Alfa', people: 9 }, { id: 2, name: 'Beta', people: 3 }];
  const text = 'ask first\n  ? is 1st highest of 2 cities by people\n\nask all\n  ? are 1st to 2nd highest of 2 cities by people\n';
  const res = await ask(text, { city }, { vocab });
  assert.equal(res.first.answer, 'Alfa');
  assert.match(res.first.claim, /without_ties/);
  assert.deepEqual(res.all.answer[1], { place: 2, who: 'Beta', value: '3', unit: 'people' });
});
