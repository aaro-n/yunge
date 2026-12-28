//! Custom `CharNgram` contract tests (decision D3, blueprints/06 §4.2).
//!
//! Positions are 0-based **scalar** indices; `byte_range` stays byte-based because
//! that is what Tantivy token offsets consume. Tantivy 0.27's `NgramTokenizer` sets
//! `position = 0` and emits byte offsets, so these tests pin what the built-in
//! tokenizer does not provide.

mod support;

use proptest::prelude::*;
use support::text::any_text;
use tantivy_search::char_ngram::{grams, Gram};

#[test]
fn tok_001_one_gram_positions_are_scalar_indices() {
    let out = grams("aあb", 1);
    assert_eq!(
        out,
        vec![
            Gram {
                text: "a".to_string(),
                position: 0,
                byte_range: 0..1
            },
            Gram {
                text: "あ".to_string(),
                position: 1,
                byte_range: 1..4
            },
            Gram {
                text: "b".to_string(),
                position: 2,
                byte_range: 4..5
            },
        ]
    );
}

#[test]
fn tok_002_two_grams_overlap_with_increasing_positions() {
    let out = grams("长江大桥", 2);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].text, "长江");
    assert_eq!(out[0].position, 0);
    assert_eq!(out[0].byte_range, 0..6);
    assert_eq!(out[1].text, "江大");
    assert_eq!(out[1].position, 1);
    assert_eq!(out[1].byte_range, 3..9);
    assert_eq!(out[2].text, "大桥");
    assert_eq!(out[2].position, 2);
    assert_eq!(out[2].byte_range, 6..12);
}

#[test]
fn tok_003_byte_range_is_independent_of_scalar_position() {
    let out = grams("𝄞x", 1);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].position, 0);
    assert_eq!(
        out[0].byte_range,
        0..4,
        "4-byte scalar must not be counted as 4 scalars"
    );
    assert_eq!(out[1].position, 1);
    assert_eq!(out[1].byte_range, 4..5);
}

#[test]
fn tok_004_gram_longer_than_input_is_empty() {
    assert!(grams("ab", 3).is_empty());
    assert!(grams("", 1).is_empty());
}

#[test]
fn tok_005_halfwidth_scalars_count_as_scalars() {
    // Halfwidth ka + halfwidth voiced mark: two scalars, six UTF-8 bytes.
    let out = grams("ｶﾞ", 2);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].position, 0);
    assert_eq!(out[0].byte_range, 0..6);
    assert_eq!(out[0].text, "ｶﾞ");
}

proptest! {
    #[test]
    fn tok_006_positions_are_contiguous_and_complete(text in any_text(), n in 1usize..4) {
        let scalars = text.chars().count();
        let out = grams(&text, n);
        let expected = if scalars < n { 0 } else { scalars - n + 1 };
        prop_assert_eq!(out.len(), expected);
        for (index, gram) in out.iter().enumerate() {
            prop_assert_eq!(gram.position, index);
            prop_assert!(gram.byte_range.start < gram.byte_range.end);
            prop_assert_eq!(&text[gram.byte_range.clone()], gram.text.as_str());
        }
    }
}
