//! `nfc-v1` contract tests (blueprints/01 §3.1, blueprints/06 §4.1).
//!
//! `NORM-012` is data-driven from the approved fixture; `NORM-001..011` and
//! `NORM-015..022` are derived from the written spec. The derived cases are *not*
//! a substitute for the 207 approved vectors (blueprints/04:30) — they only
//! localize failures.

mod support;

use support::chunker::chunk_profile;
use support::fixture;
use tantivy_search::normalizer::{normalize, UNICODE_VERSION};
use tantivy_search::{
    LOWERCASE_SEMANTICS, MAX_CHUNK_SCALARS, MAX_QUERY_SCALARS, RUST_UNICODE_VERSION,
};

#[test]
fn norm_012_approved_vectors_are_byte_exact() {
    let vectors = fixture::normalizer_vectors().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        vectors.len(),
        207,
        "fixture must contain 207 approved vectors"
    );

    let mut failures = Vec::new();
    for vector in &vectors {
        let actual = normalize(&vector.input);
        if actual != vector.expected {
            failures.push(format!(
                "{}: input={:?} expected={:?} actual={:?}",
                vector.id, vector.input, vector.expected, actual
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} approved vector(s) differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn norm_001_nfc_composes_decomposed_sequence() {
    assert_eq!(normalize("e\u{301}"), "é");
}

#[test]
fn norm_002_normalization_is_idempotent() {
    let once = normalize("ＡＢＣ ｶﾞ ①");
    let twice = normalize(&once);
    assert_eq!(once, twice, "nfc-v1 must be idempotent");
}

#[test]
fn norm_003_halfwidth_katakana_becomes_fullwidth() {
    assert_eq!(normalize("ｶ"), "カ");
}

#[test]
fn norm_004_halfwidth_voiced_mark_composes() {
    let normalized = normalize("ｶﾞ");
    assert_eq!(normalized, "ガ");
    assert_eq!(
        normalized.chars().count(),
        1,
        "must compose into one scalar"
    );
}

#[test]
fn norm_005_fullwidth_ascii_becomes_halfwidth() {
    assert_eq!(normalize("ＡＢＣ１２３"), "abc123");
}

#[test]
fn norm_006_whitespace_collapses_and_trims() {
    assert_eq!(normalize(" \tA\u{3000}B\n "), "a b");
}

#[test]
fn norm_007_default_lowercase_not_full_case_folding() {
    assert_eq!(normalize("ABCÄ"), "abcä");
    assert_eq!(
        normalize("İ"),
        "i\u{307}",
        "Unicode default lowercase maps U+0130 to i + combining dot"
    );
}

#[test]
fn norm_008_no_compatibility_decomposition() {
    assert_eq!(
        normalize("①"),
        "①",
        "NFKC is forbidden: ① must not become 1"
    );
    assert_eq!(normalize("ﬁ"), "ﬁ", "ligature must not be expanded");
    assert_eq!(
        normalize("㍿"),
        "㍿",
        "CJK compatibility ideograph must not expand"
    );
}

#[test]
fn norm_009_zero_width_scalars_are_preserved() {
    assert_eq!(normalize("\u{200B}a\u{200B}"), "\u{200B}a\u{200B}");
}

#[test]
fn norm_010_pipeline_order_matters() {
    // Mapping must happen before the final NFC, otherwise the composed form is missed.
    let composed = normalize("ｶﾞ");
    assert_eq!(composed.chars().count(), 1);
    // Fullwidth space is not fullwidth ASCII; step 4 has to handle it.
    assert_eq!(normalize("Ａ\u{3000}Ｂ"), "a b");
}

#[test]
fn norm_011_multibyte_and_combining_boundaries_survive() {
    assert_eq!(normalize("𝄞\u{301}x"), "𝄞\u{301}x");
}

#[test]
fn norm_015_sigma_is_context_free_for_substrings() {
    assert_eq!(normalize("Σ"), "σ");
    assert_eq!(normalize("ΟΣ"), "οσ");
    assert_eq!(normalize("ΟΣΑ"), "οσα");
    assert!(
        normalize("ΟΣΑ").contains(&normalize("ΟΣ")),
        "string-level Final_Sigma would make ΟΣ a non-matching prefix of ΟΣΑ"
    );
    assert!(!normalize("ΟΣ").contains('ς'));
    assert_eq!(
        normalize("ς"),
        "ς",
        "variant folding is not part of nfc-v1; a later explicit ς→σ step would bump the version"
    );
}

#[test]
fn norm_016_one_to_many_lowercase_is_explicit() {
    let dotted = normalize("İ");
    assert_eq!(dotted, "i\u{307}");
    assert_eq!(dotted.chars().count(), 2);
    assert_eq!(normalize("ẞ"), "ß");
}

#[test]
fn norm_017_nfc_and_lowercase_order_is_stable() {
    assert_eq!(normalize("I\u{307}"), "i\u{307}");
    assert_eq!(normalize("İ"), "i\u{307}");
    assert_eq!(normalize("e\u{301}"), "é");
}

#[test]
fn norm_018_unicode_whitespace_boundaries_collapse() {
    let whitespace = [
        '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2007}', '\u{202F}', '\u{205F}', '\u{3000}',
        '\u{2028}', '\u{2029}', '\u{0085}', '\u{000B}', '\u{000C}',
    ];
    for scalar in whitespace {
        let input = format!("a{scalar}b");
        assert_eq!(
            normalize(&input),
            "a b",
            "U+{:04X} must collapse to one ASCII space",
            scalar as u32
        );
    }
    assert_eq!(normalize("\u{200B}a\u{200B}"), "\u{200B}a\u{200B}");
    assert_eq!(normalize("\u{FEFF}a"), "\u{FEFF}a");
}

#[test]
fn norm_019_one_to_many_expansion_counts_toward_limits() {
    let query = "İ".repeat(MAX_QUERY_SCALARS);
    let normalized_query = normalize(&query);
    assert_eq!(normalized_query.chars().count(), MAX_QUERY_SCALARS * 2);
    assert!(normalized_query.chars().count() > MAX_QUERY_SCALARS);

    let chunk = "İ".repeat(MAX_CHUNK_SCALARS);
    let normalized_chunk = normalize(&chunk);
    assert_eq!(normalized_chunk.chars().count(), MAX_CHUNK_SCALARS * 2);
    assert_eq!(normalized_chunk.len(), MAX_CHUNK_SCALARS * 3);
}

#[test]
fn norm_020_halfwidth_katakana_full_table() {
    let cases = [
        ("ｶﾞ", "ガ"),
        ("ｳﾞ", "ヴ"),
        ("ﾊﾟ", "パ"),
        ("ﾊﾞ", "バ"),
        ("ｱ", "ア"),
        ("ｦ", "ヲ"),
        ("ﾟ", "\u{309A}"),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize(input), expected);
    }

    for code in 0xFF61..=0xFF9F {
        let scalar = char::from_u32(code).expect("valid halfwidth katakana scalar");
        let normalized = normalize(&scalar.to_string());
        assert!(
            !normalized
                .chars()
                .any(|out| ('\u{FF61}'..='\u{FF9F}').contains(&out)),
            "U+{code:04X} left a halfwidth scalar: {normalized:?}"
        );
    }
}

#[test]
fn norm_021_unicode_tables_are_aligned() {
    assert_eq!(LOWERCASE_SEMANTICS, "scalar-default-v1");
    assert_eq!(
        RUST_UNICODE_VERSION, UNICODE_VERSION,
        "ADR-002 requires NFC and lowercase to use the same Unicode data version"
    );
    assert_eq!(
        RUST_UNICODE_VERSION,
        (17, 0, 0),
        "ADR-002 pins Rust 1.96.1 + unicode-normalization 0.1.25 to Unicode 17.0.0"
    );
}

#[test]
fn norm_022_chunk_boundary_keeps_substring_normalization() {
    // Exactly 64 scalars, ending in a context-sensitive-looking sigma pair.
    let raw_query = format!("{}{}", "α".repeat(62), "ΟΣ");
    assert_eq!(raw_query.chars().count(), 64);
    let query = normalize(&raw_query);
    assert_eq!(query.chars().count(), 64);

    // Place the query so that it ends exactly at the first 1024-scalar boundary.
    let text = format!("{}{}{}", "β".repeat(960), raw_query, "γ".repeat(1020));
    let chunks = chunk_profile(&text);
    assert!(
        chunks.iter().any(|chunk| normalize(chunk).contains(&query)),
        "the normalized 64-scalar query must survive chunk boundaries"
    );
}
