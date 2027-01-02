//! Things with a name of their own (a law, a party), how one relates to another, and the words that say so. A thing has one
//! name in the texts, `{mp_x}`, whatever the spelling: the compiler prints it, and refuses a relation nobody declares.
use crate::model::{Body, Document, End, Names, Short, Thing, ThingKind, Tie, Vocabulary};
use crate::slot::Refusal;
use indexmap::IndexMap;
use std::collections::HashMap;
use std::sync::Arc;

/// Written before a number in any language, and no part of it.
const NUMBER: [&str; 6] = ["nº", "n°", "n.º", "n.°", "no.", "n."];

fn refuse<T>(code: &'static str, why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal { code, why: why.into() })
}
fn said<'a>(words: &'a Names, language: &str) -> Option<&'a str> {
    words.get(language).or_else(|| words.get(language.split('-').next()?)).map(String::as_str)
}
fn small(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}
/// One spelling for all: small letters, single blanks, no "nº", and 1.000 is 1000.
fn same(written: &str, v: &Vocabulary) -> String {
    alike(written, &marks(v))
}
/// What may stand before a number, in every kind: "nº", "No.".
fn marks(v: &Vocabulary) -> Vec<String> {
    v.kinds.values().flat_map(|k| k.number.values()).map(|n| n.to_lowercase()).collect()
}
fn alike(written: &str, marks: &[String]) -> String {
    let words: Vec<String> = written.split_whitespace().map(|w| w.chars().map(small).collect()).collect();
    let last = words.len().saturating_sub(1);
    let marks = |w: &str| NUMBER.contains(&w) || marks.iter().any(|n| n == w);
    let kept = words.iter().enumerate().filter(|(i, w)| *i == 0 || *i == last || !marks(w)).map(|(_, w)| w.as_str());
    let c: Vec<char> = kept.collect::<Vec<_>>().join(" ").chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let groups = |i: usize| i > 0 && digit(i - 1) && (1..=3).all(|n| digit(i + n)) && !digit(i + 4);
    c.iter().enumerate().filter(|(i, x)| **x != '.' || !groups(*i)).map(|(_, x)| x).collect()
}
/// Every way to say a kind, in every language.
fn spellings(k: &ThingKind) -> Vec<&str> {
    let short: Vec<&String> = match &k.short {
        None => vec![],
        Some(Short::One(s)) => vec![s],
        Some(Short::Each(n)) => n.values().collect(),
    };
    k.name.values().chain(short).chain(&k.also).map(String::as_str).collect()
}

/// `{chapter SECTION}`: a chapter a text sends its reader to. The book numbers it.
pub(crate) fn chapter(inside: &str) -> Option<&str> {
    let mut words = inside.split_whitespace();
    let name = words.next().filter(|w| *w == "chapter").and_then(|_| words.next())?;
    let modifier = crate::slot::MODIFIERS.contains(&name) || name.bytes().all(|b| b.is_ascii_digit());
    (!modifier && words.next().is_none()).then_some(name)
}
/// The chapters in the order of the book: the sections of its parts.
fn chapters(doc: &Document) -> HashMap<&str, usize> {
    let parts = doc.parts();
    let all = doc.contents().iter().filter_map(|name| parts.get(name.as_str())).flat_map(|p| &p.contains);
    all.enumerate().map(|(i, s)| (s.as_str(), i + 1)).collect()
}
/// The name of a thing inside another: two laws have an article 5, and one law has one.
fn within(name: String, t: &Thing) -> String {
    t.of.as_ref().map_or(name.clone(), |o| format!("{name} of {o}"))
}

/// Every way to say a thing: each name of its kind and what it is, its whole names, and the others.
fn names(t: &Thing, v: &Vocabulary) -> Vec<String> {
    let kind = v.kinds.get(&t.kind).map(spellings).unwrap_or_default();
    let kind = kind.into_iter().map(|k| within(format!("{k} {}", t.is), t));
    kind.chain(t.full.values().cloned()).chain(t.also.iter().cloned()).collect()
}
/// Two that may have one name: a city and a country, or a party that ended before the other began.
fn apart(a: &Thing, b: &Thing) -> bool {
    type Life<'a> = (Option<&'a str>, Option<&'a str>);
    let before = |a: Life, b: Life| matches!((a.1, b.0), (Some(last), Some(first)) if last <= first);
    a.kind != b.kind || a.lives().all(|x| b.lives().all(|y| before(x, y) || before(y, x)))
}
/// Its things have numbers, as laws have: "Lei 5" is one of them, and "estado 2 vezes maior" is not.
fn numbered(kind: &str, v: &Vocabulary) -> bool {
    let digit = |t: &Thing| t.is.starts_with(|c: char| c.is_ascii_digit());
    v.kinds.get(kind).is_some_and(|k| !k.number.is_empty()) || v.things.values().any(|t| t.kind == kind && digit(t))
}

