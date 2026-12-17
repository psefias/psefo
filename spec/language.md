# The language

Psefo, version 0.1. The syntax is in `grammar.ebnf`. Rules marked there with [R] are the newest ones. What is written down but does
not run yet is in section 7.

A claim is what a sentence states, as data. It is evaluated over a fixed version of the data and is `true`, `false` or
`unproven`.

## 1. Text and tree

People write text (`.psefo`); programs read its tree, as JSON (`psefo/1`, from `psefo tree`). They are two notations of one
thing, and `psefo-1.schema.json` is its JSON Schema: reading the printed tree gives the same tree, and printing a text that was read gives its canonical form.

A claim says, in this order: what is stated, of whom, under which condition.

```
claim north.half
  12 of 40 districts in region "North"
  have coverage < 50%
```

`in` names the place and `have` is what is stated. Indentation is two spaces. Keywords are English; names between quotes
are the data's own names.

## 2. Definitions

A claim can only use a measure that says its formula, unit, base, period and data.

| block | defines |
|---|---|
| `period` | the time the datum speaks of, and the date of the data when the source revises it |
| `universe` | a closed set of entities, its size (checked against the rows), and what it lacks |
| `measure` | one value for each entity: formula, unit, base, period, data |
| `term` | a named condition; it cites measures, never another term |

A series is one measure, `during each year`, where `year` is a column of the data. Every use says which point of it,
`enrolled for year 2021`, unless the set itself is made of those points (`"2020" is 1st highest of 4 years by enrolled`).
Without it the claim is refused: adding all the years up in silence is never what a sentence means. Two points are
compared by `change`, from the earlier to the later. A point the data do not reach is `unproven`, even when the measure
says `absent is 0`. In the tree, the `period` of such a measure is `{"each": "year"}` and not a name.

## 3. Type rules

Checked before any datum is read.

| code | rule |
|---|---|
| E101 | a count, a superlative and a rank name their universe |
| E102 | a rank declares `without_ties` or `tied_with` |
| E103 | a claim states something: a limit, a printed number or a relation |
| E104 | a change says points, percent or units |
| E105 | a mean says `simple` or `weighted_by` |
| E201 | both sides of a comparison have the same unit and base |
| E202 | both sides have the same period, except in `changes_by` |
| E203 | every name is defined; the message suggests the nearest one |
| E204 | a name is defined once |
| E205 | the limit can be false for some possible value of the unit |
| E206 | `share_of`: the part is inside the whole |
| E207 | `percent` is not applied to a change between two percentages without saying so: use `points` |
| E208 | a measure each *X* is used over the universe *X*, or aggregated to a place that contains *X* |
| E209 | arithmetic combines columns of the same data and entity; a divisor is never a constant zero |
| E213 | a measure over a column its query rounds says `rounded`, when a claim compares it; where only the values look rounded, the engine warns |
| E210 | a formula is one column or one ratio of sums of columns; the grammar is wider than this rule |

The rules are enforced statically with stable diagnostic codes (`psefo::codes::CODES`, `E001`–`E501`; a code never changes
its meaning): lexical and syntactic checks (`E001`–`E003`, `E101`–`E105`, `E211`–`E213`, `E401`), passage prose parity and
unbacked-number checks (`E301`–`E305`), unified static type and domain checks (`E201`–`E210`), and engine-drift detection
(`E501`). Every refusal during `evaluate` carries its code in `reasons`.

Message format: `file:line code, what is wrong, what to write`. Example:

```
north.psefo:3 E101: "lowest" of which set? Write: of 40 districts in region "North"
```

## 4. Evaluation

1. Arithmetic uses exact values. Rounding happens once, to compare a result with the printed number, half away from zero.
2. Three values: false wins over unknown in "and"; true wins over unknown in "or".
3. A missing row, a null or a zero denominator is unknown, never zero, unless the measure says `absent is 0 because …`.
4. A partial extract can refute, never prove.
5. A column frozen already rounded is the interval it may have come from; a limit inside that interval is `unproven`.
6. A universe whose number of rows differs from its declared size makes every claim over it `unproven`.

