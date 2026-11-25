# Decisions Log — GPUI Port (Octavius Studio Native)

Format per prompt instruction:
`question → answer → reasoning → proceed`

---

### Phase 0 & Global Decisions

1. **Rune dependencies rule**
   *Question:* Should Rune or any alternative runtime be introduced for any UI scripts or layouts?
   *Answer:* No. Zero Rune dependencies anywhere in any crate or configuration.
   *Reasoning:* Non-negotiable constraint §2.1. Pure Rust and GPUI 0.2.2 native code only.
   *Proceed:* Confirmed zero Rune entries across all `Cargo.toml` and `Cargo.lock`.

2. **GPUI version pin**
   *Question:* Should GPUI be upgraded past 0.2.2 or forked?
   *Answer:* No. Pinned strictly to `gpui = "=0.2.2"`.
   *Reasoning:* Non-negotiable constraint §2.2. All layouts, element constructors, and event dispatchers must conform to GPUI 0.2.2.
   *Proceed:* Confirmed `gpui = "=0.2.2"` in `apps/native-gpui/Cargo.toml`.

3. **Git commit policy**
   *Question:* Should commits, pushes, or PRs be made during autonomous porting?
   *Answer:* No. Zero git commits. All changes remain uncommitted in the working tree.
   *Reasoning:* Non-negotiable constraint §2.3. Verified with `git status --short` and `git log -1 --oneline` (commit `12d66cf41`).
   *Proceed:* All edits will remain in working tree only.

4. **Authoritative source of truth when docs disagree**
   *Question:* When older documentation or stale screenshots (`verify/n1-react-golden.png`) disagree with `docs/10_UI_PORT_ATLAS/all-about-front-end/` captures and the running React/Next.js source (`apps/editor-ui`), which wins?
   *Answer:* `docs/10_UI_PORT_ATLAS/all-about-front-end/` captures + actual React source win.
   *Reasoning:* `verify/n1-react-golden.png` is confirmed stale (shows "Download", "Preview", etc., whereas React source has "Export", "Program Monitor", "Click to upload", etc.).
   *Proceed:* Follow `docs/10_UI_PORT_ATLAS/all-about-front-end/measurements/*.json` and `apps/editor-ui/src/`.

5. **Vertical vs. Horizontal Seams geometry**
   *Question:* Should the vertical seam handles (between Source Monitor & Project Panel, and between Center-Top & Timeline) be 8 px or 16 px?
   *Answer:* 16 px for vertical group resize handles; 8 px for horizontal column handles.
   *Reasoning:* In the React build, `data-[panel-group-direction=vertical]:h-4` overrides `h-2` to produce an exact 16 px height as measured in `layout-1600x900.json`.
   *Proceed:* Reflect 16 px vertical seams in GPUI layout math and geometry assertions.

6. **Stubs handling**
   *Question:* Should disabled or no-op items in menus (e.g. ~50 menu items, orphaned dialogs) be "fixed" into working features?
   *Answer:* No. Keep stubs as stubs.
   *Reasoning:* Rule §4.6 and `MISSED_AND_STUBS.md` explicitly mandate: present, visually correct, non-functional. Do not invent non-existent backend workflows.
   *Proceed:* Implement stub items with disabled styles and `Currently not available` tooltips where applicable.

7. **Z-order ladder implementation in GPUI 0.2.2**
   *Question:* GPUI 0.2.2 lacks arbitrary CSS z-index properties. How is the documented z-index ladder (0 auto → 1 shell → 5 clip → 20 label → 100 scopes → 200 navbar → 9998 scrim → 9999 expanded → 10000 menu → 10001 context menu → 10060 modal) achieved?
   *Answer:* Stacking by DOM/element tree traversal order at root: child order in `AppShell::render`.
   *Reasoning:* GPUI renders later siblings on top of earlier siblings. Base layout renders first, then side drawer/menu rails (`z-40`), then floating scopes (`z-100`), then modal expansion (`z-9999`), then popover menus (`z-10000`), then context menus (`z-10001`), then modal dialogs (`z-10060`).
   *Proceed:* Strict hoist ordering in `AppShell::render`.

8. **Native video popup fail-closed occlusion**
   *Question:* Win32 `WS_POPUP` video surface bypasses GPUI D3D swapchain clipping and punches through floating GPUI layers. How is occlusion handled?
   *Answer:* Fail-closed visibility toggling in `VideoSurfaceHost`: whenever an overlay overlapping the Program Monitor rectangle (scrim, scopes, expanded panel, window menu, modal) is active, hide the popup via `ShowWindow(hwnd, SW_HIDE)`.
   *Reasoning:* Preserves visual integrity and prevents hardware surface leakage without needing complex Win32 clipping regions.
   *Proceed:* Wired into `AppShell::render` and `VideoSurfaceHost`.

9. **Audit baseline and checklist status protocol**
   *Question:* How should `GPUI_PORT_CHECKLIST.md` be treated relative to actual code and measurements?
   *Answer:* `GPUI_PORT_CHECKLIST.md` is treated strictly as an intent register, not evidence of parity. Remediation works against `DEEP_UI_AUDIT_AND_GPUI_GAP.md §4` and `PARITY_LEDGER.md`.
   *Reasoning:* The deep UI audit revealed that several items marked "Implemented" in the checklist were static placeholders or wrong models. All status claims must be proven by verified test tails, DOM measurements, and live window captures.
   *Proceed:* Initialize `docs/10_UI_PORT_ATLAS/all-about-front-end/PARITY_LEDGER.md` and correct discrepancies during each work package.
