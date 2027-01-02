//! Joins of one table to another, each row to one row at most.
use crate::{prints, rows::Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Declarative specification for a deterministic, bounded `N:1` / `1:1` equi-join (`left_key = right_key`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinSpec {
    pub left_key: String,
    pub right_key: String,
    pub right_prefix: String,
}

/// Materialized projection and combined canonical SHA-256 digest of a joined table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinProjection {
    pub rows: Vec<Row>,
    pub sha256: String,
}

/// Join `left` rows onto `right` lookup rows while enforcing strict uniqueness on `right_key`
/// (preventing quadratic/Cartesian blow-up inside formal verification).
pub fn join_tables(left: &[Row], right: &[Row], spec: &JoinSpec) -> Result<JoinProjection, String> {
    let mut lookup: HashMap<String, &Row> = HashMap::with_capacity(right.len());
    for (i, r) in right.iter().enumerate() {
        let Some(kval) = r.get(&spec.right_key) else {
            return Err(format!("join right row {i} missing key column {:?}", spec.right_key));
        };
        let key = prints::canonical_json(kval);
        if lookup.insert(key.clone(), r).is_some() {
            return Err(format!("join requires unique right key {:?}: duplicate key {key}", spec.right_key));
        }
    }

    let mut joined = Vec::with_capacity(left.len());
    let mut buf = String::new();
    for lrow in left {
        let mut out_row = lrow.clone();
        if let Some(lk) = lrow.get(&spec.left_key) {
            let key = prints::canonical_json(lk);
            if let Some(rrow) = lookup.get(&key) {
                for (col, val) in *rrow {
                    if col == &spec.right_key {
                        continue;
                    }
                    let target_col =
                        if spec.right_prefix.is_empty() { col.clone() } else { format!("{}{}", spec.right_prefix, col) };
                    if out_row.contains_key(&target_col) {
                        return Err(format!("join column collision on {target_col:?} (set right_prefix)"));
                    }
                    out_row.insert(target_col, val.clone());
                }
            }
        }
        buf.push_str(&prints::canonical_json(&serde_json::Value::Object(out_row.clone())));
        buf.push('\n');
        joined.push(out_row);
    }

    Ok(JoinProjection { rows: joined, sha256: prints::sha256(buf.as_bytes()) })
}
