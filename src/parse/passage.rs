//! A `psefo`: its texts, what they say, and what stands behind each.
use super::*;

impl<'a> Parser<'a> {
    pub(super) fn psefo(&mut self) -> Read<Passage> {
        // Sub-blocks inside a psefo passage start at column 3 (2-space indent).
        let mut groups: Vec<Vec<Token>> = vec![];
        while self.token().kind != T::End {
            let t = self.next();
            if t.column == 3 || groups.is_empty() {
                groups.push(vec![]);
            }
            groups.last_mut().unwrap().push(t);
        }
        let mut passage = Passage::default();
        let mut text_lines: IndexMap<String, Token> = IndexMap::new();
        let mut table_languages: IndexMap<String, Token> = IndexMap::new();
        for g in groups {
            let head = &g[0];
            let kind = if head.kind == T::Name { head.text.as_str() } else { "" };
            let last = g.last().unwrap();
            let mut sub_list = g.clone();
            sub_list.push(Token {
                kind: T::End,
                text: String::new(),
                line: last.line,
                column: last.column + last.width,
                width: 0,
            });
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
            match kind {
                _ if crate::language::is(kind) => {
                    let lang_tok = sub.next();
                    let body = sub.string("the passage text")?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                    if passage.texts.contains_key(&lang_tok.text) {
                        return Self::fail_at("E204", format!("language \"{}\" is given twice", lang_tok.text), &lang_tok);
                    }
                    text_lines.insert(lang_tok.text.clone(), lang_tok.clone());
                    passage.texts.insert(lang_tok.text, body);
                }
                "title" => {
                    sub.next();
                    if !passage.titles.is_empty() {
                        return Self::fail_at("E204", "a psefo has one title", head);
                    }
                    passage.titles = sub.in_languages("the title of the psefo")?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                }
                "figure" => {
                    sub.next();
                    let fig = sub.figure()?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("unexpected {}", sub.seen()));
                    }
                    let heads = fig.words.values().chain(fig.says.values());
                    for lang in std::iter::once(&fig.titles).chain(heads).chain([&fig.note]).flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.figures.push(fig);
                }
                "panel" => {
                    sub.next();
                    let panel = sub.panel()?;
                    if sub.token().kind != T::End {
                        return sub.fail("E002", format!("inside a panel, expected shows or note, found {}", sub.seen()));
                    }
                    for lang in
                        std::iter::once(&panel.titles).chain(panel.shows.values()).chain([&panel.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.panels.push(panel);
                }
                "table" => {
                    let at = sub.next();
                    let table = sub.table()?;
                    for (u, es) in sub.entities {
                        self.entities.entry(u).or_default().extend(es);
                    }
                    let heads = table.columns.iter().map(|c| &c.titles).chain(table.says.values());
                    let heads = heads
                        .chain(table.totals.iter().map(|t| &t.titles))
                        .chain(table.written.iter().flat_map(|w| w.columns.iter().chain([&w.labels])))
                        .chain(table.written.iter().flat_map(|w| w.rows.iter().map(|r| &r.titles)));
                    for lang in
                        std::iter::once(&table.titles).chain(heads).chain([&table.total, &table.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| at.clone());
                    }
                    passage.tables.push(table);
                }
                "promise" => {
                    sub.next();
                    let pr = sub.promise()?;
                    for lang in [&pr.norm, &pr.text, &pr.scope].into_iter().flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.promises.push(pr);
                }
                "verdict" => {
                    sub.next();
                    let v = sub.editorial_verdict()?;
                    for lang in [&v.statement, &v.detail, &v.rule].into_iter().flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.verdicts.push(v);
                }
                "limits" => {
                    sub.next();
                    let l = sub.limits()?;
                    let item_langs = l.items.iter().flat_map(|i| [&i.claim, &i.reason, &i.cue]);
                    for lang in [&l.titles, &l.badge].into_iter().chain(item_langs).flat_map(|n| n.keys()) {
                        table_languages.entry(lang.clone()).or_insert_with(|| head.clone());
                    }
                    passage.limits.push(l);
                }
                "dossier" => {
                    let at = sub.next();
                    let d = sub.dossier()?;
                    for (u, es) in sub.entities {
                        self.entities.entry(u).or_default().extend(es);
                    }
                    let f_heads = d.fields.iter().map(|c| &c.titles).chain(d.says.values());
                    let fig_langs = d
                        .figures
                        .iter()
                        .flat_map(|f| std::iter::once(&f.titles).chain(f.words.values()).chain(f.says.values()).chain([&f.note]));
                    for lang in std::iter::once(&d.titles).chain(f_heads).chain(fig_langs).chain([&d.note]).flat_map(|n| n.keys())
                    {
                        table_languages.entry(lang.clone()).or_insert_with(|| at.clone());
                    }
                    passage.dossiers.push(d);
                }
                "claim" | "cited" | "unchecked" | "gap" | "concluded" => {
                    let b = sub.block()?;
                    if passage.entries.contains_key(&b.id) {
                        return Self::fail_at("E204", format!("claim {} is defined twice", b.id), head);
                    }
                    if let Some(written) = b.written {
                        self.inside.insert(b.id.clone(), (written, b.entities));
                    }
                    if let Body::Entry(e) = b.body {
                        passage.entries.insert(b.id, e);
                    }
                }
                _ => {
                    return Self::fail_at(
                        "E002",
                        format!(
                            "inside a psefo, expected title, claim, cited, unchecked, gap, concluded, figure, table, panel, promise, verdict, limits, dossier or a language, found {}",
                            Self::describe(head)
                        ),
                        head,
                    );
                }
            }
        }
        // a psefo may be only its table, figure or panel: it says which languages the psefo speaks
        Self::check_passage_texts(&passage, if text_lines.is_empty() { &table_languages } else { &text_lines }, self.vocabulary)?;
        Ok(passage)
    }
    pub(super) fn check_passage_texts(
        passage: &Passage,
        text_lines: &IndexMap<String, Token>,
        vocabulary: &Vocabulary,
    ) -> Read<()> {
        let named = &vocabulary.named;
        if text_lines.is_empty() {
            return Ok(());
        }
        let known: Vec<&str> = passage.entries.keys().map(String::as_str).collect();
        let mut spans_by_lang: IndexMap<&str, Vec<String>> = IndexMap::new();
        let mut all_used: HashSet<String> = HashSet::new();
        let mut para_counts: Vec<(&str, usize)> = vec![];
        for (lang, body) in &passage.texts {
            let tok = &text_lines[lang];
            let (spans, loose) = Self::scan_prose(body, named);
            for id in &spans {
                if !passage.entries.contains_key(id)
                    && !crate::thing::mentions(vocabulary, id)
                    && psefo_core::series::entry(vocabulary, id).is_none()
                {
                    return Self::fail_at(
                        "E303",
                        format!(
                            "unknown span \"{{{id}}}\" in {lang}{}",
                            crate::pack::offer(id, vocabulary).unwrap_or_else(|| hint(nearest(id, known.iter().copied())))
                        ),
                        tok,
                    );
                }
                all_used.insert(id.clone());
            }
            Self::check_slots(vocabulary, &passage.entries, body, lang, tok)?;
            if let Some(num) = loose {
                return Self::fail_at("E305", format!("loose number \"{num}\" in {lang} has no backing statement"), tok);
            }
            let paras = body.split("\n\n").filter(|p| !p.trim().is_empty()).count();
            para_counts.push((lang.as_str(), paras));
            spans_by_lang.insert(lang.as_str(), spans.into_iter().map(|id| crate::thing::canonical(vocabulary, id)).collect());
        }
        // a figure and a table speak every language of the text, and take their numbers from the same claims
        let figures = passage.figures.iter().flat_map(|f| {
            (!f.titles.is_empty())
                .then_some(("the title of a figure", &f.titles, true))
                .into_iter()
                .chain(f.words.values().map(|w| ("the name of a column of a figure", w, false)))
                .chain(f.says.values().map(|w| ("a word of a figure", w, false)))
                .chain((!f.note.is_empty()).then_some(("the note of a figure", &f.note, true)))
        });
        for id in passage.panels.iter().flat_map(|p| p.shows.keys()) {
            if !passage.entries.contains_key(id) {
                let why = format!(
                    "a panel shows \"{id}\", which this psefo does not state{}",
                    hint(nearest(id, known.iter().copied()))
                );
                return Self::fail_at("E303", why, &text_lines[0]);
            }
            all_used.insert(id.clone());
        }
        for cell in passage.tables.iter().flat_map(|t| &t.written).flat_map(|w| &w.rows).flat_map(|r| &r.cells) {
            let WrittenCell::Claim(id) = cell else { continue };
            if !passage.entries.contains_key(id) {
                let why = format!(
                    "a table shows \"{id}\", which this psefo does not state{}",
                    hint(nearest(id, known.iter().copied()))
                );
                return Self::fail_at("E303", why, &text_lines[0]);
            }
            all_used.insert(id.clone());
        }
        for v in &passage.verdicts {
            for (role, id) in std::iter::once(("verdict", &v.of)).chain(v.delta.as_ref().map(|d| ("verdict delta", d))) {
                if !passage.entries.contains_key(id) {
                    let why = format!(
                        "a {role} refers to \"{id}\", which this psefo does not state{}",
                        hint(nearest(id, known.iter().copied()))
                    );
                    return Self::fail_at("E303", why, &text_lines[0]);
                }
                all_used.insert(id.clone());
            }
        }
        let panels = passage.panels.iter().flat_map(|p| {
            std::iter::once(("the title of a panel", &p.titles, true))
                .chain(p.shows.values().map(|w| ("a number of a panel", w, false)))
                .chain((!p.note.is_empty()).then_some(("the note of a panel", &p.note, true)))
        });
        // the head of a column and a word of the data say what a thing is ("per 100 000 people"): they state no number
        let tables = passage.tables.iter().flat_map(|t| {
            std::iter::once(("the title of a table", &t.titles, true))
                .chain(t.columns.iter().map(|c| ("the title of a column", &c.titles, false)))
                .chain(t.says.values().map(|w| ("a word of a table", w, false)))
                .chain((!t.total.is_empty()).then_some(("the total label of a table", &t.total, false)))
                .chain(t.totals.iter().map(|x| ("the total label of a table", &x.titles, false)))
                .chain(t.written.iter().flat_map(|w| {
                    let heads = w.columns.iter().chain((!w.labels.is_empty()).then_some(&w.labels));
                    // a row of words states what it says; the title of a row of claims says what the numbers are
                    let rows = w.rows.iter().flat_map(|r| {
                        let said = r.cells.iter().filter_map(|c| match c {
                            WrittenCell::Said(n) => Some(("a cell of a table", n, true)),
                            WrittenCell::Claim(_) => None,
                        });
                        std::iter::once(("the title of a row", &r.titles, w.words)).chain(said)
                    });
                    heads.map(|n| ("the title of a column", n, false)).chain(rows)
                }))
                .chain((!t.note.is_empty()).then_some(("the note of a table", &t.note, true)))
        });
        let promises = passage.promises.iter().flat_map(|p| {
            [
                ("the norm of a promise", &p.norm, true),
                ("the text of a promise", &p.text, true),
                ("the scope of a promise", &p.scope, true),
            ]
        });
        let verdicts = passage.verdicts.iter().flat_map(|v| {
            std::iter::once(("the statement of a verdict", &v.statement, true))
                .chain((!v.detail.is_empty()).then_some(("the detail of a verdict", &v.detail, true)))
                .chain((!v.rule.is_empty()).then_some(("the rule of a verdict", &v.rule, false)))
        });
        let limits = passage.limits.iter().flat_map(|l| {
            std::iter::once(("the title of limits", &l.titles, true))
                .chain((!l.badge.is_empty()).then_some(("the badge of limits", &l.badge, false)))
                .chain(l.items.iter().flat_map(|i| {
                    [("a limit claim", &i.claim, true), ("a limit reason", &i.reason, true)]
                        .into_iter()
                        .chain((!i.cue.is_empty()).then_some(("a limit cue", &i.cue, false)))
                }))
        });
        let dossiers = passage.dossiers.iter().flat_map(|d| {
            std::iter::once(("the title of a dossier", &d.titles, true))
                .chain(d.fields.iter().map(|c| ("the title of a dossier field", &c.titles, false)))
                .chain(d.says.values().map(|w| ("a word of a dossier", w, false)))
                .chain((!d.note.is_empty()).then_some(("the note of a dossier", &d.note, true)))
                .chain(d.figures.iter().flat_map(|f| {
                    (!f.titles.is_empty())
                        .then_some(("the title of a dossier figure", &f.titles, true))
                        .into_iter()
                        .chain(f.words.values().map(|w| ("the name of a column of a dossier figure", w, false)))
                        .chain(f.says.values().map(|w| ("a word of a dossier figure", w, false)))
                        .chain((!f.note.is_empty()).then_some(("the note of a dossier figure", &f.note, true)))
                }))
        });
        let title = (!passage.titles.is_empty()).then_some(("the title of the psefo", &passage.titles, true));
        for (what, words, states) in title
            .into_iter()
            .chain(figures)
            .chain(tables)
            .chain(panels)
            .chain(promises)
            .chain(verdicts)
            .chain(limits)
            .chain(dossiers)
        {
            for (lang, tok) in text_lines {
                let Some(words) = words.get(lang) else {
                    return Self::fail_at("E301", format!("{what} is missing in \"{lang}\""), tok);
                };
                if let Some(file) = crate::rules::file_name(words) {
                    return Self::fail_at("E003", format!("{what}, in {lang}, shows the reader a file: \"{file}\""), tok);
                }
                let (spans, loose) = Self::scan_prose(words, named);
                for id in spans {
                    if !passage.entries.contains_key(&id)
                        && !crate::thing::mentions(vocabulary, &id)
                        && psefo_core::series::entry(vocabulary, &id).is_none()
                    {
                        return Self::fail_at(
                            "E303",
                            format!(
                                "unknown span \"{{{id}}}\" in {what}, in {lang}{}",
                                crate::pack::offer(&id, vocabulary).unwrap_or_default()
                            ),
                            tok,
                        );
                    }
                    all_used.insert(id);
                }
                Self::check_slots(vocabulary, &passage.entries, words, lang, tok)?;
                if let Some(num) = loose.filter(|_| states) {
                    return Self::fail_at(
                        "E305",
                        format!("loose number \"{num}\" in {what}, in {lang}, has no backing statement"),
                        tok,
                    );
                }
            }
        }
        if let Some((_, want)) = para_counts.first().copied() {
            for (lang, got) in para_counts.iter().skip(1) {
                if *got != want {
                    return Self::fail_at(
                        "E302",
                        format!("language \"{lang}\" has {got} paragraphs, expected {want}"),
                        &text_lines[*lang],
                    );
                }
            }
        }
        let pointed: IndexMap<&str, HashSet<Reference>> =
            passage.texts.iter().map(|(l, t)| (l.as_str(), references(t).into_iter().collect())).collect();
        for (lang, own) in &pointed {
            if let Some(r) = pointed.values().flatten().find(|r| !own.contains(*r)) {
                return Self::fail_at("E301", format!("language \"{lang}\" is missing {{{r}}}"), &text_lines[*lang]);
            }
        }
        let all_spans: indexmap::IndexSet<&str> = spans_by_lang.values().flat_map(|v| v.iter().map(String::as_str)).collect();
        for (lang, spans) in &spans_by_lang {
            let have: HashSet<&str> = spans.iter().map(String::as_str).collect();
            for id in &all_spans {
                if !have.contains(id) {
                    return Self::fail_at(
                        "E301",
                        format!("language \"{lang}\" is missing span \"{{{id}}}\""),
                        &text_lines[*lang],
                    );
                }
            }
        }
        // what a conclusion of the text is drawn from is there for it, to the last one
        let mut drawn: Vec<String> = all_used.iter().cloned().collect();
        while let Some(id) = drawn.pop() {
            let Some(e) = passage.entries.get(&id) else { continue };
            drawn.extend(e.premises.iter().chain(&e.unless).filter(|p| all_used.insert((*p).clone())).cloned())
        }
        for id in passage.entries.keys() {
            if !all_used.contains(id) {
                let first_tok = text_lines.values().next().unwrap();
                return Self::fail_at("E304", format!("statement \"{id}\" is never used in the text"), first_tok);
            }
        }
        Ok(())
    }
    /// Every slot with modifiers prints: the claim it names decides the digits.
    pub(super) fn check_slots(
        vocabulary: &Vocabulary,
        entries: &IndexMap<String, Entry>,
        words: &str,
        language: &str,
        tok: &Token,
    ) -> Read<()> {
        crate::slot::problem(words, language, vocabulary, |id| entries.get(id))
            .map_or(Ok(()), |r| Self::fail_at(r.code, r.why, tok))
    }
    /// Extract `{id}` / `{id <mod>...}` / `{=id1 id2}` spans and detect the first unbacked numeric literal outside spans.
    /// `named`: the names whose number is part of the name.
    pub(super) fn scan_prose(text: &str, named: &[String]) -> (Vec<String>, Option<String>) {
        let chars: Vec<char> = text.chars().collect();
        let mut spans = vec![];
        let mut plain = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '{' && chars.get(i + 1) == Some(&'{') {
                plain.push('{');
                i += 2;
                continue;
            }
            if chars[i] == '}' && chars.get(i + 1) == Some(&'}') {
                plain.push('}');
                i += 2;
                continue;
            }
            if chars[i] == '{'
                && let Some(rel) = chars[i + 1..].iter().position(|&c| c == '}')
            {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let trimmed = inner.trim();
                if let Some(rest) = trimmed.strip_prefix('=') {
                    for id in rest.split_whitespace() {
                        if !id.is_empty() {
                            spans.push(id.to_owned());
                        }
                    }
                } else if let Some((id, words)) = crate::bound::bound(trimmed) {
                    spans.push(id.to_owned());
                    // a number of the words is a number of the text
                    plain.push(' ');
                    plain.push_str(words)
                } else if let Some(section) = crate::thing::chapter(trimmed) {
                    spans.push(format!("chapter {section}"));
                } else if !trimmed.is_empty()
                    && reference(trimmed).is_none()
                    && let Some(id) = trimmed.split_whitespace().next()
                {
                    spans.push(id.to_owned());
                }
                plain.push(' ');
                i += rel + 2;
                continue;
            }
            plain.push(chars[i]);
            i += 1;
        }
        // Scan plain prose for loose numbers (ignoring standalone 4-digit calendar years 1800..=2199).
        let p: Vec<char> = without_names(&plain, named).chars().collect();
        let mut loose = None;
        let mut j = 0;
        while j < p.len() {
            let prev_word = j > 0 && (p[j - 1].is_alphabetic() || p[j - 1] == '_');
            if p[j].is_ascii_digit() && !prev_word {
                let start = j;
                while j < p.len()
                    && (p[j].is_ascii_digit()
                        || matches!(p[j], '.' | ',' | '_') && p.get(j + 1).is_some_and(char::is_ascii_digit))
                {
                    j += 1;
                }
                if p.get(j) == Some(&'%') {
                    j += 1;
                }
                let tok: String = p[start..j].iter().collect();
                let is_year = tok.len() == 4
                    && tok.bytes().all(|b| b.is_ascii_digit())
                    && tok.parse::<u32>().is_ok_and(|y| (1800..=2199).contains(&y));
                if !is_year {
                    loose = Some(tok);
                    break;
                }
            } else {
                j += 1;
            }
        }
        (spans, loose)
    }
}
