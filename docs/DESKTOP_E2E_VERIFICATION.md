# Desktop E2E verification gate — 2026-11-27

**Gate result: NOT PASSED.** The desktop application window opens and renders the
React UI, but native IPC is non-responsive and media import hangs, so no
implementation case could be verified end-to-end. No case in this report is
marked PASS on the strength of source inspection or unit tests.

Checklist source: `docs/FEATURE_CAPABILITY_REGISTRY.md` §6 (23 cases).
Additional gate cases: launch, native IPC, import, and the three critical
workflows. Baseline classification in `docs/BASELINE_TEST_FAILURES.md` is
**unchanged**; no remediation was attempted during verification.

## 1. Launch and environment

| Item | Result | Evidence |
|---|---|---|
| Runtime/dependencies | Present | node v24.12.0, pnpm 10.30.2, rustc/cargo 1.97.1, WebView2 runtime present, `apps/editor-ui/node_modules` present. |
| `git pull` | Not performed | Working tree has extensive uncommitted user work; pulling risked overwriting it. Built/used the current checkout instead. |
| Documented launch (`pnpm --dir apps/desktop dev` → `tauri dev`) | **BLOCKED** | Fresh `cargo check` of `apps/desktop/src-tauri` failed: `whisper-rs-sys` bindgen cannot find `clang.dll`/`libclang.dll`. No such DLL exists anywhere on this host. Log: `C:\Users\jishu\AppData\Local\Temp\opencode\e2e-cargo-check.log`. |
| Fallback launch (existing prebuilt shell) | **PASS (launch only)** | `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe` (built 2026-11-27 02:50) launched against `pnpm --dir apps/editor-ui dev` on port 3000. Process stayed alive, `MainWindowTitle='Octavius Studio'`, UI rendered. Screenshots: `e2e-shell-03.png`, `e2e-focused-state.png`. Caveat: stale native binary; UI is current. |
| Native IPC health | **FAIL** | Dev-server log shows 60 s timeouts for `octavius_ping`, `octavius_project_hydrate`, `octavius_undo_redo_state`, `octavius_dispatch`, `octavius_assets_init` and `octavius_render_frame`, plus repeated `[TAURI] Couldn't find callback id ...` and `native preview scrub failed; the monitor keeps its last frame`. Log: `C:\Users\jishu\AppData\Local\Temp\opencode\e2e-next-dev.log`. The shell initially reported `Responding=False`. |

The UI is therefore running in a **degraded state**: React renders, but every
native command needed for authoritative state, persistence and file output is
timing out. Nothing observed below can be promoted to an E2E PASS of the
underlying feature.

## 2. Gate cases

| Test ID | Feature / interaction | Preconditions | Expected | Observed | Result | Reproduction | Evidence / risks |
|---|---|---|---|---|---|---|---|
| LAUNCH-01 | Documented fresh build + `tauri dev` | Rust toolchain | Shell builds and opens | bindgen fails on missing libclang | BLOCKED | `CARGO_TARGET_DIR=D:\octavius-tauri-target cargo check --manifest-path apps\desktop\src-tauri\Cargo.toml` | `e2e-cargo-check.log`; environment dependency, not product code. |
| LAUNCH-02 | Launch prebuilt shell against repo dev server | Port 3000 free | Window opens, UI renders | Window opened, UI rendered; native IPC dead | PASS (launch only) | `pnpm --dir apps/editor-ui dev`; run prebuilt exe | `e2e-shell-03.png`. Not an E2E pass of any feature. |
| NATIVE-01 | Native command round-trip | Running shell | `octavius_ping` returns | All listed native commands time out after 60 s; `octavius_render_frame` times out on drag/scrub and the monitor keeps its last frame | FAIL | Launch as above, watch editor console | `e2e-next-dev.log`. **Critical native-boundary failure** — authoritative state, undo/redo, preview and persistence cannot be trusted. |
| IMPORT-01 | Import media (Program Monitor upload and Media ▸ Import) | Empty project | Asset appears in Media panel | "Starting the browser…" → "Waiting for the page to respond…"; eventually a Chrome-for-Testing window and a native Open dialog appeared, but selecting `verify\parity\media\clip.mp4` left the Media panel empty | FAIL | Click upload / Import, wait several minutes, enter path | `e2e-import-attempt3.png`, `e2e-cursor-marker.png`, `e2e-after-import.png`; native timeout log. Blocks all clip-dependent cases. |