/// The things by each of their spellings, and the chapters by their sections.
pub(crate) struct Index<'a> {
    v: &'a Vocabulary,
    chapters: HashMap<&'a str, usize>,
    /// Made when it is first asked: most texts say a thing by its id, and a catalogue has thousands.
    by: std::cell::OnceCell<HashMap<String, Vec<&'a str>>>,
    marks: Vec<String>,
    /// What each conclusion by a rule says.
    concluded: IndexMap<String, Names>,
}
impl<'a> Index<'a> {
    pub fn of_book(v: &'a Vocabulary, doc: &'a Document) -> Self {
        Index { chapters: chapters(doc), concluded: crate::reason::said(doc, v).unwrap_or_default(), ..Self::of(v) }
    }
    pub fn of(v: &'a Vocabulary) -> Self {
        Index { v, chapters: HashMap::new(), by: std::cell::OnceCell::new(), marks: marks(v), concluded: IndexMap::new() }
    }
    fn by(&self) -> &HashMap<String, Vec<&'a str>> {
        self.by.get_or_init(|| Self::spelled(self.v))
    }
    fn spelled(v: &'a Vocabulary) -> HashMap<String, Vec<&'a str>> {
        let mut by: HashMap<String, Vec<&str>> = HashMap::new();
        let marks = marks(v);
        for (id, t) in &v.things {
            for s in names(t, v) {
                let ids = by.entry(alike(&s, &marks)).or_default();
                if !ids.contains(&id.as_str()) {
                    ids.push(id)
                }
            }
        }
        by
    }
    /// The thing a text names, by its id or by any of its spellings.
    pub fn find(&self, written: &str) -> Option<&'a str> {
        let own = self.v.things.get_key_value(written).map(|(id, _)| id.as_str());
        own.or_else(|| self.spelt(written).first().copied())
    }
    /// The things that the end of a relation may be, by their id or by a spelling: of the kinds it goes to, when one is.
    fn ends(&self, r: Option<&Tie>, written: &str) -> Vec<&'a str> {
        if let Some((id, _)) = self.v.things.get_key_value(written) {
            return vec![id];
        }
        let all = self.spelt(written);
        let fits = |id: &&&str| r.is_some_and(|r| r.to.contains(&self.v.things[**id].kind));
        let good: Vec<&str> = all.iter().filter(fits).copied().collect();
        if good.is_empty() { all.to_vec() } else { good }
    }
    pub fn end(&self, relation: &str, written: &str) -> Option<&'a str> {
        self.ends(self.v.relations.get(relation), written).first().copied()
    }
    /// The things that have a spelling another has too.
    fn shared(&self) -> std::collections::HashSet<&'a str> {
        self.by().values().filter(|ids| ids.len() > 1).flatten().copied().collect()
    }
    fn spelt(&self, written: &str) -> &[&'a str] {
        self.by().get(&alike(written, &self.marks)).map_or(&[], Vec::as_slice)
    }
}

/// Who a thing is joined to, and the line that says it.
pub(crate) type Link<'a> = (&'a str, &'a End);
/// What the lines of the others say of a thing, by relation and by thing, where a relation is there from both sides.
pub(crate) fn from_the_others<'a>(x: &Index<'a>) -> HashMap<(&'a str, &'a str), Vec<Link<'a>>> {
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    for (name, r) in x.v.relations.iter().filter(|(_, r)| r.symmetric) {
        for (id, t) in psefo_core::typed::things(x.v, &r.from) {
            for e in t.relations.get(name).into_iter().flatten() {
                out.entry((name.as_str(), x.end(name, &e.to).unwrap_or(&e.to))).or_default().push((id, e))
            }
        }
    }
    out
}
/// Two lines with no day in common.
fn on_other_days(a: &End, b: &End) -> bool {
    let before = |a: &End, b: &End| matches!((a.days().1, b.days().0), (Some(last), Some(first)) if last < first);
    before(a, b) || before(b, a)
}
/// The things that come back to where they began by a relation, the first one again at the end.
fn cycle<'a>(x: &Index<'a>, relation: &str) -> Option<Vec<&'a str>> {
    let ends = |t: &'a Thing| t.relations.get(relation).into_iter().flatten().filter_map(|e| x.end(relation, &e.to));
    let next: HashMap<&str, Vec<&str>> = x.v.things.iter().map(|(id, t)| (id.as_str(), ends(t).collect())).collect();
    // false while the way goes by it, and true when all that comes after it was followed
    let mut seen: HashMap<&str, bool> = HashMap::new();
    for start in x.v.things.keys() {
        let mut way: Vec<(&str, usize)> = if seen.contains_key(start.as_str()) { vec![] } else { vec![(start, 0)] };
        while let Some((at, n)) = way.last_mut() {
            seen.entry(at).or_insert(false);
            let Some(&to) = next.get(at).and_then(|all| all.get(*n)) else {
                seen.insert(at, true);
                way.pop();
                continue;
            };
            *n += 1;
            match seen.get(to) {
                None => way.push((to, 0)),
                Some(true) => {}
                Some(false) => return Some(way.iter().map(|(id, _)| *id).skip_while(|id| *id != to).chain([to]).collect()),
            }
        }
    }
    None
}

