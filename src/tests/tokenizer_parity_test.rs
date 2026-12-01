//! 对拍：Tantivy 内置 `NgramTokenizer` vs 云阁 `normalize`（`60` §8 / Q-6 / Q-11）。
//!
//! 目的：证明「先把文本 normalize，再交给内置 tokenizer」能产出契约要求的
//! unigram/bigram，且码点边界、跨空白行为、偏移单位都符合预期。

use tantivy::tokenizer::{NgramTokenizer, TokenStream, Tokenizer};

use crate::search::normalizer::normalize;

#[derive(Debug, Clone)]
struct Tok {
    text: String,
    offset_from: usize,
    offset_to: usize,
    position: usize,
}

fn tokenize(raw: &str, min: usize, max: usize) -> Vec<Tok> {
    // 契约要求：索引侧先 normalize，再交给 tokenizer
    let text = normalize(raw);
    let mut tk = NgramTokenizer::all_ngrams(min, max).expect("valid ngram tokenizer");
    let mut stream = tk.token_stream(&text);
    let mut out = Vec::new();
    while stream.advance() {
        let t = stream.token();
        out.push(Tok {
            text: t.text.clone(),
            offset_from: t.offset_from,
            offset_to: t.offset_to,
            position: t.position,
        });
    }
    out
}

fn texts(raw: &str, min: usize, max: usize) -> Vec<String> {
    tokenize(raw, min, max)
        .into_iter()
        .map(|t| t.text)
        .collect()
}

#[test]
fn cjk_bigrams_match_contract() {
    assert_eq!(texts("人工智能", 2, 2), vec!["人工", "工智", "智能"]);
    assert_eq!(
        texts("人工智能技术", 2, 2),
        vec!["人工", "工智", "智能", "能技", "技术"]
    );
}

#[test]
fn cjk_unigrams_match_contract() {
    assert_eq!(texts("人工智能", 1, 1), vec!["人", "工", "智", "能"]);
}

#[test]
fn latin_substring_recall_is_possible() {
    // normalize 先做小写，因此 tokenizer 看到的是 postgresql
    assert_eq!(normalize("PostgreSQL"), "postgresql");
    let g = texts("PostgreSQL", 2, 2);
    for need in ["gr", "re", "es"] {
        assert!(g.iter().any(|t| t == need), "缺少 gram {need}，实际 {g:?}");
    }
}

#[test]
fn normalization_happens_before_tokenization() {
    // 全角 → 半角 → 小写后与纯半角输入完全一致
    assert_eq!(texts("Ｐｏｓｔｇｒｅ", 2, 2), texts("postgre", 2, 2));
    // 全角标点折叠后可以被检索
    assert_eq!(
        texts("Ｈｅｌｌｏ，Ｗｏｒｌｄ", 2, 2),
        texts("hello,world", 2, 2)
    );
}

#[test]
fn halfwidth_kana_compounds_before_tokenizing() {
    // ｶﾞ 先归一化成 ガ（单字符），因此没有 bigram
    assert_eq!(normalize("ｶﾞ"), "ガ");
    assert_eq!(texts("ｶﾞ", 1, 1), vec!["ガ"]);
    assert!(texts("ｶﾞ", 2, 2).is_empty());
}

#[test]
fn whitespace_breaks_substring() {
    // 「人工 智能」不含连续子串「工智」，所以查询 人工智 不会命中（语义正确）
    let g = texts("人工 智能", 2, 2);
    assert!(g.iter().any(|t| t == "工 "), "应存在跨空白的 gram: {g:?}");
    assert!(!g.iter().any(|t| t == "工智"), "不应存在 工智: {g:?}");
}

#[test]
fn offsets_are_utf8_bytes_not_scalars() {
    let toks = tokenize("人工智能", 2, 2);
    assert_eq!(toks[0].offset_from, 0);
    assert_eq!(toks[1].offset_from, 3); // 每个汉字 3 字节
    assert_eq!(toks[2].offset_from, 6);
    assert_eq!(toks[0].offset_to, 6);
}

#[test]
fn position_is_always_zero() {
    // 内置 NgramTokenizer 的 position 恒为 0（60 §8），因此不依赖引擎位置
    for t in tokenize("人工智能技术", 2, 2) {
        assert_eq!(t.position, 0);
    }
}

#[test]
fn duplicate_grams_must_be_deduped_on_query_side() {
    let g = texts("aaaa", 2, 2);
    assert_eq!(g, vec!["aa", "aa", "aa"]);
    let mut uniq = g.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq, vec!["aa"]);
}

#[test]
fn mixed_cjk_latin_grams() {
    assert_eq!(normalize("Rust语言"), "rust语言");
    let g = texts("Rust语言", 2, 2);
    for need in ["ru", "us", "st", "t语", "语言"] {
        assert!(g.iter().any(|t| t == need), "缺少 {need}，实际 {g:?}");
    }
}

#[test]
fn unigram_covers_every_query_char() {
    let text = "人工智能 Rust 2026";
    let uni = texts(text, 1, 1);
    for ch in normalize(text).chars().filter(|c| !c.is_whitespace()) {
        assert!(
            uni.iter().any(|t| t.chars().eq(std::iter::once(ch))),
            "单字 {ch} 未被索引"
        );
    }
}
