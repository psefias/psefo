# Changelog

All notable changes to `psefo` will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **A thing that was, stopped and was again**: a line `from 2017-01-20 until 2021-01-20` for each time, in order. Who held an office twice was there on the days of the other between, and `from things … on DAY` gave two.
- **A line of a relation says as what, when and by which source**: `member_of union from 1973-01-01 until 2020-01-31`, and its `source` under it. `on DAY` keeps what was joined on that day, in `from things`, `from relation` and `from paths`; `from relation` has `as`, `since`, `until` and `source`. In the tree such an end is an object, with its name in `to`; the others are a name, as before.
- **What a relation says of itself**: `symmetric`, `one_at_a_time` and `no_cycle`, as the last lines of a `relation`. A border is written once and is there from both sides; two capitals on one day, and a line of succession that comes back to where it began, are refused.

## [0.22.0] - 2027-01-02

### Added
- **`series`, an indicator over time**: the things of a kind have a value each year, month or day, and each value may have its own source, link and note. A text says one with `{harbor.population.2022}`, which is a number cited from that source; claims and questions read it with no data and no `measure`; what is computed cites the sources of its points, and `check` warns when they are two. A package may have them, and `import a.b.population` brings one with its things.
- **To search by a piece of a text**: `in name contains "sao"`, in any filter, capitals and accents aside. What is found is complete only when the set that is searched is whole in the data; a row with no text to search, or a search that finds nobody, proves nothing.
- **To count each value once**: `count_distinct party` in a `measure`. Over many places it counts their rows together, and is not a sum.
- **Many measures in one answer**: `population and income of each cities is ?`, and `… by population with income and area` in a list of places. Each line has `measures`, each with its value and unit, or why it has none.
- **A book that stays open**: `psefo::book::Open` verifies the data once and answers many questions, from many threads. What is made of the rows for one question (joins, groups, lists of entities) is there for the next; an answer is the same as the one of `ask`.

- **The whole life of a package**: `psefo new` starts one, `psefo publish FILE --to DIR` puts a version in a folder with its index, and `psefo withdraw` says that nobody is to take a version any more (`withdrawn because "…"` in the index). A version that takes away what the one before has, and keeps its first number, is refused with what it breaks.
- **`psefo remove` and `psefo update`**: a package goes with what came only for it, and the others move to the newest version that breaks nothing. Both change all or nothing.
- **`psefo packages find`, `info`, `tree`, `outdated` and `check`**: what is published, what one has, who needs whom, what is newer, and whether what is here is what `psefo.lock` says. `--json` gives the first, the second and the fourth to a program.
- **Packages for an agent**: `psefo_packages_find`, `psefo_packages_info` and `psefo_packages_add` in `psefo mcp`.

### Changed
- **`psefo neural export` says what the book says**: the sentence that the reader sees, in each language, and not a reading made by the program; only the blocks that the claim needs; the verdict of the data, in JSONL or Parquet, and `null` when nobody knows it, where it said `true`. Each book is whole in train, validation or test. A book that does not compile is named, with why, and the command exits with 1. 118 books, which did not end, take less than two minutes.
- **A package is read once for a whole book**: each text copied the packages that the others import, and so 20 texts over a package of 20 thousand things took 11 seconds; they take half a second. A series of 139 thousand values takes no more.
- **Two things of different kinds may have one name**: a city and a country, or a language and a country, which two packages declare without knowing of each other, were refused with `E204`. The end of a relation written by its name is the one of the kind it goes to.
- **`psefo add` puts the versions together**: where the newest did not agree with what is here, it stopped; now it takes the newest that agrees, or moves another package that has to move, and says which two do not agree when nothing serves. `psefo.lock` has `needed` in what nobody asked for; a lock of before is read as it is, and 0.21.0 does not read one with `needed`.
- **`psefo packages WORDS`** looks for all the words in any order, in the whole names and the other spellings too, capitals and accents aside. `find`, `info`, `tree`, `outdated` and `check` are commands now when they come first.
- **To add with many packages here is faster**: only what is new is read, and the others by their print.
- **The index of a package is Psefo too**: `psefo add` reads `a/b/index.psefo`, with `index a.b` and a line `version "1.0.0" sha256 "…"` for each version, and not `index.json` any more. A place that publishes packages needs the new file before its readers take this version, and keeps the old one for who has 0.21.0 or before.
- **Questions are faster** when they are asked one by one too: a join does not compute a print that nobody reads, a thing of a package is found by its name and not by going through all, and the values of a measure are read once for each list. A set where everyone has an exact value is put in order once, and a place, a tie, a list of places, a median and a percentile are found in that order; with a value that is missing or a range, each one is gone through, as before.

### Fixed
- **Of nobody, nothing is said**: "all", "no" and "most" of a set that is empty were true or false ("all cities where population > 1000 have …", when there is none so large); now they are `unproven`, with the reason.
- **Only who is in a set is left out of it**: `except` took one from the size of the set even when the one named was not in it.
- **`only` reads the names of things**: `only harbor, lake of cities have …`, which is what the answer of "which ones" over a package writes, was refused when it was read again.
- **A number alone is not a part of a law that the text does not say**: with a package that has the item I of one decree, "item I" of another law was refused, with the decree to write in its place (`E307`). A part that came with a package is asked for only where its law is in the text.

## [0.21.0] - 2027-01-02