/// `a.relation.b`, where a and b are things.
fn tie<'a>(v: &Vocabulary, id: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
    let dots: Vec<usize> = id.match_indices('.').map(|(i, _)| i).collect();
    dots.iter().enumerate().filter(|(_, i)| v.things.contains_key(&id[..**i])).find_map(|(n, i)| {
        let j = dots[n + 1..].iter().find(|j| v.things.contains_key(&id[**j + 1..]))?;
        Some((&id[..*i], &id[i + 1..*j], &id[j + 1..]))
    })
}
/// A slot says a thing, or starts with one: it is not the name of a claim.
pub(crate) fn mentions(v: &Vocabulary, id: &str) -> bool {
    chapter(id).is_some()
        || !v.things.is_empty()
            && (v.things.contains_key(id) || id.match_indices('.').any(|(i, _)| v.things.contains_key(&id[..i])))
}
/// A slot that says how one thing relates to another.
pub(crate) fn relates(v: &Vocabulary, id: &str) -> bool {
    tie(v, id).is_some()
}
/// A relation read from either side is one relation, for the languages of a text.
pub(crate) fn canonical(v: &Vocabulary, id: String) -> String {
    match tie(v, &id) {
        Some((a, r, b)) => match v.relations.iter().find(|(_, x)| x.inverse.as_ref().is_some_and(|i| i.name == r)) {
            Some((forward, _)) => format!("{b}.{forward}.{a}"),
            None => id,
        },
        None => id,
    }
}

/// What a slot that says a thing prints.
fn print(x: &Index, id: &str, modifiers: &str, language: &str) -> Result<String, Refusal> {
    let v = x.v;
    let silent = |what: String| Refusal { code: "E301", why: format!("{what} is missing in \"{language}\"") };
    if let Some(t) = v.things.get(id) {
        let full = match modifiers {
            "" => false,
            "in_full" => true,
            m => return refuse("E303", format!("{{{id} {m}}}: a thing is said alone or in_full, not \"{m}\"")),
        };
        let Some(k) = v.kinds.get(&t.kind) else { return refuse("E203", format!("there is no kind \"{}\"", t.kind)) };
        if full && !t.full.is_empty() {
            return said(&t.full, language).ok_or_else(|| silent(format!("the whole name of {id}"))).map(str::to_owned);
        }
        if full {
            let name = said(&k.name, language).ok_or_else(|| silent(format!("the name of kind {}", t.kind)))?;
            let number = said(&k.number, language).map(|n| format!("{n} ")).unwrap_or_default();
            let mut out = format!("{name} {number}{}", t.is);
            // "artigo 11-B da Lei 11.445": one that is inside itself is refused where it is declared
            let (mut inside, mut left) = (t.of.as_deref(), v.things.len());
            while let Some((id, t)) = inside.and_then(|o| v.things.get_key_value(o)).filter(|_| left > 0) {
                let of = said(&t.before, language).or_else(|| said(&v.kinds.get(&t.kind)?.of, language));
                let of = of.ok_or_else(|| silent(format!("what goes before kind {} (of)", t.kind)))?;
                out += &format!(" {of} {}", print(x, id, "", language)?);
                (inside, left) = (t.of.as_deref(), left - 1);
            }
            return Ok(out);
        }
        return Ok(match &k.short {
            None => t.is.clone(),
            Some(Short::One(s)) => format!("{s} {}", t.is),
            Some(Short::Each(n)) => {
                format!("{} {}", said(n, language).ok_or_else(|| silent(format!("the short name of kind {}", t.kind)))?, t.is)
            }
        });
    }
    let Some((a, r, b)) = tie(v, id) else {
        return refuse("E303", format!("{{{id}}} is not {{THING.RELATION.THING}} with two things that are declared"));
    };
    if !modifiers.is_empty() {
        return refuse("E303", format!("{{{id} {modifiers}}}: a relation has one way to be said"));
    }
    let declares = |from: &str, relation: &str, to: &str| {
        v.things[from].relations.get(relation).into_iter().flatten().any(|e| x.end(relation, &e.to) == Some(to))
    };
    let (forward, words, from, to) = match v.relations.get(r) {
        Some(known) => (r, &known.says, a, b),
        None => {
            let back = v.relations.iter().find_map(|(n, k)| k.inverse.as_ref().filter(|i| i.name == r).map(|i| (n, &i.says)));
            let Some((n, says)) = back else { return refuse("E303", format!("{{{id}}}: there is no relation \"{r}\"")) };
            (n.as_str(), says, b, a)
        }
    };
    let both = v.relations.get(r).is_some_and(|r| r.symmetric);
    if !declares(from, forward, to) && !(both && declares(to, forward, from)) {
        return refuse(
            "E303",
            if declares(to, forward, from) {
                format!("{{{id}}} is the other way round: it is {to} that says {forward} {from}")
            } else {
                format!("{{{id}}}: nobody declares it; thing {from} says it in a line \"{forward} {to}\", with its source")
            },
        );
    }
    said(words, language).map(str::to_owned).ok_or_else(|| silent(format!("what relation {r} says")))
}

