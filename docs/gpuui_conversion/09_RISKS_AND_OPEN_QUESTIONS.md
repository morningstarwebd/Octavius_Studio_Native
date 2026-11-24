# 9. Risks, decisions and unresolved questions

## 9.1 Decisions taken under this directive

| ID | Decision | Rationale |
|---|---|---|
| D1 | Pin `gpui = "=0.2.2"` (official crates.io Zed crate) for Phase 1 | Only official standalone GPUI crate; gpui-kit 0.10.0 pins a different crate family (`gpui-pre =0.3.12`), so it cannot be combined |
| D2 | Treat "remove Rune" as a verified no-op | Zero `rune` dependencies found in all manifests/lockfiles |
| D3 | Separate native child surface for video | gpui 0.2.2 has no public GPU texture presentation API |
| D4 | OS-level window capture for visual regression | No GPUI screenshot API in 0.2.2; Zed's helper is internal and macOS-only |
| D5 | Keep React/Tauri as reference + fallback until parity | Explicit directive; existing plan's fail-closed pattern |
| D6 | Leave `docs/GPUI_NATIVE_UI_CONVERSION_PLAN.md` untouched | Untracked user work; its definition of "GPUI" is superseded, not deleted |

## 9.2 Risks

| ID | Risk | Severity | Mitigation |
|---|---|---|---|
| R1 | **[U]** No verified public way to obtain the GPUI window HWND in gpui 0.2.2; child-surface parenting may require Win32 enumeration | High | Phase 2 investigation gate; inspect published source; fallback `EnumWindows` by title + `SetParent` |
| R2 | gpui-kit components unavailable with official gpui 0.2.2 → all widgets must be built in-house | High | Phase 1 token layer + small widget set; revisit only with explicit approval to switch to `gpui-pre` |
| R3 | No GPUI screenshot API → parity must rely on OS capture (DPI/occlusion sensitivity) | Medium | Fixed 1600×900, scale 1.0, fresh process, settle delay, same harness as existing A/B |
| R4 | GPUI `paint_image` accepts BGRA CPU images only → tempting but forbidden CPU readback for video | High | Enforce boundary in code review; fail-closed surface; benchmark present path |
| R5 | Windows release build needs `fxc.exe` / `rc.exe` from Windows SDK | Medium | **[V]** Debug build with `embed-resource` succeeded, so `rc.exe` is available. Release shaders still untested |
| R6 | Font parity: Inter / JetBrains Mono vs DirectWrite system fallback | Medium | Verify fonts installed or bundle; capture text metrics in golden diff |
| R7 | 249 Tauri commands → large bridge surface; partial port could silently lose functionality | High | Inventory by domain; port per phase; keep Tauri fallback; functional parity checklist |
| R8 | Two competing "GPUI" definitions in repo docs | Medium | D6; this document set is authoritative for this directive |
| R9 | DPI scaling mismatch between GPUI logical px and Win32 child HWND physical px | High | Partially mitigated in Phase 1: divide `viewport_size()` by `scale_factor()` before layout (measured fix, x-borders 476→380). Child-HWND mapping still to verify in Phase 2 with `region::plan` |
| R10 | New supply-chain dependency (`gpui` + transitive crates) in a repo previously without it | Medium | Pin exact version; explain dependency in manifest comment (repo rule: no unexplained deps); review lockfile |
| R11 | 320-line file limit for new Rust modules | Medium | Split by responsibility from the start; checker: `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py <dir>` |
| R12 | Audio DSP accidentally moved into UI | High | Keep all DSP in existing crates; UI sends typed parameter updates only |
| R13 | Frame-accurate scrubbing drift between UI seek requests and rendered frames | High | Engine-owned clock and frame generation counter; discard superseded frames |
| R14 | IME/text input and keyboard focus in a non-web widget set | Medium | Defer IME to Phase 4 text panel; track as explicit gap, not silently dropped |
| R15 | `docs/AGENTS.md` describes an unrelated autonomous audio mission | Low | `docs/STRUCTURE.md` says record-only; this directive is active |

## 9.3 Unresolved questions (to answer during implementation, not now)

1. ~~Does any public type in gpui 0.2.2 expose a raw window handle?~~ **Answered and resolved 2026-11-23: NO public handle.** `PlatformWindow: HasWindowHandle + HasDisplayHandle` is `pub(crate)` in `platform.rs:460`; `WindowHandle<V>` only exposes `id`-based methods (`window.rs:4649`). The `EnumWindows` + `CreateWindowExW(WS_CHILD)` path was implemented and verified: the live child was enumerated as `class=OCTAVIUS_GPUI_VIDEO_SURFACE vis=True rect=389,102,471x334` over the Program Monitor.
2. Does `fxc.exe`/`rc.exe` exist on this machine for release builds? (R5, Phase 1)
3. Which fonts does DirectWrite resolve for Inter and JetBrains Mono here? (R6, Phase 1)
4. Can `changed_slices` be reused unmodified for panel-level invalidation? (Phase 1/3)
5. Is the published 0.2.2 `Window::draw` usable for overlay painting alongside
   child surfaces, or is `canvas` the only safe public primitive? (Phase 2)

## 9.4 Honest status

All GPUI implementation items are **Not implemented**. The only verified work
in this branch so far is: branch creation, the analysis documents, and the
dependency/API verification with primary-source URLs.