| statement | true when |
|---|---|
| `n of N … have c` | the universe has N entities and exactly n satisfy c |
| `all N`, `some`, `no`, `most` | all; at least one; none; more than half (exactly half is not most) |
| `only A, B of N … have c` | the set that satisfies c is exactly {A, B} |
| `A is kth lowest … by m` | k = 1 + how many are strictly lower, and the ties are those declared |
| `A, B are top n … by m` | the first n by m are exactly those, in that order |
| `q is bound` | the quantity is inside the bound |
| `q is bound times q2` | the ratio is inside the bound |
| `q is bound more_than q2` | q has more than q2, and q − q2 is inside the bound |
| `q is 2026-11-18` | the cell of the datum is that day |
| `q is bound share_of q2` | q ÷ q2, in percent, is inside the bound |
| `m of p changes_by d from t1 to t2` | the difference, in the basis declared, is inside the bound |
| `chart "x" shows m of all N …` | every printed cell equals the datum at the printed decimals, and no entity is left out |

The value of a ratio measure at a larger place is the ratio of the sums (the share of a region), never the mean of the
shares. The mean has to be written: `mean share of all districts`.

Summaries of a universe, over the exact values of its entities:

| summary | rule |
|---|---|
| `total` | the sum; for a ratio measure, the ratio of the sums |
| `simple mean` | every entity weighs the same; the word `mean` alone is an error (E105) |
| `mean weighted_by w of m` | sum(w × m) ÷ sum(w); w is a measure over the same universe, never negative, and its sum is not zero |
| `median` | the value in the middle; with an even number, the mean of the two in the middle |
| `percentile p` | linear interpolation: position 1 + (n − 1) × p ÷ 100 in ascending order (the `quantile_cont` of SQL) |

Missing data in a summary: with k entities without a value, the result is the interval between the lowest and the highest
it could take. For `median` and `percentile` the k values go all below or all above the known ones; a `total` and a mean
need every value, else the claim is `unproven`. It is true or false when the whole interval agrees. A missing weight makes the claim `unproven`. Nothing is
dropped in silence: to leave entities out, the claim says `except` or `where`.

`of top n <universe> [in scope] by m` is the first n by m, as one place. A tie across the cut, or an entity without m,
leaves it open: `unproven`. All of a universe is not a top (E201). `total` may be written before a measure; the canonical
text leaves it out.

`highest` and `lowest` are available as interval-sound summaries (`highest share of all cities`, `lowest population of all cities`), and `bottom n` mirrors `top n` (`population of bottom 5 cities by population`). Conditions support Kleene three-valued disjunction (`or`) and parenthesized groups alongside conjunction (`and`); universes and quantities accept `except` exclusions and `where` filters; measures may be derived from other measures (`measure x is a share_of b`, `/`, `-`, with rolling windows `over N col`).

There is no loop, recursion, user function, date of today, random number or network. Nesting has a fixed depth, so every
evaluation ends and the same data always give the same answer.


### A difference between two amounts

```
claim lead.margin
  loans of "Beta" in cities
  is 1_041 more_than
  loans of "Alfa" in cities
```

The side that has more comes first, so the number is always above 0 and there is one way to write it. With the sides the other
way round the claim is false, and the answer shows the difference with its sign. Equal sides are `equal_to`, and a difference
with no size is `higher_than`. Both sides have the same unit, base and period (E201, E202); it is not for shares.

A sentence may still say it from the other side: "Alfa had 1,041 fewer than Beta" has this same claim and prints the same
number. The engine does not read the sentence: that it gives the number to the right side is what a person reads and signs, and
the canonical reading names both sides. Turning the sides makes another claim, and the signature falls.

### Days

