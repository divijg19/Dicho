//! Stable hashing, identifiers and index folding.

/// Stable 64 bit FNV-1a hash.
///
/// This is used instead of the standard library hasher because its output is
/// guaranteed to stay the same across Rust versions.
pub fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Fold a hash into a valid index for a list.
pub fn index(hash: u64, len: usize) -> usize {
    let len = u64::try_from(len).unwrap_or(u64::MAX).max(1);
    usize::try_from(hash % len).unwrap_or(0)
}

/// Build a stable identifier with a readable prefix.
pub fn stable_id(prefix: &str, text: &str) -> String {
    format!("{prefix}-{:012x}", fnv1a(text) & 0x0000_ffff_ffff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable() {
        assert_eq!(fnv1a("hola"), fnv1a("hola"));
        assert_ne!(fnv1a("hola"), fnv1a("adios"));
    }

    #[test]
    fn index_stays_in_range() {
        for len in 1..5 {
            assert!(index(u64::MAX, len) < len);
        }
        assert_eq!(index(7, 0), 0);
    }

    #[test]
    fn stable_id_has_a_readable_prefix() {
        let id = stable_id("vocab", "hola");
        assert!(id.starts_with("vocab-"));
        assert_eq!(id.len(), "vocab-".len() + 12);
        assert_eq!(id, stable_id("vocab", "hola"));
    }
}
