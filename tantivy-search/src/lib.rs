//! Independent Tantivy-based substring search engine (`book-substring-v1`).
//!
//! This crate is at **S1-A in progress**: `normalize()`, `grams()`, the
//! `book-substring-v1` schema, scalar tokenizer, single writer/reader, and
//! scope-first candidate recall are implemented. The approved fixture and the
//! 100k/512 MiB kill-gate are still pending. The contract constants below are
//! authoritative for tests. See `blueprints/06` for test IDs and expected red state.

pub mod char_ngram;
pub mod normalizer;
pub mod server;
pub mod tantivy;

/// Public HTTP API version (see `blueprints/03 §3`).
pub const API_VERSION: &str = "v1";

/// Tantivy release line pinned by `Cargo.lock`.
///
/// Kept as a constant because Tantivy 0.27 does not expose a version getter.
pub const TANTIVY_VERSION: &str = "0.27.x";

/// First-ship profile identifier (see `blueprints/01`).
pub const PROFILE_ID: &str = "book-substring-v1";

/// Normalizer pipeline version (see `blueprints/01 §3.1`, ADR-002).
pub const NORMALIZER_VERSION: &str = "nfc-v1";

/// Lowercase semantics locked by ADR-002.
pub const LOWERCASE_SEMANTICS: &str = normalizer::LOWERCASE_SEMANTICS;

/// Unicode data version used by the normalizer's NFC tables.
pub const UNICODE_VERSION: (u8, u8, u8) = normalizer::UNICODE_VERSION;

/// Unicode data version embedded in the build toolchain's `char` methods.
pub const RUST_UNICODE_VERSION: (u8, u8, u8) = char::UNICODE_VERSION;

/// Maximum scalars per chunk (inclusive).
pub const MAX_CHUNK_SCALARS: usize = 1024;

/// Maximum UTF-8 bytes per chunk (inclusive).
pub const MAX_CHUNK_BYTES: usize = 8192;

/// Required scalar overlap between adjacent chunks.
pub const CHUNK_OVERLAP_SCALARS: usize = 63;

/// Maximum raw query length in UTF-8 bytes.
pub const MAX_QUERY_BYTES: usize = 1024;

/// Maximum normalized query length in scalars.
pub const MAX_QUERY_SCALARS: usize = 64;

/// Maximum chunk candidates enqueued per query term, per request scope.
pub const MAX_CANDIDATES_PER_TERM: usize = 10_000;

/// Import-layer limit: original source upload accepted by the caller (200 MiB).
///
/// The engine does not parse or mmap the original book file; this exists so a
/// future import adapter has one fixed number instead of re-deriving it.
pub const MAX_SOURCE_UPLOAD_BYTES: u64 = 200 * 1024 * 1024;

/// Import-layer limit: production online/import upload (50 MiB).
pub const MAX_INGEST_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;

/// Import-layer limit: `book-content-package-v1` ZIP size (64 MiB).
pub const MAX_PACKAGE_BYTES: u64 = 64 * 1024 * 1024;

/// Maximum token length accepted by Tantivy 0.27 (`u16::MAX - 5`).
///
/// Longer tokens are dropped downstream with only a warning, which would look
/// like missing recall rather than a write error. The custom `CharNgram`
/// tokenizer asserts this bound at its output.
pub const MAX_TOKEN_LEN: usize = u16::MAX as usize - 5;
