//! 归一化 golden vectors —— `60-搜索语义与后端契约` Q-6 / Q-11。
//!
//! 规则来源：`60` §5（NFC → 假名宽度 → 全角 ASCII → 空白折叠 → 小写 → NFC）。
//! 这里刻意把期望值写死（而不是调用实现自证），便于以后更换实现时对拍。

use crate::search::normalizer::{
    normalize, normalize_with_map, MAX_QUERY_CHARS, NORMALIZER_VERSION,
};

fn norm(s: &str) -> String {
    normalize(s)
}

fn same(a: &str, b: &str) {
    assert_eq!(
        norm(a),
        norm(b),
        "期望等价但不等价: {a:?} -> {:?} vs {b:?} -> {:?}",
        norm(a),
        norm(b)
    );
}

fn diff(a: &str, b: &str) {
    assert_ne!(norm(a), norm(b), "期望不等价但等价: {a:?} vs {b:?}");
}

#[test]
fn version_and_limit_are_pinned() {
    assert_eq!(NORMALIZER_VERSION, "nfc-v1");
    assert_eq!(MAX_QUERY_CHARS, 64);
}

// ── 1. NFC 规范等价 ──

#[test]
fn nfc_equivalences() {
    same("é", "e\u{301}");
    same("Å", "A\u{30A}");
    same("ñ", "n\u{303}");
    same("ü", "u\u{308}");
    same("日本語", "日本語");
    same("한국어", "\u{D55C}\u{AD6D}\u{C5B4}");
}

// ── 2. 全角 ASCII → 半角（含全角标点）──

#[test]
fn fullwidth_ascii_equivalences() {
    same("Ａ", "A");
    same("１", "1");
    same("ａｂｃ", "abc");
    same("１２３", "123");
    same("ＡＢＣ　１２３", "abc 123");
    same("！？", "!?");
    same("：；，", ":;,");
    same("（）", "()");
    same("－", "-");
    same("＝", "=");
    same("ｈｅｌｌｏ", "hello");
}

#[test]
fn fullwidth_ascii_covers_whole_range() {
    // U+FF01..=U+FF5E 全部应映射到 U+0021..=U+007E
    for code in 0xFF01u32..=0xFF5E {
        let full = char::from_u32(code).expect("valid fullwidth");
        let half = char::from_u32(code - 0xFEE0).expect("valid ascii");
        same(&full.to_string(), &half.to_string());
    }
}

// ── 3. 半角片假名 → 全角（显式表 + 浊音合成）──

const KANA_PAIRS: &[(char, char)] = &[
    ('\u{FF66}', '\u{30F2}'),
    ('\u{FF67}', '\u{30A1}'),
    ('\u{FF68}', '\u{30A3}'),
    ('\u{FF69}', '\u{30A5}'),
    ('\u{FF6A}', '\u{30A7}'),
    ('\u{FF6B}', '\u{30A9}'),
    ('\u{FF6C}', '\u{30E3}'),
    ('\u{FF6D}', '\u{30E5}'),
    ('\u{FF6E}', '\u{30E7}'),
    ('\u{FF6F}', '\u{30C3}'),
    ('\u{FF70}', '\u{30FC}'),
    ('\u{FF71}', '\u{30A2}'),
    ('\u{FF72}', '\u{30A4}'),
    ('\u{FF73}', '\u{30A6}'),
    ('\u{FF74}', '\u{30A8}'),
    ('\u{FF75}', '\u{30AA}'),
    ('\u{FF76}', '\u{30AB}'),
    ('\u{FF77}', '\u{30AD}'),
    ('\u{FF78}', '\u{30AF}'),
    ('\u{FF79}', '\u{30B1}'),
    ('\u{FF7A}', '\u{30B3}'),
    ('\u{FF7B}', '\u{30B5}'),
    ('\u{FF7C}', '\u{30B7}'),
    ('\u{FF7D}', '\u{30B9}'),
    ('\u{FF7E}', '\u{30BB}'),
    ('\u{FF7F}', '\u{30BD}'),
    ('\u{FF80}', '\u{30BF}'),
    ('\u{FF81}', '\u{30C1}'),
    ('\u{FF82}', '\u{30C4}'),
    ('\u{FF83}', '\u{30C6}'),
    ('\u{FF84}', '\u{30C8}'),
    ('\u{FF85}', '\u{30CA}'),
    ('\u{FF86}', '\u{30CB}'),
    ('\u{FF87}', '\u{30CC}'),
    ('\u{FF88}', '\u{30CD}'),
    ('\u{FF89}', '\u{30CE}'),
    ('\u{FF8A}', '\u{30CF}'),
    ('\u{FF8B}', '\u{30D2}'),
    ('\u{FF8C}', '\u{30D5}'),
    ('\u{FF8D}', '\u{30D8}'),
    ('\u{FF8E}', '\u{30DB}'),
    ('\u{FF8F}', '\u{30DE}'),
    ('\u{FF90}', '\u{30DF}'),
    ('\u{FF91}', '\u{30E0}'),
    ('\u{FF92}', '\u{30E1}'),
    ('\u{FF93}', '\u{30E2}'),
    ('\u{FF94}', '\u{30E4}'),
    ('\u{FF95}', '\u{30E6}'),
    ('\u{FF96}', '\u{30E8}'),
    ('\u{FF97}', '\u{30E9}'),
    ('\u{FF98}', '\u{30EA}'),
    ('\u{FF99}', '\u{30EB}'),
    ('\u{FF9A}', '\u{30EC}'),
    ('\u{FF9B}', '\u{30ED}'),
    ('\u{FF9C}', '\u{30EF}'),
    ('\u{FF9D}', '\u{30F3}'),
];

