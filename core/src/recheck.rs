//! Level-3 incremental recheck and revision propagation engine (`conformance/recheck.json`).
//!
//! Compares a recorded evaluation against a fresh evaluation, attributes exact causal provenance
//! (`claim`, `measures`, `data`, `engine`, `unknown`), detects engine drift (`E501`), decides whether
//! human meaning signatures keep or fall, and computes which passages/languages require editorial revision.
use crate::eval::{Evaluation, Verdict};
use crate::model::{Names, Record};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RecheckStatus {
    Same,
    Moved,
    Broken,
    Unsettled,
    Refused,
    Repaired,
    StillFailing,
    New,
    Gone,
    Drift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Claim,
    Measures,
    Data,
    Engine,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SignatureState {
    Keeps,
    Falls,
}

/// Snapshot of a claim's inputs and result (either previously recorded or freshly evaluated).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub verdict: Verdict,
    pub engine: String,
    /// Exact unrounded value + evidence signature (or `Record::result` if loaded from disk).
    pub exact: String,
    /// Prints (`claim`, `measures`, `data`), or `None` when a legacy record has no prints.
    pub prints: Option<Names>,
}

impl Snapshot {
    pub fn from_record(r: &Record) -> Self {
        Self {
            verdict: r.verdict,
            engine: r.engine.clone(),
            exact: r.result.clone().unwrap_or_default(),
            prints: (!r.prints.is_empty()).then(|| r.prints.clone()),
        }
    }
    pub fn from_eval(eval: &Evaluation, engine: impl Into<String>, exact: String, prints: Names) -> Self {
        Self { verdict: eval.verdict, engine: engine.into(), exact, prints: Some(prints) }
    }
}

/// What changed for a single claim on recheck.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecheckResult {
    pub status: RecheckStatus,
    pub causes: Vec<Cause>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Compare a previously recorded snapshot (`was`) with the current snapshot (`now`), or a parse refusal (`refused_code`).
pub fn compare(was: Option<&Snapshot>, now: Option<&Snapshot>, refused_code: Option<&str>) -> RecheckResult {
    let Some(old) = was else {
        return RecheckResult { status: RecheckStatus::New, causes: vec![], signature: None, error: None };
    };
    if let Some(code) = refused_code {
        return RecheckResult {
            status: RecheckStatus::Refused,
            causes: vec![],
            signature: Some(SignatureState::Falls),
            error: Some(code.to_owned()),
        };
    }
    let Some(cur) = now else {
        return RecheckResult { status: RecheckStatus::Gone, causes: vec![], signature: None, error: None };
    };

    let mut causes = vec![];
    match (&old.prints, &cur.prints) {
        (Some(op), Some(np)) => {
            if op.get("claim") != np.get("claim") {
                causes.push(Cause::Claim);
            }
            if op.get("measures") != np.get("measures") {
                causes.push(Cause::Measures);
            }
            if op.get("data") != np.get("data") {
                causes.push(Cause::Data);
            }
            if old.engine != cur.engine {
                causes.push(Cause::Engine);
            }
        }
        _ => causes.push(Cause::Unknown),
    }

    let same_answer = old.verdict == cur.verdict && old.exact == cur.exact;
    if causes.is_empty() && !same_answer && old.verdict != cur.verdict {
        return RecheckResult {
            status: RecheckStatus::Drift,
            causes: vec![],
            signature: Some(SignatureState::Keeps),
            error: Some("E501".into()),
        };
    }

    let status = match (old.verdict, cur.verdict) {
        (Verdict::True, Verdict::True) => {
            if same_answer {
                RecheckStatus::Same
            } else {
                RecheckStatus::Moved
            }
        }
        (Verdict::True, Verdict::False) => RecheckStatus::Broken,
        (Verdict::True, Verdict::Unproven) => RecheckStatus::Unsettled,
        (Verdict::False, Verdict::False) => RecheckStatus::StillFailing,
        (Verdict::False, Verdict::True) | (Verdict::Unproven, Verdict::True) => RecheckStatus::Repaired,
        (Verdict::False, Verdict::Unproven) => RecheckStatus::Unsettled,
        (Verdict::Unproven, Verdict::False) => RecheckStatus::Broken,
        (Verdict::Unproven, Verdict::Unproven) => {
            if same_answer {
                RecheckStatus::Same
            } else {
                RecheckStatus::Moved
            }
        }
    };

    let signature = match status {
        RecheckStatus::Same | RecheckStatus::Moved => {
            if causes.contains(&Cause::Claim) || causes.contains(&Cause::Unknown) {
                Some(SignatureState::Falls)
            } else {
                Some(SignatureState::Keeps)
            }
        }
        RecheckStatus::Drift => Some(SignatureState::Keeps),
        RecheckStatus::New | RecheckStatus::Gone => None,
        _ => Some(SignatureState::Falls),
    };

    RecheckResult { status, causes, signature, error: None }
}

/// Given which passages state or quote which claims, each passage's languages, and recheck statuses,
/// compute the exact map of `passage -> languages` that must be revised.
pub fn revise(
    states: &IndexMap<String, Vec<String>>,
    quotes: &IndexMap<String, Vec<String>>,
    languages: &IndexMap<String, Vec<String>>,
    statuses: &IndexMap<String, RecheckStatus>,
) -> IndexMap<String, Vec<String>> {
    let mut dirty: IndexSet<String> = IndexSet::new();
    for (claim_id, status) in statuses {
        let affects_stater = matches!(status, RecheckStatus::Broken | RecheckStatus::Unsettled | RecheckStatus::Refused);
        let affects_quoter =
            matches!(status, RecheckStatus::Broken | RecheckStatus::Unsettled | RecheckStatus::Refused | RecheckStatus::Gone);
        if affects_stater {
            for (passage, claims) in states {
                if claims.iter().any(|c| c == claim_id) {
                    dirty.insert(passage.clone());
                }
            }
        }
        if affects_quoter {
            for (passage, claims) in quotes {
                if claims.iter().any(|c| c == claim_id) {
                    dirty.insert(passage.clone());
                }
            }
        }
    }
    let mut out = IndexMap::new();
    for passage in dirty {
        if let Some(langs) = languages.get(&passage) {
            out.insert(passage, langs.clone());
        }
    }
    out
}
