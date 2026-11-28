# MISSING PIECE — React editor menu/context adoption: complete record and audit

**Created:** 2026-11-27
**Scope:** `apps/editor-ui` (React editor, tagged **R**). The native GPUI port (**G**) and the FilmCraft donor (**F**, `filmcraft-main/`) were surveyed but **not modified** by this work.
**Companion documents:** `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/12_MENU_ADOPTION_PLAN.md` (full gap plan, §10 points here) and `docs/DECISIONS.md`.

---

## 1. Why this document exists

The owner asked: *adopt everything that is missing in the React editor, with proper functioning and UI — every single piece of detail and an audit.* This is the complete record of what was missing, what was added, every file, every menu row, every dialog, every command, every test, every audit finding, and what is still not done.

**One rule governed the work:** a row is never faked. If the host engine cannot perform the operation, the row is disabled with a reason that names the missing capability. No "notice-only" stubs were added.

### 1.1 Status vocabulary

| State | Meaning |
|---|---|
| **Implemented** | Code exists and is connected to a production click path. |
| **Wired** | Click dispatches a real `EditorCommand` or opens a working dialog. |
| **Disabled with reason** | Row is greyed; `tooltip` names the missing subsystem. |
| **Deferred / OOS** | Not adopted in this batch (listed in §9). |
| **Unit-tested** | Covered by `tests/menu-adoption.test.ts`. |
| **Source-path checked** | Production call path verified by source assertion. |
| **E2E-tested** | Click/hover/driver run — **not done** for this batch. |
| **Independently audited** | Done: two audit rounds; final verdict **PASS WITH FINDINGS** (§8). |

---

## 2. What was missing before this work (the baseline)

Source: `12_MENU_ADOPTION_PLAN.md` §3–§6 and `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/08_MENUS_TOOLBARS.md`.

| Surface | Before |
|---|---|
| NAV bar | Logo, Undo/Redo, 9 menu headers, 4 workspace pills, VCS strip, Save Version, History, Agent X, Export popover (MP4/JSON). Mostly wired; `ResizeVideo` dead code, `handleCreateProject` empty stub. |
| Menu bar | 9 headers; ~50 hard-disabled rows; File ▸ New had only one live row (`Add Track…`); Clip Speed/Duration was a notice-only stub; Sequence ▸ Add Tracks created one V track instead of opening the modal; Delete Tracks gated on clips not tracks. |
| Clip context menu | 28 rows; `Paste Attributes…`, `Remove Attributes…`, `Synchronize`, `Make Subsequence`, `Fill Frame`, `Adjustment Layer` disabled; `Nest…` was an enabled no-op; no F-only rows (Edit Original, Frame Hold group, Reveal in Project, Join Through Edits, Time Interpolation). |
| Track context menu | 4 rows + separator, all wired in R. |
| Add Track | 5-section modal already existed, but several menu paths bypassed it; `Before First Track` placement absent. |
| Dialogs | No Preferences, Project Settings, Paste/Remove Attributes, Audio Gain, About, System Requirements, User Guide, or New Project/Sequence dialog. |

**FilmCraft-only capabilities identified:** 15-page Preferences, 14-item File ▸ New, interchange exporters, Paste Insert/Attributes, Select All Matching, Ripple Delete, Sequence edit algebra (`Add Edit`, `Lift`, `Extract`, `Close Gap`, `Go to Gap`), split/range markers, graphics align/arrange, View resolution/magnification, workspace save/edit, 20+ panel rows, `Frame Hold Options`, `Reveal in Project`, `Join Through Edits`, `Multi-Camera`, and ~40 secondary context menus.

---

## 3. Every file created or modified

### 3.1 New files

| File | Lines | Responsibility |
|---|---:|---|
| `apps/editor-ui/src/features/editor/menu-adoption/plan.ts` | 135 | Types (`ClipRef`, `TrackRef`, `AdoptionContext`, `AdoptedMenuItem`, `AdoptionSection`), `mergeAdoptedMenus`, `gapRegions`, re-export of `buildAdoptionSections`. |
| `.../menu-adoption/catalog.ts` | 284 | Declarative catalogue: 18 sections with exact labels, order, shortcuts, gates, tooltips (`buildAdoptionSections`). React-free. |
| `.../menu-adoption/actions.ts` | 330 | Pure command builders: split, mark, extract, close-gap, goto-gap, clear marks, scale/fit/fill, interpolation, audio gain, subclip, extract-audio, attributes, text/caption creation. |
| `.../menu-adoption/dialogs.tsx` | 217 | `DialogShell`, `NewProjectDialog`, `ProjectSettingsDialog`, `AttributesDialog`, `AudioGainDialog`, `PreferencesDialog`, `SimpleInfoDialog`. |
| `.../menu-adoption/adoption-dialogs.tsx` | 116 | `DialogState` union + `AdoptionDialogs` host: exclusive dialog rendering and confirm/dispatch wiring. |
| `.../menu-adoption/useMenuAdoptions.tsx` | 311 | `useMenuAdoptions()`: store snapshot → gates → `run(id)` switch → real commands; builds `sections`, `toView`, `dialogs`. |
| `.../menu-adoption/index.ts` | 4 | Barrel exports. |
| `.../timeline/clip-context-adoption.ts` | 66 | `AdoptedClipActions` + `adoptedClipRows()`: clip-context rows, React-free. |
| `.../timeline/useClipAdoptionActions.tsx` | 75 | Wires adopted clip rows to commands and the attributes dialog. |
| `apps/editor-ui/tests/menu-adoption.test.ts` | 305 | 18 node:test cases: catalogue, merge purity/order, command builders, production call paths. |

