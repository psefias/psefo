//! A book: many texts read together, checked, recorded and shown as one tree. No file and no network here either.
use crate::{
    Evaluation, Evaluator, Parsed, Problem, Row, Rows, Verdict, Vocabulary,
    model::{
        Block, Body, Claim, Condition, Control, Document, Dossier, Drawn, EditorialVerdict, Entry, Figure, Filter, Front, Kind,
        Limits, Names, Operand, Panel, Passage, Promise, PublicSource, Published, Record, Scene, Sign, Table, VerdictState,
        WrittenCell,
    },
    parse, parse_without_rows, prints,
    read::{Cell, DossierItem, Point, Shows, TableRow},
    rows::{exact, matches},
    rules::{Reads, Use},
    value::Rat,
    warning::Warning,
};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

const ENGINE: &str = concat!("psefo ", env!("CARGO_PKG_VERSION"));

/// Rows that know their own sha256: an answer says which rows it read.
pub trait Frozen: Rows {
    fn sha(&self, data: &str) -> Option<String>;
    fn doc_sha(&self, id: &str) -> Option<String> {
        self.document(id).map(|t| prints::sha256(t.as_bytes()))
    }
}

/// Empty store for books evaluated without external tabular files.
#[derive(Default)]
pub struct NoRows;
impl Rows for NoRows {
    fn rows(&self, _data: &str) -> &[Row] {
        &[]
    }
}
impl Frozen for NoRows {
    fn sha(&self, _data: &str) -> Option<String> {
        None
    }
}

/// The texts of a book, read together.
pub struct Book {
    pub files: Vec<(String, String)>,
    /// The packages that came with them: nobody writes in these.
    pub brought: Vec<(String, String)>,
    pub read: Vec<Parsed>,
    pub all: Document,
    pub vocabulary: Vocabulary,
    /// The tables of things that it reads.
    pub catalogue: crate::catalogue::Catalogue,
}
impl Book {
    /// All that came, to be read again: the files of the book first, and in the same order.
    pub fn texts(&self) -> Vec<(String, String)> {
        self.files.iter().chain(&self.brought).cloned().collect()
    }
}
/// The files of a book: the definitions of every file, then each file with the definitions of the others.
pub fn book(files: Vec<(String, String)>, rows: Option<&dyn Rows>, unread: bool) -> Result<Book, String> {
    let (packages, files, brought) = crate::pack::apart(files)?;
    let bare = Vocabulary { packages, ..Default::default() };
    let one = |t: &str, outer: &Vocabulary, r: Option<&dyn Rows>| {
        if unread { parse_without_rows(t, outer) } else { parse(t, outer, r) }
    };
    let mut read: Vec<Parsed> = files.iter().map(|(_, t)| one(t, &bare, rows)).collect();
    for _ in 0..if files.len() > 1 { 2 } else { 0 } {
        // what the texts import, once, and then what each of the others declares
        let own: Vec<Vocabulary> = read.iter().map(|p| p.document.declared()).collect();
        let imports = read.iter().flat_map(|p| &p.document.blocks).filter(|b| matches!(b.body, Body::Package(_)));
        let mut brought = bare.clone();
        crate::model::define(&mut brought, imports);
        read = files
            .iter()
            .enumerate()
            .map(|(i, (_, t))| {
                let mut outer = brought.clone();
                for (k, v) in own.iter().enumerate() {
                    if k != i {
                        outer.extend(v)
                    }
                }
                one(t, &outer, rows)
            })
            .collect();
    }
    // a name of the data cannot be read before its rows come: say what is missing, not every name
    if let Some(rows) = rows {
        for ((f, _), p) in files.iter().zip(&read) {
            for b in &p.document.blocks {
                if let Body::Dataset(d) = &b.body
                    && let Some(s) = &d.from
                    && rows.rows(&b.id).is_empty()
                {
                    return Err(format!("{f}:{} E402: no rows came for \"{}\", which is kept in the source {s}", b.line, b.id));
                }
            }
        }
    }
    let problems: Vec<(&String, &Problem)> =
        files.iter().zip(&read).flat_map(|((f, _), p)| p.problems.iter().map(move |x| (f, x))).collect();
    if !problems.is_empty() {
        return Err(problems
            .iter()
            .map(|(f, p)| format!("{f}:{}:{} {}: {}\n", p.line, p.column, p.code, p.message))
            .collect::<String>()
            + &format!("{} problem(s) in the text", problems.len()));
    }
    let all = Document { blocks: read.iter().flat_map(|p| p.document.blocks.clone()).collect(), trailing: vec![] };
    let mut all = all;
    points(&mut all, &files, &bare.packages);
    let mut seen = HashMap::new();
    for ((f, _), p) in files.iter().zip(&read) {
        for b in &p.document.blocks {
            let kind = match &b.body {
                Body::Entry(_) => "claim",
                Body::Ask(_) => "ask",
                Body::Record(_) => "record",
                Body::Dataset(_) => "dataset",
                Body::Database(_) => "database",
                Body::Source(_) => "source",
                Body::Prelude { .. } => "prelude",
                // a book contains parts and sections by name: one name is one of them
                Body::Section(_) | Body::Part(_) => "section or part",
                Body::Psefo(_) => "psefo",
                Body::Video(_) => "video",
                Body::Scene(_) => "scene",
                Body::Desk(d) => d.kind,
                _ => continue,
            };
            // the same version, told again by a file that is imported, says nothing new; told differently, one is wrong
            if let Body::Database(own) = &b.body
                && all.blocks.iter().all(|x| x.id != b.id || !matches!(&x.body, Body::Database(d) if *d != *own))
            {
                continue;
            }
            if let Some(other) = seen.insert((kind, b.id.clone()), f) {
                return Err(format!("{f}:{}: {kind} {} is already in {other}", b.line, b.id));
            }
            // a claim inside a psefo or scene has the same names to choose from as one outside
            if let Body::Psefo(p) = &b.body {
                for id in p.entries.keys() {
                    if let Some(other) = seen.insert(("claim", id.clone()), f) {
                        return Err(format!("{f}:{}: claim {id} of psefo {} is already in {other}", b.line, b.id));
                    }
                }
            }
            if let Body::Scene(s) = &b.body {
                for id in s.entries.keys() {
                    if let Some(other) = seen.insert(("claim", id.clone()), f) {
                        return Err(format!("{f}:{}: claim {id} of scene {} is already in {other}", b.line, b.id));
                    }
                }
            }
        }
    }
    let known = all.sources();
    for ((f, _), p) in files.iter().zip(&read) {
        for b in &p.document.blocks {
            if let Body::Dataset(d) = &b.body
                && let Some(s) = &d.from
                && !known.contains_key(s.as_str())
            {
                return Err(format!("{f}:{} E203: \"{s}\" is not one of the sources", b.line));
            }
        }
    }
    let psefos = all.psefos();
    for ((f, _), p) in files.iter().zip(&read) {
        for b in &p.document.blocks {
            if let Body::Section(section) = &b.body
                && let Some(name) = section.contains.iter().find(|name| !psefos.contains_key(name.as_str()))
            {
                return Err(format!("{f}:{}: section {} contains \"{name}\" and there is no psefo \"{name}\"", b.line, b.id));
            }
        }
    }
    whole(&all, &bare.packages)?;
    crate::reason::sound(&all, &all.vocabulary())?;
    let preludes = all.preludes();
    for ((f, _), p) in files.iter().zip(&read) {
        for b in &p.document.blocks {
            if let Body::Entry(Entry { prelude: Some(name), .. }) = &b.body
                && !preludes.contains_key(name.as_str())
            {
                return Err(format!("{f}:{}: {} runs after \"{name}\" and there is no prelude \"{name}\"", b.line, b.id));
            }
        }
    }
    let mut vocabulary = all.vocabulary();
    vocabulary.packages = bare.packages;
    let catalogue = crate::catalogue::Catalogue::of(&vocabulary);
    if let Some(why) = catalogue.refused() {
        return Err(why.to_owned());
    }
    let b = Book { files, brought, read, all, vocabulary, catalogue };
    let datasets = b.all.datasets();
    for (id, p) in b.all.psefos() {
        for (what, read) in shown(&b, id, p) {
            for name in prints::tables_of(&b.vocabulary, read) {
                let public = datasets.get(name.as_str()).map_or(&[][..], |d| &d.public);
                if let Some(l) = languages(p).into_iter().find(|l| public.iter().any(|s| crate::language::cited(s, l).is_none()))
                {
                    return Err(format!("E301: {what} speaks \"{l}\" and the public source of dataset \"{name}\" does not"));
                }
            }
        }
    }
    // E613: every data-bearing video scene must have public sources on all datasets it reads, in every caption language.
    for (sid, s) in b.all.scenes() {
        let read = scene_use(&b, s);
        let tables = prints::tables_of(&b.vocabulary, read);
        if s.kind.is_data_scene() {
            for name in tables.iter().filter(|n| !of_series(n)) {
                let public = datasets.get(name.as_str()).map_or(&[][..], |d| &d.public);
                if public.is_empty() {
                    return Err(format!("E613: data scene {sid} reads dataset \"{name}\" which has no `public` source"));
                }
                for l in s.captions.keys() {
                    if public.iter().any(|s| crate::language::cited(s, l).is_none()) {
                        return Err(format!(
                            "E613: data scene {sid} speaks \"{l}\" and the public source of dataset \"{name}\" does not"
                        ));
                    }
                }
            }
        }
    }
    drop(datasets);
    if b.files.iter().any(|(_, t)| t.contains("{chapter ")) {
        let (x, sections) = (crate::thing::Index::of_book(&b.vocabulary, &b.all), b.all.sections());
        for ((f, _), p) in b.files.iter().zip(&b.read) {
            for block in p.document.blocks.iter().filter(|x| printed(&x.body)) {
                if let Some(v) = crate::translate::words_of(&block.body, "")?
                    && let Some(r) = crate::thing::no_chapter(&x, &v, &sections)
                {
                    return Err(format!("{f}:{} {}: {}: {}", block.line, r.code, block.id, r.why));
                }
            }
        }
    }
    crate::desk::names(&b)?;
    Ok(b)
}

/// Each value of a series that a text says is a number it cites, from where the value is read: `{harbor.population.2022}`.
fn points(all: &mut Document, files: &[(String, String)], packages: &crate::pack::Packages) {
    let mut v = all.vocabulary();
    if v.series.is_empty() {
        return;
    }
    v.packages = packages.clone();
    let part = |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    let (own, mut found) = (all.entries(), IndexMap::new());
    for id in files.iter().flat_map(|(_, t)| t.split(part)).map(|w| w.trim_end_matches('.')) {
        if !found.contains_key(id)
            && !own.contains_key(id)
            && let Some(e) = psefo_core::series::entry(&v, id)
        {
            found.insert(id.to_owned(), e);
        }
    }
    all.blocks.extend(found.into_iter().map(|(id, e)| crate::model::Block {
        id,
        body: Body::Entry(e),
        comments: vec![],
        line: 0,
        written: None,
        entities: IndexMap::new(),
        inside: IndexMap::new(),
    }))
}
/// The claims that put side by side two values of a series from two sources, which may not count the same. A note says why they do.
fn two_sources(b: &Book) -> Vec<String> {
    let of = |(id, e): (String, Entry)| {
        let all = psefo_core::series::read(&b.vocabulary, e.claim.as_ref()?);
        let [(a, x), (c, y)] = all[..] else { return None };
        let (x, y) = (x.source.as_ref()?, y.source.as_ref()?);
        (x != y && e.notes.is_empty()).then(|| {
            format!("{id} compares {a} ({x}) with {c} ({y}): two sources may not count the same. Say why they do in a note")
        })
    };
    b.all.entries().into_iter().filter_map(of).collect()
}

