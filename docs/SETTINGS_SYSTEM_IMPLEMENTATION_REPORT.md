# Settings System Implementation Report — Octavius Studio (2026-11-28)

## Evidence status (read this first)

| Status | Meaning | This work |
|---|---|---|
| Source implementation complete | Code exists on the correct production paths | **Yes** — Phases 2–8 implemented |
| Unit-tested | Pure model/reducer/validation tests | **Yes** — 18 new TS tests + 8 new Rust tests |
| Contract-tested | Wire/command/native mirroring gates | **Yes** — TS source contract test + Rust wire test |
| Integration-tested | Cross-module runtime verification | **Partial** — reducer/selector/native-slice contracts only |
| E2E-tested | User-driven desktop workflow | **No** |
| Independently audited | Separate-session source audit | **No** |
| Deferred / Not implemented | See Known limitations | Yes |

**No desktop GUI verification was performed.** The critical acceptance test (open → change → apply → observe preview/timeline → save → restart → reopen) remains for the operator. This report does not claim it.

---

## Phase 1 — Original findings (before edits)

| Finding | Evidence |
|---|---|
| FPS/resolution are **sequence** state, not user preferences, in both Octavius and the FilmCraft reference. FilmCraft preferences (`preferences.json`) contain no fps/width/height keys. | `filmcraft-main/crates/engine/src/settings.rs` (categories), `crates/project/src/lib.rs:820-865` |
| FilmCraft default: 1920×1080, 23.976 fps (`24000/1001`), PAR 1:1; validated and undoable via `sequence.settings`. Its UI has no wired Sequence Settings dialog (`dialog_command()` has no entry), but the engine command is complete. | `commands.rs:1511-1552`, `panels/menu_dialogs.rs:76-90` |
| Octavius had `SET_FPS` / `SET_CANVAS` commands and a native mirror, but no user-facing Sequence Settings dialog. | `engine/commands/part_02.ts:169-175`, `commands/dispatch.rs:107-204` |
| `File ▸ Project Settings` and all ten `Edit ▸ Preferences` items were disabled. | `features/editor/menu-bar.tsx:361`, `:445-456` |
| Default contradiction: new project `1080×1920` portrait vs selector fallback `1920×1080` landscape. Cold-open parity test explicitly pins portrait as intentional. | `engine-core/factories.ts:19`, `selectors/part_01.ts:409-417`, `tests/cold-open-parity.test.ts:84-88` |
| `setFps` silently clamped to 1..120; `setCanvas` had no validation at either boundary; native reducer accepted anything. | `commands/part_02.ts:174`, `rust/.../reducer/reduce.rs` |
| Rust already owned an exact rational timebase (`SequenceTimebase {num, den}`) and `Sequence.timebase`, but TS `Sequence` had no matching field; the TS factory omitted it while Rust seeded 30/1. | `rust/engine/crates/octavius-core/src/model.rs:285-297`, `timebase.rs:60-84`, `factories.ts:14-22` |
| Native preview follows canvas aspect and the render pipeline rebuilds when the `sequences` slice changes. Timeline reads fps reactively but its ruler ticks are ms-based, not frame-grid-based. | `preview_pipeline/settings.rs:113-133`, `changed_slices.rs:17-31`, `timeline/ruler.tsx:113-125` |
| Real global preference backing already existed for theme (`next-themes`), preview quality (`octavius.preview.quality`) and shortcut overrides (`octavius.shortcuts.v1`). Audio device, GPU selection, label colours, memory limits had **no** backing. | `components/ui/mode-toggle.tsx`, `player/preview-quality.ts`, `hooks/shortcut-bindings.ts` |

**Decision:** do not duplicate FilmCraft's preference schema. Implement only Octavius-backed preferences; show unsupported categories as explicit "not implemented" text with no controls.

---

## Architecture decisions

1. **Three layers kept separate.** Sequence geometry/timebase/PAR live in `Sequence`; project metadata (name) lives in `Project`; global preferences live in `localStorage` with their own version, never mixed into project state.
2. **Rational timebase is canonical.** New `SET_SEQUENCE_SETTINGS` writes `Sequence.timebase {num, den}` and `Sequence.pixelAspect {num, den}`; numeric `fps` remains a derived compatibility shadow. 23.976 and 29.97 are stored as `24000/1001` and `30000/1001`, never rounded.
3. **Resolution / orientation / aspect are views**, not independent state — all resolve to one width/height pair in the model.
4. **One dispatch path.** Apply uses `useEngineDispatch` → dispatch facade → local reducer + `octavius_dispatch` → Rust reducer. No direct store writes, no second settings store.
5. **Candidate semantics.** The dialog keeps an ephemeral draft; only Apply dispatches. Cancel dispatches nothing. Validation runs in the model (frontend) and again at the native command boundary.
6. **Portrait default retained.** `1080×1920` everywhere for new/missing/invalid canvas; the old `1920×1080` fallback was removed.

