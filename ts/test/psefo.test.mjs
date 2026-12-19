import test from 'node:test';
import assert from 'node:assert/strict';
import {
  VERSION,
  PsefoError,
  check,
  diagnose,
  format,
  tree,
  recheck,
  verifyReceipt,
  formatDay,
  codes,
  schema,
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
  assert.equal(VERSION, '0.1.0');
  const c = await codes();
  assert.ok(c.E101);
  assert.ok(c.E305);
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
