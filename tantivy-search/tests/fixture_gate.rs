//! Fixture gate: the project's explicit "S1 is blocked" signal.
//!
//! Contract: blueprints/06 §5, blueprints/04:30. These tests are expected to fail
//! until D1 extraction lands. They are deliberately not `#[ignore]`d: a silent skip
//! would turn a known blocker into fake progress.

mod support;

use support::fixture;

#[test]
fn fixture_gate_001_manifest_is_approved_and_pinned() {
    let manifest = fixture::load_manifest().unwrap_or_else(|err| panic!("{err}"));
    fixture::verify_manifest(&manifest).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(manifest.profile_id, "book-substring-v1");
    assert_eq!(manifest.normalizer_version, "nfc-v1");
    assert_eq!(manifest.status, "approved");
    assert!(
        manifest.unicode_data_version.is_some(),
        "unicode_data_version must be pinned before nfc-v1 compatibility is claimed"
    );
}

#[test]
fn fixture_gate_002_normalizer_vectors_are_approved_and_hashed() {
    let vectors = fixture::normalizer_vectors().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        vectors.len(),
        207,
        "approved normalizer fixture must contain exactly 207 vectors"
    );
}

#[test]
fn fixture_gate_003_query_corpus_is_approved_and_hashed() {
    let manifest = fixture::load_manifest().unwrap_or_else(|err| panic!("{err}"));
    fixture::verify_manifest(&manifest).unwrap_or_else(|err| panic!("{err}"));
    fixture::verify_file(&manifest, "query/corpus.jsonl").unwrap_or_else(|err| panic!("{err}"));
}