---

## Files changed

**New**
- `apps/editor-ui/src/features/editor/settings/sequence-settings-model.ts` — presets, rational codec, validation (189 lines)
- `apps/editor-ui/src/features/editor/settings/sequence-settings-dialog.tsx` — Sequence Settings UI (252)
- `apps/editor-ui/src/features/editor/settings/project-settings-dialog.tsx` — Project Settings UI (104)
- `apps/editor-ui/src/features/editor/settings/preferences-dialog.tsx` — Preferences UI (180)
- `apps/editor-ui/src/features/editor/settings/app-preferences.ts` — global preference store + migration (129)
- `apps/editor-ui/src/features/editor/settings/index.ts`
- `apps/editor-ui/tests/settings-system.test.ts` — 18 tests
- `rust/engine/crates/octavius-core/src/settings_validation.rs` — native validation (82) + 3 unit tests
- `rust/engine/crates/octavius-core/src/reducer/tests/settings_tests.rs` — 5 tests
- `rust/engine/crates/octavius-app/tests/settings_wire_contract.rs` — 2 tests

**Modified (Octavius only)**
- `apps/editor-ui/src/features/editor/menu-bar.tsx` — enabled File ▸ Sequence Settings / Project Settings, Sequence ▸ Sequence Settings, Edit ▸ Preferences (10 categories), mounted the three dialogs
- `apps/editor-ui/src/features/editor/timeline/timeline.tsx` — snap default read from global preferences
- `apps/editor-ui/src/features/editor/engine/engine-core.ts`, `engine-core/commands.ts`, `engine-core/reducer.ts`, `engine-core/factories.ts`, `engine-core/types/part_01.ts`, `engine-core/types/part_02.ts`, `commands/part_02.ts`, `commands/index.ts`, `selectors/part_01.ts`, `selectors/index.ts`
- `apps/editor-ui/tests/selector-parity.test.ts` — fallback fixture updated to the canonical portrait default (assertions kept strict)
- `rust/engine/crates/octavius-core/src/commands.rs`, `model.rs`, `lib.rs`, `reducer/reduce.rs`, `reducer/tests/mod.rs`
- `rust/engine/crates/octavius-app/src/changed_slices.rs`
- `apps/desktop/src-tauri/src/commands/dispatch.rs` — wire validation before store dispatch

`filmcraft-main/` was not touched. No commit or push was made.

---

## Implemented UI controls

| Menu | Control | Backing |
|---|---|---|
| File ▸ Sequence Settings… / Sequence ▸ Sequence Settings… | resolution preset (5 + custom), aspect preset (16:9, 9:16, 1:1, 4:3, 21:9, Custom), width/height, orientation, frame-rate preset (8), custom fps or `num/den`, PAR num/den, canvas preview, validation errors, Apply/Cancel | `SET_SEQUENCE_SETTINGS` |
| File ▸ Project Settings… | editable project name; read-only project ID, schema version, media counts, root sequence name/canvas/fps/PAR/tracks; explicit single-root-sequence notice | `SET_PROJECT_NAME` + selectors |
| Edit ▸ Preferences ▸ General | restore-preference-defaults action | app-preferences store + theme provider |
| … ▸ Appearance | theme: System / Dark / Light | `next-themes` (existing owner) |
| … ▸ Playback | preview quality: Performance / Balanced / Quality / Full | existing preview-quality store, mirrored into app-preferences |
| … ▸ Timeline | "Snap enabled by default" checkbox | app-preferences + timeline initial snap state |
| … ▸ Keyboard | "Edit shortcuts…" button | existing `KeyboardShortcutsDialog` / `octavius.shortcuts.v1` |
| … ▸ Audio / Media / Memory / Graphics / Labels | explicit "not implemented in this build" text; **no fake controls** | none |

---

## Canonical schemas and validation

`SequenceSettingsValues` (TS): `{ width, height, fps: {num, den}, pixelAspect: {num, den} }`.
Wire command: `{ type: "SET_SEQUENCE_SETTINGS", payload: { width, height, fpsNum, fpsDen, parNum, parDen } }`.
Rust: `EditorCommand::SetSequenceSettings { width, height, fps_num, fps_den, par_num, par_den }` (serde camelCase fields).

