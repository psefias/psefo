//! What a slot of the text prints: `{revenue in_billions 1}` in each language, from the claim it names. Exact arithmetic, and
//! a refusal where the claim does not decide the digits.
use crate::day;
use crate::model::{Bounds, Claim, Entry, Kind, OneOrMore, Operand, Sign, Vocabulary};
use crate::value::Rat;
use serde_json::Value;

/// The words a slot takes after the id of its claim. A number among them is the decimals to print.
pub const MODIFIERS: [&str; 14] = [
    "in_full",
    "in_thousands",
    "in_millions",
    "in_billions",
    "in_trillions",
    "compact",
    "as_percent",
    "signed",
    "abs",
    "lower_limit",
    "upper_limit",
    "place",
    "feminine",
    "in_words",
];
/// The most decimals a slot prints.
pub const MAX_DECIMALS: u32 = 6;

/// Why a slot prints nothing: a stable code and the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub why: String,
}
fn refuse<T>(why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal { code: "E210", why: why.into() })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scale {
    /// Ten to this power, with its word: thousand, million, billion, trillion.
    Power(u32),
    Compact,
    Percent,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Value,
    Day,
    Lower,
    Upper,
    Place,
}
struct Asked {
    what: What,
    scale: Option<Scale>,
    decimals: Option<u32>,
    signed: bool,
    abs: bool,
    feminine: bool,
    words: bool,
}

fn asked(modifiers: &str) -> Result<Asked, Refusal> {
    let mut a =
        Asked { what: What::Value, scale: None, decimals: None, signed: false, abs: false, feminine: false, words: false };
    let mut seen: Vec<&str> = vec![];
    for m in modifiers.split_whitespace() {
        if seen.contains(&m) {
            return refuse(format!("the slot modifier \"{m}\" is given twice"));
        }
        seen.push(m);
        let what = match m {
            "in_full" => Some(What::Day),
            "lower_limit" => Some(What::Lower),
            "upper_limit" => Some(What::Upper),
            "place" => Some(What::Place),
            _ => None,
        };
        if let Some(w) = what {
            if a.what != What::Value {
                return refuse("a slot prints one thing: a day, a limit or a place");
            }
            a.what = w;
            continue;
        }
        let scale = match m {
            "in_thousands" => Some(Scale::Power(3)),
            "in_millions" => Some(Scale::Power(6)),
            "in_billions" => Some(Scale::Power(9)),
            "in_trillions" => Some(Scale::Power(12)),
            "compact" => Some(Scale::Compact),
            "as_percent" => Some(Scale::Percent),
            _ => None,
        };
        if scale.is_some() {
            if a.scale.is_some() {
                return refuse("a slot has one scale");
            }
            a.scale = scale;
            continue;
        }
        match m {
            "signed" => a.signed = true,
            "abs" => a.abs = true,
            "feminine" => a.feminine = true,
            "in_words" => a.words = true,
            d if d.len() == 1 && d.bytes().all(|b| b.is_ascii_digit()) => {
                if a.decimals.is_some() {
                    return refuse("the decimals of a slot are given twice");
                }
                a.decimals = d.parse().ok().filter(|d| *d <= MAX_DECIMALS);
                if a.decimals.is_none() {
                    return refuse(format!("a slot prints at most {MAX_DECIMALS} decimals"));
                }
            }
            _ => {
                return Err(Refusal {
                    code: "E303",
                    why: format!("unknown slot modifier \"{m}\"; expected {} or the decimals to print", MODIFIERS.join(", ")),
                });
            }
        }
    }
    let numeric = a.scale.is_some() || a.decimals.is_some() || a.signed || a.abs;
    if a.what == What::Day && (numeric || a.feminine || a.words) {
        return refuse("cannot mix date modifier in_full with another modifier");
    }
    if a.what == What::Place && numeric {
        return refuse("a place in a ranking has no scale, sign or decimals");
    }
    if a.what != What::Place && (a.feminine || a.words) {
        return refuse("feminine and in_words go with place");
    }
    if a.signed && a.abs {
        return refuse("signed prints the sign and abs drops it: a slot takes one of them");
    }
    Ok(a)
}

/// A number of the text with how far the printed one may be from the true one.
struct Known {
    value: Rat,
    /// The decimals the claim proves; none when the value is exact.
    decimals: Option<u32>,
}

