//! What a book concludes: `concluded ID from a, b unless c because "…"`. The data prove no step of an argument, so a conclusion
//! is never called proved. What the program holds is its ground: it falls with any statement it is drawn from.
use crate::{
    Evaluation, Verdict,
    model::{Claim, Document, Entry, Kind},
    parse,
};
use indexmap::{IndexMap, IndexSet};

/// The archived text that a statement quotes.
pub fn document(e: &Entry) -> Option<&str> {
    if let Some(Claim::Quote { doc, .. }) = &e.claim { Some(doc) } else { None }
}

/// Every statement that a conclusion names is there, and no conclusion is drawn from itself.
pub(crate) fn sound(all: &Document) -> Result<(), String> {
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
