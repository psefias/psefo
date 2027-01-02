//! Words that say a size: "more than a third", "almost double", "half". Every number of a sentence may be true and the word
//! not: "more than a third" beside 27.7%. A size is proved by a statement of its sentence that has it, as a limit
//! (`> 1/3`) or as the number it prints. A size that none has is a warning: it refuses nothing.
use crate::{
    language::List,
    model::{ChangeAs, Claim, Condition, CountAs, Entry, MoveUnit, Operand, Sign, Vocabulary},
    value::Rat,
};


#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// "a third".
    At,
    /// "about a third".
    Near,
    /// "more than a third".
    Above,
    /// "less than a third".
    Below,
    /// "almost a third".
    Almost,
}
/// A size said in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Size {
    pub word: &'static str,
    pub value: (u64, u64),
    pub side: Side,
}

impl Size {
    fn rat(&self) -> Rat {
        Rat::from_u64(self.value.0).div(&Rat::from_u64(self.value.1)).unwrap_or_else(Rat::one)
    }
    /// Whether the word is a fair one for the number. "More than half" is true of 62%, and a poor way to say 92%; "almost
    /// triple" is not 2.64 times.
    fn fits(&self, x: &Rat) -> bool {
        let size = self.rat();
        let part = |n: u64, of: u64| size.mul(&Rat::from_u64(n)).div(&Rat::from_u64(of)).unwrap_or_else(Rat::zero);
        match self.side {
            Side::At => part(98, 100) <= *x && *x <= part(102, 100),
            Side::Near => part(9, 10) <= *x && *x <= part(11, 10),
            Side::Above => size < *x && *x <= part(4, 3),
            Side::Below => part(3, 4) <= *x && *x < size,
            Side::Almost => part(9, 10) <= *x && *x < size,
        }
    }
    /// How a warning names it: with its side.
    pub fn said(&self) -> String {
        let side = match self.side {
            Side::At => "",
            Side::Near => " (near)",
            Side::Above => " (more than)",
            Side::Below => " (less than)",
            Side::Almost => " (almost)",
        };
        format!("{}{side}", self.word)
    }
}

