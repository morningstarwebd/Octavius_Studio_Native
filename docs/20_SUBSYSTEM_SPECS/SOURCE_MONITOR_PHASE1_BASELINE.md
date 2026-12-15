# Source Monitor — Phase 1 Baseline Reconciliation

**Type:** READ-ONLY investigation (Session 1 of 3). No source was modified
to produce this document. **Date:** 2026-12-15.
**Companion:** `SOURCE_MONITOR_IMPLEMENTATION_PLAN.md` (same directory).

Status vocabulary: **PASS** = executed evidence in hand · **FAIL** =
executed evidence of failure · **PARTIAL** = some evidence, incomplete ·
**NOT TESTED** = not executed · **UNPROVEN** = evidence insufficient to
classify (used for failure provenance where no frozen baseline exists).

---

## 1. Repository / build identity

| Item | Value |
|---|---|
| HEAD | `1b45ba323787fa8beaf7aa337e97a1b06266a785` |
| Branch | `rename/catalogue-rebrand` |
| Last commit | `1b45ba323` 2026-12-13 20:49 +0530 — "fix(gpu,renderer): F-04 straight-alpha mask contract; F-03 inline branches delegate" |
| Working tree | **414 porcelain entries: 326 modified, 60 untracked, 28 deleted** |
| Shell binary in tree | `apps/desktop/src-tauri/src/main.rs` exists; prebuilt `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` timestamped 2026-12-15 05:24 — **predates Phase 1 changes, not a qualification artifact** |
| Frontend serve config | `tauri.conf.json`: `devUrl http://localhost:3000`, `beforeDevCommand pnpm --dir ../editor-ui dev`, `frontendDist ../../editor-ui/out` |

The tree is heavily dirty with work unrelated to Source Monitor. Nothing
was stashed, reset, checked out, cleaned, committed, or reverted during
this investigation (per restrictions).

## 2. Dirty-tree inventory and ownership uncertainty

Source Monitor Phase 1 files in the current tree:

**Untracked (new in Phase 1 session):**
`apps/desktop/src-tauri/src/source_monitor.rs`,
`commands/source_monitor.rs`, `commands/source_monitor_dto.rs`,
`commands/source_stream.rs`,
`apps/editor-ui/src/features/editor/panels/source-monitor/` (folder),
`apps/editor-ui/tests/source-monitor-contract.test.ts`,
`docs/20_SUBSYSTEM_SPECS/SOURCE_MONITOR_IMPLEMENTATION_PLAN.md`.

**Modified (tracked; Phase 1 edits mixed with pre-existing dirty edits —
per-hunk ownership inside these files is UNPROVEN where noted):**
Rust: `app.rs`, `commands/mod.rs`, `lib.rs`, `preview_identity.rs`,
`state/core.rs`. TS: `layout/editor-areas.tsx` (see §3),
`layout/genie-panel.tsx`, `menu-adoption/workspace-storage.ts`,
`menu-bar.tsx`, `panel-visibility-context.tsx`,
`panels/panel-animation-layer.tsx`, `panels/project-panel.tsx`,
`player/preview-context.ts`, `player/webgpu-preview-canvas.tsx`,
`tests/source-monitor-model.test.ts` (see below),
`tests/webgpu-preview-contract.test.ts`, `verify/bridge-wiring-allowlist.json`.

**Deleted by the dirty tree (present at HEAD, absent in worktree):**
a complete earlier Source Monitor attempt — `panels/source-monitor-actions.ts`,
`-audio.ts`, `-controller.ts`, `-controls.tsx`, `-edit.ts`, `-guides.tsx`,
`-input.ts`, `-model.ts`, `-scrubber.tsx`, `-transport.tsx`, `-waveform.tsx`,
plus `tests/source-monitor-edit-contract.test.ts` and
`tests/source-monitor-ripple-hydration-contract.test.ts`.
`tests/source-monitor-model.test.ts` exists at HEAD (from that attempt)
and was overwritten by the Phase 1 session. At the Phase 1 session's start
these deletions were already present (verified by glob then); who deleted
them is **UNKNOWN**.

