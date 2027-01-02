//! Words bound to a claim: `{growth: almost tripled}`. Whoever writes chooses the words of each language, and the claim has
//! to prove them: a size, a rise or a fall, a place, all, none or most. A word that no claim proves stays outside the braces.
use crate::{
    language::{Bound, Word, Word::*},
    model::{Claim, Condition, Direction, Entry, Order, Relation, Sign, Vocabulary},
    size::{self, Size},
    slot::Refusal,
    strong,
    value::Rat,
};

/// `{id: words}`: the claim and its words.
pub(crate) fn bound(inside: &str) -> Option<(&str, &str)> {
    let (id, words) = inside.split_once(':')?;
    let id = id.trim();
    (!id.is_empty() && !id.starts_with('=') && !id.contains(char::is_whitespace)).then_some((id, words.trim()))
}
/// The words bound in a text, each with its claim and the text before and after its braces.
fn all(text: &str) -> impl Iterator<Item = (&str, &str, &str, &str)> {
    text.match_indices('{').filter_map(|(i, _)| {
        let end = i + text[i..].find('}')?;
        let (id, words) = bound(&text[i + 1..end])?;
        Some((id, words, &text[..i], &text[end + 1..]))
    })
}
/// Whether a text binds words to a claim.
pub(crate) fn any(text: &str) -> bool {
    all(text).next().is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Says {
    Size(Size),
    /// The place is the one of a superlative: "the second largest".
    Word(Word, u64),
    AlmostAll,
    /// "One of the largest" says no place.
    NoPlace,
}

fn language(code: &str) -> Option<&'static Bound> {
    crate::language::find(code).map(|l| &l.bound)
}

/// The words as they are searched: small letters and one blank around each.
fn plain(words: &str, code: &str) -> String {
    let p = strong::words(words).replace(" l'", " l' ").replace(" d'", " d' ").replace(" n'", " n' ").replace(" s'", " s' ");
    // "second-largest" is "second largest"
    if language(code).is_some_and(|l| l.hyphens) { p.replace('-', " ") } else { p }
}
/// Whether the words of a sentence say a size, a movement, a place or a majority. "All" and "none" are left out: most
/// sentences that have them state nothing that data could prove.
pub(crate) fn states(p: &str, code: &str) -> bool {
    language(code)
        .is_some_and(|of| read(p, code, of).iter().any(|f| !matches!(f.says, Says::Word(All | Nobody, _) | Says::AlmostAll)))
}
struct Found {
    from: usize,
    to: usize,
    says: Says,
}
/// What the words say, each with where it is.
fn read(p: &str, code: &str, of: &Bound) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let more = of.times.iter().zip(2..).map(|(w, n)| (*w, n, 1)).chain(of.sizes.iter().copied());
    for (from, to, size) in size::find_at(p, code, more) {
        if !out.iter().any(|f| f.from < to && from < f.to) {
            out.push(Found { from, to, says: Says::Size(size) })
        }
    }
    let ends = |before: &str, list: crate::language::List| {
        let of = |w: &&&str| before.strip_suffix(**w).filter(|r| r.is_empty() || r.ends_with(' ')).map(str::len);
        list.iter().filter_map(|w| of(&w)).min()
    };
    let mut words: Vec<(&str, Word)> = of.words.iter().flat_map(|(k, list)| list.iter().map(|w| (*w, *k))).collect();
    words.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    for (word, kind) in words {
        for (at, _) in p.match_indices(&format!(" {word} ")) {
            let (mut from, to) = (at + 1, at + 1 + word.len());
            // one word may say two things, "more and more"; part of a longer one says nothing
            if out.iter().any(|f| f.from < to && from < f.to && (f.from, f.to) != (from, to)) {
                continue;
            }
            let before = p[..from].trim_end();
            let mut says = Says::Word(kind, 1);
            if matches!(kind, Highest | Lowest) {
                if let Some((start, i)) = of.places.iter().enumerate().find_map(|(i, l)| Some((ends(before, l)?, i))) {
                    (from, says) = (start, Says::Word(kind, i as u64 + 2))
                }
                if let Some(start) = ends(before, of.one_of) {
                    (from, says) = (start, Says::NoPlace)
                }
            } else if kind == All
                && let Some(start) = size::almost(before, code)
            {
                (from, says) = (start, Says::AlmostAll)
            }
            out.push(Found { from, to, says })
        }
    }
    if of.joined {
        // the place is in the word: "zweitgrößte"
        let stems = of.words.iter().filter(|(k, _)| matches!(k, Highest | Lowest));
        for (kind, stem) in stems.flat_map(|(k, l)| l.iter().map(move |w| (*k, *w))) {
            for (i, place) in of.places.iter().enumerate() {
                let word = format!("{}{stem}", place[0]);
                for (at, _) in p.match_indices(&format!(" {word} ")) {
                    out.push(Found { from: at + 1, to: at + 1 + word.len(), says: Says::Word(kind, i as u64 + 2) })
                }
            }
        }
    }
    out.sort_by_key(|f| (f.from, f.to));
    out
}

