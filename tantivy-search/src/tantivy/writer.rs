//! Index writer operations (`blueprints/01 §5.1`, `blueprints/03 §1.1`).
//!
//! A `BookWriter` is the only active writer for its index. Document replacement
//! deletes the previous chunks and adds the new chunks before the caller calls
//! `commit()`, so the switch is atomic once committed.

use ::tantivy::schema::Term;
use ::tantivy::{IndexWriter, TantivyDocument};

use crate::normalizer::normalize;
use crate::tantivy::document::{validate_document, DocumentInput};
use crate::tantivy::schema::BookFields;
use crate::tantivy::BookResult;

/// Single active writer for a `book-substring-v1` index.
pub struct BookWriter {
    writer: IndexWriter,
    fields: BookFields,
}

impl BookWriter {
    pub(crate) fn new(writer: IndexWriter, fields: BookFields) -> Self {
        Self { writer, fields }
    }

    /// Adds one complete document version without deleting previous versions.
    ///
    /// Callers doing an upsert should use [`replace_document`](Self::replace_document)
    /// so an older version cannot remain visible.
    pub fn add_document(&mut self, input: &DocumentInput<'_>) -> BookResult<()> {
        validate_document(input)?;
        self.write_document(input)
    }

    /// Atomically replaces all chunks of `document_id` in the next commit.
    pub fn replace_document(&mut self, input: &DocumentInput<'_>) -> BookResult<()> {
        validate_document(input)?;
        self.writer.delete_term(Term::from_field_text(
            self.fields.document_id,
            input.document_id,
        ));
        self.write_document(input)
    }

    /// Commits all pending adds/deletes. The caller must call
    /// `BookReader::reload()` before expecting new results.
    pub fn commit(&mut self) -> BookResult<()> {
        self.writer.commit()?;
        Ok(())
    }

    /// Waits for merge threads; consumes the writer.
    pub fn wait_merging_threads(self) -> BookResult<()> {
        self.writer.wait_merging_threads()?;
        Ok(())
    }

    fn write_document(&mut self, input: &DocumentInput<'_>) -> BookResult<()> {
        for chunk in input.chunks {
            let normalized = normalize(chunk.content_nfc);
            let mut document = TantivyDocument::new();

            document.add_text(self.fields.document_id, input.document_id);
            document.add_text(self.fields.owner_id, input.owner_id);
            if let Some(library_id) = input.library_id {
                document.add_text(self.fields.library_id, library_id);
            }
            for collection_id in input.collection_ids {
                document.add_text(self.fields.collection_ids, *collection_id);
            }
            document.add_u64(self.fields.content_version, input.content_version);
            document.add_u64(self.fields.scope_version, input.scope_version);
            document.add_u64(self.fields.chunk_no, chunk.chunk_no);
            document.add_text(self.fields.content_uni, &normalized);
            document.add_text(self.fields.content_bi, &normalized);

            self.writer.add_document(document)?;
        }
        Ok(())
    }
}
