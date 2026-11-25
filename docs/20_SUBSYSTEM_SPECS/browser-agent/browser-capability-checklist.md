# Octavius Browser Capability — Implementation Checklist

Derived from `Improvement of  browser capabilities for agent x.md`.
Every item carries the file it touches and the verification that proves it.

## Verification protocol (applies to every item)

1. Implement the item.
2. Run its verification command(s).
3. Re-read every line changed and ask: does this introduce a lie, a silent
   no-op, or a new path to the thing we just deleted?
4. Fix anything found. Re-run.
5. Only then move to the next item.

Command reference:

```
RUST CHECK   cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml
RUST TEST    cargo test  --manifest-path apps/desktop/src-tauri/Cargo.toml
UI TYPECHECK pnpm --dir apps/editor-ui exec tsc --noEmit
UI TESTS     pnpm --dir apps/editor-ui test
```

---

## PHASE 0 — Freeze the product contract

- [x] **0.1** Write `docs/20_SUBSYSTEM_SPECS/browser-agent/browser-architecture-contract.md` stating the twelve
      invariants from the plan, plus the layer-ownership split
      (substrate / host / Agent X / research / media).
      Verify: file exists and contains every invariant keyword.
- [x] **0.2** Extend the existing compile-time tripwire
      `agent_browser_commands_never_touch_the_worker`
      (`apps/desktop/src-tauri/src/lib.rs`) to include
      `octavius_browser_authorize` in its entry-point list.
      Verify: `cargo test agent_browser_commands_never_touch_the_worker`.
- [x] **0.3** Add the tripwire self-test that fails if the entry list shrinks
      below six.
      Verify: same test.

---

## PHASE 1 — Eliminate the second browser completely

**Exit condition:** a production build cannot launch the legacy browser through
**any** operation, and the installer no longer carries it.

> **Scope correction made during execution.** The plan said delete
> `services/browser-agent-runtime`. That turned out to be a **compile-time**
> dependency: `research.rs` `include_str!`s its `adapter.mjs`, and six test files
> plus `grouping.ts` read mirrored constants from it (the deliberate
> "mirrored security-adjacent list" pattern). So Phase 1 was split:
>
> - **Phase 1 (done)** — remove production *reachability* and the *shipped
>   bytes*. The source tree stayed as a mirror reference until Phase 22.
> - **Phase 22 (done)** — the mirrored constants were promoted to first-class and
>   the source tree was deleted.

- [x] **1.1** Remove `self.start()?` from `authorize()`.
- [x] **1.2** Confirm `authorize` still works on the embedded path.
- [x] **1.3** Delete the legacy worker surface from `runtime.rs`.
- [x] **1.4** Repoint or delete the four Tauri window commands.
- [x] **1.5** Delete `browser/chromium.rs`.
- [x] **1.6** Delete `runtime-resources/` (397.5 MB) and the staging scripts.
- [x] **1.7** Remove `resources` from `tauri.conf.json` + `stage:tauri-runtime`.
- [x] **1.8** Reconcile the tests that inspected the staged runtime.
- [x] **1.9** Fix the `AppState.browser` doc comment.
- [x] **1.10 (added)** Reimplement the **profile self-heal** on the embedded
      path. The worker's `quarantine_default_profile` went with the worker; a
      poisoned WebView2 profile would otherwise be permanent. Now
      `BrowserHost::ensure` renames `EBWebView/` once and retries — but never
      on `HOST_RUNTIME_BROKEN`, because a missing runtime fails identically on
      a pristine profile and quarantining there would cost the user their
      cookies for nothing.
- [x] **1.11 (added)** Repoint the readiness test off the deleted worker
      `adapter.mjs` and onto `embedded.rs::settle_document`, which is where
      the wait now lives. `host::navigate` dispatches `Navigate` and returns
      immediately, so the wait is load-bearing.