/// A text with each slot that says a thing in the hands of `put`, which gives the words for it or leaves it there.
pub(crate) fn replace(text: &str, mut put: impl FnMut(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = match rest.as_bytes() {
            [b'{', b'{', ..] | [b'}', b'}', ..] => 2,
            [b'{', ..] => rest.find('}').map_or(1, |e| e + 1),
            _ => 1,
        };
        let slot = &rest[..end];
        let words = (end > 2).then(|| put(slot[1..end - 1].trim())).flatten();
        out.push_str(words.as_deref().unwrap_or(slot));
        rest = &rest[end..];
    }
    out + rest
}
fn parts(inside: &str) -> (&str, &str) {
    inside.split_once(char::is_whitespace).map_or((inside, ""), |(id, m)| (id, m.trim()))
}
/// The text with the words of its things in place of their slots. A claim with the same name comes first.
pub(crate) fn words(x: &Index, text: &str, language: &str, claim: impl Fn(&str) -> bool) -> String {
    replace(text, |inside| {
        if let Some((id, said)) = crate::bound::bound(inside) {
            return Some(format!("{said}{{={id}}}"));
        }
        if let Some(said) = x.concluded.get(inside) {
            return said.get(language).map(|w| format!("{w}{{={inside}}}"));
        }
        if let Some(section) = chapter(inside) {
            return x.chapters.get(section).map(usize::to_string);
        }
        let (id, m) = parts(inside);
        (mentions(x.v, id) && !claim(id)).then(|| print(x, id, m, language).ok()).flatten()
    })
}
/// The same for every text of a tree that is under a language.
pub(crate) fn words_of_tree(x: &Index, tree: &mut serde_json::Value, claim: &impl Fn(&str) -> bool) {
    use serde_json::Value::{Array, Object, String as Text};
    match tree {
        Array(list) => list.iter_mut().for_each(|i| words_of_tree(x, i, claim)),
        Object(o) => {
            for (k, i) in o {
                match i {
                    Text(t) if crate::day::LANGUAGES.contains(&k.as_str()) => *t = words(x, t, k, claim),
                    _ => words_of_tree(x, i, claim),
                }
            }
        }
        _ => {}
    }
}