### §6 checklist — 1. Timeline editing

| Test ID | Feature / interaction | Preconditions | Expected | Observed | Result | Repro / evidence |
|---|---|---|---|---|---|---|
| TL-01 | Enable magnet snapping | Project + clips | Row shows checked state; magnet toggles timeline snapping | No clips available (IMPORT-01); menu state could not be verified reliably | BLOCKED | No media could be imported. |
| TL-02 | Drag clips against clips / playhead | ≥2 clips | Snap to edges/playhead | No clips | BLOCKED | Precondition failed. |
| TL-03 | Clip-edge snapping independently | ≥2 clips | Edge snapping active, guides overlays unaffected | No clips | BLOCKED | Precondition failed. |
| TL-04 | Apply transition between clips | 2 adjacent video clips | `APPLY_TRANSITION` state + rendered transition | No clips; transition panel rendered but application unverified | BLOCKED | `e2e-shell-03.png` shows Transitions panel only. |
| TL-05 | Undo/redo transition | Transition applied | Consistent undo/redo | `octavius_undo_redo_state` times out; no transition applied | BLOCKED | NATIVE-01. |
| TL-06 | Paste Insert with linked A/V partners | Copied linked A/V clips | Downstream clips shift, copies added | No media/linked clips; native dispatch times out | BLOCKED | IMPORT-01 + NATIVE-01. |
| TL-07 | Locked tracks | ≥2 clips, lockable track | Refusal with explicit notice | No clips | BLOCKED | Precondition failed. |
| TL-08 | Invalid destination tracks | Clipboard + missing/locked track | Refusal, no partial mutation | No clips | BLOCKED | Precondition failed. |

### §6 checklist — 2. Persistence

| Test ID | Feature / interaction | Expected | Observed | Result | Repro / evidence |
|---|---|---|---|---|---|
| PS-01 | Save a custom workspace | Named snapshot persisted | Workspace menu/rows could be rendered but save not exercised; input targeting unstable | BLOCKED | NATIVE-01 and unreliable menu targeting under the degraded shell. |
| PS-02 | Restart app and reload workspace | Snapshot restored | Could not be reached | BLOCKED | Depends on PS-01. |
| PS-03 | Reset workspace | Saved layout restored | Could not be reached | BLOCKED | Depends on PS-01. |
| PS-04 | Delete workspace | Snapshot removed | Could not be reached | BLOCKED | Depends on PS-01. |
| SK-01 | Import/export shortcut presets | JSON file in/out | Help ▸ Keyboard Shortcuts (Ctrl+Alt+K) did not open the dialog; only the Help menu rendered | BLOCKED | `e2e-shortcuts-dialog.png`. |
| SK-02 | Malformed JSON preset | Explicit error | Dialog not reachable | BLOCKED | Depends on SK-01. |
| SK-03 | Conflicting shortcuts | Conflict reported | Dialog not reachable | BLOCKED | Depends on SK-01. |

### §6 checklist — 3. Project management

| Test ID | Feature / interaction | Expected | Observed | Result | Repro / evidence |
|---|---|---|---|---|---|
| PM-01 | Create/filter a Search Bin | Bin filters assets | No assets (IMPORT-01); panel ≡ menu click did not open reliably | BLOCKED | IMPORT-01. |
| PM-02 | Sort by metadata fields | Deterministic sort | Could not verify from rendered output | BLOCKED | No assets. |
| PM-03 | Metadata in list and grid | Toggle changes rows | Could not verify | BLOCKED | No assets. |
| PM-04 | Dock focus / maximize / restore / hide | Lifecycle works | Context-menu targeting unreliable under degraded shell | BLOCKED | Input instability; no evidence of mutation. |

### §6 checklist — 4. Interchange

