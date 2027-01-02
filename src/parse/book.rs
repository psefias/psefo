//! A book: its sections and parts, and its first pages.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn section(&mut self) -> Read<Section> {
        let role = if self.word("as") {
            let at = self.token().clone();
            let word = self.name("what the section is")?;
            match Role::ALL.iter().find(|(w, _)| *w == word) {
                Some((_, role)) => Some(*role),
                None => {
                    return Self::fail_at(
                        "E002",
                        format!("a section is a chapter, or as presentation, as method or as appendix, not \"{word}\""),
                        &at,
                    );
                }
            }
        } else {
            None
        };
        let titles = if self.is_word(0, "contains") { Names::new() } else { self.in_languages("the title of the section")? };
        let at = self.token().clone();
        let question = if self.word("question") { self.in_languages("the question of the section")? } else { Names::new() };
        for (lang, words) in &question {
            if let (_, Some(num)) = Self::scan_prose(words, &self.vocabulary.named) {
                let why = format!("loose number \"{num}\" in the question of the section, in {lang}, has no backing statement");
                return Self::fail_at("E305", why, &at);
            }
        }
        if let Some(lang) = titles.keys().find(|l| !question.is_empty() && !question.contains_key(*l)) {
            return Self::fail_at("E301", format!("the question of the section is missing in \"{lang}\""), &at);
        }
        self.need("contains")?;
        let contains = self.list(|p| p.name("a passage"))?;
        Ok(Section { role, titles, question, contains })
    }
    pub(super) fn part(&mut self) -> Read<Part> {
        let titles = self.in_languages("the title of the part")?;
        self.need("contains")?;
        Ok(Part { titles, contains: self.list(|p| p.name("a section"))? })
    }
    /// What a book says of itself, a line each, in any order.
    pub(super) fn front(&mut self) -> Read<Front> {
        let mut f = Front::default();
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let mut again = false;
            let mut one = |slot: &mut Names, words: Names| again |= !std::mem::replace(slot, words).is_empty();
            match word {
                "title" => one(&mut f.title, self.in_languages("the title of the book")?),
                "subtitle" => one(&mut f.subtitle, self.in_languages("the subtitle")?),
                "edition" => one(&mut f.edition, self.in_languages("the edition")?),
                "license" => one(&mut f.license, self.in_languages("the license")?),
                "hook" => one(&mut f.hook, self.told("the hook")?),
                "blurb" => one(&mut f.blurb, self.told("the blurb")?),
                "cover" => one(&mut f.cover, self.told("the words of the cover")?),
                "cover_alt" => one(&mut f.cover_alt, self.told("what the cover shows")?),
                "audience" => one(&mut f.audience, self.told("the audience")?),
                "fact" => {
                    let value = self.told("the fact")?;
                    if let Some(lang) = value
                        .iter()
                        .find(|(_, w)| crate::slot::slots(w).next().is_none() && !crate::bound::any(w))
                        .map(|(l, _)| l)
                    {
                        let why = format!("a fact shows a claim, and in \"{lang}\" it has none: fact en \"{{cities}}\"");
                        return Self::fail_at("E103", why, &at);
                    }
                    self.need_or("label", "E103", "Say what the fact is: label en \"cities\"")?;
                    f.facts.push(FrontFact { value, label: self.told("the label of a fact")? })
                }
                "cover_art" => {
                    let path = self.string("the cover art path")?;
                    if path.trim().is_empty() {
                        return Self::fail_at("E003", "cover_art cannot be empty", &at);
                    }
                    again = f.cover_art.replace(path).is_some();
                }
                "kind" => {
                    let kind = self.string("the book kind")?;
                    if !BOOK_KINDS.contains(&kind.as_str()) {
                        return Self::fail_at(
                            "E601",
                            format!("unknown book kind \"{kind}\" (expected {})", BOOK_KINDS.join(", ")),
                            &at,
                        );
                    }
                    again = f.kind.replace(kind).is_some();
                }
                "outputs" => {
                    let items = self.list(|p| p.string("an output format"))?;
                    for item in &items {
                        if !BOOK_OUTPUTS.contains(&item.as_str()) {
                            return Self::fail_at(
                                "E601",
                                format!("unknown book output \"{item}\" (expected {})", BOOK_OUTPUTS.join(", ")),
                                &at,
                            );
                        }
                    }
                    if items.iter().enumerate().any(|(i, x)| items[..i].contains(x)) || !f.outputs.is_empty() {
                        again = true;
                    } else {
                        f.outputs = items;
                    }
                }
                "series" => {
                    one(&mut f.series, self.in_languages("the series")?);
                    if self.word("volume") {
                        f.volume = Some(self.integer("its place in the series")?)
                    }
                }
                "author" => f.authors.push(self.in_languages("the author")?),
                "colophon" => f.colophon.push(self.in_languages("the colophon")?),
                "highlight" => f.highlights.push(self.told("the highlight")?),
                "credit" => {
                    let role = self.in_languages("what they did")?;
                    self.need_or("names", "E103", "Say who did it: names \"Ana\", \"Rui\"")?;
                    f.credits.push(Credit { role, names: self.list(|p| p.string("a name"))? })
                }
                "published" => again = f.published.replace(self.day()?).is_some(),
                "publisher" => again = f.publisher.replace(self.string("the publisher")?).is_some(),
                "isbn" => again = f.isbn.replace(self.string("the ISBN")?).is_some(),
                "format" => {
                    let fmt = self.string("the trim size")?;
                    let valid = fmt
                        .split_once('x')
                        .is_some_and(|(w, h)| w.parse::<u32>().is_ok_and(|n| n > 0) && h.parse::<u32>().is_ok_and(|n| n > 0));
                    if !valid {
                        return Self::fail_at(
                            "E601",
                            format!("book format \"{fmt}\" must be WIDTHxHEIGHT (e.g. \"13x21\")"),
                            &at,
                        );
                    }
                    again = f.format.replace(fmt).is_some();
                }
                "style" => again = f.style.replace(self.string("the style")?).is_some(),
                "accent" => again = f.accent.replace(self.string("a colour")?).is_some(),
                _ => {
                    let why = format!(
                        "a book says its title, subtitle, author, publisher, series, edition, published, isbn, license, credit, colophon, hook, blurb, highlight, fact, audience, cover, cover_alt, cover_art, kind, outputs, format, style or accent, not \"{word}\""
                    );
                    return Self::fail_at("E002", why, &at);
                }
            }
            if again {
                return Self::fail_at("E204", format!("the {word} of the book is given twice"), &at);
            }
        }
        if !f.is_empty() && f.title.is_empty() {
            return self.fail("E103", "a book that says who made it says its title: title en \"…\"");
        }
        for (what, words) in f.said() {
            if let Some(l) = f.title.keys().find(|l| !words.contains_key(*l)) {
                return self.fail("E301", format!("the {what} of the book is missing in \"{l}\""));
            }
        }
        Ok(f)
    }
    /// Words for the reader with no loose number in them.
    pub(super) fn told(&mut self, what: &str) -> Read<Names> {
        let at = self.token().clone();
        let words = self.in_languages(what)?;
        for (lang, text) in &words {
            if let (_, Some(num)) = Self::scan_prose(text, &self.vocabulary.named) {
                let why = format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement");
                return Self::fail_at("E305", why, &at);
            }
        }
        Ok(words)
    }
}
