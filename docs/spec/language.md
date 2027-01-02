# The Psefo Language (`psefo/1`)

**Version:** `0.22.0` · **Concrete Syntax:** `spec/grammar.ebnf` · **Normative RFC:** `spec/STANDARD.md`

A **claim** is what a quantitative sentence states, written as structured data. It is checked deterministically over a frozen version of tabular data and evaluates to `true`, `false`, or `unproven`.

---

## 1. Dual Notation: `.psefo` Text and Canonical JSON Tree

People write `.psefo` text; programs consume its canonical JSON tree (`psefo/1`, via `psefo tree`). Both represent the exact same structure governed by `spec/psefo-1.schema.json`: parsing a formatted document yields the identical tree, and formatting a parsed tree yields canonical two-space indentation.

A claim states, in order: **what is asserted**, **over which set**, and **under what condition**.

```psefo
claim north.half
  12 of 40 districts in region "North"
  have coverage < 50%
```

Keywords are English; quoted names (`"North"`) are the dataset's own entity labels. Indentation is strictly two ASCII spaces per level.

---

## 2. Definitions

Every measure referenced by a claim must declare its formula, unit, base, period, and frozen source table.

| Block | Defines |
|---|---|
| `period` | The time span a datum refers to, plus optional revision date metadata |
| `universe` | A closed set of entities, optional bounded `N:1`/`1:1` `join`s, declared `size` (verified against row count), key, and label columns |
| `measure` | A base column value (`from`, optional `join`s, `value`, `unit`, `during`) or derived measure (`is a (share_of \| / \| + \| -) b`, rolling `over N col`) |
| `measure … count_distinct COLUMN` | How many values the column has, each counted once. Over many places it counts all of their rows together, and is not a sum. An empty cell leaves it `unproven`; of a `partial` extract it gives the least there are |
| `measure … unit "text"` | A name or a code instead of an amount. The unit is exactly `"text"`: only then may a claim say `is "…"`, `among "…"`, `is equal_to` or `is different_from` another text |
| `term` | A named reusable boolean condition citing measures (never another term) |
| `database` / `dataset` | Frozen snapshot metadata, extraction SQL (`psefo sql`), row count, table SHA-256, the `control total` somebody else published, and the `public` source the reader is told |
| `named` | Names that carry a number of their own (`named "BR-101", "covid-19"`), which the texts say without a claim |
| `kind` / `relation` / `thing` | Things with a name of their own, as a law or a party, how one relates to another, and the source that says so ([below](#things-and-how-they-relate)) |
| `pronunciation` | How a name is spoken in a video ([below](#how-a-name-is-spoken)) |
| `book` / `part` / `section` | The order of a book, its parts, and the title and the question that open each chapter |
| `psefo` / `figure` / `table` / `panel` | Multilingual editorial passages binding `{claim_id}` slots to verified claims across languages |

A filter may search a piece of a text: `in state "A", name contains "sao"` finds "São João" and "SAO PEDRO", capitals and accents aside. Nobody declares the size of a search: Psefo asks that the set where it looks be whole (the universe, or the rest of the filter, with its declared size), and that each one there has the text to be searched. A search that finds nobody proves nothing, not even "all of them".

Of a set where nobody is, "all", "no" and "most" are `unproven`: of nobody, anything would be so. `except` names who is in the set; one who is not there cannot be left out.

A **time series** is a measure declared `during each year` (where `year` is a data column). Every use must specify a point (`enrolled for year 2021`) or a movement (`rise in` / `fall in` / `change in ... from year 2024 to year 2025`, or `from the previous year` including `%` bounds), unless the universe itself ranges over those time points. Missing series points evaluate to `unproven`, even when `absent is 0`.

### Things and How They Relate

A law has many spellings and is one law. `kind` says how a sort of things is written, `relation` how one may relate to another, and `thing` names one of them, with its source. They may be in a file that every book imports, or in a [package](#packages).

```psefo
kind mp
  name pt "Medida Provisória" en "Provisional Measure"
  short "MP"
  number pt "nº" en "No."

relation alterou
  from mp to mp
  says pt "alterou" en "amended"
  inverse alterada_por pt "foi alterada pela" en "was amended by"

thing mp_x is mp "1.000/2020"
  source "Diário Oficial da União"
  alterou "Medida Provisória 900/2019"

thing mp_y is mp "900/2019"
  source "Diário Oficial da União"
```

| Slot | In Portuguese | In English |
|---|---|---|
| `{mp_x}` | MP 1.000/2020 | MP 1.000/2020 |
| `{mp_y in_full}` | Medida Provisória nº 900/2019 | Provisional Measure No. 900/2019 |
| `{mp_x.alterou.mp_y}` | alterou | amended |
| `{mp_y.alterada_por.mp_x}` | foi alterada pela | was amended by |

- "MP 900/2019", "Medida Provisória nº 900/2019" and "medida provisória 900/2019" are one thing, in any language, and so is what its `also` says. Two things with one spelling are refused (`E204`).
- A relation is written once, from its first side; the other side is the same relation, and a language may use either. One that nobody declares, or that is said the wrong way round, is refused (`E303`); one between things of other kinds too (`E209`).
- **What a relation says of itself** comes last in it, in this order. Things that do not keep it are refused, with the two that do not agree:
  - `symmetric`: a border is written from one side, and is there from both, in the slots and in the tables. It has the same kinds on both sides, and no `inverse`.
  - `one_at_a_time`: a thing has at most one on a day (`E204`). Each ends before the next one begins, so a line with no dates is the only one.
  - `no_cycle`: nothing comes back to itself by it (`E003`).
- **What a line of a relation says** comes after its things, in this order: `as "observer"`, `from 1973-01-01`, `until 2020-01-31`, and under it `source`, `link`, `accessed` and `note`. A membership, a currency and a capital change, and each has its own act:

  ```text
  thing harbor is country "Harbor"
    source "Gazette"
    member_of union from 1973-01-01 until 1992-12-31
      source "Treaty of 1972"
    member_of union from 2007-10-01
    capital inland as "legislative"
  ```

  A relation has one line that says nothing, with all its things, and any number of lines that say something. The same two may be joined again at another time or as something else, and not twice at one time (`E204`). A line has one `source`: a second act goes in a `note`, or in a line of its own.
- Where a kind has things, one typed by hand is refused, with the slot to write (`E307`). A book without things has nothing to change. A name that is no thing, as a street called "Lei 5", is declared with `named`. A number is one of a kind only where the kind has `number` or things that start with one: "um estado 2 vezes maior" is not a state. And a name keeps its capital: "um partido novo" is not the party "Novo". A number alone, as "art. 5", may be of any law: a part that came with a package is asked for only where its law is in the text.
- **A part of a thing** says what it is a part of: `thing art_11b is artigo "11-B" of lei_11445`. `{art_11b}` prints "art. 11-B" and `{art_11b in_full}` "artigo 11-B da Lei 11.445", with the word the kind of the law gives: `of pt "da" en "of"`. Two laws may have an article 5; one law has one.
- **A name that is not its kind and its number**: `thing ibge is orgao "IBGE"`, and under it `full pt "Instituto Brasileiro de Geografia e Estatística" en "…"`. `{ibge}` prints "IBGE" and `{ibge in_full}` the whole name. In a language that `full` does not have, `in_full` is refused (`E301`).
- **What goes before one name** may be another than what its kind has: `of pt "da"` in Bahia and `of pt "do"` in Paraná. It comes after `full`, and before `also`.
- **Two of different kinds may have one name**: a city and the country around it, a language and a country. Each has its slot, what is typed by hand is looked for with the word of its kind, and the end of a relation is the one of the kind it goes to. Two of one kind may not (`E204`), unless they are of other times.
- **Two of other times may have one name**: the party "PSD" that has `until 2003-02-11` and the one that has `from 2011-09-27`. Each has its slot. With no dates, or with dates that cross, they are refused (`E204`); a relation that says such a name by its spelling is refused too (`E203`).
- **When it was, and what a reader of the catalogue has to know** go under its source, in this order: `from 1980-06-30`, `until 2017-12-19`, `deprecated use NAME because "…"`, `note "…"`.
  - `from` and `until` are of the thing, in the world: the first day and the last. One with no `until` still is. A book may say one that ended, with no warning.
  - One that was, stopped and was again has a line for each time, in order: `from 2017-01-20 until 2021-01-20`, and under it `from 2025-01-20`. Each time but the last has its `until`, and none begins before the one above ended (`E003`). `on DAY`, a value of a year, and who may have the same name look at each of them.
  - `deprecated` is of the name, in the catalogue: a text that says it has a warning of the kind `deprecated`, with the line and the name to say in its place. The book still compiles. `use` may be left out; `because` may not.
  - `note` may come more than once. No text prints it. `psefo tree` has all of these under `things`.
- **A picture of it** goes under its notes: `image "https://…/photo.jpg" credit "…" license "CC-BY-4.0" sha256 "…"`. Who made it, what it may be used for and the print of the file are needed (`E103`); `shows pt "…" en "…"` says what it shows to who does not see it. A flag and the arms are two lines. The package keeps the address, and not the file. Psefo does not open it: who shows a picture compares its print first, because what is at an address may change. A thing is proved by its `source`, and never by its image.
- **Another volume** says which book it is: `thing teto is volume "10"`, and under its source `book teto_gastos_10_anos`. `psefo check … --shelf DIR` reads what the books in that folder say of themselves, and refuses a book that is not there (`E203`) or that has another number in its series (`E210`).
- **A chapter of this book** needs no declaration: `{chapter SECTION}` prints its number, counted in the order of the book, and the words around it are of the text: "os capítulos {chapter solo} e {chapter agua}". A section that is not there is refused (`E303`), and one in no part too, which has no number (`E306`).
- `psefo tree` has the words in place of these slots, and the things, with each end of a relation by its name, under `things`. A program in Rust that prints the book from its document, and not from the tree, asks `psefo::book::words` for it.
- The compiler proves that the text says what is declared, and not that the law says it: that is for the source, and for who reads it.

### A Table of Things

A code in a table is a word for the program: with one digit changed, it is another place and nobody sees. `of` after the `key` of a universe says what its entities are:

```psefo
import library.places.city

universe cities
  from "cities"
  key code of city
  label name
  size 5571

claim busy
  population of harbor_s in cities
  is > 1000
```

- Each key of the rows is a thing of that kind, by its name, by what it is, or by a spelling after `also`. One that is none is refused (`E406`), and so is one whose label is the name of another thing. Many kinds have "," between: `of city, capital`.
- The rows may have fewer things than there are. `size` says how many they have.
- The things are the ones of the book, and all of the package the kind came from. `import library.places.city` brings the kind and no thing, and is enough.
- A claim may say an entity by the name of the thing, `harbor_s in cities`. The name that is not there is refused with the nearest one (`E203`). A spelling that two things have asks which (`E211`).
- A value of a time when the thing was not there yet, or no more, is refused (`E202`): the thing has `from` and `until`.
- Without `of`, a key is what it was: any word or number.

### Questions About Things

What a package says can be asked, with no table of data. `from things KIND` is a table with a row for each thing of the kind, and every claim and question of the language may read it:

```psefo
import library.club.membership

universe members
  from things membership
  key who of person
  label who.is
  size 2

measure team
  from things membership
  value in_team.is
  unit "text"
  during always

measure team_then
  from things membership on 2020-05-10
  value in_team.is
  unit "text"
  during that_day

ask who_was_in_blue
  only ? of 2 members
  have some row (team is "Blue")

ask where_was_ana
  team_then of ana in members
  is ?
```

| Column | What it has |
|---|---|
| `id`, `is` | the name of the thing, and what it is |
| `also` | its other spellings; a code of the rows is joined by any of them |
| `from`, `until` | its first day and its last; with `on DAY`, those of the time that has the day |
| `of`, `of.is` | what it is a part of: the name, and what that is |
| `RELATION`, `RELATION.is` | the other end, where no thing of the kind has more than one; with `on DAY`, more than one on that day |

- **`on DAY`** keeps what was on that day, the first and the last included. A thing that does not say when it began is there, and so is one that does not say when it ended.
- **`from relation NAME`** is a row for each two things that it joins, with `from`, `from.is`, `to` and `to.is`. When a line of the relation says more, there are `as`, `since`, `until` and `source` too, empty where a line does not say. It is for a relation that one thing has with many, as a law that amends three.
- **`from paths NAME`** follows a relation as far as it goes: a row for each two things with a way between them, and in `steps` the least number of relations in it. `from paths merged_into, absorbed_by` follows any of them at each step. A way that comes back to where it was ends there. With `on DAY`, every thing on the way was there that day, and so was each relation. Two million rows are the most (`E401`).
- **A table of data takes what the things say**: `join things city, capital on code = also prefix "city."` gives each row the thing that its code names, and `join things state on city.of = id prefix "state."` goes one step more. The largest cities of a region are asked so, of rows that have no region. Many kinds have "," between.
- The print of a record is of these rows too: it changes when the package does.
- A question of this kind only needs no `--data`. The answer is what the catalogue says, and not that nobody else was there: that is for its source.

The program proves that the place exists and that the row is of it. That the number of the row is right is for its source.

### An Indicator Over Time

`series` gives the things of a kind a value at each date, and each value may have a source of its own:

```psefo
series population of city
  unit pt "habitantes" en "people"
  each year
  source "Census"
  link "https://example.org/census" accessed 2026-12-01

  harbor
    2010 1000
    2022 1250
    2025 1300
      source "Estimates of 2025"
      link "https://example.org/2025" accessed 2027-01-02
      note "an estimate, and not a count"

psefo how_it_grew
  en "There were {harbor.population.2022} people, {growth}% more than in 2010."

  claim growth
    rise in percent
    from population for year 2010 of harbor
    to population for year 2022 of harbor
    is 25%
```

- **`{harbor.population.2022}`** in a text is the value, and takes what a number takes: `{harbor.population.2022 in_millions 1}`. In the tree it is a number that is `cited`, with the source, the link, the day it was read and the notes of that point.
- **A series is a measure and a universe with its name**, and every claim and question may read it. Of one thing there is no need to say `in`: `population for year 2022 of harbor`. `from series population` gives its rows to a universe or a measure of the book, with `id`, `is`, the date, `value`, `source` and `link`.
- **`each`** is `year`, `month` or `day`, and the dates are written so: `2022`, `2022-03`, `2022-03-01`. An indicator with one value is a series with one date. A unit in `%` says its `base`.
- **A point with no source** has the one of the series. With none in either, it is refused (`E103`). A date that is not there is not decided, and a text that says it is refused (`E203`).
- **What is computed of a series cites where its values are**: the source of the two points, each once. When they are two, as a count and an estimate, `check` warns, and a `note` in the claim says why they may be put side by side.
- **In a package**, a series is imported by its name, with the things it is of: `import library.city.population`. A version with a value that was revised is a new version; one that loses a date or changes the unit breaks who reads it, and changes its first number.

The values are in the text, so a series is for what people read and check by hand. A table with thousands of rows is a dataset. The program proves what is computed of the values. That a value is right is for its source.

### How a name is spoken

A voice reads "IPCA" wrong if nobody says how it is read. `pronunciation` says what is written for the voice, in each language:

```psefo
pronunciation IPCA
  say pt "i~pê~cê~á" en "I-P-C-A"
  by author
  because "letter by letter"

pronunciation Ideb
  say pt "idéb"
  also "IDEB"
  proposed
  because "as a word"
```

The name is found as it is written, and by the spellings after `also`: "SIM" is an acronym and "Sim" is a word. `~` joins the pieces of one spoken word. `by NAME` is who heard it and approved; `proposed` is that nobody did yet.

`psefo narration FILE... LANGUAGE` gives what to record of each `video`: the caption of each scene, in the order of `contains`, with the numbers of its claims and each name as it is spoken. `--json` has the text beside what is said.

| Case | What the program says |
|---|---|
| a word in capitals, of two letters or more, with no pronunciation in the language | `E203`, with what to write |
| two pronunciations of one spelling | `E204` |
| a pronunciation that is `proposed` | a warning, and the text is given |
| a scene with no caption in the language | `E103` |

Only `narration` asks for them: a book, and a video that nobody narrates, compile without any. A number stays in digits. The pronunciations are in `psefo tree`, and not in a published tree. The program proves that the text for the voice follows what was approved. That it sounds right is for a person to hear.

---

## 3. Complete Static Diagnostic Table (`E001`–`E701`)

All static rules (`E001`–`E401`, `E601`–`E602`, `E610`, `E612`–`E613`) execute **before reading any data row** (`E402`–`E404`, `E604`–`E607`, and `E611` validate frozen digests, dataset controls, chart invariants, map keys, editorial verdicts, and video scene semantics). Every refusal carries its stable code in `reasons` and follows `file:line CODE: what is wrong — what to write`:

```text
north.psefo:3 E101: "lowest" of which set? Write: of 40 districts in region "North"
```

| Code | Class | Normative Condition Enforced |
|---|---|---|
| `E001` | Lexical / Syntax | Invalid token, stray character, unclosed string, or off-side indentation violation |
| `E002` | Lexical / Syntax | Invalid or unresolved `import` path or unsupported top-level block structure |
| `E003` | Lexical / Syntax | Non-existent Gregorian calendar date literal (e.g. `2026-02-30`), invalid sha256, or impossible literal value |
| `E101` | Completeness | Missing comparison universe on a count, superlative, or ranking claim |
| `E102` | Completeness | Ranking omits explicit tie policy (`without_ties` or `tied_with`) |
| `E103` | Completeness | Claim omits a verifiable assertion (bound, value, source, reason, or query) |
| `E104` | Completeness | Change claim omits unit basis (`points`, `percent`, or `times`) |
| `E105` | Completeness | Mean omits weighting (`simple mean` or `mean weighted_by w`) |
| `E201` | Type & Domain | Incompatible measure units or bases across a comparison, or `%` applied to a non-percentage unit |
| `E202` | Type & Domain | Incompatible time periods across a comparison, or change/movement not moving forward in time |
| `E203` | Type & Domain | Reference to an undefined measure, universe, period, or term (suggests nearest match) |
| `E204` | Type & Domain | Duplicate identifier, property, or limit definition |
| `E205` | Type & Domain | Vacuous or impossible bound for the declared unit domain |
| `E206` | Type & Domain | `share_of` requires compatible non-ratio quantities of the same measure |
| `E207` | Type & Domain | `percent` applied to a change/movement between two percentages without declaring `points` |
| `E208` | Type & Domain | Measure grain mismatch, missing scope size, or missing series point |
| `E209` | Type & Domain | A name, a date or an amount used as another of them (`is "…"` and `is different_from` need `unit "text"`), invalid row composition, or direct/indirect derived-measure cycle |
| `E210` | Type & Domain | Claim entry shape mismatch or undecided `{slot}` precision/scale modifier |
| `E211` | Type & Domain | No entity with that name, or ambiguous entity name requiring explicit key |
| `E212` | Type & Domain | Declared set size disagrees with universe vocabulary size |
| `E213` | Type & Domain | Pre-rounded source column compared without declaring `rounded` on the measure |
| `E301` | Passage Integrity | A language in a passage or book front matter is missing a translation, span, or cross-reference present in another language |
| `E302` | Passage Integrity | Paragraph count mismatch across language branches of the same `psefo` passage or `scene` caption |
| `E303` | Passage Integrity | Passage slot, modifier, panel, verdict, or `{table}`/`{figure}` reference names an unknown identifier |
| `E304` | Passage Integrity | Claim declared inside a `psefo` or `scene` block is never referenced by any text, table, panel, or verdict |
| `E305` | Passage Integrity | Unbacked literal number appearing in prose outside a verified `{slot}` binding or `named` declaration |
| `E306` | Passage Integrity | A `{table}`, `{figure}` or `{chapter}` reference points outside chapters, which has no chapter number |
| `E307` | Passage Integrity | A `thing` that is declared, a law for one, is typed by hand in a text instead of said by its slot |
| `E308` | Passage Integrity | Words bound to a claim, `{growth: almost tripled}`, say what the claim does not prove, or what no claim can |
| `E309` | Passage Integrity | A conclusion by a rule, `concluded ID by RULE from a, b`, and its statements do not have the form that the rule needs |
| `E401` | Bounds | Numeric literal, percentile, window, fps, or decimal exponent exceeds supported safe bounds |
| `E402` | Snapshot Integrity | Frozen dataset or documentary artifact SHA-256 mismatch (`check`, `recheck`, `record`, `recheck_diff`) |
| `E403` | Tables & Figures | A `table`, `figure`, or `dossier` cannot be read from the frozen rows (missing column, cut on a tie, missing `decimals`) |
| `E404` | Control Totals | Frozen rows violate a `control total` or `control every` guard on their dataset; no claim of the book is answered |
| `E405` | Computed Rows | A computed `dataset` read other rows than its base has now (`reads "…" print "…"`): compute it again |
| `E406` | Typed Key | A key of the rows is no thing of the kind its universe says (`key code of city`), or is another than its label names |
| `E501` | Provenance Drift | Level-3 engine drift: all recorded prints and engine version match, yet the fresh verdict diverges |
| `E601` | Book Compilation | Book compilation metadata is invalid or incomplete (`format`, `kind`, `outputs`, or chapterless section outside a part) |
| `E602` | Book Compilation | Two compiled identifiers collide after normalizing underscores (`_`) to hyphens (`-`) |
| `E604` | Visual Invariants | A `figure` violates a visual invariant of its drawing form (negative value in non-negative chart, non-numeric axis, or empty distribution) |
| `E606` | Geographic Keys | A geographic map key does not match the declared map (`br-uf` 2-letter UF, `br-municipality` 7-digit IBGE) |
| `E607` | Verdict Parity | An editorial `verdict` state contradicts the evaluated verdict of its backing statement |
| `E610` | Video Compilation | `video` or `scene` block is missing a required property for its format, narration, or scene kind |
| `E611` | Video Semantics | Video scene semantic invariant failed (verdict state mismatch, `method` `part > whole`, or unknown `city` entity) |
| `E612` | Video Cues | A callout or limit `cue` phrase does not appear in the scene `caption` for that language |
| `E613` | Video Sources | A data-bearing video scene lacks a `public` dataset source or declares an invalid Brazilian UF |
| `E701` | House Words | A text prints a word that a `house` block says is never printed |

---

## 4. Exact Rational Evaluation & Kleene Three-Valued Logic

1. **Exact rational & affine arithmetic:** all calculations use arbitrary-precision reduced rationals (`BigUint`/`Rat`, zero `f64`). For pre-rounded measures combined via `+`, `-`, rolling windows `over N`, means, differences, and comparisons, exact rational **Affine Arithmetic** (`AffineRat`) tracks shared cell noise symbols $\varepsilon_i$ so correlated dependencies cancel identically ($x - x = 0$). Decimal rounding (`half away from zero`) occurs at most once, at the comparison boundary (and `exact` vs `decimals N` are distinguished in canonical prints).
2. **Kleene three-valued & Belnap four-valued logic:** single-source claims evaluate under Kleene $\mathbb{K}_3$ (`false` dominates `unproven` under `and`; `true` dominates `unproven` under `or`, with parenthesized boolean grouping). Multi-source adjudication (`psefo check --source NOME=DIR...`, MCP `psefo_check_multi_source`, and SDK `check_multi_source`) aggregates corroborating/conflicting snapshots under Belnap $\mathcal{FOUR}$ (`true`, `false`, `unproven`, `both`).
3. **Missing data & deterministic `join`s:** missing rows, `null` cells, or zero denominators yield `unproven` (never `0`) unless the measure declares `absent is 0 because "…"`. Declarative `join "right" on left_col = right_col [prefix "p_"]` clauses perform bounded left equi-joins requiring unique right keys (duplicate right keys or unprefixed column collisions evaluate to `unproven` cleanly without Cartesian blow-up), and every joined table hash is pinned inside `print data`.
4. **Pre-rounded intervals:** columns frozen already rounded to `N` decimals propagate exact closed intervals `± 1/(2·10^N)` across signed arithmetic (`+`, `-`, `*`, `/` for zero-free divisors). Any boundary falling inside the interval yields `unproven`.
5. **Universe size check:** if the frozen table row count disagrees with the universe's declared `size`, claims over that universe evaluate to `unproven`.

| Statement | True When |
|---|---|
| `n of N … have c` | Universe has `N` entities and exactly `n` satisfy `c` (supports `%` counts when `total > 0`) |
| `all N`, `some`, `no`, `most` | All; at least one; none; strictly more than half |
| `only A, B of N … have c` | The set satisfying `c` is exactly `{A, B}` |
| `A is kth lowest/highest … by m` | Rank `k = 1 +` count strictly better, and ties match `without_ties` / `tied_with` |
| `q is bound` | Quantity falls inside the bound (`exact` or rounded to declared decimals) |
| `q is bound times q2` | Exact ratio `q / q2` falls inside the bound |
| `q is bound more_than q2` | `q > q2` and `q - q2` falls inside the bound; with a `%`, `100 · (q - q2) / q2` does |
| `q is bound less_than q2` | `q < q2` and `q2 - q` falls inside the bound; with a `%`, `100 · (q2 - q) / q2` does |
| `rise in / fall in percent from q1 to q2 is bound` | `q2` is above (`rise`) or below (`fall`) `q1`, and the change, without its sign, falls inside the bound. `in points` too; the two may be of two columns |
| `q is bound share_of q2` | `100 · q / q2` falls inside the bound |
| `q is "A"` | The text of the cell is exactly `A`; the measure has `unit "text"` |
| `q is equal_to q2`, `q is different_from q2`, both `unit "text"` | The two texts are the same, or are not. A tie of names is equal only to a tie of the same names |
| `… have m is equal_to m2`, `… have m is different_from m2` | The same, of the two texts of each entity |
| `q is 2026-11-18` | Cell matches ISO 8601 date exactly |
| `rise in / fall in / change in m …` | Movement between two series points (or `from the previous col`, including `%`) matches |

### Comparing Two Texts

```psefo
claim stock.up_to_date
  all 87 items
  have made_with is equal_to current

claim lamp.up_to_date
  made_with of "Lamp" in items
  is equal_to current of "Lamp" in items
```

Both measures have `unit "text"`, the same base and the same period (`E209`, `E201`, `E202`). Texts are compared as they are written, capitals and accents included, and have no order: `higher_than` and `lower_than` are refused. An empty cell is neither equal to a text nor different from it: that entity is not decided, and the claim is `unproven` unless another entity settles it. A set has no single text, so what is said of many entities goes after `have`.

### Questions

A question is a claim with one `?` in the place of what is not known. `psefo ask FILE... --data DIR` answers every `ask` of the files.

```psefo
ask alfa.population
  population of "Alfa" in cities
  is ?

ask first
  ? is 1st highest
  of 6 cities
  by population
```

| Asked | Written | Answer |
|---|---|---|
| How much | `population of "Alfa" in cities is ?`, `total population of all cities is ?` | a number, a name or a day, as the measure is |
| How much more, how many times, what share | `A is ? more_than B`, `is ?% more_than`, `is ? times`, `is ?% share_of` | a number |
| How much it changed | `change in percent from A to B is ?`, `fall in points from A to B is ?` | a number |
| How many | `? of 6 cities have population < 1000`, `?% of 6 cities have …` | a number |
| Who | `? is 1st highest of 6 cities by population` | the entity, or all the tied |
| In what place | `"Delta" is ? highest of 6 cities by population` | the position |
| Which ones | `only ? of 6 cities have population > 5000` | the list, which may be empty |
| The first ones, with their values | `? are 1st to 5th highest of 6 cities by population` | a line for each: place, who, value |
| Many measures at a time | `population and income of each cities is ?`, `? are 1st to 5th highest of 6 cities by population with income and area` | a line for each, with the value of each measure or why there is none |
| Who has a piece of a name | `only ? of cities in name contains "harb" have population > 0` | the list |
| The value of each one | `population of each cities in state "X" is ?` | a line for each: who, value |
| Is it so | `all 6 cities have population > 100`: any statement, without `?` | true or false |

- **An answer is a proved claim.** What the data give fills the place, and the claim it makes goes through the verifier. Only a claim that is `true` is an answer, and it comes with it, ready to be kept.
- **No answer is said, with its reason.** `unproven` when the data do not decide it: one entity without a value leaves open who is first. `false` when the question supposes what is not so: the fall of what rose, the 2nd place when two are tied at the 1st.
- **Decimals:** the ones the data were stored with, or all that the value has; a value that does not end has 4, or fewer when a range has no more in common. `is ? decimals 1` asks for one.
- **Ties** are not written in a question about a place: the answer says them.
- **An answer of many lines** is as many proved claims: the place and the value of each. Who is tied at the last place comes too, so 1st to 5th may bring six. In `of each`, who has no value stays in the list with the reason, and the answer is `unproven` as a whole.
- Questions are not part of the tree, of `check` nor of `record`.

**What cannot be asked.** A question goes as far as a claim does. It gives one measure at a time. With `by change from … to …` the lines say the place, not how much it changed. It does not group by a column that is not a universe, does not ask for a measure or a period that nobody defined, and does not answer why, what will happen, or a question in prose.

### Summaries & Subsets

| Summary | Rule |
|---|---|
| `total` | Exact sum; for ratio measures, ratio of sums (never average of ratios) |
| `simple mean` | Unweighted arithmetic mean (`mean` alone is refused with `E105`) |
| `mean weighted_by w of m` | `sum(w · m) / sum(w)` with non-negative weights and non-zero total weight |
| `median` | Middle element (or mean of middle pair for even `n`) |
| `percentile p` | Linear interpolation at position `1 + (n - 1) · p / 100` (equivalent to SQL `quantile_cont`) |
| `highest` / `lowest` | Interval-sound maximum and minimum over the set |

Universes accept `except` exclusions, `where` filters, `top n`, and `bottom n`. Missing values in `median`/`percentile` produce exact worst-case bounds; missing values in `total`/`mean` yield `unproven`.

---

## 5. Days & Locale Formatting

Dates are written `YYYY-MM-DD` in `.psefo` and frozen Parquet/JSONL cells. Invalid calendar dates fail statically (`E003`); ambiguous cell strings (`04/10/2026`) evaluate to `unproven`. Locale formatting is performed by `psefo::day::print` (and `day()` in `psefo-wasm`):

| Language | Formatted `2026-11-13` |
|---|---|
| `pt`, `es`, `fr` | `13/11/2026` |
| `de` | `13.11.2026` |
| `en` | `Nov. 13, 2026` |

---

## 6. Frozen Data, Records, Prints, and Offline Receipts

- One `database` block may be read twice, from two files that import it, when both say the same; two that differ are refused.
- `from a to b` in a `figure` keeps those points of its `over` column, or of its `by` column when it has no other. A figure may show a measure made of others.
- `database` and `dataset` pin frozen snapshot metadata, SQL extraction queries (`psefo sql NAME`), row counts, and SHA-256 digests without executing live SQL.
- **Parquet dataset storage**: a `dataset` declares `storage "parquet"` (the default) and its rows live in `<name>.parquet` in `--data DIR`, Zstd-compressed, with `psefo:*` footer metadata and column pruning on native targets. `sha256` identifies the file and `rows_sha256` identifies the rows independently of storage. `psefo pack FILE... --data DIR --write` converts file-backed JSONL datasets to Parquet and removes old JSONL files. The storage adapter resolves the declared format, so another adapter can be added without changing claims or book prose.
- `source lake kind bigquery address "project.data.table"` says where rows are kept outside the files, and `from lake` in a `dataset` that its rows are there. Its query names the address as `{{lake}}`. The dataset gives `rows_sha256`, the print of the rows in any order and format: rows that changed in the source are refused (`E402`). The kind is a label: `psefo sources FILE...` says what to bring. `psefo` brings the kinds `bigquery`, `postgres` and `web` (a CSV or JSON file at an https address) with `--host` or `--allow`; for any other kind another program does, and `psefo check FILE... --rows -` checks what it brought. A dataset may have `sha256` too, and then a file and the source answer the same.
- `psefo figures FILE... --data DIR` gives the points of every `figure`, `psefo tables FILE... --data DIR` gives the rows of every `table`, and `psefo dossiers FILE... --data DIR` instantiates every parametric entity profile of a `dossier` (with per-entity fields and filtered figures). Every value is computed directly from the frozen rows as a claim is.
- A `figure` says everything in the words of its reader: the measure by its `name`, the unit by `unit "R$/hab." pt "reais por habitante" en "reais per person"`, its columns by `words uf pt "Estado" en "State"`, highlighted entities by `highlight "Norte", "Sudeste"`, the words of the data by `says "LARGE" pt "Grande" en "Large"`, and a `note`. `check` warns of each one that would reach the reader raw. Words change no print: a record stays as it is.
- `title pt "…" en "…"` in a `psefo` is the heading over its text. `{table place}` and `{figure place 2}` in a text send the reader to a table or a figure of a `psefo`: the number is never typed, because who prints the book counts them. One that is not there is refused (`E303`), one pointing to a `psefo` outside chapters (no chapter number) is refused (`E306`), and one a language leaves out too (`E301`).
- A `figure` of one measure `by` a column is bars; `as line` joins its points along the column (and accepts multiple measures of one unit, `figure shows a and b by year as line`, for multi-series lines); `figure shows a and b by year as area` or `as stacked_bars [normalized]` draws measures of one unit one on another as parts of a whole; `as diverging` draws signed bars (positive and negative); `by col over period from a to b as slope` compares two endpoints; `as box` computes exact rational quartiles (`min`, `q1`, `median`, `q3`, `max`, `count`) per group; `as waffle [columns N]` and `as treemap` show parts of a whole; and `as map "NAME"` / `as symbol_map "NAME"` bind geographic keys (after `as map` or `as choropleth`, `classes 10, 20, 50` says where the colours turn: under 10, 10 to under 20, 20 to under 50, and 50 on) (`br-uf` enforces 2-letter UF codes, `br-municipality` enforces 7-digit IBGE codes, `E606`). Visual invariants (non-negative charts with values `< 0`, non-numeric line/area/slope axes, empty box distributions) are refused by `check` (`E604`).
- `table of all cities [order by <scalar> [asc | desc]] [as lookup [first "Alfa", "Beta"] | as ranking]` supports explicit sorting, interactive one-row-at-a-time lookups, inline ranking bars (`as ranking`), highlighted entities (`highlight ...`), and computed aggregate summary rows (`with total pt "Total" en "Total"`). A lookup has no number in a book, so `{table NAME}` cannot name it (`E303`).
- `with total of all <set> pt "…"` in a table is the total of another set of the same universe, read from its rows: a subtotal, or the whole beside a part. A set with nobody in it is refused (`E403`).
- `table of claims` and `table of words` have rows that are written, after `columns pt "…" pt "…"`, where a language said again begins the next column. In a table of claims `row pt "…" shows a b` names a statement of the same `psefo` for each column. In a table of words `row pt "…" says pt "…" pt "…"` gives the words of each cell, and a number there has to be a slot (`E305`). Every row has a cell for each column (`E103`); `labels` is the head over the titles of the rows. They count among the tables of the `psefo`.
- Shared editorial blocks inside a `psefo` replace hand-typed JSON/Markdown blocks:
  - `promise` (`norm`, `text`, `scope`, optional `urn`) quotes a legal or institutional norm backed by `cited` / `quote`.
  - `verdict` (`statement`, `of <id>`, `state proved | refuted | pending | not_disclosed`, optional `detail`, `rule`, `delta <id>`) binds an editorial verdict box to a real claim or `absence` statement; `psefo check` refuses any `state` that contradicts the evaluated verdict (`E607`).
  - `limits [as steps]` (`badge`, `item <said> because <said> [cue <said>]`) declares what the data cannot establish, guarded against loose numbers (`E305`).
- `dossier of (all | top/bottom N) <set> [order by <scalar> [asc | desc]]` declares a parametric profile template instantiated for every entity of a universe (such as municipality atlases or legislator profiles), with `first`, `field <scalar> [decimals N] [beside median]`, `words <column>`, per-entity `figure` blocks filtered automatically by entity key, `says`, and `note`.
- A `panel` puts numbers side by side: `shows <id> pt "…" en "…"` for statements of the same `psefo`, with an optional `note pt "…" en "…"` (guarded by `E301`/`E303`/`E305` and credited automatically). No number is typed in it, and it is credited as a table is.
- `{law.day}` prints a day in the short form of each language and `{law.day in_full}` in its long form: 1º de janeiro de 2026, January 1, 2026, 1 de enero de 2026, 1er janvier 2026, 1. Januar 2026. Other slots take modifiers, each once, in any order (`{delta in_millions 2 signed}`); an unknown one is refused (`E303`), and one the claim does not decide too (`E210`). `psefo::slot::print` (`print_slot` in WASM, `printSlot` in TypeScript) prints them, and `{id}` alone, so that every reader prints the same digits:
  - **Scale**: `in_thousands`, `in_millions`, `in_billions`, `in_trillions` print the number and the word of the scale; `compact` picks the scale. The word is the one of the language, long or short scale, singular or plural: 1 200 000 000 `in_billions` is "1,2 bilhão", "1.2 billion", "1.2 mil millones", "1,2 milliard", "1,2 Milliarden". `as_percent` prints a fraction as a percentage, 0.0086 as "0,86"; the text writes the sign.
  - **Decimals**: a digit, `{revenue in_billions 2}`. A scale prints one by default; without a scale the claim decides, and the zeros it proves are printed: 73.80 is "73,80".
  - **Once rounded**: a claim that is itself rounded is not rounded again where the digit is in doubt. 1.25 with one decimal is refused, because the true value may be 1.249; `exact`, or one more decimal in the claim, decides it. A number that would print as 0 and is not, and digits after the ones proved, are refused too.
  - **Sign**: `signed` prints the plus. `abs` drops a minus, and is refused on a number that has none: a text that says a fall over a rise does not pass. `fall in percent from … to …` states the fall without a sign and proves its direction.
  - **Place**: `{r place}` prints the place of a claim `… is 2nd highest of …`: "2º", "2nd", "2.º", "2e", "2."; `feminine` for "2ª", and `in_words` for "segundo", up to ten. German, whose word changes with the sentence, and the Spanish "primero" and "tercero", which shorten before a noun, are printed in figures.
  - **Limit**: `{r upper_limit}` and `{r lower_limit}` print the threshold a claim states, `is < 80%` as "80", with a scale too. An interval has both.
- **Video authoring (`video` and `scene`)**: complete data videos are authored solely in `.psefo` without `video.json`, `dados.json`, or `roteiro.json`:
  - `video <id>` declares `written_in`, `format` (`"9:16"`, `"4:5"`, `"1:1"`, `"16:9"`), optional `fps` (default 30), `title`, `style`, `accent`, optional `book <name> [cover "..."] [ratio N]`, explicit `narration none [wpm N] [min N]` or `narration voice provider "..." model "..." voice "..." pace N [style "..."]`, and `contains <scene>, ...`.
  - `scene <id> as <kind>` supports all 18 scene kinds (`hook`, `promise`, `headline`, `number`, `map`, `municipal_map`, `city`, `ranking`, `method`, `verdict`, `limits`, `chart`, `trace`, `windows`, `chat`, `terminal`, `cta`, `closing`), embedded verified claims/figures (including all 28 chart presets such as `race`, `donut`, `pie`, `histogram`, `beeswarm`, `bubble_map`, `spike_map`, `sankey`, `marimekko`, `scatter`, `difference`, `ridgeline`, `pyramid`, `pack`, `partition`, `parallel_sets`, `cartogram`, `hexbin`, `choropleth`), typed per-kind properties (`E610`), semantic invariants (`E611`: verdict state parity, `method` `0 <= part <= sum(whole)`, `city` entity existence), caption cue verification (`E612`: every callout/limit `cue` must appear in the scene's `caption`), and public source / UF validation (`E613`). `psefo tree` emits `videos` and auto-credited `scenes`, and `psefo figures` evaluates scene figures identically to book figures.
- `check` warns of a strong word ("for the first time", "the largest", "always", "because of") in a sentence with no statement behind it, in the five languages, and of a word that says every step of a series ("year after year") when no statement of its sentence compares each point `from the previous` one. It is a warning, never a proof nor a refusal: a sentence without one is not thereby true, and a statement in the sentence may be about something else.
- `check` warns too of a size in words ("half", "a third", "double", "almost all") that no statement of its sentence gives, in the five languages, and of a table or a figure whose limit cuts between two equal rows that nothing else orders. `check --brief` gives the verdicts, the count of each kind of warning and a page of them: `--kind tie`, `--page 2`.
- **Words bound to a claim**: `{growth: almost tripled}` prints "almost tripled", and the book is refused (`E308`) when the claim does not prove it. Whoever writes chooses the words of each language, with their gender and their case: `{growth: quase o triplo}`, `{growth: fast das Dreifache}`. A claim proves:
  - a **size**, from "half" to "ten times", with its side: "more than", "less than", "almost", "about";
  - a **rise** or a **fall**, and with "every year" each step of a series: `all years except 2020 have rise in loans from the previous year > 0`;
  - a **place**: "the largest", "the second largest", from a claim `is 2nd highest of …`. "One of the largest" says no place;
  - **more** or **less than**, **all**, **none**, **most** and "almost all".

  It proves the words and not what the sentence says them of: that "Norte {top: o maior}" is about the North is for who reads it. Any other word stays outside the braces, and so does a number, which has a slot of its own. A word outside that changes what the braces say is refused too: "more than {x: a third}", "did not {x: fall}". A tree has the words with their claim after them, `almost tripled{=growth}`, so who prints a book has nothing to learn.
- `psefo build DIR` says whether the folder of a book compiles, with every error at once: the text, each reference, the file of each dataset and of each picture against its print, every claim against the rows, and every table, figure and dossier. A cell that prints empty although the data have its value is an error too (`check` warns: `lost`). A claim that the book itself says is refuted or pending is no error. A file that no text names is a warning. It writes nothing.
- `psefo build DIR --strict` also refuses a sentence that states something with nothing behind it. What no data prove has a form that says so: `concluded`, `cited`, `unchecked` or `gap`.
- `psefo world DIR` reads every book of a folder as one context. It builds each one, follows each `proved_in` and each volume, and refuses two books with one name (`E204`) and two books that answer one question in two ways (`E210`): the same statement, by the same definitions, over datasets of the same source. It warns when two books froze one dataset at different times, and when they give one thing different relations. A statement is `BOOK.STATEMENT`, and `uses` in the JSON says which ones each stands on. A difference of meaning that no name or definition shows is not found.
- `psefo coverage` says what is behind each sentence of the texts: a claim the data prove, a source, a declaration that nothing proves it, or nothing. A sentence is listed as having nothing behind when it states a number, a year, a size, a movement, a place or a strong word; the program knows words and not meaning, so the list is where to look and not a verdict.
- `psefo why CLAIM` says what a proof rests on (measures, terms, the print of each dataset) and what it takes on trust: that the rows are right, that a column was rounded before, what a missing row means. `psefo trust` gives all that a book takes on trust, its cited and unchecked statements included.
- **A second verifier** proves the claims again with code of its own: `python3 second/verify.py TREE.json DATA --against ANSWERS.json`, from `psefo tree` and `psefo check --json`. It is written in another language, from the standard and not from the engine, so an error of the arithmetic has to be made twice to pass. It takes the tree from the engine: it does not check how a text is read. A form that it does not know is counted and named. Each change of the engine is compared with it over the conformance cases and over claims made at random (`second/test_verify.py`).
- A `book` says of itself what its first pages, its cover and a shop say: `title`, `subtitle`, `author`, `publisher`, `series … volume 4`, `edition`, `published 2026-12-20`, `isbn`, `license`, `credit … names "…"`, `colophon`, `hook`, `blurb`, `highlight`, `fact pt "{cities}" label pt "municípios"` (a number a shop shows, always from a statement), `audience`, `cover`, `cover_alt` (what the cover shows, for who does not see it), `cover_art`, `kind` (`ensaio-dados`, `atlas-territorial`, `guia-indicadores`, `relatorio-tematico`, `coletanea`), `outputs` (`cover`, `html`, `pdf`, `epub`), and the `format` (`WIDTHxHEIGHT`), `style` and `accent` of the tool that prints it. Each text is said in every language of the title (`E301`), numbers come from statements (`E305`), invalid compilation metadata is refused (`E601`), and slug collisions (`_` vs `-`) are refused (`E602`). The tree gives them as `front` and exposes per-psefo `gaps`: the whole book is in its texts.
- `book NAME written_in pt contains opening, part_one, how` gives the order of a book: its `part`s and the `section`s outside them. A `part` has a title in each language and contains sections; a `section` is a chapter, or `as presentation`, `as method` or `as appendix`, and may open with its `question pt "…" en "…"`. A book that says what it contains has every part, section and `psefo` exactly once, and its titles speak every language its texts speak (`E301`).
- `control total population for year 2022 is 203_080_756` in a `dataset`, followed by its own `source "…"`, states a total published outside the data. A SHA-256 proves that the rows are the frozen ones, not that they are right; the control refuses rows that were wrong when they were frozen. The sum is exact, a cell without a value adds nothing, and a wrong total refuses the whole book (`E404`), because a column of one table may already be divided into the columns of another.
- `control total deaths for year 1995 is 81_572 within 3% because "…"` accepts a declared difference from the published total, a percentage of it or a number in the unit of the column; `check` says the difference every time. `control every price <= 200_000` states a limit no row may pass, and `control every cost / houses <= 200_000` one of a column divided by another in the same row; a cost for no house is refused. Both need their `source`, and refuse the whole book (`E404`).
- `public institution pt "…" en "…" survey pt "…" en "…" covers 2022 table "4709"` in a `dataset` says who published it, in the words of each language. The tree gives every `table` and `figure` of a `psefo` its `source` in each language, made from the datasets it reads: nobody types it. A language of the `psefo` that the public source does not speak is refused (`E301`), a name of a file or of an internal table shown to the reader too (`E003`), and `check` warns of a table or a figure whose dataset has no public source.
- `record` blocks are engine-emitted snapshots storing verdict, UTC timestamp, engine version, exact result, entity keys, optional human `signed` attestations, and the four canonical SHA-256 prints:

| Print | Covers | Excludes |
|---|---|---|
| `claim` | Canonical AST of the claim | Claim identifier and source layout |
| `measures` | Transitive closure of referenced definitions | Display labels and localized names |
| `data` | SHA-256 of each frozen table read by the claim | Unreferenced tables |
| `written` (`text`) | Localized sentence paired with canonical reading | Other language branches |

- The composite **`proof` print** hashes `(claim, measures, data, engine)`.
- `psefo recheck` compares archived `record` blocks against fresh evaluations across the 10-status causal lattice and identifies which multilingual passage branches must be revised (`conformance/recheck.json`, `42/42`).
- **`psefo ledger` (`psefo-receipt/1`)** anchors claim prints and verdicts into an append-only RFC 6962/9162 Merkle tree signed with Ed25519 checkpoints, producing self-contained JSON receipts verifiable offline via `psefo ledger verify` or in the browser via `psefo-wasm` (`verify_receipt`).

---

## 7. The Desk: What the People Who Make a Book Keep of It

A book is one text. What used to be in files beside it is a block of the book, and only the frozen rows and the pictures stay outside, each with its print in the text. No claim is made here, no reader sees it, and `psefo tree --published` leaves it out.

| Block | Keeps | What `check` does with it |
|---|---|---|
| `glossary` | The approved form of a term in each language (`entry`), `gloss` when its first use shows the term of the first language or the term stays in it, and the names no language changes (`keep`) | Warns when a translation has none of the approved forms |
| `translation` | For each language, the print of the words it was made from, who wrote it and who reviewed it | Warns when the first language changed after the translation |
| `review` | Who read what, and each `finding` with its `state` | Refuses `ready` with an open finding; warns while one is open |
| `correction` | What the text said, what it says now and why | Warns while the old words are still in the text |
| `question` | What only the author decides, and the answer | Warns while there is no answer: no answer is never a yes |
| `pitch`, `plan` | The book before it is written: its questions and their data, and the size of each section | A `plan` names a section, a part or the book |
| `listing` | Imprint, stage, edition, descriptions, subjects, readers and each product with its ISBN and its accessibility | Refuses an ISBN whose last digit is wrong |
| `jacket` | The lettering of the cover in each language, its colours and its pictures | |
| `collection` | Its titles, authors and license, its books in order, the `volume`s that have no book here yet or the tomes of one, and its shops | |
| `agenda` | The questions the books to come may `ask` of the data, with their theme, data and method | |
| `house` | The words this publisher never prints, or never in a shop (`only listing`) or on a cover (`only jacket`); `exact` is with the same capital letters | Refuses the text (`E701`) |
| `script`, `file` | The code that made a dataset, and a file it was taken from | Refuses a name that is not there; the code is never run |
| `asset` | A picture: print, words for who does not see it, licence, credit | `--files DIR` compares the print of each file and picture |

`psefo translated` writes the `translation` blocks. A translation already told is left as it is, stale or not, until somebody reads it again and says so: `--again TEXT`.

`psefo missing FILE... [--into LANGUAGE]` gives what a book does not say yet in another language, and what it said before its words changed, as segments: an `id` made from the words, the words with the value of each slot (`{1:25,3}`), and the languages that lack them. The same words are asked once. `--like FILE` shows how other books say a short text, when they all agree; `--words N` and `--page N` give it in pages.

`psefo merge FILE... --data DIR --answer FILE [--by NAME] [--write]` puts the answers, `{"id": {"en": "…"}}`, in their places. An answer is refused when its slots or its numbers are not the ones of the source, when it has another paragraph, or when its source changed. A language the book did not speak enters whole or waits, and nothing is written of it. The book is read again before it is written. With `--by`, each text also gets its `translation`.

A `dataset` says `made_by` its script, `reads` each dataset or file it was computed from with the print that had, and whether rows published later belong to it: `latest COLUMN`, or `fixed because "…"`.

When two glossaries have one term, the one of the book and the one of the house, each form is a good one. Terms are compared without case and from the beginning of a word, so an ending (a plural, a case) is still the term. A language that inflects the inside of a word gives each form: `de "Haus", "Häuser"`.

`psefo refresh FILE... --data DIR --new DIR --database NAME` brings new rows, one `NAME.jsonl` or `NAME.parquet` a dataset (`--rows -` takes them from `psefo fetch`, and `--host` reads them from their source). Rows are compared by the columns that name them. New rows without a column of the book are refused. A dataset whose query reads only datasets of the book, or that says what it `reads`, is computed from them: `--run COMMAND` runs its query, in the order of what each one reads, in a folder with `NAME.jsonl` for each name of `PSEFO_READS`; the query is the input, and the rows are the output, one JSON object a line. A dataset nobody computed waits, and a book with one that waits is not written. With `--run`, a dataset without new rows whose query names no dataset of the book is run too, with `PSEFO_READS` empty: the command reads the database, so `--run` alone answers whether the book still equals it. A dataset that was not read is listed with the reason, in `unread` of the JSON, and the exit code is 1: it may have changed. It is one without new rows and without `--run`, without a query, whose query failed, reads a file, reads itself, or reads the book and the database together. `--skip DATASET` leaves one out on purpose. A statement that is one number takes the new value with the same decimals; any other that is not true is listed for a person. `--write` writes the rows, their prints and the values; then run `psefo record`.

A `cited` number is written as a number, `cited rate 40.5`, and each language prints it its own way; its `%` is in the text.

**What somebody said** is a claim over an archived text:

```psefo
claim vow
  quote "We will open every library on Sunday."
  in "session"
  text_sha256 "…"
  said_by "Ana Lima"
  on 2022-03-04
  translated pt "Abriremos todas as bibliotecas no domingo."
```

The words have to be in that text, and so has the name; a text without the name leaves the claim unproven. In a passage `{vow: open every library}` prints words that are a piece of the quote, whole words in the order they were said, with `[…]` for what is left out; other words are refused (`E308`). A language with a translation has to have the words of the translation. The program does not prove that the words near a name are of that person, nor the day, nor that a translation is right: `psefo trust` says each.

**What the writer concludes** names what it is drawn from:

```psefo
concluded closer
  from north, south
  unless strike
  because "the north lends the double with the same number of libraries"
```

`{=closer}` ties it to its sentence. It falls when a statement after `from` is false, unproven, unchecked or missing, or is a conclusion that falls, and when one after `unless` holds: `check` warns (`premise`) and `build` refuses the book. A conclusion is never called proved: the step is of who wrote it, and `psefo trust` and `psefo why` say so. One that names an unknown statement, or itself, is refused (`E203`).

**A rule** is a step that a book takes more than once. It is written once, with the form of the claims it needs and the words that follow:

```psefo
rule reads_more
  when loans of city "?a"
    is higher_than
    loans of city "?b"
  says pt "{a} lê mais que {b}" en "{a} reads more than {b}"
  because "a loan is a book that was read"
```

```psefo
concluded busier
  by reads_more
  from north_over_south
```

`{busier}` prints "North reads more than South". The program checks the step: each statement after `from` has the form that stands in its place after `when`, and `"?a"` is the same value everywhere in the rule. Another form, another number of statements, or a value that would print as a code is refused (`E309`). A form with a size, `is 2 times`, takes that size and no other: for any size write `higher_than` or `lower_than`. The words of a rule have no number. The program does not prove the rule: `psefo trust` names it, with its `because`, once for all its conclusions, and the conclusion still falls with what it is drawn from. A rule may be in a file that several books import.

A rule may need what another rule concludes, by the values of its words, so that steps make a chain:

```psefo
rule reads_more_through
  when by reads_more a "?x", b "?y"
  when by reads_more a "?y", b "?z"
  says pt "{x} lê mais que {z}" en "{x} reads more than {z}"
  because "more than more is more"
```

The middle has to be the same city in both. One false claim brings down every conclusion above it.

A statement that only a conclusion uses needs no place in the text (`E304` does not ask for it).

What another book proves is cited from it: under the source, `proved_in LIBRARY claim north` names the book by its name and the claim by its own. `psefo check … --shelf DIR` and `psefo build DIR --shelf DIR` read that book and refuse this one when it is not in the shelf, when it has no such claim (`E203`), or when the claim is not recorded as true for what it says now, or proves another value (`E210`). A number with decimals may be the other one rounded. The program trusts the answer recorded in the other book and does not read its rows: run `psefo build` there for that.

A file that several books share, such as their laws or their measures, is imported by its path from the file that names it: `import "../house/laws.psefo"`. `psefo tree --batch` follows an import too, first among the files that came with it, and then beside the file.

### Packages

What many books share is a package: a text that says `package`, with kinds, relations, things, series and pronunciations, and nothing else. It has what a thing is, how an indicator of it changed and where each is published, and no table of data.

```psefo
package library.acts
  version "1.2.0"
  about pt "Atos" en "Acts"
  needs library.offices "1.0.0"

import library.offices

kind act
  name pt "ato" en "act"

thing act_1 is act "1.001"
  source "Gazette"
  link "https://example.org/1"
```

The name has small letters, digits and "_", with dots between, and it is the place of the text: `packages/library/acts.psefo`, in the folder of the book or in one above it. A version is three numbers. `needs` names each package that this one imports, with the least version: a version serves when it is not older and its first number is the same.

An import with no quotes names a package, or one thing of it:

```psefo
import library.acts.act_1

psefo first

  pt
    O {act_1} vale.
```

`import library.acts.act_1` brings that thing, its parts, and the things that these name. `import library.acts.act` brings the kind `act` and no thing, for a [table](#a-table-of-things). `import library.acts` brings the whole package. The kinds, the relations and the pronunciations come with either. One import serves every file of the book, and the same one twice is one.

| Case | What the program says |
|---|---|
| a package that is not here, or a name that is not in it | `E203`, with the nearest name |
| `{act_1}` with no import | `E303`, with the import to write |
| "ato nº 1.001" typed by hand | `E307`, with the import and the slot |
| a thing, a kind or a relation that the book also declares | `E204` |
| a kind, a relation, a thing or a pronunciation that two packages have and do not say the same of | `E204` |
| a package that imports another and does not say `needs`, or needs another version | `E203` |
| a package that `psefo add` brought and somebody changed | `E402` |
| an import that no text says | a warning, of the kind `import` |

`psefo add library.acts` brings the newest version, and the packages it needs, to `packages/`, and keeps in `psefo.lock` the version, the SHA-256 and the place it came from. Keep both with the book: to compile opens no connection. `psefo add` with no name brings again what the lock has. A text that is not the one of its print is refused, a package that you wrote is not written over, and nothing that comes is executed. `--from` names another place: a folder, or an https address, where `library/acts/index.psefo` has the SHA-256 of each version and `library/acts/1.2.0.psefo` is its text. A version that was published does not change.

```psefo
index library.acts
  version "1.0.0" sha256 "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
  version "1.2.0" sha256 "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567"
```

`withdrawn because "…"` after a print says that nobody is to take that version any more.

The index is a text of its own, with no other block. A version that is there twice is refused (`E204`), and so is a print that is not a SHA-256 (`E003`).

| Command | What it does |
|---|---|
| `psefo packages find laws brazil` | the published packages that have all these words, in any order, capitals and accents aside. A place has the list in a package of its own, `psefo.packages`, with a thing for each |
| `psefo packages info library.acts` | what one has, what it needs, and its versions |
| `psefo add`, `psefo remove`, `psefo update` | change what is here: all of it, or nothing when it cannot be done |
| `psefo packages tree`, `outdated`, `check` | who needs whom; what is published and is newer; whether what is here is what the lock says, with no connection |
| `psefo new library.acts` | starts the text of a package |
| `psefo publish FILE --to DIR` | puts a version in a folder that others read, and writes the index. It sends nothing |
| `psefo withdraw NAME VERSION --to DIR --because WHY` | nobody takes that version any more, and who has it keeps it |

A book has one version of each package. To add one leaves the others as they are, and moves another only when nothing serves without it; when the newest does not agree with what is here, the newest one that agrees is taken, and when none does the program says which two do not agree. `psefo update` goes to the newest version with the same first number, and `psefo add NAME VERSION` to any. What came only because another needs it has `needed` in `psefo.lock`, and goes when none does.

`psefo publish` reads the package with the ones it needs, and refuses a version that is there with another text. It also refuses a version that takes away a thing, a kind or a relation, gives a thing another kind, or needs a package by another first number, when its own first number is still the same: who has the one before would not compile.

The tree of a book has the SHA-256 of each package it imports, in `packages`. `psefo packages` lists the ones that are here, and `psefo packages WORDS` gives the import of each thing that has all these words in its names, its number or its source. A library, which opens no file, takes the texts of the packages together with the texts of the book.

---

## 8. Non-Goals

Psefo is intentionally non-Turing-complete: it has no loops, recursion, user-defined functions, wall-clock reads, randomness, or live network/SQL access. Every valid document terminates deterministically and reproduces the exact same verdict on every machine.
