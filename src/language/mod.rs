//! The human languages a text is written in, one file each: how it prints a day and a number, and the words that say more
//! than a number does. To add one: its file, its line in `ALL`, and its code in `spec/grammar.ebnf`.
mod de;
mod en;
mod es;
mod fr;
mod pt;

/// Every language, in the order they are shown.
pub(crate) const ALL: [&Language; 5] = [&pt::PT, &en::EN, &es::ES, &fr::FR, &de::DE];
/// Their codes, as a text writes them.
pub const CODES: [&str; ALL.len()] = {
    let mut out = [""; ALL.len()];
    let mut i = 0;
    while i < ALL.len() {
        out[i] = ALL[i].code;
        i += 1
    }
    out
};
pub fn is(code: &str) -> bool {
    CODES.contains(&code)
}
pub(crate) fn find(code: &str) -> Option<&'static Language> {
    ALL.into_iter().find(|l| l.code == code)
}
/// The same, or why it is none: `it` is not one of the languages that are here.
pub(crate) fn known(code: &str) -> Result<&'static Language, String> {
    find(code).ok_or_else(|| format!("\"{code}\" is not a language of the text: {}", CODES.join(", ")))
}

/// "National Statistics, Census, 2022, table 4709". None when the source does not speak the language.
pub(crate) fn cited(source: &crate::model::PublicSource, code: &str) -> Option<String> {
    let covers = crate::day::span(&source.covers, code).ok()?;
    let table =
        source.table.as_ref().map(|t| Some(format!(", {} {t}", find(code)?.table))).unwrap_or_else(|| Some(String::new()))?;
    Some(format!("{}, {}, {covers}{table}", source.institution.get(code)?, source.survey.get(code)?))
}

pub(crate) type List = &'static [&'static str];

pub(crate) struct Language {
    pub code: &'static str,
    /// Its name in English, for what the program answers.
    pub name: &'static str,
    /// The word before the number of a table: "table 4709".
    pub table: &'static str,
    pub dates: Dates,
    pub numbers: Numbers,
    pub places: Places,
    /// Superlatives, firsts, always and never, and causes.
    pub strong: List,
    /// What says every step of a series: "year after year".
    pub every_step: List,
    /// What draws a conclusion: "therefore".
    pub concludes: List,
    pub sizes: Sizes,
    pub bound: Bound,
}

/// The patterns have the names of their parts between braces.
pub(crate) struct Dates {
    pub months: [&'static str; 12],
    /// Only where `figures` has `{short}`.
    pub short_months: Option<[&'static str; 12]>,
    /// A day in full, of `{d}`, `{first}`, `{month}` and `{y}`.
    pub day: &'static str,
    /// What the first day of a month has after its number: "1º".
    pub first: &'static str,
    /// A month in full, of `{month}` and `{y}`.
    pub month: &'static str,
    /// From `{a}` to `{b}`.
    pub span: &'static str,
    /// A day in its short form, of `{dd}`, `{mm}`, `{yyyy}`, or `{short}`, `{d}` and `{y}`.
    pub figures: &'static str,
}

pub(crate) struct Numbers {
    /// What goes between the thousands.
    pub group: char,
    /// What goes before the decimals.
    pub mark: char,
    /// How many digits a number has for its thousands to be apart.
    pub group_from: usize,
    /// 10^3, 10^6, 10^9 and 10^12: of one, and of more.
    pub scale: [&'static str; 4],
    pub scales: [&'static str; 4],
    /// The plural starts at two ("1,9 milhão"), and not at anything but one.
    pub plural_from_two: bool,
    /// The scales that say one without the figure: "mil", and not "1 mil".
    pub alone: [bool; 4],
}

pub(crate) struct Places {
    /// "2nd"; the second value asks for the feminine.
    pub figures: fn(u64, bool) -> String,
    /// The first ten, masculine; or why there are none.
    pub words: Result<[&'static str; 10], &'static str>,
    pub feminine: fn(u64, &str) -> String,
    /// The masculine ones that change before a noun, so no slot prints them.
    pub shortened: &'static [u64],
}

/// The sizes said in words, and what is beside them.
pub(crate) struct Sizes {
    /// The words and the fraction they say.
    pub words: &'static [(&'static str, u64, u64)],
    /// What comes right before a size and says where the number is.
    pub above: List,
    pub below: List,
    pub almost: List,
    pub near: List,
    /// What makes it no size at all: "the first half".
    pub not: List,
    /// What makes it an amount or a length of time: "half a million".
    pub after: List,
    /// What may stand between "almost" and the size, and says nothing: "casi a la mitad", "fast um die Hälfte".
    pub articles: List,
}

/// What a word bound to a claim says, once the size words are out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    Rise,
    Fall,
    /// Each point of a series against the one before it.
    Steps,
    Highest,
    Lowest,
    More,
    Less,
    All,
    Nobody,
    Most,
}
/// The words that a claim may prove: `{growth: almost tripled}`.
pub(crate) struct Bound {
    pub words: &'static [(Word, List)],
    /// "Three times": the sizes from two to ten that a number word says.
    pub times: [&'static str; 9],
    /// Sizes that a text may say of something else, and that words bound to a claim say of it: "a third".
    pub sizes: &'static [(&'static str, u64, u64)],
    /// The places from the second on, as they come before a superlative.
    pub places: &'static [List],
    pub one_of: List,
    pub not: List,
    /// What says nothing by itself.
    pub small: List,
    /// "Not" may come after what it denies.
    pub denied_after: bool,
    /// "Second-largest" is "second largest".
    pub hyphens: bool,
    /// The place is in the word of the superlative: "zweitgrößte".
    pub joined: bool,
}
