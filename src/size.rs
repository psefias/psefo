//! Words that say a size: "more than a third", "almost double", "half". Every number of a sentence may be true and the word
//! not: "more than a third" beside 27.7%. A size is proved by a statement of its sentence that has it, as a limit
//! (`> 1/3`) or as the number it prints. A size that none has is a warning: it refuses nothing.
use crate::{
    model::{ChangeAs, Claim, Condition, CountAs, Entry, MoveUnit, Operand, Sign, Vocabulary},
    value::Rat,
};

/// The words of a size and the fraction they say, by language.
type Sizes = &'static [(&'static str, u64, u64)];
const SIZES: [(&str, Sizes); 5] = [
    (
        "pt",
        &[
            ("metade", 1, 2),
            ("um terço", 1, 3),
            ("a terça parte", 1, 3),
            ("dois terços", 2, 3),
            ("um quarto", 1, 4),
            ("a quarta parte", 1, 4),
            ("três quartos", 3, 4),
            ("um quinto", 1, 5),
            ("dois quintos", 2, 5),
            ("três quintos", 3, 5),
            ("quatro quintos", 4, 5),
            ("um décimo", 1, 10),
            ("dobro", 2, 1),
            ("dobrou", 2, 1),
            ("dobraram", 2, 1),
            ("triplo", 3, 1),
            ("triplicou", 3, 1),
            ("triplicaram", 3, 1),
            ("quádruplo", 4, 1),
            ("quadruplicou", 4, 1),
            ("quadruplicaram", 4, 1),
        ],
    ),
    (
        "en",
        &[
            ("half", 1, 2),
            ("halved", 1, 2),
            ("one third", 1, 3),
            ("one-third", 1, 3),
            ("a third of", 1, 3),
            ("by a third", 1, 3),
            ("two thirds", 2, 3),
            ("two-thirds", 2, 3),
            ("one quarter", 1, 4),
            ("one-quarter", 1, 4),
            ("a quarter of", 1, 4),
            ("by a quarter", 1, 4),
            ("three quarters", 3, 4),
            ("three-quarters", 3, 4),
            ("one fifth", 1, 5),
            ("one-fifth", 1, 5),
            ("a fifth of", 1, 5),
            ("two fifths", 2, 5),
            ("two-fifths", 2, 5),
            ("one tenth", 1, 10),
            ("one-tenth", 1, 10),
            ("a tenth of", 1, 10),
            ("double", 2, 1),
            ("doubled", 2, 1),
            ("twice as", 2, 1),
            ("twice the", 2, 1),
            ("triple", 3, 1),
            ("tripled", 3, 1),
            ("quadruple", 4, 1),
            ("quadrupled", 4, 1),
        ],
    ),
    (
        "es",
        &[
            ("mitad", 1, 2),
            ("un tercio", 1, 3),
            ("la tercera parte", 1, 3),
            ("dos tercios", 2, 3),
            ("un cuarto", 1, 4),
            ("la cuarta parte", 1, 4),
            ("tres cuartos", 3, 4),
            ("tres cuartas partes", 3, 4),
            ("un quinto", 1, 5),
            ("la quinta parte", 1, 5),
            ("un décimo", 1, 10),
            ("la décima parte", 1, 10),
            ("doble", 2, 1),
            ("duplicó", 2, 1),
            ("duplicaron", 2, 1),
            ("triple", 3, 1),
            ("triplicó", 3, 1),
            ("triplicaron", 3, 1),
            ("cuádruple", 4, 1),
            ("cuadruplicó", 4, 1),
        ],
    ),
    (
        "fr",
        &[
            ("moitié", 1, 2),
            ("un tiers", 1, 3),
            ("d'un tiers", 1, 3),
            ("deux tiers", 2, 3),
            ("un quart", 1, 4),
            ("d'un quart", 1, 4),
            ("trois quarts", 3, 4),
            ("un cinquième", 1, 5),
            ("d'un cinquième", 1, 5),
            ("un dixième", 1, 10),
            ("d'un dixième", 1, 10),
            ("double", 2, 1),
            ("doublé", 2, 1),
            ("triple", 3, 1),
            ("triplé", 3, 1),
            ("quadruple", 4, 1),
            ("quadruplé", 4, 1),
        ],
    ),
    (
        "de",
        &[
            ("hälfte", 1, 2),
            ("halbiert", 1, 2),
            ("ein drittel", 1, 3),
            ("einem drittel", 1, 3),
            ("zwei drittel", 2, 3),
            ("ein viertel", 1, 4),
            ("einem viertel", 1, 4),
            ("drei viertel", 3, 4),
            ("ein fünftel", 1, 5),
            ("einem fünftel", 1, 5),
            ("ein zehntel", 1, 10),
            ("einem zehntel", 1, 10),
            ("doppelte", 2, 1),
            ("doppelt so", 2, 1),
            ("verdoppelt", 2, 1),
            ("verdoppelte", 2, 1),
            ("verdoppelten", 2, 1),
            ("dreifache", 3, 1),
            ("verdreifacht", 3, 1),
            ("verdreifachte", 3, 1),
            ("vierfache", 4, 1),
            ("vervierfacht", 4, 1),
        ],
    ),
];
type Before = &'static [&'static str];
/// What comes right before a size and says where the number is: above it, below it, right below it, near it, or that it is no size at all.
const BEFORE: [(&str, [Before; 5]); 5] = [
    (
        "pt",
        [
            &["mais de", "mais que", "mais do que", "mais do", "mais da", "acima de", "acima do", "acima da"],
            &["menos de", "menos que", "menos do que", "menos do", "menos da", "abaixo de", "abaixo do", "abaixo da"],
            &["quase"],
            &[
                "cerca de",
                "cerca do",
                "cerca da",
                "perto de",
                "perto do",
                "perto da",
                "por volta de",
                "em torno de",
                "aproximadamente",
            ],
            &["primeira", "segunda", "outra", "cada"],
        ],
    ),
    (
        "en",
        [
            &["more than", "over", "above"],
            &["less than", "fewer than", "under", "below"],
            &["almost", "nearly", "not quite"],
            &["about", "around", "roughly", "approximately", "close to", "some"],
            &["first", "second", "other", "and a", "each", "latter", "former"],
        ],
    ),
    (
        "es",
        [
            &["más de", "más del", "más que", "por encima de", "por encima del"],
            &["menos de", "menos del", "por debajo de"],
            &["casi"],
            &["cerca de", "cerca del", "alrededor de", "en torno a", "aproximadamente"],
            &["primera", "segunda", "otra", "cada"],
        ],
    ),
    (
        "fr",
        [
            &["plus de", "plus du", "plus que", "plus", "au-dessus de"],
            &["moins de", "moins du", "moins"],
            &["presque", "près de", "près du", "près"],
            &["environ", "autour de", "à peu près"],
            &["première", "seconde", "deuxième", "autre", "chaque"],
        ],
    ),
    (
        "de",
        [
            &["mehr als", "über"],
            &["weniger als", "unter"],
            &["fast", "beinahe", "knapp"],
            &["etwa", "rund", "ungefähr", "circa"],
            &["erste", "ersten", "zweite", "zweiten", "andere", "anderen"],
        ],
    ),
];
/// What makes the size an amount or a length of time: "half a million", "a quarter of a century".
const AFTER: [&str; 14] = [
    "a million",
    "a billion",
    "a century",
    "a dozen",
    "a decade",
    "of a century",
    "de século",
    "do século",
    "de hora",
    "de siglo",
    "del siglo",
    "de siècle",
    "du siècle",
    "jahrhundert",
];
/// An article between "more than" and the size says nothing.
const ARTICLES: [&str; 20] = [
    "o", "a", "um", "uma", "the", "el", "la", "un", "una", "le", "l'", "du", "d'", "die", "der", "das", "den", "dem", "zur",
    "one",
];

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
    let Some((_, sizes)) = SIZES.iter().find(|(l, _)| *l == language) else { return vec![] };
    let Some((_, [above, below, almost, near, not])) = BEFORE.iter().find(|(l, _)| *l == language) else { return vec![] };
    let mut out: Vec<(usize, usize, usize, Size)> = vec![];
    for (word, n, d) in sizes.iter().copied().chain(more) {
        for (at, _) in plain.match_indices(&format!(" {word} ")) {
            let mut before = plain[..at].trim_end();
            while let Some(rest) = ARTICLES.iter().find_map(|a| before.strip_suffix(a).filter(|r| r.ends_with(' '))) {
                before = rest.trim_end()
            }
            let has = |list: Before| ends(before, list);
            let after = &plain[at + word.len() + 2..];
            if has(not).is_some() || AFTER.iter().any(|a| after.starts_with(a)) {
                continue;
            }
            let sides = [(above, Side::Above), (below, Side::Below), (almost, Side::Almost), (near, Side::Near)];
            let (from, side) = sides.into_iter().find_map(|(l, s)| Some((has(l)?, s))).unwrap_or((at + 1, Side::At));
            out.push((at, from, at + 1 + word.len(), Size { word, value: (n, d), side }))
        }
    }
    out.sort_by_key(|(at, ..)| *at);
    out.into_iter().map(|(_, from, to, s)| (from, to, s)).collect()
}
/// Where the longest of these words starts, when a text ends with one.
fn ends(text: &str, list: Before) -> Option<usize> {
    list.iter().filter_map(|w| text.strip_suffix(w).filter(|r| r.is_empty() || r.ends_with(' ')).map(str::len)).min()
}
/// Whether a text ends by saying the side of a size: "more than", "almost", "about".
pub(crate) fn opens(text: &str, language: &str) -> bool {
    let sides = BEFORE.iter().find(|(l, _)| *l == language).map(|(_, [a, b, c, d, _])| [a, b, c, d]);
    sides.is_some_and(|s| s.into_iter().any(|l| ends(text.trim_end(), l).is_some()))
}
/// Where the "almost" that ends a text starts.
pub(crate) fn almost(text: &str, language: &str) -> Option<usize> {
    BEFORE.iter().find(|(l, _)| *l == language).and_then(|(_, [_, _, almost, ..])| ends(text.trim_end(), almost))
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
