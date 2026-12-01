//! 用项目自己的归一化实现（`src/search/normalizer.rs`）导出搜索对照测试语料。
//!
//! 子命令：
//!   s1 --corpus <dir> --out <chunks.jsonl> --docs-out <documents.jsonl>
//!       读取 blueprints 语料快照，按 `60 §4.2` 切 1024 字符、重叠 63。
//!   normqueries --in <lines.txt> --out <normalized.txt>
//!       逐行归一化查询，供 `run.py` 与索引侧保持同一套规则。

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;

use serde_json::json;
use unicode_normalization::UnicodeNormalization;

#[path = "../../../../../src/search/normalizer.rs"]
mod normalizer;

const CHUNK_CHARS: usize = 1024;
const OVERLAP_CHARS: usize = 63;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("s1") => {
            let opts = parse_opts(&args[2..]);
            s1(
                required(&opts, "corpus"),
                required(&opts, "out"),
                required(&opts, "docs-out"),
            )
        }
        Some("normqueries") => {
            let opts = parse_opts(&args[2..]);
            normqueries(required(&opts, "in"), required(&opts, "out"))
        }
        _ => {
            eprintln!(
                "usage:\n  corpus-gen s1 --corpus DIR --out FILE --docs-out FILE\n  \
                 corpus-gen normqueries --in FILE --out FILE"
            );
            std::process::exit(2);
        }
    }
}

fn parse_opts(args: &[String]) -> BTreeMap<String, String> {
    let mut opts = BTreeMap::new();
    let mut i = 0;
    while i + 1 < args.len() {
        if let Some(key) = args[i].strip_prefix("--") {
            opts.insert(key.to_string(), args[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    opts
}

fn required<'a>(opts: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    opts.get(key)
        .map(String::as_str)
        .unwrap_or_else(|| panic!("missing --{key}"))
}

fn s1(corpus: &str, out: &str, docs_out: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<PathBuf> = fs::read_dir(corpus)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    files.sort();

    let mut doc_writer = BufWriter::new(File::create(docs_out)?);
    let mut chunk_writer = BufWriter::new(File::create(out)?);
    let mut chunk_id = 0i64;

    for (document_id, path) in files.iter().enumerate() {
        let raw = fs::read_to_string(path)?;
        let nfc: String = raw.nfc().collect();
        let (language, ts_config) = detect_language(&nfc);
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("untitled");

        writeln!(
            doc_writer,
            "{}",
            json!({
                "document_id": document_id,
                "title": title,
                "author": "blueprints",
                "language": language,
                "ts_config": ts_config,
            })
        )?;

        let chars: Vec<char> = nfc.chars().collect();
        for (chunk_no, (start, end, text)) in chunk_chars(&chars).into_iter().enumerate() {
            chunk_id += 1;
            let norm = normalizer::normalize(&text);
            writeln!(
                chunk_writer,
                "{}",
                json!({
                    "chunk_id": chunk_id,
                    "document_id": document_id,
                    "chunk_no": chunk_no,
                    "char_start": start,
                    "char_end": end,
                    "content_nfc": text,
                    "content_norm": norm,
                    "language": language,
                    "ts_config": ts_config,
                })
            )?;
        }
    }

    doc_writer.flush()?;
    chunk_writer.flush()?;
    eprintln!(
        "wrote {} docs, {} chunks (chunk_id={})",
        files.len(),
        chunk_id,
        chunk_id
    );
    Ok(())
}

fn chunk_chars(chars: &[char]) -> Vec<(usize, usize, String)> {
    let step = CHUNK_CHARS - OVERLAP_CHARS;
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = (start + CHUNK_CHARS).min(chars.len());
        out.push((start, end, chars[start..end].iter().collect()));
        if end == chars.len() {
            break;
        }
        start += step;
    }
    out
}

fn detect_language(text: &str) -> (&'static str, &'static str) {
    let cjk = text
        .chars()
        .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
        .count();
    let latin = text.chars().filter(char::is_ascii_alphabetic).count();
    if cjk * 10 >= latin {
        ("zh", "simple")
    } else {
        ("en", "english")
    }
}

fn normqueries(input: &str, output: &str) -> Result<(), Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(input)?);
    let mut writer = BufWriter::new(File::create(output)?);
    for line in reader.lines() {
        let line = line?;
        writeln!(writer, "{}", normalizer::normalize(&line))?;
    }
    writer.flush()?;
    Ok(())
}
