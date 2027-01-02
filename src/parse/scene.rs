//! A scene of a video: its captions, what is inside it, and its fields.
use super::*;

/// A scene while it is read: what is there so far, and where each text was.
pub(super) struct Reading {
    pub(super) head: Token,
    pub(super) scene: Scene,
    /// Where the caption of each language is.
    pub(super) captions: IndexMap<String, Token>,
    /// What the scene shows in words, and the field each text is of.
    pub(super) said: Vec<(String, Names, Token)>,
    seen: HashSet<String>,
    /// The state of a verdict was written.
    pub(super) judged: bool,
}
fn verdict(s: &mut Scene) -> &mut EditorialVerdict {
    s.verdict.get_or_insert_with(|| EditorialVerdict {
        statement: Names::new(),
        of: String::new(),
        state: VerdictState::Pending,
        detail: Names::new(),
        rule: Names::new(),
        delta: None,
    })
}
/// A field that is a text and nothing else: how it is asked for, and its place.
fn text<'s>(s: &'s mut Scene, field: &str) -> Option<(&'static str, &'s mut Names)> {
    Some(match field {
        "kicker" => ("the kicker", &mut s.kicker),
        "title" => ("the title", &mut s.title),
        "lead" => ("the lead", &mut s.lead),
        "note" => ("the note", &mut s.note),
        "norm" => ("the norm", &mut s.promise.get_or_insert_with(Promise::default).norm),
        "promise" => ("the promise text", &mut s.promise.get_or_insert_with(Promise::default).text),
        "scope" => ("the promise scope", &mut s.promise.get_or_insert_with(Promise::default).scope),
        "statement" => ("the verdict statement", &mut verdict(s).statement),
        "detail" => ("the verdict detail", &mut verdict(s).detail),
        "rule" => ("the verdict rule", &mut verdict(s).rule),
        "badge" => ("the badge", &mut s.limits.get_or_insert_with(Limits::default).badge),
        "highlight" => ("the highlighted value text", &mut s.highlight),
        "label" => ("the label", &mut s.label),
        "comparison_label" => ("the comparison label", &mut s.comparison_label),
        "example" => ("the example text", &mut s.example),
        "before_label" => ("the before label", &mut s.before_label),
        "after_label" => ("the after label", &mut s.after_label),
        "header" => ("the header", &mut s.header),
        "question" => ("the question", &mut s.question),
        "book_title" => ("the book title", &mut s.cta.get_or_insert_with(SceneCta::default).book_title),
        "book_subtitle" => ("the book subtitle", &mut s.cta.get_or_insert_with(SceneCta::default).book_subtitle),
        "offer" => ("the offer text", &mut s.cta.get_or_insert_with(SceneCta::default).offer),
        "button" => ("the button text", &mut s.cta.get_or_insert_with(SceneCta::default).button),
        "hint" => ("the hint text", &mut s.cta.get_or_insert_with(SceneCta::default).hint),
        "cta" => ("the closing CTA", &mut s.closing_cta),
        "prompt" => ("the prompt", &mut s.prompt),
        "signature" => ("the signature", &mut s.signature),
        _ => return None,
    })
}
/// Fields that a scene may have many of, or that say by themselves when they come twice.
const MANY: [&str; 8] = ["mark", "option", "callout", "step", "window", "line", "item", "comparison"];