/// A book that says what it contains contains all that is written, once, and speaks every language from the title of a part
/// down to its texts.
fn whole(all: &Document, packages: &crate::pack::Packages) -> Result<(), String> {
    let (contents, parts, sections, psefos) = (all.contents(), all.parts(), all.sections(), all.psefos());
    for (id, part) in &parts {
        if let Some(name) = part.contains.iter().find(|s| !sections.contains_key(s.as_str())) {
            return Err(format!("part {id} contains \"{name}\" and there is no section \"{name}\""));
        }
    }
    for (id, p) in &psefos {
        let titles = p.figures.iter().flat_map(|f| [&f.titles, &f.note]).chain(p.tables.iter().flat_map(Table::sentences));
        for r in p.texts.values().chain(titles.chain([&p.titles]).flat_map(Names::values)).flat_map(|t| parse::references(t)) {
            let there = psefos.get(r.psefo.as_str()).map_or(0, |x| if r.table { x.tables.len() } else { x.figures.len() });
            if r.at == 0 || r.at > there {
                return Err(format!(
                    "E303: psefo {id} sends its reader to {{{r}}}, and psefo \"{}\" has {there} of them",
                    r.psefo
                ));
            }
            if r.table && psefos.get(r.psefo.as_str()).is_some_and(|x| x.tables[r.at - 1].lookup.is_some()) {
                return Err(format!("E303: psefo {id} sends its reader to {{{r}}}, and a lookup has no number in a book"));
            }
        }
    }
    let of_sections = sections.values().flat_map(|s| s.titles.values().chain(s.question.values()));
    let of_front = all.front().map(|f| f.said()).unwrap_or_default().into_iter().flat_map(|(_, n)| n.values());
    if let Some(r) =
        of_sections.chain(parts.values().flat_map(|p| p.titles.values())).chain(of_front).find_map(|t| parse::references(t).pop())
    {
        return Err(format!(
            "E303: {{{r}}} is said in the words of a section, a part or the book: only a psefo sends its reader to a table"
        ));
    }
    let (entries, mut vocabulary) = (all.entries(), all.vocabulary());
    vocabulary.packages = packages.clone();
    let unknown = |id: &String| !entries.contains_key(id) && !crate::thing::mentions(&vocabulary, id);
    for (sid, s) in &sections {
        if let Some(id) = s.question.values().flat_map(|w| parse::statements(w)).find(unknown) {
            return Err(format!(
                "E203: the question of section {sid} says {{{id}}}, and there is no statement \"{id}\"{}",
                crate::pack::offer(&id, &vocabulary).unwrap_or_default()
            ));
        }
    }
    if let Some(front) = all.front().filter(|f| !f.is_empty()) {
        for (what, words) in front.said() {
            if let Some(id) = words.values().flat_map(|w| parse::statements(w)).find(unknown) {
                return Err(format!(
                    "E203: the {what} of the book says {{{id}}}, and there is no statement \"{id}\"{}",
                    crate::pack::offer(&id, &vocabulary).unwrap_or_default()
                ));
            }
        }
        if let Some(l) = psefos.values().flat_map(|p| languages(p)).find(|l| !front.title.contains_key(*l)) {
            return Err(format!("E301: the title of the book is missing in \"{l}\", which its texts speak"));
        }
    }
    let titles = sections.iter().map(|(id, s)| (format!("the title of section {id}"), &s.titles));
    for (what, words) in titles.chain(parts.iter().map(|(id, p)| (format!("the title of part {id}"), &p.titles))) {
        for (language, text) in words {
            if let Some(r) = crate::thing::problem(&vocabulary, text, language, |id| entries.contains_key(id)) {
                return Err(format!("{}: {what}, in {language}: {}", r.code, r.why));
            }
        }
    }
    let shop =
        all.front().map(Front::said).unwrap_or_default().into_iter().map(|(what, n)| (format!("the {what} of the book"), n));
    let questions = sections.iter().map(|(id, s)| (format!("the question of section {id}"), &s.question));
    for (what, words) in shop.chain(questions) {
        for (language, text) in words {
            if let Some(r) = crate::slot::problem(text, language, &vocabulary, |id| entries.get(id)) {
                return Err(format!("{}: {what}, in {language}: {}", r.code, r.why));
            }
        }
    }
    // Validate video and scene structure (`E610`, `E602`, `E303`, `E203`).
    let videos = all.videos();
    let scenes = all.scenes();
    let datasets = all.datasets();
    for (sid, s) in &scenes {
        let refs = s
            .value
            .iter()
            .chain(&s.comparison)
            .chain(&s.delta)
            .chain(&s.before)
            .chain(&s.after)
            .chain(&s.change)
            .chain(&s.part)
            .chain(&s.whole)
            .chain(s.verdict.iter().map(|v| &v.of))
            .chain(s.verdict.iter().flat_map(|v| &v.delta))
            .chain(s.trace_steps.iter().flat_map(|st| &st.from));
        for id in refs {
            if !entries.contains_key(id) {
                return Err(format!("E303: scene {sid} references unknown statement \"{id}\""));
            }
        }
        for st in &s.trace_steps {
            if let Some(ds) = &st.from_dataset
                && !datasets.contains_key(ds.as_str())
            {
                return Err(format!("E203: scene {sid} trace step references unknown dataset \"{ds}\""));
            }
        }
        for text in
            s.captions
                .values()
                .chain(s.kicker.values())
                .chain(s.title.values())
                .chain(s.lead.values())
                .chain(s.note.values())
                .chain(s.highlight.values())
                .chain(s.label.values())
                .chain(s.comparison_text.values())
                .chain(s.comparison_label.values())
                .chain(s.example.values())
                .chain(s.before_label.values())
                .chain(s.after_label.values())
                .chain(s.part_name.values())
                .chain(s.rest_name.values())
                .chain(s.header.values())
                .chain(s.question.values())
                .chain(s.closing_cta.values())
                .chain(s.prompt.values())
                .chain(s.signature.values())
                .chain(s.windows.iter().flat_map(Names::values))
                .chain(s.callouts.iter().flat_map(|c| c.text.values()))
                .chain(s.marks.iter().flat_map(|m| m.label.values()))
                .chain(s.trace_steps.iter().flat_map(|st| st.label.values().chain(st.text.values()).chain(st.note.values())))
                .chain(s.promise.iter().flat_map(|p| p.norm.values().chain(p.text.values()).chain(p.scope.values())))
                .chain(s.verdict.iter().flat_map(|v| v.statement.values().chain(v.detail.values()).chain(v.rule.values())))
                .chain(s.limits.iter().flat_map(|l| {
                    l.badge.values().chain(l.items.iter().flat_map(|it| it.claim.values().chain(it.reason.values())))
                }))
                .chain(s.cta.iter().flat_map(|c| {
                    c.book_title
                        .values()
                        .chain(c.book_subtitle.values())
                        .chain(c.offer.values())
                        .chain(c.button.values())
                        .chain(c.hint.values())
                }))
        {
            if let Some(id) = parse::statements(text).into_iter().find(unknown) {
                return Err(format!(
                    "E303: scene {sid} says {{{id}}}, and there is no statement \"{id}\"{}",
                    crate::pack::offer(&id, &vocabulary).unwrap_or_default()
                ));
            }
        }
    }
    if !videos.is_empty() {
        let mut all_placed: Vec<&str> = vec![];
        for (vid, v) in &videos {
            for name in &v.contains {
                if !scenes.contains_key(name.as_str()) {
                    return Err(format!("E610: video {vid} contains \"{name}\" and there is no scene \"{name}\""));
                }
                if v.contains.iter().filter(|x| *x == name).count() > 1 {
                    return Err(format!("E610: scene \"{name}\" appears twice in video {vid}"));
                }
                if scenes[name.as_str()].cta.as_ref().is_some_and(|c| c.from_book) && v.book.is_none() && all.front().is_none() {
                    return Err(format!("E610: scene \"{name}\" uses `from_book`, but video {vid} declares no `book` reference"));
                }
                all_placed.push(name.as_str());
            }
        }
        for sid in scenes.keys() {
            if !all_placed.contains(sid) {
                return Err(format!("E610: scene \"{sid}\" is not included in any video `contains`"));
            }
        }
        for (what, ids) in
            [("video", videos.keys().copied().collect::<Vec<_>>()), ("scene", scenes.keys().copied().collect::<Vec<_>>())]
        {
            let mut slugs: HashMap<String, &str> = HashMap::new();
            for id in ids {
                let slug = id.replace('_', "-");
                if let Some(prev) = slugs.insert(slug.clone(), id) {
                    return Err(format!("E602: {what} \"{id}\" collides with \"{prev}\" as compiled id \"{slug}\""));
                }
            }
        }
    }
    if contents.is_empty() {
        return Ok(());
    }
    let mut placed: Vec<&str> = vec![];
    for name in contents {
        match parts.get(name.as_str()) {
            Some(part) => placed.extend(part.contains.iter().map(String::as_str)),
            None if sections.contains_key(name.as_str()) => placed.push(name),
            None => return Err(format!("the book contains \"{name}\" and there is no part or section \"{name}\"")),
        }
    }
    let printed: Vec<&str> = placed.iter().flat_map(|s| sections[s].contains.iter().map(String::as_str)).collect();
    let named: Vec<&str> = contents.iter().map(String::as_str).filter(|n| parts.contains_key(n)).collect();
    for (what, inside, written) in [
        ("part", &named, parts.keys().collect::<Vec<_>>()),
        ("section", &placed, sections.keys().collect()),
        ("psefo", &printed, psefos.keys().collect()),
    ] {
        for id in written {
            match inside.iter().filter(|x| *x == id).count() {
                0 => return Err(format!("{what} {id} is not in the book: nothing it contains reaches it")),
                1 => {}
                _ => return Err(format!("{what} {id} is twice in the book")),
            }
        }
    }
    // Any section placed directly in `book contains` (outside a `part`) must declare a non-chapter role.
    for name in contents {
        if let Some(section) = sections.get(name.as_str())
            && section.role.is_none()
        {
            return Err(format!(
                "E601: section {name} is in book contains outside a part without a role (use `as presentation`, `as method`, `as appendix`, or place it in a part)"
            ));
        }
    }
    // Check compiled slug collisions (`_` -> `-`) across parts, sections and psefos.
    for (what, ids) in [
        ("part", parts.keys().copied().collect::<Vec<_>>()),
        ("section", sections.keys().copied().collect::<Vec<_>>()),
        ("psefo", psefos.keys().copied().collect::<Vec<_>>()),
    ] {
        let mut slugs: HashMap<String, &str> = HashMap::new();
        for id in ids {
            let slug = id.replace('_', "-");
            if let Some(prev) = slugs.insert(slug.clone(), id) {
                return Err(format!("E602: {what} \"{id}\" collides with \"{prev}\" as compiled id \"{slug}\""));
            }
        }
    }
    // Tables and figures only receive chapter numbers when their psefo belongs to a chapter inside a part.
    let chapter_psefos: std::collections::HashSet<&str> = contents
        .iter()
        .filter_map(|name| parts.get(name.as_str()))
        .flat_map(|part| part.contains.iter())
        .filter_map(|sec| sections.get(sec.as_str()))
        .flat_map(|sec| sec.contains.iter().map(String::as_str))
        .collect();
    for (id, p) in &psefos {
        let titles = p.figures.iter().flat_map(|f| [&f.titles, &f.note]).chain(p.tables.iter().flat_map(Table::sentences));
        for r in p.texts.values().chain(titles.chain([&p.titles]).flat_map(Names::values)).flat_map(|t| parse::references(t)) {
            if !chapter_psefos.contains(r.psefo.as_str()) {
                return Err(format!(
                    "E306: psefo {id} sends its reader to {{{r}}}, and psefo \"{}\" is outside chapters so it has no chapter number",
                    r.psefo
                ));
            }
        }
    }
    let speaks = |section: &str| -> indexmap::IndexSet<&String> {
        sections[section].contains.iter().filter_map(|p| psefos.get(p.as_str())).flat_map(|p| languages(p)).collect()
    };
    let of_sections = sections.iter().map(|(id, s)| (format!("section {id}"), &s.titles, speaks(id)));
    let titles = of_sections.chain(
        parts.iter().map(|(id, p)| (format!("part {id}"), &p.titles, p.contains.iter().flat_map(|s| speaks(s)).collect())),
    );
    for (what, words, spoken) in titles {
        if let Some(l) = spoken.into_iter().find(|l| !words.contains_key(*l)) {
            return Err(format!("E301: the title of {what} is missing in \"{l}\", which its texts speak"));
        }
    }
    Ok(())
}

/// Puts the keys the engine recorded where the text has names.
fn resolve(v: &mut Value, entities: &IndexMap<String, Filter>) {
    if let (Some(Value::String(name)), Some(Value::String(universe))) = (v.get("name"), v.get("in")) {
        if let Some(key) = entities.get(universe).and_then(|names| names.get(name)) {
            *v = key.clone()
        }
        return;
    }
    match v {
        Value::Object(o) => o.values_mut().for_each(|x| resolve(x, entities)),
        Value::Array(a) => a.iter_mut().for_each(|x| resolve(x, entities)),
        _ => {}
    }
}

fn queried(b: &Book, e: &Entry) -> String {
    prints::queried(e, e.prelude.as_ref().and_then(|p| b.all.preludes().get(p.as_str()).copied()))
}

