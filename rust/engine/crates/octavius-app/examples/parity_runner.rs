//! Stdin/stdout parity runner for `verify/timeline-parity.mjs` (Volume A AC-A1).
//! Reads `{ "initial": ..., "commands": [...], "mode": "state" | "fenced" }`
//! and prints `{ "steps": [ ... ] }` to stdout.
//!
//! - `state` (default): `{ applied, historyDepth, project }`.
//! - `fenced`: adds `receipt`, `fence`, `undoFence` and `error`, produced by
//!   `dispatch_fenced` / `undo_fenced` / `redo_fenced`.

use std::io::{self, Read};

use octavius_app::dispatch::Store;
use octavius_app::dispatch_fenced::{ReceiptOutcome, RevisionFence, TransactionReceipt};
use octavius_core::commands::EditorCommand;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
struct Input {
    initial: serde_json::Value,
    commands: Vec<EditorCommand>,
    #[serde(default)]
    mode: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StepOut {
    applied: bool,
    history_depth: usize,
    project: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt: Option<TransactionReceipt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fence: Option<RevisionFence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    undo_fence: Option<RevisionFence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// Project reloaded through the real save/load API (fenced mode only).
    #[serde(skip_serializing_if = "Option::is_none")]
    persisted_project: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    persisted_bytes: Option<usize>,
}

#[derive(Serialize)]
struct Output {
    steps: Vec<StepOut>,
}

fn main() {
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw).expect("read stdin");
    let input: Input = serde_json::from_str(&raw).expect("parse parity input");

    let mut store = Store::new("parity");
    let initial: octavius_core::model::Project =
        serde_json::from_value(input.initial).expect("parse initial project");
    store.replace_project(initial);

    let fenced = input.mode.as_deref() == Some("fenced");
    let mut fence = store.fence();
    let mut steps = Vec::with_capacity(input.commands.len());

    for (i, cmd) in input.commands.into_iter().enumerate() {
        let mut receipt: Option<TransactionReceipt> = None;
        let mut undo_fence: Option<RevisionFence> = None;
        let mut error: Option<String> = None;

        let applied = if fenced {
            match cmd {
                // Verified: undo_fenced/redo_fenced return RevisionFence, not a receipt.
                EditorCommand::Undo => match store.undo_fenced(fence) {
                    Ok(f) => {
                        fence = f;
                        undo_fence = Some(f);
                        true
                    }
                    Err(e) => {
                        error = Some(e.to_string());
                        false
                    }
                },
                EditorCommand::Redo => match store.redo_fenced(fence) {
                    Ok(f) => {
                        fence = f;
                        undo_fence = Some(f);
                        true
                    }
                    Err(e) => {
                        error = Some(e.to_string());
                        false
                    }
                },
                other => {
                    // Deterministic per-step transaction id (the idempotency key).
                    let tx = Uuid::from_u128(i as u128 + 1);
                    match store.dispatch_fenced(tx, fence, other) {
                        Ok(r) => {
                            if let Some(result) = r.result {
                                fence = result;
                            }
                            let committed = matches!(r.outcome, ReceiptOutcome::Committed);
                            receipt = Some(r);
                            committed
                        }
                        Err(e) => {
                            error = Some(e.to_string());
                            false
                        }
                    }
                }
            }
        } else {
            match cmd {
                EditorCommand::Undo => store.undo(),
                EditorCommand::Redo => store.redo(),
                other => store.dispatch(other),
            }
        };

        steps.push(StepOut {
            applied,
            history_depth: store.history.depth(),
            project: serde_json::to_value(&store.project).expect("serialize project"),
            receipt,
            fence: fenced.then_some(fence),
            undo_fence,
            error,
            persisted_project: None,
            persisted_bytes: None,
        });
    }

    if fenced {
        // PA-06: cross the real persistence boundary - save through the production
        // path, reload through the production loader, and report the reloaded
        // project so the harness can assert identity survives.
        let dir = std::env::temp_dir().join(format!("octavius-parity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create parity temp dir");
        let path = dir.join("parity.octavius");
        let saved = octavius_app::persistence_ops::save_project_atomic(&store.project, &path)
            .expect("save through the production persistence path");
        let reloaded = octavius_app::persistence_ops::load_project_only(&path)
            .expect("reload through the production loader");
        let _ = std::fs::remove_dir_all(&dir);
        steps.push(StepOut {
            applied: true,
            history_depth: store.history.depth(),
            project: serde_json::to_value(&store.project).expect("serialize project"),
            receipt: None,
            fence: Some(fence),
            undo_fence: None,
            error: None,
            persisted_project: Some(serde_json::to_value(&reloaded).expect("serialize reloaded project")),
            persisted_bytes: Some(saved.len()),
        });
    }

    println!("{}", serde_json::to_string(&Output { steps }).expect("serialize output"));
}
