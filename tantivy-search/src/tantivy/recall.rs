//! Candidate recall (`blueprints/01 §3.2/§4`, `blueprints/03 §4`).
//!
//! The engine returns chunk candidates, not exact matches and not body text.
//! Scope filters are part of the query, so the per-term cap counts only
//! in-scope candidates. A term whose enumeration stops at the cap is marked
//! `truncated`; truncation is never presented as a complete result.

use std::collections::HashSet;

use ::tantivy::query::{BooleanQuery, EnableScoring, Occur, Query, TermQuery, Weight};
use ::tantivy::schema::{IndexRecordOption, Value};
use ::tantivy::{
    DocAddress, DocId, DocSet, Searcher, SegmentReader, TantivyDocument, Term, TERMINATED,
};

use crate::char_ngram::grams;
use crate::normalizer::normalize;
use crate::tantivy::error::{BookError, BookResult};
use crate::tantivy::schema::BookFields;
use crate::{MAX_CANDIDATES_PER_TERM, MAX_QUERY_BYTES, MAX_QUERY_SCALARS};

/// Request for candidate recall. `query` is the raw user query; the engine
/// applies `nfc-v1` itself and never hands it to a generic query parser.
#[derive(Clone, Copy, Debug)]
pub struct RecallRequest<'a> {
    pub query: &'a str,
    pub owner_id: &'a str,
    pub document_id: Option<&'a str>,
    pub library_id: Option<&'a str>,
    pub collection_ids: &'a [&'a str],
    pub max_candidates_per_term: usize,
}

impl<'a> RecallRequest<'a> {
    /// Creates a request with the profile's 10,000 candidate cap.
    pub fn new(query: &'a str, owner_id: &'a str) -> Self {
        Self {
            query,
            owner_id,
            document_id: None,
            library_id: None,
            collection_ids: &[],
            max_candidates_per_term: MAX_CANDIDATES_PER_TERM,
        }
    }
}

/// One chunk candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub document_id: String,
    pub content_version: u64,
    pub chunk_no: u64,
}

/// Candidates for one normalized query term.
#[derive(Clone, Debug)]
pub struct TermRecall {
    pub term: String,
    pub candidates: Vec<Candidate>,
    pub truncated: bool,
}

/// Per-request recall result.
#[derive(Clone, Debug)]
pub struct RecallResponse {
    pub terms: Vec<TermRecall>,
    pub truncated: bool,
}

/// Enumerates candidates for each normalized query term.
pub fn recall(
    searcher: &Searcher,
    fields: BookFields,
    request: &RecallRequest<'_>,
) -> BookResult<RecallResponse> {
    if request.query.len() > MAX_QUERY_BYTES {
        return Err(BookError::QueryTooLong);
    }
    let normalized = normalize(request.query);
    if normalized.chars().count() > MAX_QUERY_SCALARS {
        return Err(BookError::QueryTooLong);
    }
    let terms: Vec<&str> = normalized.split_whitespace().collect();
    if terms.is_empty() || normalized.chars().all(is_zero_width) {
        return Err(BookError::EmptyQuery);
    }

    let cap = request
        .max_candidates_per_term
        .clamp(1, MAX_CANDIDATES_PER_TERM);
    let mut term_recalls = Vec::with_capacity(terms.len());

    for term in terms {
        let query = build_query(fields, term, request)?;
        let weight = query.weight(EnableScoring::disabled_from_searcher(searcher))?;
        let (candidates, truncated) = enumerate(weight.as_ref(), searcher, fields, cap)?;
        term_recalls.push(TermRecall {
            term: term.to_string(),
            candidates,
            truncated,
        });
    }

    let truncated = term_recalls.iter().any(|term| term.truncated);
    Ok(RecallResponse {
        terms: term_recalls,
        truncated,
    })
}