### Added
- **A table says what its rows are**: `key code of city` in a `universe`. A key that is no thing of that kind is refused, and so is one whose label is the name of another thing (`E406`). Without `of`, nothing changes.
- **An entity by the name of its thing**: `population of harbor_s in cities`. A name that is not there is refused with the nearest one, a name that two have asks which, and a value of a time when the thing was not there is refused (`E202`).
- **`import package.KIND`** brings a kind, and none of its things.
- **`psefo help COMMAND`**: how a command is written, and one to try. `psefo help` has each command in one line, by what it is for; `psefo help rows` has the options of a source, and `psefo help all` everything.
- **`psefo show FILE...`**: a text with its colors and the number of each line.
- **In a terminal**, a problem has its line and a mark under its place, and verdicts have a color. A program that reads the output gets the same text as before; `NO_COLOR` and `CLICOLOR_FORCE` are respected. A text cannot control the terminal it is shown in.
- **`image` in a `thing`**: the address of a photo, a flag or the arms, with its credit, its license and the print of the file, all needed; `shows` says what it shows, in each language. `image` is not the name of a relation any more.
- **Questions about the things of packages**: `from things KIND` in a `universe` or a `measure` has a row a thing, with its days, its relations and what is at their other end; `from relation NAME` has a row for each two it joins. `on 2024-05-10` keeps what was on that day. A table of data takes them with `join things city on code = also`, so the largest cities of a region are asked of rows that have no region. Everything that reads rows reads these, and a question of things only needs no `--data`.
- **`from paths NAME`**: a row for each two things that a relation joins in any number of steps, with the least of them in `steps`: every law that one amended, and the ones that these amended. `from paths merged_into, absorbed_by` follows many relations. A way that comes back ends. More than two million rows are refused (`E401`).

### Changed
- **A command that is not there** is refused with the nearest one, and not with the whole help; `psefo` alone gives the help, with exit code 0.
- **A package is read in less than half of the time**: 5,571 things in 0.06 s, from 0.145 s on the same machine.

## [0.20.0] - 2027-01-02

### Added
- **`pronunciation`**: how a name is spoken, in each language, and who heard it and approved, or that it is only `proposed`. A package may have them.
- **`psefo narration FILE... LANGUAGE`**: what to record of a video, with each name as its pronunciation says it. An acronym with none is refused (`E203`), and two of one spelling are too (`E204`). Nothing changes for a text that is not narrated.

### Changed
- **What decides is a crate of its own**, `psefo-core`: claims, measures, rules and verdicts. `psefo` has it inside, and who uses `psefo` changes nothing.
- **A human language is one file**, in `src/language`: its dates, numbers and places, and the words that say more than a number does. What is printed and what is warned are the same. For who uses the library, `PublicSource::said` is no longer in the core.

### Fixed
- **Two packages that say one name in two ways**: the second took the place of the first, and a text printed its words. They are refused (`E204`); what is the same in both is one thing.

## [0.19.0] - 2027-01-02

### Added
- **A thing says when it was**: `from DAY` and `until DAY`, the first day and the last. A last day before the first is refused (`E003`).
- **`deprecated use NAME because "…"`**: a name of a catalogue that texts stop using. A text that says it has a warning of the new kind `deprecated`, and compiles.
- **`note` in a thing**: for who reads the catalogue. No text prints it.
- **`full` in a thing**: its whole name in each language, which `{ibge in_full}` prints.
- **`of pt "da"` in a thing**: what goes before its name, where it is not what its kind has.

### Changed
- **Two things of other times may have one name**: a party that ended and a later one with the same letters. Their days say so; with no days they are still refused (`E204`).

### Fixed
- **"um estado 2 vezes maior" is not a state typed by hand**: a number after the name of a kind is taken for a thing (`E307`) only where the things of that kind have numbers. It still needs a claim (`E305`). "um partido novo" is not the party "Novo" either.

## [0.18.0] - 2027-01-02

### Added
- **`package`**: a text says that it is a package, with its `version`, what it has and the packages it `needs`. It has kinds, relations and things, with no rows. It is at `packages/a/b.psefo`, in the folder of the book or in one above it, and the book imports it by name.
- **`psefo add`**: brings a package and what it needs, and keeps the version and the SHA-256 of each in `psefo.lock`. Another version than the lock, a text that is not the one of its print and a package that was changed by hand are refused. `--from` takes them from a folder or from another https address. To compile opens no connection.

### Changed
- **What decides is a crate of its own, `psefo-core`**: claims, measures, exact arithmetic, verdicts and prints. It knows no book, table, figure or video, and opens nothing. The language is the same. In the library, `Cell`, `TableRow`, `DossierItem`, `Point` and what reads them are in `psefo::read`, and no longer in `eval`.
- **No package is inside the program.** `br.leis`, which 0.17.0 had, is brought with `psefo add br.leis`; the imports are the same.

### Fixed
- **The editor knows the things of the other files**: the language server took from them the measures and the periods, and not the kinds, relations, things and rules.

## [0.17.0] - 2027-01-02

### Added
- **Packages that come with the language**: `import br.leis.lei_11445` brings a law with its articles and the acts it names, and `import br.leis` brings all of them. Nothing is fetched: a package is inside the program, and the tree has its print in `packages`. `psefo packages` lists them, and `psefo packages 11.445` finds the import of a law. A name that is not in the package is refused with the nearest one (`E203`), a law that is said and not imported is told its import (`E303`, `E307`), a name that the book also declares is refused (`E204`), and an import that no text says is warned.
- **`br.leis`**: 790 Brazilian acts and parts of them, with the number, the official source and the address of each.

### Fixed
- **A catalogue with many things is read fast**: the index of the things was made again for each text, and each word such as "lei" was compared with every thing. A real book that imports 790 laws took 278 s of CPU, and now takes a few seconds, with the same answer.

## [0.16.0] - 2027-01-01

### Added
- **Rules**: `rule reads_more when … says … because "…"`, and `concluded busier by reads_more from double`. The program checks that the claims have the form the rule needs (`E309`), and `{busier}` prints the words of the rule with their names. `trust` names each rule once; the step is no longer taken on trust. A rule may need the conclusion of another one (`when by reads_more a "?x", b "?y"`), so that steps make a chain.
- **The second verifier follows conclusions**: each step by its rule, and which conclusions fall (`--told` has the warnings of `psefo check`).

### Fixed
- **A claim that only a conclusion uses** is not refused as unused (`E304`).

## [0.15.0] - 2027-01-01

