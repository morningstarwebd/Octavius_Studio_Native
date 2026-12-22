# 01 - Evidence and Cross-Checks

**Purpose:** record exactly how every claim in this specification was produced, which claims were re-read in the current tree, and which are inherited. No claim may silently move between classes.

## 1. Method

1. **Source before documents.** Documentation was treated as a claim; source and executed output as truth.
2. **Read-only investigation.** Nothing was staged, committed, reset, cleaned or stashed while gathering evidence.
3. **Executed suites.** Rust and TypeScript suites were run on this host and their raw logs preserved (`analysis-output/forensic-2026-12-21/cargo_test_*.log`, `ts_test_*.log`).
4. **Three checkpoints.** Evidence was captured at `e0e39ab8d`, reconciled at `4f826cbe9` after 225 external commits, and re-verified at `0402ce46d` when this specification was written.
5. **Adversarial re-read.** Selected high-impact claims were re-read directly in the working tree, independently of the earlier investigation, and the result recorded as matched, refined or contradicted.

## 2. Evidence classes

| Class | Meaning |
|---|---|
| **VERIFIED** | Source read and, where applicable, execution/test evidence. |
| **SOURCE-CONFIRMED** | The code path establishes the defect; runtime impact not separately reproduced. |
| **STRONG HYPOTHESIS** | Evidence suggests a defect; reproduction or root cause missing. |
| **UNVERIFIED** | Requires further investigation; listed in §6. |
| **RECOMMENDATION** | Proposed design, not an existing defect. |

## 3. Live cross-check log (current working tree)

Seventeen claims were selected for independent re-read because later work would depend on them. All matched the evidence package; two details were corrected.

| # | Claim | Location re-read | Result |
|---|---|---|---|
| 1 | D-01 merged clips blank on GPU | `render-graph/src/builder.rs:1134-1147` | **MATCHED** - `Merged` shares the arm that returns a transparent `SolidColor`; CPU renders merged children at `renderer/src/timeline/clips.rs:1246-1267`; no merged handler in the GPU crate |
| 2 | D-02 hidden tracks render | `snapshot/src/project_state.rs:229`; grep `hidden` in `rust/export` | **MATCHED** - only validation/preflight read it (`snapshot/src/validate.rs:296-303`, `preflight/src/validator.rs:118-125`); evaluation and rendering do not |
| 3 | D-03 ripple trim ignores locks | `octavius-core/src/reducer/trim.rs:206-232` | **MATCHED** - the ripple loop has no lock check; the guard (`reducer/locks.rs:115-147`) covers one link group |
| 4 | D-04 undo during a batch | `octavius-app/src/dispatch.rs:423-431, 570-578` | **MATCHED** - no `batch_depth` guard in `undo` |
| 5 | D-05 solo/effects wipe | `ripple_delete/planner.rs:509-517` | **MATCHED** - `solo: false, applied_effects: vec![]` |
| 6 | D-06 failed undo wedges history | `octavius-core/src/history.rs:728-730` | **MATCHED** - returns before popping |
| 7 | D-12 sequence export broken | `runtime/src/native_config.rs:40-42` | **MATCHED** - always `{job_id}.mp4` |
| 8 | D-15 export validation | `runtime/src/validate.rs:70-150` | **REFINED** - it checks size, dimensions, duration drift, frame count and decodes one frame, but never compares content, requested codec/container, or audio duration/non-silence |
| 9 | D-16 transition arms | rustc `unreachable_patterns` warnings | **MATCHED** - compiler evidence, not inference |
| 10 | D-22 unit bug | `commands/media.rs:1128`, `commands/audio_lab.rs:310` | **CORRECTED LOCATION** - the register cited `media.rs:1182`; after the intervening commits the code is at `:1128` |
| 11 | D-27 VCS switches | `state/core.rs:43-46` | **MATCHED** - true only under `cfg(all(test, feature = "vcs-test"))` |
| 12 | D-29 unversioned project file | `octavius-format/src/lib.rs:31-38, 133-136, 163-169` | **MATCHED** - bare encode; decode accepts envelopes and bare JSON; `MIGRATIONS` empty |
| 13 | D-34 double reconcile | `preview-cache/src/store.rs:145-160`; `preview_render/service.rs:246-259` | **MATCHED** - `open()` reconciles, then the service reconciles again in setup |
| 14 | P-N1 4 MiB gate | `preview_loop/delivery.rs:10, 326` | **MATCHED** - gate compares in-flight + frame size; 1080p RGBA is 8.29 MB |
| 15 | R-N1 double opacity | `builder.rs:324, 343, 791`; `gpu/src/shaders/composite.rs:174` | **MATCHED (mechanism)** - opacity reaches source and layer; shader multiplies again |
| 16 | R-N7 FP16 support list | `gpu/src/executor/fp16.rs:37-47` | **MATCHED** - exactly 7 kinds implemented |
| 17 | TL-N01 Rust id minting | `octavius-core/src/reducer/clips.rs:409-412` | **MATCHED** (Rust side) - `uuid::Uuid::new_v4()`; the TS `nanoid()` side and the resurrection scenario remain unexecuted |

**Summary: 17/17 matched; 1 refined (D-15); 1 location corrected (D-22); 0 contradicted.**

## 4. Corrections to earlier claims

