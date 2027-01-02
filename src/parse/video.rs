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

    pub(super) fn scene(&mut self) -> Read<Scene> {
        let head_at = self.token().clone();
        self.need_or("as", "E610", "Write `scene <name> as <kind>` (e.g. `as hook`, `as chart`, `as verdict`)")?;
        let kind_at = self.token().clone();
        let kind_word = self.name("a scene kind")?;
        let Some(&(_, kind)) = SceneKind::ALL.iter().find(|(w, _)| *w == kind_word) else {
            return Self::fail_at("E610", format!("unknown scene kind \"{kind_word}\""), &kind_at);
        };
        let mut s = Scene::new(kind);
        let mut text_toks: IndexMap<String, Token> = IndexMap::new();
        let mut said_fields: Vec<(String, Names, Token)> = vec![];
        let mut seen_props: HashSet<&'static str> = HashSet::new();
        let mut seen_verdict_state = false;

        while self.token().kind != T::End {
            let at = self.token().clone();
            let kw = self.token().text.clone();
            if kw == "caption" && self.token().kind == T::Name {
                self.next();
                let cap_col = at.column;
                while self.token().kind != T::End && self.token().column > cap_col {
                    let lang_tok = self.token().clone();
                    let lang = self.lang_name()?;
                    if s.captions.contains_key(&lang) {
                        return Self::fail_at("E204", format!("caption language \"{lang}\" is given twice"), &lang_tok);
                    }
                    let body = self.string("the caption text")?;
                    if body.trim().is_empty() {
                        return Self::fail_at("E002", format!("empty caption for language \"{lang}\""), &lang_tok);
                    }
                    text_toks.insert(lang.clone(), lang_tok);
                    s.captions.insert(lang, body);
                }
                continue;
            }
            if matches!(kw.as_str(), "claim" | "cited" | "unchecked" | "gap" | "concluded" | "figure" | "panel")
                && self.token().kind == T::Name
            {
                let start = self.at;
                let base_col = at.column;
                let mut end = start + 1;
                while end < self.list.len() && self.list[end].kind != T::End && self.list[end].column > base_col {
                    end += 1;
                }
                let mut sub_list = self.list[start..end].to_vec();
                let last = sub_list.last().unwrap().clone();
                sub_list.push(Token {
                    kind: T::End,
                    text: String::new(),
                    line: last.line,
                    column: last.column + last.width,
                    width: 0,
                });
                self.at = end;
                let mut sub = Parser {
                    asking: false,
                    list: sub_list,
                    at: 0,
                    vocabulary: self.vocabulary,
                    rows: self.rows,
                    unread: self.unread,
                    entities: IndexMap::new(),
                    inside: IndexMap::new(),
                };
                match kw.as_str() {
                    "figure" => {
                        sub.next();
                        let fig = sub.figure()?;
                        if sub.token().kind != T::End {
                            return sub.fail("E002", format!("unexpected {}", sub.seen()));
                        }
                        self.entities.extend(sub.entities);
                        s.figures.push(fig);
                    }
                    "panel" => {
                        sub.next();
                        let pnl = sub.panel()?;
                        if sub.token().kind != T::End {
                            return sub.fail("E002", format!("inside a panel, expected shows or note, found {}", sub.seen()));
                        }
                        if !pnl.note.is_empty() {
                            said_fields.push(("the note of a panel".into(), pnl.note.clone(), at.clone()));
                        }
                        self.entities.extend(sub.entities);
                        s.panels.push(pnl);
                    }
                    _ => {
                        let b = sub.block()?;
                        if let Some(written) = b.written {
                            self.inside.insert(b.id.clone(), (written, b.entities));
                        }
                        if let Body::Entry(e) = b.body {
                            if s.entries.contains_key(&b.id) {
                                return Self::fail_at("E204", format!("statement \"{}\" is defined twice in scene", b.id), &at);
                            }
                            s.entries.insert(b.id, e);
                        }
                    }
                }
                continue;
            }

            let word = self.name("a scene property")?;
            let unique_key: Option<&'static str> = match word.as_str() {
                "duration" => Some("duration"),
                "kicker" => Some("kicker"),
                "title" => Some("title"),
                "lead" => Some("lead"),
                "note" => Some("note"),
                "norm" => Some("norm"),
                "promise" | "quote" => Some("promise"),
                "scope" => Some("scope"),
                "urn" => Some("urn"),
                "statement" => Some("statement"),
                "of" => Some("of"),
                "state" => Some("state"),
                "detail" => Some("detail"),
                "rule" => Some("rule"),
                "delta" => Some("delta"),
                "badge" => Some("badge"),
                "value" => Some("value"),
                "highlight" => Some("highlight"),
                "label" => Some("label"),
                "comparison_label" => Some("comparison_label"),
                "uf" => Some("uf"),
                "threshold" => Some("threshold"),
                "zoom" => Some("zoom"),
                "marks" => Some("marks"),
                "map_style" => Some("map_style"),
                "entity" => Some("entity"),
                "example" => Some("example"),
                "before" => Some("before"),
                "before_label" => Some("before_label"),
                "after" => Some("after"),
                "after_label" => Some("after_label"),
                "change" => Some("change"),
                "count" => Some("count"),
                "part" => Some("part"),
                "whole" => Some("whole"),
                "names" => Some("names"),
                "form" => Some("form"),
                "header" => Some("header"),
                "question" => Some("question"),
                "from_book" => Some("from_book"),
                "book_title" => Some("book_title"),
                "book_subtitle" => Some("book_subtitle"),
                "cover" => Some("cover"),
                "ratio" => Some("ratio"),
                "offer" => Some("offer"),
                "button" => Some("button"),
                "hint" => Some("hint"),
                "cta" => Some("cta"),
                "prompt" => Some("prompt"),
                "signature" => Some("signature"),
                _ => None,
            };
            if let Some(key) = unique_key
                && !seen_props.insert(key)
            {
                return Self::fail_at("E204", format!("{word} of the scene is given twice"), &at);
            }
            match word.as_str() {
                "duration" => {
                    let n = self.number("the scene duration in seconds")?;
                    if n <= 0.0 {
                        return Self::fail_at("E401", "scene duration must be positive", &at);
                    }
                    s.duration = Some(Num(n));
                }
                "kicker" => {
                    let n = self.in_languages("the kicker")?;
                    said_fields.push(("kicker".into(), n.clone(), at));
                    s.kicker = n;
                }
                "title" => {
                    let n = self.in_languages("the title")?;
                    said_fields.push(("title".into(), n.clone(), at));
                    s.title = n;
                }
                "lead" => {
                    let n = self.in_languages("the lead")?;
                    said_fields.push(("lead".into(), n.clone(), at));
                    s.lead = n;
                }
                "note" => {
                    let n = self.in_languages("the note")?;
                    said_fields.push(("note".into(), n.clone(), at));
                    s.note = n;
                }
                // promise fields
                "norm" => {
                    let n = self.in_languages("the norm")?;
                    said_fields.push(("norm".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).norm = n;
                }
                "promise" | "quote" => {
                    let n = self.in_languages("the promise text")?;
                    said_fields.push(("promise".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).text = n;
                }
                "scope" => {
                    let n = self.in_languages("the promise scope")?;
                    said_fields.push(("scope".into(), n.clone(), at));
                    s.promise.get_or_insert_with(Promise::default).scope = n;
                }
                "urn" => {
                    s.promise.get_or_insert_with(Promise::default).urn = Some(self.string("the URN")?);
                }
                // verdict fields
                "statement" => {
                    let n = self.in_languages("the verdict statement")?;
                    said_fields.push(("statement".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.statement = n;
                }
                "of" => {
                    let target = self.name("the claim id for verdict")?;
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.of = target;
                }
                "state" => {
                    let st_at = self.token().clone();
                    let w = self.name("proved, refuted, pending or not_disclosed")?;
                    let Some(&(_, st)) = VerdictState::ALL.iter().find(|(k, _)| *k == w) else {
                        return Self::fail_at(
                            "E002",
                            format!("verdict state must be proved, refuted, pending or not_disclosed, not \"{w}\""),
                            &st_at,
                        );
                    };
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: st,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.state = st;
                    seen_verdict_state = true;
                }
                "detail" => {
                    let n = self.in_languages("the verdict detail")?;
                    said_fields.push(("detail".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.detail = n;
                }
                "rule" => {
                    let n = self.in_languages("the verdict rule")?;
                    said_fields.push(("rule".into(), n.clone(), at));
                    let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                        statement: Names::new(),
                        of: String::new(),
                        state: VerdictState::Pending,
                        detail: Names::new(),
                        rule: Names::new(),
                        delta: None,
                    });
                    v.rule = n;
                }
                "delta" => {
                    let id = self.name("the delta claim id")?;
                    if kind == SceneKind::Verdict {
                        let v = s.verdict.get_or_insert_with(|| EditorialVerdict {
                            statement: Names::new(),
                            of: String::new(),
                            state: VerdictState::Pending,
                            detail: Names::new(),
                            rule: Names::new(),
                            delta: None,
                        });
                        v.delta = Some(id);
                    } else {
                        s.delta = Some(id);
                    }
                }
                // limits fields
                "badge" => {
                    let n = self.in_languages("the badge")?;
                    said_fields.push(("badge".into(), n.clone(), at));
                    s.limits.get_or_insert_with(Limits::default).badge = n;
                }
                "item" => {
                    let claim = self.in_languages("the limit claim")?;
                    self.need("because")?;
                    let reason = self.in_languages("the limit reason")?;
                    let cue = if self.word("cue") { self.in_languages("the cue phrase")? } else { Names::new() };
                    said_fields.push(("limit item".into(), claim.clone(), at.clone()));
                    said_fields.push(("limit reason".into(), reason.clone(), at));
                    s.limits.get_or_insert_with(Limits::default).items.push(LimitItem { claim, reason, cue });
                }
                // headline / number
                "value" => s.value = Some(self.name("the value claim id")?),
                "highlight" => {
                    let n = self.in_languages("the highlighted value text")?;
                    said_fields.push(("highlight".into(), n.clone(), at));
                    s.highlight = n;
                }
                "label" => {
                    let n = self.in_languages("the label")?;
                    said_fields.push(("label".into(), n.clone(), at));
                    s.label = n;
                }
                "comparison" => {
                    if self.is_language() {
                        if !seen_props.insert("comparison_text") {
                            return Self::fail_at("E204", "comparison text of the scene is given twice", &at);
                        }
                        let n = self.in_languages("the comparison text")?;
                        said_fields.push(("comparison".into(), n.clone(), at));
                        s.comparison_text = n;
                    } else {
                        if !seen_props.insert("comparison_id") {
                            return Self::fail_at("E204", "comparison of the scene is given twice", &at);
                        }
                        s.comparison = Some(self.name("the comparison claim id")?);
                    }
                }
                "comparison_label" => {
                    let n = self.in_languages("the comparison label")?;
                    said_fields.push(("comparison_label".into(), n.clone(), at));
                    s.comparison_label = n;
                }
                // map / municipal_map
                "uf" => {
                    let uf = self.string("the 2-letter Brazilian UF")?;
                    if !BR_UFS.contains(&uf.as_str()) {
                        return Self::fail_at("E613", format!("unknown Brazilian UF \"{uf}\""), &at);
                    }
                    s.uf = Some(uf);
                }
                "threshold" => s.threshold = Some(Num(self.number("the threshold")?)),
                "zoom" => s.zoom = Some(Num(self.number("the zoom factor")?)),
                "marks" => s.marks_count = Some(self.integer("the mark count")? as u32),
                "map_style" => {
                    let st = self.string("dots or filled")?;
                    if !matches!(st.as_str(), "dots" | "filled") {
                        return Self::fail_at("E610", format!("map_style must be \"dots\" or \"filled\", not \"{st}\""), &at);
                    }
                    s.map_style = Some(st);
                }
                "mark" => {
                    let code = self.string("the municipality IBGE code")?;
                    let label = self.in_languages("the mark label")?;
                    let emphasis = self.word("emphasis");
                    let offset = if self.word("offset") {
                        Some((Num(self.number("x offset")?), Num(self.number("y offset")?)))
                    } else {
                        None
                    };
                    said_fields.push(("mark".into(), label.clone(), at));
                    s.marks.push(SceneMark { code, label, emphasis, offset });
                }
                // city
                "entity" => {
                    self.need("key")?;
                    let key = self.string("the entity key")?;
                    self.need("in")?;
                    let u = self.a_universe()?;
                    s.entity_key = Some(key);
                    s.entity_in = Some(u);
                }
                "example" => {
                    let n = self.in_languages("the example text")?;
                    said_fields.push(("example".into(), n.clone(), at));
                    s.example = n;
                }
                "before" => s.before = Some(self.name("the before claim id")?),
                "before_label" => {
                    let n = self.in_languages("the before label")?;
                    said_fields.push(("before_label".into(), n.clone(), at));
                    s.before_label = n;
                }
                "after" => s.after = Some(self.name("the after claim id")?),
                "after_label" => {
                    let n = self.in_languages("the after label")?;
                    said_fields.push(("after_label".into(), n.clone(), at));
                    s.after_label = n;
                }
                "change" => s.change = Some(self.name("the change claim id")?),
                // ranking / chart
                "count" => s.count = Some(self.integer("the ranking count")? as u32),
                "option" => {
                    let k = self.name("a visual option name")?;
                    let val = if self.token().kind == T::String {
                        self.string("the option value")?
                    } else if self.token().kind == T::Number {
                        self.next().text
                    } else {
                        self.name("the option value")?
                    };
                    s.options.insert(k, val);
                }
                // method
                "part" => s.part = Some(self.name("the part claim id")?),
                "whole" => s.whole = self.list(|p| p.name("a whole claim id"))?,
                "names" => {
                    self.need("part")?;
                    let pn = self.in_languages("the part name")?;
                    self.need("rest")?;
                    let rn = self.in_languages("the rest name")?;
                    said_fields.push(("names part".into(), pn.clone(), at.clone()));
                    said_fields.push(("names rest".into(), rn.clone(), at));
                    s.part_name = pn;
                    s.rest_name = rn;
                }
                "form" => {
                    let fm = self.string("the visual form")?;
                    if kind == SceneKind::Limits {
                        if !matches!(fm.as_str(), "claims" | "steps") {
                            return Self::fail_at(
                                "E610",
                                format!("limits form must be \"claims\" or \"steps\", not \"{fm}\""),
                                &at,
                            );
                        }
                        s.limits.get_or_insert_with(Limits::default).steps = fm == "steps";
                    } else if kind == SceneKind::Method && !matches!(fm.as_str(), "treemap" | "waffle") {
                        return Self::fail_at(
                            "E610",
                            format!("method form must be \"treemap\" or \"waffle\", not \"{fm}\""),
                            &at,
                        );
                    }
                    s.form = Some(fm);
                }
                "callout" => {
                    let text = self.in_languages("the callout text")?;
                    self.need("cue")?;
                    let cue = self.in_languages("the cue phrase")?;
                    said_fields.push(("callout".into(), text.clone(), at));
                    s.callouts.push(SceneCallout { text, cue });
                }
                // trace
                "step" => {
                    let sk_at = self.token().clone();
                    let sk_word = self.string("number, query, table, source or version")?;
                    let Some(&(_, sk)) = TraceStepKind::ALL.iter().find(|(k, _)| *k == sk_word) else {
                        return Self::fail_at("E610", format!("unknown trace step kind \"{sk_word}\""), &sk_at);
                    };
                    let label = self.in_languages("the step label")?;
                    let (mut from, mut from_dataset, mut text) = (None, None, Names::new());
                    if self.word("from") {
                        from = Some(self.name("the statement id")?);
                    } else if self.word("from_dataset") {
                        from_dataset = Some(self.string("the dataset name")?);
                    } else if self.word("text") {
                        text = self.in_languages("the step text")?;
                        said_fields.push(("trace step text".into(), text.clone(), at.clone()));
                    } else {
                        return Self::fail_at(
                            "E610",
                            "trace step requires `from ID`, `from_dataset \"...\"`, or `text <lang> \"...\"`",
                            &at,
                        );
                    }
                    let note = if self.word("note") {
                        let n = self.in_languages("the step note")?;
                        said_fields.push(("trace step note".into(), n.clone(), at.clone()));
                        n
                    } else {
                        Names::new()
                    };
                    said_fields.push(("trace step label".into(), label.clone(), at));
                    s.trace_steps.push(SceneTraceStep { kind: sk, label, from, from_dataset, text, note });
                }
                // windows / chat / terminal / cta / closing
                "window" => {
                    let n = self.in_languages("the window title")?;
                    said_fields.push(("window".into(), n.clone(), at));
                    s.windows.push(n);
                }
                "header" => {
                    let n = self.in_languages("the header")?;
                    said_fields.push(("header".into(), n.clone(), at));
                    s.header = n;
                }
                "question" => {
                    let n = self.in_languages("the question")?;
                    said_fields.push(("question".into(), n.clone(), at));
                    s.question = n;
                }
                "line" => s.lines.push(self.string("the terminal line")?),
                "from_book" => s.cta.get_or_insert_with(SceneCta::default).from_book = true,
                "book_title" => {
                    let n = self.in_languages("the book title")?;
                    said_fields.push(("book_title".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).book_title = n;
                }
                "book_subtitle" => {
                    let n = self.in_languages("the book subtitle")?;
                    said_fields.push(("book_subtitle".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).book_subtitle = n;
                }
                "cover" => s.cta.get_or_insert_with(SceneCta::default).cover = Some(self.string("the cover path")?),
                "ratio" => s.cta.get_or_insert_with(SceneCta::default).ratio = Some(Num(self.number("the cover ratio")?)),
                "offer" => {
                    let n = self.in_languages("the offer text")?;
                    said_fields.push(("offer".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).offer = n;
                }
                "button" => {
                    let n = self.in_languages("the button text")?;
                    said_fields.push(("button".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).button = n;
                }
                "hint" => {
                    let n = self.in_languages("the hint text")?;
                    said_fields.push(("hint".into(), n.clone(), at));
                    s.cta.get_or_insert_with(SceneCta::default).hint = n;
                }
                "cta" => {
                    let n = self.in_languages("the closing CTA")?;
                    said_fields.push(("cta".into(), n.clone(), at));
                    s.closing_cta = n;
                }
                "prompt" => {
                    let n = self.in_languages("the prompt")?;
                    said_fields.push(("prompt".into(), n.clone(), at));
                    s.prompt = n;
                }
                "signature" => {
                    let n = self.in_languages("the signature")?;
                    said_fields.push(("signature".into(), n.clone(), at));
                    s.signature = n;
                }
                _ => {
                    return Self::fail_at("E002", format!("unexpected keyword \"{word}\" inside scene"), &at);
                }
            }
        }

        // Validate captions & said fields for E301/E303/E304/E305/E210 + E612 cue presence
        if s.captions.is_empty() {
            return Self::fail_at("E610", "every scene must declare a `caption` block", &head_at);
        }
        let mut used_ids: HashSet<String> = HashSet::new();
        for id in s
            .value
            .iter()
            .chain(&s.comparison)
            .chain(&s.delta)
            .chain(&s.before)
            .chain(&s.after)
            .chain(&s.change)
            .chain(&s.part)
            .chain(&s.whole)
        {
            used_ids.insert(id.clone());
        }
        if let Some(v) = &s.verdict {
            if !v.of.is_empty() {
                used_ids.insert(v.of.clone());
            }
            if let Some(d) = &v.delta {
                used_ids.insert(d.clone());
            }
        }
        for step in &s.trace_steps {
            if let Some(id) = &step.from {
                used_ids.insert(id.clone());
            }
        }
        for id in s.panels.iter().flat_map(|p| p.shows.keys()) {
            used_ids.insert(id.clone());
        }
        for (what, names, tok) in &said_fields {
            for (lang, text) in names {
                Self::check_slots(self.vocabulary, &s.entries, text, lang, tok)?;
                let (spans, loose) = Self::scan_prose(text, &self.vocabulary.named);
                if let Some(num) = loose {
                    return Self::fail_at(
                        "E305",
                        format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement"),
                        tok,
                    );
                }
                for id in spans {
                    used_ids.insert(id);
                }
            }
        }
        let mut by_lang: Vec<(&String, Vec<String>, usize)> = vec![];
        for (lang, body) in &s.captions {
            let tok = &text_toks[lang];
            Self::check_slots(self.vocabulary, &s.entries, body, lang, tok)?;
            let (spans, loose) = Self::scan_prose(body, &self.vocabulary.named);
            if let Some(num) = loose {
                return Self::fail_at(
                    "E305",
                    format!("loose number \"{num}\" in scene caption, in {lang}, has no backing statement"),
                    tok,
                );
            }
            for id in &spans {
                used_ids.insert(id.clone());
            }
            let paras = body.split("\n\n").filter(|p| !p.trim().is_empty()).count();
            by_lang.push((lang, spans.into_iter().map(|id| crate::thing::canonical(self.vocabulary, id)).collect(), paras));
        }
        if let Some((base_lang, base_spans, base_paras)) = by_lang.first() {
            let base_set: HashSet<&String> = base_spans.iter().collect();
            for (lang, spans, paras) in by_lang.iter().skip(1) {
                let tok = &text_toks[*lang];
                if *paras != *base_paras {
                    return Self::fail_at(
                        "E302",
                        format!("caption in \"{lang}\" has {paras} paragraph(s), \"{base_lang}\" has {base_paras}"),
                        tok,
                    );
                }
                let set: HashSet<&String> = spans.iter().collect();
                for id in &base_set {
                    if !set.contains(id) {
                        return Self::fail_at(
                            "E301",
                            format!("caption in \"{lang}\" is missing {{{id}}} present in \"{base_lang}\""),
                            tok,
                        );
                    }
                }
                for id in &set {
                    if !base_set.contains(id) {
                        return Self::fail_at(
                            "E301",
                            format!("caption in \"{base_lang}\" is missing {{{id}}} present in \"{lang}\""),
                            tok,
                        );
                    }
                }
            }
        }
        for id in s.entries.keys() {
            if !used_ids.contains(id) {
                let tok = text_toks.values().next().unwrap_or(&head_at);
                return Self::fail_at("E304", format!("statement \"{id}\" in scene is never used"), tok);
            }
        }
        // E612: every cue in method callouts or limits items must appear literally (case-insensitive) in the caption of that language.
        for co in &s.callouts {
            for (lang, cue) in &co.cue {
                let Some(cap) = s.captions.get(lang) else { continue };
                if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                    return Self::fail_at(
                        "E612",
                        format!("callout cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                        &text_toks[lang],
                    );
                }
            }
        }
        if let Some(lim) = &s.limits {
            for item in &lim.items {
                for (lang, cue) in &item.cue {
                    let Some(cap) = s.captions.get(lang) else { continue };
                    if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                        return Self::fail_at(
                            "E612",
                            format!("limit cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                            &text_toks[lang],
                        );
                    }
                }
            }
        }
        // E610: per-kind required property parity with SCENE_TYPES.
        let need_prop = |ok: bool, msg: &str| -> Read<()> { if ok { Ok(()) } else { Self::fail_at("E610", msg, &head_at) } };
        match kind {
            SceneKind::Hook => need_prop(!s.title.is_empty(), "hook scene requires `title`")?,
            SceneKind::Promise => {
                let ok = s.promise.as_ref().is_some_and(|p| !p.norm.is_empty() && !p.text.is_empty() && !p.scope.is_empty());
                need_prop(ok, "promise scene requires `norm`, `promise`, and `scope`")?;
            }
            SceneKind::Headline => {
                need_prop(s.value.is_some() && !s.label.is_empty(), "headline scene requires `value <claim>` and `label`")?
            }
            SceneKind::Number => {
                need_prop(!s.highlight.is_empty() && !s.label.is_empty(), "number scene requires `highlight` and `label`")?
            }
            SceneKind::Map => need_prop(!s.figures.is_empty(), "map scene requires an embedded `figure ... as map \"br-uf\"`")?,
            SceneKind::MunicipalMap => need_prop(
                s.uf.is_some() && !s.figures.is_empty(),
                "municipal_map scene requires `uf \"XX\"` and an embedded `figure`",
            )?,
            SceneKind::City => need_prop(
                s.entity_key.is_some() && s.entity_in.is_some() && s.before.is_some() && s.after.is_some() && s.change.is_some(),
                "city scene requires `entity key \"...\" in <universe>`, `before`, `after`, and `change`",
            )?,
            SceneKind::Ranking => {
                need_prop(!s.figures.is_empty(), "ranking scene requires an embedded `figure` (`as diverging` or `as race`)")?
            }
            SceneKind::Method => need_prop(
                s.part.is_some()
                    && !s.whole.is_empty()
                    && !s.part_name.is_empty()
                    && !s.rest_name.is_empty()
                    && !s.label.is_empty(),
                "method scene requires `part`, `whole`, `names part ... rest ...`, and `label`",
            )?,
            SceneKind::Verdict => {
                let ok = seen_verdict_state && s.verdict.as_ref().is_some_and(|v| !v.statement.is_empty() && !v.of.is_empty());
                need_prop(ok, "verdict scene requires `statement`, `of <claim>`, and `state`")?;
            }
            SceneKind::Limits => {
                let ok = s.limits.as_ref().is_some_and(|l| !l.items.is_empty());
                need_prop(ok, "limits scene requires at least one `item ... because ...`")?;
            }
            SceneKind::Chart => {
                need_prop(!s.figures.is_empty() && !s.label.is_empty(), "chart scene requires an embedded `figure` and `label`")?
            }
            SceneKind::Trace => need_prop(!s.trace_steps.is_empty(), "trace scene requires at least one `step`")?,
            SceneKind::Windows => need_prop(!s.windows.is_empty(), "windows scene requires at least one `window`")?,
            SceneKind::Chat => {
                need_prop(!s.header.is_empty() && !s.question.is_empty(), "chat scene requires `header` and `question`")?
            }
            SceneKind::Terminal => need_prop(
                !s.header.is_empty() && !s.lines.is_empty(),
                "terminal scene requires `header` and at least one `line`",
            )?,
            SceneKind::Cta => {
                let ok = s.cta.as_ref().is_some_and(|c| {
                    (c.from_book || (!c.book_title.is_empty() && c.cover.is_some()))
                        && !c.offer.is_empty()
                        && !c.button.is_empty()
                });
                need_prop(ok, "cta scene requires (`from_book` or `book_title`+`cover`), `offer`, and `button`")?;
            }
            SceneKind::Closing => need_prop(!s.closing_cta.is_empty(), "closing scene requires `cta`")?,
        }
        Ok(s)
    }
}