/// Why a text says a thing wrongly: a slot that prints nothing, or a thing typed by hand.
pub(crate) fn problem(v: &Vocabulary, text: &str, language: &str, claim: impl Fn(&str) -> bool) -> Option<Refusal> {
    if v.things.is_empty() {
        return None;
    }
    let x = Index::of(v);
    let mut wrong = None;
    let plain = replace(text, |inside| {
        if chapter(inside).is_some() {
            return Some("\u{1}".into());
        }
        let found = match inside.strip_prefix('=') {
            Some(ids) => ids.split_whitespace().find(|id| mentions(v, id) && !claim(id)).map(|id| Refusal {
                code: "E303",
                why: format!("{{={id}}} ties a text to a claim, and {id} is a thing: say it, {{{id}}}"),
            }),
            None => {
                let (id, m) = parts(inside);
                (mentions(v, id) && !claim(id)).then(|| print(&x, id, m, language).err()).flatten()
            }
        };
        wrong = wrong.take().or(found);
        Some("\u{1}".into())
    });
    wrong.or_else(|| by_hand(v, &crate::parse::without_names(&plain, &v.named), &Said::of(&x, text)))
}
/// The things that a text says by their slots, and what each is a part of.
struct Said<'a>(std::collections::HashSet<&'a str>);
impl<'a> Said<'a> {
    fn of(x: &Index<'a>, text: &str) -> Self {
        let mut said = std::collections::HashSet::new();
        replace(text, |inside| {
            for id in parts(inside).0.split('.') {
                let mut next = x.v.things.get_key_value(id);
                while let Some((id, t)) = next {
                    next = match said.insert(id.as_str()) {
                        true => t.of.as_ref().and_then(|w| x.v.things.get_key_value(x.find(w)?)),
                        false => None,
                    }
                }
            }
            None
        });
        Self(said)
    }
    /// A number alone is not one part of a law: "item I" may be of any. A book that declares the part means it; with a package, which
    /// has the parts of many, the law has to be in the text too.
    fn means(&self, x: &Index, id: &str, t: &Thing) -> bool {
        let Some(whole) = &t.of else { return true };
        // "I", "7", "caput", and not "Boa Vista"
        let name = t.is.starts_with(char::is_uppercase) && t.is.contains(char::is_lowercase);
        let brought = || x.v.packages.values().any(|p| p.words.things.contains_key(id));
        name || !brought() || x.find(whole).is_some_and(|w| self.0.contains(w))
    }
}
/// A thing typed in the text, by a kind that has things: "MP 900/2019".
fn by_hand(v: &Vocabulary, text: &str, said: &Said) -> Option<Refusal> {
    let x = Index::of(v);
    let mut kinds: Vec<(Vec<char>, &str)> = v
        .kinds
        .iter()
        .flat_map(|(id, k)| spellings(k).into_iter().map(move |s| (s.chars().map(small).collect(), id.as_str())))
        .collect();
    // "Projeto de Lei 5" is not a "Lei 5"
    kinds.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
    let text: Vec<char> = text.chars().collect();
    let low: Vec<char> = text.iter().copied().map(small).collect();
    let mut i = 0;
    while i < low.len() {
        let starts = i == 0 || !(low[i - 1].is_alphanumeric() || matches!(low[i - 1], '-' | '_'));
        let Some((name, kind)) = kinds.iter().find(|(s, _)| starts && low[i..].starts_with(s)) else {
            i += 1;
            continue;
        };
        let from = i;
        i += name.len();
        let blank = |mut at: usize| {
            while low.get(at).is_some_and(|c| c.is_whitespace()) {
                at += 1
            }
            at
        };
        let mut at = blank(i);
        // "§4º" has no blank
        if at == i && name.last().is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let end_of_word = (at..low.len()).find(|n| low[*n].is_whitespace()).unwrap_or(low.len());
        let word: String = low[at..end_of_word].iter().collect();
        if NUMBER.contains(&word.as_str()) || v.kinds[*kind].number.values().any(|n| n.to_lowercase() == word) {
            at = blank(end_of_word)
        }
        let own: Vec<_> = v.things.iter().filter(|(id, t)| t.kind == *kind && said.means(&x, id, t)).collect();
        if own.is_empty() {
            continue;
        }
        let breaks = |c: &char| !(c.is_alphanumeric() || matches!(c, '.' | ',' | '/' | '-' | '_'));
        let rest = &low[at..];
        // "um partido novo" is not the party "Novo": a name keeps its capital
        let capital = |c: Option<char>| c.is_some_and(char::is_uppercase);
        let name_in = |t: &Thing| !capital(t.is.chars().next()) || capital(text.get(at).copied());
        let long = own.iter().find(|(_, t)| {
            if !t.is.contains(' ') || !name_in(t) {
                return false;
            }
            let is: Vec<char> = t.is.chars().map(small).collect();
            rest.starts_with(&is) && rest.get(is.len()).is_none_or(|c| !c.is_alphanumeric())
        });
        let end = at + rest.iter().position(breaks).unwrap_or(rest.len());
        let number: String = text[at..end].iter().collect();
        let number = number.trim_end_matches(['.', ',', '/', '-', '_']);
        let known: Vec<String> = match long {
            Some((id, _)) => vec![format!("{{{id}}}")],
            None => {
                // one spelling keeps the first letter: that is enough to pass by most of a catalogue
                let first = |s: &str| s.trim_start().chars().next().map(small);
                let (marks, start) = (marks(v), first(number));
                let typed = alike(number, &marks);
                let those = own.iter().filter(|(_, t)| first(&t.is) == start && name_in(t) && alike(&t.is, &marks) == typed);
                those.map(|(id, _)| format!("{{{id}}}")).collect()
            }
        };
        let typed: String = text[from..at].iter().collect::<String>() + number;
        if !known.is_empty() {
            let why = format!("\"{typed}\" is typed by hand, and it is a thing that is declared: write {}", known.join(" or "));
            return refuse::<()>("E307", why).err();
        }
        if number.starts_with(|c: char| c.is_ascii_digit()) && numbered(kind, v) {
            let why = format!(
                "\"{typed}\" is typed by hand, and no thing of kind {kind} is \"{number}\": {}",
                crate::pack::holds(kind, v, |is| alike(is, &marks(v)) == alike(number, &marks(v)))
                    .unwrap_or_else(|| format!("declare it, thing NAME is {kind} \"{number}\", and write {{NAME}}"))
            );
            return refuse::<()>("E307", why).err();
        }
    }
    None
}

