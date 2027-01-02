//! Multi-source Belnap four-valued logic ($\mathcal{FOUR}$) and deterministic restricted table joins.
//!
//! Preserves `psefo/1`'s total polynomial guarantees while enabling multi-authority adjudication
//! (`Contradictory` / `Both` when rival authoritative tables conflict) and audited `N:1` / `1:1` joins.
use crate::{
    Verdict,
    book::{Book, Frozen, check},
};
use indexmap::IndexMap;
pub use psefo_core::join::{JoinProjection, JoinSpec, join_tables};
use serde::{Deserialize, Serialize};

/// Belnap four-valued truth lattice $\mathcal{FOUR} = \{\mathsf{True}, \mathsf{False}, \mathsf{Unproven}, \mathsf{Both}\}$.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict4 {
    True,
    False,
    Unproven,
    Both,
}

impl Verdict4 {
    pub fn from_k3(v: Verdict) -> Self {
        match v {
            Verdict::True => Self::True,
            Verdict::False => Self::False,
            Verdict::Unproven => Self::Unproven,
        }
    }

    /// Bilattice logical negation ($\neg\mathsf{True}=\mathsf{False}$, $\neg\mathsf{Unproven}=\mathsf{Unproven}$, $\neg\mathsf{Both}=\mathsf{Both}$).
    pub fn negate(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unproven => Self::Unproven,
            Self::Both => Self::Both,
        }
    }

    /// Bilattice truth-order meet ($\land_t$): False absorbs; True is identity; Both $\land_t$ Unproven = False? Wait:
    /// In Belnap's bilattice $\mathcal{FOUR}$, truth ordering $\le_t$ places False bottom, True top, and Unproven/Both
    /// incomparable in the middle ($\mathsf{Unproven} \land_t \mathsf{Both} = \mathsf{False}$, $\mathsf{Unproven} \lor_t \mathsf{Both} = \mathsf{True}$).
    pub fn truth_and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, x) | (x, Self::True) => x,
            (Self::Unproven, Self::Unproven) => Self::Unproven,
            (Self::Both, Self::Both) => Self::Both,
            (Self::Unproven, Self::Both) | (Self::Both, Self::Unproven) => Self::False,
        }
    }

    /// Bilattice truth-order join ($\lor_t$).
    pub fn truth_or(self, other: Self) -> Self {
        self.negate().truth_and(other.negate()).negate()
    }

    /// Bilattice information/knowledge join ($\oplus_k$): merges evidence from independent sources (`True` + `False` -> `Both`).
    pub fn knowledge_join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unproven, x) | (x, Self::Unproven) => x,
            (Self::Both, _) | (_, Self::Both) => Self::Both,
            (Self::True, Self::True) => Self::True,
            (Self::False, Self::False) => Self::False,
            (Self::True, Self::False) | (Self::False, Self::True) => Self::Both,
        }
    }

    /// Aggregate verdicts reported for the same claim across multiple independent authoritative datasets.
    pub fn from_sources(verdicts: impl IntoIterator<Item = Verdict>) -> Self {
        let mut acc = Self::Unproven;
        for v in verdicts {
            acc = acc.knowledge_join(Self::from_k3(v));
        }
        acc
    }
}

/// Multi-source adjudication record exposing both Belnap status and per-source evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiSourceVerdict {
    pub verdict4: Verdict4,
    pub contradictory: bool,
    pub by_source: IndexMap<String, Verdict>,
}

/// Evaluate a checked `Book` across multiple rival or corroborating frozen snapshots and adjudicate under $\mathcal{FOUR}$.
pub fn evaluate_multi_source(
    book: &Book,
    sources: &[(&str, &dyn Frozen)],
) -> Result<IndexMap<String, MultiSourceVerdict>, String> {
    if sources.is_empty() {
        return Err("at least one frozen data source is required for multi-source adjudication".into());
    }
    let mut per_claim: IndexMap<String, IndexMap<String, Verdict>> = IndexMap::new();
    for &(source_name, frozen) in sources {
        let (answers, _) = check(book, frozen)?;
        for (cid, eval) in answers {
            per_claim.entry(cid).or_default().insert(source_name.to_owned(), eval.verdict);
        }
    }
    let mut out = IndexMap::new();
    for (cid, by_source) in per_claim {
        let verdict4 = Verdict4::from_sources(by_source.values().copied());
        out.insert(cid, MultiSourceVerdict { verdict4, contradictory: verdict4 == Verdict4::Both, by_source });
    }
    Ok(out)
}
