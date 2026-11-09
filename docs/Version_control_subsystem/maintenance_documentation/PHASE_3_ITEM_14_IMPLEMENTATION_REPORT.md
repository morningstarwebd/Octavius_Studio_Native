# Octavius Studio VCS — Phase 3, Item 14: Fonts — Implementation Report

**Date:** 2026-11-09 · **Status:** Implemented + verified; independent audit follows. Acceptance (and all User Rulings) remain the user's call; this directive session records dated decisions for Items 14-16. HEAD `189f806e`; uncommitted.

## 1. Ownership boundary (as directed; inspected first)

- **Stable font identity:** `post_script_name` — the canonical face identity (never the family name; a family is not a file nor a face).
- **Project-owned registry:** `project.fonts: Vec<FontData>` — custom/editor-resolved faces only. Bundled faces (Inter ×5, JetBrains Mono ×1) ship with the editor and resolve without any registry entry or network/file fetch.
- **Font-resource representation:** `FontData { name, post_script_name, url?, category?, preview? }` — records identity + location, **never bytes**. Font bytes are not stored in commit snapshots (same architecture as Media/Uploads). `preview` is UI-only; serialized as-is, never interpreted.
- **Bundled vs custom:** bundled → native renderer resolves in-process; custom → `project.fonts` entry with `url` (or downstream upload URI). `native_path`/`file_path` live on UploadedFile (Item 15), not duplicated here.
- **Reference resolution:** `TextAdapter` validation checks built-in catalog ∪ `project.fonts` (TEXT_FONT_REFERENCE_MISSING, Error) — unchanged; TextAdapter owns `clip.details.fontFamily`/`fontUrl` and Text comments were updated to reflect FontAdapter ownership (doc-only).
- **Duplicate behavior:** duplicate `post_script_name` → `FONT_FACE_DUPLICATE` (Error, publication blocked). Duplicate family names are legal (multiple faces per family).
- **Missing-resource behavior:** publication gate checks shape + reference closure only; it NEVER fetches a URL. Availability is a render/restore concern — deferred to the Phase 4 render dependency manifest (ITEM 5.3), recorded as a known limitation.
- **Dependency preservation:** `dependencies()` emits `DependencyKind::Font` per registry entry (`path_or_uri` = url or `fonts/<post_script_name>`, `required: true`) so restore and the render manifest can consume resource identities.
- **Relationship with Library (Item 15):** uploads (persisted files) carry `asset_ref`/`native_path`; a custom font backed by an uploaded file is an `UploadedFile` whose presence is validated by LibraryAdapter; the font registry only records the canonical face identity. No bytes or paths are duplicated.

## 2. What was built

**`FontAdapter`** (id `fonts`, 16th canonical adapter) — 6 owned paths: `project.fonts` + `font.{name, post_script_name, url, category, preview}`.

- Merge (`merge/fonts.rs`): membership presence keyed on `post_script_name`; per-field presence merge with typed `font.<field>` conflicts; delete-vs-modify raises entity-level `ModifiedDeleted`, contested entry omitted → publication blocked. Output sorted by `post_script_name` (deterministic). Replaces the pre-14 opaque fail-closed whole-vec fonts merge.
- Gate validation (Error, blocked): `FONT_FAMILY_EMPTY`, `FONT_FACE_EMPTY`, `FONT_FACE_DUPLICATE`, `FONT_URL_INVALID` (empty url string).
- `plan_restore` contract-only (F-4 Option A preserved); `merge()` contract-only.
- Registry pins bumped 14→15→16 in all adapter test files; `FONTS_SCHEMA`; manifest-lite annotated (PartiallySupported; authoritative descriptor here).

## 3. Files created / modified

### New
`schema/fonts_schema.rs` (~90), `merge/fonts.rs` (~55), `adapter/fonts.rs` (~210), `tests/font_adapter_test.rs` (~160), `tests/durability_item14_test.rs` (~150)

### Modified
`schema/mod.rs`, `adapter/types.rs` (FONTS const), `adapter/mod.rs` (16th registration + export), `lib.rs`, `merge/mod.rs` (typed fonts merge route), `schema/project_schema.rs` (manifest annotation), `adapter/text.rs` (stale doc comment), 11 adapter test files (registry pins 15→16)

## 4. Tests & exact results

| Command | Result |
|---|---|
| `cargo test -p octavius-vcs --test font_adapter_test --test durability_item14_test` | **14 passed / 0 failed** |
| Full suite `-p octavius-vcs -p octavius-core -p octavius-format` | **632 passed / 0 failed** (vcs 401 / core 219 / format 12) |

## 5. Known limitations (honest)

## 7. Audit + remediation (2026-11-09)

Independent audit: **PASS WITH ADVISORIES** (no CRITICAL/HIGH). Findings closed in remediation this session:

- **F-1 (MEDIUM)** — font conflicts were unresolvable (no `font` arm in `resolve_scope.rs`, publication always refused). FIXED: `font` entity arm added to `resolve_scope.rs` — whole-entity `path == "font"` (Vec replace/remove by `post_script_name`) and `font.name` (mirror of media_asset.name); nested font paths remain fail-closed by decision. Two new lifecycle tests in `resolution_scope_test.rs` pin KeepTheirs behavior incl. fresh reopen (delete-vs-modify resurrection + name divergence). Suite: 9/9 resolution_scope tests green (7→9).
- **F-2 (LOW)** — stale whole-bag `project.fonts` arm removed (typed-merged since Item 14); header comment updated to describe the `font` arm.
- **F-3 (LOW)** — `FONT_FACE_DUPLICATE` now asserted through `save_candidate_version` (test added; error message carries FONT_FACE_DUPLICATE; active project unchanged).
- F-4/F-5..F-8 remain advisory/INFO (dependencies fallback path untested — url fallback acceptable; tier-10 membership now 12 adapters; render-URL availability out of gate scope per directive §5.3).

Measured after remediation: fonts **11/11**, durability **4/4**, resolution_scope **9/9**, full suite re-measured at the Phase 3 gate.

1. Independent audit runs next (Step 5). Not yet accepted/remediated.
2. Gate does not fetch URLs; missing-resource detection deferred to render manifest. 
3. `preview` has no validation (UI cosmetic hint, carried verbatim).
4. Bundled-font gate mirror (`text.rs` BUNDLED_FAMILIES) unchanged: bundled + catalog ∪ project.fonts closure preserved.
5. Custom-font deduplication across family variants (e.g. same family + different weights) is the caller's responsibility; gate enforces face uniqueness only.

## 6. Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed; maintenance docs uncommitted.
