//! Deterministic corpus self-checks. These must stay green so benchmark datasets
//! stay reproducible and their digests can be recorded as evidence.

mod support;

use support::chunker;
use support::corpus;
use tantivy_search::{CHUNK_OVERLAP_SCALARS, MAX_CHUNK_SCALARS};

#[test]
fn corpus_001_same_seed_same_digest() {
    let first = corpus::generate_documents(42, 5, 2);
    let second = corpus::generate_documents(42, 5, 2);
    assert_eq!(corpus::digest(&first), corpus::digest(&second));
}

#[test]
fn corpus_002_different_seed_differs() {
    let first = corpus::generate_documents(42, 5, 2);
    let second = corpus::generate_documents(43, 5, 2);
    assert_ne!(corpus::digest(&first), corpus::digest(&second));
}

#[test]
fn corpus_003_documents_follow_profile_chunking() {
    let documents = corpus::generate_documents(7, 3, 2);
    assert_eq!(documents.len(), 3);

    let mut ids = std::collections::BTreeSet::new();
    for document in &documents {
        assert!(
            ids.insert(document.document_id.clone()),
            "document ids must be unique"
        );
        assert_eq!(
            document.chunks.len(),
            2,
            "each document must produce 2 chunks"
        );
        for chunk in &document.chunks {
            assert!(chunker::scalar_len(chunk) <= MAX_CHUNK_SCALARS);
        }
        assert_eq!(chunker::scalar_len(&document.chunks[0]), MAX_CHUNK_SCALARS);
        assert!(chunker::shares_at_least(
            &document.chunks[0],
            &document.chunks[1],
            CHUNK_OVERLAP_SCALARS
        ));
    }
}