| Test ID | Feature / interaction | Expected | Observed | Result | Repro / evidence |
|---|---|---|---|---|---|
| IC-01 | Export representative EDL | `.edl` file downloaded | No clips; native dispatch path timed out | BLOCKED | IMPORT-01 + NATIVE-01. No file produced. |
| IC-02 | Export FCPXML | `.fcpxml` file downloaded | No clips; native dispatch path timed out | BLOCKED | Same. |
| IC-03 | Open both in external editor | Files load | No files produced | BLOCKED | Depends on IC-01/02. |
| IC-04 | Verify positions/durations/media refs/transitions | Semantics preserved | No output to compare | BLOCKED | Depends on IC-01/02. |

### Critical workflows (Phase 3)

| Test ID | Workflow | Expected | Observed | Result | Repro / evidence |
|---|---|---|---|---|---|
| CR-01 | Undo/redo across multiple timeline operations | Clips, keyframes and structure consistent | `octavius_undo_redo_state` times out; no operations could be applied | BLOCKED | NATIVE-01. |
| CR-02 | Transition rendering (timeline, playback, exported frames, boundary/missing handles) | Rendered transition + frames | No clips; native renderer only ran its warm-up SolidColor graph | BLOCKED | `e2e-shell-stdout.log`; IMPORT-01. |
| CR-03 | External interchange comparison | Structure/duration/media refs match | No exported file | BLOCKED | IC-01/02. |

### Informational observation (not a checklist case)

Rendered menu rows were observed and match the adopted catalogue: Clip ▸ Rename…,
Make Subclip…, Speed/Duration…, Time Interpolation, Audio Gain…, Extract Audio,
Add Track…, Scale to Frame / Fit to Frame / Fill Frame; Help ▸ Keyboard Shortcuts
(Ctrl+Alt+K); Graphics & Titles ▸ Add Caption at Playhead. This confirms **UI
rendering only** and is explicitly **not** evidence of behavior or E2E PASS.
Screenshots: `e2e-file-menu.png`, `e2e-sequence-menu.png`, `e2e-focused-state.png`.

## 3. Counts

| Result | Count |
|---|---|
| PASS | 1 (LAUNCH-02 — launch only, not a feature) |
| FAIL | 2 (NATIVE-01, IMPORT-01) |
| BLOCKED | 27 |
| Total | 30 |

All 23 §6 checklist cases are BLOCKED; zero are PASS or FAIL.

## 4. Critical risks identified

1. **Native IPC non-responsive (NATIVE-01).** Every authoritative command
   times out. This is the highest risk: it touches undo/redo, project hydrate,
   dispatch and asset storage, and is the same class as baseline failures #2
   and #7 (native mutation boundary). No project-integrity claim is possible
   while this persists.
2. **Media import hangs (IMPORT-01).** Both import entry points stall in the
   embedded-browser flow, blocking every timeline and interchange case. The
   eventual native dialog suggests a very slow or broken browser-launch path.
3. **Stale native binary.** The only launchable shell predates current working
   tree changes; a fresh build is blocked by a missing system libclang DLL.
   Results cannot be attributed unambiguously to the current native source.
4. **Input-target instability.** Pixel-targeted clicks under the degraded shell
   produced inconsistent menu activation, so UI-only cases could not be
   promoted to PASS. Recorded as a verification limitation, not a product
   defect.

## 5. What was NOT done (per restrictions)

- No features, menus, tests or expectations were changed.
- No failures were silently repaired; no superficial workarounds were used.
- `docs/BASELINE_TEST_FAILURES.md` was not modified.
- No Phase 2 remediation was started.

## 6. Recommended next steps (no work started)

1. Install a real `libclang.dll` (LLVM toolchain) and rebuild the shell so the
   verification runs against current native source.
2. Investigate why `octavius_ping` and the other native commands time out; this
   is the prerequisite for every other case.
3. Fix or bypass the hung embedded-browser import path so test media can enter
   the timeline.
4. Re-run this report against a healthy shell; only then triage baseline #2/#3/
   #5/#7 and validate undo/redo, transitions and interchange.

**Desktop verification is not complete.** No capability row has been upgraded
to `E2E-tested`; the registry is updated only with the launch/IPC/import
findings above.