/// A scene in the tree, with its auto-credited public source and claim/gap lists.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneNode {
    #[serde(flatten)]
    pub scene: Scene,
    pub claims: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub source: Names,
}
fn scene_use(b: &Book, s: &Scene) -> Use {
    let mut all = Use::default();
    for f in &s.figures {
        let u = Use::of_figure(f);
        all.measures.extend(u.measures);
        all.universes.extend(u.universes);
    }
    let entries = b.all.entries();
    let referenced = s
        .entries
        .keys()
        .chain(&s.value)
        .chain(&s.comparison)
        .chain(&s.delta)
        .chain(&s.before)
        .chain(&s.after)
        .chain(&s.change)
        .chain(&s.part)
        .chain(&s.whole)
        .chain(s.verdict.iter().map(|v| &v.of));
    for id in referenced {
        if let Some(claim) = entries.get(id).and_then(|e| e.claim.as_ref()) {
            let u = Use::of(claim, &b.vocabulary.terms);
            all.measures.extend(u.measures);
            all.universes.extend(u.universes);
        }
    }
    if let Some(u) = &s.entity_in {
        all.universes.insert(u.clone());
    }
    all
}
impl SceneNode {
    fn of(b: &Book, s: &Scene) -> Self {
        let source = credit(b, scene_use(b, s), s.captions.keys()).unwrap_or_default();
        SceneNode {
            scene: s.clone(),
            claims: s.entries.keys().cloned().collect(),
            gaps: s.entries.iter().filter(|(_, e)| e.kind == Kind::Gap).map(|(k, _)| k.clone()).collect(),
            source,
        }
    }
}
/// A psefo in the tree: its texts as written, the figures/tables/panels/editorial blocks/dossiers it shows, and the names of its claims, which are in `numbers`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Prose {
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    pub claims: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Credited<Figure>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Credited<Table>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Credited<Panel>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promises: Vec<Promise>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verdicts: Vec<EditorialVerdict>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limits>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dossiers: Vec<Credited<Dossier>>,
    pub texts: IndexMap<String, String>,
}
/// A figure or a table with its public source in each language, from the datasets it reads.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Credited<T> {
    #[serde(flatten)]
    pub shown: T,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub source: Names,
}
/// The name of some rows that are a series: each has its source.
fn of_series(data: &str) -> bool {
    matches!(crate::catalogue::read(data), Some((crate::catalogue::Of::Series(_), _)))
}
/// The public source of some datasets in each language; the first of them that has none.
fn credit<'a>(b: &'a Book, read: Use, languages: impl Iterator<Item = &'a String>) -> Result<Names, String> {
    let datasets = b.all.datasets();
    let mut sources: Vec<&PublicSource> = vec![];
    let mut of_points: Vec<&str> = vec![];
    for name in prints::tables_of(&b.vocabulary, read) {
        if let Some((crate::catalogue::Of::Series(s), _)) = crate::catalogue::read(&name) {
            let all = b.vocabulary.series.get(&s).map(|s| s.sources()).unwrap_or_default();
            of_points.extend(all.into_iter().filter(|x| !of_points.contains(x)).collect::<Vec<_>>());
            continue;
        }
        let Some(d) = datasets.get(name.as_str()) else { continue };
        if d.public.is_empty() {
            return Err(name);
        }
        for s in &d.public {
            if !sources.contains(&s) {
                sources.push(s)
            }
        }
    }
    if sources.is_empty() && of_points.is_empty() {
        return Ok(Names::new());
    }
    Ok(languages
        .filter_map(|l| {
            let mut all = sources.iter().map(|s| crate::language::cited(s, l)).collect::<Option<Vec<_>>>()?;
            all.extend(of_points.iter().map(|s| s.to_string()));
            Some((l.clone(), all.join("; ")))
        })
        .collect())
}
/// What the claims a panel shows (or cites in its note) read.
fn of_panel(b: &Book, p: &Passage, panel: &Panel) -> Use {
    let note_ids: Vec<String> = panel.note.values().flat_map(|t| parse::statements(t)).collect();
    let all_ids = panel.shows.keys().map(String::as_str).chain(note_ids.iter().map(String::as_str));
    let mut out = Use::default();
    let entries = b.all.entries();
    for id in all_ids {
        let Some(c) = p.entries.get(id).or_else(|| entries.get(id)).and_then(|e| e.claim.as_ref()) else { continue };
        let u = Use::of(c, &b.vocabulary.terms);
        out.measures.extend(u.measures);
        out.universes.extend(u.universes);
        out.terms.extend(u.terms);
    }
    out
}
/// What a table reads: its rows, or the claims of its written rows.
fn of_table(b: &Book, p: &Passage, t: &Table) -> Use {
    let Some(w) = &t.written else { return Use::of_table(t, &b.vocabulary.terms) };
    let mut ids = vec![];
    for c in w.rows.iter().flat_map(|r| &r.cells) {
        match c {
            WrittenCell::Claim(id) => ids.push(id.clone()),
            WrittenCell::Said(n) => ids.extend(n.values().flat_map(|t| parse::statements(t))),
        }
    }
    of_claims(b, p, ids.iter())
}
fn of_claims<'a>(b: &Book, p: &Passage, ids: impl Iterator<Item = &'a String>) -> Use {
    let mut all = Use::default();
    for claim in ids.filter_map(|id| p.entries.get(id)?.claim.as_ref()) {
        let u = Use::of(claim, &b.vocabulary.terms);
        all.measures.extend(u.measures);
        all.universes.extend(u.universes);
    }
    all
}
/// The languages a psefo speaks: those of its texts, or of what it shows when it has no text.
fn languages(p: &Passage) -> indexmap::IndexSet<&String> {
    if p.texts.is_empty() {
        let titles = p.tables.iter().map(|t| &t.titles).chain(p.figures.iter().map(|f| &f.titles));
        titles
            .chain(p.panels.iter().map(|x| &x.titles))
            .chain(p.promises.iter().map(|x| &x.norm))
            .chain(p.verdicts.iter().map(|x| &x.statement))
            .chain(p.limits.iter().map(|x| &x.titles))
            .chain(p.dossiers.iter().map(|x| &x.titles))
            .flat_map(Names::keys)
            .collect()
    } else {
        p.texts.keys().collect()
    }
}
/// What the reader of a figure would see raw: the name of a measure or of a column, a unit, a word of the data.
fn raw(b: &Book, f: &Figure, spoken: &indexmap::IndexSet<&String>, rows: &dyn Rows) -> Vec<String> {
    let mut out = vec![];
    if spoken.is_empty() {
        return out;
    }
    let missing = |n: &Names| spoken.iter().find(|l| !n.contains_key(**l)).map(|l| l.to_string());
    let columns: Vec<&String> = std::iter::once(&f.by).chain(&f.over).collect();
    let mut said = indexmap::IndexSet::new();
    for s in f.scalars() {
        let Some(m) = b.vocabulary.measures.get(&s.measure) else { continue };
        if let Some(l) = missing(&m.name) {
            out.push(format!("measure \"{}\" has no name in \"{l}\"", s.measure))
        }
        if let Some(l) = missing(&m.unit_names).filter(|_| m.unit != "%") {
            out.push(format!("unit \"{}\" of \"{}\" has no words in \"{l}\"", m.unit, s.measure))
        }
        // names of places are the same in every language: only a figure that says some words of the data says them all
        if !f.says.is_empty() && !m.data.is_empty() {
            for r in rows.rows(&m.data).iter().filter(|r| matches(r, m.only.as_ref()) && matches(r, s.only.as_ref())) {
                said.extend(columns.iter().filter_map(|c| r.get(*c)?.as_str()).filter(|w| !f.says.contains_key(*w)))
            }
        }
    }
    out.extend(columns.iter().filter(|c| !f.words.contains_key(**c)).map(|c| format!("column \"{c}\" has no words")));
    out.extend(said.iter().map(|w| format!("\"{w}\" is not said in the other languages")));
    out
}
/// What each figure, table, panel and dossier of a psefo reads, and how it is called.
fn shown<'a>(b: &'a Book, id: &'a str, p: &'a Passage) -> impl Iterator<Item = (String, Use)> + 'a {
    let figures = p.figures.iter().enumerate().map(move |(i, f)| (format!("figure {} of psefo {id}", i + 1), Use::of_figure(f)));
    let panels = p.panels.iter().enumerate().map(move |(i, x)| (format!("panel {} of psefo {id}", i + 1), of_panel(b, p, x)));
    let tables = p.tables.iter().enumerate();
    let dossiers = p
        .dossiers
        .iter()
        .enumerate()
        .map(move |(i, d)| (format!("dossier {} of psefo {id}", i + 1), Use::of_dossier(d, &b.vocabulary.terms)));
    figures
        .chain(tables.map(move |(i, t)| (format!("table {} of psefo {id}", i + 1), of_table(b, p, t))))
        .chain(panels)
        .chain(dossiers)
}
impl Prose {
    fn of(b: &Book, p: &Passage) -> Self {
        let source = |read: Use| credit(b, read, languages(p).into_iter()).unwrap_or_default();
        Prose {
            titles: p.titles.clone(),
            claims: p.entries.keys().cloned().collect(),
            gaps: p.entries.iter().filter(|(_, e)| e.kind == Kind::Gap).map(|(k, _)| k.clone()).collect(),
            figures: p.figures.iter().map(|f| Credited { source: source(Use::of_figure(f)), shown: f.clone() }).collect(),
            tables: p.tables.iter().map(|t| Credited { source: source(of_table(b, p, t)), shown: t.clone() }).collect(),
            panels: p.panels.iter().map(|x| Credited { source: source(of_panel(b, p, x)), shown: x.clone() }).collect(),
            promises: p.promises.clone(),
            verdicts: p.verdicts.clone(),
            limits: p.limits.clone(),
            dossiers: p
                .dossiers
                .iter()
                .map(|d| Credited { source: source(Use::of_dossier(d, &b.vocabulary.terms)), shown: d.clone() })
                .collect(),
            texts: p.texts.clone(),
        }
    }
}

/// The claims of a block, itself or the ones inside a psefo or a scene: the id, the print as written, and the entities named.
fn claims_of(x: &Block) -> impl Iterator<Item = (&String, &String, &IndexMap<String, Filter>)> {
    let own = x.written.as_ref().map(|w| (&x.id, w, &x.entities));
    own.into_iter().chain(x.inside.iter().map(|(id, (w, named))| (id, w, named)))
}

/// A text says a thing or a chapter by its name, or binds words to a claim, and does not only print claims.
fn names_things(b: &Book) -> bool {
    !b.vocabulary.things.is_empty()
        || !b.vocabulary.rules.is_empty()
        || b.files.iter().any(|(_, t)| t.contains("{chapter ") || crate::bound::any(t))
}
/// The document with the words of its things and the numbers of its chapters in the place of their slots, as the tree has
/// them: for who prints the book from the document.
pub fn words(b: &Book) -> Result<Document, String> {
    let mut all = b.all.clone();
    if !names_things(b) {
        return Ok(all);
    }
    let (x, entries) = (crate::thing::Index::of_book(&b.vocabulary, &b.all), b.all.entries());
    let original = b.all.original().unwrap_or_default();
    for block in &mut all.blocks {
        if printed(&block.body)
            && let Some(mut v) = crate::translate::words_of(&block.body, original)?
        {
            crate::thing::words_of_tree(&x, &mut v, &|id| entries.contains_key(id));
            crate::translate::put_words(&mut block.body, v)?
        }
    }
    Ok(all)
}
/// A reader of the book reads its words.
fn printed(body: &Body) -> bool {
    matches!(body, Body::Book { .. } | Body::Part(_) | Body::Section(_) | Body::Psefo(_) | Body::Video(_) | Body::Scene(_))
}
/// What the other books of the shelf say against the things that are one of them: no book with that name, or another volume.
pub fn shelf(b: &Book, others: &[Document]) -> Vec<String> {
    let named = |name: &str| others.iter().find(|d| d.blocks.iter().any(|x| x.id == name && matches!(x.body, Body::Book { .. })));
    let mut out = vec![];
    for (id, t) in &b.vocabulary.things {
        let Some(name) = &t.book else { continue };
        let Some(other) = named(name) else {
            out.push(format!("E203: thing {id} is the book {name}, and the shelf has no such book"));
            continue;
        };
        let (front, own) = (other.front(), t.is.trim_start_matches('0'));
        if let Some(n) = front.and_then(|f| f.volume).filter(|n| n.to_string() != own) {
            let series = front.and_then(|f| f.series.values().next()).map(|s| format!(" of \"{s}\"")).unwrap_or_default();
            out.push(format!("E210: thing {id} says \"{}\", and the book {name} is volume {n}{series}", t.is))
        }
    }
    out
}

/// Whether what a book cites from another one is still what the other proves: the claim is there, its recorded answer is true,
/// and it says the same. `other`: a book of the shelf by its name.
pub fn lent<B: std::borrow::Borrow<Book>>(
    b: &Book,
    mut other: impl FnMut(&str) -> Result<Option<B>, String>,
) -> Result<Vec<String>, String> {
    let (mut read, mut out): (HashMap<String, Option<B>>, _) = (HashMap::new(), vec![]);
    for (id, e) in b.all.entries() {
        let Some(p) = &e.proved_in else { continue };
        if !read.contains_key(&p.book) {
            read.insert(p.book.clone(), other(&p.book)?);
        }
        let Some(from) = read[&p.book].as_ref().map(|b| b.borrow()) else {
            out.push(format!("E203: {id} is proved in the book {}, and the shelf has no such book", p.book));
            continue;
        };
        let (entries, what) = (from.all.entries(), format!("claim {} of the book {}", p.claim, p.book));
        let Some(c) = entries.get(&p.claim).filter(|c| c.claim.is_some()) else {
            let near = parse::nearest(&p.claim, entries.iter().filter(|(_, c)| c.claim.is_some()).map(|(id, _)| id.as_str()));
            out.push(format!("E203: {id} is proved in {what}, and there is no such claim{}", parse::hint(near)));
            continue;
        };
        // the tree holds an answer to the claim and the rows it was given for, and calls an older one stale
        let fresh = tree(from)?["numbers"][&p.claim]["record"] == "recorded";
        let answer = from.all.records().get(p.claim.as_str()).filter(|_| fresh).map(|r| r.verdict == Verdict::True);
        if answer != Some(true) {
            let why = if answer.is_none() { "has no answer recorded for what it says now" } else { "is not true" };
            out.push(format!("E210: {id} is proved in {what}, which {why}"));
            continue;
        }
        let same = match (e.exact_rat(), c.exact_rat()) {
            (Some(own), Some(x)) => own == x || e.decimals.is_some_and(|d| x.round(d) == own),
            (None, None) => {
                e.value.is_none()
                    || e.value == c.value
                    || crate::slot::print(c, "", "en").ok() == crate::slot::print(&e, "", "en").ok()
            }
            _ => e.value.is_none(),
        };
        if !same {
            let said = |e: &Entry| crate::slot::print(e, "", "en").unwrap_or_else(|_| "no value".into());
            out.push(format!("E210: {id} says {}, and {what} proves {}", said(&e), said(c)))
        }
    }
    Ok(out)
}