/// Prints what a slot says: the claim with that id, the words after the id, and the language of the text.
/// `{id}` alone, `modifiers` empty, prints the value with the decimals the claim proves.
pub fn print(entry: &Entry, modifiers: &str, language: &str) -> Result<String, Refusal> {
    let language = match day::LANGUAGES.iter().find(|l| Some(**l) == language.split('-').next()) {
        Some(l) => *l,
        None => return refuse(format!("\"{language}\" is not a language of the text: {}", day::LANGUAGES.join(", "))),
    };
    let a = asked(modifiers)?;
    // a claim that says one name (`is "Roraima"`) prints that name: it is what the claim proves
    let words = entry.value.as_ref().and_then(Value::as_str).or(match &entry.claim {
        Some(Claim::Value { text: Some(OneOrMore::One(name)), .. }) => Some(name),
        _ => None,
    });
    let date = words.filter(|d| entry.kind != Kind::Label && day::problem(d).is_none());
    let known = match a.what {
        What::Day => {
            let Some(d) = date else { return refuse("this is not a day: only a day is written in_full") };
            return day::long(d, language).or_else(refuse);
        }
        What::Place => {
            let Some(Claim::Rank { position, .. }) = &entry.claim else {
                return refuse("this states no place: only a claim \"is 2nd highest of …\" has one");
            };
            return place(*position, a.feminine, a.words, language);
        }
        What::Lower | What::Upper => limit(entry, a.what == What::Upper)?,
        What::Value => {
            if let Some(w) = words {
                if !modifiers.trim().is_empty() {
                    return refuse("this is not numeric: numeric slot modifiers only apply to numeric claims");
                }
                return date.map_or(Ok(w.to_owned()), |d| day::print(d, language).or_else(refuse));
            }
            let Some(value) = entry.exact_rat() else {
                return refuse("this is not numeric: it states a fact and prints no value");
            };
            Known { value, decimals: entry.decimals }
        }
    };
    if a.scale == Some(Scale::Percent) && percentage(entry) {
        return refuse("this is already a percentage: as_percent is for a fraction");
    }
    number(&known, &a, language)
}

/// Whether the claim says by itself that its number is a percentage.
fn percentage(e: &Entry) -> bool {
    use crate::model::{ChangeAs, CountAs, MoveUnit};
    matches!(
        &e.claim,
        Some(
            Claim::Share { .. }
                | Claim::Count { unit: Some(CountAs::Percent), .. }
                | Claim::Change { unit: ChangeAs::Percent, .. }
                | Claim::Difference { unit: Some(CountAs::Percent), .. }
                | Claim::Movement { unit: MoveUnit::Percent, .. }
        )
    ) || e.unit.as_deref() == Some("%")
}

fn limit(e: &Entry, upper: bool) -> Result<Known, Refusal> {
    let side = if upper { "upper" } else { "lower" };
    let given = |b: &Bounds| {
        let mut found = b.given().filter(|(s, _)| match s {
            Sign::Lt | Sign::Lte => upper,
            Sign::Gt | Sign::Gte => !upper,
            Sign::Equals => false,
        });
        found.next().map(|(_, o)| o.clone()).filter(|_| found.next().is_none())
    };
    let Some(o) = e.claim.as_ref().and_then(Claim::limits).and_then(given) else {
        return refuse(format!("this claim does not have one {side} limit"));
    };
    let value = match &o {
        Operand::Number(n) => Rat::from_f64(n.0),
        Operand::Exact { exact } => Rat::parse_decimal(exact),
        _ => None,
    };
    value.map_or_else(
        || refuse(format!("the {side} limit is not written as a number")),
        |value| Ok(Known { value, decimals: None }),
    )
}

