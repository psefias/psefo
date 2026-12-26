//! RFC 6962 / RFC 9162 domain-separated Merkle Hash Tree (SHA-256).
//!
//! - Leaf hash: `SHA-256(0x00 || data)`
//! - Internal node hash: `SHA-256(0x01 || left || right)`
//! - Empty tree root: `SHA-256("")`
//! - Supports exact $O(\log N)$ inclusion proofs and append-only consistency proofs.
use sha2::{Digest, Sha256};

pub type Hash32 = [u8; 32];

/// Compute RFC 6962 leaf hash `SHA-256(0x00 || payload)`.
pub fn hash_leaf(payload: &[u8]) -> Hash32 {
    let mut h = Sha256::new();
    h.update([0x00]);
    h.update(payload);
    h.finalize().into()
}

/// Compute RFC 6962 interior node hash `SHA-256(0x01 || left || right)`.
pub fn hash_children(left: &Hash32, right: &Hash32) -> Hash32 {
    let mut h = Sha256::new();
    h.update([0x01]);
    h.update(left);
    h.update(right);
    h.finalize().into()
}

/// Compute RFC 6962 empty tree hash `SHA-256("")`.
pub fn empty_root() -> Hash32 {
    Sha256::digest([]).into()
}

/// Largest power of two strictly smaller than `n` (requires `n >= 2`).
fn largest_power_of_two_less_than(n: usize) -> usize {
    debug_assert!(n >= 2);
    1usize << (usize::BITS - 1 - (n - 1).leading_zeros())
}

/// Compute the RFC 6962 Merkle Tree Hash `MTH(D[0..n])` over pre-hashed leaves.
pub fn merkle_root(leaves: &[Hash32]) -> Hash32 {
    match leaves.len() {
        0 => empty_root(),
        1 => leaves[0],
        n => {
            let k = largest_power_of_two_less_than(n);
            let left = merkle_root(&leaves[..k]);
            let right = merkle_root(&leaves[k..]);
            hash_children(&left, &right)
        }
    }
}

/// Compute the RFC 6962 §2.1.1 audit inclusion path `PATH(index, D[0..n])` (ordered leaf-to-root).
pub fn inclusion_proof(leaves: &[Hash32], index: usize) -> Result<Vec<Hash32>, String> {
    let n = leaves.len();
    if n == 0 || index >= n {
        return Err(format!("leaf index {index} out of bounds for tree size {n}"));
    }
    let mut path = Vec::new();
    collect_inclusion(leaves, index, &mut path);
    Ok(path)
}

fn collect_inclusion(leaves: &[Hash32], index: usize, out: &mut Vec<Hash32>) {
    let n = leaves.len();
    if n <= 1 {
        return;
    }
    let k = largest_power_of_two_less_than(n);
    if index < k {
        collect_inclusion(&leaves[..k], index, out);
        out.push(merkle_root(&leaves[k..]));
    } else {
        collect_inclusion(&leaves[k..], index - k, out);
        out.push(merkle_root(&leaves[..k]));
    }
}

/// Verify an RFC 6962 §2.1.1 inclusion proof against `expected_root`.
pub fn verify_inclusion(leaf_hash: &Hash32, index: usize, tree_size: usize, proof: &[Hash32], expected_root: &Hash32) -> bool {
    if tree_size == 0 || index >= tree_size {
        return false;
    }
    let mut fn_idx = index;
    let mut sn = tree_size - 1;
    let mut r = *leaf_hash;
    for p in proof {
        if sn == 0 {
            return false;
        }
        if (fn_idx & 1) == 1 || fn_idx == sn {
            r = hash_children(p, &r);
            while (fn_idx & 1) == 0 && fn_idx != 0 {
                fn_idx >>= 1;
                sn >>= 1;
            }
        } else {
            r = hash_children(&r, p);
        }
        fn_idx >>= 1;
        sn >>= 1;
    }
    sn == 0 && &r == expected_root
}

/// Compute the RFC 6962 §2.1.2 consistency proof `PROOF(old_size, D[0..new_size])`.
pub fn consistency_proof(leaves: &[Hash32], old_size: usize) -> Result<Vec<Hash32>, String> {
    let new_size = leaves.len();
    if old_size == 0 || old_size > new_size {
        return Err(format!("invalid consistency bounds: old_size={old_size}, new_size={new_size}"));
    }
    if old_size == new_size {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    subproof(old_size, leaves, true, &mut out);
    Ok(out)
}

fn subproof(m: usize, leaves: &[Hash32], complete: bool, out: &mut Vec<Hash32>) {
    let n = leaves.len();
    if m == n {
        if !complete {
            out.push(merkle_root(leaves));
        }
        return;
    }
    let k = largest_power_of_two_less_than(n);
    if m <= k {
        subproof(m, &leaves[..k], complete, out);
        out.push(merkle_root(&leaves[k..]));
    } else {
        subproof(m - k, &leaves[k..], false, out);
        out.push(merkle_root(&leaves[..k]));
    }
}

/// Verify an RFC 6962 §2.1.2 / RFC 9162 §2.1.4.2 append-only consistency proof.
pub fn verify_consistency(old_size: usize, new_size: usize, old_root: &Hash32, new_root: &Hash32, proof: &[Hash32]) -> bool {
    if old_size == 0 || old_size > new_size {
        return false;
    }
    if old_size == new_size {
        return proof.is_empty() && old_root == new_root;
    }
    if proof.is_empty() {
        return false;
    }
    let mut fn_idx = old_size - 1;
    let mut sn = new_size - 1;
    let mut idx = 0usize;

    let mut fr: Hash32;
    let mut sr: Hash32;
    if old_size.is_power_of_two() {
        fr = *old_root;
        sr = *old_root;
    } else {
        fr = proof[0];
        sr = proof[0];
        idx = 1;
    }

    while (fn_idx & 1) == 1 {
        fn_idx >>= 1;
        sn >>= 1;
    }

    for c in &proof[idx..] {
        if sn == 0 {
            return false;
        }
        if (fn_idx & 1) == 1 || fn_idx == sn {
            fr = hash_children(c, &fr);
            sr = hash_children(c, &sr);
            while (fn_idx & 1) == 0 && fn_idx != 0 {
                fn_idx >>= 1;
                sn >>= 1;
            }
        } else {
            sr = hash_children(&sr, c);
        }
        fn_idx >>= 1;
        sn >>= 1;
    }
    sn == 0 && &fr == old_root && &sr == new_root
}
