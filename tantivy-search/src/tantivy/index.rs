//! Index handle and lifecycle (`blueprints/03 §1.1/§1.2`).
//!
//! This PoC creates/opens one index and one writer at a time. Directory
//! generation management and rebuild are S1-B/S4 work; the module boundary is
//! kept separate so those can land without changing the schema/recall API.

use std::path::Path;

use ::tantivy::indexer::IndexWriterOptions;
use ::tantivy::{Index, IndexWriter, ReloadPolicy, TantivyDocument};

use crate::tantivy::schema::{book_schema, register_tokenizers, BookFields};
use crate::tantivy::{BookError, BookReader, BookResult, BookWriter};

/// Default writer memory budget per worker (Tantivy minimum is 15 MB).
pub const WRITER_MEMORY_BUDGET_PER_THREAD: usize = 15_000_000;

/// One `book-substring-v1` index.
pub struct BookIndex {
    index: Index,
    fields: BookFields,
}

impl BookIndex {
    /// Creates an in-memory index for unit/integration tests.
    pub fn create_in_ram() -> BookResult<Self> {
        let (schema, fields) = book_schema();
        let index = Index::create_in_ram(schema);
        register_tokenizers(&index);
        Ok(Self { index, fields })
    }

    /// Creates a new index in `path`; fails if an index already exists.
    pub fn create_in_dir(path: impl AsRef<Path>) -> BookResult<Self> {
        std::fs::create_dir_all(path.as_ref())?;
        let (schema, fields) = book_schema();
        let index = Index::create_in_dir(path, schema)?;
        register_tokenizers(&index);
        Ok(Self { index, fields })
    }

    /// Opens an existing index and verifies the profile schema.
    pub fn open_in_dir(path: impl AsRef<Path>) -> BookResult<Self> {
        let index = Index::open_in_dir(path)?;
        let fields = verify_schema(&index)?;
        register_tokenizers(&index);
        Ok(Self { index, fields })
    }

    /// Creates the single active writer with explicit S1 starting options.
    ///
    /// 1 worker / 1 merge is a starting point, not a permanent constant; `TQ-2`
    /// requires these values to be re-measured under the target cgroup.
    pub fn writer(&self) -> BookResult<BookWriter> {
        let options = IndexWriterOptions::builder()
            .num_worker_threads(1)
            .num_merge_threads(1)
            .memory_budget_per_thread(WRITER_MEMORY_BUDGET_PER_THREAD)
            .build();
        let writer: IndexWriter<TantivyDocument> = self.index.writer_with_options(options)?;
        Ok(BookWriter::new(writer, self.fields))
    }

    /// Creates a reader with a deterministic manual reload policy.
    pub fn reader(&self) -> BookResult<BookReader> {
        let reader = self
            .index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()?;
        Ok(BookReader::new(reader, self.fields))
    }

    /// Field handles for tests and future adapters.
    pub fn fields(&self) -> BookFields {
        self.fields
    }

    /// Underlying Tantivy index, for diagnostics only.
    pub fn index(&self) -> &Index {
        &self.index
    }
}

fn verify_schema(index: &Index) -> BookResult<BookFields> {
    let (expected, fields) = book_schema();
    if index.schema() != expected {
        return Err(BookError::SchemaMismatch);
    }
    Ok(fields)
}
