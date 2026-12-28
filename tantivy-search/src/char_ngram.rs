//! Custom scalar-aware n-gram tokenizer (contract: `blueprints/01 §4`, decision D3).
//!
//! Tantivy 0.27's built-in `NgramTokenizer` hardcodes `token.position = 0` and emits
//! UTF-8 byte offsets, so the profile needs its own implementation.

use std::ops::Range;

/// One emitted n-gram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gram {
    /// The gram text, sliced from the normalized chunk.
    pub text: String,
    /// 0-based scalar index of the gram's first scalar within the input.
    pub position: usize,
    /// UTF-8 byte range within the input, for Tantivy token offsets.
    pub byte_range: Range<usize>,
}

/// Enumerate every `n`-scalar gram of `input`, in increasing start position.
///
/// `n == 0` yields no grams. Test IDs: TOK-001..TOK-006 (`blueprints/06 §4.2`).
pub fn grams(input: &str, n: usize) -> Vec<Gram> {
    if n == 0 {
        return Vec::new();
    }

    let scalars: Vec<(usize, char)> = input.char_indices().collect();
    if n > scalars.len() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(scalars.len() - n + 1);
    for start in 0..=scalars.len() - n {
        let byte_start = scalars[start].0;
        let byte_end = scalars
            .get(start + n)
            .map_or(input.len(), |(offset, _)| *offset);
        out.push(Gram {
            text: input[byte_start..byte_end].to_string(),
            position: start,
            byte_range: byte_start..byte_end,
        });
    }
    out
}
