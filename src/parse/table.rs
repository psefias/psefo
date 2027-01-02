//! A table, of rows or written, and a dossier.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn table_order(&mut self) -> Read<TableOrder> {
        self.need_or("by", "E101", "Say what orders the rows: \"order by <measure> [asc | desc]\"")?;
        let by = self.scalar()?;
        let asc = if self.word("asc") {
            true
        } else {
            let _ = self.word("desc");
            false
        };
        Ok(TableOrder { by, asc })
    }
    pub(super) fn table(&mut self) -> Read<Table> {
        self.need_or("of", "E101", "Say what the rows are: \"table of all cities\", \"table of top 10 cities by loans\"")?;
        if self.is_word(0, "claims") || self.is_word(0, "words") {
            return self.written_table();
        }
        let mut top = None;
        if self.is_word(0, "top") || self.is_word(0, "bottom") {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            top = Some((n, bottom));
        } else {
            self.need("all")?;
        }
        let Set { over, scope, except, subset } = self.set()?;
        let top = match top {
            Some((n, bottom)) => {
                self.need_or("by", "E101", "Say what puts them first: \"of top 10 cities by population\"")?;
                Some(Top { n, by: self.scalar()?, bottom })
            }
            None => None,
        };
        let order_at = self.token().clone();
        let order = if self.word("order") {
            if top.is_some() {
                return Self::fail_at("E002", "top/bottom tables are already ordered by their measure", &order_at);
            }
            Some(self.table_order()?)
        } else {
            None
        };
        let at = self.token().clone();
        let (mut lookup, mut ranking) = (None, false);
        if self.word("as") {
            if self.word("lookup") {
                if top.is_some() {
                    return Self::fail_at("E002", "a lookup has every row: write \"table of all … as lookup\"", &at);
                }
                lookup = Some(self.lookup_first(&over, scope.as_ref())?);
            } else if self.word("ranking") {
                ranking = true;
            } else {
                return Self::fail_at("E002", "A table is drawn whole, \"as lookup\", or \"as ranking\"", &at);
            }
        }
        let titles = self.in_languages("the title of the table")?;
        let (mut columns, mut highlight, mut total, mut says, mut note) =
            (vec![], vec![], Names::new(), IndexMap::new(), Names::new());
        let mut totals = vec![];
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("column") {
                let shows = Shown::Measure(self.scalar()?);
                let decimals = self.decimals()?;
                columns.push(TableColumn {
                    shows,
                    decimals,
                    beside: None,
                    titles: self.in_languages("the title of the column")?,
                });
            } else if self.word("words") {
                let shows = Shown::Words(self.name("a column")?);
                columns.push(TableColumn {
                    shows,
                    decimals: None,
                    beside: None,
                    titles: self.in_languages("the title of the column")?,
                });
            } else if self.word("highlight") {
                if !highlight.is_empty() {
                    return Self::fail_at("E204", "a table has one highlight list", &at);
                }
                let list = self.list(|p| p.entity(&over, scope.as_ref()))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("{} is highlighted twice", text(twice)), &at);
                }
                highlight = list;
            } else if self.word("with") {
                self.need_or("total", "E002", "expected \"with total\" followed by its label in each language")?;
                if self.word("of") {
                    self.need("all")?;
                    let of = self.token().clone();
                    let Set { over: other, scope, except, subset } = self.set()?;
                    if other != over {
                        let why = format!("the rows of the table are {over}, and this total is of {other}");
                        return Self::fail_at("E209", why, &of);
                    }
                    let titles = self.in_languages("the label of the total row")?;
                    totals.push(TableTotal { scope, except, subset, titles });
                    continue;
                }
                if !total.is_empty() {
                    return Self::fail_at("E204", "a table has one total row", &at);
                }
                total = self.in_languages("the label of the total row")?;
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a table has one note", &at);
                }
                note = self.in_languages("the note of the table")?;
            } else {
                return self.fail(
                    "E002",
                    format!("inside a table, expected column, words, highlight, with, says or note, found {}", self.seen()),
                );
            }
        }
        if columns.is_empty() {
            return self.fail("E103", "a table has no column: write \"column <measure>\" or \"words <column>\"");
        }
        Ok(Table {
            titles,
            over,
            scope,
            except,
            subset,
            top,
            order,
            lookup,
            ranking,
            highlight,
            total,
            totals,
            columns,
            written: None,
            says,
            note,
        })
    }
    /// `pt "1995" en "1995" pt "2026" en "2026"`: things side by side, a language said again begins the next.
    pub(super) fn side_by_side(&mut self, what: &str) -> Read<Vec<Names>> {
        let mut out = vec![Names::new()];
        while self.is_language() {
            let language = self.next().text;
            if out.last().is_some_and(|n| n.contains_key(&language)) {
                out.push(Names::new());
            }
            let words = self.string(what)?;
            if let Some(last) = out.last_mut() {
                last.insert(language, words);
            }
        }
        if out[0].is_empty() {
            return self.fail("E103", format!("{what} is missing: a language and its words, found {}", self.seen()));
        }
        Ok(out)
    }
    /// `table of claims` and `table of words`: the rows are written, and have a cell for each column.
    pub(super) fn written_table(&mut self) -> Read<Table> {
        let words = self.next().text == "words";
        let titles = self.in_languages("the title of the table")?;
        let (mut labels, mut columns, mut rows, mut note) = (Names::new(), vec![], vec![], Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("labels") {
                if !labels.is_empty() {
                    return Self::fail_at("E204", "a table has one head over the titles of its rows", &at);
                }
                labels = self.in_languages("the head over the titles of the rows")?;
            } else if self.word("columns") {
                if !columns.is_empty() {
                    return Self::fail_at("E204", "a table has one line of columns", &at);
                }
                columns = self.side_by_side("the title of a column")?;
            } else if self.word("row") {
                if columns.is_empty() {
                    return Self::fail_at(
                        "E103",
                        "the columns come before the rows: write \"columns\" and the title of each",
                        &at,
                    );
                }
                let titles = self.in_languages("the title of the row")?;
                let cells: Vec<WrittenCell> = if words {
                    self.need_or("says", "E002", "a row of a table of words \"says\" the words of each column")?;
                    self.side_by_side("the words of a cell")?.into_iter().map(WrittenCell::Said).collect()
                } else {
                    self.need_or("shows", "E002", "a row of a table of claims \"shows\" a claim for each column")?;
                    let mut ids = vec![];
                    while ids.len() < columns.len()
                        && self.token().kind != T::End
                        && !self.is_word(0, "row")
                        && !self.is_word(0, "note")
                    {
                        ids.push(WrittenCell::Claim(self.name("the id of a statement")?));
                    }
                    ids
                };
                if cells.len() != columns.len() {
                    let why = format!("this row has {} cells and the table has {} columns", cells.len(), columns.len());
                    return Self::fail_at("E103", why, &at);
                }
                rows.push(WrittenRow { titles, cells });
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a table has one note", &at);
                }
                note = self.in_languages("the note of the table")?;
            } else {
                let of = if words { "words" } else { "claims" };
                return self.fail(
                    "E002",
                    format!("inside a table of {of}, expected labels, columns, row or note, found {}", self.seen()),
                );
            }
        }
        if rows.is_empty() {
            return self.fail("E103", "a table has no row: write \"columns\" and then a \"row\" for each line");
        }
        Ok(Table {
            titles,
            over: String::new(),
            scope: None,
            except: vec![],
            subset: vec![],
            top: None,
            order: None,
            lookup: None,
            ranking: false,
            highlight: vec![],
            total: Names::new(),
            totals: vec![],
            columns: vec![],
            written: Some(Written { words, labels, columns, rows }),
            says: IndexMap::new(),
            note,
        })
    }
    /// `first "Alfa", "Beta"`: the rows the reader is offered before asking for one.
    pub(super) fn lookup_first(&mut self, over: &str, scope: Option<&Filter>) -> Read<Vec<Value>> {
        if !self.word("first") {
            return Ok(vec![]);
        }
        let at = self.token().clone();
        let first = self.list(|p| p.entity(over, scope))?;
        match first.iter().enumerate().find(|(i, x)| first[..*i].contains(x)) {
            Some((_, twice)) => Self::fail_at("E204", format!("{} comes first twice", text(twice)), &at),
            None => Ok(first),
        }
    }
    /// `dossier of all cities [order by ...]`: parametric profile template instantiated for every entity of a universe.
    pub(super) fn dossier(&mut self) -> Read<Dossier> {
        self.need_or("of", "E101", "Say what the profiles are of: \"dossier of all cities\"")?;
        let mut top = None;
        if self.is_word(0, "top") || self.is_word(0, "bottom") {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            top = Some((n, bottom));
        } else {
            self.need("all")?;
        }
        let Set { over, scope, except, subset } = self.set()?;
        let top = match top {
            Some((n, bottom)) => {
                self.need_or("by", "E101", "Say what puts them first: \"dossier of top 10 cities by loans\"")?;
                Some(Top { n, by: self.scalar()?, bottom })
            }
            None => None,
        };
        let order_at = self.token().clone();
        let order = if self.word("order") {
            if top.is_some() {
                return Self::fail_at("E002", "top/bottom dossiers are already ordered by their measure", &order_at);
            }
            Some(self.table_order()?)
        } else {
            None
        };
        let titles = self.in_languages("the title of the dossier")?;
        let (mut first, mut fields, mut figures, mut says, mut note) = (vec![], vec![], vec![], IndexMap::new(), Names::new());
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("first") {
                if !first.is_empty() {
                    return Self::fail_at("E204", "a dossier has one first list", &at);
                }
                let list = self.list(|p| p.entity(&over, scope.as_ref()))?;
                if let Some(twice) = list.iter().enumerate().find_map(|(i, x)| list[..i].contains(x).then_some(x)) {
                    return Self::fail_at("E204", format!("{} comes first twice", text(twice)), &at);
                }
                first = list;
            } else if self.word("field") {
                let shows = Shown::Measure(self.scalar()?);
                let decimals = self.decimals()?;
                let beside = if self.word("beside") {
                    self.need_or("median", "E101", "Say what is beside each value: \"beside median\"")?;
                    Some(Beside::Median)
                } else {
                    None
                };
                fields.push(TableColumn { shows, decimals, beside, titles: self.in_languages("the title of the field")? });
            } else if self.word("words") {
                let shows = Shown::Words(self.name("a column")?);
                fields.push(TableColumn {
                    shows,
                    decimals: None,
                    beside: None,
                    titles: self.in_languages("the title of the field")?,
                });
            } else if self.word("figure") {
                // Collect tokens of this nested figure until the next dossier clause at column <= at.column.
                let mut sub_tokens = vec![];
                while self.token().kind != T::End && (sub_tokens.is_empty() || self.token().column > at.column) {
                    sub_tokens.push(self.next());
                }
                let last = sub_tokens.last().unwrap_or(&at);
                sub_tokens.push(Token {
                    kind: T::End,
                    text: String::new(),
                    line: last.line,
                    column: last.column + last.width,
                    width: 0,
                });
                let mut sub = Parser {
                    asking: false,
                    list: sub_tokens,
                    at: 0,
                    vocabulary: self.vocabulary,
                    rows: self.rows,
                    unread: self.unread,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                let fig = sub.figure()?;
                if sub.token().kind != T::End {
                    return sub.fail("E002", format!("unexpected {}", sub.seen()));
                }
                figures.push(fig);
            } else if self.word("says") {
                let word = self.string("a word of the data")?;
                if says.insert(word.clone(), self.in_languages("how each language says it")?).is_some() {
                    return Self::fail_at("E204", format!("\"{word}\" is said twice"), &at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a dossier has one note", &at);
                }
                note = self.in_languages("the note of the dossier")?;
            } else {
                return self.fail(
                    "E002",
                    format!("inside a dossier, expected first, field, words, figure, says or note, found {}", self.seen()),
                );
            }
        }
        if fields.is_empty() && figures.is_empty() {
            return self.fail("E103", "a dossier needs at least one field, words column or figure");
        }
        Ok(Dossier { titles, over, scope, except, subset, top, order, first, fields, figures, says, note })
    }
}