The following statements from earlier audits or the evidence package are corrected and must not be repeated as established:

| Claim | Correction |
|---|---|
| "Audio prep takes 34 s" | **Withdrawn** - no evidence in the repository. Historical instrumentation records 2.4-3.5 s typical prep; not re-measured. |
| "Hann² gain is +3.5 dB" | Incorrect - the correct figure at 50% hop is a gain of 0.5-1.0 (mean 0.75). |
| D-23 "fingerprint lost by load normalization" | The mechanism is a lossy whole-record mirror replace. |
| D-25 "adoption re-registers every boot" | Current defect is one duplicate per adoption/relink. |
| D-31 "recovery session is not created" | It is created in production; only `shutdown`/`mark_clean` are uncalled. |
| D-35 "window pool kill/respawn" | The current pool defers when all windows are live. |
| D-42 "29 editor failures" | Stale - measured 5 TS and 8 shell failures on 2026-12-21. |
| README "249 IPC commands, 12/18 crates, 54 AppState fields, bridge gate FAIL" | Stale - measured 275 commands, 15/20 packages, 72 fields, gate PASS. |

## 5. Measured baseline (executed 2026-12-21)

| Suite | Result |
|---|---|
| Editor TypeScript | 4,150 tests / 54 suites: 4,145 passed, 5 failed (284 s); `tsc --noEmit` clean |
| Tauri shell library | 1,358 tests: 1,348 passed, 8 failed, 2 ignored (26 s) |
| `octavius-core` | 324/324 |
| `octavius-app` | 290/291 (1 ignored) |
| `octavius-media` / `octavius-format` / `octavius-preview-cache` / playback frame cache | 36/36 · 27/27 · 74/74 · 24/24 |
| `octavius-vcs` | 623 passed, 4 failed across 81 targets |
| `ner-renderer` / `ner-evaluation` / `ner-gpu` lib / executor / `ner-render-graph` / `ner-runtime` / `ner-audio` | 473/473 · 435/436 · 38/38 · 74/77 (2 load flakes pass isolated) · 12/12 · 58/58 · 124/124 |
| Total executed | **≈8,286 tests, 18 failures** (2 GPU flakes pass isolated; the rest reproduce) |

After the dead-code cleanup the editor suite measured 4,149 tests / 4,144 passed / 5 failed (the 5 pre-existing failures).

## 6. Preserved hypotheses and open questions

| Item | Class | What would settle it |
|---|---|---|
| TL-N01 clip-id divergence causing deleted clips to resurrect | **STRONG HYPOTHESIS** | Split through the facade, delete both halves, force hydrate, assert neither returns |
| NEW-02 VCS snapshot hash ≠ disk hash (4 tests) | **STRONG HYPOTHESIS** on root cause | Instrument the three hashes after each publication step; compare `canonicalize(decode(bytes))` with `canonicalize(project)` |
| D-01 runtime blank output | SOURCE-CONFIRMED | GPU render of a two-child compound with pixel assertions |
| VFR decode mismatch magnitude (D-26) | UNVERIFIED | A true VFR fixture with known timestamps |
| D-39 SSRF exploitability | UNVERIFIED | DNS-rebinding adversarial fixture |
| Caption accuracy (D-43) | UNVERIFIED | Licence-clean audio fixture + model, run the ignored eval, record WER/CER |
| Live UI behaviour | UNVERIFIED | Browser-level E2E harness (none exists in the repository) |
| Full playback/shell/export suites | UNVERIFIED | Partitioned run or ≥16 GB host |
| Clean-machine install/upgrade/uninstall | UNVERIFIED | MSI on a clean Windows VM |

## 7. External reference verification

### Retrieved this session
- **MLT Framework design** (`mltframework.org/docs/framework`) - pull model, lazy evaluation, producer/filter/transition/consumer, tractor/multitrack/field, normalisation at load.
- **Kdenlive developer architecture** (KDE GitHub) - Qt GUI over MLT.
- **Blackmagic Resolve Edit page and Tech Specs** - pages model, media pool, trim tools, GPU+CPU effects, Deliver page.
- **Wikipedia** - Resolve history (CUDA GPUs since the R-series), Premiere product facts, comparison table.

### Blocked or unavailable
- Adobe help pages (hardware decode, project management) - could not be fetched.
- DaVinci Resolve Reference Manual (4,000+ page PDF) - not parsed.
- Firecrawl MCP search (`CLOUD_ONLY`, 501) and the built-in web search (HTTP 402) - unavailable in this session.

### Supplied by the engineering assessment (accepted, attributed - not re-verified here)
- Mercury shares processing between CPU and GPU; the CPU continues to handle most tasks while the GPU accelerates supported effects, image processing, colour conversion and scaling.
- Resolve Smart/User Cache and persistent optimized media improve playback and can serve delivery.
- Kdenlive project files are MLT-based with Kdenlive-specific editing data.

Because the Adobe pages were blocked here, those Premiere statements carry the assessment's evidence, not mine. They are consistent with the retrieved product facts and are accepted as supplemental.

## 8. What remains unverified

Everything in §6. In addition: no live application launch, no Premiere/Resolve execution, no caption-accuracy measurement and no clean-machine install test were possible in this environment. No percentage "completeness" score is asserted anywhere as a measurement.
