//! Stdin/stdout parity runner for `verify/timeline-parity.mjs` (Volume A AC-A1).
//! Reads `{ "name": "...", "commands": [...] }` from stdin and prints
//! `{ "steps": [{ "project": ..., "historyDepth": N }, ...] }` to stdout.

use std::io::{self, Read};

use octavius_app::dispatch::Store;
use octavius_core::commands::EditorCommand;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Input {
    initial: serde_json::Value,
    commands: Vec<EditorCommand>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StepOut {
    applied: bool,
    history_depth: usize,
    project: serde_json::Value,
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
    let mut steps = Vec::with_capacity(input.commands.len());
    for cmd in input.commands {
        let applied = match cmd {
            EditorCommand::Undo => store.undo(),
            EditorCommand::Redo => store.redo(),
            other => store.dispatch(other),
        };
        steps.push(StepOut {
            applied,
            history_depth: store.history.depth(),
            project: serde_json::to_value(&store.project).expect("serialize project"),
        });
    }
    let out = Output { steps };
    println!("{}", serde_json::to_string(&out).expect("serialize output"));
}