### 3.2 Modified files

| File | Lines now | Change |
|---|---:|---|
| `.../features/editor/menu-bar.tsx` | 1174 | Imports + calls `useMenuAdoptions` and `mergeAdoptedMenus`; renders `{dialogs}`; W0.1 Add Tracks opens modal; Delete Tracks gated on tracks; store tick for fresh gates; passes project name/name setter. |
| `.../features/editor/navbar.tsx` | 700 | Passes `projectName` and `onProjectNameChange` to `MenuBar`. |
| `.../timeline/clip-context-menu.tsx` | 346 | New `adopted` prop, `tooltip` on rows, adopted rows inserted in their FilmCraft groups. |
| `.../timeline/timeline-context-menu-manager.tsx` | 407 | Calls `useClipAdoptionActions`, passes `adopted`, renders `adoptionDialogs`. |
| `docs/10_UI_PORT_ATLAS/CODE_PORT_ATLAS/12_MENU_ADOPTION_PLAN.md` | 418 | Added §10 implementation report and corrections. |
| `docs/DECISIONS.md` | — | Two decision records (scope; no-fake rule + verification). |

### 3.3 Line-limit compliance

Repo rule: 1–320 compliant, 321–400 warning, >400 requires exception.

- All new files except `actions.ts` (330) are ≤320. `actions.ts` is in the **warning band** and was reviewed: it is one cohesive responsibility (pure command builders) with no arbitrary split candidate that would improve clarity.
- Pre-existing over-limit files were not extended structurally: `menu-bar.tsx` 1174, `navbar.tsx` 700, `clip-context-menu.tsx` 346, `timeline-context-menu-manager.tsx` 407 (all grandfathered; diffs are 58 / 2 / 27 / 8 lines respectively).

---

## 4. Exact menu rows adopted (verbatim, in order)

`catalog.ts` produces 18 insertion sections. `mergeAdoptedMenus` inserts after the named anchor (or replaces it), removes dead rows with identical labels, and adjusts indices so order is stable. Disabled rows below always carry a specific tooltip.

### 4.1 File

| Section / anchor | Rows | Shortcut | Gate / exact UX |
|---|---|---|---|
| `New` (replace) | `New ▸` → `Project…`, `Sequence…`, separator, `Add Track…` | `Ctrl+Alt+N`, `Ctrl+N`, — | Project/Sequence open New Project dialog; Add Track opens the 5-section modal. |
| after `Save As…` | `Save a Copy…`, `Save All` | `Ctrl+Alt+S`, — | Save a Copy picks a path and saves without changing the current path; Save All calls the existing Save handler. |
| `Get Media File Properties` (replace) | `Get Media File Properties for Selection…`, `Project Settings` | `Ctrl+Shift+H`, — | First is disabled without a selected clip and shows a notice with name/type/track/duration; second opens the 3-tab Project Settings dialog. |

### 4.2 Edit

| Rows | Shortcut | Gate / exact UX |
|---|---|---|
| `Paste Insert` | `Ctrl+Shift+V` | **Disabled** — "Paste Insert needs ripple-aware placement; this build pastes at the playhead (use Edit > Paste)". |
| `Paste Attributes…` | `Ctrl+Alt+V` | Requires clipboard **and** selected clip; opens the 5-checkbox Attributes dialog. Tooltip distinguishes the two blockers. |
| `Remove Attributes…` | — | Requires selected clip; same dialog in remove mode (resets to identity/defaults). |
| `Ripple Delete` | `Shift+Delete` | Requires selection; dispatches one `RIPPLE_DELETE` with the mark/selection range. |
| `Select All Matching` | — | Requires active clip; selects every clip of the same type. |
| `Find Next` | — | Opens the existing `Find Clips (Ctrl+F)` dialog. |
| `Preferences…` (replaces 10 dead rows) | `Ctrl+,` | Opens real Preferences dialog with working toggles (Project Settings, Guides, Preview Quality). |

