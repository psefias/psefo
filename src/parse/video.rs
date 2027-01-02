//! A video, and its scenes.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn panel(&mut self) -> Read<Panel> {
        let titles = self.in_languages("the title of the panel")?;
        let mut shows = IndexMap::new();
        let mut note = Names::new();
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("shows") {
                let id_at = self.token().clone();
                let id = self.name("the id of a statement")?;
                if shows.insert(id.clone(), self.in_languages("what the number is")?).is_some() {
                    return Self::fail_at("E204", format!("{id} is shown twice"), &id_at);
                }
            } else if self.word("note") {
                if !note.is_empty() {
                    return Self::fail_at("E204", "a panel has one note", &at);
                }
                note = self.in_languages("the note of the panel")?;
            } else {
                return self.fail("E002", format!("inside a panel, expected shows or note, found {}", self.seen()));
            }
        }
        if shows.is_empty() {
            return self.fail("E103", "a panel shows no number: write \"shows <id of a statement>\" and its words");
        }
        Ok(Panel { titles, shows, note })
    }
    pub(super) fn promise(&mut self) -> Read<Promise> {
        let mut p = Promise::default();
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let again = match word {
                "norm" => !std::mem::replace(&mut p.norm, self.in_languages("the norm")?).is_empty(),
                "text" => !std::mem::replace(&mut p.text, self.in_languages("the text of the promise")?).is_empty(),
                "scope" => !std::mem::replace(&mut p.scope, self.in_languages("the scope of the promise")?).is_empty(),
                "urn" => p.urn.replace(self.string("the URN")?).is_some(),
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!("inside a promise, expected norm, text, scope or urn, found \"{word}\""),
                        &at,
                    );
                }
            };
            if again {
                return Self::fail_at("E204", format!("the {word} of a promise is given twice"), &at);
            }
        }
        if p.norm.is_empty() || p.text.is_empty() || p.scope.is_empty() {
            return self.fail("E103", "a promise needs norm, text and scope");
        }
        Ok(p)
    }
    pub(super) fn editorial_verdict(&mut self) -> Read<EditorialVerdict> {
        let (mut statement, mut of, mut state, mut detail, mut rule, mut delta) =
            (Names::new(), None, None, Names::new(), Names::new(), None);
        while self.token().kind != T::End {
            let at = self.next();
            let word = at.text.as_str();
            let again = match word {
                "statement" => !std::mem::replace(&mut statement, self.in_languages("the statement being judged")?).is_empty(),
                "of" => of.replace(self.name("the id of a statement")?).is_some(),
                "state" => {
                    let st_at = self.token().clone();
                    let raw = self.name("proved, refuted, pending or not_disclosed")?;
                    let parsed = VerdictState::ALL.iter().find(|(w, _)| *w == raw).map(|(_, s)| *s).ok_or_else(|| Problem {
                        code: "E002",
                        message: format!("a verdict state is proved, refuted, pending or not_disclosed, not \"{raw}\""),
                        line: st_at.line,
                        column: st_at.column,
                    })?;
                    state.replace(parsed).is_some()
                }
                "detail" => !std::mem::replace(&mut detail, self.in_languages("the detail of the verdict")?).is_empty(),
                "rule" => !std::mem::replace(&mut rule, self.in_languages("the rule of the verdict")?).is_empty(),
                "delta" => delta.replace(self.name("the id of a delta statement")?).is_some(),
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!("inside a verdict, expected statement, of, state, detail, rule or delta, found \"{word}\""),
                        &at,
                    );
                }
            };
            if again {
                return Self::fail_at("E204", format!("the {word} of a verdict is given twice"), &at);
            }
        }
        let (Some(of), Some(state)) = (of, state) else {
            return self
                .fail("E103", "a verdict needs statement, of <id> and state (proved | refuted | pending | not_disclosed)");
        };
        if statement.is_empty() {
            return self.fail("E103", "a verdict needs its statement");
        }
        Ok(EditorialVerdict { statement, of, state, detail, rule, delta })
    }
    pub(super) fn limits(&mut self) -> Read<Limits> {
        let steps = if self.word("as") {
            self.need_or("steps", "E002", "limits takes \"as steps\" or no form")?;
            true
        } else {
            false
        };
        let titles = self.in_languages("the title of the limits")?;
        let (mut badge, mut items) = (Names::new(), vec![]);
        while self.token().kind != T::End {
            let at = self.token().clone();
            if self.word("badge") {
                if !badge.is_empty() {
                    return Self::fail_at("E204", "limits has one badge", &at);
                }
                badge = self.in_languages("the badge of the limits")?;
            } else if self.word("item") {
                let claim = self.in_languages("what cannot be claimed")?;
                self.need_or("because", "E103", "each limit item needs \"because\" and its reason")?;
                let reason = self.in_languages("why it cannot be claimed")?;
                let cue = if self.word("cue") { self.in_languages("the cue word")? } else { Names::new() };
                items.push(LimitItem { claim, reason, cue });
            } else {
                return self.fail("E002", format!("inside limits, expected badge or item, found {}", self.seen()));
            }
        }
        if items.is_empty() {
            return self.fail("E103", "limits needs at least one item");
        }
        Ok(Limits { titles, badge, steps, items })
    }
    pub(super) fn video(&mut self) -> Read<Video> {
        let mut v = Video { fps: 30, ..Video::default() };
        let mut seen_format = false;
        let mut seen_written_in = false;
        let mut seen_fps = false;
        while self.token().kind != T::End {
            let at = self.token().clone();
            let kw = self.name("a video property")?;
            match kw.as_str() {
                "written_in" => {
                    if seen_written_in {
                        return Self::fail_at("E204", "written_in of the video is given twice", &at);
                    }
                    v.written_in = self.lang_name()?;
                    seen_written_in = true;
                }
                "format" => {
                    if seen_format {
                        return Self::fail_at("E204", "format of the video is given twice", &at);
                    }
                    let fmt = self.string("the video aspect ratio (\"9:16\", \"4:5\", \"1:1\", \"16:9\")")?;
                    if !VIDEO_FORMATS.contains(&fmt.as_str()) {
                        return Self::fail_at(
                            "E610",
                            format!("video format \"{fmt}\" is not one of {}", VIDEO_FORMATS.join(", ")),
                            &at,
                        );
                    }
                    v.format = fmt;
                    seen_format = true;
                }
                "fps" => {
                    if seen_fps {
                        return Self::fail_at("E204", "fps of the video is given twice", &at);
                    }
                    let n = self.integer("frames per second")?;
                    if !(1..=120).contains(&n) {
                        return Self::fail_at("E401", "video fps must be between 1 and 120", &at);
                    }
                    v.fps = n as u32;
                    seen_fps = true;
                }
                "title" => {
                    if !v.title.is_empty() {
                        return Self::fail_at("E204", "title of the video is given twice", &at);
                    }
                    v.title = self.in_languages("the title of the video")?;
                }
                "style" => {
                    if v.style.is_some() {
                        return Self::fail_at("E204", "style of the video is given twice", &at);
                    }
                    v.style = Some(self.string("the style")?);
                }
                "accent" => {
                    if v.accent.is_some() {
                        return Self::fail_at("E204", "accent of the video is given twice", &at);
                    }
                    v.accent = Some(self.string("the accent colour")?);
                }
                "book" => {
                    if v.book.is_some() {
                        return Self::fail_at("E204", "book of the video is given twice", &at);
                    }
                    let book = self.name("the name of the book")?;
                    let cover = if self.word("cover") { Some(self.string("the cover path")?) } else { None };
                    let ratio = if self.word("ratio") { Some(Num(self.number("the cover aspect ratio")?)) } else { None };
                    v.book = Some(VideoBookRef { book, cover, ratio });
                }
                "narration" => {
                    if v.narration.is_some() {
                        return Self::fail_at("E204", "narration of the video is given twice", &at);
                    }
                    let mode_at = self.token().clone();
                    let mode = self.name("none or voice")?;
                    v.narration = Some(match mode.as_str() {
                        "none" => {
                            let wpm = if self.word("wpm") { Some(self.integer("words per minute")? as u32) } else { None };
                            let min = if self.word("min") { Some(Num(self.number("minimum scene duration")?)) } else { None };
                            VideoNarration::None { wpm, min }
                        }
                        "voice" => {
                            self.need("provider")?;
                            let provider = self.string("the voice provider")?;
                            self.need("model")?;
                            let model = self.string("the voice model")?;
                            self.need("voice")?;
                            let voice = self.string("the voice name")?;
                            self.need("pace")?;
                            let pace = Num(self.number("the speaking pace")?);
                            let style = if self.word("style") { Some(self.string("the voice style")?) } else { None };
                            VideoNarration::Voice { provider, model, voice, pace, style }
                        }
                        _ => {
                            return Self::fail_at(
                                "E610",
                                format!("video narration must be \"none\" or \"voice\", not \"{mode}\""),
                                &mode_at,
                            );
                        }
                    });
                }
                "contains" => {
                    if !v.contains.is_empty() {
                        return Self::fail_at("E204", "contains of the video is given twice", &at);
                    }
                    v.contains = self.list(|p| p.name("a scene name"))?;
                }
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!(
                            "a video says written_in, format, fps, title, style, accent, book, narration or contains, not \"{kw}\""
                        ),
                        &at,
                    );
                }
            }
        }
        if !seen_written_in {
            return self.fail("E610", "video block must declare `written_in <lang>`");
        }
        if !seen_format {
            return self.fail("E610", "video block must declare `format \"9:16\" | \"4:5\" | \"1:1\" | \"16:9\"`");
        }
        if v.narration.is_none() {
            return self.fail("E610", "video block must declare `narration none ...` or `narration voice ...`");
        }
        if v.contains.is_empty() {
            return self.fail("E610", "video block must declare `contains <scene>, ...`");
        }
        Ok(v)
    }
}