### Added
- **Words bound to a claim**: `{growth: almost tripled}` prints the words, and the book is refused (`E308`) when the claim does not prove them: a size, a rise or a fall, every step of a series, a place, more or less than, all, none or most, in the five languages.
- **`psefo build DIR`**: whether the folder of a book compiles, with every error at once. It writes nothing.
- **`psefo coverage`**: which sentences have a proof, a source, a declaration, or nothing behind them.
- **`psefo why CLAIM`** and **`psefo trust`**: what a proof rests on, and what a book takes on trust.
- **A claim of another book**: `cited north 60 … proved_in library claim north`. With `--shelf`, `check` and `build` refuse it when the other book no longer proves it or proves another value.
- **`psefo tree --batch` follows an import**: a file that several books share need not be sent with each.
- **Speech**: a `quote` takes `said_by`, `on` and `translated`. The archived text has to have the words and the name, and `{vow: nobody will pay}` prints only words that are a piece of what was said (`E308`).
- **Conclusions**: `concluded ID from a, b unless c because "…"`. A conclusion falls with any statement it is drawn from; it is never called proved.
- **`psefo world DIR`**: every book of a folder as one context. Each is built, what one takes from another is followed, and two that answer one question in two ways are refused.
- **`psefo build --strict`**: a sentence that states something with nothing behind it is an error.
- **A second verifier** (`second/verify.py`), written from the standard with no code of the engine. The CI compares the two over the conformance cases and over random claims.
- **The proof in the editor**: over a slot, `psefo lsp` shows its claim and the recorded answer, also of a claim inside a psefo, and beside each slot what it prints (inlay hints).