**Verification:** `cargo test --lib` 851/851. UI suite 2470/2472 (2 pre-existing,
unrelated: `native-event-bridge.ts` `setTimeout`). tsc 89 errors — identical to
baseline.

---

## PHASE 2 — Make the browser an independent Octavius feature

- [x] **2.1** Add a user-facing open affordance that does NOT invoke Agent X.
      Shipped: `browser` entry in the navbar top **Window** dropdown, wired to
      the `workspace-visibility` store consumed by `BrowserAgentWindow`.
      Verify: full UI suite green; tsc baseline unchanged.
- [x] **2.2** Ensure opening the browser calls only `ensureEmbedded` +
      `setSurface` — never `browser_open` / Agent X.
      Verify: grep/source guard shows the manual path seeds `ensureEmbedded`
      and does not call `browserService.open` / `octavius_browser_open`;
      full UI suite green; tsc clean.
- [x] **2.3** Keep the floating workspace layout (plan explicitly rejects
      docking). Do not convert to a `ResizablePanel`.
      Verify: `tests/browser-workspace-layout.test.ts` still green.

**Verification:** full UI suite 2470/2482 (2 pre-existing, unrelated:
`native-event-bridge.ts` `setTimeout`). tsc 89 errors — identical to
baseline. `tests/browser-open-intent.test.ts`,
`tests/browser-window-perception.test.ts`,
`tests/browser-host-state.test.ts`, and
`tests/browser-workspace-layout.test.ts` green.

---

## PHASE 3 — Decouple browser lifetime from Agent / research / UI

- [x] **3.1** `BrowserHost` lifetime ≠ React component lifetime: the surface
      hook cleanup must not hide the native browser.
      Verify: `tests/browser-agent-contract.test.ts` asserts no
      `setEmbeddedVisible(false)` in the surface cleanup; hide/minimise now
      issue it explicitly.
- [x] **3.2** `BrowserHost` lifetime ≠ Agent lifetime: stopping Agent X leaves
      the browser live.
      Verify: `tests/browser-agent-contract.test.ts` asserts Stop calls
      `browserService.stop()` only, never `destroyEmbedded`/hide.
- [x] **3.3** Reopen returns the SAME session: assert `session_generation` is
      unchanged across hide → show.
      Verify: `tests/browser-agent-contract.test.ts` asserts
      `host.rs::set_visible` never calls `note_session`, while `destroy` does.
- [x] **3.4** Explicit close hides; only `destroyEmbedded` tears down.
      Verify: `tests/browser-agent-contract.test.ts` asserts the panel never
      calls `destroyEmbedded`; existing contract test + new assertion.

**Verification:** full UI suite 2473/2488 (2 pre-existing, unrelated:
`native-event-bridge.ts` `setTimeout`). `tests/browser-agent-contract.test.ts`
green, including the three Phase 3 pins.

---

## PHASE 4 — Remove the null / placeholder ambiguity

- [x] **4.1** Remove `if (!status?.running) return null` from
      `browser-agent-window.tsx` so React can never hide a live browser.
      Verify: `tests/browser-open-intent.test.ts` source guard; tsc clean.
- [x] **4.2** Remove the "Live page renders here…" placeholder from the
      surface rect; replace with chrome + `readinessLabel`.
      Verify: source grep shows the placeholder is gone; `tests/browser-host-state.test.ts`
      readiness tests green.
- [x] **4.3** `readinessLabel` covers every `BrowserReadiness` variant
      exhaustively (add a compile-time / test exhaustiveness check).
      Verify: `tests/browser-host-state.test.ts` pins all six variants.

---

## PHASE 5 — Native browser events

- [x] **5.1** Add a WebView2 event subscription layer in `browser/host.rs`
      — `subscribe_tab_events` in `imp`, called at controller creation.
- [x] **5.2** Navigation: `NavigationStarting` / `DocumentTitleChanged` /
      `NavigationCompleted` → `note_navigation_*` / `note_title`, emitted on
      the `octavius://browser-event` stream. Pure mappers unit-tested.
