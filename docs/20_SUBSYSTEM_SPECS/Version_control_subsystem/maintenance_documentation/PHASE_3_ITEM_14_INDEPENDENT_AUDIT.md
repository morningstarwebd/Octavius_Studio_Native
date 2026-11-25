# Phase 3, Item 14 (Fonts) — Independent Audit

**Date:** 2026-11-09 · **HEAD:** `189f806e` · **Working tree:** Items 1–14 uncommitted; nothing staged/committed/pushed · **Auditor:** independent subagent (did not implement Item 14) · **Verdict: PASS WITH ADVISORIES**

> **This audit is not an acceptance.** Acceptance of Phase 3 Item 14 remains the directive session's documented decision (per directive §8: items may be accepted after remediations with residuals recorded as advisory). This document records the verdict and the findings only; it marks nothing accepted.

**Measured baseline (fresh, this session):** `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs -p octavius-core -p octavius-format` → **632 passed / 0 failed** (60 test binaries; octavius-vcs integration binaries incl. `durability_item14_test` 4/4, `font_adapter_test` 10/10, `durability_item12_test` 4/4, `durability_item13_test` 4/4, media/markers suites all green; unit tests: vcs 401 + core 219 + format 12 = 632). PowerShell 5.1 note: piping cargo through `Select-Object` surfaced `NativeCommandError` (stderr warnings treated as pipeline errors, exit 1) even with 0 failures; rerunning with `> log 2>&1; $LASTEXITCODE` gave **exit 0** and **0** occurrences of `FAILED`/`failures` in the log. Earlier exit-1 was a harness artifact, not a test failure.

**Line limits (fresh):** `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs` → Total scanned 185 · compliant 176 · warnings (>320 ≤400) 9 · **violations (>400) 0**. No Item-14 file is a warning file: `src/adapter/fonts.rs` 205, `src/merge/fonts.rs` 63, `src/schema/fonts_schema.rs` 96, `tests/durability_item14_test.rs` 137, `tests/font_adapter_test.rs` 208 — all ≤ 320.
**Compile check:** `cargo check --manifest-path rust/engine/Cargo.toml -p octavius-vcs --all-targets` → **exit 0**; 4 warnings, **none in Item-14 files** (`durability_item68_test.rs:116` unused `mut`, `transition_adapter_test.rs:202` unused `state`, `mask_adapter_test.rs:16` never-used `fixture_view`, `color_grading_adapter_test.rs:8` unused import `MergeOutcome`) — pre-existing test-file hygiene from Items 6/7/11, not Item-14-owned.

---

## 1. Verification matrix

### OWNERSHIP / REGISTRY