### 4.3 Clip

| Rows | Shortcut | Gate / exact UX |
|---|---|---|
| `Rename…` | — | Prompt → canonical `UPDATE_CLIP { name }`. |
| `Make Subclip…` | `Ctrl+U` | Requires a marked range **inside** the clip; creates a copy with source trim shifted by the range delta; fails closed if trim metadata is missing or range is invalid. |
| `Speed/Duration…` (replaced stub) | `Ctrl+R` | Prompt 0.1–4 → real `setPlaybackRate` (was a notice-only stub). |
| `Time Interpolation ▸` | — | `Frame Sampling`, `Frame Blending`, `Optical Flow` → `details.timeInterpolation` via `updateDetails`. |
| `Audio Gain…` | `G` | Audio clips only; slider 0–200% → canonical `details.volume`. |
| `Extract Audio` | — | Video clips only; creates a real audio companion (`volume:100`, `audioSourceType:"extracted"`, empty effects) on an **unlocked** audio lane and links it to the source. Fails explicitly if no unlocked lane. |
| `Scale to Frame Size`, `Fit to Frame`, `Fill Frame` | — | `cover`, `contain`, centred-cover transform (translation in canvas pixels). |

### 4.4 Sequence

| Rows | Shortcut | Gate / exact UX |
|---|---|---|
| `Sequence Settings…` (replaced stub) | — | Opens Project Settings dialog (name, canvas, fps). |
| `Add Edit` | `Ctrl+K` | Splits the active clip strictly inside its displayed range at the playhead. |
| `Add Edit to All Tracks` | `Ctrl+Shift+K` | Splits every clip containing the playhead. |
| `Lift` | `;` | **Disabled** — "needs a range-edit command with keyframe partitioning; use Ripple Delete or Extract". |
| `Extract` | `'` | One `RIPPLE_DELETE` on the mark/selection range (engine planner handles trims and splits). |
| `Close Gap` | — | Detects lane-local gaps; all gaps of one lane in **one** planner pass scoped to that lane only. |
| `Go to Gap ▸` | `Next in Sequence Shift+;`, `Previous in Sequence Ctrl+Shift+;` | Moves playhead to the nearest gap edge; notice if none. |
| `Snap in Timeline` | `S` | **Disabled** — use the magnet button in the timeline header. |
| `Apply Video Transition` | `Ctrl+D` | **Disabled** — choose a transition from the Transitions panel. |

### 4.5 Markers

`Mark Clip X`, `Mark Selection /`, `Clear In`, `Clear Out`, `Go to In`, `Go to Out`, `Add Range Marker Ctrl+Shift+M`, `Add Chapter Marker…` — each disabled with a specific reason when its precondition is absent. Range markers carry `timeMs` and `endTimeMs`; chapter markers are placed at the playhead.

### 4.6 Graphics & Titles

`New Layer ▸ Text Ctrl+T` (creates a real text clip/track), `Rectangle`/`Ellipse` (**disabled** — vector render layer absent), `Legacy Titler` (**disabled**), `Add Caption at Playhead Ctrl+Alt+C` (creates a caption clip at the playhead).

### 4.7 View

`Show/Hide Guides` → `SET_GUIDES { visible: !ui.guides.visible }` (toggles both ways); `Snap to Guides` (**disabled** — configured in Guides popover); `Playback Resolution ▸ Full, 1/2, 1/4` → real persisted `setPreviewQuality` (`full`, `quality`, `balanced`).

### 4.8 Help

`User Guide`, `System Requirements`, `About` → `SimpleInfoDialog` (guide shortcut list; runtime/native-shell facts; About with About/Contributors/Models tabs).

### 4.9 Clip context menu (adopted rows)

| Row | State | Exact behaviour |
|---|---|---|
| `Paste Attributes...` | Wired | Opens the Attributes dialog and dispatches selected attribute commands from the clipboard clip. |
| `Remove Attributes...` | Wired | Same dialog in remove mode (transform/opacity reset to identity, label cleared, volume 100, effects `[]`). |
| `Time Interpolation ▸` | Wired | Three modes → `details.timeInterpolation`. |
| `Fill Frame` | Wired | Centred-cover transform. |
| `Edit Original` | **Disabled with reason** | External-editor integration is not wired. |
| `Reveal in Project` | **Disabled with reason** | Project-panel reveal is not wired. |
| `Join Through Edits` | **Disabled with reason** | Needs a range-join command; use Merge Clips for adjacent clips. |
| `Frame Hold Options...`, `Nest...`, `Make Subsequence` | **Disabled with reason** | Missing source-frame lock / nested-sequence entity / subsequence model. |
| `Synchronize` | **Disabled with reason** | Multi-angle sync unavailable. |