A day is written year-month-day in the text and in the data. A measure with `unit "date"` reads one from a column, and a claim
states it: `report_day of region "North" is 2026-11-13`. A cell written in another way is `unproven`, and the reason shows the cell
and the form expected: 04/10/2026 is two days, and none is guessed. A day that is not in the calendar is refused (E003).

`cited file.day 2026-10-29` with its `source` is a day that only the source says. It has no verdict, and `check` counts the cited
days apart, as not checked against the data.

The tree holds the day as it is written. Printing gives it the form of each language (`psefo::day::print`, `day` in WebAssembly):

| language | 2026-11-13 |
|---|---|
| pt, es, fr | 13/11/2026 |
| de | 13.11.2026 |
| en | Nov. 13, 2026 |

## 5. Where the data come from, and the answers

- `database` is one frozen version of the source; `dataset` is one frozen table of it, with the whole query, the number of
  rows and their sha256. The engine does not run the query. `psefo sql NAME` prints it with its `{{PARAMETERS}}` filled.
- `record` is written by the engine only, one block an id, after the claims. No print covers it: recording an answer does
  not change what was proven.
- A record says the verdict, the moment in UTC, the engine, the exact result, the version of the database it ran on, the prints, and the key of every entity the
  claim names, so the tree is the same with the data and without. A name of two places is refused until the claim says
  which one.
- A reader without the data takes values and verdicts from the records. When the claim, a definition or the sha256 of a
  dataset is not the one recorded, the record is `stale` and its verdict is not repeated.
- `signed` in a record is a person who answers for the meaning of the sentence, in one language.
- `queried` is a value, a number or a name, that still has a query of its own instead of a claim.
  `base` says what a share or a rate is counted in: `unit "%"` and `base "total responses"`.
  `ran_at` is when who wrote it ran the query; the moment of the checker is in the record.
- A query may answer a table the book prints whole: the value is how many rows it has, `rows` has them, one list a line, and
  `fills` names the tables of the book they go to.
- `prelude "x"` is what runs before the queries that say `after "x"`. A changed prelude makes their records `stale`.
- `gap` is a number the book still lacks: `gap t "births of 1994 by city" issue "data#12"`. It says what is missing, has no
  value and no record, and is never read as zero.
- `psefo tree --published` leaves out who wrote, who checked and the issue of a gap.

## 6. Prints

A print is the sha256 of canonical JSON (keys sorted, no blanks, text in NFC). Each says what changed, so there are four:

| print | of | leaves out |
|---|---|---|
| claim | the tree of the statement | its id, the layout of the file |
| measures | every definition it reaches: measures, terms, universes, periods, through one another | display names and wordings |
| data | the sha256 of each frozen table it reads | tables it does not read |
| text | the sentence of one language and the canonical reading: the `pair` the signature has today | the other languages |

The **proof print** is the sha256 of the first three and the version of the engine. Equal proof prints have equal
answers, so nothing is computed again; a reader with the same data and engine can compute it and compare. A print says
that nothing changed, never that the statement is true. The print of a table decides only what is computed again, never
what is revised: one row corrected touches every claim over that table, and most of them give `same`. What
decides is the answer: the verdict, the exact value and the names (who is in, who ties, who is missing).

## 7. Passages, movements, derived measures, and recheck

All blocks defined in `grammar.ebnf` are implemented and verified by the conformance suites:

- multilingual passages (`psefo`, `section`, `figure`, `import`) with prose span and loose-number checks (`E301`–`E305`);
- series movements (`rise in`, `fall in`, `change in`, `from the previous <col>`) and movement comparisons;
- derived measures (`share_of`, `/`, `-`, and rolling windows `over N <col>`);
- incremental recheck, causal provenance (`claim`, `measures`, `data`, `engine`, `unknown`), engine drift (`E501`), and passage revision propagation (`conformance/recheck.json`).

## 8. What it is not

It proves no theorem: it checks finite data. There is no loop, recursion, user function, date of today, random number or
network, so every evaluation ends and the same data always give the same answer.