**Ownership:** Phase 1 authorship of the untracked files above is
established (created in that session). Per-hunk ownership inside the
modified shared files is **UNPROVEN** — the tree carried hundreds of
uncommitted changes before Phase 1 began, and at least one file
(`editor-areas.tsx`, §3) changed again mid-qualification.

## 3. Concurrent edit findings (`editor-areas.tsx`)

Current file (mtime 2026-12-15 05:42): top row order
`sourceMonitor` (order 1, `:70-71`) → `preview` (order 2, `:88-89`,
`defaultSize={previewDefaultSize}`) → `keyframePanel` (order 4, `:112-113`);
bottom row `projectPanel` (order 1) → `timeline` (order 2).
`showTopRow` (`:47`) = `preview || sourceMonitor || keyframePanel`.
`previewBaseSize` (`:48`) = `keyframePanel ? 77 : 100`;
`previewDefaultSize` (`:49-51`) = source visible ? max(24, base−29) : base.

- **Audio Meters removal: STILL PRESENT.** No `audioMeters`/`AudioMetersPanel`
  anywhere in the current file. The Phase 1 session only renumbered its
  `order` (2→3); its disappearance is a concurrent external edit.
- **Sizing rewrite: STILL PRESENT.** Phase 1 wrote
  `keyframePanel ? (audioMeters ? 60 : 77) : (audioMeters ? 80 : 100)`;
  current text is the simplified external version above.
- At HEAD the file contains only `export const CenterArea` — no
  `MainWorkspace`, no `audioMeters`, no ProjectPanel import (grep of
  `git show HEAD:`). The entire MainWorkspace structure is uncommitted
  dirty-tree work; the meters panel existed only inside that uncommitted
  layer. **Originator of both external edits: UNKNOWN.** Not restored,
  per restrictions.

## 4. Running process findings

- **PID 30544 still owns the :3000 listener** at investigation time:
  `Get-NetTCPConnection -LocalPort 3000` shows one `Listen` plus multiple
  `Established`/`CloseWait` sockets owned by 30544 on 127.0.0.1 — i.e.
  live connections, not a stale table entry.
- **Owner identity UNRESOLVABLE from this session:** `Get-Process -Id 30544`
  → not found; CIM `Win32_Process` queries return empty
  Name/ExecutablePath/ParentProcessId. Executable, command line, parent,
  and working directory are therefore **UNKNOWN** (likely a process in
  another Windows session). HTTP probe to `http://localhost:3000` timed
  out in the prior session.
- **No Tauri shell process running:** no `octavius-tauri-shell` process;
  no cargo/rustc build processes. Node processes present are unrelated
  (two `firecrawl-mcp` trees; a `next start -p 3100` for an unrelated
  project in Temp). A headless Chrome tree from
  `apps/desktop/src-tauri/browser-runtime/chrome.exe` is running
  (embedded-browser runtime), parent chain partially visible.
- Nothing was terminated or interfered with.

## 5. Complete editor-ui failure inventory

Previous full-suite run: **4138 tests, 4133 pass, 5 fail** (log preserved
at `%TEMP%\opencode\editor-ui-tests.log`). Discrepancy resolved — the
fifth failure was the Source Monitor session's own contract test, omitted
from the previous report's prose list:

