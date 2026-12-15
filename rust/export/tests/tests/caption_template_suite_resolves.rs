//! Caption template suite gate (Phase 2, TXT-006).
//!
//! Loads the checked-in snapshot `specs/canonical-text-schema/
//! caption-template-suite.json`, runs every preset template through the
//! real Rust export pipeline (typography eval -> layout -> canonical
//! words), and compares the result field-by-field against the golden
//! canonical frames in the snapshot — plus asserts word counts. The TS
//! semantic canonicalizer was retired to Rust, so goldens are regenerated
//! by this pipeline itself (`CAPTION_SUITE_WRITE=1`) after the TS-side
//! details refresh; the gate then locks that behaviour as a regression
//! snapshot. A missing snapshot is a hard failure — never a skip.
//!
//! Regenerate (reviewed sequence, TXT-006):
//!   1. cwd apps/editor-ui: node --import tsx ../../tools/text-subtitle-qc/generate-template-spec.ts -- --refresh
//!   2. $env:CAPTION_SUITE_WRITE="1"; cargo test -p integration-tests --test caption_template_suite_resolves
//!
//! Run: `cargo test -p integration-tests --test caption_template_suite_resolves -- --test-threads=1 --nocapture`

mod common;

use common::canonical::{build_clip_from_suite_entry, build_rust_canonical, deep_eq};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn suite_path() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let base = PathBuf::from(manifest);
    // TXT-006: CARGO_MANIFEST_DIR is <repo>/rust/export/tests. Its
    // ancestors are [tests, export, rust, <repo>, ...], so the repo root
    // is nth(3). The previous ".."×2 resolved to rust/specs/... (missing),
    // which made this gate silently SKIP every sample — a wrong-climb bug,
    // not a pass. Ancestor indexing cannot drift with directory depth.
    let root = base
        .ancestors()
        .nth(3)
        .map(|p| p.to_path_buf())
        .unwrap_or(base);
    root.join("specs")
        .join("canonical-text-schema")
        .join("caption-template-suite.json")
}

/// TXT-006 golden regeneration (explicit opt-in, never in normal runs):
/// refreshes every entry's `samples[].canonicalFrame` from the Rust
/// pipeline itself, then writes the snapshot back. Run it only as the
/// second step of the reviewed sequence documented in
/// tools/text-subtitle-qc/generate-template-spec.ts — TS details first
/// (--refresh), then this writer, then the normal gate must pass with
/// zero failures and a non-zero executed total.
fn regenerate_goldens(suite: &mut Value, path: &std::path::Path) {
    let total_before = suite
        .get("templates")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let mut written_samples = 0usize;
    let mut written_templates = 0usize;
    if let Some(templates) = suite.get_mut("templates").and_then(|v| v.as_array_mut()) {
        for entry in templates.iter_mut() {
            let canvas_w = entry.get("canvasWidth").and_then(|v| v.as_f64()).unwrap_or(1920.0);
            let canvas_h = entry.get("canvasHeight").and_then(|v| v.as_f64()).unwrap_or(1080.0);
            let fps = entry.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0);
            let clip = build_clip_from_suite_entry(entry);
            let mut samples = Vec::new();
            for time_ms in [1000.0, 1900.0] {
                let Some(frame) = build_rust_canonical(&clip, canvas_w, canvas_h, time_ms, fps)
                else {
                    continue;
                };
                if frame.canonical_words.is_empty() {
                    continue;
                }
                let word_count = frame.canonical_words.len();
                let frame_value =
                    serde_json::to_value(&frame).expect("Failed to serialize Rust canonical");
                samples.push(serde_json::json!({
                    "timeMs": time_ms,
                    "frame": (time_ms / 1000.0 * fps).round() as i64,
                    "wordCount": word_count,
                    "canonicalFrame": frame_value,
                }));
            }
            written_samples += samples.len();
            if !samples.is_empty() {
                written_templates += 1;
            }
            entry["samples"] = Value::Array(samples);
        }
    }
    let mut text = serde_json::to_string_pretty(suite).expect("Failed to serialize suite");
    text.push('\n');
    fs::write(path, text).expect("Failed to write regenerated suite snapshot");
    eprintln!(
        "REGENERATED goldens: {} templates, {} samples written to {:?}",
        written_templates, written_samples, path
    );
    assert_eq!(
        total_before,
        suite
            .get("templates")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0),
        "regeneration must not add/remove template entries"
    );
}

#[test]
fn caption_template_suite_resolves() {
    let path = suite_path();
    if !path.exists() {
        // TXT-006: never skip silently. A missing snapshot is a hard
        // failure with the regeneration procedure, so a broken path or a
        // deleted snapshot cannot masquerade as a passing gate.
        panic!(
            "caption template suite snapshot not found: {:?}\n\
             Regenerate via: (1) cwd apps/editor-ui: node --import tsx ../../tools/text-subtitle-qc/generate-template-spec.ts -- --refresh\n\
             (2) CAPTION_SUITE_WRITE=1 cargo test -p integration-tests --test caption_template_suite_resolves",
            path
        );
    }

    let raw = fs::read_to_string(&path).expect("Failed to read suite snapshot");
    let mut suite: Value = serde_json::from_str(&raw).expect("Invalid suite snapshot JSON");

    if std::env::var("CAPTION_SUITE_WRITE").ok().as_deref() == Some("1") {
        regenerate_goldens(&mut suite, &path);
        return;
    }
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