All other pre-existing clip rows (Cut, Copy, Paste, Clear, Ripple Delete, Render Previews, Auto Cut Silence, Clip this video, Rotoscope, Enable, Link, Group, Ungroup, Select Track Clips, Add Track, Merge, Unmerge, Label submenu, Speed/Duration, Scale, Fit, Rename) were preserved unchanged.

---

## 5. Dialogs added — exact fields and buttons

| Dialog | Fields / content | Buttons / result |
|---|---|---|
| `New Project` / `New Sequence` | Name; preset (`1920×1080·30`, `3840×2160·30`, `1920×1080·60`, `1080×1920·30`); Width, Height, FPS | `Cancel`, `Create` → confirm "Clear the current timeline and create a new one?" → `CLEAR_ALL` + `SET_CANVAS` + `SET_FPS` + project name. |
| `Project Settings` | Tabs **General** (name, width, height, fps), **Scratch Disks** (honest note that media lives in the project store), **Ingest Settings** (honest note that ingest runs on import) | `Cancel`, `OK` → canvas/fps/name commands. |
| `Paste Attributes` / `Remove Attributes` | Checkboxes: Motion (position, scale, rotation), Opacity, Clip label, Volume, Applied effects | `Cancel`, `OK` → typed attribute commands; report count in a notice. |
| `Audio Gain` | Slider 0–200%, live `%` readout | `Cancel`, `OK` → canonical volume. |
| `Preferences` | Buttons: Project Settings, Toggle program-monitor guides, Playback resolution (Performance/Balanced/Quality/Full) | Executes real settings changes; `Close`. |
| `About Octavius Studio` | Tabs About / Contributors / Models | `Close`. |
| `System Requirements` | Runtime (native shell vs browser), user agent, WebGPU/WASM and native-export notes | `Close`. |
| `User Guide` | Shortcut list (Undo/Redo, Cut/Copy/Paste, Import/Export, markers, razor, Find, Shortcuts) | `Close`. |

---

## 6. Command builders (`actions.ts`) — exact semantics

| Function | Returns | Integrity property |
|---|---|---|
| `splitCommands(ctx, allTracks)` | `SPLIT_CLIP` per clip strictly containing the playhead | No invented ids/times. |
| `markCommands(ctx, mode)` | `SET_MARK_IN` + `SET_MARK_OUT` from clip/selection bounds | Exact bounds. |
| `extractCommands(ctx)` | **One** `RIPPLE_DELETE` on the range | Delegates trims/splits to the validated planner; no redundant `DELETE_CLIP`. |
| `closeGapCommands(ctx)` | **One** `RIPPLE_DELETE` per lane, with **all** that lane's gaps | Avoids stale coordinates from sequential ripples; other lanes untouched. |
| `goToGapCommand(ctx, dir)` | `SET_PLAYHEAD` to nearest gap edge or null | Null when no gap. |
| `clearInCommand` / `clearOutCommand` | `SET_MARK_IN(null)` / `SET_MARK_OUT(null)` | Only when a mark exists. |
| `markerDraft(ctx, kind, id, label)` | Typed marker with `timeMs`, optional `endTimeMs`, `type:"sequence"` | Range timing is explicit. |
| `scalePatch/scaleCommand` | `{scaleX,scaleY,x,y}` cover/contain/centred-cover | Translation in canvas pixels after scale. |
| `interpolationCommand` | `UPDATE_CLIP { details.timeInterpolation }` | Wire values match `TIME_INTERPOLATION_OPTIONS`. |
| `audioGainCommand` | `UPDATE_CLIP { details.volume }`, clamped 0–200 | Canonical single volume field. |
| `subclipCommand` | `ADD_CLIP` copy with new id, range-constrained display and shifted source trim | Reads authoritative `ctx.project.clips`; rejects missing trim, out-of-range marks, no invented values. |
| `extractAudioCommands` | `ADD_CLIP` audio companion + `LINK_CLIPS([videoId,newId])` | Audio-shaped clip with `volume:100`, empty effects; fails closed when no unlocked audio lane. |
| `attributeCommands` | Canonical `UPDATE_CLIP`/`SET_CLIP_LABEL`/`SET_VOLUME` commands | `appliedEffects` uses the top-level field (reducer deletes it from `details`); `rotate` (not `rotation`); empty source never wipes destination; remove resets to defaults. |
| `addTextClipCommands` | `ADD_TRACK` (only when needed) then `ADD_CLIP` | Ordered so the native reducer accepts the clip's lane. |

