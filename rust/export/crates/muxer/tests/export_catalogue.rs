//! Generates and verifies the shared export-format catalogue.
//!
//! Run with: cargo test -p ner-muxer --test export_catalogue
//!
//! # What this file is for
//!
//! The codec/container rulebook lives in `ner_muxer::profiles` (Rust, where it
//! is authoritative) and in `apps/editor-ui/.../export-formats.ts` (TypeScript,
//! where it drives the menu). Two copies of one table drift, and the drift is
//! invisible until a user picks a combination one side allows and the other
//! refuses.
//!
//! This file breaks the tie with data rather than with a comment. It writes
//! `export-catalogue.json` from the Rust tables, and BOTH languages' tests
//! compare their own copy against it:
//!
//! - `tests/export_catalogue.rs` (here) checks the JSON still matches Rust, so a
//!   format added to the rulebook without regenerating fails here.
//! - `apps/editor-ui/tests/export-formats.test.ts` checks the TypeScript
//!   catalogue matches the same JSON, so a format added to one language without
//!   the other fails there.
//!
//! Regenerate after changing the rulebook:
//!
//! ```text
//! OCTAVIUS_WRITE_CATALOGUE=1 cargo test -p ner-muxer --test export_catalogue
//! ```

use std::path::{Path, PathBuf};

fn catalogue_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/export-catalogue.json")
}

#[test]
fn the_catalogue_file_matches_the_live_rulebook() {
    let generated = ner_muxer::profiles::catalogue_json();
    let path = catalogue_path();

    // Opt-in regeneration, so changing the rulebook is a deliberate act.
    if std::env::var("OCTAVIUS_WRITE_CATALOGUE").is_ok() {
        std::fs::write(&path, &generated)
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
        eprintln!("wrote {}", path.display());
        return;
    }

    let committed = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e}\n\
             Regenerate with: OCTAVIUS_WRITE_CATALOGUE=1 cargo test -p ner-muxer --test export_catalogue",
            path.display()
        )
    });

    // Normalised so a trailing-newline difference is not a failure.
    if committed.trim() != generated.trim() {
        let diff: Vec<String> = committed
            .lines()
            .zip(generated.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(20)
            .map(|(i, (a, b))| format!("  line {}:\n    committed: {a}\n    live:      {b}", i + 1))
            .collect();
        panic!(
            "the committed export catalogue is stale. The rulebook changed without the \
             catalogue being regenerated, so the browser menu and the Rust rulebook now \
             disagree.\n\
             Differences:\n{}\n\
             Regenerate with: OCTAVIUS_WRITE_CATALOGUE=1 cargo test -p ner-muxer --test export_catalogue",
            diff.join("\n")
        );
    }
}

#[test]
fn the_catalogue_is_valid_json_with_the_expected_shape() {
    // A parse here keeps the generated file honest: a malformed dump would be
    // copied verbatim into the browser catalogue and produce a menu that does not
    // match anything.
    let generated = ner_muxer::profiles::catalogue_json();
    let value: serde_json::Value = serde_json::from_str(&generated)
        .unwrap_or_else(|e| panic!("the generated catalogue is not valid JSON: {e}"));

    let containers = value["containers"].as_object().expect("containers table");
    let codecs = value["codecs"].as_object().expect("codecs table");
    assert!(
        containers.len() >= 15,
        "expected at least 15 containers, dumped {}",
        containers.len()
    );
    assert!(
        codecs.len() >= 26,
        "expected at least 26 codecs, dumped {}",
        codecs.len()
    );

    // Every container must name at least one legal codec, or a menu would offer
    // a container nothing can go into.
    for (name, entry) in containers {
        let legal = codecs
            .iter()
            .filter(|(_, c)| {
                c["containers"]
                    .as_array()
                    .map(|list| list.iter().any(|v| v == name))
                    .unwrap_or(false)
            })
            .count();
        assert!(legal > 0, "container {name} has no legal codec");
        assert!(
            entry["audio"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "container {name} has no audio rule",
        );
    }

    // Every container must allow silence.
    for (name, entry) in containers {
        let allows_none = entry["audio"]
            .as_array()
            .map(|a| a.iter().any(|v| v == "none"))
            .unwrap_or(false);
        assert!(allows_none, "container {name} must allow no audio");
    }

    // Every codec must carry a label.
    for (name, entry) in codecs {
        assert!(
            entry["label"]
                .as_str()
                .map(|l| !l.is_empty())
                .unwrap_or(false),
            "codec {name} has no label"
        );
    }
}