/// The tree a reader gets: every entry with its recorded answer. A claim changed after its record is stale and has none.
pub fn tree(b: &Book) -> Result<Value, String> {
    let records = b.all.records();
    let original = b.all.original();
    if original.is_none() && records.values().any(|r| !r.signatures.is_empty()) {
        return Err("there are signatures and no language they answer for: write book NAME written_in pt".into());
    }
    let entries = b.all.entries();
    let written = b.all.written();
    let datasets = b.all.datasets();
    let sha = |t: &str| datasets.get(t).and_then(|d| d.print());
    // rows frozen again since the answer: it was about other data
    let other_data = |r: &Record, tables: &[String]| matches!((r.prints.get("data"), prints::data(tables, sha)), (Some(was), Some(is)) if *was != is);
    let mut numbers = serde_json::to_value(b.all.entries()).unwrap_or_default();
    for (id, e) in numbers.as_object_mut().into_iter().flatten() {
        if let (Some(r), Some(query)) = (records.get(id.as_str()), &entries[id].query) {
            let stale = r.prints.get("written") != Some(&queried(b, &entries[id]))
                || other_data(r, &prints::tables_of_query(query, datasets.keys().copied()));
            e["record"] = if stale { "stale" } else { "recorded" }.into();
            if !stale {
                e["check"] = json!({ "by": r.engine, "at": r.at, "value": r.result.as_ref().map_or(e["value"].clone(), |x| serde_json::from_str(x).unwrap_or_else(|_| x.as_str().into())), "ok": r.verdict == Verdict::True });
                if let Some(n) = &r.note {
                    e["check"]["note"] = n.as_str().into()
                }
                if let Some(d) = &r.database {
                    e["check"]["database"] = d.as_str().into()
                }
            }
            continue;
        }
        let Some(claim) = &entries[id].claim else { continue };
        // what is computed of a series is read where its values are
        let read = psefo_core::series::read(&b.vocabulary, claim);
        if let (None, [(_, one), rest @ ..]) = (&entries[id].origin.source, &read[..]) {
            if rest.iter().all(|(_, o)| o == one) {
                for (key, x) in [("source", &one.source), ("link", &one.link), ("accessed", &one.accessed)] {
                    if let Some(x) = x {
                        e[key] = json!(x)
                    }
                }
            } else {
                let all: indexmap::IndexSet<&str> = read.iter().filter_map(|(_, o)| o.source.as_deref()).collect();
                e["source"] = all.into_iter().collect::<Vec<_>>().join("; ").into()
            }
        }
        let now = |k: &str| match k {
            "written" => written.get(id.as_str()).map(|w| w.to_string()),
            "measures" => Some(prints::measures(&b.vocabulary, claim)),
            _ => None,
        };
        let state = match records.get(id.as_str()) {
            None => "new",
            Some(r)
                if ["written", "measures"].iter().any(|k| r.prints.get(*k) != now(k).as_ref())
                    || other_data(r, &prints::tables(&b.vocabulary, claim)) =>
            {
                "stale"
            }
            Some(_) => "recorded",
        };
        e["record"] = state.into();
        if let (Some(r), "recorded") = (records.get(id.as_str()), state) {
            resolve(&mut e["claim"], &r.entities);
            e["evaluation"] = json!({ "verdict": r.verdict, "result": r.result });
            e["signatures"] = json!(r.signatures);
            if let Some(s) = original.and_then(|l| r.signatures.get(l)) {
                e["check"] = json!({ "by": s.by, "at": s.at, "value": e.get("value"), "ok": r.verdict == Verdict::True })
            }
        }
    }
    let v = &b.vocabulary;
    let mut tree = json!({ "version": "psefo/1", "original": original, "databases": b.all.databases(), "datasets": b.all.datasets(), "preludes": b.all.preludes(), "periods": v.periods, "universes": v.universes, "measures": v.measures, "terms": v.terms, "numbers": numbers });
    if !b.all.sources().is_empty() {
        tree["sources"] = json!(b.all.sources())
    }
    // a set of claims without prose keeps the tree it had
    let (sections, psefos) = (b.all.sections(), b.all.psefos());
    if let Some(front) = b.all.front().filter(|f| !f.is_empty()) {
        tree["front"] = json!(front)
    }
    if !v.named.is_empty() {
        tree["named"] = json!(v.named)
    }
    let things = crate::thing::Index::of_book(v, &b.all);
    if !v.kinds.is_empty() {
        tree["kinds"] = json!(v.kinds)
    }
    if !v.relations.is_empty() {
        tree["relations"] = json!(v.relations)
    }
    if !v.pronunciations.is_empty() {
        tree["pronunciations"] = json!(v.pronunciations)
    }
    if !v.rules.is_empty() {
        tree["rules"] = json!(v.rules)
    }
    if !v.series.is_empty() {
        tree["series"] = json!(v.series)
    }
    if !v.things.is_empty() {
        tree["things"] = json!(crate::thing::resolved(&things))
    }
    let packages = crate::pack::prints(&b.all);
    if !packages.is_empty() {
        tree["packages"] = json!(packages)
    }
    if !b.all.contents().is_empty() {
        tree["contents"] = json!(b.all.contents())
    }
    if !b.all.parts().is_empty() {
        tree["parts"] = json!(b.all.parts())
    }
    if !sections.is_empty() {
        tree["sections"] = json!(sections)
    }
    if !psefos.is_empty() {
        tree["psefos"] =
            psefos.iter().map(|(id, p)| (id.to_string(), json!(Prose::of(b, p)))).collect::<serde_json::Map<_, _>>().into()
    }
    for (id, d) in b.all.desk() {
        tree["desk"][d.kind][id] = json!(d.lines)
    }
    let (videos, scenes) = (b.all.videos(), b.all.scenes());
    if !videos.is_empty() {
        tree["videos"] = json!(videos);
    }
    if !scenes.is_empty() {
        tree["scenes"] =
            scenes.iter().map(|(id, s)| (id.to_string(), json!(SceneNode::of(b, s)))).collect::<serde_json::Map<_, _>>().into();
    }
    if names_things(b) {
        for part in ["front", "parts", "sections", "psefos", "videos", "scenes"] {
            if let Some(said) = tree.get_mut(part) {
                crate::thing::words_of_tree(&things, said, &|id| entries.contains_key(id))
            }
        }
    }
    Ok(tree)
}

/// Who wrote a claim, who checked it and what the desk keeps are for the people who make the book, not for its readers.
pub fn published(mut tree: Value) -> Value {
    if let Some(t) = tree.as_object_mut() {
        t.shift_remove("desk");
        t.shift_remove("pronunciations");
    }
    for e in tree["numbers"].as_object_mut().into_iter().flat_map(|n| n.values_mut()).filter_map(Value::as_object_mut) {
        e.shift_remove("by");
        e.shift_remove("issue");
        e.shift_remove("ranAt");
        if let Some(Value::Object(c)) = e.get_mut("check") {
            c.shift_remove("by");
            c.shift_remove("note");
        }
        for s in e
            .get_mut("signatures")
            .and_then(Value::as_object_mut)
            .into_iter()
            .flat_map(|s| s.values_mut())
            .filter_map(Value::as_object_mut)
        {
            s.shift_remove("by");
        }
    }
    tree
}

/// What was rounded before it was frozen and is not declared: refused where a claim compares it, else only said.
pub fn rounding(b: &Book, folder: &dyn Frozen) -> Result<Vec<String>, String> {
    let folder = &b.catalogue.over(folder);
    let (refused, said): (Vec<_>, Vec<_>) =
        crate::rounding::undeclared(&b.vocabulary, &b.all.entries(), &b.all.datasets(), folder)
            .into_iter()
            .partition(|u| u.refused());
    if refused.is_empty() {
        Ok(said.iter().map(ToString::to_string).collect())
    } else {
        Err(refused.iter().map(|u| format!("E213 {u}")).collect::<Vec<_>>().join("\n"))
    }
}

/// The print of a table: of its rows when the dataset gives it, so a file and a source answer the same; else of its file.
pub fn table_sha(b: &Book, rows: &dyn Frozen, table: &str) -> Option<String> {
    let rows = &b.catalogue.over(rows);
    match b.all.datasets().get(table) {
        Some(d) if d.rows_sha256.is_some() => Some(prints::rows(rows.rows(table))),
        _ => rows.sha(table),
    }
}
/// What must be brought from outside the files: each dataset with a source, where its rows are and the query that makes them.
pub fn sources(b: &Book) -> Result<Value, String> {
    let all = b.all.sources();
    let mut out = serde_json::Map::new();
    for (id, d) in b.all.datasets() {
        let Some(name) = &d.from else {
            // no `source` block says where to read it again: what the text has of where it came from
            let kept = d.storage.as_deref().unwrap_or("jsonl");
            let mut said = json!({ "kept": kept, "rows": d.rows, "database": d.database, "sql": d.sql });
            if let Some(script) = &d.made_by {
                said["madeBy"] = json!(script)
            }
            if !d.reads.is_empty() {
                said["reads"] = json!(d.reads)
            }
            if let Some(reach) = &d.reach {
                said["reach"] = json!(reach)
            }
            out.insert(id.to_owned(), said);
            continue;
        };
        let query = if d.sql.is_some() { Some(sql(b, id, false, &[])?) } else { None };
        out.insert(id.to_owned(), json!({ "from": name, "source": all.get(name.as_str()), "rows": d.rows, "sql": query }));
    }
    Ok(Value::Object(out))
}
/// Verify that the rows are the frozen ones: the `sha256` of every declared `dataset` (`E402`), then the totals somebody
/// else published for it (`E404`). A wrong total refuses the whole book: what is counted wrong in one table may have been
/// divided into another.
pub fn verify_datasets(b: &Book, rows: &dyn Frozen) -> Result<(), String> {
    let rows = &b.catalogue.over(rows);
    for (id, d) in b.all.datasets() {
        if let (Some(actual), Some(declared)) = (rows.sha(id), &d.sha256)
            && actual != *declared
        {
            return Err(format!(
                "E402: the rows of \"{id}\" are not the frozen ones: dataset sha256 mismatch (declared {declared}, got {actual})"
            ));
        }
        if let Some(declared) = &d.rows_sha256 {
            let actual = prints::rows(rows.rows(id));
            if actual != *declared {
                return Err(format!(
                    "E402: the rows of \"{id}\" are not the frozen ones: rows_sha256 mismatch (declared {declared}, got {actual})"
                ));
            }
        }
    }
    let wrong: Vec<String> = controls(b, rows).filter_map(Result::err).chain(keys(b, rows)).collect();
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
}
/// The keys that are not what their universe says (`E406`).
fn keys<'a>(b: &'a Book, rows: &'a dyn Frozen) -> impl Iterator<Item = String> + 'a {
    let v = &b.vocabulary;
    v.universes.iter().filter_map(move |(id, u)| crate::typed::wrong(v, id, u, rows))
}
/// Each control of each dataset: why the rows are refused, or what to say of rows inside a tolerance.
fn controls<'a>(b: &'a Book, rows: &'a dyn Frozen) -> impl Iterator<Item = Result<Option<String>, String>> + 'a {
    b.all.datasets().into_iter().flat_map(move |(id, d)| d.controls.iter().map(move |c| controlled(id, c, rows.rows(id))))
}
/// A cell without a value says nothing; one that is not a number is refused.
fn controlled(id: &str, c: &Control, rows: &[Row]) -> Result<Option<String>, String> {
    let only = c.only.as_ref().map(|f| format!(" for {}", crate::format::filter(f))).unwrap_or_default();
    let per = if let Published::Every { per, .. } = &c.states { per.as_ref() } else { None };
    let of = format!("{}{}{only} in \"{id}\"", c.column, per.map(|p| format!(" / {p}")).unwrap_or_default());
    let source = c.origin.source.as_deref().unwrap_or_default();
    let read: Vec<(usize, &Row)> = rows.iter().enumerate().filter(|(_, r)| matches(r, c.only.as_ref())).collect();
    if read.is_empty() {
        return Err(format!("E404: {of} cannot be controlled: no row to read"));
    }
    let number = |r: &Row, column: &str| {
        let v = r.get(column).filter(|v| !v.is_null());
        v.map(|v| exact(v).ok_or_else(|| format!("E404: {of} cannot be controlled: {v} is not a number"))).transpose()
    };
    let mut values = vec![];
    for (i, r) in read {
        let Some(x) = number(r, &c.column)? else { continue };
        let Some(per) = per else {
            values.push((i, r, x));
            continue;
        };
        let Some(y) = number(r, per)? else { continue };
        match x.div(&y) {
            Some(q) => values.push((i, r, q)),
            // nothing for nobody says nothing; something for nobody is wrong
            None if x.is_zero() => {}
            None => {
                return Err(format!("E404: {of} cannot be controlled: row {} has {} for 0 of {per}", i + 1, x.format_short(15)));
            }
        }
    }
    if values.is_empty() {
        return Err(format!("E404: {of} cannot be controlled: no number in that column"));
    }
    let shown = |x: &Rat| x.format_short(15);
    match &c.states {
        Published::Total { is, within } => {
            let total = values.iter().fold(Rat::zero(), |t, (_, _, x)| t.add(x));
            let published = Rat::from_f64(is.0).unwrap_or_else(Rat::zero);
            let difference = total.sub(&published);
            if difference.is_zero() {
                return Ok(None);
            }
            let side = if difference.is_neg() { "less" } else { "more" };
            let what =
                format!("the total of {of} is {} and {source} says {is}: {} {side}", shown(&total), shown(&difference.abs()));
            let Some(t) = within else { return Err(format!("E404: {what}")) };
            let value = Rat::from_f64(t.value.0).unwrap_or_else(Rat::zero);
            let share = || published.abs().mul(&value).div(&Rat::from_u64(100)).unwrap_or_else(Rat::zero);
            let may = if t.percent { share() } else { value.clone() };
            let declared = format!("the {}{} declared", t.value, if t.percent { "%" } else { "" });
            if difference.abs() > may {
                Err(format!("E404: {what}, outside {declared}"))
            } else {
                Ok(Some(format!("{what}, inside {declared} because {}", t.because)))
            }
        }
        Published::Every { every, .. } => {
            let inside = |x: &Rat| {
                every.given().all(|(sign, o)| {
                    let Operand::Number(n) = o else { return false };
                    Rat::from_f64(n.0).is_some_and(|n| match sign {
                        Sign::Gt => *x > n,
                        Sign::Gte => *x >= n,
                        Sign::Lt => *x < n,
                        Sign::Lte => *x <= n,
                        Sign::Equals => *x == n,
                    })
                })
            };
            let mut outside = values.iter().filter(|(_, _, x)| !inside(x));
            let Some((i, row, x)) = outside.next() else { return Ok(None) };
            let limits = every.given().map(|(s, o)| match o {
                Operand::Number(n) => format!("{} {n}", s.mark()),
                _ => s.mark().to_owned(),
            });
            let limits = limits.collect::<Vec<_>>().join(" and ");
            let first = row.iter().next().map(|(k, v)| format!(" ({k} {v})")).unwrap_or_default();
            Err(format!(
                "E404: {} row(s) of {of} are not {limits}, as {source} says; the first is row {}{first}: {}",
                outside.count() + 1,
                i + 1,
                shown(x)
            ))
        }
    }
}