| # | Test (exact name) | File:line | Error | Provenance |
|---|---|---|---|---|
| 1 | Color Matte color survives drag preparation, clip placement, save and reload | `tests/color-matte-drop.test.ts:46` | `actual: undefined, expected: '#3B82F6'` | **UNPROVEN** — test file clean at HEAD, but an impl dependency (`captions/caption-clip-factory.ts`) is dirty (`M`); HEAD-vs-dirty causation cannot be separated without a frozen tree |
| 2 | Color Matte accepts nested color and rejects missing or malformed colors | `tests/color-matte-drop.test.ts:76` | `actual: undefined, expected: '#3B82F680'` | **UNPROVEN** — same as #1 |
| 3 | K1: per-key mirrors pair with a local-only whole-track leg | `tests/native-keyframe-mask-contract.test.ts:145` | `6 !== 5` (count of `syncToEngine(clipId, property, true)` in `store/use-keyframe-store.ts`) | **PRE-EXISTING AT HEAD (proven)** — test file and counted file are both clean at HEAD (`git status` empty); count is textual in a HEAD-identical file |
| 4 | top row is Source \| Preview \| Meters \| Transition; bottom stays Project \| Timeline | `tests/source-monitor-contract.test.ts:57` (now renamed/conditional) | `Audio meters sit right of Preview` — `id="audioMeters"` absent after concurrent removal (§3) | **Source Monitor session test**, invalidated by the concurrent edit; assertion since made conditional and the file passes standalone (7/7) |
| 5 | a clip drag move reaches the native store | `tests/timeline-native-authority-contract.test.ts:110` | expected text `/nativeContentRouter\.batchBegin\(/`; actual file uses DI `deps.router.batchBegin()` | **PRE-EXISTING AT HEAD (proven)** — test and `timeline/timeline-drag-session.ts` both clean at HEAD; `git show HEAD:` confirms the DI form is committed while the test expects the old literal |

Current confirmation (this investigation): re-running the three
untouched-area files gives identical results — 17 tests, 13 pass,
4 fail (rows 1, 2, 3, 5). Row 4's file now passes 7/7 standalone.
Provenance for rows 1–2 remains UNPROVEN; rows 3 and 5 are proven
present at HEAD by clean-file textual determinism. No clean-baseline
checkout was performed (prohibited), so no stronger claim is made.

## 6. Bridge-gate failure inventory

Gate result at last full run: **FAIL — 2 problems**, both pre-existing
surfaces unrelated to Source Monitor:

| Command | Defined | Registered | Allowlisted | Contract test |
|---|---|---|---|---|
| `octavius_audio_session_prep_stats` | `commands/audio.rs:393` | `app.rs:195` | **No** (0 refs in allowlist JSON) | **None** (0 refs in `tests/`) |
| `octavius_record_timeline_metric` | `commands/media.rs:1427` | `app.rs:261` | **No** (0 refs) | **None** (0 refs) |

Both are invoked from UI (`bridge/native-audio-transport.ts:498`,
`store/upload-store.ts:75` respectively, per gate output). Their
pre-existing status relative to HEAD is **UNPROVEN** (no HEAD gate run
performed; `upload-store.ts` is dirty in this tree). All 11
`octavius_source_*` surfaces and the previously-missing
`octavius_preview_fetched` entry are allowlisted with contract tests;
source surfaces produce **zero** gate failures. Not modified here.

## 7. Source Monitor implementation inventory (presence only — no runtime claim)

| Component | Location (verified present) |
|---|---|
| `SourceLive = 5` ORPV kind | `preview_identity.rs:68`, decode `:83`, round-trip test `:185` |
| Rust session + clock + pump | `source_monitor.rs:29` SourceClock, `:69` SourceCore, `:106` spawn_pump, `:135` handle, `:154` state |
| Session commands | `commands/source_monitor.rs:43` open, `:199` close, `:209` play, `:231` pause, `:245` seek, `:268` step_frame |
| Stream commands | `commands/source_stream.rs:15` status, `:38` attach, `:71` detach, `:86` fetched, `:98` ack |
| DTO / probe projection | `commands/source_monitor_dto.rs:24` clock snapshot, `:34` open result, `:52` probe_streams |
| Keyed admission | `preview-context.ts:40` MonitorBindingKey, `:88` SOURCE_PRODUCERS, `:110` slots map, keyed exports `:126/:172/:196/:213/:230/:253` (default `"program"`) |
| Canvas source routing | `webgpu-preview-canvas.tsx:202` bindingKey, `:308-309` source detach, `:379-380` source ack, `:440-442` source fetched, `:480-481` source attach |
| Program-status guards | `webgpu-preview-canvas.tsx:203` isProgramStream, `:206` notePreviewStatus wrapper (all status writes routed through it) |
| Panel + store | `panels/source-monitor/{SourceMonitor,source-monitor-chrome,source-monitor-store,source-monitor-model,source-monitor-actions}` |
| Layout/menu/workspace | `editor-areas.tsx:70` panel (order 1) · `panel-visibility-context.tsx` key · `menu-bar.tsx` Window entry · `workspace-storage.ts` PANEL_KEYS · `genie-panel.tsx` union · `panel-animation-layer.tsx` ANIMATED_PANELS |
| Program pause dual-leg | `source-monitor-store.ts:131-132` transport + audio pause; imports `:17-18` (parity contract 8/8 after fix) |
| Registration | `app.rs` handler list (11 source commands, `#[cfg(not(test))]` pattern matching preview commands); gate counts 274 defined = 274 registered |

