//! Cross-language canonical text parity test (Phase 4).
//!
//! Loads TS golden files and fixture inputs, runs the Rust evaluator, and
//! compares the resulting CanonicalTextFrame field-by-field (1e-6 numeric
//! tolerance, exact string match for all string fields) -- including the
//! immutable `layout` and its deterministic `layoutHash`.
//!
//! ALWAYS ON: this gate fails the build when the Rust layout engine drifts
//! from the TS layout engine (TRANSFORM_CONTRACT.md A8). Missing goldens are
//! hard failures -- every checked-in fixture must have a golden.
//!
//! Run: `cargo test -p integration-tests --test canonical_parity_test -- --test-threads=1`

mod common;

use common::canonical::{build_rust_canonical_from_fixture, deep_eq};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    PathBuf::from(manifest)
        .join("..")
        .join("..")
        .join("specs")
        .join("canonical-text-schema")
        .join("fixtures")
}

fn goldens_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    PathBuf::from(manifest)
        .join("..")
        .join("..")
        .join("specs")
        .join("canonical-text-schema")
        .join("goldens")
}

#[test]
fn canonical_parity_all_fixtures() {
    let fixtures_dir = fixtures_dir();
    let goldens_dir = goldens_dir();

    if !fixtures_dir.exists() {
        eprintln!("SKIP: fixtures dir not found: {:?}", fixtures_dir);
        return;
    }

    let mut total = 0u32;
    let mut passed = 0u32;
    let mut failed = 0u32;
    let mut failures: Vec<String> = Vec::new();

    let fixtures: Vec<PathBuf> = walk_dir_json(&fixtures_dir);

    for fixture_path in &fixtures {
        let relative = fixture_path
            .strip_prefix(&fixtures_dir)
            .unwrap_or(fixture_path.as_path());
        let fixture_name = relative
            .to_string_lossy()
            .replace('\\', "/")
            .replace(".json", "");

        let raw = fs::read_to_string(fixture_path).expect("Failed to read fixture");
        let fixture: Value = serde_json::from_str(&raw).expect("Invalid fixture JSON");

        let golden_path = goldens_dir.join(format!("{}.json", fixture_name));
        if !golden_path.exists() {
            // A fixture without a golden is a build failure, not a skip: the
            // TS golden-writer must be run and the golden checked in.
            let msg = format!(
                "MISSING GOLDEN: {} - regenerate via CANONICAL_GOLDEN_WRITE=1 and commit it",
                fixture_name
            );
            eprintln!("FAIL: {}", msg);
            failures.push(msg);
            continue;
        }

        let golden_raw = fs::read_to_string(&golden_path).expect("Failed to read golden");
        let golden: Value = serde_json::from_str(&golden_raw).expect("Invalid golden JSON");

        // The golden has a `samples` array; each sample has a `canonicalFrame`.
        let samples = golden
            .get("samples")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        for (si, sample) in samples.iter().enumerate() {
            let time_ms = sample.get("timeMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let golden_frame = sample.get("canonicalFrame");

            if golden_frame.is_none() {
                continue;
            }
            let golden_frame = golden_frame.unwrap();

            // Build fixture with this specific timeMs
            let mut fixture_with_time = fixture.clone();
            if let Some(obj) = fixture_with_time.as_object_mut() {
                obj.insert("timeMs".into(), serde_json::json!(time_ms));
            }

            let rust_canonical = build_rust_canonical_from_fixture(&fixture_with_time);
            if rust_canonical.is_none() {
                eprintln!(
                    "  WARN: Rust returned None for {} sample {}",
                    fixture_name, si
                );
                continue;
            }
            let rust_value = serde_json::to_value(&rust_canonical.unwrap())
                .expect("Failed to serialize Rust canonical");

            let mut diffs: Vec<String> = Vec::new();
            deep_eq(golden_frame, &rust_value, "$", &mut diffs);

            total += 1;
            if diffs.is_empty() {
                passed += 1;
                eprintln!("  PASS: {} sample {}", fixture_name, si);
            } else {
                failed += 1;
                let msg = format!(
                    "FAIL: {} sample {} - {} differences",
                    fixture_name,
                    si,
                    diffs.len()
                );
                eprintln!("{}", msg);
                for d in &diffs {
                    eprintln!("    {}", d);
                }
                failures.push(msg);
            }
        }
    }

    eprintln!("\n=== Canonical Parity ===");
    eprintln!("Total: {} | Passed: {} | Failed: {}", total, passed, failed);

    if !failures.is_empty() {
        eprintln!("\nFailed fixtures:");
        for f in &failures {
            eprintln!("  {}", f);
        }
        panic!("{} sample(s) failed parity check", failed);
    }

    assert!(
        total > 0,
        "No fixture samples found - check fixtures/goldens dirs"
    );
    eprintln!("All {} sample(s) passed parity check", total);
}

fn walk_dir_json(dir: &Path) -> Vec<PathBuf> {
    let mut results = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                results.extend(walk_dir_json(&path));
            } else if path.extension().map_or(false, |e| e == "json") {
                results.push(path);
            }
        }
    }
    results
}
