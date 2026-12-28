//! Tantivy adapter for the scalar-aware `CharNgram` tokenizer.
//!
//! Tantivy 0.27's `NgramTokenizer` hardcodes `position = 0`, so it cannot
//! provide the profile's scalar positions for `content_bi` (`D3`). This adapter
//! reuses `crate::char_ngram::grams`, which already defines the position and
//! byte-range semantics.

use ::tantivy::tokenizer::{Token, TokenStream, Tokenizer};

use crate::char_ngram::{grams, Gram};
use crate::MAX_TOKEN_LEN;

/// Scalar-aware n-gram tokenizer.
#[derive(Clone, Debug)]
pub struct CharNgramTokenizer {
    n: usize,
}

impl CharNgramTokenizer {
    /// Creates a tokenizer that emits every `n`-scalar gram.
    pub fn new(n: usize) -> Self {
        assert!(n > 0, "n must be positive");
        Self { n }
    }
}

/// Token stream over precomputed grams.
pub struct CharNgramTokenStream {
    grams: Vec<Gram>,
    cursor: usize,
    token: Token,
}

impl Tokenizer for CharNgramTokenizer {
    type TokenStream<'a> = CharNgramTokenStream;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        CharNgramTokenStream {
            grams: grams(text, self.n),
            cursor: 0,
            token: Token::default(),
        }
    }
}

impl TokenStream for CharNgramTokenStream {
    fn advance(&mut self) -> bool {
        let Some(gram) = self.grams.get(self.cursor) else {
            return false;
        };
        self.cursor += 1;

        self.token.text.clear();
        self.token.text.push_str(&gram.text);
        self.token.position = gram.position;
        self.token.offset_from = gram.byte_range.start;
        self.token.offset_to = gram.byte_range.end;
        self.token.position_length = 1;

        // The profile only emits 1/2-scalar grams, so this is unreachable today.
        // Keep the assertion loud so a future parameter change cannot silently
        // feed Tantivy a token it would drop downstream.
        assert!(
            self.token.text.len() <= MAX_TOKEN_LEN,
            "token exceeds MAX_TOKEN_LEN: {} bytes",
            self.token.text.len()
        );
        true
    }

    fn token(&self) -> &Token {
        &self.token
    }

    fn token_mut(&mut self) -> &mut Token {
        &mut self.token
    }
}