/// The rows of the tables of each psefo, in the order they are written, read from the frozen rows.
pub fn tables(b: &Book, rows: &dyn Frozen) -> Result<IndexMap<String, Vec<Vec<TableRow>>>, String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    let mut out = IndexMap::new();
    for (id, p) in b.all.psefos().into_iter().filter(|(_, p)| !p.tables.is_empty()) {
        let read = p
            .tables
            .iter()
            .enumerate()
            .map(|(i, t)| {
                Shows::new(&evaluator).read_table(t).map_err(|why| format!("E403: table {} of psefo {id}: {why}", i + 1))
            })
            .collect::<Result<_, _>>()?;
        out.insert(id.to_owned(), read);
    }
    Ok(out)
}

/// The points of the figures of each psefo, in the order they are written, read from the frozen rows.
pub fn figures(b: &Book, rows: &dyn Frozen) -> Result<IndexMap<String, Vec<Vec<Point>>>, String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    let mut out = IndexMap::new();
    for (id, p) in b.all.psefos().into_iter().filter(|(_, p)| !p.figures.is_empty()) {
        let read = p.figures.iter().enumerate().map(|(i, f)| {
            let what = format!("figure {} of psefo {id}", i + 1);
            let pts = Shows::new(&evaluator).read_figure(f).map_err(|why| format!("E403: {what}: {why}"))?;
            validate_figure_points(f, &pts, &what)?;
            Ok(pts)
        });
        out.insert(id.to_owned(), read.collect::<Result<_, String>>()?);
    }
    for (id, s) in b.all.scenes().into_iter().filter(|(_, s)| !s.figures.is_empty()) {
        let read = s.figures.iter().enumerate().map(|(i, f)| {
            let what = format!("figure {} of scene {id}", i + 1);
            let pts = Shows::new(&evaluator).read_figure(f).map_err(|why| format!("E403: {what}: {why}"))?;
            validate_figure_points(f, &pts, &what)?;
            Ok(pts)
        });
        out.insert(id.to_owned(), read.collect::<Result<_, String>>()?);
    }
    Ok(out)
}

/// The entity profiles of the dossiers of each psefo, in the order they are written, read from the frozen rows.
pub fn dossiers(b: &Book, rows: &dyn Frozen) -> Result<IndexMap<String, Vec<Vec<DossierItem>>>, String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    let mut out = IndexMap::new();
    for (id, p) in b.all.psefos().into_iter().filter(|(_, p)| !p.dossiers.is_empty()) {
        let read = p.dossiers.iter().enumerate().map(|(i, d)| {
            let what = format!("dossier {} of psefo {id}", i + 1);
            let items = Shows::new(&evaluator).read_dossier(d).map_err(|why| format!("E403: {what}: {why}"))?;
            for item in &items {
                for (fi, (f, pts)) in d.figures.iter().zip(&item.figures).enumerate() {
                    validate_figure_points(f, pts, &format!("figure {} of {what} ({})", fi + 1, item.key))?;
                }
            }
            Ok(items)
        });
        out.insert(id.to_owned(), read.collect::<Result<_, String>>()?);
    }
    Ok(out)
}

/// Verify visual and geographic invariants of a figure's evaluated points (`E604`, `E606`).
fn validate_figure_points(f: &Figure, points: &[Point], what: &str) -> Result<(), String> {
    if f.drawn.as_ref().is_some_and(Drawn::non_negative) {
        for p in points {
            if let Cell::Number(s) = &p.value
                && s.parse::<f64>().is_ok_and(|x| x < 0.0)
            {
                return Err(format!("E604: {what}: negative value {s} at \"{}\" is invalid for a non-negative chart form", p.by));
            }
        }
    }
    if matches!(f.drawn, Some(Drawn::Line | Drawn::Area | Drawn::Slope)) {
        let axis = if f.drawn == Some(Drawn::Slope) { f.over.as_deref().unwrap_or(&f.by) } else { &f.by };
        for p in points {
            let coord = if f.drawn == Some(Drawn::Slope) { p.over.as_deref().unwrap_or(&p.by) } else { p.by.as_str() };
            if !coord.parse::<f64>().is_ok_and(f64::is_finite) {
                return Err(format!("E604: {what}: axis \"{axis}\" has non-numeric value \"{coord}\""));
            }
        }
    }
    if f.drawn == Some(Drawn::Box) && !points.iter().any(|p| matches!(p.value, Cell::Box(_))) {
        return Err(format!("E604: {what}: box plot has no group with numeric rows"));
    }
    if let Some(map_name) = f.drawn.as_ref().and_then(Drawn::map_name) {
        match map_name {
            "br-uf" => {
                if let Some(bad) = points.iter().find(|p| p.by.len() != 2 || !p.by.bytes().all(|b| b.is_ascii_uppercase())) {
                    return Err(format!("E606: {what}: map \"br-uf\" expects 2-letter UF codes, got \"{}\"", bad.by));
                }
            }
            "br-municipality" => {
                if let Some(bad) = points.iter().find(|p| p.by.len() != 7 || !p.by.bytes().all(|b| b.is_ascii_digit())) {
                    return Err(format!("E606: {what}: map \"br-municipality\" expects 7-digit IBGE codes, got \"{}\"", bad.by));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The figures that cannot be drawn, whole or in part; visual/map invariant errors (`E604`/`E606`) fail the check.
fn open_figures(b: &Book, rows: &dyn Frozen) -> Result<Vec<String>, String> {
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    let mut out = vec![];
    for (id, p) in b.all.psefos() {
        for (i, f) in p.figures.iter().enumerate() {
            let what = format!("figure {} of psefo {id}", i + 1);
            let points = match Shows::new(&evaluator).read_figure(f) {
                Ok(points) => points,
                Err(why) => {
                    out.push(format!("{what} cannot be drawn: {why}"));
                    continue;
                }
            };
            validate_figure_points(f, &points, &what)?;
            let mut open = points.iter().filter_map(|x| if let Cell::Missing(why) = &x.value { Some((x, why)) } else { None });
            if let Some((x, why)) = open.next() {
                let first = std::iter::once(&x.by).chain(&x.over).map(String::as_str).collect::<Vec<_>>().join(", ");
                out.push(format!("{what}: {} point(s) without a value; the first is of {first}: {why}", open.count() + 1))
            }
        }
    }
    for (id, s) in b.all.scenes() {
        for (i, f) in s.figures.iter().enumerate() {
            let what = format!("figure {} of scene {id}", i + 1);
            let points = match Shows::new(&evaluator).read_figure(f) {
                Ok(points) => points,
                Err(why) => {
                    out.push(format!("{what} cannot be drawn: {why}"));
                    continue;
                }
            };
            validate_figure_points(f, &points, &what)?;
            let mut open = points.iter().filter_map(|x| if let Cell::Missing(why) = &x.value { Some((x, why)) } else { None });
            if let Some((x, why)) = open.next() {
                let first = std::iter::once(&x.by).chain(&x.over).map(String::as_str).collect::<Vec<_>>().join(", ");
                out.push(format!("{what}: {} point(s) without a value; the first is of {first}: {why}", open.count() + 1))
            }
        }
    }
    Ok(out)
}

/// What a query reads: the names after `from`, `join` and the commas of a `from`, without its own `with` names. None
/// when a source is not a plain name, as a function that reads a file.
pub(crate) fn reads(sql: &str) -> Option<Vec<String>> {
    let words = sql_words(sql);
    let is = |i: usize, word: &str| words.get(i).is_some_and(|w| w.eq_ignore_ascii_case(word));
    let name = |i: usize| words.get(i).map(|w| w.trim_start_matches('"'));
    let with: Vec<_> = (0..words.len()).filter(|i| is(i + 1, "as") && is(i + 2, "(")).filter_map(name).collect();
    let mut out = vec![];
    let mut next: Vec<usize> = (0..words.len()).filter(|i| is(*i, "from") || is(*i, "join")).map(|i| i + 1).collect();
    while let Some(i) = next.pop() {
        if is(i, "(") || is(i, "lateral") || is(i, "unnest") {
            continue;
        }
        let read = name(i)?;
        if is(i + 1, "(") || is(i, "'") {
            return None;
        }
        if is(i + 1, ".") {
            out.push(format!("{read}."));
        } else if !with.contains(&read) {
            out.push(read.to_owned());
        }
        // `from a, b`, `from a x, b`, `from a as x, b`
        let after = (i + 1..=i + 3)
            .find(|k| !words.get(*k).is_some_and(|w| w.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '"')));
        next.extend(after.filter(|k| is(*k, ",")).map(|k| k + 1));
    }
    Some(out)
}
/// The words and the marks of a query, without its comments. A quoted name begins with `"`; a text between `'` is only `'`.
fn sql_words(sql: &str) -> Vec<String> {
    let mut words: Vec<String> = vec![];
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '-' if chars.peek() == Some(&'-') => while chars.next().is_some_and(|c| c != '\n') {},
            '/' if chars.peek() == Some(&'*') => {
                let mut last = ' ';
                for c in chars.by_ref().skip(1) {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            '\'' => {
                // BigQuery writes a mark inside a text as `\'`. In other databases `'\'` is a whole text, as after `escape`
                if chars.peek() == Some(&'\\') && chars.clone().nth(1) == Some('\'') && chars.clone().nth(2) != Some('\'') {
                    chars.next();
                }
                while let Some(c) = chars.next().filter(|c| *c != '\'') {
                    if c == '\\' {
                        chars.next();
                    }
                }
                words.push("'".into());
            }
            '"' | '`' => words.push(format!("\"{}", chars.by_ref().take_while(|x| *x != c).collect::<String>())),
            c if c.is_alphanumeric() || c == '_' => {
                let mut word = c.to_string();
                while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_') {
                    word.push(c);
                }
                words.push(word);
            }
            c if c.is_whitespace() => {}
            c => words.push(c.into()),
        }
    }
    words
}
/// The datasets whose query reads only themselves: `select * from loans` as the query of `loans` says nothing of where
/// the rows came from, and nobody can run it again.
fn own_queries(b: &Book) -> Option<String> {
    let own = |id: &str, sql: &str| reads(sql).is_some_and(|r| !r.is_empty() && r.iter().all(|x| x == id));
    let found: Vec<_> = b.all.datasets().into_iter().filter(|(id, d)| d.sql.as_deref().is_some_and(|s| own(id, s))).collect();
    let names: Vec<_> = found.iter().take(5).map(|(id, _)| format!("\"{id}\"")).collect();
    let more = if found.len() > names.len() { ", …" } else { "" };
    (!found.is_empty()).then(|| {
        format!(
            "{} dataset(s) whose query reads only the dataset itself, so nothing says where the rows came from: {}{more}",
            found.len(),
            names.join(", ")
        )
    })
}

/// The datasets whose query keeps the first rows of an order that does not decide between two equal ones: another run may give
/// other rows. A name decides, and so does a number that no measure reads, as a year, when no two rows have the same.
fn ties(b: &Book, rows: &dyn Frozen) -> Vec<String> {
    let mut out = vec![];
    for (id, d) in b.all.datasets() {
        let Some((n, order)) = d.sql.as_deref().and_then(first_rows) else { continue };
        let rows = rows.rows(id);
        let Some(first) = rows.first().filter(|_| rows.len() as u64 >= n) else { continue };
        let mut names = vec![];
        let mut unknown = false;
        for by in &order {
            match by {
                // without the print of the rows only the columns a claim needs may have been read, and a place says nothing
                SortedBy::Place(i) => match first.keys().nth(i.saturating_sub(1)).filter(|_| d.rows_sha256.is_some()) {
                    Some(k) => names.push(k),
                    None => unknown = true,
                },
                SortedBy::Name(x) => match first.keys().find(|k| k.eq_ignore_ascii_case(x)) {
                    Some(k) => names.push(k),
                    None => unknown = true,
                },
                SortedBy::Computed => {}
            }
        }
        let amount = |column: &str| {
            b.vocabulary.measures.values().filter(|m| m.data == id).any(|m| {
                let ratio = m.ratio.iter().flat_map(|(x, y)| x.list().iter().chain(y.list()));
                m.column.iter().chain(&m.sum).chain(&m.distinct).chain(ratio).any(|c| c == column)
            })
        };
        let decides = |k: &&String| rows.iter().all(|r| r.get(*k).is_none_or(|v| v.is_string() || v.is_null())) || !amount(k);
        let keys: Vec<&String> = names.into_iter().filter(decides).collect();
        let mut seen = std::collections::HashSet::new();
        let apart = !keys.is_empty() && rows.iter().all(|r| seen.insert(keys.iter().map(|k| r.get(*k)).collect::<Vec<_>>()));
        if !unknown && !apart {
            let why = if order.is_empty() { "in no order" } else { "of an order that two rows may share" };
            out.push(format!(
                "dataset \"{id}\" keeps the first {n} rows {why}: another run may give others. End its `order by` with a key"
            ))
        }
    }
    out
}
enum SortedBy {
    Name(String),
    Place(usize),
    Computed,
}
/// The `limit` of the whole query and what it is ordered by; none when it has no limit.
fn first_rows(sql: &str) -> Option<(u64, Vec<SortedBy>)> {
    let words = sql_words(sql);
    let mut depth = 0;
    // only what is outside every parenthesis is of the whole query
    let outside: Vec<&str> = words
        .iter()
        .filter_map(|w| match w.as_str() {
            "(" => {
                depth += 1;
                (depth == 1).then_some("(")
            }
            ")" => {
                depth -= 1;
                None
            }
            w => (depth == 0).then_some(w),
        })
        .collect();
    let is = |i: usize, word: &str| outside.get(i).is_some_and(|w| w.eq_ignore_ascii_case(word));
    let limit = (0..outside.len()).rev().find(|i| is(*i, "limit"))?;
    let n = outside.get(limit + 1)?.parse().ok()?;
    let Some(by) = (0..limit).rev().find(|i| is(*i, "order") && is(i + 1, "by")) else { return Some((n, vec![])) };
    let order = outside[by + 2..limit].split(|w| *w == ",").map(|e| {
        let direction = |w: &&&str| !["asc", "desc", "nulls", "first", "last"].iter().any(|x| w.eq_ignore_ascii_case(x));
        match e.iter().filter(direction).copied().collect::<Vec<_>>()[..] {
            [x] if x.parse::<usize>().is_ok() => SortedBy::Place(x.parse().unwrap_or_default()),
            [x] | [_, ".", x] => SortedBy::Name(x.trim_start_matches('"').to_owned()),
            _ => SortedBy::Computed,
        }
    });
    Some((n, order.collect()))
}

/// The strong words of the texts and the titles that no statement of their sentence is behind.
fn strong_words(b: &Book) -> Vec<Warning> {
    let mut out = vec![];
    let mut sizes: IndexMap<_, (Vec<String>, String, String)> = IndexMap::new();
    let mut read = |what: String, language: &str, words: &str, entries: &IndexMap<String, Entry>| {
        let behind = |sentence: &str| -> Vec<&Entry> {
            let spans = sentence.split('{').skip(1).filter_map(|x| x.split('}').next());
            let spans = spans.map(|x| crate::bound::bound(x).map_or(x, |(id, _)| id));
            let ids = spans.flat_map(|x| x.trim_start_matches('=').split_whitespace());
            ids.filter_map(|id| entries.get(id)).filter(|e| !matches!(e.kind, Kind::Unchecked | Kind::Gap)).collect()
        };
        let mut nth = HashMap::new();
        for (size, sentence) in crate::strong::sizes(words, language) {
            if crate::size::proved(&size, &behind(sentence), &b.vocabulary) {
                continue;
            }
            let n = nth.entry((size.value, size.side)).and_modify(|n| *n += 1).or_insert(0);
            // a translation says what its original says: one warning, with every language it is in
            let at = (what.clone(), size.value, size.side, *n);
            sizes.entry(at).or_insert_with(|| (vec![], size.said(), sentence.to_owned())).0.push(language.to_owned())
        }
        for s in crate::strong::find(words, language) {
            let mut behind = behind(s.sentence).into_iter().peekable();
            let why = if behind.peek().is_none() {
                "has no statement in its sentence"
            } else if s.every_step && !behind.any(every_step) {
                "says every step, and no statement of its sentence compares each one with the previous"
            } else {
                continue;
            };
            out.push(Warning::new("word", format!("strong word in {what}, in {language}: \"{}\" {why}: {}", s.word, s.sentence)))
        }
    };
    let none = IndexMap::new();
    let entries = b.all.entries();
    for (what, names) in b.all.front().map(Front::said).unwrap_or_default() {
        names.iter().for_each(|(l, w)| read(format!("the {what} of the book"), l, w, &entries))
    }
    for (id, p) in b.all.parts() {
        p.titles.iter().for_each(|(l, w)| read(format!("the title of part {id}"), l, w, &none))
    }
    for (id, s) in b.all.sections() {
        s.titles.iter().for_each(|(l, w)| read(format!("the title of section {id}"), l, w, &none))
    }
    for (id, p) in b.all.psefos() {
        p.titles.iter().for_each(|(l, w)| read(format!("the title of psefo {id}"), l, w, &p.entries));
        let titles = p.figures.iter().flat_map(|f| [("a figure", &f.titles), ("a figure", &f.note)]);
        let titles = titles
            .chain(p.tables.iter().flat_map(|t| t.sentences().map(|n| ("a table", n))))
            .chain(p.panels.iter().map(|x| ("a panel", &x.titles)))
            .chain(p.verdicts.iter().flat_map(|v| [("a verdict", &v.statement), ("a verdict", &v.detail)]))
            .chain(p.limits.iter().map(|l| ("limits", &l.titles)))
            .chain(p.dossiers.iter().flat_map(|d| [("a dossier", &d.titles), ("a dossier", &d.note)]));
        for (what, words) in titles {
            words.iter().for_each(|(l, w)| read(format!("{what} of psefo {id}"), l, w, &p.entries))
        }
        p.texts.iter().for_each(|(l, w)| read(format!("psefo {id}"), l, w, &p.entries))
    }
    out.extend(sizes.into_iter().map(|((what, ..), (languages, said, sentence))| {
        let languages = languages.join(", ");
        let why = format!("\"{said}\" is a size no statement of its sentence has: {sentence}");
        Warning::new("size", format!("size in {what}, in {languages}: {why}"))
    }));
    out
}
/// Whether a claim compares each point of a series with the one before it.
fn every_step(e: &Entry) -> bool {
    fn has(c: &Condition) -> bool {
        match c {
            Condition::Previous { .. } => true,
            Condition::Not { not } => has(not),
            Condition::And { and } => and.iter().any(has),
            Condition::Or { or } => or.iter().any(has),
            _ => false,
        }
    }
    e.claim.as_ref().is_some_and(|c| c.conditions().iter().any(has))
}

/// The columns where the reader loses values that the data have, each told once.
fn lost<'a>(what: &str, rows: impl Iterator<Item = (&'a String, &'a Vec<Cell>)>) -> Vec<String> {
    let mut by: IndexMap<usize, (usize, String, String)> = IndexMap::new();
    for (name, cells) in rows {
        for (n, why) in cells.iter().enumerate().filter_map(|(n, c)| Some((n, c.lost()?))) {
            by.entry(n).or_insert_with(|| (0, name.clone(), why.to_owned())).0 += 1
        }
    }
    let fix = "Write in the column the decimals it was frozen with, or \"words\" for a text";
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|(n, _)| *n);
    by.into_iter()
        .map(|(n, (cells, name, why))| {
            format!("{what}: {cells} cell(s) of column {} print empty and the data have a value; the first is of {name}: {why}. {fix}", n + 1)
        })
        .collect()
}
/// "49,13": a number as one language writes it, and the book speaks several.
fn cited_as_words(b: &Book) -> impl Iterator<Item = String> + '_ {
    let amount = |s: &str| {
        s.split_once(',').is_some_and(|(whole, part)| {
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|x| x.is_ascii_digit());
            digits(part) && digits(&whole.trim_start_matches(['-', '−']).replace('.', ""))
        })
    };
    b.all.psefos().into_iter().filter(|(_, p)| p.texts.len() > 1).filter_map(move |(id, p)| {
        let mut all = p.entries.iter().filter_map(|(n, e)| {
            let said = e.value.as_ref().and_then(Value::as_str).filter(|s| e.kind == Kind::Cited && amount(s))?;
            Some((n, said.to_owned()))
        });
        let (first, said) = all.next()?;
        let more = all.count();
        Some(format!("{} number(s) of psefo {id} are cited as words, and every language prints them alike; the first is {first}, \"{said}\". Write a number: no quotes, and a point before the decimals", more + 1))
    })
}