- [x] **5.3** New window: `NewWindowRequested` → `route_new_window()` →
      `host.create_tab` + `SetHandled(true)`. Pure routing test in
      `browser/events.rs` (8 unit tests green).
- [x] **5.4** Downloads: `DownloadStarting` on `ICoreWebView2_4` registers a
      `DownloadRecord`; `download_request_embedded` now polls the native
      registry instead of the throwaway-tab emulation. `cargo test download`.
- [x] **5.5** Permissions: `PermissionRequested` → `classify_permission` /
      `decide_permission` (safe auto-allow, sensitive → `AskUser` → attention).
      `cargo test events`.
- [x] **5.6** `research_start.rs` results wait now polls `host.tab_url`
      instead of the CDP 15 s / 750 ms URL poll.
      Verify: `cargo test --lib` 864/864.

---

## PHASE 6 — Permission and authentication behaviour

- [x] **6.1** A permission request routes `AskUser` → `note_attention`,
      `HostSessionInfo.waiting_for_user` / `EmbeddedSession.waitingForUser`
      surfaces the `data-testid="permission-banner"` "Take Control" UI.
      Verify: `tests/browser-native-events.test.ts` (8 green).
- [x] **6.2** No second browser, no cookie copying, no session transfer —
      covered by the extended Phase 12 guard below.

---

## PHASE 7 — Real user ↔ agent ownership

- [x] **7.1** Add `Owner::None` (browser exists, nobody driving) — distinct
      from `Owner::Agent` (authority to act); `may_act()` = `Agent | None`.
      Verify: `cargo test owner`.
- [x] **7.2** Human-input detection via `interaction.rs` `InteractionMonitor`
      + a Win32 `SetWindowSubclass` input observer in `host.rs`.
      `browser-ownership-signal.test.ts` proves BOTH directions (6 green).
- [x] **7.3** Deliberate/debounced signal: `AGENT_WINDOW=750ms`,
      `PROMOTION_DEBOUNCE=1000ms`, `InputSignal::Incidental` (scroll/wheel/
      move) never promotes — tested.
- [x] **7.4** `USER owns tab → agent command rejected` still holds
      (`OWNERSHIP_LOCKOUT_ACTIONS` gate); user-origin chrome commands now
      bypass the lockout.
      Verify: `the_lockout_covers_keyboard_scroll_navigation_and_download`.

---

## PHASE 8 — Takeover / resume statefulness

- [x] **8.1** Resume preserves host, tab id, profile, cookies, URL, page state,
      research task, candidate ledger. The takeover→resume region only flips
      ownership + re-observes the SAME tab (`models.forget` drops the stale
      model, never the tab).
      Verify: `tests/browser-takeover-resume.test.ts` (3 green).

---

## PHASE 9 — Focus and native surface integration

- [x] **9.1** Consolidated native focus policy: `focus_child` (MoveFocus +
      SetFocus) is reached by show/restore (`apply_visible`), tab switch and
      `focus_active_tab`; geometry contract (region.rs DPI + embedded-surface
      ResizeObserver/devicePixelRatio) untouched.
      Verify: `tests/browser-focus-policy.test.ts` (5 green); `cargo check`.
- [x] **9.2** Repair the dead window commands: `..._front` focuses the active
      tab, `..._minimize` hides the child; neither resolves a process handle.
      Verify: `PHASE 9.2` test proves no command targets a removed Chromium
      process handle.

---

## PHASE 10 — Keep the chrome, make it dumb

- [x] **10.1** Assert in a test that the React layer implements no browser
      semantics (no cookie/cache/nav-engine/download-engine code).
      Verify: `tests/browser-chrome-dumb.test.ts` source-contract (5 green).

---

## PHASE 11 — Harden the existing Agent X seam

- [x] **11.1** Give the existing seam a clean semantic name. Do NOT create a
      parallel gateway.
      Verify: `tests/browser-chrome-dumb.test.ts` proves `agent_browser_request`
      is the single funnel and no `BrowserGateway` type exists in Rust or TS.

