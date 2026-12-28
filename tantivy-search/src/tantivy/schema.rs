//! `book-substring-v1` schema (candidate for S1 PoC, `blueprints/03 §2.2`).
//!
//! Field types are a PoC choice, not a frozen contract: `TQ-1` requires the
//! final indexed/stored/fast combination to be measured and written back.
//! The only invariants here are the logical fields, scalar-position tokenizers,
//! and the absence of stored body text.

use ::tantivy::schema::{
    Field, IndexRecordOption, NumericOptions, Schema, TextFieldIndexing, TextOptions, STORED,
    STRING,
};
use ::tantivy::Index;

use crate::tantivy::tokenizer::CharNgramTokenizer;

/// Tokenizer name for 1-gram candidate recall.
pub const UNI_TOKENIZER: &str = "book_char_ngram_1";
/// Tokenizer name for 2-gram candidate recall.
pub const BI_TOKENIZER: &str = "book_char_ngram_2";

/// Handles for the `book-substring-v1` fields.
#[derive(Clone, Copy, Debug)]
pub struct BookFields {
    pub document_id: Field,
    pub owner_id: Field,
    pub library_id: Field,
    pub collection_ids: Field,
    pub content_version: Field,
    pub scope_version: Field,
    pub chunk_no: Field,
    pub content_uni: Field,
    pub content_bi: Field,
}

/// Build the schema and field handles.
///
/// ID/scope fields are `STRING | STORED`: raw tokenization gives exact term
/// filters, and storing the small IDs avoids a docstore round-trip only for
/// body text. `content_uni` uses `Basic`; `content_bi` keeps positions because
/// the profile reserves them for precision/diagnostics.
pub fn book_schema() -> (Schema, BookFields) {
    let mut builder = Schema::builder();

    let document_id = builder.add_text_field("document_id", STRING | STORED);
    let owner_id = builder.add_text_field("owner_id", STRING | STORED);
    let library_id = builder.add_text_field("library_id", STRING | STORED);
    let collection_ids = builder.add_text_field("collection_ids", STRING | STORED);

    let number = || {
        NumericOptions::default()
            .set_indexed()
            .set_fast()
            .set_stored()
    };
    let content_version = builder.add_u64_field("content_version", number());
    let scope_version = builder.add_u64_field("scope_version", number());
    let chunk_no = builder.add_u64_field("chunk_no", number());

    let uni = TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(UNI_TOKENIZER)
            .set_index_option(IndexRecordOption::Basic)
            .set_fieldnorms(false),
    );
    let bi = TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(BI_TOKENIZER)
            .set_index_option(IndexRecordOption::WithFreqsAndPositions)
            .set_fieldnorms(false),
    );
    let content_uni = builder.add_text_field("content_uni", uni);
    let content_bi = builder.add_text_field("content_bi", bi);

    let fields = BookFields {
        document_id,
        owner_id,
        library_id,
        collection_ids,
        content_version,
        scope_version,
        chunk_no,
        content_uni,
        content_bi,
    };
    (builder.build(), fields)
}

/// Register the scalar-aware tokenizers on `index`.
///
/// Index and query paths must use the same names and parameters; renaming or
/// changing `n` requires a tokenizer version bump and a rebuild.
pub fn register_tokenizers(index: &Index) {
    index
        .tokenizers()
        .register(UNI_TOKENIZER, CharNgramTokenizer::new(1));
    index
        .tokenizers()
        .register(BI_TOKENIZER, CharNgramTokenizer::new(2));
}