---

## 7. Tests — every case and what it proves

Command: `node --import tsx --test tests/menu-adoption.test.ts` → **tests 18 / pass 18 / fail 0 / cancelled 0 / skipped 0 / todo 0**.

| # | Test | Discriminating assertion |
|---|---|---|
| 1 | adoption catalogue covers every menu; disabled rows have reasons | All 8 expected menus present; every disabled row has a >10-char tooltip. |
| 2 | merge replaces dead New submenu; deterministic order; no input mutation | New appears once; submenu order exact; input array unchanged; repeat merges identical. |
| 3 | Add Edit splits only clips containing the playhead | Active clip only vs all tracks; nothing split outside. |
| 4 | Mark Clip / Mark Selection use exact clip bounds | `[0,1000]` and `[200,2000]`. |
| 5 | Lift honestly disabled | Row disabled and reason mentions keyframe. |
| 6 | Extract delegates once to ripple planner | Exactly one `RIPPLE_DELETE`, exact region. |
| 7 | Multiple gaps on one lane ripple in one pass | One command with both regions; scope `selected-tracks ["v1"]`. |
| 8 | Gaps are lane-local | `gapRegions` carries `trackId`; other lane untouched. |
| 9 | Scale/Fit/Fill distinct and finite | Cover/contain ratios; fill offset exact canvas-pixel formula. |
| 10 | Subclip validates range and preserves source trim | `[0,1000]` + marks `[200,700]` → trim `[200,700]`; pre-trimmed source `[500,1500]` → `[800,1200]`; rejects invalid. |
| 11 | Extract Audio creates linked audio clip | `ADD_CLIP` then `LINK_CLIPS`, type audio, volume 100, `audioSourceType:"extracted"`. |
| 12 | Extract Audio fails closed on locked lanes | Returns `[]` when all audio lanes locked. |
| 13 | Range/chapter markers | `timeMs`/`endTimeMs` and playhead placement. |
| 14 | Attributes canonical label/volume/effects/remove | `SET_CLIP_LABEL`, no `details.label`, top-level `appliedEffects`, remove defaults, empty source is a no-op, `rotate` copied, label reset without source label. |
| 15 | Text/Caption command ordering | `ADD_TRACK` then `ADD_CLIP` when the track is absent; `ADD_CLIP` only when present. |
| 16 | Every enabled leaf row has a real action case | Source-derived check: no enabled leaf id missing from `run()`. |
| 17 | Merging the real base menu has no duplicate labels and correct order | Uses actual `getMenuItems()`; asserts order of Speed/Duration and Sequence Settings blocks. |
| 18 | Production call paths wired | Menu bar, manager and clip menu source assertions. |

**Typecheck:** `node node_modules/typescript/bin/tsc --noEmit --pretty false` → no output, exit 0.
**Full suite (serial, earlier):** `tests 3725 / pass 3718 / fail 7`; all 7 failures in untouched pre-existing files (`compare-view-contract`, `editor-dispatch-authority`, `effect-capability-manifest`, `frontend-conventions`, `native-audio-transport-contract`, `snapshot-keyframe-ids`, `text-native-dispatch-contract`). A parallel attempt OOM'd twice and is void. No green claim is made for those 7.

---

## 8. Independent audit — all findings and resolution

Auditor: independent read-only source inspection (not the implementing session), executed three times. Docs were treated as claims; source and actual command execution are evidence.

### 8.1 Round 1 verdict: **FAIL**