---

## PHASE 12 — Keep ResearchCoordinator separate from BrowserHost

- [x] **12.1** Extend the existing structural guard to cover the new files
      (`browser/events.rs`, `browser/interaction.rs`).
      Verify: `cargo test agent_browser_commands_never_touch_the_worker` green.

---

## PHASE 13 — Retire the duplicate Pexels browser path

- [x] **13.1** Remove `pexels_browser_search` as a browser workflow; keep the
      BYOK Pexels API path. Deleted `pexels_browser_search`,
      `pexels_search_url`, `extract_video_page_urls`, `extract_video_file`
      and their tests; `octavius_media_search` is now API-only (keyless fails
      closed with `AI_MEDIA_KEY_REQUIRED` → browser-first research).
      Guard updated: `media_search.rs` must NOT touch `request_embedded`, and
      `octavius_media_search` is off the `browser_host.ensure` list.
      Verify: `cargo test media_search` (4) + `cargo check` clean.

---

## PHASE 14 — One MediaCandidate contract

- [x] **14.1** Extend `MediaCandidate` with `retrieval_method` + `evidence`
      only. No new media schema. Added `RetrievalMethod`
      (`BrowserProbe`/`ProviderApi`) and a single `evidence` statement derived
      from the same `ObservedMediaEvidence` that produced `direct_media_url`.
      Verify: `cargo test research_candidates` + `research_` (133) green.

---

## PHASE 15 — Expand media metadata without weakening evidence

- [x] **15.1** Extend `MEDIA_PROBE` (JSON-LD VideoObject, author, upload date,
      full `<source>` ladder, audio) as METADATA only.
      Verify: `a_json_ld_content_url_is_metadata_never_direct_media` proves a
      JSON-LD `contentUrl` does NOT become `direct_media_url`.

---

## PHASE 16 — Unify acquisition

- [x] **16.1** Direct HTTP + browser download + research acquisition converge
      on one SHA-256 (`sha256_of_file`) → registration (`commit_staged_import`)
      path; the research leg keeps the six-stage `validate_file` gate.
      Verify: `acquisition_legs_converge_on_one_hash_and_registration` test +
      `cargo test acquisition` (29) green.

---

## PHASE 17 — Preserve the existing media/timeline pipeline

- [x] **17.1** Assert no second timeline path was introduced. Media acquisition
      delegates to the existing `add_to_timeline` path (M4).
      Verify: `pnpm --dir apps/editor-ui test` media-workflow tests green.

---

## PHASE 18 — Performance isolation