impl<'a> Parser<'a> {
    pub(super) fn scene(&mut self) -> Read<Scene> {
        let head = self.token().clone();
        self.need_or("as", "E610", "Write `scene <name> as <kind>` (e.g. `as hook`, `as chart`, `as verdict`)")?;
        let kind_at = self.token().clone();
        let kind_word = self.name("a scene kind")?;
        let Some(&(_, kind)) = SceneKind::ALL.iter().find(|(w, _)| *w == kind_word) else {
            return Self::fail_at("E610", format!("unknown scene kind \"{kind_word}\""), &kind_at);
        };
        let mut r = Reading {
            head,
            scene: Scene::new(kind),
            captions: IndexMap::new(),
            said: vec![],
            seen: HashSet::new(),
            judged: false,
        };
        while self.token().kind != T::End {
            let at = self.token().clone();
            let word = if at.kind == T::Name { at.text.as_str() } else { "" };
            match word {
                "caption" => self.scene_caption(&mut r, &at)?,
                "claim" | "cited" | "unchecked" | "gap" | "concluded" | "figure" | "panel" => {
                    self.scene_inside(&mut r, word, &at)?
                }
                _ => self.scene_field(&mut r, at)?,
            }
        }
        r.check(self.vocabulary)?;
        Ok(r.scene)
    }
    fn scene_caption(&mut self, r: &mut Reading, at: &Token) -> Read<()> {
        self.next();
        let cap_col = at.column;
        while self.token().kind != T::End && self.token().column > cap_col {
            let lang_tok = self.token().clone();
            let lang = self.lang_name()?;
            if r.scene.captions.contains_key(&lang) {
                return Self::fail_at("E204", format!("caption language \"{lang}\" is given twice"), &lang_tok);
            }
            let body = self.string("the caption text")?;
            if body.trim().is_empty() {
                return Self::fail_at("E002", format!("empty caption for language \"{lang}\""), &lang_tok);
            }
            r.captions.insert(lang.clone(), lang_tok);
            r.scene.captions.insert(lang, body);
        }
        Ok(())
    }
    /// A statement, a figure or a panel, read as if it were alone.
    fn scene_inside(&mut self, r: &mut Reading, kw: &str, at: &Token) -> Read<()> {
        let start = self.at;
        let base_col = at.column;
        let mut end = start + 1;
        while end < self.list.len() && self.list[end].kind != T::End && self.list[end].column > base_col {
            end += 1;
        }
        let mut sub_list = self.list[start..end].to_vec();
        let last = sub_list.last().unwrap().clone();
        sub_list.push(Token { kind: T::End, text: String::new(), line: last.line, column: last.column + last.width, width: 0 });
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
        match kw {
            "figure" => {
                sub.next();
                let fig = sub.figure()?;
                if sub.token().kind != T::End {
                    return sub.fail("E002", format!("unexpected {}", sub.seen()));
                }
                self.entities.extend(sub.entities);
                r.scene.figures.push(fig);
            }
            "panel" => {
                sub.next();
                let pnl = sub.panel()?;
                if sub.token().kind != T::End {
                    return sub.fail("E002", format!("inside a panel, expected shows or note, found {}", sub.seen()));
                }
                if !pnl.note.is_empty() {
                    r.said.push(("the note of a panel".into(), pnl.note.clone(), at.clone()));
                }
                self.entities.extend(sub.entities);
                r.scene.panels.push(pnl);
            }
            _ => {
                let b = sub.block()?;
                if let Some(written) = b.written {
                    self.inside.insert(b.id.clone(), (written, b.entities));
                }
                if let Body::Entry(e) = b.body {
                    if r.scene.entries.contains_key(&b.id) {
                        return Self::fail_at("E204", format!("statement \"{}\" is defined twice in scene", b.id), at);
                    }
                    r.scene.entries.insert(b.id, e);
                }
            }
        }
        Ok(())
    }
    fn scene_field(&mut self, r: &mut Reading, at: Token) -> Read<()> {
        let word = self.name("a scene property")?;
        let field = if word == "quote" { "promise" } else { word.as_str() };
        if !MANY.contains(&field) && !r.seen.insert(field.to_owned()) {
            return Self::fail_at("E204", format!("{word} of the scene is given twice"), &at);
        }
        if let Some((what, place)) = text(&mut r.scene, field) {
            *place = self.in_languages(what)?;
            r.said.push((field.to_owned(), place.clone(), at));
            return Ok(());
        }
        match field {
            "of" | "state" | "delta" | "value" | "before" | "after" | "change" | "part" | "whole" | "comparison" => {
                self.scene_statement(r, field, &at)
            }
            "mark" | "item" | "callout" | "step" | "window" | "line" | "option" => self.scene_row(r, field, at),
            _ => self.scene_value(r, field, &at),
        }
    }
    /// A field that names a statement, or what is said of one.
    fn scene_statement(&mut self, r: &mut Reading, field: &str, at: &Token) -> Read<()> {
        let s = &mut r.scene;
        match field {
            "of" => {
                let target = self.name("the claim id for verdict")?;
                verdict(s).of = target;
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
                verdict(s).state = st;
                r.judged = true;
            }
            "delta" => {
                let id = self.name("the delta claim id")?;
                if s.kind == SceneKind::Verdict {
                    verdict(s).delta = Some(id);
                } else {
                    s.delta = Some(id);
                }
            }
            "value" => s.value = Some(self.name("the value claim id")?),
            "before" => s.before = Some(self.name("the before claim id")?),
            "after" => s.after = Some(self.name("the after claim id")?),
            "change" => s.change = Some(self.name("the change claim id")?),
            "part" => s.part = Some(self.name("the part claim id")?),
            "whole" => s.whole = self.list(|p| p.name("a whole claim id"))?,
            "comparison" => {
                if self.is_language() {
                    if !r.seen.insert("comparison_text".into()) {
                        return Self::fail_at("E204", "comparison text of the scene is given twice", at);
                    }
                    let n = self.in_languages("the comparison text")?;
                    r.said.push(("comparison".into(), n.clone(), at.clone()));
                    s.comparison_text = n;
                } else {
                    if !r.seen.insert("comparison_id".into()) {
                        return Self::fail_at("E204", "comparison of the scene is given twice", at);
                    }
                    s.comparison = Some(self.name("the comparison claim id")?);
                }
            }
            _ => unreachable!("{field} names no statement"),
        }
        Ok(())
    }
    /// A field of which a scene may have many.
    fn scene_row(&mut self, r: &mut Reading, field: &str, at: Token) -> Read<()> {
        let s = &mut r.scene;
        match field {
            "mark" => {
                let code = self.string("the municipality IBGE code")?;
                let label = self.in_languages("the mark label")?;
                let emphasis = self.word("emphasis");
                let offset =
                    if self.word("offset") { Some((Num(self.number("x offset")?), Num(self.number("y offset")?))) } else { None };
                r.said.push(("mark".into(), label.clone(), at));
                s.marks.push(SceneMark { code, label, emphasis, offset });
            }
            "item" => {
                let claim = self.in_languages("the limit claim")?;
                self.need("because")?;
                let reason = self.in_languages("the limit reason")?;
                let cue = if self.word("cue") { self.in_languages("the cue phrase")? } else { Names::new() };
                r.said.push(("limit item".into(), claim.clone(), at.clone()));
                r.said.push(("limit reason".into(), reason.clone(), at));
                s.limits.get_or_insert_with(Limits::default).items.push(LimitItem { claim, reason, cue });
            }
            "callout" => {
                let text = self.in_languages("the callout text")?;
                self.need("cue")?;
                let cue = self.in_languages("the cue phrase")?;
                r.said.push(("callout".into(), text.clone(), at));
                s.callouts.push(SceneCallout { text, cue });
            }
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
                    r.said.push(("trace step text".into(), text.clone(), at.clone()));
                } else {
                    return Self::fail_at(
                        "E610",
                        "trace step requires `from ID`, `from_dataset \"...\"`, or `text <lang> \"...\"`",
                        &at,
                    );
                }
                let note = if self.word("note") {
                    let n = self.in_languages("the step note")?;
                    r.said.push(("trace step note".into(), n.clone(), at.clone()));
                    n
                } else {
                    Names::new()
                };
                r.said.push(("trace step label".into(), label.clone(), at));
                s.trace_steps.push(SceneTraceStep { kind: sk, label, from, from_dataset, text, note });
            }
            "window" => {
                let n = self.in_languages("the window title")?;
                r.said.push(("window".into(), n.clone(), at));
                s.windows.push(n);
            }
            "line" => s.lines.push(self.string("the terminal line")?),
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
            _ => unreachable!("{field} comes once"),
        }
        Ok(())
    }
    /// A field that is a number, a word of a list, or a path.
    fn scene_value(&mut self, r: &mut Reading, field: &str, at: &Token) -> Read<()> {
        let s = &mut r.scene;
        match field {
            "duration" => {
                let n = self.number("the scene duration in seconds")?;
                if n <= 0.0 {
                    return Self::fail_at("E401", "scene duration must be positive", at);
                }
                s.duration = Some(Num(n));
            }
            "urn" => {
                s.promise.get_or_insert_with(Promise::default).urn = Some(self.string("the URN")?);
            }
            "uf" => {
                let uf = self.string("the 2-letter Brazilian UF")?;
                if !BR_UFS.contains(&uf.as_str()) {
                    return Self::fail_at("E613", format!("unknown Brazilian UF \"{uf}\""), at);
                }
                s.uf = Some(uf);
            }
            "threshold" => s.threshold = Some(Num(self.number("the threshold")?)),
            "zoom" => s.zoom = Some(Num(self.number("the zoom factor")?)),
            "marks" => s.marks_count = Some(self.integer("the mark count")? as u32),
            "map_style" => {
                let st = self.string("dots or filled")?;
                if !matches!(st.as_str(), "dots" | "filled") {
                    return Self::fail_at("E610", format!("map_style must be \"dots\" or \"filled\", not \"{st}\""), at);
                }
                s.map_style = Some(st);
            }
            "entity" => {
                self.need("key")?;
                let key = self.string("the entity key")?;
                self.need("in")?;
                let u = self.a_universe()?;
                s.entity_key = Some(key);
                s.entity_in = Some(u);
            }
            "count" => s.count = Some(self.integer("the ranking count")? as u32),
            "names" => {
                self.need("part")?;
                let pn = self.in_languages("the part name")?;
                self.need("rest")?;
                let rn = self.in_languages("the rest name")?;
                r.said.push(("names part".into(), pn.clone(), at.clone()));
                r.said.push(("names rest".into(), rn.clone(), at.clone()));
                s.part_name = pn;
                s.rest_name = rn;
            }
            "form" => {
                let fm = self.string("the visual form")?;
                if s.kind == SceneKind::Limits {
                    if !matches!(fm.as_str(), "claims" | "steps") {
                        return Self::fail_at("E610", format!("limits form must be \"claims\" or \"steps\", not \"{fm}\""), at);
                    }
                    s.limits.get_or_insert_with(Limits::default).steps = fm == "steps";
                } else if s.kind == SceneKind::Method && !matches!(fm.as_str(), "treemap" | "waffle") {
                    return Self::fail_at("E610", format!("method form must be \"treemap\" or \"waffle\", not \"{fm}\""), at);
                }
                s.form = Some(fm);
            }
            "from_book" => s.cta.get_or_insert_with(SceneCta::default).from_book = true,
            "cover" => s.cta.get_or_insert_with(SceneCta::default).cover = Some(self.string("the cover path")?),
            "ratio" => s.cta.get_or_insert_with(SceneCta::default).ratio = Some(Num(self.number("the cover ratio")?)),
            _ => {
                return Self::fail_at("E002", format!("unexpected keyword \"{field}\" inside scene"), at);
            }
        }
        Ok(())
    }
}
