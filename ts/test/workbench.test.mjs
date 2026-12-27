// The table a reader opens on the site becomes a vocabulary that the kernel reads and answers.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ask } from '../src/index.mjs';
import { LIMITS, csv, lines, table, vocabulary } from '../../docs/workbench.js';

const words = { yes: 'yes', no: 'no', none: 'none' };
const answer = async (name, text, question) => {
  const made = vocabulary(table(name, text), 2026);
  return Object.values(await ask({ 'q.psefo': `${question ?? made.question}\n${made.text}` }, { file: made.data }))[0];
};

test('a CSV answers who is first, with a decimal comma and names that are words of the grammar', async () => {
  const a = await answer('a.csv', '\uFEFFcity;value;sum of all;state\r\nAlfa;1,5;10;N\r\n"Be;ta";2,25;7;N\r\nGama;0,5;3;S\r\n');
  assert.deepEqual(lines(a, words), [['1. Be;ta', '2.25 value'], ['2. Alfa', '1.5 value'], ['3. Gama', '0.5 value']]);
});
test('a group of the rows can be asked, and codes with a zero before stay words', async () => {
  const text = 'code,city,state,n\n0001,Alfa,N,1\n0002,Beta,N,5\n0003,Gama,S,9\n';
  const a = await answer('a.csv', text, 'ask q\n  ? is 1st highest\n  of 2 items in state "N"\n  by n\n');
  assert.equal(a.answer, '0002');
});
test('rows without a name of their own are called by their line, and an empty cell is not zero', async () => {
  const a = await answer('a.jsonl', '{"n":3,"k":"x"}\n{"n":null,"k":"x"}\n{"n":7.50,"k":"x"}\n', 'ask q\n  n of each items\n  is ?\n');
  assert.equal(a.verdict, 'unproven');
  assert.equal(a.answer.length, 3);
  assert.ok(a.answer.some((l) => l.value === undefined && l.why));
});
test('what is not a table, or is too big, is refused', () => {
  const why = (name, text) => { try { vocabulary(table(name, text), 2026); return ''; } catch (e) { return e.message; } };
  assert.equal(why('a.csv', 'a,b\n1\n'), 'shape');
  assert.equal(why('a.csv', 'a,a\n1,2\n'), 'shape');
  assert.equal(why('a.json', '{"a":'), 'shape');
  assert.equal(why('a.json', '[{"a":{"b":1}}]'), 'shape');
  assert.equal(why('a.csv', 'a,b\nx,y\n'), 'numbers');
  assert.equal(why('a.csv', `a\n${'1\n'.repeat(LIMITS.rows + 1)}`), 'big');
  assert.deepEqual(csv('a,b\n"x ""y""\nz",2'), [['a', 'b'], ['x "y"\nz', '2']]);
});
test('5,571 rows answer in time', async () => {
  const rows = Array.from({ length: 5571 }, (_, i) => `City ${i},${(i * 7919) % 5571}`).join('\n');
  const t = Date.now();
  assert.equal(lines(await answer('a.csv', `city,n\n${rows}\n`), words)[0][1], '5570 n');
  assert.ok(Date.now() - t < LIMITS.ms, `${Date.now() - t} ms`);
});
