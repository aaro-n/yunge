//! 搜索文本归一化 —— `60-搜索语义与后端契约` §5 的唯一实现。
//!
//! 固定管道（索引侧与查询侧必须逐字节同构）：
//!   1. Unicode **NFC**（唯一通用归一化；禁 NFKC / NFKD）
//!   2. 日文半角片假名 → 全角（显式映射表，`U+FF66..=U+FF9F`）
//!   3. 全角 ASCII → 半角（显式映射，`U+FF01..=U+FF5E`）
//!   4. 空白折叠（连续空白 → 单个空格，首尾裁剪）
//!   5. 拉丁小写折叠（Unicode 默认小写映射，非 full case folding）
//!   6. 再次 NFC（折叠/映射可能产生可组合序列）
//!
//! 刻意**不做**的事：全角/半角之外的兼容折叠（`①`≠`1`、`㍑`≠`リットル`）、
//! 繁简合并、词干化、同义扩展。这些都会改变「连续子串」语义。

use unicode_normalization::UnicodeNormalization;

/// 归一化实现版本。变更此值 = 索引语义变更，必须全量重建（契约 §11）。
#[allow(dead_code)] // 阶段 2 写入索引元数据后开始使用
pub const NORMALIZER_VERSION: &str = "nfc-v1";

/// 最大查询长度（Unicode scalar values）。与 chunk `overlap` 联动（契约 §1.1 / §4.2）。
#[allow(dead_code)] // 阶段 2 由 query 校验使用
pub const MAX_QUERY_CHARS: usize = 64;

/// 归一化结果 + 偏移映射。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedText {
    /// 归一化后的搜索文本
    pub text: String,
    /// 每个输出字符来自 **NFC 文本** 的第几个 char 下标。
    /// 长度与 `text.chars().count()` 相同，用于把命中位置映射回 `content_nfc`（契约 §4.3）。
    pub nfc_char_offsets: Vec<usize>,
}

impl NormalizedText {
    /// 输出字符数（scalar values）
    #[allow(dead_code)] // 阶段 2 查询校验/chunk 切分使用
    pub fn char_len(&self) -> usize {
        self.nfc_char_offsets.len()
    }

