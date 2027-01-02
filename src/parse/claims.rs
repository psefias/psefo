//! What a claim says: a quantity, its limits, a place, a movement, a quotation.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn scalar(&mut self) -> Read<Scalar> {
        Ok(Scalar { measure: self.a_measure()?, only: self.filter_after("for")? })
    }
    /// An entity: its key, "COLUMN cell", or its name when its universe has a label.
    pub(super) fn entity(&mut self, universe: &str, within: Option<&Filter>) -> Read<Value> {
        if self.word("key") {
            return self.cell();
        }
        let (at, u) = (self.token().clone(), &self.vocabulary.universes[universe]);
        if matches!(at.kind, T::Name | T::Quoted) && self.is_cell(1) && at.text == u.key {
            self.next();
            return self.cell();
        }
        if at.kind == T::Name && !u.kinds.is_empty() && !self.is_cell(0) {
            return self.a_thing(universe, u);
        }
        // any entity, in the form of a rule
        if u.label.is_none() || at.kind != T::String || at.text.starts_with('?') {
            return self.cell();
        }
        let name = self.string("a name")?;
        if self.unread {
            return Ok(serde_json::json!({ "name": name, "in": universe }));
        }
        let (own, none) = (self.own_rows(u), crate::book::NoRows);
        let over = own.as_ref().map(|c| c.over(&none));
        let Some(rows) = self.rows.or(over.as_ref().map(|o| o as &dyn Rows)) else {
            return Self::fail_at(
                "E211",
                format!("the rows of \"{universe}\" are needed to read the name \"{name}\": write its key"),
                &at,
            );
        };
        let mut keys = keys_of(rows, u, &name, within);
        match keys.len() {
            1 => {
                let key = keys.remove(0);
                self.entities.entry(universe.to_owned()).or_default().insert(name, key.clone());
                Ok(key)
            }
            0 => Self::fail_at("E211", format!("no \"{name}\" in {universe}"), &at),
            n => {
                let ids: Vec<&str> = match u.kinds.is_empty() {
                    true => vec![],
                    false => keys
                        .iter()
                        .filter_map(|k| typed::named(self.vocabulary, &u.kinds, &text(k)).first().map(|t| t.0))
                        .collect(),
                };
                let which = match ids.len() == n {
                    true => ids.join(" or "),
                    false => format!("key {}", keys.iter().map(text).collect::<Vec<_>>().join(" or ")),
                };
                Self::fail_at("E211", format!("\"{name}\" is the name of {n} {universe}: write {which}"), &at)
            }
        }
    }
    /// The rows that the text itself has, for who gave no data: a series, or a table of things.
    fn own_rows(&self, u: &Universe) -> Option<crate::catalogue::Catalogue> {
        (self.rows.is_none() && u.joins.is_empty() && crate::catalogue::read(&u.data).is_some())
            .then(|| crate::catalogue::Catalogue::only(self.vocabulary, &u.data))
    }
    /// An entity by the name of the thing it is: `harbor` in cities.
    fn a_thing(&mut self, universe: &str, u: &Universe) -> Read<Value> {
        let (at, id) = (self.token().clone(), self.name("a thing")?);
        let kinds = u.kinds.join(" or ");
        let Some((_, t)) = typed::thing(self.vocabulary, &u.kinds, &id) else {
            let other = self.vocabulary.things.get(&id).map(|t| format!(": it is {}", t.kind));
            let near = || hint(nearest(&id, typed::things(self.vocabulary, &u.kinds).map(|(i, _)| i)));
            return Self::fail_at("E203", format!("\"{id}\" is no {kinds}{}", other.unwrap_or_else(near)), &at);
        };
        if self.unread {
            return Ok(serde_json::json!({ "name": id, "in": universe }));
        }
        // a series has its things by their names: no row has to be read
        let of_series = u.data.strip_prefix("series ").filter(|_| u.only.is_none() && u.joins.is_empty() && u.key == "id");
        if of_series.and_then(|s| self.vocabulary.series.get(s)).is_some_and(|s| s.points.contains_key(&id)) {
            let key = Value::String(id.clone());
            self.entities.entry(universe.to_owned()).or_default().insert(id, key.clone());
            return Ok(key);
        }
        let (own, none) = (self.own_rows(u), crate::book::NoRows);
        let over = own.as_ref().map(|c| c.over(&none));
        let Some(rows) = self.rows.or(over.as_ref().map(|o| o as &dyn Rows)) else {
            return Self::fail_at(
                "E211",
                format!("the rows of \"{universe}\" are needed to read the name {id}: write its key"),
                &at,
            );
        };
        let mut keys = typed::keys(rows, u, &id, t);
        match keys.len() {
            1 => {
                let key = keys.remove(0);
                self.entities.entry(universe.to_owned()).or_default().insert(id, key.clone());
                Ok(key)
            }
            0 => Self::fail_at("E211", format!("{universe} has no {id}: no key of its rows is one of its names"), &at),
            n => Self::fail_at(
                "E211",
                format!("{id} is {n} keys of {universe}: write key {}", keys.iter().map(text).collect::<Vec<_>>().join(" or ")),
                &at,
            ),
        }
    }
    /// "median", "simple mean", "mean weighted_by w of", "percentile 90", "highest", "lowest": before a measure.
    pub(super) fn summary(&mut self) -> Read<Option<Summary>> {
        if self.is_word(1, "of") || self.is_word(1, "for") {
            return Ok(None);
        }
        if self.word("total") {
            return Ok(None);
        }
        if self.word("median") {
            return Ok(Some(Summary::Median));
        }
        if self.word("highest") {
            return Ok(Some(Summary::Highest));
        }
        if self.word("lowest") {
            return Ok(Some(Summary::Lowest));
        }
        if self.word("simple") {
            self.need("mean")?;
            return Ok(Some(Summary::Mean));
        }
        if self.word("percentile") {
            let at = self.token().clone();
            let p = self.number("the percentile")?;
            if !(0.0..=100.0).contains(&p) {
                return Self::fail_at("E401", "a percentile goes from 0 to 100", &at);
            }
            return Ok(Some(Summary::Percentile(Num(p))));
        }
        if !self.is_word(0, "mean") {
            return Ok(None);
        }
        if !self.is_word(1, "weighted_by") {
            return self
                .fail("E105", "write \"simple mean\", where every place weighs the same, or \"mean weighted_by <measure> of\"");
        }
        self.next();
        self.next();
        let by = self.scalar()?;
        self.need("of")?;
        Ok(Some(Summary::WeightedMean(by)))
    }
    pub(super) fn except_and_where(&mut self, over: &str, scope: Option<&Filter>) -> Read<(Vec<Value>, Vec<Condition>)> {
        let except = if self.word("except") { self.list(|p| p.entity(over, scope))? } else { vec![] };
        let subset = if self.word("where") { self.condition_top()? } else { vec![] };
        Ok((except, subset))
    }
    pub(super) fn quantity(&mut self) -> Read<Quantity> {
        let summary = self.summary()?;
        let scalar = self.scalar()?;
        self.need_or("of", "E101", "A value has a place: \"of all <universe>\", or \"of\" and the place")?;
        if self.word("all") {
            let over = self.a_universe()?;
            let scope = self.filter_after("in")?;
            let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
            return Ok(Quantity { summary, scalar, at: None, over: Some(over), scope, except, subset, top: None });
        }
        if (self.is_word(0, "top") || self.is_word(0, "bottom")) && self.ahead(1).kind == T::Number {
            let bottom = self.next().text == "bottom";
            let at = self.token().clone();
            let n = self.integer("how many")?;
            if n == 0 {
                return Self::fail_at("E401", format!("the {} 0 is nobody", if bottom { "bottom" } else { "top" }), &at);
            }
            let (over, scope) = (self.a_universe()?, self.filter_after("in")?);
            let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
            self.need_or("by", "E101", "Say what puts them first: \"of top 10 cities by population\"")?;
            return Ok(Quantity {
                summary,
                scalar,
                at: None,
                over: Some(over),
                scope,
                except,
                subset,
                top: Some(Top { n, by: self.scalar()?, bottom }),
            });
        }
        if summary.is_some() {
            return self.fail("E101", "a mean, a median or a percentile is of many: \"of all <universe>\"");
        }
        // a measure that is a series says of whom it is: "population for year 2022 of harbor"
        let alone = self.vocabulary.series.contains_key(&scalar.measure)
            && (self.token().kind == T::Name && !self.is_cell(1) || self.token().kind == T::String && !self.is_word(1, "in"));
        let thing = self.token().kind == T::Name && self.is_word(1, "in") || alone;
        if self.token().kind != T::String && !self.is_word(0, "key") && !thing {
            return Ok(Quantity {
                summary,
                scalar,
                at: Some(self.filter()?),
                over: None,
                scope: None,
                except: vec![],
                subset: vec![],
                top: None,
            });
        }
        // the universe comes after the name, so it is read first
        let back = self.at;
        self.next();
        if self.is_cell(0) {
            self.next();
        }
        let universe = if alone && !self.is_word(0, "in") {
            scalar.measure.clone()
        } else {
            self.need_or("in", "E101", "Say where the name is: \"Beta\" in cities")?;
            self.a_universe()?
        };
        let rest = if self.mark(",") { self.filter()? } else { Filter::new() };
        let after = std::mem::replace(&mut self.at, back);
        // of two places with one name, the rest of the place may say which: "Springfield" in cities, region "North"
        let u = &self.vocabulary.universes[&universe];
        let within: Filter = rest
            .iter()
            .filter(|(c, _)| self.rows.is_some_and(|r| r.rows(&u.data).first().is_some_and(|x| x.contains_key(*c))))
            .map(|(c, v)| (c.clone(), v.clone()))
            .collect();
        let key = self.entity(&universe, Some(&within))?;
        self.at = after;
        // the dataset of the measure may have the key under another name
        let data = self.vocabulary.measures.get(&scalar.measure).map_or("", |m| &m.data);
        let mut at = Filter::from_iter([(self.vocabulary.universes[&universe].key_in(data).to_owned(), key)]);
        at.extend(rest);
        let q = Quantity { summary, scalar, at: Some(at), over: None, scope: None, except: vec![], subset: vec![], top: None };
        match crate::rules::at_entity(self.vocabulary, &universe, &q) {
            Some(d) => Self::fail_at(d.code, d.message, &self.list[back]),
            None => Ok(q),
        }
    }
    pub(super) fn operand(&mut self) -> Read<(Operand, bool)> {
        if self.mark("(") {
            let q = self.quantity()?;
            self.need_mark(")")?;
            return Ok((Operand::Quantity(Box::new(q)), false));
        }
        if self.word("value_of") {
            return Ok((Operand::ValueOf { number: self.name("the id of a claim")? }, false));
        }
        let raw = self.token().text.replace('_', "");
        let v = self.number("a limit")?;
        let n = Num(v);
        if self.mark("/") {
            return Ok((Operand::Ratio { ratio: (n, Num(self.number("a number")?)) }, false));
        }
        let op = if Rat::parse_decimal(&raw) != Rat::from_f64(v) { Operand::Exact { exact: raw } } else { Operand::Number(n) };
        Ok((op, self.mark("%")))
    }
    pub(super) fn sign(&self, n: usize) -> Option<Sign> {
        let t = self.ahead(n);
        (t.kind == T::Mark).then(|| Sign::from_mark(&t.text)).flatten()
    }
    pub(super) fn bounds(&mut self) -> Read<(Bounds, bool)> {
        let (mut bounds, mut percent) = (Bounds::default(), false);
        if self.sign(0).is_none() {
            let low = self.operand()?;
            self.need_or("to", "E103", "A limit is \"> 5\", \"<= 5\", \"= 5\" or \"4 to 6\"")?;
            let high = self.operand()?;
            return Ok((Bounds { gte: Some(low.0), lte: Some(high.0), ..bounds }, low.1 || high.1));
        }
        while let Some(sign) = self.sign(0) {
            let t = self.next();
            if bounds.slot(sign).is_some() {
                return Self::fail_at("E204", format!("the limit \"{}\" is given twice", t.text), &t);
            }
            let (o, p) = self.operand()?;
            *bounds.slot(sign) = Some(o);
            percent |= p;
            if self.is_word(0, "and") && self.sign(1).is_some() {
                self.next();
            } else {
                break;
            }
        }
        Ok((bounds, percent))
    }
    /// The place of what is asked, in a question.
    pub(super) fn open(&mut self, mark: &str) -> bool {
        self.asking && self.mark(mark)
    }
    pub(super) fn printed(&mut self) -> Read<Printed> {
        if self.open("?") {
            let percent = self.mark("%");
            let decimals = if self.word("decimals") { Some(self.places()?) } else { None };
            return Ok(Printed { asked: true, value: 1.0, exact: None, decimals, percent });
        }
        let raw = self.token().text.clone();
        let clean = raw.replace('_', "");
        let (value, percent) = (self.number("the printed number")?, self.mark("%"));
        let exact = (Rat::parse_decimal(&clean) != Rat::from_f64(value)).then_some(clean);
        let decimals = if self.word("exact") {
            None
        } else if self.word("decimals") {
            Some(self.places()?)
        } else {
            Some(raw.split_once('.').map_or(0, |(_, d)| d.chars().take_while(char::is_ascii_digit).count() as u32))
        };
        Ok(Printed { asked: false, value, exact, decimals, percent })
    }
    pub(super) fn is_range(&self) -> bool {
        let mut n = 0;
        if self.is_mark(0, "(") {
            let mut depth = 0usize;
            loop {
                if self.is_mark(n, "(") {
                    depth += 1;
                } else if self.is_mark(n, ")") {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        n += 1;
                        break;
                    }
                } else if self.ahead(n).kind == T::End {
                    return false;
                }
                n += 1;
            }
        } else if self.is_word(0, "value_of") {
            n = 2;
        } else if self.ahead(0).kind == T::Number {
            n = 1;
            if self.is_mark(n, "/") {
                n += 2
            }
            if self.is_mark(n, "%") {
                n += 1
            }
        } else {
            return false;
        }
        self.is_word(n, "to")
    }
    /// After "is": a printed number, limits, or both.
    pub(super) fn stated(&mut self) -> Read<Stated> {
        let at = self.token().clone();
        if self.sign(0).is_some() || self.is_range() {
            let (b, percent) = self.bounds()?;
            return Ok(Stated { printed: None, bounds: Some(b), percent, at });
        }
        if at.kind != T::Number && !(self.asking && self.is_mark(0, "?")) {
            return self.fail("E103", format!("expected a number or a limit, found {}", self.seen()));
        }
        let printed = self.printed()?;
        let percent = printed.percent;
        if printed.asked || !self.word("and") {
            return Ok(Stated { printed: Some(printed), bounds: None, percent, at });
        }
        let (b, p) = self.bounds()?;
        Ok(Stated { printed: Some(printed), bounds: Some(b), percent: percent || p, at })
    }
    pub(super) fn unit_is(s: &Stated, unit: &str, what: &str) -> Read<()> {
        if s.percent && unit != "%" {
            Self::fail_at("E201", format!("\"%\" in {what}, whose unit is \"{unit}\""), &s.at)
        } else {
            Ok(())
        }
    }
    pub(super) fn unit(&self, measure: &str) -> &'a str {
        self.vocabulary.measures.get(measure).map_or("", |m| &m.unit)
    }
    pub(super) fn decimals(&mut self) -> Read<Option<u32>> {
        if self.word("decimals") { self.places().map(Some) } else { Ok(None) }
    }

    // ---- conditions (`and` binds tighter than `or` both at top level and inside parentheses)
    pub(super) fn condition_and_group(&mut self) -> Read<Condition> {
        let first = self.condition()?;
        if !self.is_word(0, "and") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.word("and") {
            items.push(self.condition()?);
        }
        Ok(Condition::And { and: items })
    }
    pub(super) fn condition_group(&mut self) -> Read<Condition> {
        let first = self.condition_and_group()?;
        if !self.is_word(0, "or") {
            return Ok(first);
        }
        let mut branches = vec![first];
        while self.word("or") {
            branches.push(self.condition_and_group()?);
        }
        Ok(Condition::Or { or: branches })
    }
    pub(super) fn condition_top(&mut self) -> Read<Vec<Condition>> {
        match self.condition_group()? {
            Condition::And { and } => Ok(and),
            other => Ok(vec![other]),
        }
    }
    pub(super) fn direction(&mut self) -> Option<Direction> {
        if self.word("rise") {
            Some(Direction::Rise)
        } else if self.word("fall") {
            Some(Direction::Fall)
        } else if self.is_word(0, "change") && self.is_word(1, "in") {
            self.next();
            Some(Direction::Change)
        } else {
            None
        }
    }
    pub(super) fn condition(&mut self) -> Read<Condition> {
        if self.mark("(") {
            let c = self.condition_group()?;
            self.need_mark(")")?;
            return Ok(c);
        }
        if self.word("not") {
            let c = self.condition()?;
            if matches!(c, Condition::Not { .. }) {
                return self.fail("E002", "\"not\" is written once");
            }
            return Ok(Condition::Not { not: Box::new(c) });
        }
        if self.word("meets") {
            let v = self.vocabulary;
            return Ok(Condition::Term { term: self.known("terms", &v.terms)? });
        }
        if self.word("some") {
            self.need("row")?;
            self.need_mark("(")?;
            let row = self.conditions(Self::measured)?;
            self.need_mark(")")?;
            return Ok(Condition::Row { row });
        }
        if let Some(direction) = self.direction() {
            self.need("in")?;
            let scalar = self.scalar()?;
            self.need("from")?;
            self.need("the")?;
            self.need("previous")?;
            let previous = self.name("a column")?;
            let (bounds, percent) = self.bounds()?;
            if percent && self.unit(&scalar.measure) == "%" {
                return self.fail(
                    "E207",
                    format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", scalar.measure),
                );
            }
            return Ok(Condition::Previous { direction, scalar, previous, bounds, percent, decimals: self.decimals()? });
        }
        if self.word("change") {
            let at = self.token().clone();
            self.need("from")?;
            let from = self.scalar()?;
            self.need("to")?;
            let to = self.scalar()?;
            let (bounds, percent) = self.bounds()?;
            if percent {
                let unit = self.unit(&from.measure);
                if unit == "%" {
                    return Self::fail_at(
                        "E207",
                        format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", from.measure),
                        &at,
                    );
                }
                return Self::fail_at("E201", format!("\"%\" in change of {}, whose unit is \"{unit}\"", from.measure), &at);
            }
            return Ok(Condition::Change { from, to, bounds, decimals: self.decimals()? });
        }
        Ok(Condition::Measured(self.measured()?))
    }
    pub(super) fn measured(&mut self) -> Read<Measured> {
        let (at, scalar) = (self.token().clone(), self.scalar()?);
        let (bounds, percent) = if self.sign(0).is_some() { self.bounds()? } else { Default::default() };
        let unit = self.unit(&scalar.measure);
        if percent && unit != "%" {
            return Self::fail_at("E201", format!("\"%\" in {}, whose unit is \"{unit}\"", scalar.measure), &at);
        }
        if bounds.is_empty()
            && self.is_word(0, "is")
            && let Some(is) = [("equal_to", Relation::Equal), ("different_from", Relation::Different)]
                .into_iter()
                .find_map(|(w, is)| self.is_word(1, w).then_some(is))
        {
            self.next();
            self.next();
            let against = Some(Against { is, scalar: self.scalar()? });
            return Ok(Measured { scalar, bounds, is: None, among: None, tied: false, against, decimals: None });
        }
        // "is" and a limit belongs to the count around the condition: "have seats >= 4 is = 5"
        let named = self.is_word(0, "is") && (self.ahead(1).kind == T::String || self.is_word(1, "one_of"));
        let is = if named {
            self.next();
            Some(if self.word("one_of") {
                OneOrMore::More(self.list(|p| p.string("a name"))?)
            } else {
                OneOrMore::One(self.string("a name")?)
            })
        } else {
            None
        };
        let among = if self.word("among") { Some(self.string("a name")?) } else { None };
        let mut c = Measured { scalar, bounds, is, among, tied: self.word("tied"), against: None, decimals: None };
        if c.bounds.is_empty() && !c.named() {
            return self.fail(
                "E103",
                format!(
                    "what is said of \"{}\"? Write a limit (\"< 50\"), is \"…\", among \"…\" or is equal_to another measure",
                    c.scalar.measure
                ),
            );
        }
        c.decimals = self.decimals()?;
        Ok(c)
    }
    pub(super) fn conditions<X>(&mut self, one: impl Fn(&mut Self) -> Read<X>) -> Read<Vec<X>> {
        let mut out = vec![one(self)?];
        while self.word("and") {
            out.push(one(self)?)
        }
        Ok(out)
    }
    pub(super) fn have(&mut self) -> Read<Vec<Condition>> {
        self.need_or("have", "E103", "Say what they have: \"have <measure> < 50%\"")?;
        self.condition_top()
    }

    // ---- claims
    /// "of 4 cities in region \"North\"": the total is checked against the vocabulary.
    pub(super) fn set(&mut self) -> Read<Set> {
        let at = self.token().clone();
        let total = if at.kind == T::Number { Some(self.integer("how many there are")?) } else { None };
        self.set_of(total, &at)
    }
    pub(super) fn set_of(&mut self, total: Option<u64>, at: &Token) -> Read<Set> {
        let over = self.a_universe()?;
        let scope = self.filter_after("in")?;
        let (except, subset) = self.except_and_where(&over, scope.as_ref())?;
        let set = Set { over, scope, except, subset };
        if let Some(total) = total {
            match self.vocabulary.universes[&set.over].expected(set.scope.as_ref()) {
                None if crate::model::searched(set.scope.as_ref()).is_some() => {
                    return Self::fail_at("E212", "nobody declares how many a search finds: leave out the total", at);
                }
                None => {
                    return Self::fail_at(
                        "E212",
                        format!("the number of {} there is not declared: add it to \"sizes\", or leave out the total", set.over),
                        at,
                    );
                }
                Some(size) if set.except.is_empty() && set.subset.is_empty() && size != total => {
                    return Self::fail_at("E212", format!("there are {size} {} there, not {total}", set.over), at);
                }
                Some(size)
                    if !set.except.is_empty()
                        && set.subset.is_empty()
                        && size.saturating_sub(set.except.len() as u64) != total =>
                {
                    return Self::fail_at(
                        "E212",
                        format!("there are {} {} there, not {total}", size.saturating_sub(set.except.len() as u64), set.over),
                        at,
                    );
                }
                _ => {}
            }
        }
        Ok(set)
    }
    pub(super) fn of_set(&mut self) -> Read<Set> {
        if !self.word("of") {
            return self.fail(
                "E101",
                format!("a superlative needs its set: \"of 4 cities in region \"North\"\"; found {}", self.seen()),
            );
        }
        self.set()
    }
    pub(super) fn count(&mut self) -> Read<Entry> {
        let percent_word = self.is_word(0, "percent");
        let (printed, percent, set) = if percent_word || self.is_word(0, "number") {
            self.next();
            self.need("of")?;
            (None, percent_word, self.set()?)
        } else {
            let printed = self.printed()?;
            let of = self.word("of");
            let at = self.token().clone();
            if !matches!(at.kind, T::Number | T::Name | T::Quoted) || self.is_word(0, "have") {
                return self.fail("E101", "a count needs its set: \"2 of 4 cities in region \"North\"\"");
            }
            let percent = printed.percent;
            (Some(printed), percent, if of { self.set()? } else { self.set_of(None, &at)? })
        };
        let conditions = if self.is_word(0, "have") { self.have()? } else { vec![] };
        let is = if self.word("is") { Some(self.bounds()?) } else { None };
        if is.as_ref().is_some_and(|b| b.1) && !percent {
            return self.fail("E201", "\"%\" in a count: write \"percent of\"");
        }
        let number = self.word("as");
        if number {
            self.need("number")?
        }
        if printed.is_none() && is.is_none() {
            return self.fail("E103", "how many? Write the number, or \"is\" and a limit");
        }
        let unit = if percent { Some(CountAs::Percent) } else { number.then_some(CountAs::Number) };
        Ok(Self::entry(Claim::Count { set, conditions, unit, is: is.map(|b| b.0) }, printed))
    }
    pub(super) fn entry(claim: Claim, printed: Option<Printed>) -> Entry {
        match printed {
            Some(p) if p.asked => Entry { decimals: p.decimals, claim: Some(claim), ..Entry::default() },
            Some(p) => Entry {
                value: Some(Num(p.value).json()),
                exact: p.exact,
                decimals: p.decimals,
                claim: Some(claim),
                ..Entry::default()
            },
            None => Entry { kind: Kind::Fact, claim: Some(claim), ..Entry::default() },
        }
    }
    pub(super) fn rank(&mut self) -> Read<Entry> {
        let back = self.at;
        let asked_who = self.open("?");
        let first = if asked_who { self.ahead(0).clone() } else { self.next() };
        if !asked_who
            && ((first.text == "key" && first.kind == T::Name) || (matches!(first.kind, T::Name | T::Quoted) && self.is_cell(0)))
        {
            self.next();
        }
        self.need("is")?;
        let asked_place = self.open("?");
        let position = if asked_place { 0 } else { self.place()? };
        let order = self.order()?;
        let set = self.of_set()?;
        let after = std::mem::replace(&mut self.at, back);
        let who = if asked_who { Value::Null } else { self.entity(&set.over, set.scope.as_ref())? };
        self.at = after;
        self.need_or("by", "E103", "By which measure?")?;
        let by = self.by()?;
        let decimals = self.decimals()?;
        let asked = asked_who || asked_place;
        let ties = if asked {
            if self.is_word(0, "without_ties") || self.is_word(0, "tied_with") {
                return self.fail("E002", "a question about a place does not say the tie: the answer does");
            }
            vec![]
        } else if self.word("without_ties") {
            vec![]
        } else if self.word("tied_with") {
            self.list(|p| p.entity(&set.over, set.scope.as_ref()))?
        } else {
            return self
                .fail("E102", format!("a position says \"without_ties\" or \"tied_with\" and who; found {}", self.seen()));
        };
        if position == 0 && !asked_place {
            return Self::fail_at("E003", "a position starts at 1st", &self.list[back]);
        }
        Ok(Self::entry(Claim::Rank { set, by, order, who, position, ties, decimals }, None))
    }
    /// The questions that have many lines: "? are 1st to 5th highest of …", "MEASURE of each UNIVERSE is ?".
    pub(super) fn question(&mut self) -> Read<Question> {
        if self.is_mark(0, "?") && self.is_word(1, "are") {
            self.next();
            self.next();
            let at = self.token().clone();
            let from = self.place()?;
            self.need("to")?;
            let to = self.place()?;
            if from == 0 || to < from {
                return Self::fail_at("E003", "places go from the first to the last: \"1st to 5th\"", &at);
            }
            let (order, set) = (self.order()?, self.of_set()?);
            self.need_or("by", "E103", "By which measure?")?;
            let (by, decimals) = (self.by()?, self.decimals()?);
            if self.is_word(0, "without_ties") || self.is_word(0, "tied_with") {
                return self.fail("E002", "a question about a place does not say the tie: the answer does");
            }
            let with = if self.word("with") { self.conditions(|p| p.scalar())? } else { vec![] };
            return Ok(Question::Places { set, by, order, from, to, decimals, with });
        }
        let each = self.list[self.at..]
            .windows(2)
            .any(|t| t.iter().all(|t| t.kind == T::Name) && t[0].text == "of" && t[1].text == "each");
        if !each {
            return self.statement().map(Question::One);
        }
        let scalars = self.conditions(|p| p.scalar())?;
        self.need("of")?;
        self.need("each")?;
        let at = self.token().clone();
        let set = self.set_of(None, &at)?;
        self.need("is")?;
        let s = self.stated()?;
        let Some(p) = s.printed.as_ref().filter(|p| p.asked) else {
            return Self::fail_at("E103", "the value of each one is asked: \"is ?\"", &s.at);
        };
        if let [scalar] = &scalars[..] {
            Self::unit_is(&s, self.unit(&scalar.measure), &scalar.measure)?
        } else if p.percent {
            return Self::fail_at("E003", "of many measures, each has its unit: \"is ?\"", &s.at);
        }
        Ok(Question::Each { scalars, set, decimals: p.decimals })
    }
    pub(super) fn place(&mut self) -> Read<u64> {
        if self.token().kind != T::Ordinal {
            return self.fail("E002", format!("expected a position (\"1st\", \"9th\"), found {}", self.seen()));
        }
        Ok(self.next().text.trim_end_matches(char::is_alphabetic).replace('_', "").parse().unwrap_or(0))
    }
    pub(super) fn order(&mut self) -> Read<Order> {
        if self.word("lowest") {
            Ok(Order::Lowest)
        } else if self.word("highest") {
            Ok(Order::Highest)
        } else {
            self.fail("E002", format!("expected \"lowest\" or \"highest\", found {}", self.seen()))
        }
    }
    pub(super) fn by(&mut self) -> Read<By> {
        if !self.word("change") {
            return self.scalar().map(By::Value);
        }
        self.need("from")?;
        let from = self.scalar()?;
        self.need("to")?;
        Ok(By::Change { from, to: self.scalar()? })
    }
    pub(super) fn only(&mut self) -> Read<Entry> {
        if self.open("?") {
            let set = self.of_set()?;
            return Ok(Self::entry(Claim::Only { set, conditions: self.have()?, who: vec![] }, None));
        }
        let back = self.at;
        loop {
            let named = !self.is_word(0, "key") && matches!(self.token().kind, T::Name | T::Quoted);
            if named && !self.is_cell(0) && !self.is_cell(1) {
                // the name of a thing: whose it is, is known after the set
                self.next();
            } else {
                if !self.word("key") && named && self.is_cell(1) {
                    self.next();
                }
                self.cell()?;
            }
            if !self.mark(",") {
                break;
            }
        }
        let set = self.of_set()?;
        let after = std::mem::replace(&mut self.at, back);
        let who = self.list(|p| p.entity(&set.over, set.scope.as_ref()))?;
        self.at = after;
        Ok(Self::entry(Claim::Only { set, conditions: self.have()?, who }, None))
    }
    pub(super) fn movement(&mut self) -> Read<Movement> {
        let direction = if self.word("rise") {
            Direction::Rise
        } else if self.word("fall") {
            Direction::Fall
        } else {
            self.need("change")?;
            Direction::Change
        };
        self.need("in")?;
        let scalar = self.scalar()?;
        self.need("from")?;
        let (fc, fv) = self.column_filter(false)?;
        self.need("to")?;
        let (tc, tv) = self.column_filter(false)?;
        Ok(Movement { direction, scalar, from: Filter::from_iter([(fc, fv)]), to: Filter::from_iter([(tc, tv)]) })
    }
    pub(super) fn moved(&mut self) -> Read<Entry> {
        let movement = self.movement()?;
        if !self.word("is") {
            return self.fail("E103", "how much is the movement? Write \"is\" and a number, a limit or a comparison");
        }
        for (w, is) in [("higher_than", Relation::Greater), ("lower_than", Relation::Less), ("equal_to", Relation::Equal)] {
            if self.word(w) {
                return Ok(Self::entry(
                    Claim::CompareMovements { left: movement, right: self.movement()?, is, decimals: self.decimals()? },
                    None,
                ));
            }
        }
        let s = self.stated()?;
        let points = self.word("points");
        let m_unit = self.unit(&movement.scalar.measure);
        if m_unit == "%" && s.percent {
            return Self::fail_at(
                "E207",
                format!("{} is in \"%\": a change between two percentages says \"points\", not \"%\"", movement.scalar.measure),
                &s.at,
            );
        }
        let unit = if points {
            MoveUnit::Points
        } else if s.percent {
            MoveUnit::Percent
        } else {
            MoveUnit::Units
        };
        Ok(Self::entry(Claim::Movement { movement, unit, is: s.bounds }, s.printed))
    }
    pub(super) fn change(&mut self, direction: Option<Direction>) -> Read<Entry> {
        let at = self.token().clone();
        let unit = if !self.word("in") {
            None
        } else if self.word("points") {
            Some(ChangeAs::Points)
        } else if self.word("percent") {
            Some(ChangeAs::Percent)
        } else if self.word("times") {
            Some(ChangeAs::Times)
        } else {
            None
        };
        let Some(unit) = unit else {
            return self.fail(
                "E104",
                format!("a change says its unit: \"change in points\", \"in percent\" or \"in times\"; found {}", self.seen()),
            );
        };
        if direction.is_some() && unit == ChangeAs::Times {
            return Self::fail_at(
                "E104",
                "a rise or a fall is \"in points\" or \"in percent\"; \"change in times\" is how many times",
                &at,
            );
        }
        self.need("from")?;
        let from = self.quantity()?;
        self.need("to")?;
        let to = self.quantity()?;
        if !self.word("is") {
            return self.fail("E103", "how much is the change? Write \"is\" and a number or a limit");
        }
        let s = self.stated()?;
        Self::unit_is(
            &s,
            match unit {
                ChangeAs::Percent => "%",
                ChangeAs::Points => "points",
                ChangeAs::Times => "times",
            },
            "a change",
        )?;
        Ok(Self::entry(Claim::Change { from, to, unit, direction, is: s.bounds }, s.printed))
    }
    pub(super) fn about(&mut self) -> Read<Entry> {
        let left = self.quantity()?;
        if !self.word("is") {
            return self.fail(
                "E103",
                format!("nothing is said of \"{}\": write \"is\" and a number, a limit or a name", left.scalar.measure),
            );
        }
        for (w, is) in [
            ("higher_than", Relation::Greater),
            ("lower_than", Relation::Less),
            ("equal_to", Relation::Equal),
            ("different_from", Relation::Different),
        ] {
            if self.word(w) {
                return Ok(Self::entry(Claim::Compare { left, right: self.quantity()?, is, decimals: self.decimals()? }, None));
            }
        }
        if self.word("tied") {
            let names = self.list(|p| p.string("a name"))?;
            return Ok(Self::entry(Claim::Value { of: left, is: None, text: Some(OneOrMore::More(names)) }, None));
        }
        if self.token().kind == T::String {
            return Ok(Self::entry(Claim::Value { of: left, is: None, text: Some(OneOrMore::One(self.next().text)) }, None));
        }
        if self.token().kind == T::Date {
            let e = Self::entry(Claim::Value { of: left, is: None, text: None }, None);
            return Ok(Entry { kind: Kind::Date, value: Some(self.day()?.into()), ..e });
        }
        let s = self.stated()?;
        if self.word("times") {
            Self::unit_is(&s, "times", "a ratio")?;
            return Ok(Self::entry(Claim::Times { left, right: self.quantity()?, is: s.bounds }, s.printed));
        }
        let less = self.is_word(0, "less_than");
        if less || self.is_word(0, "more_than") {
            let what = self.next().text;
            let right = self.quantity()?;
            if self.unit(&left.scalar.measure) == "%" {
                return Self::fail_at(
                    "E201",
                    format!("{what} is for amounts, not for shares; between two years a share has \"change in points\""),
                    &s.at,
                );
            }
            let low = s.bounds.iter().flat_map(Bounds::given).find_map(|(_, o)| match o {
                Operand::Number(n) if n.0 <= 0.0 => Some(n.0),
                _ => None,
            });
            if let Some(n) = s.printed.as_ref().map(|p| p.value).filter(|n| *n <= 0.0).or(low) {
                return Self::fail_at(
                    "E003",
                    format!(
                        "{} {what}: {}",
                        Num(n),
                        if n < 0.0 {
                            "write the larger side first, or \"less_than\", with a number above 0"
                        } else {
                            "for two equal sides write \"equal_to\", and \"higher_than\" for any difference"
                        }
                    ),
                    &s.at,
                );
            }
            let unit = s.percent.then_some(CountAs::Percent);
            return Ok(Self::entry(Claim::Difference { left, right, less, unit, is: s.bounds }, s.printed));
        }
        if self.word("share_of") {
            return Ok(Self::entry(Claim::Share { part: left, whole: self.quantity()?, is: s.bounds }, s.printed));
        }
        Self::unit_is(&s, self.unit(&left.scalar.measure), &left.scalar.measure)?;
        Ok(Self::entry(Claim::Value { of: left, is: s.bounds, text: None }, s.printed))
    }
    pub(super) fn statement(&mut self) -> Read<Entry> {
        let kind = self.token().kind;
        let asked = self.asking && self.is_mark(0, "?");
        if asked && self.is_word(1, "is") {
            return self.rank();
        }
        if asked || kind == T::Number || self.is_word(0, "number") || self.is_word(0, "percent") {
            return self.count();
        }
        for w in ["all", "some", "no", "most"] {
            if !self.word(w) {
                continue;
            }
            let (set, conditions) = (self.set()?, self.have()?);
            return Ok(Self::entry(
                match w {
                    "all" => Claim::Every { set, conditions },
                    "some" => Claim::Some { set, conditions },
                    "no" => Claim::None { set, conditions },
                    _ => Claim::Most { set, conditions },
                },
                None,
            ));
        }
        if self.word("only") {
            return self.only();
        }
        // "fall in percent from …" is between two quantities, "fall in MEASURE from year 2010 …" between two rows of a series
        let by_unit = ["points", "percent", "times"].iter().any(|w| self.is_word(2, w));
        if self.is_word(1, "in") && !by_unit && ["rise", "fall", "change"].iter().any(|w| self.is_word(0, w)) {
            return self.moved();
        }
        for (w, direction) in [("change", None), ("rise", Some(Direction::Rise)), ("fall", Some(Direction::Fall))] {
            if self.word(w) {
                return self.change(direction);
            }
        }
        if kind == T::String
            || self.is_word(0, "key")
            || (kind == T::Name
                && self.is_word(1, "is")
                && (self.ahead(2).kind == T::Ordinal || self.asking && self.is_mark(2, "?")))
            || (matches!(kind, T::Name | T::Quoted)
                && self.is_cell(1)
                && self.is_word(2, "is")
                && (self.ahead(3).kind == T::Ordinal || self.asking && self.is_mark(3, "?")))
        {
            return self.rank();
        }
        if self.is_word(0, "quote") && self.ahead(1).kind == T::String {
            self.next();
            return self.quote_claim();
        }
        if (self.is_word(0, "absence") || self.is_word(0, "not_informed")) && self.ahead(1).kind == T::String {
            self.next();
            return self.absence_claim();
        }
        if self.is_word(0, "reference") && self.ahead(1).kind == T::String {
            self.next();
            return self.reference_claim();
        }
        if self.is_word(0, "adjudication") && self.ahead(1).kind == T::String {
            self.next();
            return self.adjudication_claim();
        }
        if kind == T::End {
            return self.fail("E103", "the claim states nothing");
        }
        self.about()
    }
    pub(super) fn quote_claim(&mut self) -> Read<Entry> {
        let text = self.string("the quoted text")?;
        let (mut doc, mut text_sha256, mut normalize, mut offset) = (None, None, false, None);
        loop {
            if self.word("in") {
                if doc.is_some() {
                    return self.fail("E204", "in written twice in a quote claim");
                }
                doc = Some(self.string("the archived document id")?);
            } else if self.word("text_sha256") {
                if text_sha256.is_some() {
                    return self.fail("E204", "text_sha256 written twice in a quote claim");
                }
                text_sha256 = Some(self.print("text_sha256")?);
            } else if self.word("normalize") {
                if normalize {
                    return self.fail("E204", "normalize written twice in a quote claim");
                }
                normalize = true;
            } else if self.word("offset") {
                if offset.is_some() {
                    return self.fail("E204", "offset written twice in a quote claim");
                }
                offset = Some(self.integer("the character offset")?);
            } else {
                break;
            }
        }
        let said_by = self.string_after("said_by", "who said it")?;
        let on = if said_by.is_some() && self.word("on") { Some(self.day()?) } else { None };
        let translated = if self.word("translated") { self.in_languages("the words in another language")? } else { Names::new() };
        let Some(doc) = doc else {
            return self.fail("E103", "a quote claim names its archived document: in \"doc_id\"");
        };
        let Some(text_sha256) = text_sha256 else {
            return self.fail("E103", "a quote claim declares its archived text hash: text_sha256 \"…\"");
        };
        Ok(Self::entry(Claim::Quote { text, doc, text_sha256, normalize, offset, said_by, on, translated }, None))
    }
    pub(super) fn absence_claim(&mut self) -> Read<Entry> {
        let target = self.string("the absent statement or entity")?;
        let mut searches = vec![];
        let mut reason = None;
        loop {
            if self.word("searched") {
                let query = self.string("the search query")?;
                let (mut url, mut sha256, mut at, mut doc) = (None, None, None, None);
                loop {
                    if self.word("url") {
                        if url.is_some() {
                            return self.fail("E204", "url written twice in searched");
                        }
                        url = Some(self.string("the search URL")?);
                    } else if self.word("sha256") {
                        if sha256.is_some() {
                            return self.fail("E204", "sha256 written twice in searched");
                        }
                        sha256 = Some(self.print("the search result sha256")?);
                    } else if self.word("at") {
                        if at.is_some() {
                            return self.fail("E204", "at written twice in searched");
                        }
                        at = Some(self.day()?);
                    } else if self.word("in") {
                        if doc.is_some() {
                            return self.fail("E204", "in written twice in searched");
                        }
                        doc = Some(self.string("the archived search artifact id")?);
                    } else {
                        break;
                    }
                }
                let Some(url) = url else {
                    return self.fail("E103", "searched needs its url \"https://…\"");
                };
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return self.fail("E003", "searched url must start with http:// or https://");
                }
                let Some(sha256) = sha256 else {
                    return self.fail("E103", "searched needs sha256 \"…\" of the retrieved artifact");
                };
                let Some(at) = at else {
                    return self.fail("E103", "searched needs its date: at YYYY-MM-DD");
                };
                searches.push(SearchLog { query, url, sha256, at, doc });
            } else if self.word("reason") || self.word("because") {
                if reason.is_some() {
                    return self.fail("E204", "reason written twice in an absence claim");
                }
                reason = Some(self.string("the reason")?);
            } else {
                break;
            }
        }
        if searches.is_empty() {
            return self.fail(
                "E103",
                "an absence/not_informed claim needs at least one searched \"query\" url \"…\" sha256 \"…\" at YYYY-MM-DD",
            );
        }
        Ok(Self::entry(Claim::Absence { target, searches, reason }, None))
    }
    pub(super) fn reference_claim(&mut self) -> Read<Entry> {
        let citation = self.string("the citation")?;
        let (mut doi, mut url, mut snapshot_sha256, mut accessed, mut doc) = (None, None, None, None, None);
        loop {
            if self.word("doi") {
                if doi.is_some() {
                    return self.fail("E204", "doi written twice in a reference claim");
                }
                doi = Some(self.string("the DOI")?);
            } else if self.word("url") {
                if url.is_some() {
                    return self.fail("E204", "url written twice in a reference claim");
                }
                let u = self.string("the URL")?;
                if !(u.starts_with("https://") || u.starts_with("http://")) {
                    return self.fail("E003", "reference url must start with http:// or https://");
                }
                url = Some(u);
            } else if self.word("snapshot_sha256") || self.word("sha256") {
                if snapshot_sha256.is_some() {
                    return self.fail("E204", "snapshot_sha256 written twice in a reference claim");
                }
                snapshot_sha256 = Some(self.print("snapshot_sha256")?);
            } else if self.word("accessed") {
                if accessed.is_some() {
                    return self.fail("E204", "accessed written twice in a reference claim");
                }
                accessed = Some(self.day()?);
            } else if self.word("in") {
                if doc.is_some() {
                    return self.fail("E204", "in written twice in a reference claim");
                }
                doc = Some(self.string("the archived snapshot document id")?);
            } else {
                break;
            }
        }
        if doi.is_none() && url.is_none() {
            return self.fail("E103", "a reference claim needs a doi \"…\" or url \"https://…\"");
        }
        let Some(snapshot_sha256) = snapshot_sha256 else {
            return self.fail("E103", "a reference claim needs snapshot_sha256 \"…\"");
        };
        Ok(Self::entry(Claim::Reference { citation, doi, url, snapshot_sha256, accessed, doc }, None))
    }
    pub(super) fn adjudication_claim(&mut self) -> Read<Entry> {
        let subject = self.string("the adjudication subject")?;
        let mut coders = vec![];
        let mut verdicts = vec![];
        let mut decision = None;
        let mut adjudicator = None;
        let mut at = None;
        let mut agreed = None;
        let mut total = None;
        let mut min_agreement = None;
        loop {
            if self.word("coders") {
                if !coders.is_empty() {
                    return self.fail("E204", "coders written twice in an adjudication claim");
                }
                coders.push(self.string("a coder name")?);
                while self.mark(",") {
                    coders.push(self.string("a coder name")?);
                }
            } else if self.word("verdicts") {
                if !verdicts.is_empty() {
                    return self.fail("E204", "verdicts written twice in an adjudication claim");
                }
                verdicts.push(self.string("a coder verdict")?);
                while self.mark(",") {
                    verdicts.push(self.string("a coder verdict")?);
                }
            } else if self.word("decision") {
                if decision.is_some() {
                    return self.fail("E204", "decision written twice in an adjudication claim");
                }
                decision = Some(self.string("the adjudicated decision")?);
            } else if self.word("by") {
                if adjudicator.is_some() {
                    return self.fail("E204", "by written twice in an adjudication claim");
                }
                adjudicator = Some(self.string("the adjudicator")?);
            } else if self.word("at") {
                if at.is_some() {
                    return self.fail("E204", "at written twice in an adjudication claim");
                }
                at = Some(self.day()?);
            } else if self.word("agreed") {
                if agreed.is_some() {
                    return self.fail("E204", "agreed written twice in an adjudication claim");
                }
                let a = self.integer("agreed count")?;
                self.need("of")?;
                let t = self.integer("total count")?;
                agreed = Some(a);
                total = Some(t);
            } else if self.word("min_agreement") {
                if min_agreement.is_some() {
                    return self.fail("E204", "min_agreement written twice in an adjudication claim");
                }
                let n = self.number("min_agreement percentage")?;
                self.mark("%");
                if !(0.0..=100.0).contains(&n) {
                    return self.fail("E401", "min_agreement must be between 0 and 100");
                }
                min_agreement = Some(Num(n));
            } else {
                break;
            }
        }
        if coders.len() < 2 {
            return self.fail("E103", "an adjudication claim requires at least two coders: coders \"a\", \"b\"");
        }
        let Some(decision) = decision else {
            return self.fail("E103", "an adjudication claim requires decision \"…\"");
        };
        Ok(Self::entry(
            Claim::Adjudication { subject, coders, verdicts, decision, adjudicator, at, agreed, total, min_agreement },
            None,
        ))
    }
    pub(super) fn claim(&mut self) -> Read<Entry> {
        let mut e = self.statement()?;
        if self.word("printed") {
            let p = self.printed()?;
            e = Entry { kind: Kind::Number, value: Some(Num(p.value).json()), exact: p.exact, decimals: p.decimals, ..e }
        }
        if self.word("prints") {
            e.kind = Kind::Label;
            e.value = Some(self.string("the printed name")?.into())
        }
        e.origin = self.origin()?;
        e.by = self.string_after("written_by", "who wrote it")?;
        e.notes = self.notes()?;
        Ok(e)
    }
}