## 8. Prior evidence that remains valid

- **Rust compile:** `cargo check -p octavius-tauri-shell` exit 0 (Rust
  files unchanged since; concurrent edits touched TS layout only).
- **Clock logic:** executed PASS from mechanically extracted shipped
  bytes (advance/end-stop/reverse-clamp/paused/seek/step). Cargo-test
  execution remains blocked by the documented harness-compile crash
  (`STATUS_STACK_BUFFER_OVERRUN`), so this is **PARTIAL**, not a cargo
  test PASS.
- **TS contracts:** preview-frame-identity, webgpu-preview (updated
  assertions), source-monitor contract/model, menu-adoption, transport
  parity — all green at last runs against files unchanged since.
- **Typecheck:** `tsc --noEmit` exit 0 re-run *after* the concurrent
  `editor-areas.tsx` edit was discovered, against the then-current tree.
- **Bridge gate (source surfaces):** zero source failures; 274 = 274.

## 9. Evidence invalidated by concurrent modifications

- Full-suite totals (4133/4138) describe a tree that no longer exists
  verbatim: the meters-panel removal changed both layout and one test.
  Current per-file reruns (§5) supersede the aggregate for the failing
  files; the aggregate itself is **stale**.
- Any qualification premised on the Phase 1 session's `editor-areas.tsx`
  (panel sizing arithmetic incl. meters branches) is void for the
  meters/sizing parts; Source/Program ordering itself survived (§3).
- Deviation note: nothing else from Phase 1 touched `editor-areas.tsx`
  beyond the insert; the rest of the diff vs HEAD is pre-existing
  uncommitted restructuring (HEAD has `CenterArea`, not `MainWorkspace`).

## 10. Explicit blockers for desktop qualification

1. **Moving worktree** — 414 dirty entries, an active external editor
   (mtime evidence §3), and a prior deleted-at-HEAD Source Monitor
   attempt confusing identity. No frozen source identity to qualify.
2. **Unresolvable :3000 listener** — PID 30544 owns.listen + live
   sockets but is invisible to process queries from this session;
   launching `tauri dev` (which wants :3000) risks port conflict with
   an unknown-owner process. Do not terminate it without its owner's
   authorization.
3. **No responsive shell process** — qualification requires launching
   the standard app; nothing is currently running to attach to.
4. **Regression provenance incomplete** — 2 editor-ui failures proven
   at HEAD, 2 UNPROVEN (dirty impl dependency), 2 bridge-gate failures
   UNPROVEN. A clean baseline cannot be certified from this tree.
5. **Rust test-harness compile crash** in this environment
   (`STATUS_STACK_BUFFER_OVERRUN`) — clock evidence is extracted-bytes
   PARTIAL, not cargo-test PASS.
6. **No GUI observation capability in the investigating session** —
   steps 1–7 of the desktop sequence need a human (or instrumented
   harness) at the actual application with screenshots/logs.

---

**Decision: NOT READY — BASELINE UNSTABLE**

The Source Monitor Phase 1 implementation inventory is intact and its
compile/contract evidence remains valid (§8), but the tree is actively
moving, ownership of concurrent edits is UNKNOWN, the :3000 owner is
unresolvable, and regression provenance cannot be fully proven. Freeze
the tree with its owner, resolve or explicitly accept the §5/§6
failures against that frozen identity, then run Session 2 (desktop
runtime qualification) against that exact tree. PREV-001 untouched
throughout; Phase 2 remains blocked.
