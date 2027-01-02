//! Where the numbers come from: a database, a dataset, its columns and totals, and the record of a check.
use super::*;

impl<'a> Parser<'a> {
    // ---- what the data are and what was recorded
    pub(super) fn database(&mut self) -> Read<Database> {
        self.need("frozen_on")?;
        let mut l = Database { frozen_on: self.day()?, tables: Names::new(), sql: None };
        while self.word("table") {
            let t = self.name("a table")?;
            self.need("snapshot")?;
            l.tables.insert(t, self.string("the snapshot")?);
        }
        if let Some(sql) = self.string_after("sql", "the preparation")? {
            if sql.trim().is_empty() {
                return self.fail("E103", "sql cannot be empty");
            }
            l.sql = Some(sql);
        }
        Ok(l)
    }
    pub(super) fn external(&mut self) -> Read<Source> {
        self.need("kind")?;
        let kind = self.name("what keeps the rows, as bigquery")?;
        self.need("address")?;
        let at = self.token().clone();
        let address = self.string("where the rows are")?;
        if address.trim().is_empty() {
            return Self::fail_at("E103", "a source says its address", &at);
        }
        Ok(Source { kind, address })
    }
    pub(super) fn dataset(&mut self) -> Read<Dataset> {
        let origin = self.origin()?;
        if origin.source.is_none() {
            return self.fail("E103", "a dataset says its source: source \"National Statistics, …\"");
        }
        let storage = self.string_after("storage", "the storage format")?;
        if let Some(format) = &storage
            && !["parquet", "jsonl"].contains(&format.as_str())
        {
            return self.fail("E103", format!("storage is \"parquet\" or \"jsonl\", not {format:?}"));
        }
        let database = self.string_after("database", "the version of the database")?;
        let from = if self.word("from") { Some(self.name("a source")?) } else { None };
        self.need("rows")?;
        let rows = self.integer("how many rows")?;
        let sha256 = if self.word("sha256") { Some(self.print("the print of the file")?) } else { None };
        let rows_sha256 = if self.word("rows_sha256") { Some(self.print("the print of the rows")?) } else { None };
        if rows_sha256.is_none() {
            if from.is_some() {
                return self.fail("E103", "a dataset from a source gives the print of its rows: rows_sha256 \"…\"");
            }
            if sha256.is_none() {
                self.need("sha256")?;
            }
        }
        let (mut notes, mut controls, mut public) = (vec![], Vec::<Control>::new(), vec![]);
        let (mut made_by, mut reads, mut reach) = (None, Vec::<ReadFrom>::new(), None);
        let (mut sql, mut collection, mut rule, mut query) = (None, None, None, None);
        loop {
            if self.word("sql") {
                if sql.is_some() {
                    return self.fail("E204", "sql written twice in a dataset");
                }
                let text = self.string("the query")?;
                if text.trim().is_empty() {
                    return self.fail("E103", "sql cannot be empty");
                }
                sql = Some(text);
            } else if self.word("made_by") {
                if made_by.is_some() {
                    return self.fail("E204", "made_by written twice in a dataset");
                }
                made_by = Some(self.name("a script")?);
            } else if self.word("reads") {
                let name = self.string("the dataset or the file it was computed from")?;
                if reads.iter().any(|r| r.name == name) {
                    return self.fail("E204", format!("\"{name}\" is read twice"));
                }
                let print = if self.word("print") { Some(self.print("the print of what was read")?) } else { None };
                reads.push(ReadFrom { name, print });
            } else if self.is_word(0, "latest") || self.is_word(0, "fixed") {
                if reach.is_some() {
                    return self.fail("E204", "a dataset is latest or fixed, once");
                }
                reach = Some(if self.word("latest") {
                    Reach::Latest(self.name("the column of the period")?)
                } else {
                    self.next();
                    self.need("because")?;
                    Reach::Fixed(self.string("the reason")?)
                });
            } else if self.word("collection") {
                if collection.is_some() {
                    return self.fail("E204", "collection written twice in a dataset");
                }
                collection = Some(self.string("the collection")?);
            } else if self.word("rule") {
                if rule.is_some() {
                    return self.fail("E204", "rule written twice in a dataset");
                }
                rule = Some(self.string("the rule")?);
            } else if self.word("query") {
                if query.is_some() {
                    return self.fail("E204", "query written twice in a dataset");
                }
                let text = self.string("the query")?;
                if text.trim().is_empty() {
                    return self.fail("E103", "query cannot be empty");
                }
                query = Some(text);
            } else if self.word("note") {
                notes.push(self.string("the note")?);
            } else if self.is_word(0, "control") {
                let at = self.token().clone();
                let c = self.control()?;
                let kind = |c: &Control| match &c.states {
                    Published::Total { .. } => (false, None),
                    Published::Every { per, .. } => (true, per.clone()),
                };
                if controls.iter().any(|o| o.column == c.column && o.only == c.only && kind(o) == kind(&c)) {
                    return Self::fail_at("E204", format!("the control of {} is given twice", c.column), &at);
                }
                controls.push(c)
            } else if self.word("public") {
                public.push(self.public_source()?)
            } else {
                break;
            }
        }
        if database.is_some() && sql.is_none() && collection.is_none() && rule.is_none() && query.is_none() && made_by.is_none() {
            return self.fail(
                "E103",
                "a dataset of the database shows how it was extracted: \"sql\", \"query\", \"collection\", \"rule\", or \"made_by\"",
            );
        }
        Ok(Dataset {
            origin,
            storage,
            database,
            from,
            rows,
            sha256,
            rows_sha256,
            made_by,
            reads,
            reach,
            controls,
            public,
            notes,
            sql,
            collection,
            rule,
            query,
        })
    }
    /// Who published the data, in every language of the book.
    pub(super) fn public_source(&mut self) -> Read<PublicSource> {
        let at = self.token().clone();
        self.need("institution")?;
        let institution = self.in_languages("the institution")?;
        self.need("survey")?;
        let survey = self.in_languages("the survey")?;
        if let Some(l) = crate::day::LANGUAGES.iter().find(|l| institution.contains_key(**l) != survey.contains_key(**l)) {
            return Self::fail_at("E301", format!("the institution and the survey do not both speak \"{l}\""), &at);
        }
        let covers = self.covers()?;
        let table = self.string_after("table", "the number of the table")?;
        Ok(PublicSource { institution, survey, covers, table })
    }
    /// What somebody else published of a column: its total, or a limit of every row.
    pub(super) fn control(&mut self) -> Read<Control> {
        self.need("control")?;
        let every = self.word("every");
        if !every && !self.word("total") {
            return self.fail("E002", format!("expected \"total\" or \"every\", found {}", self.seen()));
        }
        let column = self.name("a column")?;
        let per = if every && self.mark("/") { Some(self.name("a column")?) } else { None };
        let only = self.filter_after("for")?;
        let states = if every { Published::Every { every: self.row_limits()?, per } } else { self.total()? };
        let origin = self.origin()?;
        if origin.source.is_none() {
            return self.fail("E103", "a control says who published it: source \"National Statistics, Census 2022\"");
        }
        Ok(Control { column, only, states, origin })
    }
    /// A number a control compares with, kept whole.
    pub(super) fn whole_number(&mut self, what: &str) -> Read<Num> {
        let at = self.token().clone();
        let n = self.number(what)?;
        if Rat::parse_decimal(&at.text.replace('_', "")) != Rat::from_f64(n) {
            return Self::fail_at("E401", format!("{what} has more digits than a number keeps"), &at);
        }
        Ok(Num(n))
    }
    pub(super) fn total(&mut self) -> Read<Published> {
        self.need("is")?;
        let is = self.whole_number("the total")?;
        if !self.word("within") {
            return Ok(Published::Total { is, within: None });
        }
        let at = self.token().clone();
        let value = self.whole_number("the tolerance")?;
        let percent = self.mark("%");
        if value.0 <= 0.0 || percent && value.0 >= 100.0 {
            return Self::fail_at("E205", "a tolerance is above 0, and below 100%", &at);
        }
        self.need_or("because", "E103", "Say why the data differ from the source: because \"…\"")?;
        let because = self.string("the reason")?;
        if because.trim().is_empty() {
            return self.fail("E103", "the reason of the tolerance is empty");
        }
        Ok(Published::Total { is, within: Some(Tolerance { value, percent, because }) })
    }
    pub(super) fn row_limits(&mut self) -> Read<Bounds> {
        let at = self.token().clone();
        let mut limits = Bounds::default();
        while let Some(sign) = self.sign(0) {
            let t = self.next();
            let n = self.whole_number("the limit")?;
            if limits.slot(sign).replace(Operand::Number(n)).is_some() {
                return Self::fail_at("E204", format!("the limit \"{}\" is given twice", t.text), &t);
            }
            if !(self.is_word(0, "and") && self.sign(1).is_some()) {
                break;
            }
            self.next();
        }
        let value = |o: &Option<Operand>| if let Some(Operand::Number(n)) = o { Some(n.0) } else { None };
        let (low, high) = (value(&limits.gt).or(value(&limits.gte)), value(&limits.lt).or(value(&limits.lte)));
        if limits.given().next().is_none() {
            return self.fail("E103", format!("a control of every row says its limit: <= 200_000, found {}", self.seen()));
        }
        if low.zip(high).is_some_and(|(a, b)| a > b) {
            return Self::fail_at("E205", "no number is inside these limits", &at);
        }
        Ok(limits)
    }
    pub(super) fn record(&mut self) -> Read<Record> {
        use crate::eval::Verdict;
        let verdict = if self.word("true") {
            Verdict::True
        } else if self.word("false") {
            Verdict::False
        } else {
            self.need_or("unproven", "E002", "A record says true, false or unproven")?;
            Verdict::Unproven
        };
        self.need("at")?;
        let at = self.moment()?;
        self.need("engine")?;
        let engine = self.string("the engine")?;
        let mut r = Record {
            verdict,
            at,
            engine,
            result: self.string_after("result", "the result")?,
            note: self.string_after("note", "what the checker says")?,
            database: self.string_after("database", "the version of the database")?,
            prints: Names::new(),
            entities: IndexMap::new(),
            signatures: IndexMap::new(),
        };
        while self.word("print") {
            let of = self.name("written, claim, measures or data")?;
            r.prints.insert(of, self.print("a print")?);
        }
        while self.word("entity") {
            let name = self.string("a name")?;
            self.need("in")?;
            let universe = self.name("a universe")?;
            self.need("key")?;
            let key = self.cell()?;
            r.entities.entry(universe).or_default().insert(name, key);
        }
        while self.word("signed") {
            let lang = self.name("a language")?;
            self.need("by")?;
            let by = self.string("who signed")?;
            self.need("at")?;
            let at = self.moment()?;
            self.need("pair")?;
            r.signatures.insert(lang, Signature { by, at, pair: self.print("the pair")? });
        }
        Ok(r)
    }
}