/// The verdict of every claim, in the order of the files.
/// The answers of the questions (`ask`), each a claim proved over the frozen rows.
pub fn ask(b: &Book, rows: &dyn Frozen) -> Result<IndexMap<String, crate::ask::Answer>, String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    Ok(crate::ask::answers(&b.all, &b.vocabulary, rows))
}
/// A book that stays open: its data are verified once, and what is made of them for one question is there for the next. Many threads
/// may ask at the same time.
pub struct Open<R> {
    book: Book,
    rows: R,
    ready: crate::rows::Ready,
}
/// The rows of a book that is open, with the tables of things and with what was made of both.
struct Kept<'a, R>(&'a Open<R>);
impl<R: Frozen> Rows for Kept<'_, R> {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.book.catalogue.own(data).unwrap_or_else(|| self.0.rows.rows(data))
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.0.rows.document(id)
    }
    fn has_things(&self) -> bool {
        true
    }
    fn ready(&self) -> Option<&crate::rows::Ready> {
        Some(&self.0.ready)
    }
}
impl<R: Frozen> Open<R> {
    /// Refused when the rows are not the frozen ones, as in `ask`.
    pub fn new(book: Book, rows: R) -> Result<Self, String> {
        verify_datasets(&book, &rows)?;
        Ok(Self { book, rows, ready: crate::rows::Ready::default() })
    }
    pub fn book(&self) -> &Book {
        &self.book
    }
    /// The answers of the questions of a text that has nothing else: what it may ask about is what the book defines.
    pub fn ask(&self, text: &str) -> Result<IndexMap<String, crate::ask::Answer>, String> {
        let (v, rows) = (&self.book.vocabulary, Kept(self));
        let read = crate::parse::parse(text, v, Some(&rows));
        if let Some(p) = read.problems.first() {
            return Err(format!("{}:{} {}: {}", p.line, p.column, p.code, p.message));
        }
        if let Some(b) = read.document.blocks.iter().find(|b| !matches!(b.body, Body::Ask(_))) {
            return Err(format!("{}:1 E003: a question to an open book is an ask, and no other block", b.line));
        }
        Ok(crate::ask::answers(&read.document, v, &rows))
    }
}
pub fn check(b: &Book, rows: &dyn Frozen) -> Result<(IndexMap<String, Evaluation>, Vec<String>), String> {
    checked(b, rows).map(|(answers, warnings)| (answers, warnings.into_iter().map(|w| w.text).collect()))
}
/// The same, with the kind of each warning.
pub fn checked(b: &Book, rows: &dyn Frozen) -> Result<(IndexMap<String, Evaluation>, Vec<Warning>), String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    let of = |kind| move |text| Warning::new(kind, text);
    let mut warnings: Vec<Warning> = rounding(b, rows)?.into_iter().map(of("rounded")).collect();
    warnings.extend(controls(b, rows).filter_map(Result::ok).flatten().map(of("control")));
    warnings.extend(strong_words(b));
    warnings.extend(own_queries(b).map(of("query")));
    warnings.extend(two_sources(b).into_iter().map(of("series")));
    warnings.extend(ties(b, rows).into_iter().map(of("tie")));
    warnings.extend(crate::desk::warned(b));
    warnings.extend(crate::pack::unused(b).into_iter().map(of("import")));
    warnings.extend(crate::thing::deprecated(b).into_iter().map(of("deprecated")));
    for (id, p) in b.all.psefos() {
        for (i, f) in p.figures.iter().enumerate() {
            let why = raw(b, f, &languages(p), rows);
            let what = format!("figure {} of psefo {id}", i + 1);
            warnings.extend(why.into_iter().map(|w| Warning::new("raw", format!("{what} shows its reader a raw word: {w}"))))
        }
        for (what, read) in shown(b, id, p) {
            if let Err(name) = credit(b, read, languages(p).into_iter()) {
                let why = format!("{what} has no source for its reader: dataset \"{name}\" has no public source");
                warnings.push(Warning::new("source", why))
            }
        }
    }
    warnings.extend(open_figures(b, rows)?.into_iter().map(of("figure")));
    warnings.extend(cited_as_words(b).map(of("cited")));
    for (id, list) in tables(b, rows)? {
        for (i, t) in list.iter().enumerate() {
            let what = format!("table {} of psefo {id}", i + 1);
            warnings.extend(lost(&what, t.iter().map(|r| (&r.name, &r.cells))).into_iter().map(of("lost")));
            let open: Vec<_> =
                t.iter().flat_map(|r| r.cells.iter().map(move |c| (r, c))).filter(|(_, c)| c.lost().is_none()).collect();
            let mut open = open.into_iter().filter_map(|(r, c)| if let Cell::Missing(why) = c { Some((r, why)) } else { None });
            if let Some((r, why)) = open.next() {
                let more = open.count();
                warnings.push(Warning::new(
                    "table",
                    format!(
                        "table {} of psefo {id}: {} cell(s) without a value; the first is of {}: {why}",
                        i + 1,
                        more + 1,
                        r.name
                    ),
                ))
            }
        }
    }
    for (id, list) in dossiers(b, rows)? {
        for (i, d) in list.iter().enumerate() {
            let what = format!("dossier {} of psefo {id}", i + 1);
            warnings.extend(lost(&what, d.iter().map(|r| (&r.name, &r.fields))).into_iter().map(of("lost")));
            let open: Vec<_> =
                d.iter().flat_map(|r| r.fields.iter().map(move |c| (r, c))).filter(|(_, c)| c.lost().is_none()).collect();
            let mut open = open.into_iter().filter_map(|(r, c)| if let Cell::Missing(why) = c { Some((r, why)) } else { None });
            if let Some((r, why)) = open.next() {
                let more = open.count();
                warnings.push(Warning::new(
                    "table",
                    format!(
                        "dossier {} of psefo {id}: {} field(s) without a value; the first is of {}: {why}",
                        i + 1,
                        more + 1,
                        r.name
                    ),
                ))
            }
        }
    }
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, rows);
    let answers: IndexMap<String, Evaluation> =
        entries.iter().filter(|(_, e)| e.claim.is_some()).map(|(id, e)| (id.clone(), evaluator.evaluate(e))).collect();
    warnings.extend(crate::reason::fallen(&entries, &answers).into_iter().map(of("premise")));
    // Cross-check every editorial `verdict` block against the evaluated verdict of its backing statement (`E607`).
    for (pid, p) in b.all.psefos() {
        for (i, v) in p.verdicts.iter().enumerate() {
            let Some(entry) = entries.get(&v.of) else { continue };
            let is_absence = matches!(entry.claim, Some(Claim::Absence { .. }));
            let actual = answers.get(&v.of).map(|a| a.verdict);
            let matches_state = match (v.state, actual, is_absence) {
                (VerdictState::Proved, Some(Verdict::True), _) => true,
                (VerdictState::Refuted, Some(Verdict::False), _) => true,
                (VerdictState::Pending, Some(Verdict::Unproven), _) => true,
                (VerdictState::Pending, None, _) if matches!(entry.kind, Kind::Unchecked | Kind::Gap) => true,
                (VerdictState::NotDisclosed, Some(Verdict::True), true) => true,
                _ => false,
            };
            if !matches_state {
                let got = actual.map_or("not evaluated".to_owned(), |x| format!("{x:?}").to_lowercase());
                return Err(format!(
                    "E607: verdict {} of psefo {pid} declares state \"{}\" for \"{}\", but the engine evaluated \"{got}\"",
                    i + 1,
                    v.state.word(),
                    v.of
                ));
            }
        }
    }
    // Cross-check video scene semantic invariants (`E611`): verdict consistency, method `0 <= part <= whole`, and city entity existence.
    for (sid, s) in b.all.scenes() {
        if let Some(v) = &s.verdict
            && let Some(entry) = entries.get(&v.of)
        {
            let is_absence = matches!(entry.claim, Some(Claim::Absence { .. }));
            let actual = answers.get(&v.of).map(|a| a.verdict);
            let matches_state = match (v.state, actual, is_absence) {
                (VerdictState::Proved, Some(Verdict::True), _) => true,
                (VerdictState::Refuted, Some(Verdict::False), _) => true,
                (VerdictState::Pending, Some(Verdict::Unproven), _) => true,
                (VerdictState::Pending, None, _) if matches!(entry.kind, Kind::Unchecked | Kind::Gap) => true,
                (VerdictState::NotDisclosed, Some(Verdict::True), true) => true,
                _ => false,
            };
            if !matches_state {
                let got = actual.map_or("not evaluated".to_owned(), |x| format!("{x:?}").to_lowercase());
                return Err(format!(
                    "E611: verdict of scene {sid} declares state \"{}\" for \"{}\", but the engine evaluated \"{got}\"",
                    v.state.word(),
                    v.of
                ));
            }
        }
        if let Some(part_id) = &s.part
            && !s.whole.is_empty()
        {
            let num_of = |id: &str| -> Option<Rat> {
                if let Some(ev) = answers.get(id)
                    && let Some(r) = Rat::parse_decimal(ev.result.trim())
                {
                    return Some(r);
                }
                entries.get(id).and_then(|e| e.value.as_ref()).and_then(exact)
            };
            if let Some(part_val) = num_of(part_id) {
                let whole_vals: Option<Vec<Rat>> = s.whole.iter().map(|id| num_of(id)).collect();
                if let Some(ws) = whole_vals {
                    let sum = ws.into_iter().fold(Rat::zero(), |acc, x| acc.add(&x));
                    if part_val.is_neg() || part_val > sum {
                        return Err(format!(
                            "E611: method scene {sid} has part \"{part_id}\" ({}) outside [0, {}]",
                            part_val.format_short(6),
                            sum.format_short(6)
                        ));
                    }
                }
            }
        }
        if let (Some(key), Some(uname)) = (&s.entity_key, &s.entity_in)
            && let Some(u) = b.vocabulary.universes.get(uname)
        {
            let found = rows.rows(&u.data).iter().filter(|r| matches(r, u.only.as_ref())).any(|r| {
                r.get(&u.key).is_some_and(|v| {
                    v.as_str() == Some(key.as_str())
                        || v.as_i64().is_some_and(|n| key.parse::<i64>().ok() == Some(n))
                        || v.as_u64().is_some_and(|n| key.parse::<u64>().ok() == Some(n))
                })
            });
            if !found {
                return Err(format!("E611: city scene {sid} references key \"{key}\" which is not in universe \"{uname}\""));
            }
        }
    }
    Ok((answers, warnings))
}

