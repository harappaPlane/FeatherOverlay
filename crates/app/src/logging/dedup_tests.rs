use std::time::{Duration, Instant};

use super::*;

const DISTINCT_FILES: [&str; 7] = [
    "a.rs", "b.rs", "c.rs", "foo/a.rs", "bar/a.rs", "log.rs", "lof.rs",
];

#[test]
fn hash_file_matches_fnv1a_and_never_collapses_to_extreme_values() {
    assert_eq!(hash_file(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(hash_file("a.rs"), 0x6ad3_8482_7a0b_86dd);
    for file in DISTINCT_FILES {
        let hash = hash_file(file);
        assert_ne!(hash, 0, "{file} must not collapse to all-zero");
        assert_ne!(hash, u64::MAX, "{file} must not collapse to all-one");
    }
}

#[test]
fn hash_file_distinguishes_shared_bits_prefixes_and_suffixes() {
    for (i, a) in DISTINCT_FILES.iter().enumerate() {
        for b in DISTINCT_FILES.iter().skip(i + 1) {
            assert_ne!(hash_file(a), hash_file(b), "{a} vs {b} collided");
        }
    }
}

#[test]
fn check_str_treats_distinct_files_as_separate_keys_at_same_line() {
    let mut deduper = ErrorDeduper::new();
    let now = Instant::now();
    let window = Duration::from_secs(5);
    for file in DISTINCT_FILES {
        assert_eq!(
            deduper.check_str(file, 42, now, window),
            DedupDecision::Emit {
                suppressed_before: 0
            },
            "{file} must emit independently"
        );
    }
}
