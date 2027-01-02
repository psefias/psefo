//! What a text says from somebody else, or on other statements: cited, concluded, queried, or not there yet.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn cited_block(&mut self, kind: &str) -> Read<(String, Body)> {
        let id = self.name("an id")?;
        // what is cited may be a day, or the words of the source ("12.527", "art. 5"), for the text to print;
        // nothing here checks them
        let mut number = None;
        let value = if kind != "cited" || self.token().kind == T::End || self.is_word(0, "source") {
            None
        } else if self.token().kind == T::String {
            let at = self.token().clone();
            let words = self.string("the words of the source")?;
            // 04/10/2026 is two days: a day is written as a day, never as words
            let numeric: Vec<&str> = words.trim().split(['/', '-', '.']).collect();
            if numeric.len() == 3
                && numeric.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
                && numeric.iter().any(|x| x.len() == 4)
            {
                return Self::fail_at("E002", format!("expected a whole date (2026-11-18), found \"{words}\""), &at);
            }
            if words.trim().is_empty() {
                return self.fail("E002", "what is cited is empty: write the words of the source, or none");
            }
            Some(words.into())
        } else if self.token().kind == T::Number {
            // a number, for each language to print its own way: 40.5 is 40,5 to a reader of Portuguese
            number = Some(self.printed()?);
            None
        } else {
            Some(self.day()?.into())
        };
        let origin = self.origin()?;
        let proved_in = if kind == "cited" && self.word("proved_in") {
            let book = self.name("the name of the book that proves it")?;
            self.need("claim")?;
            Some(ProvedIn { book, claim: self.name("the claim of that book")? })
        } else {
            None
        };
        let (reason, notes) = (self.string_after("because", "the reason")?, self.notes()?);
        if kind == "cited" && origin.source.is_none() {
            return self.fail("E103", "a cited sentence needs its source");
        }
        if kind == "unchecked" && reason.is_none() {
            return self.fail("E103", "an unchecked sentence needs its reason: because \"…\"");
        }
        if number.as_ref().is_some_and(|n| n.percent) {
            return self.fail("E201", "\"%\" in a cited number: the text prints it, after the number");
        }
        let cited = number.map_or_else(Entry::default, |n| Entry {
            exact: n.exact,
            decimals: n.decimals,
            value: Some(serde_json::json!(n.value)),
            ..Entry::default()
        });
        let value = value.or_else(|| cited.value.clone());
        Ok((
            id,
            Body::Entry(Entry {
                kind: if kind == "cited" { Kind::Cited } else { Kind::Unchecked },
                value,
                origin,
                reason,
                notes,
                proved_in,
                ..cited
            }),
        ))
    }
    pub(super) fn concluded_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("an id")?;
        let rule = if self.word("by") { Some(self.name("a rule")?) } else { None };
        self.need_or("from", "E103", "a conclusion says what it is drawn from: concluded ID from CLAIM, CLAIM because \"…\"")?;
        let premises = self.list(|p| p.name("a statement"))?;
        let unless = if self.word("unless") { self.list(|p| p.name("a statement"))? } else { vec![] };
        let reason = self.string_after("because", "how it follows")?;
        if rule.is_none() && reason.as_ref().is_none_or(|r| r.trim().is_empty()) {
            return self.fail("E103", "a conclusion says how it follows: by RULE, or because \"…\"");
        }
        let notes = self.notes()?;
        Ok((id, Body::Entry(Entry { kind: Kind::Concluded, rule, premises, unless, reason, notes, ..Entry::default() })))
    }
    pub(super) fn gap_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("an id")?;
        let e = Entry {
            kind: Kind::Gap,
            reason: Some(self.string("what is missing")?),
            issue: self.string_after("issue", "where it is being solved")?,
            by: self.string_after("written_by", "who wrote it")?,
            notes: self.notes()?,
            ..Entry::default()
        };
        Ok((id, Body::Entry(e)))
    }
    pub(super) fn queried_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("an id")?;
        // what the query answers: a number, or a name between quotes
        let (kind, value, exact, decimals) = if self.token().kind == T::String {
            (Kind::Label, self.string("the name")?.into(), None, None)
        } else {
            let p = self.printed()?;
            (Kind::Number, Num(p.value).json(), p.exact, p.decimals)
        };
        let mut e = Entry {
            kind,
            value: Some(value),
            exact,
            decimals,
            printed: self.string_after("as", "what the text shows")?,
            label: self.string_after("label", "what the number is")?,
            unit: self.string_after("unit", "the unit")?,
            base: self.string_after("base", "the base")?,
            period: self.string_after("during", "the period")?,
            origin: self.origin()?,
            by: self.string_after("written_by", "who wrote it")?,
            ran_at: if self.word("ran_at") { Some(self.moment()?) } else { None },
            notes: self.notes()?,
            ..Entry::default()
        };
        if self.word("columns") {
            e.columns = self.list(|p| p.string("a column"))?
        }
        if self.word("fills") {
            e.fills = self.list(|p| p.string("a table of the book"))?
        }
        e.prelude = self.string_after("after", "what runs before the query")?;
        e.query = self.string_after("sql", "the query")?;
        if e.query.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return self.fail("E103", "a queried answer shows its query: \"sql\" and the text below it");
        }
        if self.word("rows") {
            let at = self.token().clone();
            let mut rows = vec![];
            for (i, l) in self.string("the rows")?.lines().enumerate() {
                rows.push(serde_json::from_str(l).or_else(|_| {
                    Self::fail_at("E003", "a row is a list: [\"Beta\", 12]", &Token { line: at.line + i, ..at.clone() })
                })?)
            }
            e.rows = Some(rows)
        }
        Ok((id, Body::Entry(e)))
    }
    pub(super) fn editorial_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("an id")?;
        let p = self.printed()?;
        let e = Entry {
            value: Some(Num(p.value).json()),
            exact: p.exact,
            decimals: p.decimals,
            printed: self.string_after("as", "what the text shows")?,
            label: self.string_after("label", "what the number is")?,
            period: self.string_after("during", "the period")?,
            origin: self.origin()?,
            notes: self.notes()?,
            editorial: true,
            ..Entry::default()
        };
        if e.origin.source.is_none() {
            return self.fail("E103", "a number that no data gives says where it comes from: source \"…\"");
        }
        Ok((id, Body::Entry(e)))
    }
}
