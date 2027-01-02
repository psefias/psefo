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
                let (id, body) = self.import_block()?;
                block(id, body)
            }
            "package" => {
                let (id, body) = self.package_block()?;
                block(id, body)
            }
            "index" => {
                let (id, body) = self.index_block()?;
                block(id, body)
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
                let (id, body) = self.cited_block(kind)?;
                block(id, body)
            }
            "concluded" => {
                let (id, body) = self.concluded_block()?;
                block(id, body)
            }
            "gap" => {
                let (id, body) = self.gap_block()?;
                block(id, body)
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
                let (id, body) = self.kind_block()?;
                block(id, body)
            }
            "relation" => {
                let (id, body) = self.relation_block()?;
                block(id, body)
            }
            "pronunciation" => {
                let (id, body) = self.pronunciation_block()?;
                block(id, body)
            }
            "rule" => {
                let (id, body) = self.rule_block()?;
                block(id, body)
            }
            "thing" => {
                let (id, body) = self.thing_block()?;
                block(id, body)
            }
            "series" => {
                let (id, body) = self.series_block()?;
                block(id, body)
            }
            "queried" => {
                let (id, body) = self.queried_block()?;
                block(id, body)
            }
            "editorial" => {
                let (id, body) = self.editorial_block()?;
                block(id, body)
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
                        "package",
                        "index",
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
                        "pronunciation",
                        "thing",
                        "series",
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
                        "a block starts with claim, ask, cited, unchecked, gap, defaults, named, import, part, section, psefo, video, scene, period, universe, measure, term, kind, relation, thing, series, rule, prelude, database, source, dataset, record, queried, editorial, book, {}, not {}{}",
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
