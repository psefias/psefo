//! The words claims are made of: a period, a universe, a measure, a term.
use super::*;

impl<'a> Parser<'a> {
    // ---- vocabulary
    pub(super) fn labels(&mut self) -> Read<Names> {
        let mut out = Names::new();
        while self.word("name") {
            let lang = self.name("a language")?;
            out.insert(lang, self.string("the name")?);
        }
        Ok(out)
    }
    pub(super) fn date(&mut self) -> Read<String> {
        if self.token().kind == T::Date {
            // a month is a day of it: 2026-13 is no month
            let at = self.next();
            let (day, month) = (at.text.clone(), at.text.len() == 7);
            return match crate::day::problem(&if month { format!("{day}-01") } else { day.clone() }) {
                Some(_) if month => Self::fail_at("E003", format!("there is no month {day} in the calendar"), &at),
                Some(why) => Self::fail_at("E003", why, &at),
                None => Ok(day),
            };
        }
        if self.token().kind == T::Number {
            Ok(self.next().text)
        } else {
            self.fail("E002", format!("expected a date, found {}", self.seen()))
        }
    }
    /// `covers 2021 to 2022`, kept as "2021/2022".
    pub(super) fn covers(&mut self) -> Read<String> {
        self.need("covers")?;
        let covers = self.date()?;
        Ok(if self.word("to") { format!("{covers}/{}", self.date()?) } else { covers })
    }
    pub(super) fn period(&mut self) -> Read<Period> {
        let covers = self.covers()?;
        Ok(Period { covers, data_as_of: if self.word("data_as_of") { Some(self.date()?) } else { None }, name: self.labels()? })
    }
    /// The name of a dataset, or `things KIND` and `relation NAME` of the packages, and the day they are of.
    fn data(&mut self, what: &str) -> Read<String> {
        let Some(of) = ["things", "relation", "paths", "series"].into_iter().find(|w| self.word(w)) else {
            return self.string(what);
        };
        let name = match of {
            "things" => self.list(|p| p.name("a kind"))?.join(", "),
            "paths" => self.list(|p| p.name("a relation"))?.join(", "),
            "series" => return Ok(psefo_core::series::table(&self.name("a series")?)),
            _ => self.name("a relation")?,
        };
        // after the table of a join, "on" says its columns
        if !(self.is_word(0, "on") && matches!(self.ahead(1).kind, T::Date | T::Number)) {
            return Ok(format!("{of} {name}"));
        }
        self.next();
        let at = self.token().clone();
        match self.date()? {
            day if day.len() == 10 => Ok(format!("{of} {name} on {day}")),
            _ => Self::fail_at("E003", "things are of a day: on 2024-05-10", &at),
        }
    }
    pub(super) fn joins(&mut self) -> Read<Vec<Join>> {
        let mut out = vec![];
        while self.word("join") {
            let table = self.data("the table to join")?;
            self.need("on")?;
            let on_left = self.name("a column of the left table")?;
            self.need_mark("=")?;
            let on_right = self.name("a column of the right table")?;
            let prefix = if self.word("prefix") { self.string("a column prefix")? } else { String::new() };
            out.push(Join { table, on_left, on_right, prefix });
        }
        Ok(out)
    }
    pub(super) fn universe(&mut self) -> Read<Universe> {
        self.need("from")?;
        let (data, joins, only) = (self.data("the data")?, self.joins()?, self.filter_after("only")?);
        self.need("key")?;
        let key = self.name("a column")?;
        let kinds = if self.word("of") { self.list(|p| p.name("a kind"))? } else { vec![] };
        let label = if self.word("label") { Some(self.name("a column")?) } else { None };
        self.need("size")?;
        let mut u = Universe {
            data,
            joins,
            only,
            key,
            kinds,
            label,
            size: self.integer("the size")?,
            sizes: IndexMap::new(),
            key_in: IndexMap::new(),
            lacks: vec![],
            name: Names::new(),
        };
        while self.word("sizes") {
            let column = self.name("a column")?;
            let sizes = self.list(|p| Ok((p.string("a value")?, p.integer("its size")?)))?;
            u.sizes.insert(column, sizes.into_iter().collect());
        }
        while self.word("key_in") {
            let data = self.data("the data")?;
            u.key_in.insert(data, self.name("a column")?);
        }
        while self.word("lacks") {
            let (key, name, scope) = (self.cell()?, self.string("the name")?, self.filter_after("in")?);
            self.need("because")?;
            u.lacks.push(Lack { key, name, scope, because: self.string("the reason")? })
        }
        u.name = self.labels()?;
        Ok(u)
    }
    pub(super) fn columns(&mut self) -> Read<Columns> {
        if !self.mark("(") {
            return Ok(Columns::One(self.name("a column")?));
        }
        let mut out = vec![self.name("a column")?];
        while self.mark("+") {
            out.push(self.name("a column")?)
        }
        self.need_mark(")")?;
        Ok(Columns::Sum(out))
    }
    pub(super) fn derived_part(&mut self) -> Read<DerivedPart> {
        let scalar = self.scalar()?;
        let over = if self.word("over") {
            let n = self.integer("the window size")?;
            if n == 0 || n > crate::rules::MAX_WINDOW {
                return self.fail("E401", format!("a window covers between 1 and {} periods", crate::rules::MAX_WINDOW));
            }
            Some((n, self.name("a column")?))
        } else {
            None
        };
        Ok(DerivedPart { scalar, over })
    }
    /// `"R$/hab." pt "reais por habitante" en "reais per person"`: the unit, and how each language says it.
    pub(super) fn unit_said(&mut self) -> Read<(String, Names)> {
        let unit = self.string("the unit")?;
        Ok((unit, if self.is_language() { self.in_languages("the unit")? } else { Names::new() }))
    }
    pub(super) fn measure(&mut self) -> Read<Measure> {
        if self.word("is") {
            let left = self.derived_part()?;
            let op = if self.word("share_of") {
                DerivedOp::ShareOf
            } else if self.mark("/") {
                DerivedOp::Ratio
            } else if self.mark("-") {
                DerivedOp::Minus
            } else if self.mark("+") {
                DerivedOp::Plus
            } else {
                return self.fail("E002", format!("expected \"share_of\", \"/\", \"+\" or \"-\", found {}", self.seen()));
            };
            let right = self.derived_part()?;
            self.need("unit")?;
            let (unit, unit_names) = self.unit_said()?;
            let base = self.string_after("base", "the base")?;
            let period = self
                .vocabulary
                .measures
                .get(&left.scalar.measure)
                .map(|m| m.period.clone())
                .unwrap_or_else(|| When::Named(String::new()));
            let name = self.labels()?;
            return Ok(Measure {
                data: String::new(),
                joins: vec![],
                only: None,
                column: None,
                ratio: None,
                sum: None,
                distinct: None,
                rows: false,
                leader: None,
                derived: Some(Derived { left, op, right }),
                unit,
                unit_names,
                base,
                period,
                rounded: None,
                absent: None,
                partial: None,
                name,
            });
        }
        self.need("from")?;
        let data = self.data("the data")?;
        let joins = self.joins()?;
        let mut m = Measure {
            data,
            joins,
            only: self.filter_after("only")?,
            column: None,
            ratio: None,
            sum: None,
            distinct: None,
            rows: false,
            leader: None,
            derived: None,
            unit: String::new(),
            unit_names: Names::new(),
            base: None,
            period: When::Named(String::new()),
            rounded: None,
            absent: None,
            partial: None,
            name: Names::new(),
        };
        if self.word("value") {
            m.column = Some(self.name("a column")?)
        } else if self.word("ratio") {
            let part = self.columns()?;
            self.need_mark("/")?;
            m.ratio = Some((part, self.columns()?))
        } else if self.word("sum") {
            m.sum = Some(self.name("a column")?)
        } else if self.word("count_rows") {
            m.rows = true
        } else if self.word("count_distinct") {
            m.distinct = Some(self.name("a column")?)
        } else if self.word("leader_of") {
            let of = self.name("a column")?;
            self.need("by")?;
            m.leader = Some(Leader { by: self.name("a column")?, of })
        } else {
            return self.fail(
                "E002",
                format!(
                    "expected \"value\", \"ratio\", \"sum\", \"count_rows\", \"count_distinct\" or \"leader_of\", found {}",
                    self.seen()
                ),
            );
        }
        self.need("unit")?;
        (m.unit, m.unit_names) = self.unit_said()?;
        m.base = self.string_after("base", "the base")?;
        self.need("during")?;
        let v = self.vocabulary;
        m.period = if self.word("each") {
            When::Each { each: self.name("the column of the time")? }
        } else {
            When::Named(self.known("periods", &v.periods)?)
        };
        if self.word("rounded") {
            m.rounded = Some(self.places()?)
        }
        if self.word("absent") {
            self.need("is")?;
            let (at, zero) = (self.token().clone(), self.number("0")?);
            if zero != 0.0 {
                return Self::fail_at("E003", "a missing row can only mean zero: \"absent is 0\"", &at);
            }
            self.need("because")?;
            m.absent = Some(Absent { value: 0, because: self.string("the reason")? });
        }
        if self.word("partial") {
            self.need("because")?;
            m.partial = Some(Partial {
                because: self.string("the reason")?,
                top_by: if self.word("top_by") { Some(self.name("a column")?) } else { None },
            })
        }
        m.name = self.labels()?;
        Ok(m)
    }
    pub(super) fn term(&mut self) -> Read<Term> {
        self.need("means")?;
        let mut t = Term { conditions: self.condition_top()?, name: self.labels()?, wording: IndexMap::new(), computed_in: None };
        fn term_ok(c: &Condition) -> bool {
            match c {
                Condition::Measured(_) | Condition::Row { .. } => true,
                Condition::And { and } => and.iter().all(term_ok),
                Condition::Or { or } => or.iter().all(term_ok),
                _ => false,
            }
        }
        if !t.conditions.iter().all(term_ok) {
            return Self::fail_at(
                "E003",
                "a term is made of conditions on measures: no \"not\", \"change\" or other term",
                &self.list[0],
            );
        }
        while self.word("wording") {
            let lang = self.name("a language")?;
            t.wording.insert(lang, self.list(|p| p.string("a piece of text"))?);
        }
        t.computed_in = self.string_after("computed_in", "the file")?;
        Ok(t)
    }
}
