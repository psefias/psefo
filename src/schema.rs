//! The shape of the tree, for its JSON Schema. What the engine adds to an entry is here; the rest are the types of the model.
use crate::{eval::Verdict, model::*};
use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

/// The tree of a Psefo book.
#[derive(Serialize, JsonSchema)]
pub struct Tree {
    #[schemars(extend("const" = "psefo/1"))]
    version: String,
    /// The language the book was written in.
    original: Option<String>,
    databases: IndexMap<String, Database>,
    /// Where frozen rows are kept outside the files.
    #[serde(skip_serializing_if = "Option::is_none")]
    sources: Option<IndexMap<String, Source>>,
    datasets: IndexMap<String, Dataset>,
    /// What runs before the queries that name it.
    preludes: IndexMap<String, String>,
    periods: IndexMap<String, Period>,
    universes: IndexMap<String, Universe>,
    measures: IndexMap<String, Measure>,
    terms: IndexMap<String, Term>,
    numbers: IndexMap<String, Statement>,
    /// Names with a number in them, which the texts say without a claim.
    #[serde(skip_serializing_if = "Option::is_none")]
    named: Option<Vec<String>>,
    /// The sorts of things that have a name of their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    kinds: Option<IndexMap<String, ThingKind>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relations: Option<IndexMap<String, Tie>>,
    /// How names are spoken. It is not in a published tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pronunciations: Option<IndexMap<String, Pronunciation>>,
    /// The steps a conclusion may take, with what they need and what follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    rules: Option<IndexMap<String, Rule>>,
    /// The things the texts name; the texts of the tree already have their words.
    #[serde(skip_serializing_if = "Option::is_none")]
    things: Option<IndexMap<String, Thing>>,
    /// The packages the texts import, with the SHA-256 of each: which version of them the words came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    packages: Option<IndexMap<String, String>>,
    /// What the book says of itself before its first page.
    #[serde(skip_serializing_if = "Option::is_none")]
    front: Option<Front>,
    /// The parts of the book and the sections outside them, in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    contents: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parts: Option<IndexMap<String, Part>>,
    /// The chapters, each with its psefos in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    sections: Option<IndexMap<String, Section>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    psefos: Option<IndexMap<String, crate::book::Prose>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    videos: Option<IndexMap<String, Video>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scenes: Option<IndexMap<String, crate::book::SceneNode>>,
    /// What the people who make the book keep of it, by kind and by name. It is not in a published tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    desk: Option<IndexMap<String, IndexMap<String, crate::desk::Lines>>>,
}
/// An entry, with what the engine recorded of it. A stale record has no check, evaluation nor signatures.
#[derive(Serialize, JsonSchema)]
struct Statement {
    #[serde(flatten)]
    entry: Entry,
    #[serde(skip_serializing_if = "Option::is_none")]
    record: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evaluation: Option<Answer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<Check>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signatures: Option<IndexMap<String, Signed>>,
}
#[derive(Serialize, JsonSchema)]
#[allow(dead_code)]
#[serde(rename_all = "lowercase")]
enum State {
    New,
    Recorded,
    Stale,
}
#[derive(Serialize, JsonSchema)]
struct Answer {
    verdict: Verdict,
    result: Option<String>,
}
/// `by` and `note` are not in a published tree.
#[derive(Serialize, JsonSchema)]
struct Check {
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    at: String,
    value: Value,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}
#[derive(Serialize, JsonSchema)]
struct Signed {
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    at: String,
    pair: String,
}

pub fn generate() -> String {
    format!("{:#}\n", schemars::schema_for!(Tree).to_value())
}

/// The evaluation map printed by `psefo check --json`.
pub type CheckOutput = IndexMap<String, crate::eval::Evaluation>;

pub fn generate_check() -> String {
    format!("{:#}\n", schemars::schema_for!(CheckOutput).to_value())
}
