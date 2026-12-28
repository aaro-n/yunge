//! Single-file size gate.
//!
//! This is the compile-time half of the gate described in `blueprints/04 §1`.
//! `scripts/check-file-size.sh` is the fast CI half; both read
//! `scripts/file-size.policy` so the numbers have a single source.
//!
//! A file is exempt only when one of its first three lines contains
//! `filesize:allow`. The exemption still needs a reviewable reason and an entry
//! in the exception registry; the marker is not a way to hide mixed
//! responsibilities.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const POLICY_PATH: &str = "scripts/file-size.policy";
const RULES_DOC: &str = "blueprints/04-实施、测试与验收.md §1";
const SKIP_ENV: &str = "TANTIVY_SEARCH_SKIP_SIZE_CHECK";

#[derive(Clone, Copy)]
struct Limits {
    warn_source: usize,
    max_source: usize,
    warn_test: usize,
    max_test: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            warn_source: 400,
            max_source: 800,
            warn_test: 600,
            max_test: 1200,
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=tests");
    println!("cargo:rerun-if-changed=benches");
    println!("cargo:rerun-if-changed=examples");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={POLICY_PATH}");
    println!("cargo:rerun-if-env-changed={SKIP_ENV}");

    if env::var_os(SKIP_ENV).is_some() {
        println!("cargo:warning=file-size gate skipped because {SKIP_ENV} is set");
        return;
    }

    let limits = load_limits();
    let mut files = Vec::new();
    for dir in ["src", "tests", "benches", "examples"] {
        collect_rs_files(Path::new(dir), &mut files);
    }
    files.push(PathBuf::from("build.rs"));
    files.sort();

    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    for file in files {
        let rel = normalize(&file);
        if is_exempt_path(&rel) {
            continue;
        }
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        if has_allow_marker(&content) {
            continue;
        }

        let lines = content.bytes().filter(|byte| *byte == b'\n').count();
        let is_test = rel.starts_with("tests/") || rel.starts_with("src/tests/");
        let (warn, max) = if is_test {
            (limits.warn_test, limits.max_test)
        } else {
            (limits.warn_source, limits.max_source)
        };

        if lines > max {
            errors.push((rel, lines, max));
        } else if lines > warn {
            warnings.push((rel, lines, warn));
        }
    }

    for (file, lines, warn) in &warnings {
        println!(
            "cargo:warning=file-size: {file} has {lines} lines (warn threshold {warn}); see {RULES_DOC} and {POLICY_PATH}"
        );
    }

    if !errors.is_empty() {
        for (file, lines, max) in &errors {
            eprintln!(
                "file-size: {file} has {lines} lines (hard limit {max}); see {RULES_DOC} and {POLICY_PATH}"
            );
        }
        std::process::exit(1);
    }
}

fn load_limits() -> Limits {
    let mut limits = Limits::default();
    let Ok(content) = fs::read_to_string(POLICY_PATH) else {
        println!("cargo:warning=file-size: {POLICY_PATH} missing; using defaults");
        return limits;
    };

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            println!("cargo:warning=file-size: ignoring malformed policy line: {line}");
            continue;
        };
        let Ok(value) = value.trim().parse::<usize>() else {
            println!("cargo:warning=file-size: ignoring non-numeric policy value for {key}");
            continue;
        };
        match key.trim() {
            "warn_source_lines" => limits.warn_source = value,
            "max_source_lines" => limits.max_source = value,
            "warn_test_lines" => limits.warn_test = value,
            "max_test_lines" => limits.max_test = value,
            other => println!("cargo:warning=file-size: ignoring unknown policy key: {other}"),
        }
    }

    limits
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            if matches!(name, "generated" | "target") {
                continue;
            }
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn is_exempt_path(path: &str) -> bool {
    path.starts_with("generated/")
        || path.contains("/generated/")
        || path.starts_with("target/")
        || path.starts_with("reference-projects/")
}

fn has_allow_marker(content: &str) -> bool {
    content
        .lines()
        .take(3)
        .any(|line| line.contains("filesize:allow"))
}
