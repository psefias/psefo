//! What a scene must have, and what its words must rest on.
use super::scene::Reading;
use super::*;

impl Reading {
    pub(super) fn check(&self, words: &Vocabulary) -> Read<()> {
        if self.scene.captions.is_empty() {
            return Parser::fail_at("E610", "every scene must declare a `caption` block", &self.head);
        }
        let mut used = self.used();
        self.said(words, &mut used)?;
        self.captions(words, &mut used)?;
        self.unused(&used)?;
        self.cues()?;
        self.required()
    }
    /// The statements that its fields name.
    fn used(&self) -> HashSet<String> {
        let s = &self.scene;
        let mut used: HashSet<String> = HashSet::new();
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
            used.insert(id.clone());
        }
        if let Some(v) = &s.verdict {
            if !v.of.is_empty() {
                used.insert(v.of.clone());
            }
            if let Some(d) = &v.delta {
                used.insert(d.clone());
            }
        }
        for step in &s.trace_steps {
            if let Some(id) = &step.from {
                used.insert(id.clone());
            }
        }
        for id in s.panels.iter().flat_map(|p| p.shows.keys()) {
            used.insert(id.clone());
        }
        used
    }
    fn said(&self, words: &Vocabulary, used: &mut HashSet<String>) -> Read<()> {
        let s = &self.scene;
        for (what, names, tok) in &self.said {
            for (lang, text) in names {
                Parser::check_slots(words, &s.entries, text, lang, tok)?;
                let (spans, loose) = Parser::scan_prose(text, &words.named);
                if let Some(num) = loose {
                    return Parser::fail_at(
                        "E305",
                        format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement"),
                        tok,
                    );
                }
                for id in spans {
                    used.insert(id);
                }
            }
        }
        Ok(())
    }
    /// The captions have the same paragraphs and the same statements in every language.
    fn captions(&self, words: &Vocabulary, used: &mut HashSet<String>) -> Read<()> {
        let s = &self.scene;
        let mut by_lang: Vec<(&String, Vec<String>, usize)> = vec![];
        for (lang, body) in &s.captions {
            let tok = &self.captions[lang];
            Parser::check_slots(words, &s.entries, body, lang, tok)?;
            let (spans, loose) = Parser::scan_prose(body, &words.named);
            if let Some(num) = loose {
                return Parser::fail_at(
                    "E305",
                    format!("loose number \"{num}\" in scene caption, in {lang}, has no backing statement"),
                    tok,
                );
            }
            for id in &spans {
                used.insert(id.clone());
            }
            let paras = body.split("\n\n").filter(|p| !p.trim().is_empty()).count();
            by_lang.push((lang, spans.into_iter().map(|id| crate::thing::canonical(words, id)).collect(), paras));
        }
        if let Some((base_lang, base_spans, base_paras)) = by_lang.first() {
            let base_set: HashSet<&String> = base_spans.iter().collect();
            for (lang, spans, paras) in by_lang.iter().skip(1) {
                let tok = &self.captions[*lang];
                if *paras != *base_paras {
                    return Parser::fail_at(
                        "E302",
                        format!("caption in \"{lang}\" has {paras} paragraph(s), \"{base_lang}\" has {base_paras}"),
                        tok,
                    );
                }
                let set: HashSet<&String> = spans.iter().collect();
                for id in &base_set {
                    if !set.contains(id) {
                        return Parser::fail_at(
                            "E301",
                            format!("caption in \"{lang}\" is missing {{{id}}} present in \"{base_lang}\""),
                            tok,
                        );
                    }
                }
                for id in &set {
                    if !base_set.contains(id) {
                        return Parser::fail_at(
                            "E301",
                            format!("caption in \"{base_lang}\" is missing {{{id}}} present in \"{lang}\""),
                            tok,
                        );
                    }
                }
            }
        }
        Ok(())
    }
    fn unused(&self, used: &HashSet<String>) -> Read<()> {
        let s = &self.scene;
        for id in s.entries.keys() {
            if !used.contains(id) {
                let tok = self.captions.values().next().unwrap_or(&self.head);
                return Parser::fail_at("E304", format!("statement \"{id}\" in scene is never used"), tok);
            }
        }
        Ok(())
    }
    /// A cue is in the caption of its language, in capitals or not.
    fn cues(&self) -> Read<()> {
        let s = &self.scene;
        for co in &s.callouts {
            for (lang, cue) in &co.cue {
                let Some(cap) = s.captions.get(lang) else { continue };
                if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                    return Parser::fail_at(
                        "E612",
                        format!("callout cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                        &self.captions[lang],
                    );
                }
            }
        }
        if let Some(lim) = &s.limits {
            for item in &lim.items {
                for (lang, cue) in &item.cue {
                    let Some(cap) = s.captions.get(lang) else { continue };
                    if !cap.to_lowercase().contains(&cue.to_lowercase()) {
                        return Parser::fail_at(
                            "E612",
                            format!("limit cue \"{cue}\" does not appear in scene caption for \"{lang}\""),
                            &self.captions[lang],
                        );
                    }
                }
            }
        }
        Ok(())
    }
    /// What each kind of scene cannot be without.
    fn required(&self) -> Read<()> {
        let s = &self.scene;
        let need_prop = |ok: bool, msg: &str| -> Read<()> { if ok { Ok(()) } else { Parser::fail_at("E610", msg, &self.head) } };
        match s.kind {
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
                let ok = self.judged && s.verdict.as_ref().is_some_and(|v| !v.statement.is_empty() && !v.of.is_empty());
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
        Ok(())
    }
}