/// The number, or the reason its digits are not decided.
fn number(k: &Known, a: &Asked, language: &str) -> Result<String, Refusal> {
    if a.abs && !k.value.is_neg() {
        return refuse(
            "abs drops a minus, and this value has none: a text that says a fall over a rise would pass. State the fall: \"fall in …\"",
        );
    }
    let value = k.value.abs();
    let own = k.decimals.unwrap_or_else(|| places(&value));
    let (power, decimals) = match a.scale {
        None => (0, a.decimals.unwrap_or(own)),
        Some(Scale::Percent) => (0, a.decimals.unwrap_or(own.saturating_sub(2))),
        Some(Scale::Power(p)) => (p, a.decimals.unwrap_or(1)),
        Some(Scale::Compact) => {
            let d = a.decimals.unwrap_or(1);
            let thousand = Rat::from_u64(1000);
            // 999 960 with one decimal is a million, not 1000.0 thousand
            let p = [0, 3, 6, 9, 12].into_iter().find(|p| *p == 12 || scaled(&value, *p).round(d) < thousand).unwrap_or(12);
            // below a thousand there is no scale: the value keeps its own decimals
            (p, if p == 0 { a.decimals.unwrap_or(own) } else { d })
        }
    };
    let shown = if a.scale == Some(Scale::Percent) { value.mul(&Rat::from_u64(100)) } else { scaled(&value, power) };
    let out = shown.round(decimals);
    if out.is_zero() && !value.is_zero() {
        return refuse(format!("the value is not zero and would print as 0 with {decimals} decimals: choose a smaller scale"));
    }
    if let Some(d) = k.decimals {
        // the claim proves the value to its last decimal: half of it, either way, must print the same digits
        let half = Rat::half_ulp(d);
        let half = if a.scale == Some(Scale::Percent) { half.mul(&Rat::from_u64(100)) } else { scaled(&half, power) };
        let step = Rat::half_ulp(decimals);
        if step < half {
            return refuse(format!("the claim proves {d} decimals, and the slot asks for digits after them"));
        }
        // the nearest value where the rounding turns, above or below
        let turn = if shown < out { out.sub(&step) } else { out.add(&step) };
        let away = if turn < shown { shown.sub(&turn) } else { turn.sub(&shown) };
        if away < half {
            return refuse(format!(
                "{} is itself rounded and lies where {decimals} decimals turn: rounding it again may print a wrong digit. State the claim with more decimals, or exact",
                k.value.format_fixed(d)
            ));
        }
    }
    let sign = match (k.value.is_neg(), a.signed, a.abs) {
        (true, _, false) => "-",
        (false, true, _) if !value.is_zero() => "+",
        _ => "",
    };
    Ok(match unit(power, &out, language) {
        // "mil", "mil millones": one of them is said without its figure
        Some((word, true)) if decimals == 0 => format!("{sign}{word}"),
        Some((word, _)) => format!("{sign}{} {word}", digits(&out.format_fixed(decimals), language)),
        None => format!("{sign}{}", digits(&out.format_fixed(decimals), language)),
    })
}
fn scaled(x: &Rat, power: u32) -> Rat {
    let down = Rat::parse_decimal(&format!("0.{:0>1$}", 1, power.max(1) as usize)).unwrap_or_else(Rat::one);
    if power == 0 { x.clone() } else { x.mul(&down) }
}
/// The decimals an exact value is written with.
fn places(x: &Rat) -> u32 {
    (0..crate::rules::MAX_DECIMALS).find(|d| x.round(*d) == *x).unwrap_or(crate::rules::MAX_DECIMALS)
}

/// The word of a scale, and whether one of it is said without the figure. Portuguese, Spanish, French and German name the
/// scales in their own way: 10^9 is "bilhão", "mil millones", "milliard", "Milliarde"; 10^12 is "trilhão", "billón".
fn unit(power: u32, n: &Rat, language: &str) -> Option<(&'static str, bool)> {
    let at = [3, 6, 9, 12].iter().position(|p| *p == power)?;
    let one = *n == Rat::one();
    // Portuguese and French: the plural starts at two (1,9 milhão); Spanish and German: at anything but one
    let single = match language {
        "pt" | "fr" => *n < Rat::from_u64(2),
        _ => one,
    };
    let pick = |s: [&'static str; 4], p: [&'static str; 4]| if single { s[at] } else { p[at] };
    let word = match language {
        "pt" => pick(["mil", "milhão", "bilhão", "trilhão"], ["mil", "milhões", "bilhões", "trilhões"]),
        "es" => pick(["mil", "millón", "mil millones", "billón"], ["mil", "millones", "mil millones", "billones"]),
        "fr" => pick(["mille", "million", "milliard", "billion"], ["mille", "millions", "milliards", "billions"]),
        "de" => pick(["Tausend", "Million", "Milliarde", "Billion"], ["Tausend", "Millionen", "Milliarden", "Billionen"]),
        _ => ["thousand", "million", "billion", "trillion"][at],
    };
    Some((word, one && (matches!((language, power), ("pt" | "es" | "fr", 3) | ("es", 9)))))
}

/// Digits written "-1234.50" as each language writes them. Spanish follows the Real Academia Española: a thin space from
/// five digits on, and the point as the decimal mark.
fn digits(plain: &str, language: &str) -> String {
    let (whole, tail) = plain.split_once('.').map_or((plain, None), |(w, t)| (w, Some(t)));
    let (group, mark, from) = match language {
        "pt" | "de" => ('.', ',', 4),
        "fr" => ('\u{202f}', ',', 4),
        "es" => ('\u{202f}', '.', 5),
        _ => (',', '.', 4),
    };
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && whole.len() >= from && (whole.len() - i).is_multiple_of(3) {
            out.push(group)
        }
        out.push(c)
    }
    if let Some(t) = tail {
        out.push(mark);
        out.push_str(t)
    }
    out
}