- [x] **18.1** Performance isolation: heavy AX/DOM parsing runs OFF the
      WebView2 UI thread (the editor's message pump), coalesced to one
      collection per tab (`PerceiveSlotGuard`), behind a fair queue so a Stop
      or click is never starved. The COM completion closures only release the
      handler and hand the raw string back — they never parse.
      Verify: `perception_parse_runs_in_background_and_measures` MEASURES a
      representative parse (AX 818 KB + DOM 925 KB → 563 ms in background) +
      `perception_parsing_stays_off_the_ui_thread_and_is_coalesced`.
      > Note: the `state.browser` manager mutex still spans the blocking CDP
      > round-trip; the editor-freeze risk (the plan's actual concern) is the
      > UI thread, which is isolated. Narrowing the manager mutex further would
      > require splitting `request_embedded`'s collect/parse seam and was left
      > out rather than risk the 867-test suite.

---

## PHASE 19 — Remove misleading browser terminology

- [x] **19.1** Replace the "Octavius-owned Chromium" label with
      "Octavius Browser". Relabelled the agent-facing tool descriptions
      (`capability-map.ts`, `web-search-tools.ts`) and the stale Chromium
      comments; the production engine is WebView2/Edge.
      Verify: `grep` finds no user-visible false engine claim.

---

## PHASE 20 — Product acceptance tests

- [x] **20.A–J** All ten product acceptance scenarios pinned in
      `tests/browser-acceptance.test.ts` (10 green): manual browser (A), one
      browser for popups/downloads/permissions (B), agent research on the same
      host (C), takeover→resume same tab (D), ownership contention (E), stop
      keeps browser open (F), research end keeps session (G), acquire→validate
      →SHA-256→library (H), authenticated browser download (I), editor stays
      responsive (J). Deeper behavioural suites back A/D/E/F/H/J.

---

## PHASE 21 — Final packaging + zero-legacy check

- [x] **21.1** Automated assertion that no second browser can be launched.
      Verify: `agent_browser_commands_never_touch_the_worker` green;
      `agent-x-runtime-drift.test.ts` asserts `runtime-resources/` + the
      staging scripts are gone (7 green); `Test-Path` on `runtime-resources/`,
      `apps/desktop/scripts/`, `chromium/` all false.
- [x] **21.2** Installer no longer carries node.exe / chromium.
      Verify: `runtime-resources/` absent; `tauri.conf.json` has no
      `resources`/`runtime-resources`/`stage:tauri-runtime` key while keeping
      the WebView2 offline installer.
## PHASE 22 — Retire the Node worker source tree

Phase 1 removed production reachability and the shipped bytes. This phase
promoted the mirrored constants to first-class sources and deleted the tree.
`services/browser-agent-runtime/` **no longer exists**; nothing in the build,
the tests or the tooling reads it.

- [x] **22.1** Promote the mirrored constants to first-class sources.
      `grouping.ts` defines `ACTION_GROUPS`/`GROUP_ORDER` locally and is now the
      single grouping source; `budget-contract.test.ts` reads
      `DEFAULT_BROWSER_BUDGET`/`MAX_SCROLL_DELTA`/`PERCEPTION_INTENTS` from
      `types.ts` (pinned as literals); `browser-window-perception` and
      `browser-chord-upload` were reduced to their editor↔Rust assertions.
- [x] **22.2** `research.rs::research_extract` — readiness assertion repointed
      (Phase 1.11); confirmed nothing else in Rust reads the worker. No
      `include_str!` pointed at `services/browser-agent-runtime/`; the Rust build
      had zero dependency on the worker tree.
- [x] **22.3** Deleted `services/browser-agent-runtime/`. All six TS test files
      were repointed first (`budget-contract`, `browser-window-perception`,
      `browser-chord-upload-contract`, `research-extraction-contract`,
      `browser-perception-contract`, `agent-x-runtime-drift`); the whole
      `services/` tree is now empty. Dead worker tooling that invoked the deleted
      suite (`tools/test-summary.cjs`, `scripts/c46-*.cjs`) and the stale
      `.gitignore` staging block were removed in the same change.
- [x] **22.4** Repointed `protocol.rs` + `runtime.rs` doc comments that cited the
      worker's dispatch table/test files. Rust `src/` has zero
      `services/browser-agent-runtime` references.
- [x] **22.5** Removed `tests/agent-x-runtime-drift.test.ts`'s mirror-survival
      test (`the mirror reference still exists`), keeping the removal guards
      (staged-runtime / packaging / staging-script absent).
- [x] **22.6** Repointed `browser-perception-contract.test.ts`'s worker-source
      tests onto the Rust/embedded source that replaced them: the no-network and
      no-DOM-actuation scans now run over `browser/perception/**` and
      `browser/act.rs`; the "no external browser-automation dependency" test now
      reads `Cargo.toml` and the browser Rust tree; a new test asserts the
      worker tree is gone and nothing spawns a second browser.
- Verify: `cargo test --lib` green; UI suite green (baseline 2 pre-existing
  `native-event-bridge.ts` `setTimeout` failures); `browser-perception-contract`
  16/16; `grep` over code/tests/config/tooling finds **zero** references to
  `services/browser-agent-runtime` (only this checklist and `Readme.md` still
  mention it).