//! The blocks of a book, a video and the people who make them. What a claim is, and its words, is in the core.
use indexmap::IndexMap;
pub use psefo_core::model::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Drawn {
    Line,
    /// The measures one on another, the parts of a whole.
    Area,
    /// Multiple measures stacked as bars, optionally normalized to 100%.
    StackedBars {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        normalized: bool,
    },
    /// Bars that may go above and below zero (variations / rises and falls).
    Diverging,
    /// Slope chart comparing two points (`from A to B`) across `over`.
    Slope,
    /// Distribution box plot (min, Q1, median, Q3, max) of rows grouped by `by`.
    Box,
    /// Waffle chart (100-unit grid of parts of a whole).
    Waffle {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        columns: Option<u32>,
    },
    /// Treemap of parts of a whole.
    Treemap,
    /// Choropleth map by state (`br-uf`) or municipality (`br-municipality`).
    Map(String),
    /// Proportional symbol map (`br-uf`, `br-municipality`).
    SymbolMap(String),
    /// Animated ranking bar race over a period column (`over`).
    Race,
    Beeswarm,
    Histogram {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bins: Option<u32>,
    },
    DotPlot,
    Donut,
    Pie,
    Marimekko,
    Sankey,
    BubbleMap(String),
    SpikeMap(String),
    Horizon,
    CalendarHeatmap,
    Scatter,
    Difference,
    Ridgeline,
    Pyramid,
    Pack,
    Partition,
    ParallelSets,
    Cartogram(String),
    Hexbin,
    Choropleth(String),
}
impl Drawn {
    /// Whether this form requires multiple measures (`a and b`) as parts of one whole or paired series.
    pub fn multi_measure(&self) -> bool {
        matches!(self, Self::Area | Self::StackedBars { .. } | Self::Marimekko | Self::Difference | Self::Pyramid | Self::Scatter)
    }
    /// Whether this form accepts multiple measures (`a and b`), including multi-series line charts.
    pub fn allows_multi_measure(&self) -> bool {
        self.multi_measure() || matches!(self, Self::Line)
    }
    /// Whether this form represents non-negative parts/counts (cannot draw values below zero).
    pub fn non_negative(&self) -> bool {
        matches!(
            self,
            Self::Area
                | Self::StackedBars { .. }
                | Self::Waffle { .. }
                | Self::Treemap
                | Self::Donut
                | Self::Pie
                | Self::Marimekko
                | Self::Pack
                | Self::Partition
        )
    }
    /// Geographic map name, if this figure is a map variant.
    pub fn map_name(&self) -> Option<&str> {
        match self {
            Self::Map(name)
            | Self::SymbolMap(name)
            | Self::BubbleMap(name)
            | Self::SpikeMap(name)
            | Self::Cartogram(name)
            | Self::Choropleth(name) => Some(name.as_str()),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Figure {
    #[serde(flatten)]
    pub scalar: Scalar,
    /// The other parts of the whole, of a figure drawn as area or stacked_bars.
    #[serde(default, rename = "and", skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Scalar>,
    /// How it is drawn, when the columns do not say it.
    #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Drawn>,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Value>,
    /// Where the classes of a map turn, in increasing order: a value equal to a limit is in the class above it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Num>,
    /// What the figure says of itself, by language; its numbers come from claims, as in the texts.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    /// Entities or categories emphasized visually in the figure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<String>,
    /// What the reader is told instead of the name of a column.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub words: IndexMap<String, Names>,
    /// Words of the data as each language says them.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
impl Figure {
    /// What it shows, in the order written.
    pub fn scalars(&self) -> impl Iterator<Item = &Scalar> {
        std::iter::once(&self.scalar).chain(&self.others)
    }
}
/// Official Psefia book types accepted in `book ... kind "..."`.
pub const BOOK_KINDS: [&str; 5] = ["ensaio-dados", "atlas-territorial", "guia-indicadores", "relatorio-tematico", "coletanea"];
/// Official output artifacts accepted in `book ... outputs "..."`.
pub const BOOK_OUTPUTS: [&str; 4] = ["cover", "html", "pdf", "epub"];

/// What a book says of itself before its first page: who made it, how it is sold, how it looks. Nothing of it is a claim, so
/// a number a reader is told here comes from one, as in the texts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct Front {
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub subtitle: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Names>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub series: Names,
    /// Its place in the series.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<u64>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub edition: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub license: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<Credit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colophon: Vec<Names>,
    /// What a shop says of it: one sentence, a paragraph and a list.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub hook: Names,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub blurb: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<Names>,
    /// The numbers a shop shows beside it, each from a claim.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<FrontFact>,
    /// Who it is written for.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub audience: Names,
    /// The words of the cover under the title.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub cover: Names,
    /// What the cover shows, for who does not see it.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub cover_alt: Names,
    /// Path to the vector cover art file (e.g. `cover/drawing.svg`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_art: Option<String>,
    /// Editorial book type (`ensaio-dados`, `atlas-territorial`, `guia-indicadores`, `relatorio-tematico`, `coletanea`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Output targets to build (`cover`, `html`, `pdf`, `epub`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
    /// Names of the tool that prints the book: its trim size, its style and the colour of its cover.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Credit {
    pub role: Names,
    pub names: Vec<String>,
}
/// A number a shop shows beside a book: `{cities}` and what it counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrontFact {
    pub value: Names,
    pub label: Names,
}
impl Front {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Everything a reader reads of it, and what each is.
    pub fn said(&self) -> Vec<(&'static str, &Names)> {
        let one = [("title", &self.title), ("subtitle", &self.subtitle), ("series", &self.series), ("edition", &self.edition)];
        let shop = [("license", &self.license), ("hook", &self.hook), ("blurb", &self.blurb), ("cover", &self.cover)];
        let mut out: Vec<_> = one.into_iter().chain(shop).filter(|(_, n)| !n.is_empty()).collect();
        out.extend(self.authors.iter().map(|n| ("author", n)));
        out.extend(self.credits.iter().map(|c| ("credit", &c.role)));
        out.extend(self.colophon.iter().map(|n| ("colophon", n)));
        out.extend(self.highlights.iter().map(|n| ("highlight", n)));
        out.extend(self.facts.iter().flat_map(|f| [("fact", &f.value), ("label of a fact", &f.label)]));
        out.extend([("audience", &self.audience), ("cover_alt", &self.cover_alt)].into_iter().filter(|(_, n)| !n.is_empty()));
        out
    }
}
/// Numbers side by side, each a statement of the psefo with its words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Panel {
    pub titles: Names,
    pub shows: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
/// A legal or institutional promise cited verbatim (`PromiseText` in books, `promise` in videos).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Promise {
    pub norm: Names,
    pub text: Names,
    pub scope: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub urn: Option<String>,
}
/// Proof badge state of an editorial verdict, cross-checked against its backing claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum VerdictState {
    Proved,
    Refuted,
    Pending,
    NotDisclosed,
}
impl VerdictState {
    pub const ALL: [(&str, Self); 4] =
        [("proved", Self::Proved), ("refuted", Self::Refuted), ("pending", Self::Pending), ("not_disclosed", Self::NotDisclosed)];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, s)| *s == self).map_or("", |(w, _)| w)
    }
}
/// An editorial verdict box bound to a verified claim or absence statement of the passage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EditorialVerdict {
    pub statement: Names,
    pub of: String,
    pub state: VerdictState,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub detail: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rule: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
}
/// One item in a `limits` block (what the data cannot establish, or a rule step).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LimitItem {
    pub claim: Names,
    pub reason: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub cue: Names,
}
/// What the data cannot say (`CannotClaim` in books, `limits` in videos).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Limits {
    pub titles: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub badge: Names,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steps: bool,
    pub items: Vec<LimitItem>,
}
/// Explicit sort order for `table of all` or `dossier of all`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableOrder {
    pub by: Scalar,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asc: bool,
}
/// What a column of a table shows: a measure of each row, or a column of the data printed as it is written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Shown {
    Measure(Scalar),
    Words(String),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableColumn {
    pub shows: Shown,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    /// `beside median`: the median of the entities of the dossier is shown with each value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<Beside>,
    pub titles: Names,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Beside {
    Median,
}
/// `with total of all cities in region "N" pt "Norte"`: the same columns, over another set of the universe of the table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableTotal {
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    pub titles: Names,
}
/// A cell of a written row: a claim of the psefo, or words in each language, which may have slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum WrittenCell {
    Claim(String),
    Said(Names),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WrittenRow {
    pub titles: Names,
    pub cells: Vec<WrittenCell>,
}
/// The rows of a `table of claims` or a `table of words`. Every row has a cell for each column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Written {
    /// Whether the cells are words, and not claims.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words: bool,
    /// The head over the titles of the rows.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub labels: Names,
    pub columns: Vec<Names>,
    pub rows: Vec<WrittenRow>,
}
/// A table of the entities of a universe, or of rows that are written. Its numbers are read from the frozen rows: none is typed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Table {
    pub titles: Names,
    /// The universe of its rows; none when the rows are written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub over: String,
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    /// The first (or last) rows, in order; without it, all of them in the order of the data (or `order`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Top>,
    /// Explicit ordering of all rows by a measure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<TableOrder>,
    /// The reader opens one row at a time: the keys of the rows shown first, the one it opens with before the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<Vec<Value>>,
    /// Render as a visual ranking table with inline bars (`RankingTable`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranking: bool,
    /// Entities emphasized in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<Value>,
    /// Computed summary total row (`with total pt "Total" en "Total"`).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub total: Names,
    /// Rows with the total of other sets, before the total of the table: a subtotal, or the whole beside a part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub totals: Vec<TableTotal>,
    pub columns: Vec<TableColumn>,
    /// Rows written one by one, of claims or of words, in the place of the entities of a universe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<Written>,
    /// Words of the data as each language says them.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
