# Feature-capability registry — React editor

Date: 2026-11-27
Source of truth for **what the React editor actually supports**, so the UI never
advertises a capability that has no command, model, or renderer underneath it.
Companion documents: `docs/MISSING_PIECE.md` (implementation record, §4 / §9 /
§12) and `docs/BASELINE_TEST_FAILURES.md` (the seven unrelated failing tests).

## Status vocabulary

| Status | Meaning |
|---|---|
| **Implemented and available** | Real command/state/file output, wired to a production click path, with unit and source-path evidence. |
| **Implemented with limitations** | Real behaviour, but the supported scope is narrower than the donor's; the limitation is stated in the UI or here. |
| **Disabled pending subsystem activation** | The required subsystem exists but is switched off / gated; enabling it is a configuration or decision, not new architecture. |
| **Unsupported by current engine** | The entity, command, renderer, or IPC the feature needs does not exist. A menu row for it would be fake. |
| **Planned but not implemented** | Agreed work with no implementation yet. |

Verification is tracked separately using the project's eight states:
`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested ·
Independently audited · Deferred · Not implemented`.
**An independent audit PASS is not E2E and not production readiness.** No row in
this registry is marked `E2E-tested` yet.

## 1. Implemented and available

All rows below are wired to real commands/dialogs/file output and are covered by
`tests/menu-adoption.test.ts` + `tests/menu-adoption-surfaces.test.ts` (23/23)
and an independent source audit. None has been exercised through the desktop
application.

| Area | Feature | Evidence |
|---|---|---|
| File | New Project…, New Sequence…, Add Track… (5-section modal), Save a Copy…, Save All | `menu-adoption/dialogs.tsx`, `useMenuAdoptions.tsx` |
| File | Get Media File Properties for Selection…, Project Settings… | notice with real metadata; 3-tab settings dialog |
| File | Export EDL…, Export Final Cut Pro XML… | `menu-adoption/interchange.ts`, Blob download |
| Edit | Paste Attributes…, Remove Attributes…, Ripple Delete, Select All Matching, Find Next | canonical commands only (no `details.label` shortcuts) |
| Edit | **Paste Insert** (`Ctrl+Shift+V`) | `menu-adoption/edit-commands.ts`: shifts downstream clips and linked partners at/after the playhead, then adds copies in one ordered batch |
| Clip | Rename…, Make Subclip…, Speed/Duration…, Time Interpolation ▸, Audio Gain…, Extract Audio, Scale to Frame / Fit to Frame / Fill Frame | real `UPDATE_CLIP` / `setPlaybackRate` / linked audio-clip creation; fails closed on locked tracks and invalid ranges |
| Sequence | Sequence Settings…, Add Edit, Add Edit to All Tracks, Extract, Close Gap, Go to Gap ▸ | lane-local ripple planner; mark/selection range honoured |
| Sequence | **Snap in Timeline** (`S`) | shared store drives menu checkmark, timeline magnet and drag snapping |
| Sequence | **Apply Video Transition…** (`Ctrl+D`) | searchable picker → real `APPLY_TRANSITION` with pre-minted id, BETWEEN/OUT placement, donor duration and params |
| View | Playback Resolution, Toggle Program Guides, Full Screen | real preview-quality/guides commands |
| Window | Workspace Save / Reset / Load / Delete | validated localStorage snapshots of panel visibility + workspace id |
| Tools | Shortcut Export… / Import… | JSON preset files, token validation, explicit conflict reporting |
| Tools | Preferences… | Project Settings, guides, auto keyframe, quiet perf mode, playback resolution |
| Project panel | `≡` menu: Find, New Search Bin, Sort (name/type/duration/size + Descending), Metadata Display | `panels/project-panel-menu-model.ts`; state used by list **and** grid rows |
| Dock panels | Right-click: Focus, Maximize/Restore, Hide | `menu-adoption/panel-menu.tsx`, `layout/resizable-panel-wrapper.tsx` |

## 2. Implemented with limitations

| Feature | What works | Exact limitation |
|---|---|---|
| Snap to Clip Edges (`View`) | Toggles `ui.guides.snapToGuides`; Moveable `snappable` follows it. | It snaps to **clip-edge guidelines**, not to drawn composition-guide lines. The row was renamed from "Snap to Guides" and carries a tooltip saying composition guides are overlays only. |
| Paste Insert | Ripple-inserts clipboard at the playhead in one batch. | Refuses a straddling playhead, locked or missing destination tracks, and linked partners starting before the playhead. Complex linked arrangements still need real-app verification. |
| Apply Video Transition… | Creates a first-class transition object. | Actual transition rendering and export have not been verified; only command creation is tested. |
| EDL export | Deterministic CMX3600-style cut list (reel, channel, source/record timecodes). | Generated text only; not yet opened in an external NLE. No AAF/OMF. |
| FCPXML export | Populated document with format/asset resources, rational durations and clip items. | Generated text only; not yet schema-validated or opened in an external NLE. Media references are best-effort from clip details. |
| Workspace persistence | Saves/restores panel visibility + workspace id; validates stored keys; reports storage failure. | **Split sizes are not restored** — the layout library does not expose them. |
| Shortcut presets | Export/import JSON; invalid combos and conflicts are reported; absent ids keep current bindings. | Cross-version compatibility untested. |
| Preferences | Five real settings as listed above. | The donor's 15-page Preferences has no backing setting for most pages; those pages are not exposed. |
| Project panel Search Bins | Real query filtering and sorting. | Behaviour on large projects is unverified. |
| Dock context menu | Focus / maximize / restore / hide. | Focus and maximize lifecycle needs real-app verification. |

## 3. Disabled pending subsystem activation