| ID | Severity | Finding | Resolution |
|---|---|---|---|
| F1 | HIGH | Lift/Extract called `deleteClips` on whole overlapping clips (silent loss of unmarked material). | Extract reduced to one planner `RIPPLE_DELETE`; Lift disabled with keyframe reason. |
| F2 | HIGH | Close Gap used `all-unlocked`, trimming clips on lanes without gaps. | Scoped per lane with `selected-tracks`. |
| F3 | HIGH | Subclip dropped trim/effects and miscomputed trim for pre-trimmed sources. | Reads authoritative clip from `ctx.project`; rejects missing trim; preserves all fields. |
| F4 | HIGH | Extract Audio was a video clone with no link. | Real audio-shaped clip + `LINK_CLIPS`; unlocked-lane guard. |
| F5 | HIGH | Attributes effects written to `details.appliedEffects` (no-op); Remove kept source transform. | Top-level `appliedEffects`; remove resets transform/opacity/label/volume/effects. |
| F6 | MEDIUM | `edit.preferences` was enabled with no case in `run()`. | Added case + real Preferences dialog; test 16 prevents recurrence. |
| F7 | MEDIUM | Fill offset divided by scale (wrong translation). | Canvas-pixel offset; exact test. |
| F8 | MEDIUM | Duplicate dead rows after merge. | Duplicate-label removal + anchor-before-removal ordering; tests 17 and production merge check. |
| F9 | MEDIUM | Guides toggle read top-level `guides` instead of `ui.guides`; could never turn off. | Read `ui.guides.visible`; works both ways. |
| F10 | MEDIUM | Clip-context Edit Original/Reveal/Join were cosmetic. | Disabled with reasons; dead implementations later removed. |
| F11 | MEDIUM | "Clear Markers" row cleared In/Out marks, not markers. | Row removed. |
| F12 | LOW | Delete Tracks gate read store at render without subscription. | Store tick on every change. |
| F13 | LOW | Wrong pasteAttributes tooltip. | Distinguishes no-clip from no-clipboard. |
| F14 | LOW | Timeline manager overlays not mutually exclusive (pre-existing). | **Open** — tracked, not a data-loss path. |
| F15 | LOW | Doc §10 stale; invalid tsc path; line counts wrong. | Corrected §10; this document supersedes it. |

### 8.2 Round 2 verdict: **FAIL** (new defects found in the fixes)

| ID | Severity | Finding | Resolution |
|---|---|---|---|
| N1 | CRITICAL | Close Gap emitted one ripple per gap; a later region used pre-edit coordinates and could delete a shifted clip. | Group all gaps of a lane into **one** command; multi-gap test added. |
| N2 | MEDIUM | Duplicate removal ran before anchor lookup, so replaced blocks were appended at the bottom. | Anchor located first; removed-before-anchor count adjusts insertion index; order tests added. |
| N3 | HIGH | Lift built from the ripple planner still displaced retained fragments and lost keyframes. | Row disabled; dead builder removed; reason names keyframe partitioning. |
| N4 | MEDIUM | `rotation` copied instead of canonical `rotate`; empty effects source wiped destination. | `rotate`; empty-source skip; label reset fix; tests. |
| N5 | MEDIUM | Audio extraction picked a locked lane and left a partial link group. | Only unlocked lanes; `[]` when none; explicit notice in UI. |
| N6 | LOW | `plan.ts`/`useMenuAdoptions.tsx` exceeded 400 lines. | Split into `catalog.ts` and `adoption-dialogs.tsx`; final files ≤320 except `actions.ts` 330 (warning). |

### 8.3 Final verdict: **PASS WITH FINDINGS**

All reachable data-integrity defects are closed. Residual findings:

| ID | Residual | Disposition |
|---|---|---|
| R1 | Dead `liftCommands` builder | **Removed** from `actions.ts` after final audit; a note records why it must not be reintroduced. |
| R2 | Extract Audio silent no-op on locked lanes | **Fixed** — UI notice added; locked-lane test added. |
| R3 | Dead clip-context handlers | **Removed**; interface reduced to the two live actions. |
| R4 | Leftover comment above `mergeAdoptedMenus` in `catalog.ts` | Cosmetic; left as-is (non-blocking). |
| R5 | Some guards untested | **Fixed** — locked lane, `rotate`, label reset now asserted. |
| R6 | Doc stale | **Fixed** — `12_MENU_ADOPTION_PLAN.md` §10 corrected; this document is authoritative. |
| — | Timeline manager overlay exclusivity (F14) | Pre-existing; not part of this batch; tracked as limitation. |

### 8.4 Final verification matrix

| Requirement | Code path | Evidence | Result |
|---|---|---|---|
| No fake/enabled no-op rows | `catalog.ts` gates → `useMenuAdoptions.tsx run()` | Test 16 + audit source scan | PASS |
| No silent clip deletion | `actions.ts` extract/close-gap; `plan.ts gapRegions` | Tests 6–8 + planner/applier repro | PASS |
| Keyframe-safe Lift | `catalog.ts:171` disabled; no case/caller | Test 5 + grep | PASS (disabled) |
| Subclip fidelity | `actions.ts subclipCommand`; authoritative clip | Test 10 | PASS |
| Audio companion canonical | `actions.ts extractAudioCommands` | Tests 11–12 | PASS |
| Attributes canonical | `actions.ts attributeCommands` | Test 14 | PASS |
| Merge purity/order/no duplicates | `plan.ts mergeAdoptedMenus` | Tests 2, 17 | PASS |
| Dialogs exclusive | `adoption-dialogs.tsx DialogState` union | Source inspection | PASS |
| Line limits | All new files | Counts in §3.3 | PASS (one warning) |
| Typecheck | whole editor-ui | `tsc --noEmit`, exit 0 | PASS |
| Targeted tests | `tests/menu-adoption.test.ts` | 18/18 | PASS |
| E2E click-driver | none | not run | NOT DONE |
| Full suite | serialization required | 3718/3725 with 7 pre-existing failures | NOT CLEAN |