    /// 是否为空（归一化后没有可搜索内容）
    #[allow(dead_code)] // 阶段 2 查询校验使用
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

/// 归一化，丢弃偏移映射（查询侧常用）。
pub fn normalize(input: &str) -> String {
    normalize_with_map(input).text
}

/// 归一化并保留「输出字符 → NFC 字符下标」的映射（索引/高亮侧常用）。
pub fn normalize_with_map(input: &str) -> NormalizedText {
    // 1. NFC
    let nfc: String = input.nfc().collect();

    // 2–4. 字符映射 + 空白折叠
    let mut mapped: Vec<(char, usize)> = Vec::with_capacity(nfc.chars().count());
    // 折叠空白时记住**空白本身**的源下标，使映射指向引起空格的位置
    let mut pending_space: Option<usize> = None;
    for (src, ch) in nfc.chars().enumerate() {
        if ch.is_whitespace() {
            // 首部空白不产生输出；连续空白只记第一个的位置
            if !mapped.is_empty() && pending_space.is_none() {
                pending_space = Some(src);
            }
            continue;
        }
        if let Some(ws) = pending_space.take() {
            mapped.push((' ', ws));
        }
        push_mapped(ch, src, &mut mapped);
    }

    // 5. 小写折叠（一个字符可能展开成多个，全部继承同一源下标）
    let lowered: Vec<(char, usize)> = mapped
        .into_iter()
        .flat_map(|(c, src)| c.to_lowercase().map(move |lc| (lc, src)))
        .collect();

    // 6. 再次 NFC（按窗口合成，保持源下标）
    let composed = compose(lowered);

    let mut text = String::with_capacity(composed.len());
    let mut nfc_char_offsets = Vec::with_capacity(composed.len());
    for (c, src) in composed {
        text.push(c);
        nfc_char_offsets.push(src);
    }

    NormalizedText {
        text,
        nfc_char_offsets,
    }
}

/// 单个字符的映射（步骤 2–3）
fn push_mapped(ch: char, src: usize, out: &mut Vec<(char, usize)>) {
    let mapped = match ch {
        // ── 半角片假名 → 全角片假名（显式表；不用 NFKC）──
        '\u{FF66}' => '\u{30F2}', // ｦ → ヲ
        '\u{FF67}' => '\u{30A1}', // ｧ → ァ
        '\u{FF68}' => '\u{30A3}', // ｨ → ィ
        '\u{FF69}' => '\u{30A5}', // ｩ → ゥ
        '\u{FF6A}' => '\u{30A7}', // ｪ → ェ
        '\u{FF6B}' => '\u{30A9}', // ｫ → ォ
        '\u{FF6C}' => '\u{30E3}', // ｬ → ャ
        '\u{FF6D}' => '\u{30E5}', // ｭ → ュ
        '\u{FF6E}' => '\u{30E7}', // ｮ → ョ
        '\u{FF6F}' => '\u{30C3}', // ｯ → ッ
        '\u{FF70}' => '\u{30FC}', // ｰ → ー
        '\u{FF71}' => '\u{30A2}', // ｱ → ア
        '\u{FF72}' => '\u{30A4}', // ｲ → イ
        '\u{FF73}' => '\u{30A6}', // ｳ → ウ
        '\u{FF74}' => '\u{30A8}', // ｴ → エ
        '\u{FF75}' => '\u{30AA}', // ｵ → オ
        '\u{FF76}' => '\u{30AB}', // ｶ → カ
        '\u{FF77}' => '\u{30AD}', // ｷ → キ
        '\u{FF78}' => '\u{30AF}', // ｸ → ク
        '\u{FF79}' => '\u{30B1}', // ｹ → ケ
        '\u{FF7A}' => '\u{30B3}', // ｺ → コ
        '\u{FF7B}' => '\u{30B5}', // ｻ → サ
        '\u{FF7C}' => '\u{30B7}', // ｼ → シ
        '\u{FF7D}' => '\u{30B9}', // ｽ → ス
        '\u{FF7E}' => '\u{30BB}', // ｾ → セ
        '\u{FF7F}' => '\u{30BD}', // ｿ → ソ
        '\u{FF80}' => '\u{30BF}', // ﾀ → タ
        '\u{FF81}' => '\u{30C1}', // ﾁ → チ
        '\u{FF82}' => '\u{30C4}', // ﾂ → ツ
        '\u{FF83}' => '\u{30C6}', // ﾃ → テ
        '\u{FF84}' => '\u{30C8}', // ﾄ → ト
        '\u{FF85}' => '\u{30CA}', // ﾅ → ナ
        '\u{FF86}' => '\u{30CB}', // ﾆ → ニ
        '\u{FF87}' => '\u{30CC}', // ﾇ → ヌ
        '\u{FF88}' => '\u{30CD}', // ﾈ → ネ
        '\u{FF89}' => '\u{30CE}', // ﾉ → ノ
        '\u{FF8A}' => '\u{30CF}', // ﾊ → ハ
        '\u{FF8B}' => '\u{30D2}', // ﾋ → ヒ
        '\u{FF8C}' => '\u{30D5}', // ﾌ → フ
        '\u{FF8D}' => '\u{30D8}', // ﾍ → ヘ
        '\u{FF8E}' => '\u{30DB}', // ﾎ → ホ
        '\u{FF8F}' => '\u{30DE}', // ﾏ → マ
        '\u{FF90}' => '\u{30DF}', // ﾐ → ミ
        '\u{FF91}' => '\u{30E0}', // ﾑ → ム
        '\u{FF92}' => '\u{30E1}', // ﾒ → メ
        '\u{FF93}' => '\u{30E2}', // ﾓ → モ
        '\u{FF94}' => '\u{30E4}', // ﾔ → ヤ
        '\u{FF95}' => '\u{30E6}', // ﾕ → ユ
        '\u{FF96}' => '\u{30E8}', // ﾖ → ヨ
        '\u{FF97}' => '\u{30E9}', // ﾗ → ラ
        '\u{FF98}' => '\u{30EA}', // ﾘ → リ
        '\u{FF99}' => '\u{30EB}', // ﾙ → ル
        '\u{FF9A}' => '\u{30EC}', // ﾚ → レ
        '\u{FF9B}' => '\u{30ED}', // ﾛ → ロ
        '\u{FF9C}' => '\u{30EF}', // ﾜ → ワ
        '\u{FF9D}' => '\u{30F3}', // ﾝ → ン
        // 半角浊点/半浊点 → 组合记号，交给最后一步 NFC 合成（ｶﾞ → ガ）
        '\u{FF9E}' => '\u{3099}',
        '\u{FF9F}' => '\u{309A}',
        // ── 全角 ASCII → 半角（U+FF01..=U+FF5E，含全角标点）──
        '\u{FF01}'..='\u{FF5E}' => {
            let code = ch as u32 - 0xFEE0;
            match char::from_u32(code) {
                Some(half) => half,
                None => ch,
            }
        }
        _ => ch,
    };
    out.push((mapped, src));
}

/// 带源下标的 NFC：把可合成的相邻字符合并，保留首个字符的源下标
fn compose(chars: Vec<(char, usize)>) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::with_capacity(chars.len());
    let mut idx = 0;
    while idx < chars.len() {
        let (first, src) = chars[idx];
        let mut cluster = String::new();
        cluster.push(first);
        let mut next = idx + 1;

        // 只有「合成后字符数变少」才合并，因此普通文本每次只走一轮
        while next < chars.len() {
            let mut trial = String::with_capacity(cluster.len() + 4);
            trial.push_str(&cluster);
            trial.push(chars[next].0);
            let composed: String = trial.nfc().collect();
            if composed.chars().count() < trial.chars().count() {
                cluster = composed;
                next += 1;
            } else {
                break;
            }
        }

        for c in cluster.chars() {
            out.push((c, src));
        }
        idx = next;
    }
    out
}

#[cfg(test)]
mod internal_tests {
    use super::*;

    #[test]
    fn version_is_pinned() {
        assert_eq!(NORMALIZER_VERSION, "nfc-v1");
    }

    #[test]
    fn query_limit_is_64() {
        assert_eq!(MAX_QUERY_CHARS, 64);
    }

    #[test]
    fn offset_map_length_matches_output() {
        let n = normalize_with_map("ＡＢ Ｃ");
        assert_eq!(n.nfc_char_offsets.len(), n.text.chars().count());
        assert_eq!(n.text, "ab c");
    }

    #[test]
    fn empty_input_is_empty() {
        let n = normalize_with_map("");
        assert!(n.is_empty());
        assert_eq!(n.char_len(), 0);
    }
}