impl Table {
    /// The sentences it says: its title, its note, and the words of its written rows.
    pub fn sentences(&self) -> impl Iterator<Item = &Names> {
        let rows = self.written.iter().filter(|w| w.words).flat_map(|w| &w.rows);
        let cells = rows.flat_map(|r| {
            std::iter::once(&r.titles).chain(r.cells.iter().filter_map(|c| match c {
                WrittenCell::Said(n) => Some(n),
                WrittenCell::Claim(_) => None,
            }))
        });
        [&self.titles, &self.note].into_iter().chain(cells)
    }
}
/// A parametric profile template instantiated for every entity of a universe (e.g. municipality atlas or MP profiles).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Dossier {
    pub titles: Names,
    pub over: String,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Top>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<TableOrder>,
    /// Entities offered first to the reader.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first: Vec<Value>,
    /// Scalar fields and word columns displayed in each entity profile.
    pub fields: Vec<TableColumn>,
    /// Per-entity figures filtered automatically by the entity key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Passage {
    /// The heading printed over it.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub entries: IndexMap<String, Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Table>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promises: Vec<Promise>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verdicts: Vec<EditorialVerdict>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limits>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dossiers: Vec<Dossier>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub texts: IndexMap<String, String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Section {
    /// What it is, when it is not a chapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    /// What the chapter asks, printed where it opens.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub question: Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
}
/// A section that is not a chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Presentation,
    Method,
    Appendix,
}
impl Role {
    pub const ALL: [(&str, Role); 3] =
        [("presentation", Role::Presentation), ("method", Role::Method), ("appendix", Role::Appendix)];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, r)| *r == self).map_or("", |(w, _)| w)
    }
}
/// Official video aspect ratios accepted in `video ... format "..."`.
pub const VIDEO_FORMATS: [&str; 4] = ["9:16", "4:5", "1:1", "16:9"];
/// Official 27 Brazilian federation units (UFs) accepted in `municipal_map`.
pub const BR_UFS: [&str; 27] = [
    "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE", "PI", "PR", "RJ", "RN", "RO",
    "RR", "RS", "SC", "SE", "SP", "TO",
];

