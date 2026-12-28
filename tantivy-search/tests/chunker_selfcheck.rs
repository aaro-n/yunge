//! Reference chunker self-checks. These must stay green: every corpus and
//! boundary fixture depends on this implementation, so it is tested before use
//! (decision D4, blueprints/01 §2).

mod support;

use proptest::prelude::*;
use support::chunker;
use support::text::any_text;
use tantivy_search::{CHUNK_OVERLAP_SCALARS, MAX_CHUNK_BYTES, MAX_CHUNK_SCALARS};

#[test]
fn chunker_001_short_text_is_a_single_chunk() {
    let chunks = chunker::chunk_profile("abc");
    assert_eq!(chunks, vec!["abc".to_string()]);
    assert!(chunker::chunk_profile("").is_empty());
}

#[test]
fn chunker_002_boundary_lengths() {
    let text = "a".repeat(MAX_CHUNK_SCALARS);
    assert_eq!(chunker::chunk_profile(&text).len(), 1);

    let text = "a".repeat(MAX_CHUNK_SCALARS + 1);
    let chunks = chunker::chunk_profile(&text);
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunker::scalar_len(&chunks[0]), MAX_CHUNK_SCALARS);
    assert_eq!(chunker::scalar_len(&chunks[1]), 1 + CHUNK_OVERLAP_SCALARS);
}

#[test]
fn chunker_003_span_arithmetic_is_exact() {
    let text = "b".repeat(MAX_CHUNK_SCALARS + 3);
    let spans = chunker::chunk_spans(&text, MAX_CHUNK_SCALARS, CHUNK_OVERLAP_SCALARS);
    assert_eq!(
        spans,
        vec![0..MAX_CHUNK_SCALARS, 961..MAX_CHUNK_SCALARS + 3]
    );

    let chunks = chunker::chunk_profile(&text);
    assert_eq!(chunks.len(), 2);
    assert!(chunker::shares_at_least(
        &chunks[0],
        &chunks[1],
        CHUNK_OVERLAP_SCALARS
    ));
}

#[test]
fn chunker_004_never_splits_a_scalar() {
    let text = "长".repeat(MAX_CHUNK_SCALARS + 5);
    let chunks = chunker::chunk_profile(&text);
    for chunk in &chunks {
        assert_eq!(
            chunker::scalar_len(chunk) * 3,
            chunk.len(),
            "chunk must be valid UTF-8"
        );
        assert!(chunk.len() <= MAX_CHUNK_BYTES);
    }
}

proptest! {
    #[test]
    fn chunker_005_invariants_hold(text in any_text()) {
        let chunks = chunker::chunk_profile(&text);
        let total = chunker::scalar_len(&text);
        if total == 0 {
            prop_assert!(chunks.is_empty());
            return Ok(());
        }

        prop_assert!(!chunks.is_empty());
        prop_assert!(chunks[0].starts_with(text.chars().next().unwrap()));
        prop_assert!(text.ends_with(chunks.last().unwrap().as_str()));
        prop_assert!(chunks.iter().all(|c| chunker::scalar_len(c) <= MAX_CHUNK_SCALARS));
        prop_assert!(chunks.iter().all(|c| c.len() <= MAX_CHUNK_BYTES));

        let joined: usize = chunks.iter().map(|c| chunker::scalar_len(c)).sum();
        prop_assert_eq!(
            joined - (chunks.len() - 1) * CHUNK_OVERLAP_SCALARS,
            total,
            "chunk concatenation must reconstruct exactly the input scalars"
        );
        for pair in chunks.windows(2) {
            prop_assert!(chunker::shares_at_least(
                &pair[0],
                &pair[1],
                CHUNK_OVERLAP_SCALARS
            ));
        }
    }
}