---

## 9. Deferred / not adopted (deliberately)

Kept as disabled rows with reasons, or left out of this batch:

- Paste Insert (needs ripple-aware clipboard placement), Snap in Timeline / Apply Video Transition (UI controls already exist elsewhere), Snap to Guides (Guides popover).
- Shape layers (`Rectangle`, `Ellipse`), Legacy Titler (no vector render layer / obsolete tool).
- Lift, Nest, Make Subsequence, Frame Hold Options, Synchronize, Edit Original, Reveal in Project, Join Through Edits (missing engine entities/commands).
- File interchange exporters (EDL/FCPXML/AAF/OMF), Project Manager, Revert/Recover Unsaved Changes, donor 15-page Preferences, multi-camera, proxies, remix, transcript, graphics align/distribute/arrange, workspace save/edit.
- All secondary-surface menus from plan §6: mixer slot menus, media browser menus, scopes right-click, project panel panel menus, dock tab overflow.
- The entire GPUI port (plan §7 Wave 5) — unchanged.

---

## 10. How to verify this work yourself

```powershell
cd D:\Octavius_Studio_Native\apps\editor-ui
node node_modules/typescript/bin/tsc --noEmit --pretty false
node --import tsx --test tests/menu-adoption.test.ts
# Full suite needs serial concurrency on this box (parallel OOMs):
node --import tsx --test --test-concurrency=1 tests/*.test.ts
```

Manual UI checks (not yet automated): hover each of the 9 headers; confirm checkmark rows stay open; open File ▸ New ▸ Project… and complete the confirm dialog; open Edit ▸ Preferences and toggle guides; select a clip and use Clip ▸ Time Interpolation; right-click a clip and open Paste Attributes; add two gaps on one track and use Sequence ▸ Close Gap.

---

## 11. Decision record for this work

1. **R is the UX contract, G is the port that must catch up, F is the adoption source.** No GPUI code was touched.
2. **No faked stubs.** Every adopted row either dispatches a real command or is disabled with a capability-specific reason.
3. **Fail closed on missing metadata.** Subclip refuses a source without trim; Extract Audio refuses a locked audio lane; Lift is disabled rather than built on an unsafe planner.
4. **Correctness over scope.** Two critical/high audit findings (N1, N3) were resolved by grouping/removing, not by shipping approximations.
5. **Untouched pre-existing suite failures were not fixed** (scope control) and are reported, not hidden.
6. **No green claims without output.** All counts above are from executed commands; OOM'd runs are void.

---

## 12. Second adoption batch - the remaining feasible pieces (2026-11-27)

Status: **Implemented, unit-tested, source-path checked, independently audited (PASS)**. Not E2E-tested.

### 12.1 What was added in this batch

| Item | Exact UX / behaviour | Files |
|---|---|---|
| Snap in Timeline | Menu row Sequence > Snap in Timeline S now has a live checkmark and toggles a shared snap store; the same store drives the timeline header magnet and drag/drop snapping. | `menu-adoption/timeline-snap.ts`, `timeline/timeline.tsx`, catalog/hook |
| Snap to Clip Edges (renamed from Snap to Guides) | View > Snap to Clip Edges toggles ui.guides.snapToGuides; scene/interactions.tsx sets Moveable snappable from it. Honest tooltip says composition guides are overlays, so this snaps to **clip edges**, not drawn guide lines. | `scene/guides/types.ts`, engine command types, reducer, `scene/interactions.tsx`, catalog/hook |
| Apply Video Transition� | Opens a searchable picker over the adopted transition catalogue; applies a real first-class `APPLY_TRANSITION` with pre-minted id, BETWEEN/OUT placement, donor default duration and default params. | `menu-adoption/actions.ts` (re-export), `menu-adoption/edit-commands.ts`, dialogs/hook |
| Paste Insert | Shifts clips starting at/after the playhead by the clipboard duration (including linked partners) and adds pasted copies in one ordered batch. Refuses locked/missing destination tracks and a straddling playhead with an explicit notice. | `menu-adoption/edit-commands.ts`, hook |
| Workspace Save / Reset / Load / Delete | Named snapshots of `panelVisibility` + workspace id in localStorage with key/value validation and honest storage-failure notices. | `menu-adoption/workspace-storage.ts`, catalog/hook, navbar/menu-bar props |
| Shortcut Export/Import | Keyboard Shortcuts dialog exports `{version:1, overrides}` JSON and imports with token validation and explicit conflict/invalid-combo reporting. Absent ids keep current bindings. | `layout/keyboard-shortcuts-dialog.tsx` |
| Expanded Preferences | Real toggles: Project Settings, program guides, Auto Keyframe (persisted), Quiet Perf Mode (persisted), Playback Resolution. | `menu-adoption/dialogs.tsx`, `adoption-dialogs.tsx` |
| EDL / FCPXML export | `File > Export Interchange` generates a CMX3600-style cut list and a populated FCPXML document with format/asset resources and rational durations, downloaded via Blob. AAF/OMF binary are not attempted. | `menu-adoption/interchange.ts`, catalog/hook |
| Project panel menu | `=` button: Find (focuses search), New Search Bin with real query filtering, Sort by name/type/duration/size + Descending, Metadata Display toggles used by list and grid rows. | `panels/project-panel.tsx`, `panels/project-panel-menu-model.ts` |
| Dock panel context menu | Right-click any dock panel: Focus, Maximize/Restore, Hide (panel key mapping validated). | `layout/resizable-panel-wrapper.tsx`, `menu-adoption/panel-menu.tsx` |

