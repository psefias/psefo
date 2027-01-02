//! What a book takes from another text, and what a package has: kinds, relations, things and rules.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn import_block(&mut self) -> Read<(String, Body)> {
        if self.token().kind == T::String {
            let path = self.string("a file path")?;
            Ok((path.clone(), Body::Import { path }))
        } else {
            let at = self.token().clone();
            let name = self.name("a file between quotes, or the name of a package")?;
            match crate::pack::import(&name, &self.vocabulary.packages) {
                Ok(x) => Ok((name, Body::Package(x))),
                Err(why) => Self::fail_at("E203", why, &at),
            }
        }
    }
    fn package_name(&mut self) -> Read<String> {
        let at = self.token().clone();
        let id = self.name("the name of the package")?;
        if !crate::pack::is_name(&id) {
            let why = "a package is named with small letters, digits and \"_\", with dots between";
            return Self::fail_at("E003", why, &at);
        }
        Ok(id)
    }
    /// `index a.b`: each version that was published, the print of its text, and whether it was withdrawn.
    pub(super) fn index_block(&mut self) -> Read<(String, Body)> {
        let id = self.package_name()?;
        let mut all = IndexMap::new();
        self.need("version")?;
        loop {
            let at = self.token().clone();
            let version = self.version()?;
            self.need("sha256")?;
            let sha256 = self.print("the print of the version")?;
            let withdrawn = if self.word("withdrawn") {
                self.need("because")?;
                Some(self.string("why nobody is to take this version")?)
            } else {
                None
            };
            if all.insert(version.clone(), Release { sha256, withdrawn }).is_some() {
                return Self::fail_at("E204", format!("version \"{version}\" is there twice"), &at);
            }
            if !self.word("version") {
                return Ok((id, Body::Index(all)));
            }
        }
    }
    pub(super) fn package_block(&mut self) -> Read<(String, Body)> {
        let id = self.package_name()?;
        self.need("version")?;
        let version = self.version()?;
        let about = if self.word("about") { self.in_languages("what the package has")? } else { Names::new() };
        let mut needs = IndexMap::new();
        while self.word("needs") {
            let name = self.name("a package")?;
            needs.insert(name, self.version()?);
        }
        Ok((id, Body::Manifest(Manifest { version, about, needs })))
    }
    pub(super) fn kind_block(&mut self) -> Read<(String, Body)> {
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
        Ok((id, Body::Kind(ThingKind { name, short, number, of, also: self.also()? })))
    }
    pub(super) fn relation_block(&mut self) -> Read<(String, Body)> {
        let at = self.token().clone();
        let id = self.name("a name")?;
        if ["full", "of", "also", "source", "link", "accessed", "book", "from", "until", "deprecated", "note", "image", "as"]
            .contains(&id.as_str())
        {
            return Self::fail_at("E003", format!("a relation is not named {id}: a thing has a line with that word"), &at);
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
        let at = self.token().clone();
        let symmetric = self.word("symmetric");
        if symmetric && inverse.is_some() {
            return Self::fail_at("E003", format!("relation {id} is the same from both sides: it has no inverse"), &at);
        }
        if symmetric && (from.iter().any(|k| !to.contains(k)) || to.iter().any(|k| !from.contains(k))) {
            return Self::fail_at(
                "E003",
                format!("relation {id} is the same from both sides: from and to have the same kinds"),
                &at,
            );
        }
        let one_at_a_time = self.word("one_at_a_time");
        let at = self.token().clone();
        let no_cycle = self.word("no_cycle");
        if symmetric && no_cycle {
            return Self::fail_at("E003", format!("relation {id} is there from both sides, and so it always comes back"), &at);
        }
        Ok((id, Body::Relation(Tie { from, to, says, inverse, symmetric, one_at_a_time, no_cycle })))
    }
    pub(super) fn pronunciation_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("the name, as a text writes it")?;
        self.need("say")?;
        let say = self.in_languages("what is written for the voice")?;
        let also = self.also()?;
        let by = if self.word("by") {
            Some(self.name("who heard it and approved")?)
        } else {
            self.need_or("proposed", "E103", "say who heard it and approved, by NAME, or that it is only proposed")?;
            None
        };
        self.need("because")?;
        Ok((id, Body::Pronunciation(Pronunciation { say, also, by, because: self.string("how it sounds, for people")? })))
    }
    pub(super) fn rule_block(&mut self) -> Read<(String, Body)> {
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
        Ok((id, Body::Rule(Rule { when, says, because })))
    }
    pub(super) fn thing_block(&mut self) -> Read<(String, Body)> {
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
        let mut again: Vec<Life> = vec![];
        while self.is_word(0, "from") {
            let at = self.token().clone();
            self.need("from")?;
            let first = self.day()?;
            match again.last().map_or(&until, |l| &l.until) {
                None => {
                    return Self::fail_at(
                        "E003",
                        format!("{id} begins again on {first}, and did not end before: until DAY"),
                        &at,
                    );
                }
                Some(last) if first <= *last => {
                    return Self::fail_at("E003", format!("{id} begins again on {first}, and was there until {last}"), &at);
                }
                _ => {}
            }
            let at = self.token().clone();
            let until = if self.word("until") { Some(self.day()?) } else { None };
            if let Some(last) = until.as_ref().filter(|last| **last < first) {
                return Self::fail_at("E003", format!("{id} ends on {last}, before it begins on {first}"), &at);
            }
            again.push(Life { from: first, until });
        }
        let deprecated = if self.word("deprecated") {
            let instead = if self.word("use") { Some(self.name("the thing to say in its place")?) } else { None };
            self.need("because")?;
            Some(Deprecated { instead, because: self.string("why no text says it any more")? })
        } else {
            None
        };
        let notes = self.notes()?;
        let mut images: Vec<Image> = vec![];
        while self.word("image") {
            let at = self.token().clone();
            let image = self.image()?;
            if images.iter().any(|i| i.address == image.address || i.sha256 == image.sha256) {
                return Self::fail_at("E204", format!("{id} has this image twice"), &at);
            }
            images.push(image)
        }
        let mut relations: IndexMap<String, Vec<End>> = IndexMap::new();
        while matches!(self.token().kind, T::Name | T::Quoted) {
            let at = self.next();
            let ends = self.list(|p| if p.token().kind == T::String { p.string("a thing") } else { p.name("a thing") })?;
            let tie = self.tie(&at.text)?.map(Box::new);
            let known: &mut Vec<End> = relations.entry(at.text.clone()).or_default();
            if tie.is_none() && known.iter().any(|e| e.tie.is_none()) {
                return Self::fail_at("E204", format!("{} is given twice: one line has all its things", at.text), &at);
            }
            known.extend(ends.into_iter().map(|to| End { to, tie: tie.clone() }))
        }
        Ok((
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
                again,
                deprecated,
                notes,
                images,
                relations,
            }),
        ))
    }
    /// What a line of a relation says after its things: as what, when, and where it is read.
    fn tie(&mut self, relation: &str) -> Read<Option<Bond>> {
        let role = self.string_after("as", "as what it is")?;
        let from = if self.word("from") { Some(self.day()?) } else { None };
        let at = self.token().clone();
        let until = if self.word("until") { Some(self.day()?) } else { None };
        if let (Some(first), Some(last)) = (&from, &until)
            && last < first
        {
            return Self::fail_at("E003", format!("{relation} ends on {last}, before it begins on {first}"), &at);
        }
        let tie = Bond { role, from, until, origin: self.origin()?, notes: self.notes()? };
        Ok((tie != Bond::default()).then_some(tie))
    }
    pub(super) fn series_block(&mut self) -> Read<(String, Body)> {
        let id = self.name("a name")?;
        self.need_or("of", "E103", "A series says what it is of: series population of city")?;
        let of = self.name("a kind")?;
        self.need("unit")?;
        // said in each language, the first is the unit
        let (unit, unit_names) = if self.is_language() {
            let all = self.in_languages("the unit")?;
            (all.values().next().cloned().unwrap_or_default(), all)
        } else {
            self.unit_said()?
        };
        let base = self.string_after("base", "the base")?;
        if unit == "%" && base.is_none() {
            return self.fail("E201", "a percentage needs its base: base \"of who works\"");
        }
        self.need("each")?;
        let Some(each) = psefo_core::series::EACH.into_iter().find(|e| self.word(e)) else {
            return self.fail("E002", format!("a series has a value each year, month or day, found {}", self.seen()));
        };
        let (origin, notes) = (self.origin()?, self.notes()?);
        let name = self.labels()?;
        let mut points: IndexMap<String, IndexMap<String, Point>> = IndexMap::new();
        while matches!(self.token().kind, T::Name | T::Quoted) {
            let (at, thing) = (self.token().clone(), self.name("a thing")?);
            let mut all = IndexMap::new();
            while matches!(self.token().kind, T::Number | T::Date) {
                let (at, date) = (self.token().clone(), self.date_each(each)?);
                let value = self.printed()?;
                if value.percent {
                    return self.fail("E201", "\"%\" in a point: the series says its unit");
                }
                let own = self.origin()?;
                if own.source.is_none() && origin.source.is_none() {
                    let why = format!("the value of {date} has no source, and the series has none for all: source \"…\"");
                    return Self::fail_at("E103", why, &at);
                }
                let p =
                    Point { value: value.value, exact: value.exact, decimals: value.decimals, origin: own, notes: self.notes()? };
                if all.insert(date.clone(), p).is_some() {
                    return Self::fail_at("E204", format!("{thing} has {date} twice"), &at);
                }
            }
            if all.is_empty() {
                return self.fail("E103", format!("{thing} has no value: a {each} and its value, found {}", self.seen()));
            }
            if points.insert(thing.clone(), all).is_some() {
                return Self::fail_at("E204", format!("{thing} is given twice: one place has all its values"), &at);
            }
        }
        if points.is_empty() {
            return self.fail("E103", format!("a series has the values of a thing at least: its name, and a {each} and a value"));
        }
        let s = Series { of, unit, unit_names, base, each: each.into(), origin, notes, name, points };
        Ok((id, Body::Series(std::sync::Arc::new(s))))
    }
    /// A date of a series: as long as its step, and one that exists.
    fn date_each(&mut self, each: &str) -> Read<String> {
        let at = self.next();
        let (long, like) = match each {
            "year" => (4, "2022"),
            "month" => (7, "2022-03"),
            _ => (10, "2022-03-01"),
        };
        let plain = at.text.len() == long && at.text.bytes().all(|b| b.is_ascii_digit() || b == b'-');
        if !plain {
            return Self::fail_at("E003", format!("a value each {each} has a date as {like}, found {}", at.text), &at);
        }
        let day = format!("{}{}", at.text, &"-01-01"[..10 - long]);
        match crate::day::problem(&day) {
            Some(why) if long > 4 => Self::fail_at("E003", why, &at),
            _ => Ok(at.text),
        }
    }
    /// After "image": where it is, and what nobody may use it without.
    fn image(&mut self) -> Read<Image> {
        let at = self.token().clone();
        let address = self.string("the address of the image")?;
        if !address.strip_prefix("https://").is_some_and(|rest| rest.contains('/') && !rest.contains(char::is_whitespace)) {
            return Self::fail_at("E003", "an image is at an address of the web: \"https://…/photo.jpg\"", &at);
        }
        let mut given = |word: &str, what: &str| {
            if !self.word(word) {
                return self.fail("E103", format!("an image has its {word}: {what}"));
            }
            let at = self.token().clone();
            let said = self.string(word)?;
            if said.trim().is_empty() {
                Self::fail_at("E103", format!("the {word} of an image is not empty"), &at)
            } else {
                Ok(said)
            }
        };
        let credit = given("credit", "who made it, credit \"…\"")?;
        let license = given("license", "what it may be used for, license \"CC-BY-4.0\"")?;
        if !self.word("sha256") {
            return self.fail("E103", "an image has the print of its file: sha256 \"…\"");
        }
        let sha256 = self.print("the print of the file")?;
        let shows = if self.word("shows") { self.in_languages("what it shows")? } else { Names::new() };
        Ok(Image { address, credit, license, sha256, shows })
    }
}
