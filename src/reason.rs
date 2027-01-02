//! What a book concludes: `concluded ID from a, b unless c because "…"`. The data prove no step of an argument, so a conclusion
//! is never called proved. What the program holds is its ground: it falls with any statement it is drawn from.
use crate::{
    Evaluation, Verdict,
    model::{Claim, Document, Entry, Kind, Names, Needed, Rule, Vocabulary},
    parse,
};
use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

/// The archived text that a statement quotes.
pub fn document(e: &Entry) -> Option<&str> {
    if let Some(Claim::Quote { doc, .. }) = &e.claim { Some(doc) } else { None }
}

/// Every statement that a conclusion names is there, and no conclusion is drawn from itself.
pub(crate) fn sound(all: &Document, v: &Vocabulary) -> Result<(), String> {
    said(all, v)?;
    let entries = all.entries();
    for (id, e) in &entries {
        for p in e.premises.iter().chain(&e.unless) {
            if !entries.contains_key(p) {
                let near = parse::nearest(p, entries.keys().map(String::as_str));
                return Err(format!("E203: {id} is concluded from {p}, and there is no such statement{}", parse::hint(near)));
            }
        }
    }
    // each conclusion waits for the ones it names: what never stops waiting is a circle
    let needs = |e: &Entry| e.premises.iter().chain(&e.unless).cloned().collect::<Vec<_>>();
    let mut waits: IndexMap<&String, Vec<String>> =
        entries.iter().filter(|(_, e)| e.kind == Kind::Concluded).map(|(id, e)| (id, needs(e))).collect();
    loop {
        let before = waits.len();
        let open: IndexSet<String> = waits.keys().map(|k| (*k).clone()).collect();
        waits.retain(|_, n| n.iter().any(|x| open.contains(x)));
        if waits.is_empty() {
            return Ok(());
        }
        if waits.len() == before {
            let all: Vec<&str> = waits.keys().map(|k| k.as_str()).collect();
            return Err(format!("E203: a conclusion is drawn from itself: {}", all.join(", ")));
        }
    }
}