/// The things that the texts of a book say and that are deprecated, with what to say in their place.
pub(crate) fn deprecated(b: &crate::book::Book) -> Vec<String> {
    let old = b.vocabulary.things.iter().filter_map(|(id, t)| Some((id, t.deprecated.as_ref()?)));
    let old: IndexMap<&str, _> = old.map(|(id, d)| (id.as_str(), d)).collect();
    if old.is_empty() {
        return vec![];
    }
    let part = |c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-'));
    let mut out = vec![];
    for (file, text) in &b.files {
        let mut said: Vec<&str> = vec![];
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.starts_with("thing ") && !l.trim_start().starts_with('#')) {
            for (id, d) in line.split(part).filter_map(|w| old.get_key_value(w)) {
                if !said.contains(id) {
                    said.push(id);
                    let instead = d.instead.as_ref().map(|i| format!(", say {i}")).unwrap_or_default();
                    out.push(format!("{file}:{}: {id} is deprecated{instead}: {}", n + 1, d.because))
                }
            }
        }
    }
    out
}

/// What is wrong in the kinds, the relations and the things of a document, by block. `v`: theirs, and those of other texts.
pub(crate) fn undeclared(blocks: &[Option<crate::model::Block>], v: &Vocabulary) -> Vec<(usize, Refusal)> {
    let mut out = vec![];
    if v.kinds.is_empty() && v.relations.is_empty() && v.things.is_empty() {
        return out;
    }
    let x = Index::of(v);
    let shared = if blocks.iter().flatten().any(|b| matches!(b.body, Body::Thing(_))) { x.shared() } else { Default::default() };
    let mut hints = HashMap::new();
    let back = from_the_others(&x);
    for (name, _) in v.relations.iter().filter(|(_, r)| r.no_cycle) {
        let Some(way) = cycle(&x, name) else { continue };
        let here = |b: &Option<crate::model::Block>| b.as_ref().is_some_and(|b| way.contains(&b.id.as_str()));
        if let Some(i) = blocks.iter().position(here) {
            out.push((i, Refusal { code: "E003", why: format!("{name} comes back to where it began: {}", way.join(", ")) }))
        }
    }
    for (i, b) in blocks.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?))) {
        let wrong = match &b.body {
            Body::Kind(k) => kind(&b.id, k, v),
            Body::Relation(r) => relation(&b.id, r, v, &mut hints),
            Body::Thing(t) => thing(&b.id, t, &x, shared.contains(b.id.as_str()), &back, &mut hints),
            Body::Entry(_) => v.things.contains_key(&b.id).then_some(&b.id).into_iter().cloned().map(taken).collect(),
            _ => b.inside.keys().filter(|id| v.things.contains_key(*id)).cloned().map(taken).collect(),
        };
        out.extend(wrong.into_iter().map(|r| (i, r)))
    }
    out
}
fn taken(id: String) -> Refusal {
    Refusal { code: "E204", why: format!("{id} is the name of a thing and of a claim: {{{id}}} would say either") }
}
fn kind(id: &str, k: &ThingKind, v: &Vocabulary) -> Vec<Refusal> {
    let own: Vec<String> = spellings(k).into_iter().map(|s| same(s, v)).collect();
    let others = v.kinds.iter().filter(|(o, _)| *o != id);
    others
        .filter_map(|(o, k)| {
            let s = spellings(k).into_iter().find(|s| own.contains(&same(s, v)))?;
            Some(Refusal { code: "E204", why: format!("\"{s}\" is a name of kind {id} and of kind {o}") })
        })
        .collect()
}
/// Bounded cache of "did you mean" hints so thousands of missing names stay linear in the catalogue size.
type Hints<'a> = HashMap<(&'static str, String), Option<&'a str>>;
const MAX_HINTS: usize = 64;