/// Video narration configuration: explicit silent pacing (`none`) or synthesized voice (`voice`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoNarration {
    None {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wpm: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<Num>,
    },
    Voice {
        provider: String,
        model: String,
        voice: String,
        pace: Num,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    },
}

/// Optional reference from a `video` to an associated `book` (for `cta` inheritance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct VideoBookRef {
    pub book: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<Num>,
}

/// Top-level `video` block mirroring `book`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Video {
    pub written_in: String,
    pub format: String,
    pub fps: u32,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<VideoBookRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narration: Option<VideoNarration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
}

/// All 18 video scene kinds (1:1 parity with `SCENE_TYPES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    Hook,
    Promise,
    Headline,
    Number,
    Map,
    MunicipalMap,
    City,
    Ranking,
    Method,
    Verdict,
    Limits,
    Chart,
    Trace,
    Windows,
    Chat,
    Terminal,
    Cta,
    Closing,
}
impl SceneKind {
    pub const ALL: [(&str, Self); 18] = [
        ("hook", Self::Hook),
        ("promise", Self::Promise),
        ("headline", Self::Headline),
        ("number", Self::Number),
        ("map", Self::Map),
        ("municipal_map", Self::MunicipalMap),
        ("city", Self::City),
        ("ranking", Self::Ranking),
        ("method", Self::Method),
        ("verdict", Self::Verdict),
        ("limits", Self::Limits),
        ("chart", Self::Chart),
        ("trace", Self::Trace),
        ("windows", Self::Windows),
        ("chat", Self::Chat),
        ("terminal", Self::Terminal),
        ("cta", Self::Cta),
        ("closing", Self::Closing),
    ];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| w)
    }
    pub fn is_data_scene(self) -> bool {
        matches!(self, Self::Chart | Self::Map | Self::MunicipalMap | Self::Ranking | Self::Method | Self::Headline | Self::City)
    }
}