### 12.2 Audit history for batch 2

- Initial verdict **FAIL**: 11 findings. Critical ones: Paste Insert moved linked partners that started before the playhead and could shift the timeline then fail to insert on a locked track; workspace writes failed silently and reset looked up the wrong name; shortcut import ignored conflicts and accepted invalid combos; EDL/FCPXML advertised formats but emitted empty/malformed data; two test files exceeded 400 lines.
- Remediation: destination/partner guards, storage validation + error reporting, combo validation + conflict messages, real EDL cut events and FCPXML resources/durations, `formatMeta` always honours Size, perf-mode persistence, honest "Snap to Clip Edges" label, `actions.ts` split into `edit-commands.ts` and tests split into `menu-adoption-surfaces.test.ts`.
- Final verdict **PASS**: no blocking issue. Residual audit items (false-success on storage error, FCPXML schema validity, grid metadata/empty-state text, stale clipboard gate) were all fixed and re-confirmed PASS.

### 12.3 Verification (verbatim)

- `node node_modules/typescript/bin/tsc --noEmit --pretty false` -> no output, exit 0.
- `node --import tsx --test tests/menu-adoption.test.ts tests/menu-adoption-surfaces.test.ts` -> **tests 23 / pass 23 / fail 0 / cancelled 0 / skipped 0**.
- Direct functional probes run by the auditor: linked-partner guard, locked/missing destination guards, workspace junk filtering, sample EDL/FCPXML output - all confirmed.
- The pre-existing 7 full-suite failures are unchanged and outside this batch.

### 12.4 Updated remaining list (supersedes section 9)

Now implemented: Paste Insert, Snap in Timeline, Snap to Clip Edges, Apply Video Transition, workspace save/load, shortcut export/import, EDL + FCPXML, project panel sort/find/bins/metadata, dock panel context menu.

Still **not implemented and not faked**, with the exact blocker:

| Item | Blocker |
|---|---|
| Rectangle / Ellipse shape layers | No vector render layer; `Clip.type "shape"` is an invisible carrier in this host. |
| Legacy Titler | Obsolete donor tool; host uses the Text panel. |
| Lift | Ripple planner displaces retained fragments and does not partition keyframes; row disabled with that reason. |
| Nest / Make Subsequence | No nested-sequence entity or sequence-creation command in the engine. |
| Join Through Edits / Synchronize | No range-join/timecode-align command; `linkClips` only tags a group id. |
| Edit Original / Reveal in Project | No native IPC command to open/reveal a source path; needs new Rust command. |
| Frame Hold Options | No source-frame-lock field in the clip model or renderer. |
| AAF / OMF | Binary formats; no serializer in the host. |
| Project Manager collect/consolidate | No native media-copy command. |
| Revert / Recover Unsaved Changes | Both TS and native VCS kill switches are `false`; needs an explicit decision to enable VCS. |
| Donor 15-page Preferences | Most pages have no host setting; only the real settings listed in 12.1 are exposed. |
| Multi-camera / proxies / remix / transcript | No engine commands, panels or stores exist. |
| Scopes colour-space / clamp on native path | Rust scope command hardcodes Rec.709; needs Rust IPC changes. |
| Import as Image Sequence | No unpack/per-frame ingest pipeline. |
| Restoring workspace split sizes | react-resizable-panels layout sizes are not captured. |
| Native GPUI menu port | Separate application; unchanged by either batch. |
| E2E click-driver verification | Not run; verification is unit, contract, source-path and independent source audit. |
