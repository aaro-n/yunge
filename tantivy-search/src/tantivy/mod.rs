//! `book-substring-v1` engine core (S1-A slice).
//!
//! Modules are split by responsibility so later slices can add generation
//! management, rebuild, and service adapters without turning this into one
//! large file. Only the public API in this module boundary is stable enough to
//! call from a future HTTP/service layer.

pub mod document;
pub mod error;
pub mod index;
pub mod reader;
pub mod recall;
pub mod schema;
pub mod tokenizer;
pub mod writer;

pub use document::{shares_at_least, validate_document, ChunkInput, DocumentInput};
pub use error::{BookError, BookResult};
pub use index::BookIndex;
pub use reader::BookReader;
pub use recall::{recall, Candidate, RecallRequest, RecallResponse, TermRecall};
pub use schema::{book_schema, BookFields, BI_TOKENIZER, UNI_TOKENIZER};
pub use tokenizer::CharNgramTokenizer;
pub use writer::BookWriter;
