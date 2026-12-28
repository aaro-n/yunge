//! Deterministic synthetic corpus for recall and resource tests.
//!
//! Same seed must always produce byte-identical JSON and the same SHA-256 digest.
//! The digest goes into benchmark metadata (blueprints/04 §1 "需求到证据可追踪").

use serde::Serialize;
use sha2::{Digest, Sha256};
use tantivy_search::{CHUNK_OVERLAP_SCALARS, MAX_CHUNK_SCALARS};

use super::chunker;

#[derive(Debug, Clone, Serialize)]
pub struct Document {
    pub document_id: String,
    pub owner_id: String,
    pub content_version: u64,
    pub scope_version: u64,
    pub chunks: Vec<String>,
}

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        // SplitMix64 scrambling: a plain `seed | 1` makes adjacent seeds collide
        // (42 | 1 == 43 | 1), which would silently produce identical corpora.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self { state: z | 1 }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next_u64() as usize) % items.len()]
    }
}

/// CJK + latin + symbols, deliberately including characters that stress scalar
/// counting and case mapping.
const ALPHABET: &[char] = &[
    '长', '江', '大', '桥', '风', '雨', '山', '河', '灯', '书', '字', '句', '春', '秋', 'あ', 'ア',
    'a', 'b', 'c', 'x', 'y', 'z', '0', '1', '2', ' ', '#', '+', 'Ａ',
];

/// Generate `doc_count` documents, each long enough to produce roughly
/// `chunks_per_doc` chunks under the profile chunking rule.
pub fn generate_documents(seed: u64, doc_count: usize, chunks_per_doc: usize) -> Vec<Document> {
    let mut rng = XorShift64::new(seed);
    let mut documents = Vec::with_capacity(doc_count);

    let scalars_per_doc = if chunks_per_doc == 0 {
        0
    } else {
        MAX_CHUNK_SCALARS + (chunks_per_doc - 1) * (MAX_CHUNK_SCALARS - CHUNK_OVERLAP_SCALARS)
    };

    for index in 0..doc_count {
        let mut text = String::with_capacity(scalars_per_doc);
        for _ in 0..scalars_per_doc {
            text.push(*rng.pick(ALPHABET));
        }
        documents.push(Document {
            document_id: format!("doc-{:04}", index + 1),
            owner_id: format!("owner-{:02}", index % 3),
            content_version: (index as u64) + 1,
            scope_version: (index as u64) + 1,
            chunks: chunker::chunk_profile(&text),
        });
    }

    documents
}

/// Stable digest of a corpus, used to pin benchmark datasets.
pub fn digest(documents: &[Document]) -> String {
    let bytes = serde_json::to_vec(documents).expect("serialize synthetic corpus");
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}