/// The masculine words of the first ten places.
const PLACES: [(&str, [&str; 10]); 4] = [
    ("pt", ["primeiro", "segundo", "terceiro", "quarto", "quinto", "sexto", "sétimo", "oitavo", "nono", "décimo"]),
    ("es", ["primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo", "noveno", "décimo"]),
    (
        "fr",
        ["premier", "deuxième", "troisième", "quatrième", "cinquième", "sixième", "septième", "huitième", "neuvième", "dixième"],
    ),
    ("en", ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"]),
];
fn place(n: u64, feminine: bool, words: bool, language: &str) -> Result<String, Refusal> {
    if !words {
        return Ok(match (language, feminine) {
            ("pt", false) => format!("{n}º"),
            ("pt", true) => format!("{n}ª"),
            ("es", false) => format!("{n}.º"),
            ("es", true) => format!("{n}.ª"),
            ("fr", false) if n == 1 => "1er".into(),
            ("fr", true) if n == 1 => "1re".into(),
            ("fr", _) => format!("{n}e"),
            ("de", _) => format!("{n}."),
            _ => crate::format::ordinal(n),
        });
    }
    let Some((_, list)) = PLACES.iter().find(|(l, _)| *l == language) else {
        return refuse("a German place changes its ending with the sentence: print it in figures, without in_words");
    };
    let Some(word) = usize::try_from(n).ok().and_then(|n| list.get(n.wrapping_sub(1))) else {
        return refuse(format!("the places written in words go to ten: print {n} in figures"));
    };
    if language == "es" && !feminine && (n == 1 || n == 3) {
        return refuse(format!(
            "Spanish writes \"{word}\" alone and shortens it before a noun: print it in figures, without in_words"
        ));
    }
    Ok(match (language, feminine) {
        ("pt" | "es", true) => format!("{}a", &word[..word.len() - 1]),
        ("fr", true) if n == 1 => "première".into(),
        _ => (*word).to_owned(),
    })
}

/// The slots of a text: the id and the words after it.
pub(crate) fn slots(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split('{').skip(1).filter_map(|x| x.split('}').next()).filter_map(|raw| {
        let raw = raw.trim();
        (!raw.is_empty()
            && !raw.starts_with('=')
            && crate::bound::bound(raw).is_none()
            && crate::parse::reference(raw).is_none()
            && crate::thing::chapter(raw).is_none())
        .then(|| raw.split_once(char::is_whitespace).map_or((raw, ""), |(id, m)| (id, m.trim())))
    })
}
/// The same, of an entry as `tree` gives it, in JSON: for the bindings. The refusal is "CODE: why".
pub fn print_json(entry: &str, modifiers: &str, language: &str) -> Result<String, String> {
    let e: Entry = serde_json::from_str(entry).map_err(|e| format!("not an entry of the tree: {e}"))?;
    print(&e, modifiers, language).map_err(|r| format!("{}: {}", r.code, r.why))
}
/// Why the first slot of a text that cannot be printed is refused. A slot with no modifier may only tie the text to a fact.
pub(crate) fn problem<'e>(
    text: &str,
    language: &str,
    vocabulary: &Vocabulary,
    entry: impl Fn(&str) -> Option<&'e Entry>,
) -> Option<Refusal> {
    if let Some(r) = crate::thing::problem(vocabulary, text, language, |id| entry(id).is_some()) {
        return Some(r);
    }
    if let Some(r) = crate::bound::problem(text, language, vocabulary, &entry) {
        return Some(r);
    }
    slots(text).filter(|(_, m)| !m.is_empty()).find_map(|(id, m)| {
        let named = |r: Refusal| Refusal { why: format!("{{{id} {m}}}: {}", r.why), ..r };
        match entry(id) {
            // an unknown id is told by who reads the ids
            None => asked(m).err().map(named),
            Some(Entry { claim: Some(Claim::Value { of, .. }), .. })
                if m.split_whitespace().any(|x| x == "as_percent")
                    && vocabulary.measures.get(&of.scalar.measure).is_some_and(|x| x.unit == "%") =>
            {
                Some(Refusal { code: "E210", why: format!("{{{id} {m}}}: {} is already in \"%\"", of.scalar.measure) })
            }
            // a language the engine has no words for: the modifiers are still read against the claim
            Some(e) => {
                let known = day::LANGUAGES.iter().any(|l| Some(*l) == language.split('-').next());
                print(e, m, if known { language } else { "en" }).err().map(named)
            }
        }
    })
}
