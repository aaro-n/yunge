//! S1-A Tantivy slice: schema, tokenizer, writer/reader, candidate recall.
//!
//! These tests use an in-RAM index for logic and one temp directory for
//! create/open persistence. They are not 512 MiB evidence; L5 remains Planned.

use std::path::{Path, PathBuf};

use tantivy::schema::FieldType;
use tantivy::tokenizer::{TokenStream, Tokenizer};
use tantivy_search::char_ngram::grams;
use tantivy_search::tantivy::{
    book_schema, shares_at_least, BookFields, BookIndex, BookReader, BookWriter,
    CharNgramTokenizer, ChunkInput, DocumentInput, RecallRequest, BI_TOKENIZER, UNI_TOKENIZER,
};
use tantivy_search::{
    MAX_CANDIDATES_PER_TERM, MAX_CHUNK_SCALARS, MAX_INGEST_UPLOAD_BYTES, MAX_PACKAGE_BYTES,
    MAX_SOURCE_UPLOAD_BYTES, MAX_TOKEN_LEN,
};

fn doc_with<'a>(
    document_id: &'a str,
    owner_id: &'a str,
    chunks: &'a [ChunkInput<'a>],
) -> DocumentInput<'a> {
    DocumentInput {
        document_id,
        owner_id,
        library_id: None,
        collection_ids: &[],
        content_version: 1,
        scope_version: 1,
        chunks,
    }
}

fn add_and_reload(writer: &mut BookWriter, reader: &BookReader, document: &DocumentInput<'_>) {
    writer.add_document(document).unwrap();
    writer.commit().unwrap();
    reader.reload().unwrap();
}

fn candidates(reader: &BookReader, query: &str, owner_id: &str) -> Vec<(String, u64)> {
    let response = reader.recall(&RecallRequest::new(query, owner_id)).unwrap();
    assert_eq!(response.terms.len(), 1);
    assert!(!response.truncated);
    response.terms[0]
        .candidates
        .iter()
        .map(|candidate| (candidate.document_id.clone(), candidate.chunk_no))
        .collect()
}

#[test]
fn sch_001_schema_matches_profile() {
    let (schema, fields) = book_schema();

    let string_field = |field| {
        let entry = schema.get_field_entry(field);
        assert!(entry.is_indexed());
        assert!(entry.is_stored());
    };
    string_field(fields.document_id);
    string_field(fields.owner_id);
    string_field(fields.library_id);
    string_field(fields.collection_ids);

    let version = schema.get_field_entry(fields.content_version);
    assert!(version.is_indexed());
    assert!(version.is_fast());
    assert!(version.is_stored());
    assert!(schema.get_field_entry(fields.scope_version).is_fast());
    assert!(schema.get_field_entry(fields.chunk_no).is_fast());

    let uni = schema.get_field_entry(fields.content_uni);
    assert!(uni.is_indexed());
    assert!(!uni.is_stored());
    let uni_tokenizer = match uni.field_type() {
        FieldType::Str(options) => options
            .get_indexing_options()
            .expect("content_uni must be indexed")
            .tokenizer()
            .to_string(),
        other => panic!("content_uni must be a text field, got {other:?}"),
    };
    assert_eq!(uni_tokenizer, UNI_TOKENIZER);

    let bi = schema.get_field_entry(fields.content_bi);
    assert!(bi.is_indexed());
    assert!(!bi.is_stored());
    let bi_tokenizer = match bi.field_type() {
        FieldType::Str(options) => options
            .get_indexing_options()
            .expect("content_bi must be indexed")
            .tokenizer()
            .to_string(),
        other => panic!("content_bi must be a text field, got {other:?}"),
    };
    assert_eq!(bi_tokenizer, BI_TOKENIZER);
}