Validation rules (identical in `sequence-settings-model.ts` and `settings_validation.rs`):
- width/height: positive integers, ≤ 16,384 per side
- area ≤ 33,177,600 px (8K UHD)
- fps: positive finite rational, both components positive u32, value ≤ 1000
- PAR: positive integers ≤ 1000
- invalid input returns an actionable error and **is never clamped**

`SET_PROJECT_NAME` rejects blank/whitespace names at the reducer boundary.

---

## Persistence and native integration

- Project serialization now carries `timebase` and `pixelAspect` (optional, `serde(default)`), preserving old project files that lack them.
- `loadProjectFromStorage` still spreads the parsed project, so new fields survive hydration; legacy projects fall back to `fps` and square pixels.
- `SET_SEQUENCE_SETTINGS` and `SET_PROJECT_NAME` are not UI-only, so they cross through the existing dispatch facade to `octavius_dispatch`.
- Native validation runs on the raw wire payload before deserialization; invalid commands return `Err(String)` and never reach the store.
- Native reducer writes root-sequence canvas/fps/timebase/PAR. `changed_slices` maps the command to `sequences + ui`; `sequences` is in `RENDER_SLICES`, so the preview snapshot is rebuilt and the next frame uses the new geometry.
- App preferences use `octavius.app-preferences.v2` with per-field safe parsing, version migration from v1, and preservation of unknown keys. Preview quality and shortcuts remain owned by their existing stores.

---

## Verification — exact commands and results

Run from `apps/editor-ui`:

| Command | Result |
|---|---|
| `pnpm --dir apps/editor-ui typecheck` | exit 0 |
| `node --import tsx --test tests/settings-system.test.ts tests/selector-parity.test.ts tests/cold-open-parity.test.ts tests/native-command-scope-contract.test.ts` | 34 tests, 34 pass, 0 fail |
| `node --import tsx --test tests/settings-system.test.ts` (final) | 18 tests, 18 pass, 0 fail |
| `pnpm --dir apps/editor-ui test` (full suite, final) | **3741 tests, 3736 pass, 5 fail** |

The five failures are all in pre-existing files and were not introduced or modified by this work:
`compare-view-contract.test.ts`, `editor-dispatch-authority.test.ts`, `frontend-conventions.test.ts`, `native-audio-transport-contract.test.ts`, `text-native-dispatch-contract.test.ts`.
No assertion was weakened, no test removed or skipped. (Earlier baseline recorded seven failures; the current working tree exhibits five — the difference is pre-existing work, not this change.)

From repository root:

| Command | Result |
|---|---|
| `cargo check --manifest-path rust/engine/Cargo.toml -p octavius-core -p octavius-app` | exit 0 |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core settings_validation` | 3 pass, 0 fail |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core reducer` | 70 pass, 0 fail |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core -p octavius-app -p octavius-vcs` | 85 suites, 1060 tests, 0 fail |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core settings_tests` | 5 pass, 0 fail |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-app --test settings_wire_contract` | 2 pass, 0 fail |
| `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml` (`CARGO_TARGET_DIR=D:\octavius-tauri-target`) | exit 0 (2 pre-existing `private_interfaces` warnings) |

Logs: `C:\Users\jishu\AppData\Local\Temp\opencode\settings-full-tests-final.log`, `settings-cargo-tests.log` (plus earlier targeted runs).

---

## Known limitations / remaining work

1. **Desktop GUI not verified.** The operator must run the critical acceptance test. Source and automated evidence do not establish it.
2. **Unsupported preference categories** (Audio device, Media behaviour, Memory limits, GPU selection, Label colours) intentionally show an explicit unavailable message, not controls.
3. **Unknown project fields are tolerated on read but not re-emitted** by `octavius-core::Project` serde (no `#[serde(flatten)]` catch-all). This is unchanged from before this work; it is documented rather than silently claimed.
4. **Timeline ruler tick ladder remains ms-based.** FPS changes update timecode labels and the frame grid used by frame-step/native transport, but ruler tick spacing does not re-grid to frame boundaries as FilmCraft's does. This is pre-existing Octavius architecture; changing it would be unrelated timeline refactoring.
5. **Legacy `setFps` still clamps 1..120.** The new canonical `setSequenceSettings` path does not clamp. Existing callers (first import, audio toolbar, AI tools) were intentionally left unchanged to avoid unrelated behaviour changes.
6. **Only the root sequence is updated**, matching the current single-root-sequence architecture. Project Settings states this explicitly.
7. **Independent audit not performed** in this session; a separate review is still required before production claims.
8. Previously reported desktop-E2E blockers (overlay/process lifetime) and the five pre-existing TS failures remain outside this task's scope.

**STOP — no commit, push, or unrelated subsystem change was made.**
