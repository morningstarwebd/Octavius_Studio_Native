# Integration Readiness Report

> **Update 2026-12-07:** the property-ownership, IR-completeness, alias and parity investigations are now in `PROPERTY_OWNERSHIP_MATRIX.md`, `TEXT_RENDER_IR_COMPLETENESS.md`, `PREVIEW_EXPORT_PARITY_REPORT.md`, `ALIAS_NORMALIZATION_CONTRACT.md` and `PARITY_TEST_RESULTS.md`. G9 remains unresolved; no shared contract was modified.

Date: 2026-12-07 · HEAD `b4c943ded` (unchanged) · No Git operations · No project data modified.

Evidence classes: **[S]** source-inspected this session, **[R]** executed this session, **[A]** assumption/unverified, **[P]** proposal. Full lifecycle remains unverified.

## 1. Shared ownership status

- The state-machinery register still lists **G9 (single ownership architecture) as requiring an explicit architectural decision** [S: `docs/state_machinery/REMEDIATION_REGISTER.md`].
- Shared contracts (Project model, EditorCommand, engine-core store/reducer, dispatch facade, keyframe identity) remain owned by that workstream [S].
- No shared-state file was modified by this workstream. The caption-domain adapter design stays ready but unwired.

## 2. Persistence architecture findings

| Aspect | Finding | Class |
|---|---|---|
| Persistent clip payload | `Clip.details: serde_json::Value` in Rust; `Record<string, unknown>` in TS | [S] `octavius-core/src/model.rs:141`, `engine-core/types/part_01.ts:199` |
| Merge semantics | One-level shallow merge (Rust `shallow_merge_value`, TS spread) | [S] `reducer/clips.rs:235-236`, `engine-core/reducer.ts:869` |
| Caption records | `Project.captions: HashMap<String, Value>`; `CaptionAdapter` validates ids/timing/text/words/language/speaker/style; no editor writer found | [S] `model.rs:1086`, `adapter/caption.rs:62-138` |
| Text ownership | `TextAdapter` owns only `details.text`, `fontFamily`, `fontUrl`; other styling rides the details-bag presence merge | [S] `adapter/text.rs:9-31, 44-63` |
| Project file format | Backward compatible, future-version refusal must not delete data (per state-machinery register) | [S-doc, not independently re-verified] |
| Atomic save | VCS candidate → validation → publication gate → transactional/atomic write | [S-doc] `PARALLEL_WORKSTREAM_IMPACT_REGISTER.md` §5; not exercised here |
| Unknown-field preservation | `serde_json::Value` keeps unknown keys through read/write; semantic comparator now treats `legacy` as semantic | [S] + [R] harness tests |
| Identity/overrides through serialization | Not yet tested end-to-end. `WordId`s are not yet persisted anywhere (module unwired). | [A] |

Isolated serialization tests were not added: doing so safely requires the shared project-format test surface owned by another workstream. The pure migration harness already proves in-memory preservation [R].

## 3. Preview/export property-consumption matrix

Stages: DOM resolver (`player/styles` + `caption-preview`) → `TextRenderIR` → `typography_eval` → `text_renderer` → export.

| Property family | DOM preview | TextRenderIR | Eval/Renderer | Export | Gap |
|---|---|---|---|---|---|
| text / words / lineBreaks | Yes | `WordIR` [S] | Yes | Yes | word ids not persisted |
| Typography | Yes | `FontIR` [S] | Yes | Yes | DOM defaults differ from Rust |
| Solid fill / gradient | Yes | `FillIR` [S] | Yes | Yes | legacy gradient aliases not traced |
| Background box | Yes | `BoxIR` [S] | Yes | Yes | box default drift (0.8 vs 1) |
| Shadow / glow / stroke | Yes | `ShadowIR`, `GlowIR`, `StrokeIR` [S] | Yes | Yes | layered vs legacy precedence undocumented |
| Outline | Yes | `DecorationsIR` [S] | Yes | Yes | none found |
| Per-word overrides | Yes (15 maps read) | `WordIR` [S] | Yes | Yes | only 6 maps validated |
| Transform | Partial | `TransformIR` [S] | Yes | Yes | `details.xPos…` aliases bypass transform |
| Animation | Gallery | `EvaluatedTypography.dynamic` [S] | Yes | Yes | two animation shapes |
| Karaoke timing | Yes | word timings | Yes | Yes | duplicated `metadata.words` |
| Keyframes | Transform section | **Not in IR** (evaluated before) | Evaluated clip | Yes | separate contract |
| Line-level overrides | Selection only | **Not represented** | No | No | no storage model |
| Unknown/legacy fields | Fallback only | Only if canonicalized | No | No | must be preserved, not silently dropped |

