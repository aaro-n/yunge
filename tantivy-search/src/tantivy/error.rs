//! Error type for the `book-substring-v1` engine boundary.
//!
//! Tantivy errors are kept as a source so callers can distinguish lock,
//! schema, and I/O failures; contract violations get stable local variants.

use std::fmt;

/// Errors returned by the book search engine.
#[derive(Debug)]
pub enum BookError {
    /// A Tantivy API call failed.
    Tantivy(::tantivy::TantivyError),
    /// Local filesystem setup failed before Tantivy was involved.
    Io(std::io::Error),
    /// The index schema on disk does not match `book-substring-v1`.
    SchemaMismatch,
    /// The normalized query is empty.
    EmptyQuery,
    /// The raw or normalized query exceeds the profile limits.
    QueryTooLong,
    /// A document/chunk input violates the profile contract.
    InvalidDocument(String),
    /// `chunk_no` is not contiguous from 0.
    InvalidChunkSequence,
    /// Adjacent chunks overlap by fewer than 63 scalars.
    InvalidChunkOverlap,
    /// A stored candidate is missing a required field.
    MalformedCandidate,
}

impl fmt::Display for BookError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tantivy(error) => write!(formatter, "tantivy: {error}"),
            Self::Io(error) => write!(formatter, "io: {error}"),
            Self::SchemaMismatch => {
                formatter.write_str("index schema does not match book-substring-v1")
            }
            Self::EmptyQuery => formatter.write_str("query_empty"),
            Self::QueryTooLong => formatter.write_str("query_too_long"),
            Self::InvalidDocument(reason) => write!(formatter, "invalid document: {reason}"),
            Self::InvalidChunkSequence => formatter.write_str("invalid_chunk_sequence"),
            Self::InvalidChunkOverlap => formatter.write_str("invalid_chunk_overlap"),
            Self::MalformedCandidate => {
                formatter.write_str("stored candidate is missing a required field")
            }
        }
    }
}

impl std::error::Error for BookError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tantivy(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<::tantivy::TantivyError> for BookError {
    fn from(error: ::tantivy::TantivyError) -> Self {
        Self::Tantivy(error)
    }
}

impl From<std::io::Error> for BookError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Convenience alias for engine results.
pub type BookResult<T> = Result<T, BookError>;