fn unknown<'a>(what: &'static str, name: &str, known: impl IntoIterator<Item = &'a String>, hints: &mut Hints<'a>) -> Refusal {
    let near = match hints.get(&(what, name.to_owned())) {
        Some(&cached) => cached,
        None if hints.len() >= MAX_HINTS => None,
        None => {
            let found = crate::parse::nearest(name, known.into_iter().map(String::as_str));
            hints.insert((what, name.to_owned()), found);
            found
        }
    };
    Refusal { code: "E203", why: format!("there is no {what} \"{name}\"{}", crate::parse::hint(near)) }
}
fn relation<'a>(id: &str, r: &Tie, v: &'a Vocabulary, hints: &mut Hints<'a>) -> Vec<Refusal> {
    let mut out: Vec<Refusal> = r
        .from
        .iter()
        .chain(&r.to)
        .filter(|k| !v.kinds.contains_key(*k))
        .map(|k| unknown("kind", k, v.kinds.keys(), hints))
        .collect();
    for (o, other) in &v.relations {
        let back = other.inverse.as_ref().map(|i| i.name.as_str());
        if back == Some(id) || (o != id && back.is_some() && back == r.inverse.as_ref().map(|i| i.name.as_str())) {
            out.push(Refusal { code: "E204", why: format!("relation {id} and relation {o} have a name in common") })
        }
    }
    out
}
fn thing<'a>(
    id: &str,
    t: &Thing,
    x: &Index<'a>,
    shared: bool,
    back: &HashMap<(&'a str, &'a str), Vec<Link<'a>>>,
    hints: &mut Hints<'a>,
) -> Vec<Refusal> {
    let v = x.v;
    let mut out = vec![];
    if !v.kinds.contains_key(&t.kind) {
        return vec![unknown("kind", &t.kind, v.kinds.keys(), hints)];
    }
    let other = |o: &&&str| **o != id && !apart(t, &v.things[**o]);
    let twice = shared.then(|| names(t, v)).into_iter().flatten().find_map(|s| x.spelt(&s).iter().find(other).map(|o| (s, *o)));
    if let Some((s, o)) = twice {
        out.push(Refusal { code: "E204", why: format!("\"{s}\" is thing {id} and thing {o}: one thing has one name here") })
    }
    let (mut inside, mut left) = (t.of.as_ref(), v.things.len());
    while let Some(o) = inside {
        let Some(whole) = v.things.get(o) else {
            out.push(unknown("thing", o, v.things.keys(), hints));
            break;
        };
        if o == id || left == 0 {
            out.push(Refusal { code: "E003", why: format!("{id} is inside itself") });
            break;
        }
        (inside, left) = (whole.of.as_ref(), left - 1);
    }
    if let Some(other) = t.deprecated.as_ref().and_then(|d| d.instead.as_ref()) {
        match v.things.get(other) {
            None => out.push(unknown("thing", other, v.things.keys(), hints)),
            Some(o) if other == id || o.deprecated.is_some() => {
                out.push(Refusal { code: "E003", why: format!("{id} is deprecated, and so is {other}, which is to be used") })
            }
            _ => {}
        }
    }
    for (name, ends) in &t.relations {
        let Some(r) = v.relations.get(name) else {
            let back = v.relations.iter().find(|(_, r)| r.inverse.as_ref().is_some_and(|i| i.name == *name));
            out.push(match back {
                Some((forward, _)) => Refusal {
                    code: "E003",
                    why: format!("a relation is written once, from its first side: {forward} {id}, in the other thing"),
                },
                None => unknown("relation", name, v.relations.keys(), hints),
            });
            continue;
        };
        if !r.from.contains(&t.kind) {
            out.push(Refusal {
                code: "E209",
                why: format!("relation {name} is from {}, and {id} is {}", r.from.join(", "), t.kind),
            })
        }
        let mut seen: Vec<(&str, &End)> = vec![];
        // the same two again: at another time, or as something else
        let again = |a: &End, b: &End| a.role() == b.role() && !on_other_days(a, b);
        let others = back.get(&(name.as_str(), id)).map_or(&[][..], Vec::as_slice);
        for e in ends {
            let w = &e.to;
            let all = x.ends(Some(r), w);
            let Some(&to) = all.first() else {
                out.push(unknown("thing", w, v.things.keys(), hints));
                continue;
            };
            if all.len() > 1 {
                let why = format!("\"{w}\" is {}: write which, by its name", all.join(" and "));
                out.push(Refusal { code: "E203", why });
                continue;
            }
            let kind = &v.things[to].kind;
            if to == id {
                out.push(Refusal { code: "E003", why: format!("{id} says {name} of itself") })
            } else if seen.iter().any(|(other, x)| *other == to && again(x, e)) {
                out.push(Refusal { code: "E204", why: format!("{id} says {name} {to} twice") })
            } else if !r.to.contains(kind) {
                out.push(Refusal { code: "E209", why: format!("relation {name} is to {}, and {to} is {kind}", r.to.join(", ")) })
            }
            if others.iter().any(|(other, x)| *other == to && again(x, e)) {
                let why = format!("{name} is there from both sides, and {to} says it of {id} already");
                out.push(Refusal { code: "E204", why })
            }
            seen.push((to, e))
        }
        if r.one_at_a_time {
            let all: Vec<&Link> = seen.iter().chain(others).collect();
            let two = all.iter().enumerate().find_map(|(i, a)| Some((a, all[..i].iter().find(|b| !on_other_days(a.1, b.1))?)));
            if let Some(((b, _), (a, _))) = two.filter(|((b, _), (a, _))| a != b) {
                let why = format!("{id} has {name} {a} and {name} {b} on one day: each ends before the next one begins");
                out.push(Refusal { code: "E204", why })
            }
        }
    }
    out
}
/// The things as a tree has them: each end of a relation by its id.
pub(crate) fn resolved(x: &Index) -> IndexMap<String, Arc<Thing>> {
    let mut all = x.v.things.clone();
    for t in all.values_mut() {
        // one that says the ids already, as most of a package, stays shared
        let other = |relation: &String, w: &String| x.end(relation, w).is_some_and(|id| id != w);
        if t.relations.iter().any(|(r, ends)| ends.iter().any(|e| other(r, &e.to))) {
            for (relation, ends) in &mut Arc::make_mut(t).relations {
                for e in ends {
                    if let Some(id) = x.end(relation, &e.to) {
                        e.to = id.to_owned()
                    }
                }
            }
        }
    }
    all
}
/// Why a kind, a relation or a thing is not one, whatever the others are.
pub(crate) fn invalid(body: &Body) -> Option<String> {
    let bad = |s: &String| s.trim() != s.as_str() || s.is_empty() || s.contains(['{', '}', '\n']);
    let words: Vec<&String> = match body {
        Body::Kind(k) => {
            let short: Vec<&String> = match &k.short {
                None => vec![],
                Some(Short::One(s)) => vec![s],
                Some(Short::Each(n)) => n.values().collect(),
            };
            k.name.values().chain(k.number.values()).chain(k.of.values()).chain(&k.also).chain(short).collect()
        }
        Body::Relation(r) => r.says.values().chain(r.inverse.iter().flat_map(|i| i.says.values())).collect(),
        Body::Thing(t) => std::iter::once(&t.is).chain(t.full.values()).chain(t.before.values()).chain(&t.also).collect(),
        _ => vec![],
    };
    words.into_iter().find(|s| bad(s)).map(|s| format!("\"{s}\" is not words to print in a text"))
}

