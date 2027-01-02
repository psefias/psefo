//! How the words of a video are spoken: what is written for the voice in place of each name, and no acronym that nobody said
//! how to read. That a name sounds right is for a person to hear.
use crate::book::Book;
use crate::model::{Body, Entry, Pronunciation, Vocabulary};
use crate::thing;
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;

/// A scene: what the reader sees and what the voice reads.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spoken {
    pub video: String,
    pub scene: String,
    pub text: String,
    pub say: String,
}
/// The scenes of every video in one language, and what somebody has to hear before the recording.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Narration {
    pub language: String,
    pub scenes: Vec<Spoken>,
    /// The names of it that are only proposed: nobody heard them and approved.
    pub proposed: Vec<String>,
}

/// The ways a name is written in a text.
fn forms<'a>(id: &'a str, p: &'a Pronunciation) -> impl Iterator<Item = &'a str> {
    std::iter::once(id).chain(p.also.iter().map(String::as_str))
}
/// Why a block says nothing that a voice can read.
pub(crate) fn invalid(p: &Pronunciation) -> Option<String> {
    let bad = |s: &&String| s.trim() != s.as_str() || s.is_empty() || s.contains(['{', '}', '\n']);
    p.say.values().chain(&p.also).find(bad).map(|s| format!("\"{s}\" is not words for a voice or a text"))
}
/// The blocks that say again how a name is spoken, by a spelling that another has; `outer`: what is known before the text.
pub(crate) fn twice(blocks: &[Option<crate::model::Block>], outer: &Vocabulary) -> Vec<(usize, String)> {
    let mut known: IndexMap<String, String> = IndexMap::new();
    let mut add = |id: &str, p: &Pronunciation| {
        let clash = forms(id, p).find_map(|f| known.get(f).filter(|o| *o != id).map(|o| (f.to_owned(), o.clone())));
        known.extend(forms(id, p).map(|f| (f.to_owned(), id.to_owned())));
        clash.map(|(f, other)| format!("\"{f}\" of pronunciation {id} is also of pronunciation {other}"))
    };
    for (id, p) in &outer.pronunciations {
        add(id, p);
    }
    let mut out = vec![];
    for (i, b) in blocks.iter().enumerate() {
        match b.as_ref().map(|b| (&b.id, &b.body)) {
            Some((id, Body::Pronunciation(p))) => out.extend(add(id, p).map(|why| (i, why))),
            Some((_, Body::Package(x))) => {
                out.extend(x.words.pronunciations.iter().filter_map(|(id, p)| add(id, p)).map(|why| (i, why)))
            }
            _ => {}
        }
    }
    out
}
/// Whether a text writes one of the names.
pub(crate) fn said(all: &IndexMap<String, Pronunciation>, text: &str) -> bool {
    all.iter().any(|(id, p)| forms(id, p).any(|f| text.match_indices(f).any(|(i, _)| alone(text, i, i + f.len()).is_some())))
}
/// Where a name ends when it stands alone from `from` to `to`; the "s" of more than one, "UPAs", is after it.
fn alone(text: &str, from: usize, to: usize) -> Option<bool> {
    let part = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut after = text[to..].chars();
    let capitals = text[from..to].chars().all(char::is_uppercase);
    match (part(text[..from].chars().next_back()), after.next(), after.next()) {
        (true, ..) => None,
        (_, Some('s'), next) if capitals && !part(next) => Some(true),
        (_, next, _) => (!part(next)).then_some(false),
    }
}

