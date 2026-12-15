# TXT-033 — Remaining backlog audit (Text & Subtitle post-TXT-032)

Read-only audit at baseline `0f55079575b8` (ledger 273 at freeze;
BUILD_ID `6gawhnCjFjQtu2SaTzQio`). No source/test/golden changes.
Verdicts use PASS / FAIL / PARTIAL / NOT TESTED / UNSUPPORTED strictly;
component-level results are never promoted to application-level claims.

## B1 — Font-size and fill controls NOT DRIVEN

1. **Origin:** TXT-029 browser qualification (fontSize `+` and fill-hex
   edits not driven across 3 CDP probes; bar stroke edit WAS driven).
2. **Trace:** Size — `panels/components/text-section.tsx:446-490`
   (icon Minus/Plus buttons, `NumericField` aria-label `"Font size"`
   :458-467, Slider) → `onPropertyChange("fontSize", v)` →
   `subtitle-edit-panel.tsx:57-63,363` `dispatchToAll(updateDetails)` →
   engine store → autosave `acs_project_v1` → render:
   `calculateTextStyles` fontSize (`part_01.ts:402`-area) and dock
   `wordStyle.fontSize` (`caption-preview.tsx:555-557`, scaled).
   Fill — `panels/components/colors-section.tsx:168-177` ColorRow
   (popover-gated picker; hex input inside `ColorRow` popover) →
   `onPropertyChange("color", v)` → same dispatch path → render colour
   (`caption-preview.tsx:547`, `part_01` color).
3. **Current status:** controls exist and are wired end-to-end in source.
4. **Tests:** engine reducer/updateDetails unit coverage (TXT-028-era
   suites); no browser-runtime drive of these two controls anywhere.
5. **Evidence:** TXT-029 probe logs + byte-identical unselected retry
   captures (`BC55E58F…`) proving harness failure, not product failure.
6. **Reproduction:** seed caption clip → select in dock → attempt
   drive: (a) text-`+` button search fails (buttons are icon-only,
   no `+` text); (b) hex input absent until Fill popover opened;
   (c) retries failed earlier at clip-selection state.
7. **Root cause vs hypothesis:** **Proven test-accessibility problem**
   (icon-only controls + popover-gated input + selection race in
   harness). Interaction defect: **UNSUPPORTED** — no evidence the
   controls malfunction; not proven working at runtime either.
8. **Severity/impact:** Medium-low. Qualification gap only; users with a
   real pointer face working controls per source trace (unverified).
9. **Dependencies:** none (dock exists in browser build).
10. **Proposed boundary:** one focused drive attempt using aria-label
    `"Font size"`, popover-open Fill flow, then storage+dock read-back —
    qualification slice, no product code expected to change.
11. **Gates:** storage `fontSize/color` change persisted after reload;
    dock computed fontSize/colour change; screenshot.
12. **Product decision:** none required.

## B2 — Browser monitor caption rendering

1. **Origin:** TXT-029 (mid-clip playhead `00:00:02:15`, monitor crop
   106 non-black px ≈ artefact; no caption text).
2. **Trace:** `scene/scene.tsx:6-9` — *"the Program Monitor's only pixel
   surface is `NativePreviewSurface` (Rust playback + renderer +
   playhead). No Remotion player is mounted"*;
   `scene/native-preview-surface.tsx:15` — non-live `no-shell` state:
   *"outside the Tauri host (browser dev) — nothing pretends"*.
   Playback position/selection/evaluation are all live (proven
   timecode), but no frame stream exists without the Tauri shell, and
   there is **no TS/DOM text compositor** for monitor text clips
   (dock `caption-preview` is the only browser text surface).
3. **Current status:** unchanged; by-design in browser-dev build.
4. **Tests:** native-preview delivery-state unit tests exist
   (`native-preview-surface-host` consumers); no browser-text-monitor
   test (surface does not exist).
5. **Evidence:** TXT-029 monitor captures + pixel counts (106px).
6. **Reproduction:** serve browser build, seed caption clip, park
   playhead mid-clip, screenshot monitor → black (no text), while dock
   shows the caption.
7. **Root cause:** **Proven architectural** — missing surface, not
   timing/visibility/clipping. Distinguishes from those hypotheses:
   timecode proven mid-clip, clip visible/selected, dock evaluation
   proven — only presentation surface absent.