/// What a claim says, without what is only printed or noted.
fn form(e: &Entry) -> Value {
    serde_json::json!({ "claim": e.claim, "value": e.exact.as_ref().map(|x| Value::from(x.as_str())).or_else(|| e.value.clone()) })
}
/// The cells of a rule that stand for any value.
fn open(r: &Rule) -> IndexSet<String> {
    fn of(v: &Value, out: &mut IndexSet<String>) {
        match v {
            Value::String(s) => out.extend(s.strip_prefix('?').map(str::to_owned)),
            Value::Array(a) => a.iter().for_each(|x| of(x, out)),
            Value::Object(o) => o.values().for_each(|x| of(x, out)),
            _ => {}
        }
    }
    let mut out = IndexSet::new();
    for n in &r.when {
        match n {
            Needed::Claim(e) => of(&form(e), &mut out),
            Needed::Concluded { with, .. } => with.values().for_each(|x| of(x, &mut out)),
        }
    }
    out
}
/// What is wrong in a rule: a value of its words that no form gives, or a number that nothing proves.
pub(crate) fn invalid(r: &Rule) -> Option<String> {
    let given = open(r);
    r.says.iter().find_map(|(language, words)| {
        let mut wrong = None;
        let plain = crate::thing::replace(words, |inside| {
            if !given.contains(inside) {
                wrong.get_or_insert_with(|| {
                    format!("the words of a rule say {{{inside}}}, in {language}, and it needs no \"?{inside}\"")
                });
            }
            Some(String::new())
        });
        wrong.or_else(|| {
            (plain.contains(|c: char| c.is_ascii_digit())).then(|| {
                format!("the words of a rule have a number, in {language}: a claim proves a number, and a rule does not")
            })
        })
    })
}
/// Whether a claim has the form: the same in all but the cells that stand for any value.
fn matches(form: &Value, claim: &Value, given: &mut IndexMap<String, Value>) -> bool {
    match (form, claim) {
        (Value::String(f), c) if f.len() > 1 && f.starts_with('?') => {
            let was = given.entry(f[1..].to_owned()).or_insert_with(|| c.clone());
            was == c
        }
        (Value::Array(f), Value::Array(c)) => f.len() == c.len() && f.iter().zip(c).all(|(f, c)| matches(f, c, given)),
        (Value::Object(f), Value::Object(c)) => {
            f.len() == c.len() && f.iter().all(|(k, f)| c.get(k).is_some_and(|c| matches(f, c, given)))
        }
        _ => form == claim,
    }
}
/// The name that the texts give an entity, by its key.
fn name(all: &Document, ids: &[String], key: &Value) -> Option<String> {
    let of = |b: &crate::model::Block| {
        let inside = b.inside.iter().filter(|(id, _)| ids.contains(id)).map(|(_, (_, e))| e.clone());
        inside.chain(ids.contains(&b.id).then(|| b.entities.clone())).collect::<Vec<_>>()
    };
    let names: IndexSet<String> = (all.blocks.iter().flat_map(of))
        .flat_map(|u| u.into_values().flatten().filter(|(_, k)| k == key).map(|(n, _)| n).collect::<Vec<_>>())
        .collect();
    (names.len() == 1).then(|| names[0].clone())
}
/// The values of each conclusion by a rule. Refused when what it is drawn from does not have the rule's form.
fn steps(entries: &IndexMap<String, Entry>, v: &Vocabulary) -> Result<IndexMap<String, IndexMap<String, Value>>, String> {
    for (id, r) in &v.rules {
        for n in &r.when {
            let Needed::Concluded { by, with } = n else { continue };
            let Some(other) = v.rules.get(by) else {
                let near = parse::nearest(by, v.rules.keys().map(String::as_str));
                return Err(format!(
                    "E203: the rule {id} needs a conclusion by {by}, and there is no such rule{}",
                    parse::hint(near)
                ));
            };
            if let Some(k) = with.keys().find(|k| !open(other).contains(*k)) {
                return Err(format!("E203: the rule {id} asks for \"{k}\" of {by}, and {by} has no \"?{k}\""));
            }
        }
    }
    let mut out: IndexMap<String, IndexMap<String, Value>> = IndexMap::new();
    // a conclusion waits for the ones it is drawn from; the ones in a circle wait forever, and `sound` says so
    loop {
        let before = out.len();
        for (id, e) in entries {
            let Some(by) = e.rule.as_ref().filter(|_| !out.contains_key(id)) else { continue };
            let Some(r) = v.rules.get(by) else {
                let near = parse::nearest(by, v.rules.keys().map(String::as_str));
                return Err(format!("E203: {id} is concluded by {by}, and there is no such rule{}", parse::hint(near)));
            };
            if r.when.len() != e.premises.len() {
                return Err(format!("E309: {id} is drawn from {}, and the rule {by} needs {}", e.premises.len(), r.when.len()));
            }
            let (mut given, mut waits) = (IndexMap::new(), false);
            for (p, needed) in e.premises.iter().zip(&r.when) {
                // `sound` says which one is not there
                let Some(entry) = entries.get(p) else { continue };
                let has = match needed {
                    Needed::Claim(needed) => {
                        // the value of "2 times" is a part of what the claim says; what only prints is not
                        let mut of_claim = form(entry);
                        if needed.value.is_none() {
                            of_claim["value"] = Value::Null
                        }
                        entry.claim.is_some() && matches(&form(needed), &of_claim, &mut given)
                    }
                    Needed::Concluded { by, with } if entry.rule.as_ref() == Some(by) => match out.get(p) {
                        Some(of) => with.iter().all(|(k, x)| of.get(k).is_some_and(|is| matches(x, is, &mut given))),
                        None => {
                            waits = true;
                            true
                        }
                    },
                    Needed::Concluded { .. } => false,
                };
                if !has {
                    return Err(format!("E309: {id} follows by {by}, and {p} does not have the form that the rule needs"));
                }
            }
            if !waits {
                out.insert(id.clone(), given);
            }
        }
        if out.len() == before {
            return Ok(out);
        }
    }
}
/// What each conclusion by a rule says, in each language.
pub(crate) fn said(all: &Document, v: &Vocabulary) -> Result<IndexMap<String, Names>, String> {
    let (entries, mut out) = (all.entries(), IndexMap::new());
    for (id, given) in steps(&entries, v)? {
        let Some(r) = entries[&id].rule.as_ref().and_then(|by| v.rules.get(by)) else { continue };
        let ground: Vec<String> = under(&id, &entries).into_iter().collect();
        let mut names = Names::new();
        for (language, words) in &r.says {
            let mut code = None;
            let text = crate::thing::replace(words, |inside| {
                let x = given.get(inside)?;
                let written = match x {
                    // read without the data: the name as it is written
                    Value::Object(o) => o.get("name").and_then(Value::as_str).map(str::to_owned),
                    _ => name(all, &ground, x),
                };
                Some(written.unwrap_or_else(|| {
                    let t = x.as_str().map_or_else(|| x.to_string(), str::to_owned);
                    let digits = t.chars().all(|c| c.is_ascii_digit());
                    if (digits && t.len() != 4) || x.is_object() || x.is_array() {
                        code = Some(t.clone())
                    }
                    t
                }))
            });
            if let Some(code) = code {
                return Err(format!("E309: {id} would print the code {code}: write its name in the claim it is drawn from"));
            }
            names.insert(language.clone(), text);
        }
        out.insert(id, names);
    }
    Ok(out)
}

