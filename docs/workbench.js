// The kernel in a worker with a time limit, and a reader's own table turned into a vocabulary. All of it in the browser.
export const LIMITS = { bytes: 5_000_000, rows: 50_000, columns: 40, text: 40_000, ms: 10_000 };

/** The kernel: `call(door, ...args)` answers, or fails with "slow" when it passes the limit. */
export function kernel(onReady, ms = LIMITS.ms) {
  let worker, ready, next = 0;
  const waiting = new Map();
  const start = () => {
    ready = false;
    worker = new Worker(new URL('./psefo-worker.js', import.meta.url), { type: 'module' });
    worker.onerror = () => onReady(false);
    worker.onmessage = ({ data }) => {
      if ('ready' in data) {
        ready = data.ready;
        onReady(ready);
        for (const id of waiting.keys()) clock(id);
        return;
      }
      const w = waiting.get(data.id);
      if (!w) return;
      waiting.delete(data.id);
      clearTimeout(w.clock);
      'error' in data ? w.no(new Error(data.error)) : w.yes(data.answer);
    };
  };
  // the time counts from when the kernel is there, not while it is downloaded
  const clock = (id) => { waiting.get(id).clock = setTimeout(stop, ms); };
  const stop = () => {
    worker.terminate();
    for (const w of waiting.values()) { clearTimeout(w.clock); w.no(new Error('slow')); }
    waiting.clear();
    start();
  };
  start();
  return (door, ...args) => new Promise((yes, no) => {
    const id = ++next;
    waiting.set(id, { yes, no });
    if (ready) clock(id);
    worker.postMessage({ id, door, args });
  });
}

const NUMBER = /^-?(0|[1-9]\d*)(\.\d+)?$/;
const COMMA = /^-?(0|[1-9]\d*),\d+$/;

/** The rows of a CSV: quotes, and the separator its first line has the most of. */
export function csv(text) {
  const head = text.slice(0, text.search(/\r?\n|$/));
  const by = [';', '\t', ','].reduce((a, b) => (head.split(b).length > head.split(a).length ? b : a));
  const rows = [];
  let row = [], cell = '', quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c !== '"') cell += c;
      else if (text[i + 1] === '"') { cell += '"'; i++; }
      else quoted = false;
    } else if (c === '"' && cell === '') quoted = true;
    else if (c === by) { row.push(cell); cell = ''; }
    else if (c === '\n') { row.push(cell.replace(/\r$/, '')); rows.push(row); row = []; cell = ''; }
    else cell += c;
  }
  if (cell !== '' || row.length) { row.push(cell); rows.push(row); }
  return rows.filter((r) => r.some((x) => x.trim() !== ''));
}

/** The table of a file: its columns, and its cells as text, null when empty. Throws the name of the problem. */
export function table(name, text) {
  const clean = text.replace(/^\uFEFF/, '');
  let columns, rows;
  if (/\.(csv|tsv|txt)$/i.test(name)) {
    const [head, ...rest] = csv(clean);
    columns = (head ?? []).map((c, i) => c.trim() || `column_${i + 1}`);
    if (rest.some((r) => r.length !== columns.length)) throw new Error('shape');
    rows = rest.map((r) => r.map((x) => (x.trim() === '' ? null : x.trim())));
  } else {
    let all;
    try {
      all = /^\s*\[/.test(clean) ? JSON.parse(clean) : clean.split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
    } catch { throw new Error('shape'); }
    if (!all.every((r) => r && typeof r === 'object' && !Array.isArray(r))) throw new Error('shape');
    columns = [...new Set(all.slice(0, LIMITS.rows + 1).flatMap((r) => Object.keys(r)))];
    if (all.some((r) => Object.values(r).some((v) => v !== null && typeof v === 'object'))) throw new Error('shape');
    rows = all.map((r) => columns.map((c) => (r[c] === null || r[c] === undefined || r[c] === '' ? null : String(r[c]))));
  }
  if (!rows.length || new Set(columns).size !== columns.length) throw new Error('shape');
  if (rows.length > LIMITS.rows || columns.length > LIMITS.columns) throw new Error('big');
  return { columns, rows };
}

const quote = (s) => `"${s.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`;
const word = (s) => `\`${s.replace(/`/g, "'")}\``;

/** A vocabulary for the table, its rows for the kernel, and questions to begin with. */
export function vocabulary({ columns, rows }, year) {
  const at = (i) => rows.map((r) => r[i]).filter((x) => x !== null);
  const kinds = columns.map((_, i) => {
    const all = at(i);
    if (all.length && all.every((x) => NUMBER.test(x))) return 'number';
    // "12,5": a decimal comma, when every cell of the column is a number and one of them has it
    if (all.some((x) => COMMA.test(x)) && all.every((x) => COMMA.test(x) || /^-?(0|[1-9]\d*)$/.test(x))) return 'comma';
    return 'text';
  });
  const key = columns.findIndex((_, i) => kinds[i] === 'text' && at(i).length === rows.length && new Set(at(i)).size === rows.length);
  let line = 'line';
  while (columns.includes(line)) line = `_${line}`;
  const measures = columns.filter((_, i) => kinds[i] !== 'text');
  if (!measures.length) throw new Error('numbers');
  const groups = columns.flatMap((c, i) => {
    if (kinds[i] !== 'text' || i === key) return [];
    const count = new Map();
    at(i).forEach((x) => count.set(x, (count.get(x) ?? 0) + 1));
    return count.size > 0 && count.size <= 30 ? [{ column: c, count: [...count] }] : [];
  }).slice(0, 5);
  const universe = [
    'universe items', '  from "file"', `  key ${word(key < 0 ? line : columns[key])}`, `  size ${rows.length}`,
    ...groups.map((g) => `  sizes ${word(g.column)} ${g.count.map(([v, n]) => `${quote(v)} ${n}`).join(', ')}`), '  name en "items"',
  ].join('\n');
  const text = [`period the_year\n  covers ${year}`, universe, ...measures.map((m) => [
    `measure ${word(m)}`, '  from "file"', `  value ${word(m)}`, `  unit ${quote(m)}`, '  during the_year', `  name en ${quote(m)}`,
  ].join('\n'))].join('\n\n') + '\n';
  const data = rows.map((r, i) => `{${[
    ...(key < 0 ? [`${JSON.stringify(line)}:${i + 1}`] : []),
    ...columns.map((c, j) => `${JSON.stringify(c)}:${r[j] === null ? 'null' : kinds[j] === 'text' ? JSON.stringify(r[j]) : r[j].replace(',', '.')}`),
  ].join(',')}}`).join('\n');
  const first = word(measures[0]), n = Math.min(3, rows.length);
  const places = n > 1 ? `? are 1st to ${n === 2 ? '2nd' : '3rd'} highest` : '? is 1st highest';
  return { text, data, question: `ask first_ones\n  ${places}\n  of ${rows.length} items\n  by ${first}\n` };
}

/** The lines of an answer: [who, value] of each, or one line alone. */
export function lines({ answer, unit }, words) {
  const said = (v) => (Array.isArray(v) ? v.map(said).join(', ') : v === true ? words.yes : v === false ? words.no : String(v));
  const of = unit ? ` ${unit}` : '';
  if (Array.isArray(answer) && answer.length && typeof answer[0] === 'object') {
    return answer.map((l) => [
      `${l.place ? `${l.place}. ` : ''}${l.who}`,
      l.value === undefined ? (l.why ?? '') : `${said(l.value)}${l.unit ? ` ${l.unit}` : ''}`,
    ]);
  }
  return [[said(Array.isArray(answer) && !answer.length ? words.none : answer) + of, '']];
}