/// Why the first words of a text that are bound to a claim are not proved by it.
pub(crate) fn problem<'e>(text: &str, code: &str, v: &Vocabulary, entry: impl Fn(&str) -> Option<&'e Entry>) -> Option<Refusal> {
    all(text).find_map(|(id, words, before, after)| {
        let refuse = |why: String| Some(Refusal { code: "E308", why: format!("{{{id}: {words}}}: {why}") });
        // an unknown claim is told by who reads the ids
        let Some(e) = entry(id) else {
            let thing = crate::thing::mentions(v, id);
            return thing.then(|| Refusal {
                code: "E303",
                why: format!("{{{id}: {words}}}: {id} is a thing, and only a claim proves words"),
            });
        };
        if let Some(Claim::Quote { text, translated, .. }) = &e.claim {
            let of = translated.get(code.split('-').next().unwrap_or(code)).unwrap_or(text);
            return (!said(of, words)).then(|| refuse(format!("the quote does not have these words: \"{of}\""))).flatten();
        }
        if e.claim.is_none() && e.exact_rat().is_none() && e.value.is_none() {
            return refuse(format!("{id} proves nothing: words are bound to a claim"));
        }
        let code = code.split('-').next().unwrap_or(code);
        let Some(of) = language(code) else { return refuse(format!("\"{code}\" is not a language whose words it knows")) };
        let own = plain(words, code);
        let found = read(&own, code, of);
        let unknown = |(at, w): &(usize, &str)| {
            !found.iter().any(|f| f.from <= *at && *at < f.to) && !of.small.contains(w) && !matches!(*w, "|" | "-")
        };
        let start = own.as_ptr() as usize;
        let each: Vec<(usize, &str)> = own.split(' ').map(|w| (w.as_ptr() as usize - start, w)).collect();
        if let Some((_, w)) = each.iter().filter(|(_, w)| !w.is_empty()).find(|x| unknown(x)) {
            return refuse(format!(
                "\"{w}\" is not a word a claim proves: leave it outside the braces, or state it in another claim"
            ));
        }
        if found.is_empty() {
            return refuse("it says no size, rise, fall, place, all, none or most".into());
        }
        // "more than {x: a third}" and "did not {x: fall}" say what the braces do not
        let near = |t: &str| t.split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect::<Vec<_>>();
        let (left, right) = (near(&plain(before.rsplit('\n').next().unwrap_or(before), code)), near(&plain(after, code)));
        let clause: Vec<String> =
            left.into_iter().rev().take_while(|w| w != "|").take(5).collect::<Vec<_>>().into_iter().rev().collect();
        let negated = |w: &&String| of.not.contains(&w.as_str());
        let later = right.iter().take_while(|w| *w != "|").take(3).find(negated).filter(|_| of.denied_after);
        if let Some(w) = clause.iter().rev().take(3).find(negated).or(later) {
            return refuse(format!("\"{w}\" beside the braces denies them: state the claim the way the text says it"));
        }
        let prefix = if clause.is_empty() { String::new() } else { format!(" {}", clause.join(" ")) };
        let whole = read(&format!("{prefix}{own}"), code, of);
        let whole: Vec<&Says> = whole.iter().filter(|f| f.to > prefix.len() + 1).map(|f| &f.says).collect();
        if size::opens(&prefix, code) || whole != found.iter().map(|f| &f.says).collect::<Vec<_>>() {
            return refuse(format!(
                "the words before it, \"{}\", change what it says: put them inside the braces",
                clause.join(" ")
            ));
        }
        found.iter().find(|f| !proves(e, &f.says, v)).and_then(|f| {
            let word = own[f.from..f.to].trim();
            if f.says == Says::NoPlace {
                return refuse(format!("\"{word}\" says no place that a claim proves: say which one it is"));
            }
            refuse(format!("the claim does not prove \"{word}\""))
        })
    })
}