/// Whether a statement may be built on; else why not.
pub fn holds(id: &str, entries: &IndexMap<String, Entry>, answers: &IndexMap<String, Evaluation>) -> Result<(), String> {
    let Some(e) = entries.get(id) else { return Err(format!("{id} is not there")) };
    if e.claim.is_some() {
        return match answers.get(id).map(|a| a.verdict) {
            Some(Verdict::True) => Ok(()),
            Some(Verdict::False) => Err(format!("{id} is false")),
            _ => Err(format!("{id} is unproven")),
        };
    }
    match e.kind {
        Kind::Unchecked => Err(format!("{id} is not checked")),
        Kind::Gap => Err(format!("{id} is missing")),
        Kind::Concluded => {
            for p in &e.premises {
                holds(p, entries, answers)
                    .map_err(|why| if entries[p].kind == Kind::Concluded { format!("{p} falls: {why}") } else { why })?
            }
            match e.unless.iter().find(|u| holds(u, entries, answers).is_ok()) {
                Some(u) => Err(format!("{u} holds, and undoes it")),
                None => Ok(()),
            }
        }
        // a source, a query of its own or a number of the editors: `trust` names it
        _ => Ok(()),
    }
}
/// The conclusions that fall, each with why.
pub(crate) fn fallen(entries: &IndexMap<String, Entry>, answers: &IndexMap<String, Evaluation>) -> Vec<String> {
    let all = entries.iter().filter(|(_, e)| e.kind == Kind::Concluded);
    all.filter_map(|(id, _)| holds(id, entries, answers).err().map(|why| format!("the conclusion {id} falls: {why}"))).collect()
}
/// A statement and all that it is drawn from, to the last one.
pub(crate) fn under(id: &str, entries: &IndexMap<String, Entry>) -> IndexSet<String> {
    let (mut out, mut at) = (IndexSet::from([id.to_owned()]), 0);
    while let Some(e) = out.get_index(at).map(|x| entries.get(x)) {
        out.extend(e.into_iter().flat_map(|e| e.premises.iter().chain(&e.unless)).cloned());
        at += 1
    }
    out
}