#[test]
fn halfwidth_katakana_maps_to_fullwidth() {
    for (half, full) in KANA_PAIRS {
        same(&half.to_string(), &full.to_string());
    }
}

#[test]
fn halfwidth_kana_with_voicing_composes() {
    // 半角浊点/半浊点应经最后一步 NFC 合成
    same("ｶﾞ", "ガ");
    same("ｳﾞ", "ヴ");
    same("ﾊﾟ", "パ");
    same("ﾊﾞ", "バ");
    same("ﾎﾞ", "ボ");
}

// ── 4. 空白折叠 ──

#[test]
fn whitespace_is_collapsed() {
    same("  a  ", "a");
    same("a\tb", "a b");
    same("a\nb", "a b");
    same("a\r\nb", "a b");
    same("a\u{3000}b", "a b");
    same("a   b", "a b");
    same("\u{3000}", "");
    same("   ", "");
}

// ── 5. 小写折叠（Unicode 默认映射，非 full case folding）──

#[test]
fn latin_case_folding() {
    same("ABC", "abc");
    same("Ä", "ä");
    same("MixedCase", "mixedcase");
    // İ 的默认小写是 i + U+0307（两字符），这是预期行为
    same("\u{130}", "i\u{307}");
    // ß 不应展开成 ss（那是 full case folding）
    same("ß", "ß");
    diff("ß", "ss");
}

// ── 6. 必须保持区别（防 NFKC）──

#[test]
fn must_not_fold() {
    diff("①", "1");
    diff("②", "2");
    diff("㍑", "リットル");
    diff("½", "1/2");
    diff("ﬁ", "fi");
    diff("か", "カ");
    diff("ぁ", "ァ");
    diff("、", ",");
    diff("。", ".");
    diff("・", "·");
    diff("Å", "A");
}

// ── 7. 幂等性 ──

#[test]
fn normalization_is_idempotent() {
    for raw in [
        "",
        " ",
        "Ａ",
        "ｶﾞ",
        "É",
        "人 工 智 能",
        "a\u{3000}b",
        "①②",
        "Mixed ＡＢＣ",
        "ｈｅｌｌｏ　ｗｏｒｌｄ",
        "İ",
    ] {
        let once = norm(raw);
        let twice = norm(&once);
        assert_eq!(once, twice, "不幂等: {raw:?}");
    }
}

// ── 8. 偏移映射（输出字符 → NFC 字符下标）──

#[test]
fn offset_map_points_back_to_nfc() {
    let n = normalize_with_map("ＡＢ");
    assert_eq!(n.text, "ab");
    assert_eq!(n.nfc_char_offsets, vec![0, 1]);

    // 合成后字符继承首个分量的下标
    let n = normalize_with_map("ｶﾞ");
    assert_eq!(n.text, "ガ");
    assert_eq!(n.nfc_char_offsets, vec![0]);

    // 首部空白被裁剪，映射仍指向原字符
    let n = normalize_with_map(" Ａ");
    assert_eq!(n.text, "a");
    assert_eq!(n.nfc_char_offsets, vec![1]);

    // 空白折叠保留首个空白的位置
    let n = normalize_with_map("a  b");
    assert_eq!(n.text, "a b");
    assert_eq!(n.nfc_char_offsets, vec![0, 1, 3]);

    // 映射长度恒等于输出字符数
    for raw in ["", "abc", "ＡＢＣ", "ｶﾞｷﾞ", "a\u{3000}b c"] {
        let n = normalize_with_map(raw);
        assert_eq!(n.nfc_char_offsets.len(), n.text.chars().count());
        assert_eq!(n.text, normalize(raw));
    }
}

// ── 9. 中文/混排冒烟 ──

#[test]
fn cjk_and_mixed_smoke() {
    same("人工智能", "人工智能");
    same("人工智能", " 人工智能 ");
    same("Rust语言", "rust语言");
    same("Ｒｕｓｔ　语言", "rust 语言");
    same("三体", "三体");
    diff("智能", "人工智能"); // 子串关系不等于归一化等价，验证这里只做归一化
}
