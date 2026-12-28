//! Reference chunker for the `book-substring-v1` chunk contract
//! (blueprints/01 §2: <=1024 scalars, <=8192 bytes, 63 scalar overlap).
//!
//! Corpus generation and boundary tests must go through this implementation so
//! that fixtures never hand-roll chunk boundaries.

use std::ops::Range;

use tantivy_search::{CHUNK_OVERLAP_SCALARS, MAX_CHUNK_SCALARS};

/// Scalar-index spans of the chunks of `text`.
///
/// Span arithmetic is the authoritative definition of "overlap": adjacent spans
/// share exactly `overlap` scalars, so no content-dependent guessing is involved.
/// Empty input yields no spans.
pub fn chunk_spans(text: &str, max_scalars: usize, overlap: usize) -> Vec<Range<usize>> {
    assert!(max_scalars > 0, "max_scalars must be positive");
    assert!(
        overlap < max_scalars,
        "overlap must be smaller than max_scalars"
    );

    let total_scalars = text.chars().count();
    if total_scalars == 0 {
        return Vec::new();
    }

    let step = max_scalars - overlap;
    let mut spans = Vec::new();
    let mut start = 0usize;
    loop {
        let end = (start + max_scalars).min(total_scalars);
        spans.push(start..end);
        if end == total_scalars {
            break;
        }
        start += step;
    }
    spans
}

/// Split `text` into chunk strings using the profile defaults.
pub fn chunk_profile(text: &str) -> Vec<String> {
    chunk_text(text, MAX_CHUNK_SCALARS, CHUNK_OVERLAP_SCALARS)
}

/// Materialize chunk strings from scalar spans.
pub fn chunk_text(text: &str, max_scalars: usize, overlap: usize) -> Vec<String> {
    let offsets: Vec<usize> = text
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(text.len()))
        .collect();

    chunk_spans(text, max_scalars, overlap)
        .into_iter()
        .map(|span| text[offsets[span.start]..offsets[span.end]].to_string())
        .collect()
}

/// Whether the last `required` scalars of `prev` equal the first `required` scalars
/// of `next`. This is the D4 overlap precondition, expressed without ambiguity.
pub fn shares_at_least(prev: &str, next: &str, required: usize) -> bool {
    if required == 0 {
        return true;
    }
    let prev: Vec<char> = prev.chars().collect();
    let next: Vec<char> = next.chars().collect();
    if prev.len() < required || next.len() < required {
        return false;
    }
    prev[prev.len() - required..] == next[..required]
}

/// Total scalars in `text`.
pub fn scalar_len(text: &str) -> usize {
    text.chars().count()
}
