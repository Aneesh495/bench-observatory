use serde::{Deserialize, Serialize};

use crate::hashing::sha256_str;

/// Sibling step in a binary SHA-256 Merkle inclusion proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerkleProofStep {
    pub sibling_hash: String,
    pub sibling_is_left: bool,
}

/// Complete stateless inclusion proof binding one sealed record leaf to the Merkle root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerkleInclusionProof {
    pub leaf_index: usize,
    pub leaf_hash: String,
    pub expected_root: String,
    pub steps: Vec<MerkleProofStep>,
}

fn combine_nodes(left: &str, right: &str) -> String {
    sha256_str(&format!("{left}:{right}"))
}

/// Builds a binary SHA-256 Merkle tree root and inclusion proof for `leaf_index` over `leaves`.
/// Mirrors `bo_domain::hashing::merkle_root` pairing semantics (duplicating odd tail node).
pub fn build_merkle_inclusion_proof(
    leaves: &[String],
    leaf_index: usize,
) -> Option<MerkleInclusionProof> {
    if leaves.is_empty() || leaf_index >= leaves.len() {
        return None;
    }

    let mut level = leaves.to_vec();
    let mut idx = leaf_index;
    let mut steps = Vec::new();

    while level.len() > 1 {
        if level.len() % 2 == 1 {
            let last = level.last().cloned().unwrap_or_default();
            level.push(last);
        }
        let is_right = idx % 2 == 1;
        let sibling_idx = if is_right { idx - 1 } else { idx + 1 };
        steps.push(MerkleProofStep {
            sibling_hash: level[sibling_idx].clone(),
            sibling_is_left: is_right,
        });

        let mut next = Vec::with_capacity(level.len() / 2);
        for pair in level.chunks(2) {
            next.push(combine_nodes(&pair[0], &pair[1]));
        }
        level = next;
        idx /= 2;
    }

    Some(MerkleInclusionProof {
        leaf_index,
        leaf_hash: leaves[leaf_index].clone(),
        expected_root: level[0].clone(),
        steps,
    })
}

/// Verifies a `MerkleInclusionProof` statelessly against its embedded root or a separate root.
pub fn verify_merkle_inclusion_proof(proof: &MerkleInclusionProof, target_root: &str) -> bool {
    let mut cur = proof.leaf_hash.clone();
    for step in &proof.steps {
        cur = if step.sibling_is_left {
            combine_nodes(&step.sibling_hash, &cur)
        } else {
            combine_nodes(&cur, &step.sibling_hash)
        };
    }
    cur == target_root && cur == proof.expected_root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_verifies_merkle_proofs_for_even_and_odd_leaves() {
        let leaves: Vec<String> = (0..5).map(|i| sha256_str(&format!("leaf-{i}"))).collect();
        for i in 0..leaves.len() {
            let proof = build_merkle_inclusion_proof(&leaves, i).unwrap();
            assert!(verify_merkle_inclusion_proof(&proof, &proof.expected_root));
            assert!(!verify_merkle_inclusion_proof(&proof, "0000"));
        }
    }
}