/// Evaluate every claim in a book into `Snapshot`s with canonical prints (`claim`, `measures`, `data`).
fn snapshots(b: &Book, rows: &dyn Frozen) -> IndexMap<String, crate::recheck::Snapshot> {
    let rows = &b.catalogue.over(rows);
    let entries = b.all.entries();
    let ev = Evaluator::new(&b.vocabulary, &entries, rows);
    let mut out = IndexMap::new();
    for (id, e) in &entries {
        let Some(claim) = &e.claim else { continue };
        let eval = ev.evaluate(e);
        let mut pr = Names::new();
        pr.insert("claim".into(), prints::claim(e));
        pr.insert("measures".into(), prints::measures(&b.vocabulary, claim));
        if let Some(d) = prints::claim_data(&b.vocabulary, claim, |t| table_sha(b, rows, t), |d| rows.doc_sha(d)) {
            pr.insert("data".into(), d);
        }
        out.insert(id.clone(), crate::recheck::Snapshot::from_eval(&eval, ENGINE, eval.result.clone(), pr));
    }
    out
}

/// Level-3 causal recheck comparing archived `record` blocks against fresh verdicts (enforcing strict `E402` dataset sha256).
pub fn recheck(b: &Book, rows: &dyn Frozen) -> Result<IndexMap<String, crate::recheck::RecheckResult>, String> {
    let rows = &b.catalogue.over(rows);
    verify_datasets(b, rows)?;
    let records = b.all.records();
    let fresh = snapshots(b, rows);
    let mut all_ids: indexmap::IndexSet<String> = fresh.keys().cloned().collect();
    all_ids.extend(records.keys().map(|k| (*k).to_owned()));
    let mut report = IndexMap::new();
    for id in all_ids {
        let was = records.get(id.as_str()).map(|r| crate::recheck::Snapshot::from_record(r));
        let now_snap = fresh.get(&id);
        if was.is_some() || now_snap.is_some() {
            report.insert(id, crate::recheck::compare(was.as_ref(), now_snap, None));
        }
    }
    Ok(report)
}

/// Structured edition-to-edition diff between two snapshots (`old_book`/`old_rows` vs `new_book`/`new_rows`).
///
/// When `old_rows` is `Some`, claims in `old_book` are evaluated directly against `old_rows` (no embedded `record`
/// blocks required). When `old_rows` is `None`, archived `record` blocks from `old_book` are used as the baseline.
pub fn recheck_diff(
    old_book: &Book,
    old_rows: Option<&dyn Frozen>,
    new_book: &Book,
    new_rows: &dyn Frozen,
) -> Result<IndexMap<String, crate::recheck::RecheckResult>, String> {
    if let Some(r) = old_rows {
        verify_datasets(old_book, r)?;
    }
    verify_datasets(new_book, new_rows)?;
    let old_snaps: IndexMap<String, crate::recheck::Snapshot> = match old_rows {
        Some(r) => snapshots(old_book, r),
        None => {
            old_book.all.records().into_iter().map(|(id, r)| (id.to_owned(), crate::recheck::Snapshot::from_record(r))).collect()
        }
    };
    let new_snaps = snapshots(new_book, new_rows);
    let mut all_ids: indexmap::IndexSet<String> = old_snaps.keys().cloned().collect();
    all_ids.extend(new_snaps.keys().cloned());
    let mut report = IndexMap::new();
    for id in all_ids {
        let was = old_snaps.get(&id);
        let now_snap = new_snaps.get(&id);
        if was.is_some() || now_snap.is_some() {
            report.insert(id, crate::recheck::compare(was, now_snap, None));
        }
    }
    Ok(report)
}

/// What has an entry and no verdict, kind by kind: none of it was checked against the data, and a cited day is said apart.
pub fn not_checked(b: &Book) -> Option<String> {
    let entries = b.all.entries();
    let of = |yes: &dyn Fn(&Entry) -> bool| entries.values().filter(|e| e.claim.is_none() && yes(e)).count();
    let is_date = |e: &Entry| {
        e.kind == Kind::Cited && e.value.as_ref().and_then(Value::as_str).is_some_and(|d| crate::day::problem(d).is_none())
    };
    let dates = of(&is_date);
    let out: Vec<String> = [
        (of(&|e| e.kind == Kind::Cited && !is_date(e)), "cited"),
        (dates, if dates == 1 { "cited date" } else { "cited dates" }),
        (of(&|e| e.kind == Kind::Unchecked), "unchecked"),
        (of(&|e| e.kind == Kind::Concluded), "concluded"),
        (of(&|e| e.query.is_some()), "with a query of their own"),
        (of(&|e| e.editorial), "editorial"),
        (of(&|e| e.kind == Kind::Gap), "missing"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} {what}"))
    .collect();
    (!out.is_empty()).then(|| format!("not checked against the data: {}", out.join(", ")))
}

/// The files to write again, what to say, and what looks rounded.
pub struct Recorded {
    pub changed: Vec<(String, String)>,
    pub summary: String,
    pub warnings: Vec<String>,
}
/// Writes what the engine answers at the end of each file, in the order of its claims. An answer that did not change keeps
/// its moment, so recording twice changes nothing. A signature stands while the claim is true and neither it nor what it
/// measures changed.
pub fn record(b: &Book, folder: &dyn Frozen, at: &str) -> Result<Recorded, String> {
    let folder = &b.catalogue.over(folder);
    if let Some(why) = crate::day::moment_problem(at) {
        return Err(why);
    }
    let entries = b.all.entries();
    let evaluator = Evaluator::new(&b.vocabulary, &entries, folder);
    verify_datasets(b, folder)?;
    let warnings = rounding(b, folder)?;
    let (old, datasets) = (b.all.records(), b.all.datasets());
    let (mut fallen, mut counts) = (vec![], [0; 3]);
    let mut out = vec![];
    for ((f, text), p) in b.files.iter().zip(&b.read) {
        // the answer to a query is not of this engine: its record stays
        let mut doc = Document {
            blocks: p
                .document
                .blocks
                .iter()
                .filter(|x| !matches!(x.body, Body::Record(_)) || entries.get(&x.id).is_some_and(|e| e.query.is_some()))
                .cloned()
                .collect(),
            trailing: p.document.trailing.clone(),
        };
        let mut records = vec![];
        for (id, written, named) in doc.blocks.iter().flat_map(claims_of) {
            let e = &entries[id];
            let Some(claim) = &e.claim else { continue };
            let a = evaluator.evaluate(e);
            counts[a.verdict as usize] += 1;
            let prints: Names = [
                ("written", Some(written.clone())),
                ("claim", Some(prints::claim(e))),
                ("measures", Some(prints::measures(&b.vocabulary, claim))),
                ("data", prints::claim_data(&b.vocabulary, claim, |t| table_sha(b, folder, t), |d| folder.doc_sha(d))),
            ]
            .into_iter()
            .filter_map(|(k, p)| Some((k, p?)))
            .map(|(k, p)| (k.to_owned(), p))
            .collect();
            // the version, when the tables the claim reaches are of one
            let tables = prints::tables(&b.vocabulary, claim);
            let mut read: Vec<_> = tables.iter().filter_map(|t| datasets.get(t.as_str())?.database.clone()).collect();
            read.sort();
            read.dedup();
            let mut r = Record {
                verdict: a.verdict,
                at: at.into(),
                engine: ENGINE.into(),
                result: Some(a.result),
                note: None,
                database: (read.len() == 1).then(|| read.remove(0)),
                prints,
                entities: named.clone(),
                signatures: Default::default(),
            };
            if let Some(o) = old.get(id.as_str()) {
                let stands = r.verdict == Verdict::True
                    && o.verdict == Verdict::True
                    && ["claim", "measures"].iter().all(|k| o.prints.get(*k) == r.prints.get(*k));
                if stands {
                    r.signatures = o.signatures.clone()
                } else if !o.signatures.is_empty() {
                    fallen.push(id.clone())
                }
                if (&o.verdict, &o.engine, &o.result, &o.database, &o.prints, &o.entities)
                    == (&r.verdict, &r.engine, &r.result, &r.database, &r.prints, &r.entities)
                {
                    r.at = o.at.clone()
                }
            }
            records.push(Block {
                id: id.clone(),
                body: Body::Record(r),
                comments: vec![],
                line: 0,
                written: None,
                entities: Default::default(),
                inside: Default::default(),
            });
        }
        doc.blocks.extend(records);
        out.push((f, text, crate::format(&doc, &b.vocabulary, Some(folder))));
    }
    let changed = out.into_iter().filter(|(_, text, new)| new != *text).map(|(f, _, new)| (f.clone(), new)).collect();
    Ok(Recorded {
        changed,
        warnings,
        summary: format!(
            "{} true, {} false, {} unproven{}",
            counts[0],
            counts[1],
            counts[2],
            if fallen.is_empty() {
                String::new()
            } else {
                format!("\n{} lost their signatures: {}", fallen.len(), fallen.join(", "))
            }
        ),
    })
}

/// What a person or a program changes in a book without writing Psefo: an entry as the tree has it, and the checker's answer.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub entry: Value,
    #[serde(default)]
    pub check: Option<Checked>,
}
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checked {
    pub by: String,
    pub at: String,
    pub value: Value,
    pub ok: bool,
    #[serde(default)]
    pub note: Option<String>,
    /// The version of the database it ran on: one the texts have.
    #[serde(default)]
    pub database: Option<String>,
    /// The check read the frozen rows: the record keeps which ones.
    #[serde(default)]
    pub frozen: bool,
}

