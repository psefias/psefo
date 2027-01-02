//! One block, by its first word.
use super::*;

impl<'a> Parser<'a> {
    // ---- a block
    pub(super) fn block(&mut self) -> Read<Block> {
        let head = self.next();
        let kind = if head.kind == T::Name { head.text.as_str() } else { "" };
        let mut written = None;
        let block = |id, body| Block {
            id,
            body,
            comments: vec![],
            line: head.line,
            written: None,
            entities: IndexMap::new(),
            inside: IndexMap::new(),
        };
        let out = match kind {
            "defaults" => {
                let (source, by) = self.credit()?;
                block(String::new(), Body::Defaults { source, by })
            }
            "named" => {
                let at = self.token().clone();
                let names = self.list(|p| p.string("a name with a number in it"))?;
                if let Some((n, why)) = names.iter().find_map(|n| Some((n, not_a_name(n)?))) {
                    return Self::fail_at("E003", format!("\"{n}\" {why}"), &at);
                }
                if let Some(n) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)).map(|(_, n)| n) {
                    return Self::fail_at("E204", format!("\"{n}\" is named twice"), &at);
                }
                block(String::new(), Body::Named(names))
            }
            "import" => {
                if self.token().kind == T::String {
                    let path = self.string("a file path")?;
                    block(path.clone(), Body::Import { path })
                } else {
                    let at = self.token().clone();
                    let name = self.name("a file between quotes, or the name of a package")?;
                    match crate::pack::import(&name, &self.vocabulary.packages) {
                        Ok(x) => block(name, Body::Package(x)),
                        Err(why) => return Self::fail_at("E203", why, &at),
                    }
                }
            }
            "package" => {
                let at = self.token().clone();
                let id = self.name("the name of the package")?;
                if !crate::pack::is_name(&id) {
                    let why = "a package is named with small letters, digits and \"_\", with dots between";
                    return Self::fail_at("E003", why, &at);
                }
                self.need("version")?;
                let version = self.version()?;
                let about = if self.word("about") { self.in_languages("what the package has")? } else { Names::new() };
                let mut needs = IndexMap::new();
                while self.word("needs") {
                    let name = self.name("a package")?;
                    needs.insert(name, self.version()?);
                }
                block(id, Body::Manifest(Manifest { version, about, needs }))
            }
            "section" => {
                let id = self.name("a section")?;
                block(id, Body::Section(self.section()?))
            }
            "part" => {
                let id = self.name("a part")?;
                block(id, Body::Part(self.part()?))
            }
            "psefo" => {
                let id = self.name("a passage")?;
                block(id, Body::Psefo(self.psefo()?))
            }
            "video" => {
                let id = self.name("a video")?;
                block(id, Body::Video(self.video()?))
            }
            "scene" => {
                let id = self.name("a scene")?;
                block(id, Body::Scene(Box::new(self.scene()?)))
            }
            "claim" => {
                let id = self.name("an id")?;
                let from = self.at;
                let e = self.claim()?;
                let end = (from..self.at)
                    .find(|&i| {
                        self.list[i].kind == T::Name
                            && ["source", "written_by", "note"].contains(&self.list[i].text.as_str())
                            && self.list.get(i + 1).is_some_and(|n| n.kind == T::String)
                    })
                    .unwrap_or(self.at);
                written = Some(Self::written(&self.list[from..end]));
                block(id, Body::Entry(e))
            }
            "ask" => {
                let id = self.name("an id")?;
                let places = self.list.iter().filter(|t| t.kind == T::Mark && t.text == "?").count();
                if places > 1 {
                    return self.fail("E002", "a question has one \"?\": ask twice");
                }
                self.asking = true;
                if self.token().kind == T::End {
                    return self.fail("E103", "the question asks nothing");
                }
                let e = self.question()?;
                self.asking = false;
                block(id, Body::Ask(e))
            }
            "cited" | "unchecked" => {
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
                block(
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
                )
            }
            "concluded" => {
                let id = self.name("an id")?;
                let rule = if self.word("by") { Some(self.name("a rule")?) } else { None };
                self.need_or(
                    "from",
                    "E103",
                    "a conclusion says what it is drawn from: concluded ID from CLAIM, CLAIM because \"…\"",
                )?;
                let premises = self.list(|p| p.name("a statement"))?;
                let unless = if self.word("unless") { self.list(|p| p.name("a statement"))? } else { vec![] };
                let reason = self.string_after("because", "how it follows")?;
                if rule.is_none() && reason.as_ref().is_none_or(|r| r.trim().is_empty()) {
                    return self.fail("E103", "a conclusion says how it follows: by RULE, or because \"…\"");
                }
                let notes = self.notes()?;
                block(id, Body::Entry(Entry { kind: Kind::Concluded, rule, premises, unless, reason, notes, ..Entry::default() }))
            }
            "gap" => {
                let id = self.name("an id")?;
                let e = Entry {
                    kind: Kind::Gap,
                    reason: Some(self.string("what is missing")?),
                    issue: self.string_after("issue", "where it is being solved")?,
                    by: self.string_after("written_by", "who wrote it")?,
                    notes: self.notes()?,
                    ..Entry::default()
                };
                block(id, Body::Entry(e))
            }
            "period" => {
                let id = self.name("a name")?;
                block(id, Body::Period(self.period()?))
            }
            "universe" => {
                let id = self.name("a name")?;
                block(id, Body::Universe(self.universe()?))
            }
            "measure" => {
                let id = self.name("a name")?;
                block(id, Body::Measure(self.measure()?))
            }
            "term" => {
                let id = self.name("a name")?;
                block(id, Body::Term(self.term()?))
            }
            "kind" => {
                let id = self.name("a name")?;
                self.need("name")?;
                let name = self.in_languages("the name of the kind")?;
                let short = match self.word("short") {
                    true if self.token().kind == T::String => Some(Short::One(self.string("the short name")?)),
                    true => Some(Short::Each(self.in_languages("the short name")?)),
                    false => None,
                };
                let number = if self.word("number") { self.in_languages("what comes before the number")? } else { Names::new() };
                let of = if self.word("of") { self.in_languages("what goes before it")? } else { Names::new() };
                block(id, Body::Kind(ThingKind { name, short, number, of, also: self.also()? }))
            }
            "relation" => {
                let at = self.token().clone();
                let id = self.name("a name")?;
                if ["full", "of", "also", "source", "link", "accessed", "book", "from", "until", "deprecated", "note"]
                    .contains(&id.as_str())
                {
                    return Self::fail_at(
                        "E003",
                        format!("a relation is not named {id}: a thing has a line with that word"),
                        &at,
                    );
                }
                self.need("from")?;
                let from = self.list(|p| p.name("a kind"))?;
                self.need("to")?;
                let to = self.list(|p| p.name("a kind"))?;
                self.need("says")?;
                let says = self.in_languages("what the relation says")?;
                let inverse = if self.word("inverse") {
                    let name = self.name("the name of the relation from its other side")?;
                    Some(Inverse { name, says: self.in_languages("what the relation says from its other side")? })
                } else {
                    None
                };
                block(id, Body::Relation(Tie { from, to, says, inverse }))
            }
            "rule" => {
                let id = self.name("a name")?;
                let mut when = vec![];
                while self.word("when") {
                    when.push(if self.word("by") {
                        let by = self.name("a rule")?;
                        let with = self.filter()?;
                        Needed::Concluded { by, with: with.into_iter().collect() }
                    } else {
                        Needed::Claim(Box::new(self.statement()?))
                    });
                }
                if when.is_empty() {
                    return self.fail("E103", "a rule says what it needs: when CLAIM, with \"?a\" for any value");
                }
                self.need("says")?;
                let says = self.in_languages("what follows")?;
                let because = self.string_after("because", "why it follows")?.filter(|b| !b.trim().is_empty());
                let Some(because) = because else {
                    return self.fail("E103", "a rule says why it is taken as true: because \"…\"");
                };
                block(id, Body::Rule(Rule { when, says, because }))
            }
            "thing" => {
                let id = self.name("a name")?;
                self.need("is")?;
                let kind = self.name("a kind")?;
                let is = self.string("its number or its name")?;
                // `of lei_1` is the whole it is in, and `of pt "da"` is what goes before its name
                let whole = self.is_word(0, "of") && self.ahead(2).kind != T::String;
                let of = if whole && self.word("of") { Some(self.name("the thing it is a part of")?) } else { None };
                let full = if self.word("full") { self.in_languages("its whole name")? } else { Names::new() };
                let before = if self.word("of") { self.in_languages("what goes before it")? } else { Names::new() };
                let also = self.also()?;
                let origin = self.origin()?;
                if origin.source.is_none() {
                    return self.fail("E103", "a thing says where it is read: source \"…\"");
                }
                let book = if self.word("book") { Some(self.name("the name of a book")?) } else { None };
                let from = if self.word("from") { Some(self.day()?) } else { None };
                let at = self.token().clone();
                let until = if self.word("until") { Some(self.day()?) } else { None };
                if let (Some(first), Some(last)) = (&from, &until)
                    && last < first
                {
                    return Self::fail_at("E003", format!("{id} ends on {last}, before it begins on {first}"), &at);
                }
                let deprecated = if self.word("deprecated") {
                    let instead = if self.word("use") { Some(self.name("the thing to say in its place")?) } else { None };
                    self.need("because")?;
                    Some(Deprecated { instead, because: self.string("why no text says it any more")? })
                } else {
                    None
                };
                let notes = self.notes()?;
                let mut relations = IndexMap::new();
                while matches!(self.token().kind, T::Name | T::Quoted) {
                    let at = self.next();
                    let ends =
                        self.list(|p| if p.token().kind == T::String { p.string("a thing") } else { p.name("a thing") })?;
                    if relations.insert(at.text.clone(), ends).is_some() {
                        return Self::fail_at("E204", format!("{} is given twice: one line has all its things", at.text), &at);
                    }
                }
                block(
                    id,
                    Body::Thing(Thing {
                        kind,
                        is,
                        of,
                        full,
                        before,
                        also,
                        origin,
                        book,
                        from,
                        until,
                        deprecated,
                        notes,
                        relations,
                    }),
                )
            }
            "queried" => {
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
                block(id, Body::Entry(e))
            }
            "editorial" => {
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
                block(id, Body::Entry(e))
            }
            "book" => {
                let id = self.name("its name")?;
                self.need("written_in")?;
                let original = self.lang_name()?;
                let contains = if self.word("contains") { self.list(|p| p.name("a part or a section"))? } else { vec![] };
                let front = Box::new(self.front()?);
                block(id, Body::Book { original, front, contains })
            }
            "prelude" => {
                let id = self.string("its name")?;
                match self.string_after("sql", "what runs")? {
                    Some(sql) if !sql.trim().is_empty() => block(id, Body::Prelude { sql }),
                    _ => return self.fail("E103", "a prelude shows what runs: \"sql\" and the text below it"),
                }
            }
            "database" => {
                let id = self.string("its version")?;
                block(id, Body::Database(self.database()?))
            }
            "source" => {
                let id = self.name("its name")?;
                block(id, Body::Source(self.external()?))
            }
            "dataset" => {
                let id = self.string("its name")?;
                block(id, Body::Dataset(self.dataset()?))
            }
            "record" => {
                let id = self.name("the id of a claim")?;
                block(id, Body::Record(self.record()?))
            }
            _ if crate::desk::sheet(kind).is_some() => {
                let sheet = crate::desk::sheet(kind).unwrap();
                let id = if sheet.quoted { self.string("its path")? } else { self.name("its name")? };
                let desk = self.desk(sheet)?;
                if let Some(why) = crate::desk::invalid(&desk) {
                    return Self::fail_at("E003", why, &head);
                }
                block(id, Body::Desk(desk))
            }
            _ => {
                let desk = crate::desk::SHEETS.iter().map(|s| s.kind);
                let near = nearest(
                    &head.text,
                    [
                        "claim",
                        "ask",
                        "cited",
                        "unchecked",
                        "gap",
                        "concluded",
                        "defaults",
                        "named",
                        "import",
                        "section",
                        "part",
                        "psefo",
                        "video",
                        "scene",
                        "period",
                        "universe",
                        "measure",
                        "term",
                        "kind",
                        "relation",
                        "thing",
                        "rule",
                        "prelude",
                        "database",
                        "source",
                        "dataset",
                        "record",
                        "queried",
                        "editorial",
                        "book",
                    ]
                    .into_iter()
                    .chain(desk.clone()),
                );
                return Self::fail_at(
                    "E002",
                    format!(
                        "a block starts with claim, ask, cited, unchecked, gap, defaults, named, import, part, section, psefo, video, scene, period, universe, measure, term, kind, relation, thing, rule, prelude, database, source, dataset, record, queried, editorial, book, {}, not {}{}",
                        desk.collect::<Vec<_>>().join(", "),
                        Self::describe(&head),
                        hint(near)
                    ),
                    &head,
                );
            }
        };
        if self.token().kind != T::End {
            return self.fail("E002", format!("unexpected {}", self.seen()));
        }
        match crate::rules::invalid(&out.body) {
            Some(why) => Self::fail_at("E003", why, &head),
            None => Ok(Block {
                written,
                entities: std::mem::take(&mut self.entities),
                inside: std::mem::take(&mut self.inside),
                ..out
            }),
        }
    }
}
