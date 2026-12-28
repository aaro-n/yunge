//! Fixture manifest loader.
//!
//! Contract: blueprints/06 §5 and blueprints/04:30. Missing or unapproved fixtures
//! are hard failures, never skips: "fixture 未提供时不得编造，S1 阻塞".
//!
//! Every error string starts with a stable code so failures are greppable in CI.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const PROFILE_MANIFEST: &str = "manifest.json";

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub profile_id: String,
    pub normalizer_version: String,
    pub unicode_data_version: Option<String>,
    pub status: String,
    pub files: BTreeMap<String, FileEntry>,
}

#[derive(Debug, Deserialize)]
pub struct FileEntry {
    pub present: bool,
    pub sha256: Option<String>,
    pub count: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct NormalizerVector {
    pub id: String,
    pub input: String,
    pub expected: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub anchor: Option<String>,
}

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

pub fn load_manifest() -> Result<Manifest, String> {
    let path = fixtures_dir().join(PROFILE_MANIFEST);
    let raw = fs::read_to_string(&path).map_err(|err| {
        format!(
            "fixture_missing: cannot read {} ({err}); S1 semantic acceptance is BLOCKED \
             until D1 extraction lands (blueprints/06 §2 D1)",
            path.display()
        )
    })?;
    serde_json::from_str(&raw).map_err(|err| format!("fixture_manifest_invalid: {err}"))
}

/// Validate the manifest invariants that must hold before any vector is trusted.
pub fn verify_manifest(manifest: &Manifest) -> Result<(), String> {
    if manifest.schema_version != 1 {
        return Err(format!(
            "fixture_schema_unsupported: expected schema_version=1, got {}",
            manifest.schema_version
        ));
    }
    if manifest.profile_id != "book-substring-v1" {
        return Err(format!(
            "fixture_profile_mismatch: expected book-substring-v1, got {}",
            manifest.profile_id
        ));
    }
    if manifest.normalizer_version != "nfc-v1" {
        return Err(format!(
            "fixture_normalizer_mismatch: expected nfc-v1, got {}",
            manifest.normalizer_version
        ));
    }
    if manifest.status != "approved" {
        return Err(format!(
            "fixture_not_approved: manifest status is {:?}; maintainer approval must be \
             recorded before NORM-012 / REC-001 can pass (blueprints/06 §2 D1)",
            manifest.status
        ));
    }
    match &manifest.unicode_data_version {
        None => {
            return Err(
                "unicode_version_unpinned: unicode_data_version is empty; S0 must pin it \
                 before nfc-v1 byte-compatibility can be claimed (blueprints/01 §3.1)"
                    .to_string(),
            )
        }
        Some(version) if version.trim().is_empty() => {
            return Err("unicode_version_unpinned: unicode_data_version is blank".to_string())
        }
        Some(_) => {}
    }
    Ok(())
}

/// Verify presence, SHA-256 and line count of one manifest entry.
pub fn verify_file(manifest: &Manifest, relative: &str) -> Result<PathBuf, String> {
    let entry = manifest
        .files
        .get(relative)
        .ok_or_else(|| format!("fixture_undeclared: {relative} is not listed in manifest.json"))?;
    if !entry.present {
        return Err(format!(
            "fixture_missing: {relative} is marked present=false; S1 is BLOCKED. \
             Extract the approved vectors as static data (blueprints/06 §2 D1), then \
             update manifest sha256/count"
        ));
    }

    let path = fixtures_dir().join(relative);
    let bytes = fs::read(&path)
        .map_err(|err| format!("fixture_missing: cannot read {} ({err})", path.display()))?;

    let expected_hash = entry.sha256.as_deref().ok_or_else(|| {
        format!("fixture_hash_unpinned: {relative} has no sha256 in manifest.json")
    })?;
    let actual_hash = hex_digest(&bytes);
    if !actual_hash.eq_ignore_ascii_case(expected_hash) {
        return Err(format!(
            "fixture_hash_mismatch: {relative} expected {expected_hash}, got {actual_hash}"
        ));
    }

    let lines = bytes.iter().filter(|byte| **byte == b'\n').count();
    if let Some(expected_count) = entry.count {
        if lines != expected_count {
            return Err(format!(
                "fixture_count_mismatch: {relative} expected {expected_count} lines, got {lines}"
            ));
        }
    } else {
        return Err(format!(
            "fixture_count_unpinned: {relative} has no count in manifest.json"
        ));
    }

    Ok(path)
}

/// Load the approved normalizer vectors, or fail with an actionable error.
pub fn normalizer_vectors() -> Result<Vec<NormalizerVector>, String> {
    let manifest = load_manifest()?;
    verify_manifest(&manifest)?;
    let path = verify_file(&manifest, "normalizer/vectors.jsonl")?;
    let raw = fs::read_to_string(&path)
        .map_err(|err| format!("fixture_missing: cannot read {} ({err})", path.display()))?;

    let mut vectors = Vec::new();
    for (line_no, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let vector: NormalizerVector = serde_json::from_str(line)
            .map_err(|err| format!("fixture_invalid_vector: line {}: {err}", line_no + 1))?;
        vectors.push(vector);
    }

    if vectors.is_empty() {
        return Err("fixture_empty: normalizer/vectors.jsonl has no vectors".to_string());
    }
    Ok(vectors)
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}