8. **Severity:** decision-dependent (see 12). If browser build is a
   supported runtime: HIGH (monitor text absent). If Tauri-only
   shipping: informational (dev-only surface).
9. **Dependencies:** N3/N4 (Tauri GUI session supersedes this question
   for the shipping app); a TS compositor would be a major new surface.
10. **Proposed boundary:** product decision first (supported-runtime
    question); only then either close-as-by-design (document browser
    build as dev-only for monitor) or scope compositor investigation.
11. **Gates:** if pursued: browser monitor frame pixels at timestamps
    vs native/export (full parity suite).
12. **Product decision REQUIRED:** is the browser (non-Tauri) build a
    supported runtime for text/caption preview?

## N2 — Native timed-core colour vs browser dock base colour

1. **Origin:** TXT-030 (native timed render showed `#A0D83E` active
   colour; TXT-029 dock showed white base fill for same fixture).
2. **Trace:** Rust `word_resolve.rs:185-244` `resolve_word_color` —
   explicit port of TS evaluator (`:182-184` comment), timed by
   is_active/is_appeared/is_keyword (currentWord → activeWordColor /
   appearedColor / color ladder :207-218). TS dock
   (`caption-preview.tsx:547,570`) uses per-word overrides or base
   `details.color` — static edit surface, no playhead colour timing.
3. **Current status:** behaviour unchanged on both surfaces.
4. **Tests:** Rust word_resolve tests (:1215-1333) pin the ladders;
   dock colour pins in TXT-029.
5. **Evidence:** TXT-030 HD pixels `(156,211,61)` core; TXT-029 dock
   `rgb(255,255,255)`.
6. **Reproduction:** same fixture through `render_monitor` (timed) vs
   dock computed (static).
7. **Root cause:** **Proven intentional surface semantics** — timed
   evaluation (monitor/export) vs static editor preview (dock). Not a
   defect on current evidence; no source contradicts this reading.
8. **Severity:** Low (informational). User-visible only if dock is
   expected to preview timed colours.
9. **Dependencies:** B2 (a browser timed surface would inherit the
   timed ladder, not the dock static colour).
10. **Proposed boundary:** confirm-by-decision (dock static is
    intended) or scope dock timed-preview enhancement separately.
11. **Gates:** if enhancement pursued: dock computed colour at
    playhead timestamps vs Rust ladder fixtures.
12. **Product decision REQUIRED (low-cost confirm):** dock static
    base-colour preview is intended.

## N3/N4 — Tauri GUI qualification

1. **Origin:** TXT-018 Audit E (display-blocked then); TXT-030
   re-attempt produced the precise blockers.
2. **Trace (N3):** `cargo build` in `apps/desktop/src-tauri` fails in
   `whisper-rs-sys` build script — bindgen needs `libclang.dll`
   (log `evidence/TXT-030-tauri-build.log`). Feature is hardcoded:
   `octavius-captions features=["backend-whisper",…]`
   (`src-tauri/Cargo.toml`). No libclang/VS found system-wide
   (TXT-030 search + TXT-033 re-check 2026-12-14: still absent).
   **Trace (N4):** embedded `out/` frontend was stale (2026-12-13, no
   migration code) at TXT-030; **resolved by subsequent rebuilds** —
   TXT-033 re-check finds `__effectsMigratedV1` present in `out/`
   chunk `0r2kjyb8bv4y-.js`; `out/` now post-dates TXT-032D + panel
   removal. N4 is now a *process* requirement (rebuild frontend at
   session time), not a blocker.
3. **Current status:** N3 BLOCKED (environment); N4 RESOLVED-BY-REBUILD
   (with freshness caveat). A display exists (shared interactive
   session proven in TXT-030) — Audit E's display blocker no longer
   applies; build is the blocker.
4. **Tests:** shell-internal preview tests exist (`src-tauri/src/tests/`
   preview_pipeline etc.) but require building the shell.
5. **Evidence:** build logs (TXT-030), TXT-033 libclang absence re-check,
   `out/` marker scan.
6. **Reproduction:** `cargo build` in `apps/desktop/src-tauri` →
   whisper-rs-sys bindgen panic (libclang missing).
7. **Root cause:** **Proven** for both (N3 env, N4 staleness-since-fixed).
8. **Severity:** High for desktop-runtime qualification (entire GUI
   dimension NOT TESTED); zero user impact on shipped builds from
   other environments.
