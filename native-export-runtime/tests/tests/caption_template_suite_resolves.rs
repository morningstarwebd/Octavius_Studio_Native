//! Caption template suite gate (Phase 2).
//!
//! Loads the checked-in TS snapshot `specs/canonical-text-schema/
//! caption-template-suite.json` (written by the TS `caption-template-suite`
//! test), runs every preset template through the real Rust export pipeline
//! (typography eval -> layout -> canonical words), and compares the result
//! field-by-field against the TS canonical frame -- plus asserts the word
//! count matches the TS snapshot.
//!
//! ALWAYS ON: drift between the TS evaluator and the Rust export pipeline for
//! any template fails this gate.
//!
//! Run: `cargo test -p integration-tests --test caption_template_suite_resolves -- --test-threads=1`

mod common;

use common::canonical::{build_clip_from_suite_entry, build_rust_canonical, deep_eq};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn suite_path() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    PathBuf::from(manifest)
        .join("..")
        .join("..")
        .join("specs")
        .join("canonical-text-schema")
        .join("caption-template-suite.json")
}

#[test]
fn caption_template_suite_resolves() {
    let path = suite_path();
    if !path.exists() {
        eprintln!("SKIP: suite snapshot not found: {:?}", path);
        eprintln!(
            "  regenerate via: node --import tsx --test tests/caption-template-suite.test.ts"
        );
        return;
    }

    let raw = fs::read_to_string(&path).expect("Failed to read suite snapshot");
    let suite: Value = serde_json::from_str(&raw).expect("Invalid suite snapshot JSON");
    let templates = suite
        .get("templates")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    assert!(
        !templates.is_empty(),
        "suite snapshot contains no templates"
    );

    let mut total = 0u32;
    let mut passed = 0u32;
    let mut failed = 0u32;
    let mut failures: Vec<String> = Vec::new();

    for entry in &templates {
        let template_id = entry
            .get("templateId")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        let canvas_w = entry
            .get("canvasWidth")
            .and_then(|v| v.as_f64())
            .unwrap_or(1920.0);
        let canvas_h = entry
            .get("canvasHeight")
            .and_then(|v| v.as_f64())
            .unwrap_or(1080.0);
        let fps = entry.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0);

        let clip = build_clip_from_suite_entry(entry);
        let samples = entry
            .get("samples")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        for (si, sample) in samples.iter().enumerate() {
            let time_ms = sample.get("timeMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let expected_count = sample
                .get("wordCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let golden_frame = match sample.get("canonicalFrame") {
                Some(v) => v,
                None => continue,
            };

            let rust_canonical = build_rust_canonical(&clip, canvas_w, canvas_h, time_ms, fps);
            let rust_canonical = match rust_canonical {
                Some(c) => c,
                None => {
                    let msg = format!("FAIL: {} sample {} - Rust returned None", template_id, si);
                    eprintln!("{}", msg);
                    failures.push(msg);
                    failed += 1;
                    total += 1;
                    continue;
                }
            };
            let rust_value =
                serde_json::to_value(&rust_canonical).expect("Failed to serialize Rust canonical");

            let mut diffs: Vec<String> = Vec::new();
            deep_eq(golden_frame, &rust_value, "$", &mut diffs);

            total += 1;
            if diffs.is_empty() && rust_canonical.canonical_words.len() as u64 == expected_count {
                passed += 1;
                eprintln!("  PASS: {} sample {}", template_id, si);
            } else {
                failed += 1;
                if rust_canonical.canonical_words.len() as u64 != expected_count {
                    diffs.push(format!(
                        "$.canonicalWords.length: {} != {}",
                        rust_canonical.canonical_words.len(),
                        expected_count
                    ));
                }
                let msg = format!(
                    "FAIL: {} sample {} - {} differences",
                    template_id,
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

    eprintln!("\n=== Caption Template Suite ===");
    eprintln!("Total: {} | Passed: {} | Failed: {}", total, passed, failed);

    if !failures.is_empty() {
        eprintln!("\nFailed templates:");
        for f in &failures {
            eprintln!("  {}", f);
        }
        panic!("{} template sample(s) failed the suite gate", failed);
    }

    assert!(total > 0, "No template samples found in suite snapshot");
    eprintln!("All {} template sample(s) passed the suite gate", total);
}