/// Callout synchronized to a caption cue word inside a `method` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneCallout {
    pub text: Names,
    pub cue: Names,
}

/// Pin/marker on a `municipal_map` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneMark {
    pub code: String,
    pub label: Names,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub emphasis: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<(Num, Num)>,
}

/// Step kind inside a `trace` scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TraceStepKind {
    Number,
    Query,
    Table,
    Source,
    Version,
}
impl TraceStepKind {
    pub const ALL: [(&str, Self); 5] = [
        ("number", Self::Number),
        ("query", Self::Query),
        ("table", Self::Table),
        ("source", Self::Source),
        ("version", Self::Version),
    ];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| w)
    }
}

/// One provenance step inside a `trace` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneTraceStep {
    pub kind: TraceStepKind,
    pub label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_dataset: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub text: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}

/// Book call-to-action payload inside a `cta` scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneCta {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_book: bool,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub book_title: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub book_subtitle: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<Num>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub offer: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub button: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub hint: Names,
}

/// Top-level `scene` block mirroring `psefo` for video timelines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Scene {
    pub kind: SceneKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<Num>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub kicker: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub lead: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub entries: IndexMap<String, Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promise: Option<Promise>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<EditorialVerdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    // headline / number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub highlight: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub comparison_text: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub comparison_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    // map / municipal_map
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_style: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<SceneMark>,
    // city
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_in: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub example: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub before_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub after_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    // ranking / chart
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub options: IndexMap<String, String>,
    // method
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whole: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub part_name: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rest_name: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callouts: Vec<SceneCallout>,
    // trace / windows / chat / terminal / cta / closing
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace_steps: Vec<SceneTraceStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub header: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub question: Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cta: Option<SceneCta>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub closing_cta: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub prompt: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub signature: Names,
    /// Spoken/caption text by language.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub captions: IndexMap<String, String>,
}
impl Scene {
    pub fn new(kind: SceneKind) -> Self {
        Self {
            kind,
            duration: None,
            kicker: Names::new(),
            title: Names::new(),
            lead: Names::new(),
            note: Names::new(),
            entries: IndexMap::new(),
            figures: vec![],
            panels: vec![],
            promise: None,
            verdict: None,
            limits: None,
            value: None,
            highlight: Names::new(),
            label: Names::new(),
            comparison: None,
            comparison_text: Names::new(),
            comparison_label: Names::new(),
            delta: None,
            uf: None,
            threshold: None,
            zoom: None,
            marks_count: None,
            map_style: None,
            marks: vec![],
            entity_key: None,
            entity_in: None,
            example: Names::new(),
            before: None,
            before_label: Names::new(),
            after: None,
            after_label: Names::new(),
            change: None,
            count: None,
            options: IndexMap::new(),
            part: None,
            whole: vec![],
            part_name: Names::new(),
            rest_name: Names::new(),
            form: None,
            callouts: vec![],
            trace_steps: vec![],
            windows: vec![],
            header: Names::new(),
            question: Names::new(),
            lines: vec![],
            cta: None,
            closing_cta: Names::new(),
            prompt: Names::new(),
            signature: Names::new(),
            captions: IndexMap::new(),
        }
    }
}

/// Sections under one title.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Part {
    pub titles: Names,
    pub contains: Vec<String>,
}