#[test]
fn tok_007_tokenizer_output_stays_below_max_token_len() {
    assert_eq!(MAX_TOKEN_LEN, 65_530);

    let text = "a".repeat(70_000);
    for n in [1, 2, 3] {
        for gram in grams(&text, n) {
            assert!(gram.text.len() <= MAX_TOKEN_LEN);
        }
    }

    let mut tokenizer = CharNgramTokenizer::new(2);
    let mut stream = tokenizer.token_stream(&text);
    let mut seen = 0usize;
    while stream.advance() {
        assert!(stream.token().text.len() <= MAX_TOKEN_LEN);
        seen += 1;
    }
    assert_eq!(seen, text.chars().count() - 1);
}

#[test]
fn rec_smoke_one_and_two_scalar_queries() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "Hello 世界",
    }];
    add_and_reload(&mut writer, &reader, &doc_with("d1", "o1", &chunks));

    assert_eq!(candidates(&reader, "ell", "o1"), vec![("d1".into(), 0)]);
    assert_eq!(candidates(&reader, "世", "o1"), vec![("d1".into(), 0)]);
    assert_eq!(candidates(&reader, "世界", "o1"), vec![("d1".into(), 0)]);
    assert!(candidates(&reader, "不存在", "o1").is_empty());
}

#[test]
fn rec_006_cross_chunk_query_returns_both_overlapping_chunks() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let overlap = "a".repeat(63);
    let first = format!("x{overlap}");
    let second = format!("{overlap}y");
    let chunks = [
        ChunkInput {
            chunk_no: 0,
            content_nfc: &first,
        },
        ChunkInput {
            chunk_no: 1,
            content_nfc: &second,
        },
    ];
    add_and_reload(&mut writer, &reader, &doc_with("d1", "o1", &chunks));

    let query = "a".repeat(64);
    let response = reader.recall(&RecallRequest::new(&query, "o1")).unwrap();
    assert!(!response.truncated);
    let found: Vec<u64> = response.terms[0]
        .candidates
        .iter()
        .map(|candidate| candidate.chunk_no)
        .collect();
    assert_eq!(found, vec![0, 1]);
}

#[test]
fn scope_002_owner_and_document_filters_stay_inside_scope() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "shared text",
    }];
    add_and_reload(&mut writer, &reader, &doc_with("d1", "o1", &chunks));
    add_and_reload(&mut writer, &reader, &doc_with("d2", "o2", &chunks));

    assert_eq!(candidates(&reader, "shared", "o1"), vec![("d1".into(), 0)]);
    assert_eq!(candidates(&reader, "shared", "o2"), vec![("d2".into(), 0)]);
    assert!(candidates(&reader, "shared", "o3").is_empty());

    let mut request = RecallRequest::new("shared", "o1");
    request.document_id = Some("d1");
    let response = reader.recall(&request).unwrap();
    assert_eq!(response.terms[0].candidates.len(), 1);
    assert_eq!(response.terms[0].candidates[0].document_id, "d1");
}

#[test]
fn scope_006_library_and_collection_filters_apply_before_cap() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "collection text",
    }];
    let collections = ["c1", "c2"];
    let document = DocumentInput {
        document_id: "d1",
        owner_id: "o1",
        library_id: Some("lib1"),
        collection_ids: &collections,
        content_version: 1,
        scope_version: 1,
        chunks: &chunks,
    };
    add_and_reload(&mut writer, &reader, &document);

    let mut request = RecallRequest::new("collection", "o1");
    request.library_id = Some("lib1");
    request.collection_ids = &["c2"];
    request.max_candidates_per_term = 1;
    let response = reader.recall(&request).unwrap();
    assert!(!response.truncated);
    assert_eq!(response.terms[0].candidates.len(), 1);

    let mut wrong_library = RecallRequest::new("collection", "o1");
    wrong_library.library_id = Some("lib2");
    assert!(reader.recall(&wrong_library).unwrap().terms[0]
        .candidates
        .is_empty());

    let mut wrong_collection = RecallRequest::new("collection", "o1");
    wrong_collection.collection_ids = &["c3"];
    assert!(reader.recall(&wrong_collection).unwrap().terms[0]
        .candidates
        .is_empty());
}

