//! Oracle self-checks. These must stay green: they prove the judge itself works
//! before any engine result is compared against it (blueprints/06 §6.1).

mod support;

use proptest::prelude::*;
use support::oracle;
use support::text::any_text;

#[test]
fn oracle_001_known_overlapping_offsets() {
    assert_eq!(oracle::reference_hits("abababa", "aba"), vec![0, 2, 4]);
    assert_eq!(oracle::reference_hits("长江大桥", "大桥"), vec![6]);
    assert_eq!(oracle::reference_hits("aaa", ""), Vec::<usize>::new());
    assert_eq!(oracle::reference_hits("", "a"), Vec::<usize>::new());
    assert_eq!(oracle::reference_hits("a", "aa"), Vec::<usize>::new());
}

#[test]
fn oracle_002_multibyte_query_offsets_are_byte_based() {
    assert_eq!(oracle::reference_hits("あああ", "あ"), vec![0, 3, 6]);
    assert_eq!(oracle::reference_hits("𝄞𝄞", "𝄞"), vec![0, 4]);
}

#[test]
fn oracle_003_byte_window_scan_agrees_on_fixed_cases() {
    for (text, query) in [
        ("abcabc", "abc"),
        ("aaaa", "aa"),
        ("长江长江", "长江"),
        ("C++ and #", "#"),
        ("", ""),
        ("x", "xyz"),
    ] {
        assert_eq!(
            oracle::reference_hits(text, query),
            oracle::naive_byte_hits(text, query),
            "oracle disagreement for text={text:?} query={query:?}"
        );
    }
}

proptest! {
    #[test]
    fn oracle_004_two_independent_implementations_agree(text in any_text(), query in any_text()) {
        prop_assume!(!query.is_empty());
        prop_assert_eq!(
            oracle::reference_hits(&text, &query),
            oracle::naive_byte_hits(&text, &query)
        );
    }
}