9. **Dependencies:** environment change (install LLVM/libclang or
   restore whisper build cache) — outside repo scope; then shell build
   (jobs=1, long) + WebView2 CDP attach
   (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port`).
10. **Proposed boundary:** separate environment authorisation →
    build → GUI qualification slice (load/migrate/dock/monitor/controls/
    persistence via CDP into webview + window capture; CDP-input labelled,
    never OS-pointer).
11. **Gates:** binary identity recorded; same probe suite as TXT-029/032D
    against native webview; monitor pixels at timestamps.
12. **Product decision:** none (environment authorisation only).

## Animation-card visual qualification

1. **Origin:** TXT-029 (card sampling inconclusive) + TXT-032D/E
   (copies render; tile-scale pixels subpixel-limited).
2. **Trace:** cards scale clip font ×~0.16 to 11–20px tiles
   (`animation-preview-style.ts:42-46`); stroke widths scale equally
   (TXT-032D), so a 6px clip stroke ≈1px at tile size — nested rings
   are subpixel by construction.
3. **Current status:** DOM/computed-style proof strong (copies present,
   desc-sorted, aria-hidden); pixel-level ring separation at card size
   is physically below AA resolution.
4. **Tests:** resolver unit tests cover layer order/eligibility.
5. **Evidence:** TXT-032E cards screenshots (fringe visible), frame-time
   parity N2=N5.
6. **Reproduction:** seed multi-layer clip → Animations tab → screenshot
   cards → measure (done, TXT-032E).
7. **Root cause:** **Proven physical limit** (tile scale), not a defect.
8. **Severity:** Low — cards are motion previews, not fidelity surfaces.
9. **Dependencies:** dock-scale qualification already covers the same
   resolver at readable size.
10. **Proposed boundary:** accept DOM+fringe evidence for cards; optional
    enlarged-card fixture (single short word, larger tile font via
    fewer words) if a pixel claim is ever required.
11. **Gates:** computed styles per copy in card DOM (exists); optional
    enlarged-fixture screenshot.
12. **Product decision:** none required (accept PARTIAL by design).

## Application-level performance

1. **Origin:** TXT-033 requirement (TXT-032E measured component-level).
2. **Trace:** pre-TXT-032D production build artifact (`pV_xUTIB…` in
   `.next`) was overwritten by the TXT-032D rebuild, an external
   rebuild, and user rebuilds; build-identity snapshots retain hashes,
   not binaries. Source-level reconstruction of the pre-032D tree would
   require inverting the recorded 032D diff in a scratch copy —
   possible in principle, fragile, and itself a source modification.
3. **Current status:** component-level before/after measured (TXT-032E:
   +49 DOM nodes N1→N5/8 words, heap/reflow/frame-time indistinguishable).
   App-level temporal before/after: **NOT REPRODUCIBLE** from retained
   artifacts.
4. **Tests:** none (benchmark harness in `tools/` from TXT-032E probe).
5. **Evidence:** `evidence/TXT-032E-perf.json` + probe log.
6. **Reproduction:** n/a for temporal baseline (artifact gone).
7. **Root cause:** **Proven process gap** — baseline builds must be
   preserved as artifacts before changes land.
8. **Severity:** Low-medium (cost measured tiny at component level;
   app-level claim unavailable).
9. **Dependencies:** future slices must snapshot `.next`/`out/` before
   rebuilding (protocol fix, zero code cost).
10. **Proposed boundary:** (a) adopt artifact-preservation protocol now;
    (b) optional forensic reconstruction slice (scratch copy, inverse
    diff, bench both) — only if an app-level number is ever required.
11. **Gates:** bench harness (1/2/3/5-layer, median/p95, DOM/heap/frame/
    CPU) already exists in `cdp_txt032e_perf.mjs` (Temp — promote to
    `tools/` in a future authorised slice; not done here, read-only).
12. **Product decision:** none; protocol adoption is process-only.

## Cross-cutting notes

- B1 and B2 share the dock-vs-monitor split: dock is fully driveable in
  browser (B1 is harness-only); monitor has no browser surface at all (B2).
- N2 depends on B2's disposition only if a browser timed surface is ever
  built; otherwise N2 is confirm-and-close.
- N3 unblocks the only path that supersedes B2 for the shipping app.
- No item requires touching TXT-032B/D code; all proposed boundaries are
  additive/qualification-only except a hypothetical B2 compositor and
  the optional perf reconstruction (both need separate authorisation).
