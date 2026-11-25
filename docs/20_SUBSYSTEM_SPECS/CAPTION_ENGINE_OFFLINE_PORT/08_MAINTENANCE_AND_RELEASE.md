# 08 — Maintenance and Release

## 1. Design for updatability

The conversion deliberately moves "tunable knowledge" out of Rust code:

| Change | Where | Code change needed? |
|---|---|---|
| Threshold / chunk size / confidence value | `02_DATASETS/pipeline-config.json` + `src/config.rs` defaults | No (config/version bump) |
| Power-word lists, fillers, intensity divisors | `assets/power_words.json` (embedded via `include_str!`) | No (data + test) |
| Model file / quantization / URL / hash | `01_SCHEMA/model-manifest.schema.json` + manifest data | No (manifest + test) |
| Prompt wording | `src/llm/prompts.rs` (kept separate, byte-exact tests) | Yes, with prompt tests |
| New language | `src/language.rs` + config + fixtures | Yes, planned |
| Engine version (whisper.cpp / llama.cpp) | Cargo dependency + model manifest | Yes, with parity rerun |

## 2. Versioning

- `schema_version` in every JSON dataset (`1.0.0` initially).
- `PipelineConfig` carries a version; unknown fields are preserved, missing fields use documented defaults (repo §9).
- No destructive migrations. Any config change must keep older configs readable and be tested with both old and new representations.
- Model manifest entries are pinned by `revision` + `sha256`; updating a model is a new entry, never an in-place overwrite of an existing hash.

## 3. Release flow

1. Close the current work package against its gate (doc 06).
2. Run the verification cascade: `cargo check` → targeted tests → crate suite → integration → workspace at acceptance.
3. Run the ledger coverage check (doc 04 §7).
4. Run golden parity suite; record measured deltas.
5. Independent audit of production call paths (repo §15 step 5): ask "what wrong caption data could still be published?" not only "does it work?"
6. Remediate findings; add regression tests.
7. Acceptance report with eight-state labels, exact counts, changed files, line counts, limitations.
8. Update this document set with final statuses; commit docs with code (repo §16).
9. Publish crate + model manifest; installer downloads models on user action.

## 4. Model distribution maintenance

- Host GGUF files on controlled infrastructure; pin URL, revision and SHA-256 in the manifest.
- Model Manager verifies hash before install; never trusts filename.
- Provide offline import instructions (copy GGUF from USB, point app at path).
- Keep Lite profile in sync with Quality profile on language support changes.
- Changing a model requires rerunning WP-07 parity; do not ship a model swap with only a hash test.

## 5. Documentation maintenance

- `00_MASTER_INDEX.md` is the entry point; keep its reading order and decision summary current.
- Every implementation report must add a status line to the relevant work package in doc 06 or a linked maintenance report.
- Architecture deviations require a new `decision.json` record (`D-…` or `O-…` resolved) and an update to doc 01.
- Do not propagate source README drift (B-15).

## 6. Ownership map

| Asset | Owner |
|---|---|
| `src/types.rs`, `src/lib.rs` | Core crate maintainer |
| `src/config.rs`, `assets/power_words.json` | Caption engineering + product approval for threshold changes |
| `src/transcription.rs`, `src/alignment/engine.rs`, model manifest | Inference engineering |
| `src/power/detect.rs` | Caption engineering |
| `src/models/manager.rs` | Release engineering |
| Editor adapter `M-26` | Editor team |
| This document set | Conversion owner; changes require review |

## 7. Cadence

- Per change: targeted tests + ledger check.
- Per work package: crate suite + parity for touched behaviors.
- Per release: full cascade, independent audit, acceptance report.
- Periodically (quarterly or on engine upgrade): re-run full golden parity, re-measure Hinglish quality, review word lists with product.

## 8. What must never happen

- A model silently downgraded because the preferred one is missing.
- A caption layer published from a partially valid `PipelineResult`.
- Power words chosen by a network call.
- SRT/VTT code creeping back into the crate.
- An "integration tested" claim without the editor adapter actually exercised.