/// Whether words are a piece of what was said. What is left out is "[…]", and the pieces come in the order they were said.
fn said(of: &str, words: &str) -> bool {
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (of, words) = (flat(of), flat(words).replace("[...]", "[…]"));
    let mut rest = of.as_str();
    let pieces: Vec<&str> = words.split("[…]").map(str::trim).filter(|p| !p.is_empty()).collect();
    !pieces.is_empty()
        && pieces.iter().all(|piece| {
            // a piece of a word is another word: "not" is not said by "nothing"
            let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            let at = rest
                .match_indices(piece)
                .find(|(i, p)| edge(rest[..*i].chars().next_back()) && edge(rest[i + p.len()..].chars().next()));
            if let Some((i, p)) = at {
                rest = &rest[i + p.len()..]
            }
            at.is_some()
        })
}

fn proves(e: &Entry, says: &Says, v: &Vocabulary) -> bool {
    let part = |ok: &dyn Fn(&Rat) -> bool| is_part(e) && e.exact_rat().is_some_and(|x| size::readings(e, v, x).iter().any(ok));
    match says {
        Says::Size(s) => size::proved(s, &[e], v),
        Says::NoPlace => false,
        Says::AlmostAll => part(&|x| *x < Rat::one() && Rat::from_u64(9) <= x.mul(&Rat::from_u64(10))),
        Says::Word(word, place) => match word {
            Rise => direction(e) == Some(true),
            Fall => direction(e) == Some(false),
            Steps => steps(e).is_some(),
            Highest | Lowest => matches!(&e.claim, Some(Claim::Rank { order, position, ties, .. })
                if *order == (if *word == Highest { Order::Highest } else { Order::Lowest }) && position == place && ties.is_empty()),
            More => above(e) == Some(true),
            Less => above(e) == Some(false),
            All => matches!(&e.claim, Some(Claim::Every { set, .. }) if set.except.is_empty()) || part(&|x| *x == Rat::one()),
            Nobody => {
                let zero = || e.exact_rat().is_some_and(|x| x.is_zero());
                match &e.claim {
                    Some(Claim::None { set, .. }) => set.except.is_empty(),
                    Some(Claim::Count { .. }) => zero(),
                    _ => false,
                }
            }
            Most => matches!(e.claim, Some(Claim::Most { .. })) || part(&|x| Rat::one() < x.mul(&Rat::from_u64(2))),
        },
    }
}
/// The claim counts a part of a whole.
fn is_part(e: &Entry) -> bool {
    matches!(&e.claim, Some(Claim::Share { .. } | Claim::Count { .. }))
}
/// On which side of a number the claim is: of its value, or of its limits.
fn side(e: &Entry, of: &Rat) -> Option<bool> {
    if let Some(x) = e.exact_rat() {
        return if x == *of { None } else { Some(*of < x) };
    }
    let limits = e.claim.as_ref().and_then(Claim::limits)?;
    limits.given().find_map(|(sign, o)| {
        let x = size::operand(o)?;
        match sign {
            Sign::Gt if *of <= x => Some(true),
            Sign::Gte if *of < x => Some(true),
            Sign::Lt if x <= *of => Some(false),
            Sign::Lte if x < *of => Some(false),
            _ => None,
        }
    })
}
/// A rise is true, a fall is false, and none is a claim that says neither.
fn direction(e: &Entry) -> Option<bool> {
    let told = |d: &Direction| match d {
        Direction::Rise => Some(true),
        Direction::Fall => Some(false),
        Direction::Change => None,
    };
    match &e.claim {
        Some(Claim::Change { direction, unit, .. }) => direction
            .as_ref()
            .and_then(told)
            .or_else(|| side(e, &if *unit == crate::model::ChangeAs::Times { Rat::one() } else { Rat::zero() })),
        Some(Claim::Movement { movement, .. }) => told(&movement.direction).or_else(|| side(e, &Rat::zero())),
        Some(Claim::Every { .. }) => steps(e),
        _ => None,
    }
}
/// The direction of every step of a series, when the claim is about all of them. One point may be left out: the first has
/// none before it, and without that exception the claim is not proved.
fn steps(e: &Entry) -> Option<bool> {
    let Some(Claim::Every { set, conditions }) = &e.claim else { return None };
    conditions.iter().filter(|_| set.except.len() <= 1).find_map(|c| match c {
        Condition::Previous { direction: Direction::Rise, .. } => Some(true),
        Condition::Previous { direction: Direction::Fall, .. } => Some(false),
        _ => None,
    })
}
/// The first side has more than the second, or less.
fn above(e: &Entry) -> Option<bool> {
    match &e.claim {
        Some(Claim::Compare { is, .. }) => match is {
            Relation::Greater => Some(true),
            Relation::Less => Some(false),
            _ => None,
        },
        Some(Claim::Difference { less, .. }) => side(e, &Rat::zero()).map(|more| more != *less),
        Some(Claim::Times { .. }) => side(e, &Rat::one()),
        _ => None,
    }
}
