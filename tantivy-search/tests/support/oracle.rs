//! Independent oracle for the `book-substring-v1` recall contract.
//!
//! The product semantics are: the normalized query is a *contiguous substring* of
//! the normalized chunk (blueprints/01 §3.2). P0 returns candidates, so the
//! engine-side property is "untruncated candidate set is a superset of oracle
//! hits"; this module is the only judge for that property.
//!
//! Two implementations are kept on purpose. They are derived independently
//! (char-boundary scan vs byte-window scan) so the property test compares two
//! genuinely different code paths instead of one implementation with itself.

/// All byte offsets where `query` occurs in `text`, including overlaps.
///
/// Only char boundaries are considered, which is the natural definition for a
/// UTF-8 substring search.
pub fn reference_hits(text: &str, query: &str) -> Vec<usize> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (offset, _) in text.char_indices() {
        if text[offset..].starts_with(query) {
            hits.push(offset);
        }
    }
    hits
}

/// Byte-window scan, kept as an independent cross-check of `reference_hits`.
pub fn naive_byte_hits(text: &str, query: &str) -> Vec<usize> {
    if query.is_empty() || query.len() > text.len() {
        return Vec::new();
    }
    text.as_bytes()
        .windows(query.len())
        .enumerate()
        .filter(|(_, window)| window == &query.as_bytes())
        .map(|(offset, _)| offset)
        .collect()
}