/// What a block `ask` asks.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Question {
    /// A claim with a place left open: see `ask::open`.
    One(Entry),
    /// Who is in each place, from one to another, with the value that puts them there and the other measures asked.
    Places { set: Set, by: By, order: Order, from: u64, to: u64, decimals: Option<u32>, with: Vec<Scalar> },
    /// The value of each entity of a set, by one measure or by many.
    Each { scalars: Vec<Scalar>, set: Set, decimals: Option<u32> },
}
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Body {
    Defaults {
        source: Option<String>,
        by: Option<String>,
    },
    Import {
        path: String,
    },
    /// An import of a package, by its name; the block has it.
    Package(std::sync::Arc<crate::pack::Import>),
    /// This text is a package.
    Manifest(Manifest),
    /// This text is the index of a package: the SHA-256 of each version that was published.
    Index(IndexMap<String, Release>),
    Section(Section),
    Part(Part),
    Psefo(Passage),
    Video(Video),
    Scene(Box<Scene>),
    Period(Period),
    Universe(Universe),
    Measure(Measure),
    Term(Term),
    /// Names with a number in them, which is part of the name.
    Named(Vec<String>),
    Kind(ThingKind),
    Relation(Tie),
    Pronunciation(Pronunciation),
    Thing(Thing),
    Series(std::sync::Arc<Series>),
    Rule(Rule),
    Entry(Entry),
    Ask(Question),
    Database(Database),
    Source(Source),
    Dataset(Dataset),
    Record(Record),
    Book {
        original: String,
        front: Box<Front>,
        /// Its parts and the sections outside them, in order.
        contains: Vec<String>,
    },
    /// What runs before a query that says `after` its name.
    Prelude {
        sql: String,
    },
    /// What the people who make the book keep of it.
    Desk(crate::desk::Desk),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub body: Body,
    pub comments: Vec<String>,
    pub line: usize,
    /// The print of a claim as it is written, for who has no data to read its names with.
    pub written: Option<String>,
    /// The entities it names, by universe, with their keys.
    pub entities: IndexMap<String, Filter>,
    /// The same two of every claim written inside it, in a psefo or in a scene.
    pub inside: IndexMap<String, (String, IndexMap<String, Filter>)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub trailing: Vec<String>,
}
/// What blocks define, put in a vocabulary.
pub(crate) fn define<'a>(v: &mut Vocabulary, blocks: impl IntoIterator<Item = &'a Block>) {
    let mut taken: Vec<*const Vocabulary> = vec![];
    for b in blocks {
        match &b.body {
            Body::Period(x) => {
                v.periods.insert(b.id.clone(), x.clone());
            }
            Body::Universe(x) => {
                v.universes.insert(b.id.clone(), x.clone());
            }
            Body::Measure(x) => {
                v.measures.insert(b.id.clone(), x.clone());
            }
            Body::Term(x) => {
                v.terms.insert(b.id.clone(), x.clone());
            }
            // the same import of another text brings nothing new
            Body::Package(x) => {
                let words = std::sync::Arc::as_ptr(&x.words);
                if !taken.contains(&words) {
                    taken.push(words);
                    v.extend(&x.words)
                }
            }
            Body::Kind(x) => {
                v.kinds.insert(b.id.clone(), x.clone());
            }
            Body::Relation(x) => {
                v.relations.insert(b.id.clone(), x.clone());
            }
            Body::Pronunciation(x) => {
                v.pronunciations.insert(b.id.clone(), x.clone());
            }
            Body::Thing(x) => {
                v.things.insert(b.id.clone(), std::sync::Arc::new(x.clone()));
            }
            Body::Series(x) => v.add_series(&b.id, x.clone()),
            Body::Rule(x) => {
                v.rules.insert(b.id.clone(), x.clone());
            }
            Body::Named(x) => v.named.extend(x.iter().filter(|n| !v.named.contains(n)).cloned().collect::<Vec<_>>()),
            _ => {}
        }
    }
}
impl Document {
    pub fn vocabulary(&self) -> Vocabulary {
        let mut v = Vocabulary::default();
        define(&mut v, &self.blocks);
        v
    }
    /// What it declares, without what it imports.
    pub(crate) fn declared(&self) -> Vocabulary {
        let mut v = Vocabulary::default();
        define(&mut v, self.blocks.iter().filter(|b| !matches!(b.body, Body::Package(_))));
        v
    }
    /// The language the book or video was written in.
    pub fn original(&self) -> Option<&str> {
        self.blocks.iter().find_map(|b| match &b.body {
            Body::Book { original, .. } => Some(original.as_str()),
            Body::Video(v) => Some(v.written_in.as_str()),
            _ => None,
        })
    }
    pub fn preludes(&self) -> IndexMap<&str, &str> {
        self.blocks
            .iter()
            .filter_map(|b| if let Body::Prelude { sql } = &b.body { Some((b.id.as_str(), sql.as_str())) } else { None })
            .collect()
    }
    pub fn databases(&self) -> IndexMap<&str, &Database> {
        self.blocks.iter().filter_map(|b| if let Body::Database(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn desk(&self) -> Vec<(&str, &crate::desk::Desk)> {
        self.blocks.iter().filter_map(|b| if let Body::Desk(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn sources(&self) -> IndexMap<&str, &Source> {
        self.blocks.iter().filter_map(|b| if let Body::Source(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn datasets(&self) -> IndexMap<&str, &Dataset> {
        self.blocks.iter().filter_map(|b| if let Body::Dataset(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    /// The print of every claim as it is written, the ones inside a psefo or a scene too.
    pub fn written(&self) -> IndexMap<&str, &str> {
        let own = self.blocks.iter().filter_map(|b| Some((b.id.as_str(), b.written.as_deref()?)));
        let inside = self.blocks.iter().flat_map(|b| &b.inside).map(|(id, (w, _))| (id.as_str(), w.as_str()));
        own.chain(inside).collect()
    }
    pub fn questions(&self) -> IndexMap<&str, &Question> {
        self.blocks.iter().filter_map(|b| if let Body::Ask(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn records(&self) -> IndexMap<&str, &Record> {
        self.blocks.iter().filter_map(|b| if let Body::Record(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn front(&self) -> Option<&Front> {
        self.blocks.iter().find_map(|b| if let Body::Book { front, .. } = &b.body { Some(&**front) } else { None })
    }
    pub fn contents(&self) -> &[String] {
        self.blocks
            .iter()
            .find_map(|b| if let Body::Book { contains, .. } = &b.body { Some(&contains[..]) } else { None })
            .unwrap_or(&[])
    }
    pub fn parts(&self) -> IndexMap<&str, &Part> {
        self.blocks.iter().filter_map(|b| if let Body::Part(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn sections(&self) -> IndexMap<&str, &Section> {
        self.blocks.iter().filter_map(|b| if let Body::Section(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn psefos(&self) -> IndexMap<&str, &Passage> {
        self.blocks.iter().filter_map(|b| if let Body::Psefo(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn videos(&self) -> IndexMap<&str, &Video> {
        self.blocks.iter().filter_map(|b| if let Body::Video(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn scenes(&self) -> IndexMap<&str, &Scene> {
        self.blocks
            .iter()
            .filter_map(|b| if let Body::Scene(x) = &b.body { Some((b.id.as_str(), x.as_ref())) } else { None })
            .collect()
    }
    /// The entries, with the defaults written above them.
    pub fn entries(&self) -> IndexMap<String, Entry> {
        let mut out = IndexMap::new();
        let mut defaults: (Option<String>, Option<String>) = (None, None);
        for b in &self.blocks {
            match &b.body {
                Body::Defaults { source, by } => defaults = (source.clone(), by.clone()),
                Body::Entry(e) => {
                    let mut e = e.clone();
                    if e.claim.is_some() || e.query.is_some() {
                        e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                        e.by = e.by.or_else(|| defaults.1.clone())
                    }
                    out.insert(b.id.clone(), e);
                }
                Body::Psefo(p) => {
                    for (id, e) in &p.entries {
                        let mut e = e.clone();
                        if e.claim.is_some() || e.query.is_some() {
                            e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                            e.by = e.by.or_else(|| defaults.1.clone())
                        }
                        out.insert(id.clone(), e);
                    }
                }
                Body::Scene(s) => {
                    for (id, e) in &s.entries {
                        let mut e = e.clone();
                        if e.claim.is_some() || e.query.is_some() {
                            e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                            e.by = e.by.or_else(|| defaults.1.clone())
                        }
                        out.insert(id.clone(), e);
                    }
                }
                _ => {}
            }
        }
        out
    }
}