/// Why a text sends its reader to a chapter that is not there. `tree`: the words of a block.
pub(crate) fn no_chapter(
    x: &Index,
    tree: &serde_json::Value,
    sections: &IndexMap<&str, &crate::model::Section>,
) -> Option<Refusal> {
    use serde_json::Value::{Array, Object, String as Text};
    match tree {
        Array(list) => list.iter().find_map(|i| no_chapter(x, i, sections)),
        Object(o) => o.iter().find_map(|(k, i)| match i {
            Text(t) if crate::day::LANGUAGES.contains(&k.as_str()) => {
                let mut wrong = None;
                replace(t, |inside| {
                    let s = chapter(inside).filter(|s| !x.chapters.contains_key(s))?;
                    let (code, why) = match sections.contains_key(s) {
                        true => ("E306", format!("section \"{s}\" is in no part, so it has no chapter number")),
                        false => {
                            let near = crate::parse::nearest(s, sections.keys().copied());
                            ("E303", format!("there is no section \"{s}\"{}", crate::parse::hint(near)))
                        }
                    };
                    wrong.get_or_insert(Refusal { code, why: format!("{{{inside}}}: {why}") });
                    None
                });
                wrong
            }
            _ => no_chapter(x, i, sections),
        }),
        _ => None,
    }
}
