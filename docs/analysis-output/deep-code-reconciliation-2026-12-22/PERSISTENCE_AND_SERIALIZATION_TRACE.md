# Persistence and Serialization Trace

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · Working tree (externally modified) is what was read.

## 1. Current on-disk format (source-confirmed)

`encode_project_file` (`rust/engine/crates/octavius-format/src/lib.rs:131-135`):

```rust
/// Encodes the main `.octavius` project file as a versioned envelope (D-29).
/// `decode` accepts both versioned envelopes and legacy bare Project JSON.
pub fn encode_project_file(project: &Project) -> Result<Vec<u8>, FormatError> {
    encode_enveloped(project, FORMAT_PROJECT, CURRENT_SCHEMA_VERSION, true)
}
```

`encode_enveloped` (`:138-156`) serializes:

```rust
struct EnvelopeOut {
    format: String,              // FORMAT_PROJECT
    schema_version: u32,         // CURRENT_SCHEMA_VERSION
    #[serde(default)] octave_version: Option<String>,
    generator: String,           // "Octavius <pkg version>"
    project: Project,
}
```

Pretty-printed JSON. **The writer now emits the versioned envelope.**

> **This contradicts an earlier read in this session.** When first examined, `encode_project_file` was `serde_json::to_vec_pretty(project)`. The file is among the external working-tree modifications and changed in between. Both observations were true at their time; only the current one is published here.

## 2. Writer path - normal save

| Step | Code |
|---|---|
| 1 | `save_project_to_file(project, path)` - `octavius-app/src/persistence_ops.rs:61-63` |
| 2 | `save_project_atomic(project, path)` - `:66-83` |
| 3 | `prune_dangling_clip_refs(&mut candidate)` - `:86-91` (drops track `clip_ids` with no clip) |
| 4 | `synthesize_missing_media_assets(&mut candidate)` - `:102-162` (rebuilds registry rows for clips whose asset was deleted) |
| 5 | `octavius_format::encode_project_file` - `:78` |
| 6 | `octavius_format::atomic_write(path, &bytes)` - `:80` |
| 7 | returns the written bytes `Vec<u8>` |

The written file can differ from memory by design (prune + synthesis). The loader stays strict about relationship closure.

## 3. Reader path - reopen

| Step | Code |
|---|---|
| 1 | `load_project_from_file(path)` - `persistence_ops.rs:170-172` |
| 2 | `fs::read` |
| 3 | `octavius_format::decode(&raw)` - `format/lib.rs:162+` |
| 4 | Case 1: versioned envelope (`format` + `schema_version`) - version checked (`TooNew`/`TooOld`), migrations applied where defined |
| 5 | Case 2: legacy envelope (`schemaVersion: 1`, `project`) |
| 6 | Case 3: bare TS-compatible Project JSON |
| 7 | Returns `(Project, ProjectFile)` - for bare JSON the envelope metadata is synthesized |
| 8 | Frontend receives it through `native-persistence-client.ts` (`LoadedProjectEnvelope` `:101`, `LoadRepair` `:92`) |

`load_project_from_value` (`:194`) and `load_project_only` (`:209`) are the in-memory and project-only variants; `peek_project_file` (`:340`) reads without full load.

## 4. Per-path trace

| Path | Entry | Format written | Format accepted | Status |
|---|---|---|---|---|
| 1. Normal save | `save_project_to_file` :61 | Versioned envelope | - | CONFIRMED |
| 2. Save-copy / duplicate | Not located by name in this pass | UNVERIFIED | UNVERIFIED | OPEN - the VCS working file is a second project file written through `encode_project_file`/`decode` (`commands/vcs.rs:9`) |
| 3. Project reopen | `load_project_from_file` :170 | - | Envelope, legacy envelope, bare JSON | CONFIRMED |
| 4. Legacy migration | `decode` cases 1-3 | - | All three shapes | CONFIRMED for shape acceptance; explicit migration functions were **not re-verified** in the current tree |
| 5. Recovery after interrupted save | `recovery.rs` snapshot (`encode_enveloped` with `FORMAT_SNAPSHOT`, see `lib.rs:506` test; production session `vcs.rs:645`) | Envelope snapshot | `scan_recovery_candidates` `:286` | PARTIAL - `mark_clean` `:254` / `shutdown` `:275` have no production caller |
| 6. Invalid / incomplete file | `decode` | - | `Corrupt`, `TooNew`, `TooOld`, `InvalidSchemaVersion` errors | CONFIRMED (error variants read earlier) |

## 5. Questions from the assignment

- **Exact bytes:** pretty JSON envelope with `format`, `schema_version`, `generator` and the `Project`. `FORMAT_PROJECT`'s literal value and `CURRENT_SCHEMA_VERSION` were not re-read after the external change - **UNVERIFIED exact literals**.
- **Which function adds the envelope:** `encode_project_file` itself (`:134`).
- **Does `save_project_atomic` wrap again?** No - it calls `encode_project_file` once (`:78`).
- **Multiple save paths with different formats?** Possible: VCS working-file writes and save-copy were not fully traced. The recovery journal writes envelope snapshots with a different `format_id`.
- **Can a partially written file become active?** `atomic_write` is used (`:80`); its exact rename/replace semantics were not re-read in this pass - **UNVERIFIED**.
- **UI success on persistence failure?** `save_project_atomic` returns `Result`; propagation to the UI was not fully traced.
- **Format version on save-copy:** UNVERIFIED.

## 6. Test evidence

- `octavius-format` unit tests encode envelopes (`lib.rs:506`, `:608`).
- `octavius-playback/tests/project_compatibility_test.rs:313` builds an enveloped payload.
- The `octavius-format` suite was reported 24/24 in the Dec 22 qualification summary.

## 7. Correction to earlier documentation

The statement "the main project file is written as bare JSON" is withdrawn for the current working tree. It remains accurate only for the earlier tree state. The loader's acceptance of bare JSON is unchanged.
