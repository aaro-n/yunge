//! Shared proptest strategies for the test suite.

use proptest::prelude::*;

/// Arbitrary but bounded UTF-8 text (any scalar, including 4-byte and combining).
pub fn any_text() -> impl Strategy<Value = String> {
    proptest::collection::vec(prop::char::any(), 0..24)
        .prop_map(|chars| chars.into_iter().collect())
}
