//! Document and chunk input validation (`blueprints/01 §2`, decision D4).
//!
//! Validation happens before Tantivy sees the input. A violation rejects the
//! whole document; no partial application is allowed.

use crate::{CHUNK_OVERLAP_SCALARS, MAX_CHUNK_BYTES, MAX_CHUNK_SCALARS};

use super::error::{BookError, BookResult};

/// One chunk of a parent document.
#[derive(Clone, Copy, Debug)]
pub struct ChunkInput<'a> {
    /// 0-based chunk index; must be contiguous within the document.
    pub chunk_no: u64,
    /// Raw `content_nfc`; the engine applies `nfc-v1` itself.
    pub content_nfc: &'a str,
}

/// Complete version of a parent document.
#[derive(Clone, Copy, Debug)]
pub struct DocumentInput<'a> {
    pub document_id: &'a str,
    pub owner_id: &'a str,
    pub library_id: Option<&'a str>,
    pub collection_ids: &'a [&'a str],
    pub content_version: u64,
    pub scope_version: u64,
    /// All chunks for this content version, in `chunk_no` order.
    pub chunks: &'a [ChunkInput<'a>],
}

/// Validates the chunk preconditions before any Tantivy call.
pub fn validate_document(input: &DocumentInput<'_>) -> BookResult<()> {
    if input.document_id.is_empty() {
        return Err(invalid("document_id must not be empty"));
    }
    if input.owner_id.is_empty() {
        return Err(invalid("owner_id must not be empty"));
    }
    if input.chunks.is_empty() {
        return Err(invalid("document must contain at least one chunk"));
    }

    for (expected, chunk) in input.chunks.iter().enumerate() {
        if chunk.chunk_no != expected as u64 {
            return Err(BookError::InvalidChunkSequence);
        }
        if chunk.content_nfc.is_empty() {
            return Err(invalid("chunk content must not be empty"));
        }
        if chunk.content_nfc.chars().count() > MAX_CHUNK_SCALARS {
            return Err(invalid("chunk exceeds MAX_CHUNK_SCALARS"));
        }
        if chunk.content_nfc.len() > MAX_CHUNK_BYTES {
            return Err(invalid("chunk exceeds MAX_CHUNK_BYTES"));
        }
    }

    for pair in input.chunks.windows(2) {
        if !shares_at_least(
            pair[0].content_nfc,
            pair[1].content_nfc,
            CHUNK_OVERLAP_SCALARS,
        ) {
            return Err(BookError::InvalidChunkOverlap);
        }
    }

    Ok(())
}

/// Whether the last `required` scalars of `prev` equal the first `required`
/// scalars of `next`. This is the D4 overlap precondition.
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

fn invalid(reason: &str) -> BookError {
    BookError::InvalidDocument(reason.to_string())
}
