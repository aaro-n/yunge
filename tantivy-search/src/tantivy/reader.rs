//! Reader lifecycle and candidate recall entry point.

use ::tantivy::IndexReader;

use crate::tantivy::recall::{recall, RecallRequest, RecallResponse};
use crate::tantivy::schema::BookFields;
use crate::tantivy::BookResult;

/// Deterministic reader for a `book-substring-v1` index.
pub struct BookReader {
    reader: IndexReader,
    fields: BookFields,
}

impl BookReader {
    pub(crate) fn new(reader: IndexReader, fields: BookFields) -> Self {
        Self { reader, fields }
    }

    /// Reloads the reader so a preceding `commit()` is visible.
    ///
    /// `ReloadPolicy::Manual` is used deliberately: the default asynchronous
    /// policy does not guarantee visibility when `commit()` returns.
    pub fn reload(&self) -> BookResult<()> {
        self.reader.reload()?;
        Ok(())
    }

    /// Enumerates candidates for each normalized query term.
    pub fn recall(&self, request: &RecallRequest<'_>) -> BookResult<RecallResponse> {
        let searcher = self.reader.searcher();
        recall(&searcher, self.fields, request)
    }
}