| Requirement | Code path / evidence | Measured result |
|---|---|---|
| 16 adapters in canonical factory; duplicate-path rejection; registration panics loudly | `adapter/mod.rs:79-103` (registry build; `FontAdapter` registered last at `:97`; `.expect("production subsystem registry must not have duplicate ids or schema paths")` at `:99-101`); `adapter/registry.rs:73-99` (`register()`: `DuplicateAdapter` at `:75-77`; atomic pre-validate `DuplicateSchemaPath` at `:80-89`; atomic commit `:91-95`); canonicalization `registry.rs:46-48` | 16 registrations; register() fail-closed; runtime duplicate-path test: `tests/adapter_contract_test.rs:168` expects `DuplicateSchemaPath` — green |
| Path sets disjoint across all 16 | `tests/font_adapter_test.rs:33-38` (all-registry `seen` HashSet assertion over every adapter's schema paths); identical pins in 13 adapter test files (`*_adapter_test.rs`, all `reg.adapters().len(), 16` with the full 16-name list) | No duplicate across 16; suite green |
| FontAdapter owns NO clip/details paths (fontFamily/fontUrl stay TextAdapter) and NO caption paths | `schema/fonts_schema.rs:23-96` (only `project.fonts` + `font.{name,post_script_name,url,category,preview}`); `tests/font_adapter_test.rs:47-52` (`test_fonts_owns_no_text_or_caption_paths`); `schema/text_schema.rs:35,47` (`clip.details.fontFamily`/`fontUrl` owned by TEXT_SCHEMA); `schema/caption_schema.rs` — grep `font` → 0 matches; `schema/text_schema.rs` remains TextAdapter's; caption owns no font path | Owned sets disjoint at schema level; test green |
| `project.fonts` owner across all 15 prior adapters | Exhaustive grep `"project.fonts"` over `src/` yields only: `schema/fonts_schema.rs:25` (FONTS_SCHEMA, owner), `schema/project_schema.rs:157` (manifest-lite, advisory), `merge/resolve_scope.rs:100` (resolution arm — see F-2), `adapter/fonts.rs:134` (restore-plan field string, not a schema path). Registered `adapter/project.rs:20-93` `PROJECT_SCHEMA` = `project.{id,name,version,root_sequence_id,background,view_timeline}` only — does **not** declare `project.fonts`. No other of the 16 schemas declares it (registration is atomic and would panic on any overlap — tests green) | Single registered owner = FontAdapter |
| MANIFEST-LITE `project.fonts` still PartiallySupported w/ FONTS_SCHEMA annotation; markers/media untouched | `schema/project_schema.rs:154-167` (`project.fonts` `PartiallySupported`, `Opaque`, `Set`, `since_schema 1`, annotation "Authoritative ownership of `project.fonts` and `font.*` lives in FONTS_SCHEMA (Phase 3, Item 14). Manifest-lite is descriptive." at `:154-155`); `manifest.rs:1-9` (advisory-only, never used for ownership/gate — "adapter schemas win"); markers annotation `project_schema.rs:60-63`, media annotation `:6-9` — intact | As directed; annotations consistent with Items 12/13 pattern |

### MERGE BEHAVIOR (`merge/fonts.rs`)

| Requirement | Code path / evidence | Measured result |
|---|---|---|
| Membership presence keyed on `post_script_name` (not family `name`); output sorted | `merge/fonts.rs:23-28` (key = `f.post_script_name`), `:37-38` (canonical ascending sort), doc `:3-8` | Code matches; `tests/font_adapter_test.rs:57-69` + durability byte-identity — green |
| All owned fields flow through `merge_scalar`; typed `font.<field>` conflicts; identity field not merged | `merge/fonts.rs:42-63` (`field!` macro → `merge_scalar` for `font.name` `:57`, `font.url` `:58`, `font.category` `:59`, `font.preview` `:60`); `post_script_name` excluded by construction (`:56` comment); `merge/entity.rs:7-53` (`ours==theirs`→ours; one side changed→other wins; both changed→`ScalarDivergence` conflict, ours kept) | Verified; `font_adapter_test.rs:124-139` (divergent url → `font.url` conflict, ours kept) — green |
| Delete-vs-modify → `ModifiedDeleted`, contested entry omitted, publication blocked — both directions | `merge/presence.rs:76-88` (ours-deleted) and `:89-101` (theirs-deleted) — entity-conflicted entries are NOT inserted into `entities` (omitted), `conflicts` extended; `merge/fonts.rs` maps this verbatim (`:30-35`); conflicts non-empty → `MergeResult::Conflicted` (`merge/mod.rs:67-76`) → publication blocked at merge call site | `font_adapter_test.rs:141-167` (both directions asserted) — green |
| Deterministic output/conflict ordering | `merge/fonts.rs:38` (vec sort); `presence.rs:133` (`conflict_order_key`); `merge/mod.rs:220` (`conflicts.sort_by(...)`) | Deterministic |
| No silent edit loss for url/category/preview in mixed-base 3-way | `merge_font_fields` passes `b_opt.map(|x| &x.url)` etc. (`fonts.rs:53`) — `T = Option<String>`, base `Option<&Option<String>>`; both-changed→conflict(ours); ours-changed-only→ours; theirs-changed-only→theirs; deletion-vs-keep honored per `entity.rs:22-30`. Example traced: base `url=Some(u0)`, ours sets `preview` only, theirs sets `url=Some(u1)` → `b_o=true, b_t=false` → `theirs` wins (`u1` applied), `preview` merged from ours independently — no loss, no conflict. Ours deletes `url` (→`None`), theirs unchanged → `b_o=false, b_t=true` → `ours` (deletion respected) | Code-path read confirms; covered indirectly by `font_adapter_test.rs:109-122` (independent field edits merge clean) and `:124-139` (same-field divergence fails closed) |

### VALIDATION / GATE

| Requirement | Code path / evidence | Measured result |
|---|---|---|
| Gate blocks Error codes | `operations/mod.rs:102-117` (`validate_publication_gate`: relationship closure then `registry.validate_all`; `Error`/`Fatal` → `Err(InvalidData)`); `operations/save.rs:36` (fired at start of `save_version`); `lib.rs:111-126` (`save_candidate_version` → `write_candidate` → `registry.rs:249-256` `validate_all` → `InvariantViolation` on any `Error` before any snapshot is written) | Gate is the single funnel; green |
| `FONT_FACE_DUPLICATE` enforced before opaque merge could silently keep ours | Pre-14 `project.fonts` was `merge_opaque_field` (`entity.rs:266-276` → `merge_scalar` on `Vec<FontData>` → whole-vec conflict on divergence, fail-closed, never "silently keep ours" for a divergent whole-vec); Item 14 replaced it with typed per-field merge (`merge/mod.rs:191`). Duplicate-face candidates are rejected at the gate by `FontAdapter::validate` (`adapter/fonts.rs:162-168`). Asserted via `validate_publication_gate` (`font_adapter_test.rs:82-86`; `durability_item14_test.rs:134-136`). **`save_candidate_version` negative case is asserted only for `FONT_FACE_EMPTY`** (`durability_item14_test.rs:127-132`; `font_adapter_test.rs:190-196`) — see F-3 | Gate fires for duplicates through the same shared `validate_all` funnel; direct-test gap for duplicate-via-`save_candidate_version` (F-3) |
| `FONT_URL_INVALID` only for `Some(empty)`; `url` Option, `null` legal | `adapter/fonts.rs:169-177` (`if let Some(url) = &f.url { if url.trim().is_empty() { ... } }`) — `None` produces no violation | Verified; `font_adapter_test.rs:99-103` — green |
| Gate codes | `FONT_FAMILY_EMPTY` `fonts.rs:157-159`, `FONT_FACE_EMPTY` `:160-162`, `FONT_FACE_DUPLICATE` `:161-168` (else-branch, `HashSet` face uniqueness, order-independent), `FONT_URL_INVALID` `:169-177` — all `ViolationSeverity::Error` | All four enforced |

### DELETION / RESTORE / DEPENDENCIES

| Requirement | Code path / evidence | Measured result |
|---|---|---|
| `plan_restore` reports EntityAdded/EntityRemoved/FieldChanged; contract-only (F-4), no production caller | `adapter/fonts.rs:110-143` (`EntityAdded` `:122-125`, `EntityRemoved` `:126-129`, `FieldChanged` field `"project.fonts"` `:132-137`); `merge()` is contract-only `:105-108`. Repo-wide grep `\.plan_restore\(` → only `adapter/registry.rs:176` (definition-side exposure); **no call site anywhere in `src/`** (no operations/combine/restore-path invocation). F-4 Option A preserved | Confirmed contract-only |
| `dependencies()` shape: `DependencyKind::Font`, `id`=post_script_name, `path_or_uri`=url or `fonts/<id>` fallback, `required: true` | `adapter/fonts.rs:182-193`; `DependencyKind::Font` imported from `adapter/types.rs` (enum, `SubsystemId::FONTS = "fonts"` at `types.rs:24`) | `font_adapter_test.rs:171-181` asserts kind/id/url/required — green; url-`None` fallback untested (F-4) |

### FRESH-PROCESS & LIFECYCLE (`durability_item14_test.rs`)

| Requirement | Evidence | Measured result |
|---|---|---|
| Worker respawn + `--exact` + env var; byte-identity | `tests/durability_item14_test.rs:28-34` (`item14_subprocess_reopen_worker`, env `OCTAVIUS_ITEM14_REPO`), `:36-52` (`run_worker` via `std::env::current_exe()` + `--exact item14_subprocess_reopen_worker --nocapture`, parses `ITEM14:<sha256>`), `:54-64` byte-identity assert | Structure mirrors item12/13 (`durability_item13_test.rs:19-43` — same `run_worker`/`assert_eq!(after, before)` shape; item12 identical) | Green |
| Lifecycle: disjoint field merge (category × preview) merges clean; restore → reopen byte-identical | `durability_item14_test.rs:66-113` (branch A sets `category="display"`, main sets `preview="preview.png"`; `combine_branches` must yield `Success` — any `Conflict` panics; reopen after `restore_version(&base_commit, true)` must equal base hash both in-process and after fresh-process respawn) | Green (suite log) |
| Rejected candidate preserves persisted state | `durability_item14_test.rs:115-137` (fresh engine reopen; `save_candidate_version` with `postScriptName=""` → `is_err()`; reopen → hash equals base; plus large-scale `validate_publication_gate` duplicate assertion at `:134-136`) | Green |
| Rejected state stays unchanged on failure path | Both durability and adapter rollback tests green in measured run | Green |

### SUITE & LINE LIMITS

See **Measured baseline** header: **632 passed / 0 failed**; line scan **0 violations** (176 compliant / 9 warnings / 185 scanned; none Item-14); `cargo check -p octavius-vcs --all-targets` exit 0 (4 unrelated pre-existing warnings; none Item-14).

### SCOPE / LEGALITY

| Requirement | Evidence | Result |
|---|---|---|
| HEAD `189f806e`; nothing staged/committed/pushed; docs uncommitted | `git rev-parse HEAD` → `189f806e36f6b8b1659f32c3699ac0224753dc97`; `git diff --cached --name-only` → empty; `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/` → `??` (untracked, includes `PHASE_3_ITEM_14_IMPLEMENTATION_REPORT.md`) | Confirmed |
| Items 15–16 untouched | Checklist `VCS_MASTER_IMPLEMENTATION_CHECKLIST.md:244-246` (15 = Library folders/uploads `[ ]`, 16 = Legacy/reserved `[ ]`); grep `item15|item16|ITEM15|ITEM16` over `rust/engine/.../octavius-vcs` → 0 matches; no library/uploads adapter exists in `create_core_subsystem_registry` (16 adapters listed `adapter/mod.rs:82-97`); no Item-15/16 files in `git status` | Confirmed untouched |
| No Item 12/13 regressions | Media/markers/durability-item12/13 binaries all green in measured run (`marker_adapter_test` 11/11, `media_adapter_test` 11/11, `media_merge_test` 6/6, `media_deletion_pipeline_test` 3/3, `durability_item12_test` 4/4, `durability_item13_test` 4/4); 13 adapter test files pinned to `16`; grep `adapters().len(), 15` → 0 matches | Confirmed; 15→16 pins only |
| Only ONE pre-existing Phase-3 change class: registry pins 15→16 | Pin updates confined to the 13 `*_adapter_test.rs` files; font-owned code is new files + annotations; `adapter/types.rs` gained `FONTS` const; `merge/mod.rs:191` routes `project.fonts` through typed merge | Confirmed within Phase-3 surface; per-item git attribution impossible (see §3.1 — everything is uncommitted) |
| Maintenance docs uncommitted | `git status --short` shows `?? docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/` | Confirmed |
| Tier-10 write_order now holds TWELVE adapters (informational) | `clip_transform.rs:93`, `effect.rs:95`, `keyframe.rs:60`, `mask.rs:96`, `transition.rs:80`, `audio.rs:100`, `caption.rs:60`, `text.rs:99`, `color_grading.rs:57`, `media.rs:58`, `markers.rs:55`, **`fonts.rs:62`** = **12** (+ tier 0: `project.rs:106`, `sequence.rs:75`, `track.rs:80`, `clip.rs:91` = 4; 12+4=16) | Informational record |
| No F-13/A3 reopen trigger fires | F-13/A3 conditional closure (`PHASE_3_F4_F13_ARCHITECTURE_DECISIONS.md:39`) reopens if an adapter (i) reads a peer's `write()` output, (ii) writes a path owned by another adapter, (iii) ordering-sensitive reconstruction, (iv) cross-adapter write-order dependency. `FontAdapter::write` (`adapter/fonts.rs:145-150`) reads only its own `SubsystemState` and writes only `candidate.fonts`; `dependencies()` (`:182-193`) emits self-scoped `Font` deps; no reconstruction; `write_order 10` shared but unordered-invisible | No trigger fires; tier-10 membership is informational only |

---

## 2. Findings

### F-1 — MEDIUM · Font conflicts are unresolvable in the path-aware resolution pipeline; publication after any font conflict is unconditionally refused
**Evidence:** `merge/resolve_scope.rs:142-215` implements arms for `sequence` (`:143-160`), `media_asset` (`:163-178`), `timeline_marker` (`:179-200`), `ui` (`:203-209`), and defers `track`/`clip` (`:211-213`) — but **no arm for entity_type `font`** and no `font.<field>` path arms. Its doc header (`:7-21`) lists every implemented arm; fonts are absent. `apply_project_scope_resolution` therefore returns `ScopeOutcome::Unsupported` for every font conflict (both `font.<field>` `ScalarDivergence` from `merge_font_fields` and entity-level `font` `ModifiedDeleted` from `presence.rs:77-101`). In `merge/mod.rs:262-267` and `:287-317` `Unsupported` produces `ResolutionError::UnsupportedResolutionScope`; the user's recorded choice is never applied and nothing is published. Additionally `conflict_subsystem_rank` (`merge/conflict.rs:79-94`) has no `"font"` key → fonts rank at fallback 99 (ordering cosmetic only).
**Assessment:** fail-closed — **no data corruption, no silent loss, no publish of unresolved merges** (consistent with media/marker arms' contract). But the F-1 remediation (2026-11-09) gave media assets and timeline markers resolution arms and did **not** give fonts any; after Item 14 a user who hits a font merge conflict (very reachable: divergent `url`/`category`/`preview`) cannot resolve it through `resolve_merge_conflicts` at all. Media/marker arms are the template.
**Severity rationale:** not CRITICAL/HIGH because the system refuses to publish rather than corrupts. MEDIUM because it is a real, reachable dead-end in a user-facing merge-resolution path for the exact entity type Item 14 introduced; asymmetry vs. Items 12/13 (which received arms during F-1) makes it an item-scoped gap.

### F-2 — LOW · `resolve_scope.rs` carries a dead "whole-bag" fonts arm and a stale header claim
**Evidence:** `merge/resolve_scope.rs:100` (`"project.fonts" => { resolved.fonts = side.fonts.clone(); return ScopeOutcome::Applied; }`) — unreachable since the typed merge never emits path `"project.fonts"` (it emits `font.<field>`/`font`). Header `:11-13` still documents "whole-value project bags (`project.folders/fonts/...`)" as fonts-supported. Harmless (arm is dead, `Applied` on an impossible path), but misleading; the stale claim contradicts the actual post-Item-14 behavior described in F-1.

### F-3 — LOW · `FONT_FACE_DUPLICATE` rejection is not directly asserted through `save_candidate_version`
**Evidence:** duplicate-face gate assertions exist only via `VcsOperations::validate_publication_gate` (`tests/font_adapter_test.rs:85-86`, `tests/durability_item14_test.rs:134-136`). The `save_candidate_version` negative tests assert empty-face rejection (`durability_item14_test.rs:127-132`, `font_adapter_test.rs:183-196`). Mechanically, `save_candidate_version` → `write_candidate` (`adapter/registry.rs:249-256`) runs the same `validate_all`, so duplicates *would* be rejected identically — this is code-path inference, not direct test evidence. The audit mandate's claim linkage ("gate fires through save_candidate_version") is therefore one inferred step short for the duplicate code specifically.

### F-4 — LOW · Minor test-coverage asymmetries in Item 14's own tests
- `dependencies()` url-`None` fallback (`adapter/fonts.rs:188`, `fonts/<id>`) untested — only `Some(url)` asserted (`font_adapter_test.rs:171-181`).
- `plan_restore` `FieldChanged` reports whole-face `field: "project.fonts"` (`adapter/fonts.rs:134`) rather than per-field `font.<field>` names — inconsistent with `diff()`/`merge()`/gate path vocabulary; contract-only so zero production impact; cosmetic.
- `plan_restore` `EntityAdded`/`EntityRemoved` asserted (`font_adapter_test.rs:199-208`); `EntityAdded` direction exercised only via restore test, symmetric with markers/media practice.

### F-5 — INFO · Tier-10 write_order membership doubled to twelve; no F-13/A3 trigger fires
Twelve tier-10 adapters (list in matrix). F-13/A3 conditional closure (`PHASE_3_F4_F13_ARCHITECTURE_DECISIONS.md:39`, (i)–(iv)) is **not** triggered by FontAdapter (`write()` reads only its own state `adapter/fonts.rs:145-150`; writes only `candidate.fonts`; no peer-output read; no reconstruction; `dependencies()` self-scoped). Recorded informationally only; the invariant remains conditionally closed.

### F-6 — INFO · Registration fails loudly on single-ownership violation; manifest-lite is honest
`create_core_subsystem_registry` panics on duplicate ids/paths (`adapter/mod.rs:99-101`); `register()` pre-validates atomically (`adapter/registry.rs:80-99`). Manifest-lite `project.fonts` remains `PartiallySupported` and is annotated as descriptive (`project_schema.rs:154-155`) with the advisory-only header (`manifest.rs:1-9`); adapter schemas remain authoritative. `project.timeline_markers` / `project.media_assets` entries and annotations undisturbed.

### F-7 — INFO · Bundled-fonts and render-manifest boundaries are as implemented, not as verifiable
Bundled faces (Inter, JetBrains Mono) resolving without registry entries, and render-time URL availability, are architecture-level claims carried by code comments/`dependencies()` only (`adapter/fonts.rs:12-17`, `26`); no runtime fetch exists in the gate (verified by reading `validate_publication_gate` and `FontAdapter::validate` — neither touches the network), but render-time behavior itself is deferred to Item 5.3 by design and is **not verifiable in this audit**.

### F-8 — INFO · Measurement provenance
Full-suite exit code 0 confirmed with redirected output; earlier pipeline exit 1 was a PowerShell 5.1 `NativeCommandError` artifact (stderr warnings). 632 = 401 (vcs incl. unit) + 219 (core) + 12 (format). Log retained at `%TEMP%\item14_audit_test.log` (not part of the repo). `cargo check --all-targets` exit 0; the 4 warnings belong to Items 6/7/11 test files, not Item 14.

---

## 3. What could NOT be verified honestly

1. **Per-item git attribution.** Items 1–14 are all uncommitted on top of `189f806e`; the working tree cannot be decomposed by item from git alone. Item-14 scoping relied on file paths, the implementation report, and cross-artifact consistency (e.g., pins "16", FONTS_SCHEMA annotations). No evidence of out-of-Phase-3 files in `git status --short`.
2. **Editor/UI end-to-end behavior** (text-properties panel writing `fontFamily`/`UPDATE_CLIP`) — engine-level only; not exercised.
3. **Render-time availability/integrity** of `font.url` resources — explicitly deferred (Item 5.3 manifest); gate correctly never fetches; unverifiable here.
4. **Direct `save_candidate_version` rejection for `FONT_FACE_DUPLICATE`** — inferred from the shared `validate_all` funnel; covered only via `validate_publication_gate` in tests (F-3).
5. **Resolution of font conflicts** — impossible by construction today (F-1); no test exists nor can exist for a code path that returns `UnsupportedResolutionScope`; I did not attempt to drive the resolution pipeline manually (read-only mandate precludes fixing; driving it would produce the same deterministic error).
6. **Byte-identity scope** of the durability test — hashes the canonicalized font vec only, not whole-project bytes (consistent with Items 12/13 pattern; noted, not a defect).
7. **Adversarial/malicious merge-input fuzzing** of the typed fonts merge — not performed; reliance on code read + existing tests (which enumerate presence/field matrix only partially).
8. **`preview` field** — intentionally unvalidated (UI cosmetic hint, `adapter/fonts.rs:` docs, implementation report §5.3); its carried content is arbitrary by design.
9. **Concurrency** (two processes merging font registries under one lock) — crash/concurrency suite exists for the engine generally but no font-specific contention test; markers/media parity level.
10. **TextAdapter bundled-mirror** (`BUNDLED_FAMILIES` vs native renderer catalog) — out-of-repository native boundary; not auditable from this repo snapshot.

---

## 4. Residuals left for the directive session's decision

R-1. **F-1 (MEDIUM)** — decide whether Item 14 lands with font conflicts unresolvable in `resolve_merge_conflicts`, or a follow-up (font arms in `resolve_scope.rs` mirroring `media_asset`/`timeline_marker`, plus a `"font"` key in `conflict_subsystem_rank`) is required before acceptance. This is exactly the kind of decision §8 reserves to the directive session; it is NOT decided here.
R-2. **F-2** — dead whole-bag `project.fonts` arm + stale header in `resolve_scope.rs` (cleanup candidate; trivial).
R-3. **F-3** — add a `save_candidate_version` duplicate-face rejection test to close the claim linkage (test-only change).
R-4. **F-4** — url-`None` `dependencies()` fallback test; `plan_restore` `FieldChanged` path vocabulary alignment (optional; contract-only).
R-5. **F-5** — tier-10 doubling disclosure to the user before Item 15 (which will touch `project.folders`/`project.uploads`, likely same tier), so the F-13/A3 conditional closure is re-examined with twelve members rather than eleven.
R-6. Whole-suite acceptance sign-off remains the directive session's; this audit records no acceptance.

---

## 5. Sign-off boundary

- This audit **verifies**, it does not **accept**. Per directive §8, Phase-3 items may be accepted after remediations with residual advisory findings; **acceptance is the directive session's documented decision and is not granted by this document.**
- I did not modify any file other than this document. I did not edit anything under `rust/`, did not stage/commit/push, did not run mutating benchmarks against the repository (tests use `tempdir` scratch repos and self-cleaning subprocess workers).
- All commands were run from `D:\Octavius_Studio_Native` under Windows PowerShell. Working tree at time of writing: Items 1–16 source uncommitted; `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/` untracked; HEAD `189f806e`.
- **Verdict: PASS WITH ADVISORIES** for Item 14 — one MEDIUM (F-1) and supporting LOW/INFO findings; no CRITICAL and no HIGH; suite **632/0**; line limits **0 violations**; compile check **clean for Item-14 files**; durability mirror of Items 12/13 verified; ownership single-owner confirmed; gate blocks publication on Error codes.

VERDICT: PASS WITH ADVISORIES — F-1 (MEDIUM: font conflicts unresolvable via resolve_merge_conflicts; fail-closed, no corruption) · F-2/F-3/F-4 (LOW) · F-5..F-8 (INFO) · acceptance NOT granted by this audit.

---

## 6. Remediation addendum (2026-11-09, by the directive session)

- F-1 (MEDIUM) - FIXED. font entity arms added to resolve_scope.rs: whole-entity path == font (Vec replace/remove by post_script_name) + font.name (mirror of media/timeline_marker flat arms); nested font paths remain fail-closed by decision. Two new lifecycle tests in resolution_font_test.rs pin KeepTheirs behavior incl. fresh-process reopen (delete-vs-modify resurrection + name divergence). resolution_scope_test.rs back below the 400-line hard cap (367 lines, warning tier).
- F-2 (LOW) - FIXED. Dead whole-bag project.fonts arm removed; header comment updated.
- F-3 (LOW) - FIXED. FONT_FACE_DUPLICATE asserted through save_candidate_version (active project unchanged; gate error carries the code).
- F-4 / F-5..F-8 - REMAIN OPEN as advisory/INFO (dependencies() url-fallback untested; tier-10 membership now 13 adapters; render-manifest URL eligibility belongs to Phase 4.3; measurement provenance stands).
- Measurement after remediation: Item-16-phase full suite 658 passed / 0 failed (core 219 / format 12 / vcs 427); line scan 192 scanned / 181 compliant / 11 warnings / 0 violations; HEAD 189f806e; nothing staged/committed/pushed.
- Directive session ruling: Item 14 is accepted at engine+persistence level (Phase 3 closure record).
