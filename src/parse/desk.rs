//! What the people who make a book keep of it.
use super::*;

impl<'a> Parser<'a> {
    // ---- what the people who make the book keep
    pub(super) fn desk(&mut self, sheet: &'static crate::desk::Sheet) -> Read<crate::desk::Desk> {
        let mut lines = crate::desk::Lines::new();
        while self.token().kind != T::End {
            let Some(line) = sheet.lines.iter().find(|l| self.is_word(0, l.word)) else {
                let words: Vec<_> = sheet.lines.iter().map(|l| l.word).collect();
                return self.fail("E002", format!("inside a {}: {}, not {}", sheet.kind, words.join(", "), self.seen()));
            };
            if !line.many && lines.contains_key(line.word) {
                return self.fail("E204", format!("{} written twice in a {}", line.word, sheet.kind));
            }
            self.next();
            let mut one = IndexMap::from([("value".to_owned(), self.taken(line.word, line.takes)?)]);
            for t in line.then {
                // the word may also begin a line of the block: `book b` and then `volume "II"`, or `book b volume 2`
                let other = sheet.lines.iter().any(|l| l.word == t.word) && !self.takes(1, t.takes);
                if !other && self.word(t.word) {
                    one.insert(t.word.into(), self.taken(t.word, t.takes)?);
                } else if t.needed {
                    return self
                        .fail("E103", format!("{} of a {} says {}, found {}", line.word, sheet.kind, t.word, self.seen()));
                }
            }
            lines.entry(line.word.to_owned()).or_default().push(one);
        }
        if let Some(l) = sheet.lines.iter().find(|l| l.needed && !lines.contains_key(l.word)) {
            return self.fail("E103", format!("a {} says {}", sheet.kind, l.word));
        }
        // told in the order of the table, whatever the order it was written in
        lines.sort_by_cached_key(|k, _| sheet.lines.iter().position(|l| l.word == k));
        Ok(crate::desk::Desk { kind: sheet.kind, lines })
    }
    /// Whether the token `n` ahead can begin what a word takes.
    pub(super) fn takes(&self, n: usize, takes: crate::desk::Takes) -> bool {
        use crate::desk::Takes;
        let t = self.ahead(n);
        match takes {
            Takes::Nothing => true,
            Takes::Text | Takes::Texts | Takes::Code | Takes::Print => t.kind == T::String,
            Takes::Said | Takes::Forms => t.kind == T::Name && crate::desk::LANGUAGES.contains(&t.text.as_str()),
            Takes::Name | Takes::OneOf(_) => matches!(t.kind, T::Name | T::Quoted),
            Takes::Day => t.kind == T::Date,
            Takes::Integer => t.kind == T::Number,
        }
    }
    pub(super) fn taken(&mut self, word: &str, takes: crate::desk::Takes) -> Read<Value> {
        use crate::desk::Takes;
        let full = |p: &mut Self| {
            let at = p.token().clone();
            let s = p.string(&format!("the text of {word}"))?;
            if s.trim().is_empty() { Self::fail_at("E103", format!("{word} is empty"), &at) } else { Ok(Value::from(s)) }
        };
        Ok(match takes {
            Takes::Nothing => true.into(),
            Takes::Text | Takes::Code => full(self)?,
            Takes::Texts => self.list(full)?.into(),
            Takes::Said => serde_json::json!(self.in_languages(word)?),
            Takes::Forms => {
                let mut out = serde_json::Map::new();
                while self.is_language() {
                    let language = self.next().text;
                    if out.contains_key(&language) {
                        return self.fail("E204", format!("{language} is said twice: separate its forms with commas"));
                    }
                    out.insert(language, self.list(full)?.into());
                }
                if out.is_empty() {
                    return self.fail("E002", format!("expected a language and a text after {word}, found {}", self.seen()));
                }
                out.into()
            }
            Takes::Name => self.name(word)?.into(),
            Takes::Day => self.day()?.into(),
            Takes::Print => self.print("the print")?.into(),
            Takes::Integer => self.integer(word)?.into(),
            Takes::OneOf(list) => {
                let at = self.token().clone();
                let s = self.name(word)?;
                if !list.contains(&s.as_str()) {
                    return Self::fail_at("E002", format!("{word} is {}, not {s}", list.join(", ")), &at);
                }
                s.into()
            }
        })
    }
}