#[test]
fn cap_003_per_term_cap_sets_truncated() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "capped content",
    }];
    for document_id in ["d1", "d2", "d3"] {
        add_and_reload(&mut writer, &reader, &doc_with(document_id, "o1", &chunks));
    }

    let mut capped = RecallRequest::new("capped", "o1");
    capped.max_candidates_per_term = 2;
    let response = reader.recall(&capped).unwrap();
    assert!(response.truncated);
    assert!(response.terms[0].truncated);
    assert_eq!(response.terms[0].candidates.len(), 2);

    let mut uncapped = RecallRequest::new("capped", "o1");
    uncapped.max_candidates_per_term = MAX_CANDIDATES_PER_TERM;
    let response = reader.recall(&uncapped).unwrap();
    assert!(!response.truncated);
    assert_eq!(response.terms[0].candidates.len(), 3);
}

#[test]
fn doc_002_replace_hides_old_chunks_after_commit() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let overlap = "a".repeat(63);
    let first = format!("alpha{overlap}");
    let second = format!("{overlap}beta");
    let old_chunks = [
        ChunkInput {
            chunk_no: 0,
            content_nfc: &first,
        },
        ChunkInput {
            chunk_no: 1,
            content_nfc: &second,
        },
    ];
    add_and_reload(&mut writer, &reader, &doc_with("d1", "o1", &old_chunks));
    assert_eq!(candidates(&reader, "alpha", "o1"), vec![("d1".into(), 0)]);
    assert_eq!(candidates(&reader, "beta", "o1"), vec![("d1".into(), 1)]);

    let new_chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "gamma",
    }];
    writer
        .replace_document(&doc_with("d1", "o1", &new_chunks))
        .unwrap();
    writer.commit().unwrap();
    reader.reload().unwrap();

    assert!(candidates(&reader, "alpha", "o1").is_empty());
    assert!(candidates(&reader, "beta", "o1").is_empty());
    assert_eq!(candidates(&reader, "gamma", "o1"), vec![("d1".into(), 0)]);
}

#[test]
fn doc_010_to_012_document_preconditions_reject_whole_document() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();

    let skipped = [ChunkInput {
        chunk_no: 1,
        content_nfc: "text",
    }];
    assert_eq!(
        writer
            .add_document(&doc_with("d1", "o1", &skipped))
            .unwrap_err()
            .to_string(),
        "invalid_chunk_sequence"
    );

    let first = "a".repeat(70);
    let second = "b".repeat(70);
    let no_overlap = [
        ChunkInput {
            chunk_no: 0,
            content_nfc: &first,
        },
        ChunkInput {
            chunk_no: 1,
            content_nfc: &second,
        },
    ];
    assert_eq!(
        writer
            .add_document(&doc_with("d1", "o1", &no_overlap))
            .unwrap_err()
            .to_string(),
        "invalid_chunk_overlap"
    );
    assert!(!shares_at_least(&first, &second, 63));

    let max_ok = "a".repeat(MAX_CHUNK_SCALARS);
    let at_limit = [ChunkInput {
        chunk_no: 0,
        content_nfc: &max_ok,
    }];
    writer
        .add_document(&doc_with("d_ok", "o1", &at_limit))
        .expect("1024 scalars is accepted");

    let too_long = "a".repeat(MAX_CHUNK_SCALARS + 1);
    let over_limit = [ChunkInput {
        chunk_no: 0,
        content_nfc: &too_long,
    }];
    assert!(writer
        .add_document(&doc_with("d1", "o1", &over_limit))
        .is_err());
}