fn build_query(
    fields: BookFields,
    term: &str,
    request: &RecallRequest<'_>,
) -> BookResult<BooleanQuery> {
    let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();

    if term.chars().count() == 1 {
        for gram in grams(term, 1) {
            clauses.push((Occur::Must, term_query(fields.content_uni, &gram.text)));
        }
    } else {
        let mut seen = HashSet::new();
        for gram in grams(term, 2) {
            if seen.insert(gram.text.clone()) {
                clauses.push((Occur::Must, term_query(fields.content_bi, &gram.text)));
            }
        }
    }

    clauses.push((Occur::Must, term_query(fields.owner_id, request.owner_id)));
    if let Some(document_id) = request.document_id {
        clauses.push((Occur::Must, term_query(fields.document_id, document_id)));
    }
    if let Some(library_id) = request.library_id {
        clauses.push((Occur::Must, term_query(fields.library_id, library_id)));
    }
    if !request.collection_ids.is_empty() {
        let should: Vec<(Occur, Box<dyn Query>)> = request
            .collection_ids
            .iter()
            .map(|collection_id| {
                (
                    Occur::Should,
                    term_query(fields.collection_ids, collection_id),
                )
            })
            .collect();
        clauses.push((Occur::Must, Box::new(BooleanQuery::new(should))));
    }

    Ok(BooleanQuery::new(clauses))
}

fn term_query(field: ::tantivy::schema::Field, text: &str) -> Box<dyn Query> {
    Box::new(TermQuery::new(
        Term::from_field_text(field, text),
        IndexRecordOption::Basic,
    ))
}

fn enumerate(
    weight: &dyn Weight,
    searcher: &Searcher,
    fields: BookFields,
    cap: usize,
) -> BookResult<(Vec<Candidate>, bool)> {
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    let mut truncated = false;

    'segments: for (segment_ord, segment_reader) in searcher.segment_readers().iter().enumerate() {
        let mut scorer = weight.scorer(segment_reader, 1.0)?;
        let mut doc = scorer.doc();
        while doc != TERMINATED {
            if is_alive(segment_reader, doc) {
                let candidate = read_candidate(searcher, segment_ord as u32, doc, fields)?;
                let key = (
                    candidate.document_id.clone(),
                    candidate.content_version,
                    candidate.chunk_no,
                );
                if seen.insert(key) {
                    if candidates.len() >= cap {
                        truncated = true;
                        break 'segments;
                    }
                    candidates.push(candidate);
                }
            }
            doc = scorer.advance();
        }
    }

    candidates.sort_by(|left, right| {
        left.document_id
            .cmp(&right.document_id)
            .then(left.chunk_no.cmp(&right.chunk_no))
            .then(left.content_version.cmp(&right.content_version))
    });
    Ok((candidates, truncated))
}

fn is_zero_width(scalar: char) -> bool {
    matches!(
        scalar as u32,
        0x200B..=0x200F | 0x2060..=0x2064 | 0xFEFF
    )
}

fn is_alive(reader: &SegmentReader, doc: DocId) -> bool {
    reader
        .alive_bitset()
        .is_none_or(|alive_bitset| alive_bitset.is_alive(doc))
}

fn read_candidate(
    searcher: &Searcher,
    segment_ord: u32,
    doc_id: DocId,
    fields: BookFields,
) -> BookResult<Candidate> {
    let document: TantivyDocument = searcher.doc(DocAddress::new(segment_ord, doc_id))?;
    let document_id = document
        .get_first(fields.document_id)
        .and_then(|value| value.as_str())
        .ok_or(BookError::MalformedCandidate)?;
    let content_version = document
        .get_first(fields.content_version)
        .and_then(|value| value.as_u64())
        .ok_or(BookError::MalformedCandidate)?;
    let chunk_no = document
        .get_first(fields.chunk_no)
        .and_then(|value| value.as_u64())
        .ok_or(BookError::MalformedCandidate)?;

    Ok(Candidate {
        document_id: document_id.to_string(),
        content_version,
        chunk_no,
    })
}