### Fixed
- **The ledger reads the archived text of a quote**: it signed every quote as `unproven`, and its leaf had no print of the text. A conclusion is not a verdict, and no receipt is given for one.
- **`psefo neural` knows the new forms**: a sentence with words bound to a claim counts as covered, a speech and a conclusion are found, a quote has a reading of its own, and a true claim does not pay for a conclusion drawn from what does not hold.
- **A table or a dossier that loses a value says so** (#142): a cell that prints empty although the data have its value, a text under `column` or more decimals than were frozen, has a warning of its own, `lost`, one for each column. `psefo build` refuses the book. A cell that the data leave empty keeps the `table` warning.
- **A number cited as words** (#142): `cited x "49,13"` prints the comma in every language. `check` says so (`cited`): `cited x 49.13` prints as each language writes it.
- **The commands on the documentation site** had pieces of markup in them (`"tok-cmd">psefo`).

### Changed
- `psefo::book::pack_datasets` takes a function that keeps the rows, and no longer a folder: no check or book of the library writes a file.
- `coverage` also counts as a statement somebody's words between quotation marks and a sentence that draws a conclusion.
- A position that cannot be, whatever the missing or rounded values are, is now `false` and no longer `unproven`: "the 5th largest" of one that at most one comes before. So is a tie that the data already deny. Found by the second verifier.
- French "près d'un tiers" is read as "almost a third", as "quase um terço" is: `check` gives one warning for the languages that say the same, and not one for French alone.
- The standard says two rules that only the engine had: a cell frozen with the decimals of the claim is compared as it is stored, and the size of a universe counts its distinct keys.

## [0.14.0] - 2027-01-01

### Added
- **Cross references between named things**: `kind`, `relation` and `thing` say what a law or a party is called, in each language and in every spelling, and how one relates to another, with its source. `{mp_x}` prints "MP 1.000/2020", `{mp_x in_full}` the whole name, and `{mp_x.alterou.mp_y}` the verb, from either side of the relation. A relation nobody declares, or said the wrong way round, is refused (`E303`), and a thing typed by hand where its kind has things too (`E307`). The tree has the words in place of the slots, and the things under `things`. A book without things does not change.
- **A part of a thing**: `thing art_11b is artigo "11-B" of lei_11445`. `{art_11b in_full}` prints "artigo 11-B da Lei 11.445".
- **`{chapter SECTION}`** prints the number of a chapter, counted in the order of the book. One that is not there (`E303`) or is in no part (`E306`) is refused.
- **`psefo check --shelf DIR`**: a thing that is another volume says which `book` it is, and the books of that folder say whether its number is right.
- **`psefo::book::words`** gives the document with these words in place, for a program that prints the book without the tree.

### Fixed
- **`psefo refresh` says when a query gained a column** (`column new: NAME`) and writes it with `--write`. The answer was 0 differences, and the column never reached the file (#138). A query that lost a column is refused, as before, with its name.

## [0.13.2] - 2027-01-01

### Changed
- **`psefo refresh --run` also reads the database**: a dataset whose query names no dataset of the book, and that has no rows in `--new`, is run as the computed ones are, with `PSEFO_READS` empty.

### Fixed
- **`psefo refresh` says which datasets it did not read**, with the reason, in the answer and in `unread` of the JSON, and the exit code is then 1. It said "0 dataset(s) with new rows" about datasets it had never looked at. `--skip` leaves one out on purpose (#134).
- **A `collection` reads a book followed by a volume**: `book small` and, below it, `volume "II"` were refused, also when `psefo fmt` had written them.
- **The grammar (`spec/grammar.ebnf`) is the one the program reads**: `jacket` and `agenda` are blocks; the title of a section comes before its question; a movement takes no range; a dataset has at least one print; a name is between quotes or after `key` before `in`; `not` goes before parentheses too; a name has dots; the `?` of a question has a rule; a `queried` may leave its source to the defaults; a place may be its key alone; a count with no number says `is` and a limit; and it says what each claim, scene and editorial block needs. A test keeps every block and word of the desk in it.

## [0.13.1] - 2027-01-01

### Fixed
- **A slot prints the name its claim says**: `{first}` of a claim `is "Roraima"` gives "Roraima". `psefo check` accepted the slot, and the engine that prints the book refused it with `E210`.
- **`psefo refresh` sees what a BigQuery query reads when a text in it has `\'`**, as `format('%\'.2f', x)`. The datasets computed by such a query kept their old rows, and nothing said so. The same for the warnings about queries in `psefo check`.

## [0.13.0] - 2026-12-31

### Added
- **`psefo missing` and `psefo merge`**: what a book does not say yet in another language, or said before its words changed, in segments with the value of each slot; and the translations put in their places. An answer with other slots or numbers is refused, and a new language enters only whole. Also `psefo_missing` and `psefo_merge` in MCP.
- **`psefo refresh`**: new rows brought into a book. Says the cells that changed and the rows that came or went, computes again the datasets made from others in their order (`--run COMMAND`; without it they wait, and nothing is written), gives each plain number its new value with the sentences that say it, and lists the statements a person has to write again.
- **`psefo check --brief`**: the verdicts, how many warnings there are of each kind, and a page of them (`--kind`, `--page`). Also `brief`, `kind` and `page` of `psefo_check`.
- **Warning for a size in words**: "half", "a third", "double", "almost all" in a sentence with no statement that gives that size, in the five languages.
- **Warning for a tie at a limit**: a table or a figure that stops at a row equal to the next one, when nothing else decides their order.
- **`beside median`**: a `field` of a `dossier` shows the median of its entities with each value, counted from the rows. `psefo dossiers` gives it as `beside`.
- **`agenda`**: the questions the books to come may ask of the data.
- **`collection`** says its second title, authors, license, the volumes that have no book here yet or the tomes of one, and its shops.
- **`never … exact`** in `house`: with the same capital letters, for an acronym.
- **More words that say every step of a series**: "uninterrupted", "more and more" and their like in the five languages.

### Changed
- **`psefo sources`** lists every dataset: one without a `source` block says how it is kept, its `database`, its query and what it reads. **`psefo compare`** says `"same": null` of those, and no longer ends well when it compared nothing.

### Fixed
- **A name `in` a universe with `key_in`**: it is looked for in the column that the dataset of the measure uses, and written back by `fmt` as it was.

## [0.12.0] - 2026-12-31

### Added
- **The desk: Psefo is the only format of a book**: `glossary`, `translation`, `review`, `correction`, `question`, `pitch`, `plan`, `listing`, `jacket`, `collection`, `house`, `script`, `file` and `asset` keep in the text what was in files beside it. One table (`src/desk.rs`) defines their words for the parser, the formatter, the tree and the editor. `psefo tree` has them under `desk`; `--published` does not.
- **Where computed rows came from**: `dataset` accepts `made_by`, `reads "…" print "…"` (`E405` when the base changed after), and `latest COLUMN` or `fixed because "…"`.
- **`cited` numbers**: `cited rate 40.5` is a number, printed by each language its own way.
- **`psefo translated`**: writes from which words each translation was made; `--again TEXT` for one that was read again after the first language changed.
- **`psefo check --files DIR`**: compares the pictures and the source files a book names with their prints.
- **Codes `E405` and `E701`.**
- **Warning for a query that reads only its own dataset**: `check` says which datasets declare `select … from <itself>` as their query. Their claims are proved over the frozen rows, but nothing says where the rows came from and the query cannot be run again.

### Fixed
- **JSON Schema of a `psefo` node**: the lists the tree leaves out when they are empty were required by the schema.
- **The desk of a long book**: the words of the book are read once, not once for each block.
- **`file` and `asset` outside the folder of the book**, and a dataset that says it reads itself, are refused.

## [0.11.0] - 2026-12-29

### Added
- **Parquet as the default dataset storage**: `dataset` accepts `storage "parquet"`, and every frozen dataset can be packaged as a Zstd-compressed Parquet file with its SHA-256 and `rows_sha256` preserved. Storage is resolved by an adapter, allowing additional formats without changing claims or prose.
- **`psefo pack`**: `psefo pack FILE... --data DIR [--write]` converts file-backed JSONL datasets to Zstd Parquet, removes obsolete JSONL files, and leaves an offline-checkable book.
- **Multilingual `panel note` and multi-series `as line` figures**: `panel` blocks (in `psefo` and `scene`) accept multilingual `note` clauses with full slot validation (`E301`/`E003`/`E303`/`E210`/`E305`); `figure shows a and b by col as line` supports multi-series line charts over measures sharing unit and base (`E201` on mismatched units).

### Changed
- **Single unified `psefo` crate**: `psefo::ledger` and `psefo::neural` are built directly into `psefo` unconditionally (no separate `psefo-ledger` or `psefo-neural` compatibility crates). Native-only `source` and `parquet` remain default-on features so `default-features = false` stays portable to `wasm32`.
- **Hardened Psefo/1 grammar, lexer, formatter, and LSP**: unified Boolean precedence (`not > and > or`) across top-level `have`/`where`/`means` and parenthesized conditions with explicit formatter parenthesization for lossless round-trip; strict grouped digits/ordinals and uppercase `E` scientific notation in the lexer; `limits` ranges after `is` for `value_of` and parenthesized operands; `E207` enforced on percent-of-percent `Claim::Change` and `Condition::Change`; empty `sql`/`query` blocks refused with `E103`; hardened `video`/`scene` validation; synchronized EBNF (`spec/grammar.ebnf`), JSON Schema (`spec/psefo-1.schema.json`), and raw-block-aware LSP semantic tokens/completions.

### Removed
- **Legacy inline dataset rows**: removed `Kind::Row`, `parse_legacy`, `WrittenRows`, `Dataset.written`, and `psefo inline` in favor of pure Parquet/JSONL frozen datasets.
- **Separate compatibility crates (`compat/ledger`, `compat/neural`)**: merged completely into the single `psefo` crate.
- **Python package and PyPI workflow**: the project is Rust-only. Python bindings, their tests, package metadata and registry entries were removed. CI uses Rust, WebAssembly and Node directly.

## [0.10.0] - 2026-12-27

### Added
- **Inline dataset rows & Apache Parquet datasets**: a `dataset` block may embed its frozen rows directly inside `.psefo` (`columns c1 c2 ...` followed by `row ...` lines, with `empty` for null cells), verified against `rows_sha256` (`E402`). Commands (`check`, `ask`, `tables`, `figures`, `dossiers`, `record`, `recheck`, `fmt`) and MCP (`psefo_check`, `psefo_ask`) run without `--data` when datasets are inline. Native builds also read and write Zstd-compressed Apache Parquet files (`<name>.parquet` in `--data DIR`, with `psefo:*` footer metadata and column-pruned reads via `psefo::parquet::read_file`, zero impact on `wasm32`), pinned by the same `rows_sha256`. `psefo inline FILE... --data DIR [--max-rows N] [--parquet] [--write]` embeds smaller `.jsonl` extracts inline and converts larger ones to `.parquet`.

## [0.9.0] - 2026-12-27

### Added
- **Tables with written rows**: `table of claims` has an indicator a row and a statement of the `psefo` in each cell; `table of words` has words, where a number has to be a slot. Both count among the tables of the `psefo`. `psefo tables` gives their cells as `{"claim": id}` and `{"said": {language: words}}`, and the tree has them in `written`.
- **The total of another set**: `with total of all cities in region "N" pt "Norte"` in a table is a subtotal, or the whole beside a part. `psefo tables` gives its row with the key `__total_1__`, before `__total__`.
- **Ask on the site**: the workbench answers questions, over its own data or over a CSV or JSON of the reader. The kernel runs in a worker of the browser, with a limit of time and of size; nothing is sent anywhere.

### Fixed
- The button "Format" of the workbench did nothing.

## [0.8.0] - 2026-12-26

### Added
- **Questions**: `ask NAME` holds a claim with one `?` in the place of what is not known: how much, how many, who is in a place, in what place someone is, which ones; without a `?` it is a yes-or-no question. `psefo ask FILE... --data DIR [--json]`, `ask::answers` in Rust, `ask` in JavaScript and Python, and `psefo_ask` in the MCP server answer them. `? are 1st to 5th highest of … by …` and `MEASURE of each UNIVERSE is ?` answer with a line for each, place and value, every one proved. An answer is a claim that the verifier found true, and comes with it; without one, the reasons say why. Cases in `conformance/ask.json`.

## [0.7.0] - 2026-12-26

### Changed
- **One program**: `psefo-source`, `psefo-ledger` and `psefo-neural` are parts of `psefo`, so that `cargo install psefo` brings everything. `psefo ledger …` and `psefo neural …` take the commands of the old programs. In Rust they are `psefo::source`, `psefo::ledger` and `psefo::neural`, features on by default; `default-features = false` leaves the language and the verifier, with no dependency on the network or on cryptography. The crates `psefo-ledger` and `psefo-neural` still work, and only forward to `psefo`. A release has one binary for each system.
- **Sources in every command**: `psefo check`, `record`, `recheck`, `tables`, `figures` and `dossiers` read the rows of each `source` now, with `--host` or `--allow`. `psefo compare`, `fetch` and `draft` were commands of `psefo-source`. Without `--host` or `--allow` nothing outside is read.
- **One MCP server**: `psefo mcp --host NAME` (or `--allow DATASET`) also has `psefo_query`, and `psefo_check` without data verifies over the rows it kept.
- **Documentation**: a page about sources and drafts, and the architecture with the sources and the ledger in it.

## [0.6.0] - 2026-12-26

### Added
- **Lists in pages**: `psefo-source` reads every page of a list of the web, by the links or the totals its server gives, and refuses one that does not close: a total not reached, a row in two pages, an empty page, a list that changed meanwhile. `--max-pages` (100) limits them. A server that is busy (429, 502 to 504) is asked once more.
- **Two texts compared**: `made_with of "Lamp" in items is equal_to current of "Lamp" in items`, and of each entity, `all 87 items have made_with is equal_to current`. `is different_from` says the contrary. Both measures have `unit "text"`; texts have no order, and an empty cell leaves its entity undecided. In the tree, the condition gives `against`, and a relation may be `different`.
- **What a measure lacks**: `E209` says `its unit is not "text"` when a name is said of a measure that is not one.
- **Prose in the tree**: `psefo tree` (and WASM `tree`) returns `sections` (titles, and the psefos of each in order) and `psefos` (texts by language, figures, and the names of the claims, which stay in `numbers`). A set of claims without prose keeps the tree it had.
- **Words of a source**: `cited law.number "12.527"` prints what the source says, as written, in every language. It is counted as cited, never as checked.
- **Titles of a figure**: `figure shows … by …` takes a title for each language of the texts (`E301` when one is missing), whose numbers come from the claims of the psefo (`E303`, `E305`).
- **Tables read from the data**: `table of all cities` / `table of top 10 cities by loans` inside a `psefo`, with `column <measure>`, `words <column>`, `says "WORD" pt … en …` and `note`. No cell is typed: `psefo tables FILE... --data DIR`, `book::tables` and WASM `read_tables` give the rows. `psefo check` refuses a table it cannot read (`E403`) and warns of the cells without a value.
- **Control totals of a dataset**: `control total population for year 2022 is 203_080_756` with its own `source` states a total published outside the data. `check`, `tables`, `recheck` and `record` refuse the whole book when the frozen rows do not add up to it (`E404`).
- **Declared tolerance and limits of every row**: `control total … within 3% because "…"`, whose difference `check` always says, `control every price <= 200_000` and `control every cost / houses <= 200_000`.
- **Public source of a dataset**: `public institution … survey … covers … table …`, in the words of each language. The tree credits every table and figure of a `psefo` from the datasets it reads (`source`), and `check` warns of the ones without a source. A file name shown to the reader is refused.
- **Structure of a book**: `book … contains`, `part`, `section … as presentation | method | appendix` and the `question` that opens a chapter. The tree gives `contents` and `parts`; what is written and not in the book, or twice in it, is refused.
- **Figures in the words of the reader**: `unit "…" pt "…" en "…"` in a `measure`, and `words`, `says` and `note` in a `figure`. `check` warns of the name of a measure or a column, a unit or a word of the data that would be shown raw.
- **The book itself**: `title`, `author`, `series`, `edition`, `license`, `credit`, `blurb`, `cover`, `format` and the rest of what a book says before its first page, in its `book` block; `front` in the tree.
- **Titles, references and maps**: `title` in a `psefo`, `{table NAME}` and `{figure NAME 2}` in its texts, and a `figure` drawn `as line` or `as map "NAME"`.
- **Parts of a whole in one figure**: `figure shows a and b by year as area` draws several measures one on another. They have one unit (`E201`), and each point says which `measure` it is of.
- **Lookups**: `table of all cities as lookup first "Alfa", "Beta"`, a table its reader opens one row at a time. The tree gives the keys of the first ones as `lookup`.
- **Panels**: `panel` with `shows <id> pt "…" en "…"`, numbers side by side from the statements of the `psefo`.
- **Points of the figures**: `psefo figures` (and WASM `read_figures`) returns the points of each `figure`, computed as a claim is, so that nobody computes them again to draw it. `check` warns of a figure that cannot be drawn and of a point without a value.
- **Strong words**: `check` warns of "for the first time", "the largest", "always", "because of" and the like, in the five languages, in a sentence with no statement behind it, and of "year after year" when no statement compares each point with the previous.
- **Days, months and years in full**: `{id in_full}` in a text writes a day in the long form of each language. `day::long`, `day::span`, WASM and Python `day_in_full`, and `in_full` in the MCP `psefo_day` ("18 de novembro de 2026", "November 2026", "2021–2022").
- **Full book chart forms**: `figure` supports `as stacked_bars [normalized]`, `as diverging`, `as slope` (with `over <col> from <a> to <b>`), `as box` (exact rational min/Q1/median/Q3/max summary per group), `as waffle [columns N]`, `as treemap`, `as symbol_map "<map>"`, and `highlight "..."`.
- **Full book tables**: `table` supports `order by <scalar> [asc | desc]`, `as ranking`, `highlight <entity>...`, and computed summary total rows (`with total <said>`).
- **Shared editorial blocks**: `promise` (`norm`, `text`, `scope`, `urn`), `verdict` (`statement`, `of <id>`, `state proved|refuted|pending|not_disclosed`, `detail`, `rule`, `delta`, cross-checked by `psefo check` against the backing claim verdict with `E607`), and `limits [as steps]` (`badge`, `item ... because ... [cue ...]`).
- **Parametric entity dossiers**: `dossier of (all | top/bottom N) <set> [order by ...]` with `first`, `field`, `words`, and per-entity filtered `figure` blocks; exposed via `psefo dossiers`, `book::dossiers`, WASM `read_dossiers`, Python `read_dossiers`, and TypeScript `readDossiers` (alongside `read_tables`/`read_figures` in Python & TypeScript).
- **Book compilation metadata & guarantees**: `book` front matter accepts `kind`, `cover_art`, and `outputs`; `tree` exposes `gaps` per psefo and validates `{id}` in chapter `question`; `psefo check` enforces compilation invariants (`E306` out-of-chapter references, `E601` book compilation metadata, `E602` compiled slug collisions, `E604` figure visual invariants, `E606` geographic map keys for `br-uf`/`br-municipality`, `E607` verdict consistency).
- **Complete video grammar (`video` + 18 `scene` kinds + numeric slot modifiers + 28 chart presets)**: Added top-level `video` and `scene` blocks (all 18 `SceneKind` variants, multilingual `caption` raw text blocks, full round-trip formatting, `videos`/`scenes` in `psefo tree` and JSON Schema, scene figure evaluation in `psefo figures`, LSP symbols & completions), typed numeric slot modifiers (`in_millions`, `in_billions`, `compact`, `signed`, `abs`), remaining 22 video chart presets in `Drawn` (`race`, `beeswarm`, `histogram`, `dot_plot`, `donut`, `pie`, `marimekko`, `sankey`, `bubble_map`, `spike_map`, `horizon`, `calendar_heatmap`, `scatter`, `difference`, `ridgeline`, `pyramid`, `pack`, `partition`, `parallel_sets`, `cartogram`, `hexbin`, `choropleth`), and 4 video compilation diagnostics (`E610`–`E613`, bringing total stable codes to 41).
- **Slots that print**: `slot::print` (WASM and Python `print_slot`, TypeScript `printSlot`) prints `{id modifiers}` in each language, exactly and rounded once. New modifiers: `in_thousands`, `in_trillions`, `as_percent`, the decimals (`{revenue in_billions 2}`), `place` [`feminine`] [`in_words`] for the place of a ranking claim, and `lower_limit` / `upper_limit` for the threshold of a claim with a limit.
- **A rise or a fall between two quantities**: `fall in percent from q1 to q2 is 3.85%`, also between two columns. The number has no sign, and the direction is proved.
- **Percent above or below**: `q is 67% more_than q2`, `q is 12% less_than q2`, and `less_than` for amounts.
- **Names with a number**: `named "BR-101", "covid-19"`, which the texts say without a claim; `named` in the tree.
- **Front of a book**: `fact … label …`, `audience` and `cover_alt`.
- **Classes of a map**: `as choropleth "NAME" classes 10, 20, 50`.
- A `figure` shows a derived measure.

- **Rows kept outside the files**: `source lake kind bigquery address "…"`, `from lake` in a `dataset`, and `rows_sha256`, the print of the rows themselves, the same in any order and format. `psefo sources` says what to bring, and `psefo check FILE... --rows -` checks rows that were brought. The engine still opens no connection.
- **`kind postgres`** in `psefo-source`: a query of a PostgreSQL database, in a read-only transaction. The password comes from the environment and goes only to a server named with `--host`, under TLS.
- **`psefo-source draft ADDRESS`** writes a `.psefo` from any CSV or JSON of the web: who, when, what is measured, and the claims that are true of it, with a `?` where the file does not say the unit or the period. A list inside a row may be left out by `sql`, and more ways of saying that a file is one page of many are refused.
- **A file inside a zip**, as the TSE serves its data: the end of the address is its name. The `sql` of a dataset over a file of the web chooses columns and rows, `select a, b as c from {{source}} where d = 'x'`, so that the hour a file was made does not change `rows_sha256`.
- **Open data as it is served**: `#/dados` at the end of the address of a `web` source says where the rows are inside the file, a column with parts gives a column to each, and one page of many is refused.
- **`kind web`** in `psefo-source`: a CSV or JSON file at an https address, as an office of statistics publishes it. Only the hosts named with `--host` are read, and a redirect is refused.
- **`psefo-source`**: brings the rows of BigQuery, with read-only queries under a cost limit, as a CLI and as an MCP server with the tools `query` and `check`.

### Changed
- In Rust, `Dataset::sha256` is an `Option`: a dataset has the print of its file, the print of its rows, or both.
- A slot whose digits the claim does not decide is refused by `check` (`E210`): a scale that prints 0, digits after the ones proved, a rounded value rounded again where the digit is in doubt, two scales, and `abs` over a number without a minus. The slots of the front of a book and of the question of a section are held to the same rule.

### Fixed
- **`psefo-ledger` signed over an altered past**: `commit` did not compare the entries with the last checkpoint, so an old entry edited by hand was signed as good by the next commit. `commit` and `prove` now stop when an entry was altered, taken out or added, when the checkpoint is missing, and when another key signed the ledger.
- **`psefo-ledger verify` asks whose receipt it is**: without `--pubkey` it refuses, for anyone can sign a receipt with a key of their own; `--any-signer` only checks that it is whole. In WASM, TypeScript and Python the report has `warnings`, and the page that verifies a receipt takes the key.
- **The post-quantum signature of a checkpoint cannot be taken out**: a checkpoint of two signatures is `psefo-checkpoint/2`, whose signatures cover the algorithm and the key of the second. One of version 1 is still read, with a warning. `--pq-pubkey` (`Pins` in Rust) pins the second key.
- **The words of a claim inside a `psefo` or a `scene` are in its ledger entry and in its receipt** (`prints.written`); they were missing.
- **`psefo record` keeps the claims written inside a `psefo` or a `scene`**: they were left without a record, so a book written whole in passages had none. A reader without the data now sees their verdict in the tree.
- `from a to b` in a `figure` without `over` was read and ignored; it keeps those points of the `by` column.
- One `database` block read from two files is accepted when both are equal.
- A claim named in two `psefo` blocks, or in a `psefo` and outside it, is refused with both files; the last one silently replaced the others.
- A `section` that contains a `psefo` nobody wrote is refused.

## [0.5.0] - 2026-12-21

### Added
- **Declarative `.psefo` Multi-Table `join` Clauses (`universe` & `measure`)**: Added bounded `N:1` / `1:1` equi-join syntax (`join "right" on left_col = right_col [prefix "p_"]`) in `src/model.rs`, `src/parse.rs`, `src/format.rs`, `src/rows.rs`, `src/rules.rs`, `spec/grammar.ebnf`, and `spec/psefo-1.schema.json`. Joined tables are automatically included in `print data`, duplicate right keys and unprefixed collisions fail safely to `unproven`, and `some row (...)` validates identical join projections (`E209`).
- **Additive Derived Operator (`+`) & Same-File Chained Derived Measures**: Added `DerivedOp::Plus` (`measure x is a + b`) alongside `share_of`, `/`, and `-`, and resolved intra-file derived measure chains via fixed-point ordering in `src/parse.rs`.
- **Live End-to-End `AffineRat` Correlation Cancellation in `Evaluator`**: Connected `AffineRat` across `Evaluator::value_of`, `DerivedOp::{Plus, Minus, Ratio, ShareOf}`, rolling `over N col` windows, `Summary::{Mean, WeightedMean}`, `Claim::Compare`, `Claim::Difference`, `Claim::Change`, `Claim::Movement`, and `exact_signature` so linear identities (`x - x = 0`) eliminate dependency widening.
- **Multi-Source Belnap $\mathcal{FOUR}$ Across CLI, MCP, WASM, TypeScript, and Python**: Added `psefo check ... --source NOME=DIR...`, MCP tool `psefo_check_multi_source` (11 tools total), WASM `check_multi_source`, TS `checkMultiSource`, Python `check_multi_source`, and `join`/`on`/`prefix` LSP completions & hover metadata.

## [0.4.0] - 2026-12-21

### Added
- **Hybrid Post-Quantum Checkpoint Signatures (`psefo-ledger`, WASM, TypeScript, Python)**: Co-signs `SignedCheckpoint` (`psefo-checkpoint/1`) with pure-Rust NIST FIPS 204 `ML-DSA-65` (default in `psefo-ledger keygen`) and NIST FIPS 205 `SLH-DSA-SHA2-128s` (`--pq slh-dsa-sha2-128s`), preserving backwards compatibility with classical Ed25519 receipts (`docs/spec/sample-receipt.json`) and rejecting partial PQC downgrade stripping.
- **Interoperable Provenance Exporters (`psefo-ledger export`, WASM, TypeScript, Python)**: Exports `psefo-receipt/1` bundles to W3C PROV-DM (`PROV-JSON`), C2PA Content Credentials assertions (`com.psefia.psefo.receipt.v1`), and Sigstore Rekor `hashedrekord` payloads.
- **Multilingual Semantic Polarity Guards, Anti-Reward-Hacking RLVR, & Empirical F1 Harness (`psefo-neural`)**: Added EN/PT/ES/FR/DE trend/comparator/negation/ordinal/value guards in `AlignmentChecker::check`, 3 new hard-negative mutation families, `PsefoOracle::score_with_alignment` (`score_rlvr_aligned` in Python), and `psefo-neural eval` (`F1 = 0.9500` structural / `0.9762` hybrid precision on 484 real editorial claims).
- **Next-Generation Exact Kernel Foundations (`src/value.rs`, `src/multi.rs`)**: Added `AffineRat` (exact rational Affine Arithmetic eliminating linear dependency widening $x - x = 0$) and Belnap four-valued `Verdict4` + multi-source adjudication (`evaluate_multi_source`) + deterministic unique-key `N:1`/`1:1` multi-table joins (`join_tables`).

## [0.3.0] - 2026-12-20

### Added
- **Hardened Verification Suite (97.50% line coverage across the workspace)**: Raised real workspace line coverage from 84.93% to 97.50% (95.39% regions, 89.02% functions), bringing every core kernel module (`lexer`, `parse`, `rules`, `eval`, `value`, `model`, `format`, `prints`, `day`, `recheck`, `rounding`, `rows`) to 98.0%–100.0% line coverage via comprehensive semantic, boundary, MCP/LSP/CLI, ledger, and RLVR/alignment tests (#52, #53).
- **Mutation Testing across 9 Core Modules**: Executed `cargo-mutants` across 1,306 mutants in `src/prints.rs`, `src/day.rs`, `ledger/src/merkle.rs`, `src/recheck.rs`, `src/rows.rs`, `src/rounding.rs`, `src/value.rs`, `src/rules.rs` (99.1% kill rate), and `src/eval.rs` (90.8% kill rate), killing surviving mutants with dedicated regression tests in `tests/mutation_kills.rs` (#54, #55).
- **Deterministic CI Fuzzers & Scheduled `libFuzzer` Workflow**: Added deterministic invariant fuzzers (`tests/fuzz_invariants.rs`, `ledger/tests/fuzz_merkle.rs`), 4 `cargo-fuzz` targets under `fuzz/` (`fuzz_parse_format`, `fuzz_rat_interval`, `fuzz_rounding_day`, `fuzz_ledger_verify`), and a weekly/manual GitHub Actions fuzzing workflow (`.github/workflows/fuzz.yml`) (#54, #55).

### Fixed
- **Release Workflows**: Hardened npm (`NPM_TOKEN` check + `workflow_dispatch`) and PyPI (`macos-latest` runner + `workflow_dispatch`) publish workflows (#50, #51).

## [0.2.0] - 2026-12-19

### Added
- **Strict `E402` Dataset SHA-256 & Non-SQL Datasets**: Strict hash pinning and non-SQL frozen dataset support (#49).
- **Documentary Claims & `recheck_diff` / `seal`**: Documentary claim verification, causal `recheck_diff`, and cryptographic `seal` across Rust, Python (PyO3), TypeScript/WASM, and MCP (#49).
- **Native Python (PyO3), TypeScript/npm (WASM), and MCP Registry Metadata**: Shipped `pip install psefo`, `npm install psefo`, `server.json`, and offline WASM receipt signing (#45, #46, #48, #49).

## [0.1.0] - 2026-12-17

### Added
- **Psefo/1 Open Standard (Level 3)** (`spec/STANDARD.md`, `spec/language.md`, `spec/grammar.ebnf`), contract-tested JSON Schemas (`spec/psefo-1.schema.json`, `spec/psefo-check-1.schema.json`), and full conformance suites (`conformance/cases.json` 156/156 passing, `conformance/recheck.json` 42/42 passing).
- **Exact arbitrary-precision rational kernel** (`src/value.rs`, `src/eval.rs`, `tests/exact_arithmetic.rs`): zero-dependency `BigUint`, `Rat`, `Exact`, and `Interval` eliminating IEEE-754 floating-point drift, epsilon tolerances, and rounding errors even at trillion-scale exact cents.
- **Complete Psefo/1 grammar & evaluator**:
  - Series measures (`during each <col>`), movements (`rise`, `fall`, `change in <scalar> from <col> to <col>`, `from the previous <col>`), movement comparisons, inclusive range filters (`cell to cell`), and typed entity literals (`year 2021`).
  - Derived measures (`measure X is A (share_of | / | -) B [over N col]`) with rolling windows and transitive print closure.
  - Kleene three-valued disjunction (`or`) and parenthesized boolean grouping (`(A and B) or (C and D)`), universe qualifiers (`except`, `where`), `bottom N` alongside `top N`, and interval-sound `highest` / `lowest` summaries.
  - Multilingual passages (`psefo`, `section`, `figure`) with prose validation codes `E301`–`E305` and live `import "file.psefo"` resolution.
  - Differences (`more_than`), calendar-validated ISO dates (`unit "date"`, cited dates, localized printing for `pt`, `en`, `es`, `fr`, `de`), gaps, queried tables, preludes, and cryptographic SHA-256 prints (`claim`, `measures`, `data`, `text`).
- **Unified static type checker** (`src/codes.rs`, `src/rules.rs`) with 28 stable diagnostic codes (`E001`–`E501`).
- **Level-3 incremental `recheck` & revision propagation engine** (`src/recheck.rs`, `psefo recheck`) with causal attribution (`claim`, `measures`, `data`, `engine`, `unknown`) and engine-drift detection (`E501`).
- **Single-binary Rust CLI + built-in zero-dependency servers**:
  - CLI: `psefo check`, `record`, `recheck`, `tree`, `sql`, `fmt`, `schema`.
  - Model Context Protocol server (`psefo mcp`, stdio JSON-RPC 2.0).
  - Language Server Protocol server (`psefo lsp`, stdio JSON-RPC 2.0 with live diagnostics, hover, definition, completion, and formatting).
- **Pure-Rust neuro-symbolic workspace crate** (`neural/` — `psefo-neural`) implementing all 3 layers (multilingual claim detector, in-process RLVR reward oracle + closed-loop autoformalizer, semantic alignment checker + hard-negative generator + corpus JSONL exporter) with a zero-dependency pure-Rust MLP/Adam engine.
- **Editorial stone-and-turnstile brand identity** (`assets/logo.png`, `assets/logo-mark.svg`) and neuro-symbolic architecture guide (`docs/neural-architecture.md`).