/// Puts entries in the texts, and null takes one out. Only the blocks that change are written again. Gives the changed files.
pub fn put(b: &Book, changes: &IndexMap<String, Option<Change>>) -> Result<Vec<(String, String)>, String> {
    let none = Vocabulary::default();
    let datasets = b.all.datasets();
    let mut out = b.texts();
    // where each block is written: file, first line, one past the last
    let place = |id: &str, record: bool| {
        b.files.iter().zip(&b.read).enumerate().find_map(|(i, ((_, t), p))| {
            let x = p.document.blocks.iter().find(|x| {
                x.id == id && if record { matches!(x.body, Body::Record(_)) } else { matches!(x.body, Body::Entry(_)) }
            })?;
            let rest = t.lines().skip(x.line).position(|l| !l.is_empty() && !l.starts_with(' '));
            Some((i, x.line - 1, rest.map_or(t.lines().count(), |n| x.line + n)))
        })
    };
    let queries = |i: usize| b.read[i].document.blocks.iter().filter(|x| matches!(&x.body, Body::Entry(_))).count();
    let home = |id: &str| {
        let own = id
            .split_once('.')
            .and_then(|(text, _)| b.files.iter().position(|(f, _)| f.rsplit('/').next() == Some(&format!("{text}.psefo"))));
        own.or_else(|| (0..b.files.len()).max_by_key(|i| queries(*i))).ok_or("there is no file to write in".to_owned())
    };
    let mut edits: Vec<(usize, usize, usize, String)> = vec![];
    let mut added: IndexMap<usize, Vec<String>> = IndexMap::new();
    for (id, change) in changes {
        let (was, recorded) = (place(id, false), place(id, true));
        let Some(change) = change else {
            for (i, from, to) in was.ok_or(format!("there is no {id} to take out")).map(Some)?.into_iter().chain(recorded) {
                edits.push((i, from, to, String::new()))
            }
            continue;
        };
        if b.all.entries().get(id).is_some_and(|e| e.claim.is_some()) {
            return Err(format!("{id} is a claim: it is changed in its text and checked by the engine"));
        }
        let full: Entry = serde_json::from_value(change.entry.clone()).map_err(|e| format!("{id}: {e}"))?;
        // a field this model does not have would be lost in silence
        let (back, given) = (serde_json::to_value(&full).unwrap_or_default(), change.entry.as_object());
        let silent = |k: &str, v: &Value| {
            v.is_null() || (k == "kind" && v == "number") || v == false || v.as_array().is_some_and(Vec::is_empty)
        };
        if let Some((k, _)) = given.into_iter().flatten().find(|(k, v)| back.get(*k).is_none() && !silent(k, v)) {
            return Err(format!("{id}: an entry has no \"{k}\""));
        }
        if full.claim.is_some() || (full.query.is_none() && !full.editorial && full.kind != crate::model::Kind::Gap) {
            return Err(format!("{id}: only an entry with a query, an editorial one or a gap is put this way"));
        }
        let i = was.map_or_else(|| home(id), |w| Ok(w.0))?;
        let mut e = full.clone();
        // what the top of the file already says
        let default = b.read[i].document.blocks.iter().rev().find_map(|x| match &x.body {
            Body::Defaults { source, by } if was.is_none_or(|w| x.line <= w.1) => Some((source, by)),
            _ => None,
        });
        if let Some((source, by)) = default.filter(|_| e.query.is_some()) {
            if e.origin.source == *source && e.origin.link.is_none() {
                e.origin.source = None
            }
            if e.by == *by {
                e.by = None
            }
        }
        let alone = |body| {
            let x = Block {
                id: id.clone(),
                body,
                comments: vec![],
                line: 0,
                written: None,
                entities: Default::default(),
                inside: Default::default(),
            };
            crate::format(&Document { blocks: vec![x], trailing: vec![] }, &none, None)
        };
        let mut write = |place: Option<(usize, usize, usize)>, text: String| match place {
            Some((i, from, to)) => edits.push((i, from, to, text)),
            None if !text.is_empty() => added.entry(i).or_default().push(text),
            None => {}
        };
        write(was, alone(Body::Entry(e)));
        let record = match &change.check {
            None => String::new(),
            Some(Checked { database: Some(d), .. }) if !b.all.databases().contains_key(d.as_str()) => {
                return Err(format!("{id}: the check ran on \"{d}\", and the texts have no such database"));
            }
            Some(_) if full.query.is_none() => return Err(format!("{id}: only an entry with a query is checked")),
            Some(c) => {
                let mut prints = Names::from_iter([("written".to_owned(), queried(b, &full))]);
                let tables = prints::tables_of_query(full.query.as_deref().unwrap_or_default(), datasets.keys().copied());
                if let Some(p) = prints::data(&tables, |t| datasets.get(t).and_then(|d| d.print())).filter(|_| c.frozen) {
                    prints.insert("data".into(), p);
                }
                alone(Body::Record(Record {
                    verdict: if c.ok { Verdict::True } else { Verdict::False },
                    at: c.at.clone(),
                    engine: c.by.clone(),
                    result: (c.value != back["value"]).then(|| c.value.to_string()),
                    note: c.note.clone().filter(|n| !n.is_empty()),
                    database: c.database.clone(),
                    prints,
                    entities: Default::default(),
                    signatures: Default::default(),
                }))
            }
        };
        write(recorded, record);
    }
    edits.sort_by_key(|e| std::cmp::Reverse((e.0, e.1)));
    for (i, from, to, text) in edits {
        let lines: Vec<&str> = out[i].1.lines().collect();
        let mut kept: Vec<String> = lines[..from].iter().map(|l| l.to_string()).collect();
        if !text.is_empty() {
            kept.extend(text.trim_end().lines().map(str::to_owned));
            kept.push(String::new())
        }
        kept.extend(lines[to..].iter().map(|l| l.to_string()));
        // the blank lines at the end stay until every edit is made: the places of the others count them
        out[i].1 = kept.join("\n") + "\n"
    }
    for ((_, new), _) in out.iter_mut().zip(&b.files).filter(|(new, old)| **new != **old) {
        *new = format!("{}\n", new.trim_end())
    }
    for (i, texts) in added {
        out[i].1 = format!("{}\n\n{}\n", out[i].1.trim_end(), texts.iter().map(|t| t.trim_end()).collect::<Vec<_>>().join("\n\n"))
    }
    // what is written is read again: a text with a problem never leaves here
    book(out.clone(), None, true)?;
    Ok(out.into_iter().zip(&b.files).filter(|(new, old)| new != *old).map(|(new, _)| new).collect())
}

/// Collect every column name statically referenced anywhere in the book (for sound Parquet column pruning).
/// Returns `None` if a dataset has `rows_sha256` (which hashes every column of every row).
pub fn parquet_columns(b: &Book, dataset: &str) -> Option<Vec<String>> {
    if b.all.datasets().get(dataset).is_some_and(|d| d.rows_sha256.is_some()) {
        return None;
    }
    let mut cols: indexmap::IndexSet<String> = indexmap::IndexSet::new();
    let add_filter = |f: &Option<Filter>, cols: &mut indexmap::IndexSet<String>| {
        if let Some(m) = f {
            for k in m.keys() {
                cols.insert(k.clone());
            }
        }
    };
    let add_joins = |joins: &[crate::model::Join], cols: &mut indexmap::IndexSet<String>| {
        for j in joins {
            cols.insert(j.on_left.clone());
            cols.insert(j.on_right.clone());
        }
    };
    for u in b.vocabulary.universes.values() {
        cols.insert(u.key.clone());
        if let Some(l) = &u.label {
            cols.insert(l.clone());
        }
        for v in u.key_in.values() {
            cols.insert(v.clone());
        }
        add_filter(&u.only, &mut cols);
        add_joins(&u.joins, &mut cols);
    }
    for m in b.vocabulary.measures.values() {
        if let Some(c) = &m.column {
            cols.insert(c.clone());
        }
        if let Some((num, den)) = &m.ratio {
            for c in num.list().iter().chain(den.list()) {
                cols.insert(c.clone());
            }
        }
        if let Some(s) = &m.distinct {
            cols.insert(s.clone());
        }
        if let Some(s) = &m.sum {
            cols.insert(s.clone());
        }
        if let Some(l) = &m.leader {
            cols.insert(l.by.clone());
            cols.insert(l.of.clone());
        }
        if let Some(each) = m.period.each() {
            cols.insert(each.to_owned());
        }
        if let Some(d) = &m.derived {
            if let Some((_, c)) = &d.left.over {
                cols.insert(c.clone());
            }
            if let Some((_, c)) = &d.right.over {
                cols.insert(c.clone());
            }
            add_filter(&d.left.scalar.only, &mut cols);
            add_filter(&d.right.scalar.only, &mut cols);
        }
        if let Some(p) = &m.partial
            && let Some(t) = &p.top_by
        {
            cols.insert(t.clone());
        }
        add_filter(&m.only, &mut cols);
        add_joins(&m.joins, &mut cols);
    }
    for d in b.all.datasets().values() {
        for c in &d.controls {
            cols.insert(c.column.clone());
            if let Published::Every { per: Some(p), .. } = &c.states {
                cols.insert(p.clone());
            }
            add_filter(&c.only, &mut cols);
        }
    }
    fn walk_json(v: &Value, cols: &mut indexmap::IndexSet<String>) {
        match v {
            Value::Object(map) => {
                for (k, val) in map {
                    match k.as_str() {
                        "for" | "in" | "at" | "from" | "to" => {
                            if let Value::Object(inner) = val {
                                for col in inner.keys() {
                                    cols.insert(col.clone());
                                }
                            }
                        }
                        "words" => match val {
                            Value::String(s) => {
                                cols.insert(s.clone());
                            }
                            Value::Object(inner) => {
                                for col in inner.keys() {
                                    cols.insert(col.clone());
                                }
                            }
                            _ => {}
                        },
                        "by" | "over" | "previous" | "column" => {
                            if let Value::String(s) = val {
                                cols.insert(s.clone());
                            }
                        }
                        _ => {}
                    }
                    walk_json(val, cols);
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    walk_json(item, cols);
                }
            }
            _ => {}
        }
    }
    for blk in &b.all.blocks {
        match &blk.body {
            Body::Term(t) => walk_json(&json!(t), &mut cols),
            Body::Entry(e) => walk_json(&json!(e), &mut cols),
            Body::Ask(crate::model::Question::One(e)) => walk_json(&json!(e), &mut cols),
            Body::Ask(crate::model::Question::Places { set, by, with, .. }) => {
                walk_json(&json!(with), &mut cols);
                walk_json(&json!(set), &mut cols);
                walk_json(&json!(by), &mut cols);
            }
            Body::Ask(crate::model::Question::Each { scalars, set, .. }) => {
                walk_json(&json!(scalars), &mut cols);
                walk_json(&json!(set), &mut cols);
            }
            Body::Psefo(p) => walk_json(&json!(p), &mut cols),
            Body::Scene(s) => walk_json(&json!(s), &mut cols),
            _ => {}
        }
    }
    Some(cols.into_iter().collect())
}

/// Result of moving every frozen dataset to Parquet.
pub struct Packed {
    pub changed: Vec<(String, String)>,
    pub datasets: usize,
    pub rows: usize,
}

/// The texts of a book whose datasets move to Parquet, with the same values. `keep` writes the rows of one where they are kept
/// and gives the print of its file: this module reads and writes no file.
pub fn pack_datasets(
    b: &Book,
    folder: &dyn Frozen,
    mut keep: impl FnMut(&str, &[crate::rows::Row]) -> Result<String, String>,
) -> Result<Packed, String> {
    for (id, d) in b.all.datasets() {
        if let Some(declared) = &d.rows_sha256 {
            let actual = prints::rows(folder.rows(id));
            if actual != *declared {
                return Err(format!(
                    "E402: the rows of \"{id}\" are not the frozen ones: rows_sha256 mismatch (declared {declared}, got {actual})"
                ));
            }
        }
    }
    let wrong: Vec<String> = controls(b, folder).filter_map(Result::err).collect();
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let mut changed = vec![];
    let (mut datasets, mut packed_rows) = (0, 0);
    for ((f, orig), p) in b.files.iter().zip(&b.read) {
        let mut doc = p.document.clone();
        let mut touched = false;
        for blk in &mut doc.blocks {
            let Body::Dataset(d) = &mut blk.body else { continue };
            let rows = folder.rows(&blk.id);
            if rows.is_empty() {
                continue;
            }
            let sha = keep(&blk.id, rows)?;
            d.storage = Some("parquet".into());
            d.sha256 = Some(sha);
            if d.from.is_none() {
                d.rows_sha256 = None;
            }
            d.rows = rows.len() as u64;
            datasets += 1;
            packed_rows += rows.len();
            touched = true;
        }
        if touched {
            let text = crate::format(&doc, &b.vocabulary, Some(folder));
            if text != *orig {
                changed.push((f.clone(), text));
            }
        }
    }
    Ok(Packed { changed, datasets, rows: packed_rows })
}

/// A query with its parameters filled. The first line says where it is written, so an error of the database has an address.
pub fn sql(b: &Book, name: &str, setup: bool, set: &[(String, String)]) -> Result<String, String> {
    let datasets = b.all.datasets();
    let d = datasets
        .get(name)
        .ok_or_else(|| format!("no dataset \"{name}\"; there are {}", datasets.keys().copied().collect::<Vec<_>>().join(", ")))?;
    let (kind, id, query) = if setup {
        let id = d.database.as_deref().unwrap_or_default();
        ("database", id, b.all.databases().get(id).and_then(|l| l.sql.clone()))
    } else {
        ("dataset", name, d.sql.clone())
    };
    let mut query = query.ok_or_else(|| format!("{kind} \"{id}\" has no query"))?;
    let (file, start) = b
        .files
        .iter()
        .zip(&b.read)
        .find_map(|((f, t), p)| {
            let x = p.document.blocks.iter().find(|x| {
                x.id == id && matches!((&x.body, kind), (Body::Database(_), "database") | (Body::Dataset(_), "dataset"))
            })?;
            Some((f, x.line + t.lines().skip(x.line - 1).position(|l| l.trim_end() == "  sql")? + 1))
        })
        .ok_or("the query is not in these files")?;
    // the address of a source is said once, in its block: a query names it as {{lake}}
    let sources = b.all.sources();
    if let Some((name, source)) = d.from.as_deref().and_then(|s| sources.get_key_value(s)) {
        query = query.replace(&format!("{{{{{name}}}}}"), &source.address)
    }
    for (k, v) in set {
        query = query.replace(&format!("{{{{{k}}}}}"), v)
    }
    for (i, l) in query.lines().enumerate() {
        if let Some(rest) = l.split_once("{{").map(|x| x.1) {
            let name = rest.split("}}").next().unwrap_or_default();
            return Err(format!("{file}:{}: {{{{{name}}}}} has no value: --set {name}=…", start + i));
        }
    }
    Ok(format!("-- {file}:{start}: line n of this query is line {start} + n - 2 of the file\n{query}"))
}