/// The sizes a sentence says, from its words as `strong::words` gives them: small letters, one blank around each.
pub(crate) fn find(plain: &str, language: &str) -> Vec<Size> {
    // in French an article is written with its noun: "l'autre moitié", "la moitié"
    let mut out: Vec<_> =
        find_at(&plain.replace(" l'", " l' "), language, std::iter::empty()).into_iter().map(|(_, _, s)| s).collect();
    out.dedup();
    out
}
/// The same with where each one is, from the word that gives its side to its end. `more`: other words of a size.
pub(crate) fn find_at(
    plain: &str,
    language: &str,
    more: impl Iterator<Item = (&'static str, u64, u64)>,
) -> Vec<(usize, usize, Size)> {
    let Some(of) = crate::language::find(language).map(|l| &l.sizes) else { return vec![] };
    let mut out: Vec<(usize, usize, usize, Size)> = vec![];
    for (word, n, d) in of.words.iter().copied().chain(more) {
        for (at, _) in plain.match_indices(&format!(" {word} ")) {
            let mut before = plain[..at].trim_end();
            while let Some(rest) = of.articles.iter().find_map(|a| before.strip_suffix(a).filter(|r| r.ends_with(' '))) {
                before = rest.trim_end()
            }
            let has = |list: List| ends(before, list);
            let after = &plain[at + word.len() + 2..];
            if has(of.not).is_some() || of.after.iter().any(|a| after.starts_with(a)) {
                continue;
            }
            let sides = [(of.above, Side::Above), (of.below, Side::Below), (of.almost, Side::Almost), (of.near, Side::Near)];
            let (from, side) = sides.into_iter().find_map(|(l, s)| Some((has(l)?, s))).unwrap_or((at + 1, Side::At));
            out.push((at, from, at + 1 + word.len(), Size { word, value: (n, d), side }))
        }
    }
    out.sort_by_key(|(at, ..)| *at);
    out.into_iter().map(|(_, from, to, s)| (from, to, s)).collect()
}
/// Where the longest of these words starts, when a text ends with one.
fn ends(text: &str, list: List) -> Option<usize> {
    list.iter().filter_map(|w| text.strip_suffix(w).filter(|r| r.is_empty() || r.ends_with(' ')).map(str::len)).min()
}
/// Whether a text ends by saying the side of a size: "more than", "almost", "about".
pub(crate) fn opens(text: &str, language: &str) -> bool {
    let sides = crate::language::find(language).map(|l| [l.sizes.above, l.sizes.below, l.sizes.almost, l.sizes.near]);
    sides.is_some_and(|s| s.into_iter().any(|l| ends(text.trim_end(), l).is_some()))
}
/// Where the "almost" that ends a text starts.
pub(crate) fn almost(text: &str, language: &str) -> Option<usize> {
    ends(text.trim_end(), crate::language::find(language)?.sizes.almost)
}

/// Whether the statements of a sentence have the size: one of them, or two numbers of one measure, the one over the other.
pub fn proved(size: &Size, behind: &[&Entry], v: &Vocabulary) -> bool {
    let measured = |e: &Entry| match &e.claim {
        Some(Claim::Value { of, .. }) => Some((of.scalar.measure.clone(), e.exact_rat()?)),
        _ => None,
    };
    let numbers: Vec<_> = behind.iter().filter_map(|e| measured(e)).collect();
    let mut over = numbers.iter().enumerate().flat_map(|(i, (m, x))| {
        let others = numbers.iter().enumerate().filter(move |(j, (n, _))| i != *j && m == n);
        others.filter_map(move |(_, (_, y))| x.div(y))
    });
    behind.iter().any(|e| by_itself(size, e, v)) || over.any(|x| size.fits(&x))
}
/// Whether a statement has the size: a limit at it, or a number that the word describes.
fn by_itself(size: &Size, e: &Entry, v: &Vocabulary) -> bool {
    let size_is = size.rat();
    let fits = |x: &Rat| size.fits(x);
    let limit = |sign: Sign, x: &Rat| match (size.side, sign) {
        (Side::Above, Sign::Gt | Sign::Gte) | (Side::Below | Side::Almost, Sign::Lt | Sign::Lte) => *x == size_is || fits(x),
        (Side::At | Side::Near, _) | (_, Sign::Equals) => fits(x),
        _ => false,
    };
    if matches!(e.claim, Some(Claim::Most { .. })) && size.value == (1, 2) && size.side == Side::Above {
        return true;
    }
    let readings = |x: Rat| readings(e, v, x);
    // a number quoted as its source prints it: "40,5"
    let quoted =
        || e.value.as_ref()?.as_str().filter(|_| e.claim.is_none()).and_then(|t| Rat::parse_decimal(&t.replace(',', ".")));
    if e.exact_rat().or_else(quoted).is_some_and(|x| readings(x).iter().any(fits)) {
        return true;
    }
    let Some(claim) = &e.claim else { return false };
    let own = claim.limits().into_iter().flat_map(|b| b.given()).filter_map(|(s, o)| Some((s, operand(o)?)));
    if own.into_iter().any(|(s, x)| readings(x).iter().any(|x| limit(s, x))) {
        return true;
    }
    let mut inside = vec![];
    claim.conditions().iter().for_each(|c| limits(c, v, &mut inside));
    inside.iter().any(|(s, x)| limit(*s, x))
}
pub(crate) fn operand(o: &Operand) -> Option<Rat> {
    match o {
        Operand::Number(n) => Rat::from_f64(n.0),
        Operand::Exact { exact } => Rat::parse_decimal(exact),
        Operand::Ratio { ratio: (a, b) } => Rat::from_f64(a.0)?.div(&Rat::from_f64(b.0)?),
        _ => None,
    }
}
fn hundredth(x: &Rat) -> Rat {
    x.div(&Rat::from_u64(100)).unwrap_or_else(Rat::zero)
}
/// What a number of a statement may be as a size: 50% is a half; a rise of 100% is the double, and a fall of 50% leaves a
/// half; 6 of 12 cities are a half of them.
pub(crate) fn readings(e: &Entry, v: &Vocabulary, x: Rat) -> Vec<Rat> {
    let percent_of = |measure: &str| v.measures.get(measure).is_some_and(|m| m.unit == "%");
    let moved = |x: &Rat, falls: bool| {
        let part = hundredth(x);
        let change = if falls { part.abs().neg() } else { part.clone() };
        vec![part.abs(), Rat::one().add(&change)]
    };
    match &e.claim {
        Some(Claim::Share { .. } | Claim::Count { unit: Some(CountAs::Percent), .. }) => vec![hundredth(&x)],
        Some(Claim::Change { unit: ChangeAs::Percent, direction, .. }) => {
            moved(&x, matches!(direction, Some(crate::model::Direction::Fall)))
        }
        Some(Claim::Difference { unit: Some(CountAs::Percent), less, .. }) => moved(&x, *less),
        Some(Claim::Movement { unit: MoveUnit::Percent, .. }) => moved(&x, false),
        Some(Claim::Count { set, .. }) => {
            let size = v.universes.get(&set.over).and_then(|u| u.expected(set.scope.as_ref()));
            size.filter(|n| *n > 0 && set.subset.is_empty())
                .and_then(|n| x.div(&Rat::from_u64(n.saturating_sub(set.except.len() as u64).max(1))))
                .into_iter()
                .collect()
        }
        Some(Claim::Value { of, .. }) if percent_of(&of.scalar.measure) => vec![hundredth(&x)],
        // only the text says whether a quoted number is a percentage
        None => vec![hundredth(&x), x],
        _ => vec![x],
    }
}
fn limits(c: &Condition, v: &Vocabulary, out: &mut Vec<(Sign, Rat)>) {
    let mut put = |measure: &str, percent: bool, b: &crate::model::Bounds| {
        let percent = percent || v.measures.get(measure).is_some_and(|m| m.unit == "%");
        out.extend(
            b.given().filter_map(|(s, o)| Some((s, operand(o)?))).map(|(s, x)| (s, if percent { hundredth(&x) } else { x })),
        )
    };
    match c {
        Condition::Measured(m) => put(&m.scalar.measure, false, &m.bounds),
        Condition::Row { row } => row.iter().for_each(|m| put(&m.scalar.measure, false, &m.bounds)),
        Condition::Not { .. } | Condition::Previous { .. } | Condition::Change { .. } => {}
        Condition::And { and } => and.iter().for_each(|c| limits(c, v, out)),
        Condition::Or { or } => or.iter().for_each(|c| limits(c, v, out)),
        Condition::Term { term } => v.terms.get(term).into_iter().flat_map(|t| &t.conditions).for_each(|c| limits(c, v, out)),
    }
}