/// A text as the voice reads it; what it says that is an acronym with no pronunciation goes to `unknown`.
fn spoken<'a>(
    text: &str,
    language: &str,
    names: &[(&'a str, &'a str, &'a Pronunciation)],
    used: &mut IndexSet<&'a str>,
    unknown: &mut IndexSet<String>,
) -> String {
    let (mut out, mut i) = (String::with_capacity(text.len()), 0);
    while let Some(c) = text[i..].chars().next() {
        if !c.is_alphanumeric() || text[..i].chars().next_back().is_some_and(char::is_alphanumeric) {
            out.push(c);
            i += c.len_utf8();
            continue;
        }
        let here = names.iter().find_map(|(form, id, p)| {
            let many = text[i..].starts_with(form).then(|| alone(text, i, i + form.len())).flatten()?;
            Some((i + form.len(), *id, p.say.get(language)?, many))
        });
        if let Some((end, id, say, many)) = here {
            used.insert(id);
            out.push_str(say);
            i = end;
            if many {
                out.push('s');
                i += 1
            }
            // "I.P.C.A." at the end of a sentence has one period
            if say.ends_with('.') && !many && text[i..].starts_with('.') {
                i += 1
            }
            continue;
        }
        let word: &str = &text[i..i + text[i..].find(|c: char| !c.is_alphanumeric()).unwrap_or(text.len() - i)];
        let letters = word.strip_suffix('s').unwrap_or(word);
        // "US$" is money and not an acronym
        if letters.chars().count() > 1 && letters.chars().all(char::is_uppercase) && !text[i + word.len()..].starts_with('$') {
            unknown.insert(letters.to_owned());
        }
        out.push_str(word);
        i += word.len()
    }
    out
}

/// The caption with the words of its slots, as its reader sees it.
pub(crate) fn shown(
    entries: &IndexMap<String, Entry>,
    things: &thing::Index,
    text: &str,
    language: &str,
) -> Result<String, String> {
    let mut wrong = None;
    let out = thing::replace(text, |inside| {
        // "{=id}" ties the sentence to a claim and prints nothing
        if inside.starts_with('=') {
            return Some(String::new());
        }
        if let Some((_, words)) = crate::bound::bound(inside) {
            return Some(words.to_owned());
        }
        let (id, modifiers) = inside.split_once(char::is_whitespace).unwrap_or((inside, ""));
        if let Some(e) = entries.get(id) {
            return crate::slot::print(e, modifiers.trim(), language)
                .map_err(|r| wrong = Some(format!("{}: {}", r.code, r.why)))
                .ok();
        }
        let slot = format!("{{{inside}}}");
        let words = thing::words(things, &slot, language, |_| false);
        if words == slot {
            wrong = Some(format!("E303: {slot} prints nothing"))
        }
        Some(words)
    });
    wrong.map_or(Ok(out), Err)
}

/// What to record of every video, or all that nobody said how to speak.
pub fn narration(b: &Book, language: &str) -> Result<Narration, String> {
    let v = &b.vocabulary;
    let (videos, scenes, things) = (b.all.videos(), b.all.scenes(), thing::Index::of_book(v, &b.all));
    let entries = b.all.entries();
    if videos.is_empty() {
        return Err("E203: there is no video in these files, and only a video is narrated".into());
    }
    let mut names: Vec<(&str, &str, &Pronunciation)> =
        v.pronunciations.iter().flat_map(|(id, p)| forms(id, p).map(move |f| (f, id.as_str(), p))).collect();
    // "psefia.com" before "psefia"
    names.sort_by_key(|(form, ..)| std::cmp::Reverse(form.len()));
    let (mut out, mut used, mut wrong) = (vec![], IndexSet::new(), vec![]);
    for (video, x) in &videos {
        for scene in &x.contains {
            let Some(s) = scenes.get(scene.as_str()) else { continue };
            let Some(caption) = s.captions.get(language) else {
                wrong.push(format!("E103: scene {scene} has no caption in {language}"));
                continue;
            };
            let text = shown(&entries, &things, caption, language).map_err(|e| format!("scene {scene}: {e}"))?;
            let mut unknown = IndexSet::new();
            let say = spoken(&text, language, &names, &mut used, &mut unknown);
            wrong.extend(unknown.iter().map(|u| {
                let small = u.to_lowercase();
                let write = match names.iter().find(|(form, ..)| form.to_lowercase() == small) {
                    Some((form, id, _)) if form == u => format!("pronunciation {id} has nothing in {language}"),
                    Some((_, id, _)) => format!("write also \"{u}\" in pronunciation {id}"),
                    None => format!("write pronunciation {u}"),
                };
                format!("E203: scene {scene} says \"{u}\", and nobody said how it is spoken in {language}: {write}")
            }));
            out.push(Spoken { video: video.to_string(), scene: scene.clone(), text, say })
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let proposed = used.into_iter().filter(|id| v.pronunciations[*id].by.is_none()).map(str::to_owned).collect();
    Ok(Narration { language: language.to_owned(), scenes: out, proposed })
}
