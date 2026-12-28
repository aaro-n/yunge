//! `nfc-v1` normalization pipeline (contract: `blueprints/01 §3.1`, ADR-002).
//!
//! Step order is contractual and must not be reordered:
//! 1. Unicode NFC
//! 2. halfwidth katakana -> fullwidth
//! 3. fullwidth ASCII -> halfwidth
//! 4. collapse Unicode whitespace to one ASCII space, trim
//! 5. **per-scalar** Unicode default lowercase (not full case folding)
//! 6. NFC again
//!
//! Step 5 is context-free by design: `ΟΣ` -> `οσ`, never `ος`. This keeps
//! substrings compositional (`ΟΣ` is a prefix of `ΟΣΑ`) and independent of
//! chunk boundaries. See ADR-002 for the full rationale and consequences.
//!
//! Test IDs: NORM-001..NORM-022 (`blueprints/06 §4.1`).

use unicode_normalization::UnicodeNormalization;

/// Unicode data version used by this normalizer's NFC tables.
///
/// ADR-002 pins this to the same version as `char::UNICODE_VERSION` in the
/// build toolchain. `NORM-021` fails loudly if they diverge.
pub const UNICODE_VERSION: (u8, u8, u8) = unicode_normalization::UNICODE_VERSION;

/// Lowercase semantics implemented by step 5.
pub const LOWERCASE_SEMANTICS: &str = "scalar-default-v1";

/// Halfwidth katakana block U+FF61..=U+FF9F mapped to fullwidth forms.
///
/// Index 0 is U+FF61; index 62 is U+FF9F. Voiced/semi-voiced marks map to the
/// combining marks U+3099/U+309A so the final NFC step composes `カ` + `゛`
/// into `ガ`. A per-character map to the spacing marks U+309B/U+309C would
/// produce the wrong result.
const HALFWIDTH_KATAKANA: [char; 63] = [
    '\u{3002}', '\u{300C}', '\u{300D}', '\u{3001}', '\u{30FB}', '\u{30F2}', '\u{30A1}', '\u{30A3}',
    '\u{30A5}', '\u{30A7}', '\u{30A9}', '\u{30E3}', '\u{30E5}', '\u{30E7}', '\u{30C3}', '\u{30FC}',
    '\u{30A2}', '\u{30A4}', '\u{30A6}', '\u{30A8}', '\u{30AA}', '\u{30AB}', '\u{30AD}', '\u{30AF}',
    '\u{30B1}', '\u{30B3}', '\u{30B5}', '\u{30B7}', '\u{30B9}', '\u{30BB}', '\u{30BD}', '\u{30BF}',
    '\u{30C1}', '\u{30C4}', '\u{30C6}', '\u{30C8}', '\u{30CA}', '\u{30CB}', '\u{30CC}', '\u{30CD}',
    '\u{30CE}', '\u{30CF}', '\u{30D2}', '\u{30D5}', '\u{30D8}', '\u{30DB}', '\u{30DE}', '\u{30DF}',
    '\u{30E0}', '\u{30E1}', '\u{30E2}', '\u{30E4}', '\u{30E6}', '\u{30E8}', '\u{30E9}', '\u{30EA}',
    '\u{30EB}', '\u{30EC}', '\u{30ED}', '\u{30EF}', '\u{30F3}', '\u{3099}', '\u{309A}',
];

/// Normalize `input` with the locked `nfc-v1` pipeline.
pub fn normalize(input: &str) -> String {
    let nfc: String = input.nfc().collect();
    let katakana: String = nfc.chars().map(map_halfwidth_katakana).collect();
    let width: String = katakana.chars().map(map_fullwidth_ascii).collect();
    let collapsed = collapse_whitespace(&width);
    let lowercase: String = collapsed
        .chars()
        .flat_map(|scalar| scalar.to_lowercase())
        .collect();
    lowercase.nfc().collect()
}

fn map_halfwidth_katakana(scalar: char) -> char {
    let code = scalar as u32;
    if (0xFF61..=0xFF9F).contains(&code) {
        HALFWIDTH_KATAKANA[(code - 0xFF61) as usize]
    } else {
        scalar
    }
}

fn map_fullwidth_ascii(scalar: char) -> char {
    let code = scalar as u32;
    if (0xFF01..=0xFF5E).contains(&code) {
        char::from_u32(code - 0xFF01 + 0x21).unwrap_or(scalar)
    } else {
        scalar
    }
}

fn collapse_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut pending_space = false;
    for scalar in input.chars() {
        if scalar.is_whitespace() {
            // Leading whitespace is dropped; internal runs become one space;
            // trailing whitespace is dropped because pending_space is never
            // flushed at the end.
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(scalar);
        }
    }
    out
}