No visual parity is claimed: no rendering evidence was produced in this session [A].

## 4. Rust verification

- Focused adapter tests exist: `text_adapter_test.rs`, `caption_adapter_test.rs`, `font_adapter_test.rs`, `keyframe_adapter_test.rs`, plus export text/typography tests [S].
- Attempted `cargo test -p octavius-vcs --test text_adapter_test --test caption_adapter_test --test font_adapter_test --test keyframe_adapter_test`: the build exceeded the 600 s limit in this environment (concurrent cargo activity / dependency rebuild). It was not retried, to avoid interfering with other builds. **No Rust result is claimed.** [R-attempt documented]

## 5. Alias-conflict rules

Only where the current source shows precedence; otherwise preserve both.

| Conflict | Rule | Evidence |
|---|---|---|
| Layered effects vs legacy glow/shadow/stroke | Canonical `effects.*` wins; legacy used only when the canonical group is absent | `player/styles/part_01.ts:249-285, 298-311` [S] |
| Per-word effect vs global | Word override wins for that word, then canonical global, then legacy global | `caption-preview.tsx:293-383` [S] |
| `textGradient` vs `gradientEnabled/stops` | No proven precedence: keep both, render `textGradient`, retain legacy verbatim with a warning | No consumer trace proving equivalence [A] |
| `clip.transform` vs `details.xPos/yPos/scale/rotation/anchor` | `clip.transform` is authoritative for layout; detail aliases preserved until all readers are migrated | `transform-section`, VCS `ClipTransformAdapter` [S] |
| `details.animation` vs `details.animations.in/out` | Different semantics (gallery entry vs composition): keep both as separate typed fields, no winner | `caption-template-apply.ts:156-158`, `animation-caption.tsx` [S] |
| `details.words` vs `metadata.words` | `details.words` is render-authoritative; metadata copy preserved read-only | `use-auto-caption.ts:173-178` [S] |
| `Project.captions` vs caption clips | No merge; `Project.captions` preserved as-is | `adapter/caption.rs` [S] |
| Unknown properties | Never dropped; preserved under original key or `legacy` bag with a warning | [P] |

## 6. Performance

Greedy matcher after optimization: 0.174 ms (25 words), 0.356 (50), 0.411 (100), 2.764 (250), 31.412 (1000); global at 1000 words 286.983 ms. Adequate for realistic captions; the 1000-word single-caption case is the stress bound. These remain synthetic micro-benchmarks, not in-editor runtime measurements [R/A].

## 7. Remaining integration dependencies

1. G9 ownership decision and approved shared contract.
2. Persisted `WordId`/schema slot and version marker.
3. Semantic caption command variants with one-undo batches and Rust undo authority.
4. Keyframe property-path aliases.
5. Publication-gate validation hook.
6. Authorized real project fixtures and a persistence round-trip.
7. Rust caption/typography test execution in a quiet environment.
8. Preview/export caption parity harness with golden outputs.

## 8. Exact next implementation sequence

1. State owner publishes G9 contract → review and record it.
2. Add caption-domain adapter (namespaced payload, no third store) behind dual-read.
3. Persist word/line ids; migrate index maps with `migrateIndexedWordOverrides`; keep legacy keys.
4. Replace preset/regroup delete-recreate with in-place batched semantic commands.
5. Unify resolver: extend `text_render_ir`, expose `ResolvedTextStyleV1`, make DOM preview consume it.
6. Add parity fixtures + golden renders, then SRT/VTT import and offline fonts.
7. Retire dead/duplicate code only after two green cycles.