| Feature | Why it is off | What would turn it on |
|---|---|---|
| Revert / Recover Unsaved Changes | Both TS and native VCS kill switches are `false`. | An explicit decision to enable VCS, then a real recovery command. |
| Scopes colour-space / clamp (native path) | Rust scope command hardcodes Rec.709. | Rust IPC change to pass colour-space/clamp settings. |
| Legacy Titler | Obsolete donor tool; host uses the Text panel. | A deliberate port decision, not a missing handler. |

## 4. Unsupported by current engine

Every row here is a **disabled menu row with a capability-specific tooltip**.
Do not implement these as superficial workarounds.

| Feature | Missing dependency |
|---|---|
| Shape Rectangle / Ellipse | No vector render layer; `Clip.type "shape"` is an invisible carrier in this host. |
| Lift | Ripple planner displaces retained fragments and does not partition keyframes. |
| Nest / Make Subsequence | No nested-sequence entity and no sequence-creation command. |
| Join Through Edits / Synchronize | No range-join or timecode-align command; `linkClips` only tags a group id. |
| Edit Original / Reveal in Project | No native IPC command to open or reveal a source path. |
| Frame Hold Options | No source-frame-lock field in the clip model or renderer. |
| AAF / OMF | Binary interchange formats; no serializer exists in the host. |
| Project Manager collect / consolidate | No native media-copy command. |
| Multi-camera / proxies / remix / transcript | No commands, panels, or stores exist for these subsystems. |
| Graphics align / distribute / arrange | No commands exist. |
| Import as Image Sequence | No unpack / per-frame ingest pipeline. |
| Workspace split-size restore | Layout library does not expose split sizes. |

## 5. Planned but not implemented

| Item | Status |
|---|---|
| Real desktop (Tauri) E2E interaction for every row in §1 | **Attempted and FAILED as a gate** — see §6 and `docs/DESKTOP_E2E_VERIFICATION.md`. Launch only passed; native IPC and media import failed; all 23 checklist cases BLOCKED. |
| Undo/redo verification for newly added commands | Not demonstrated. |
| Transition rendering and export verification | Not demonstrated. |
| EDL/FCPXML validation in external editing software | Not demonstrated. |
| Native GPUI menu port | Separate application; unchanged by either React batch. |

## 6. E2E feasibility in this environment, and the manual checklist

**E2E gate executed 2026-11-27 (evidence-backed).** Result: **NOT PASSED**.
Full record: `docs/DESKTOP_E2E_VERIFICATION.md`.

- The documented launch (`pnpm --dir apps/desktop dev` → `tauri dev`) is BLOCKED:
  a fresh shell build fails because `whisper-rs-sys` bindgen cannot find
  `libclang.dll`; no such DLL exists on this host.
- An existing prebuilt shell was launched against the repo dev server. The
  window opened and the React UI rendered (launch PASS **only**).
- Native IPC is non-responsive: `octavius_ping`, `octavius_project_hydrate`,
  `octavius_undo_redo_state`, `octavius_dispatch`, `octavius_assets_init` and
  `octavius_render_frame` all time out after 60 s, with Tauri callback-id errors
  and failed preview scrubs. **FAIL.**
- Media import hangs in the embedded-browser flow ("Starting the browser…" →
  "Waiting for the page to respond…"), so no clips could be created. **FAIL.**
- Consequently all 23 checklist cases below are BLOCKED; 0 are PASS or FAIL.
  Counts: PASS 1 (launch), FAIL 2, BLOCKED 27.

**Recovery follow-up (same day):** `docs/NATIVE_RUNTIME_RECOVERY_REPORT.md`.
The build blocker was resolved by installing the exact `libclang 18.1.1` DLL at
the pre-configured `LIBCLANG_PATH`; a fresh shell built from the current tree
(SHA-256 `6EA911E4…49B`). On that fresh executable the six listed native commands
show no timeouts or callback errors, dispatch increments the authoritative
revision (`rev=1->2`) and `octavius_render_frame` completed in 67.7 ms. Native
health exit gate: 5/7 verified. **No capability row is upgraded to `E2E-tested`**:
GUI input is blocked by a harness overlay, so no user-driven interaction or
persistence round-trip was performed. The original E2E report stays historical.

Manual checklist for the desktop application (run in priority order):

1. **Timeline editing** — enable the magnet; drag clips against other clips and
   the playhead; test clip-edge snapping independently; apply a transition
   between clips; undo/redo it; Paste Insert with linked A/V partners; locked and
   invalid destination tracks.
2. **Persistence** — save a custom workspace; restart the app and reload it;
   test reset and delete; import/export shortcut presets; feed malformed JSON
   and conflicting shortcuts.
3. **Project management** — create and filter a Search Bin; sort by each
   metadata field; check metadata in list and grid; dock focus, maximize,
   restore and hide.
4. **Interchange** — export a representative EDL and FCPXML; open both in a
   compatible external editor; verify clip positions, durations, media
   references and transitions.

Record observed results against this checklist; a passing unit suite does not
substitute for it.

## 7. Rules for keeping this registry honest

1. A menu row may be enabled only when a real command, state mutation, or file
   output exists behind it. Never enable a row to make the menu look complete.
2. Every disabled row carries a tooltip naming the **actual dependency**, matching
   §3/§4 of this registry.
3. When a subsystem becomes real, move the row from §3/§4 to §1/§2 in the same
   change that enables it — not afterwards.
4. Re-state verification level honestly. Unit + audit PASS does not upgrade a row
   to `Integration-tested` or `E2E-tested`.
5. The seven failures in `docs/BASELINE_TEST_FAILURES.md` are not part of this
   registry and must not be "fixed" by weakening expectations.