#[test]
fn query_limits_return_stable_errors() {
    let index = BookIndex::create_in_ram().unwrap();
    let reader = index.reader().unwrap();

    let empty = reader.recall(&RecallRequest::new("   ", "o1"));
    assert_eq!(empty.unwrap_err().to_string(), "query_empty");

    let raw_too_long = "a".repeat(1025);
    let too_long = reader.recall(&RecallRequest::new(&raw_too_long, "o1"));
    assert_eq!(too_long.unwrap_err().to_string(), "query_too_long");

    let normalized_too_long = "İ".repeat(40); // 40 raw scalars -> 80 normalized
    let too_long = reader.recall(&RecallRequest::new(&normalized_too_long, "o1"));
    assert_eq!(too_long.unwrap_err().to_string(), "query_too_long");

    let zero_width_only = reader.recall(&RecallRequest::new("\u{200B}\u{FEFF}", "o1"));
    assert_eq!(zero_width_only.unwrap_err().to_string(), "query_empty");
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let unique = format!(
            "tantivy-search-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        Self(std::env::temp_dir().join(unique))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn persistence_001_create_commit_reopen_preserves_candidates() {
    let temp = TempDir::new();
    {
        let index = BookIndex::create_in_dir(temp.path()).unwrap();
        let mut writer = index.writer().unwrap();
        let reader = index.reader().unwrap();
        let chunks = [ChunkInput {
            chunk_no: 0,
            content_nfc: "persisted text",
        }];
        add_and_reload(&mut writer, &reader, &doc_with("d1", "o1", &chunks));
    }

    let index = BookIndex::open_in_dir(temp.path()).unwrap();
    let reader = index.reader().unwrap();
    reader.reload().unwrap();
    assert_eq!(
        candidates(&reader, "persisted", "o1"),
        vec![("d1".into(), 0)]
    );
}

#[test]
fn cap_003_default_ten_thousand_boundary_truncates() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "boundary content",
    }];
    for number in 0..10_001 {
        let document_id = format!("d{number:05}");
        writer
            .add_document(&doc_with(&document_id, "o1", &chunks))
            .unwrap();
    }
    writer.commit().unwrap();
    reader.reload().unwrap();

    let request = RecallRequest::new("boundary", "o1");
    let response = reader.recall(&request).unwrap();
    assert!(response.truncated);
    assert!(response.terms[0].truncated);
    assert_eq!(response.terms[0].candidates.len(), MAX_CANDIDATES_PER_TERM);
}

#[test]
fn wr_001_second_writer_fails_to_acquire_lock() {
    let index = BookIndex::create_in_ram().unwrap();
    let _first = index.writer().unwrap();
    assert!(index.writer().is_err());
}

#[test]
fn wr_003_commit_is_invisible_until_explicit_reload() {
    let index = BookIndex::create_in_ram().unwrap();
    let mut writer = index.writer().unwrap();
    let reader = index.reader().unwrap();

    let chunks = [ChunkInput {
        chunk_no: 0,
        content_nfc: "visible after reload",
    }];
    writer.add_document(&doc_with("d1", "o1", &chunks)).unwrap();
    writer.commit().unwrap();

    assert!(candidates(&reader, "visible", "o1").is_empty());
    reader.reload().unwrap();
    assert_eq!(candidates(&reader, "visible", "o1"), vec![("d1".into(), 0)]);
}

#[test]
fn dir_001_two_indexes_cannot_share_a_directory() {
    let temp = TempDir::new();
    let index = BookIndex::create_in_dir(temp.path()).unwrap();
    drop(index);
    assert!(BookIndex::create_in_dir(temp.path()).is_err());
}

#[test]
fn yunge_import_limits_are_fixed() {
    assert_eq!(MAX_SOURCE_UPLOAD_BYTES, 200 * 1024 * 1024);
    assert_eq!(MAX_INGEST_UPLOAD_BYTES, 50 * 1024 * 1024);
    assert_eq!(MAX_PACKAGE_BYTES, 64 * 1024 * 1024);
}

#[test]
fn book_fields_is_copy() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<BookFields>();
}
