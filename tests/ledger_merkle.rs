//! Deterministic property & fuzzing tests for `psefo-ledger` (RFC 6962 Merkle proofs, hex codec, Ed25519 receipts).
#![cfg(feature = "ledger")]
use psefo::ledger::{
    encoding::{decode_hex, encode_hex},
    merkle::{consistency_proof, empty_root, hash_leaf, inclusion_proof, merkle_root, verify_consistency, verify_inclusion},
    signing::{KeyPair, verify_checkpoint},
};

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn gen_range(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next_u64() as usize) % n }
    }
}

#[test]
fn fuzz_merkle_inclusion_consistency_and_bitflip_rejection() {
    // RFC 6962 empty tree root is SHA-256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855.
    assert_eq!(encode_hex(&empty_root()), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(merkle_root(&[]), empty_root());
    // Boundary rejections for empty / zero-size queries.
    let z = [0u8; 32];
    assert!(inclusion_proof(&[], 0).is_err());
    assert!(!verify_inclusion(&z, 0, 0, &[], &empty_root()));
    assert!(consistency_proof(&[z], 0).is_err());
    assert!(!verify_consistency(0, 1, &empty_root(), &z, &[]));

    let mut rng = Rng::new(0x1ED6_E400_0001);
    for size in 1..=40usize {
        let leaves: Vec<[u8; 32]> = (0..size)
            .map(|i| {
                let mut payload = Vec::with_capacity(16);
                payload.extend_from_slice(&(i as u64).to_le_bytes());
                payload.extend_from_slice(&rng.next_u64().to_le_bytes());
                hash_leaf(&payload)
            })
            .collect();
        let root = merkle_root(&leaves);

        // Inclusion proof for every leaf must verify; flipping any bit in leaf or proof must fail.
        for (idx, leaf) in leaves.iter().enumerate() {
            let proof = inclusion_proof(&leaves, idx).unwrap();
            assert!(verify_inclusion(leaf, idx, size, &proof, &root));
            let mut bad_leaf = *leaf;
            bad_leaf[rng.gen_range(32)] ^= 1 << rng.gen_range(8);
            assert!(!verify_inclusion(&bad_leaf, idx, size, &proof, &root));
            if !proof.is_empty() {
                let mut bad_proof = proof.clone();
                let pi = rng.gen_range(bad_proof.len());
                bad_proof[pi][rng.gen_range(32)] ^= 1 << rng.gen_range(8);
                assert!(!verify_inclusion(leaf, idx, size, &bad_proof, &root));
            }
        }

        // Consistency proof from random earlier prefix must verify; tampering root or proof must fail.
        for _ in 0..3 {
            let old_size = 1 + rng.gen_range(size);
            let old_root = merkle_root(&leaves[..old_size]);
            let cproof = consistency_proof(&leaves, old_size).unwrap();
            assert!(verify_consistency(old_size, size, &old_root, &root, &cproof));
            let mut bad_root = root;
            bad_root[rng.gen_range(32)] ^= 0x01;
            assert!(!verify_consistency(old_size, size, &old_root, &bad_root, &cproof));
        }
    }
}

#[test]
fn fuzz_hex_and_checkpoint_signatures() {
    let mut rng = Rng::new(0x1ED6_E400_0002);
    // Random byte slices round-trip through encode_hex / decode_hex.
    for _ in 0..500 {
        let len = rng.gen_range(64);
        let bytes: Vec<u8> = (0..len).map(|_| (rng.next_u64() & 0xff) as u8).collect();
        let hex = encode_hex(&bytes);
        assert_eq!(decode_hex(&hex).unwrap(), bytes);
    }
    // Arbitrary strings never panic in decode_hex.
    for _ in 0..500 {
        let len = rng.gen_range(40);
        let s: String = (0..len).map(|_| (32 + (rng.next_u64() % 95) as u8) as char).collect();
        let _ = decode_hex(&s);
    }

    // Random checkpoints: valid signature verifies; tampering any field or signature byte rejects.
    let kp = KeyPair::generate().unwrap();
    for i in 1..=20u64 {
        let root = hash_leaf(&i.to_le_bytes());
        let cp = kp.sign_checkpoint(format!("origin-{i}"), i, &root, "2026-01-01T00:00:00Z");
        assert!(verify_checkpoint(&cp, Some(&kp.public_hex())).is_ok());

        let mut bad_sig = cp.clone();
        let mut sig_bytes = decode_hex(&bad_sig.signature).unwrap();
        let sig_idx = rng.gen_range(sig_bytes.len());
        sig_bytes[sig_idx] ^= 1;
        bad_sig.signature = encode_hex(&sig_bytes);
        assert!(verify_checkpoint(&bad_sig, Some(&kp.public_hex())).is_err());

        let mut bad_origin = cp;
        bad_origin.origin.push('x');
        assert!(verify_checkpoint(&bad_origin, Some(&kp.public_hex())).is_err());
    }
}
