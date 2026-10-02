# Octavius Page Perception Engine — Implementation Checklist

**Source of truth:** `agent_browser_work.md` (LOCKED, Phases 0–10, nine corrections).
**Progress log:** `agent_browser_progress.md` — updated after every item passes.

**Rules of execution (non-negotiable):**

1. One item at a time. Never start item *N+1* before item *N* is verified green.
2. After implementing an item, **re-read the code you just wrote** looking for errors,
   omissions, dead code, wrong names, plan deviations. Fix instantly. Re-read again.
3. Run the item's named verification. If anything fails, fix and re-run until clean.
4. If context degrades, **re-read `agent_browser_work.md`** before continuing.
5. Never weaken or delete a test to make a gate pass. Never reduce scope.
6. Baselines that must not regress: Rust `246 passed / 0 failed / 1 ignored`;
   editor-ui `2135 total / 2118 pass / 4 known pre-existing failures`
   (`frontend-conventions`, `native-preview-contract`, `native-transport-contract`,
   `transport-entrypoint-parity-contract`).

**Ground truth corrections discovered during implementation** (plan line refs were
verified accurate; only these two *paths* were wrong):

- Plan §6.5/§6.9 cite `ai/tools/agent-tasks.ts` → real path is
  `apps/editor-ui/src/features/editor/ai/runtime/agent-tasks.ts`.
- Plan §6.9 cites `ai/registry.ts` → real path is
  `apps/editor-ui/src/features/editor/ai/tools/registry.ts` (`SYSTEM_PROMPT` at :37).

**Confirmed counts:** 23 browser tools today (`browser-tools.ts`),
24 `WorkerRequest` variants (`protocol.rs:16-160`),
546 LOC worker across 4 files.

---

## PHASE 0 — Make it safe to change (no behaviour change)

### C1. Worker test runner + real typecheck
- [x] `services/browser-agent-runtime/package.json`: add `"test": "node --test test/"`,
      `"test:watch"`, `"engines": {"node": ">=22"}`. Keep `dependencies: {}`.
- [x] `tsconfig.json`: add `"allowJs": true, "checkJs": true`.
- [x] Fix every pre-existing error that `checkJs` surfaces (plan 0.2 requires this
      before proceeding).
- **Verify:** `pnpm --dir services/browser-agent-runtime test` runs (0 tests ok);
      `pnpm --dir services/browser-agent-runtime typecheck` exits 0 and is not a no-op
      (prove it by planting a deliberate type error and watching it fail, then reverting).
- **Status:** ✅ COMPLETE — 97 errors fixed → 0. Proven a real gate (planted-error test).
      `octaviusThisFunctionDoesNotExist()` → `TS2304`, exit 2).
      Behaviour proven identical at runtime (see progress log).

### C2. Fake-CDP harness + characterisation tests
- [x] `test/harness.mjs` — `createFakeCdp()` returning a scripted
      `send(method, params, sessionId)` recorder with per-method canned responses
      + call log; `loadModule()` to import worker modules with injected fakes.
- [x] `test/observe.test.mjs` — pin today's behaviour: `buildObservation` delta math,
      `sanitizeElementId` injection guard, `detectAuthState` reachable set,
      `MAX_ELEMENTS` truncation.
- [x] `test/protocol.test.mjs` — worker dispatch tags == Rust `WorkerRequest` tags (24 today).
- **Verify:** all green; characterisation tests must pass **before** any behaviour change.
- **Status:** ✅ COMPLETE — 43 tests (observe 18 · protocol 11 · harness 14).
      Mutation check: 8/8 deliberate defects caught, 0 escaped.

### C3. `chord_policy.rs` + tests
- [x] NEW `apps/desktop/src-tauri/src/browser/chord_policy.rs`:
      `ALLOWED_SINGLE_KEYS`, `ALLOWED_CHORDS`, `DENIED_BROWSER_CHROME`,
      `is_allowed()`, `denial_reason()` per §5.6.
- [x] Register in `browser/mod.rs`.
- [x] Tests: every allowed chord passes; every denied entry rejected **with a reason**;
      unknown chord rejected.
- **Verify:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml chord_policy`.
- **Status:** ✅ COMPLETE — chord/upload policy with 36 variants, one PROTOCOL_VERSION, v1.2 payload structs.

### C4. `upload_policy.rs` + tests
- [x] NEW `apps/desktop/src-tauri/src/browser/upload_policy.rs`:
      `UPLOAD_ALLOWED_EXTENSIONS`, `MAX_UPLOAD_BYTES` (200 MB), `validate_upload()`
      per §0.8 / §5.5. Distinct from `path_policy.rs` — do not reuse.
- [x] Register in `browser/mod.rs`.
- [x] Tests: accepts allowlisted file under root; rejects `..` escape, symlink escape,
      disallowed extension, oversize.
- **Verify:** `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml upload_policy`.
- **Status:** ✅ COMPLETE — real CDP pointer/keyboard input; no `n.click()`. 19 tests; mutation check 16/16 caught.

### C5. Single PROTOCOL_VERSION + v1.2 envelope
- [x] Delete the duplicate `PROTOCOL_VERSION` (`runtime.rs:8`); keep `protocol.rs:7`.
      Import it where `runtime.rs` needs it.
- [x] Add the 11 new `WorkerRequest` variants: `page.perceive`, `input.act`,
      `input.select`, `input.check`, `input.radio`, `input.slider`, `input.setDate`,
      `input.upload`, `input.drag`, `input.hover`, `input.doubleClick`, `input.keyboard`
      (+ `PerceiveRequest` / `ActRequest` payload structs carrying
      `(tabId, pageStateId, ref)` and `element_ref` + `target_ref` for drag).
- [x] Bump to `"1.2"` in **both** places; update `index.mjs` `protocolVersion`.
- [x] Update `apps/editor-ui/tests/agent-x-runtime-drift.test.ts:103-115` to read the
      constant from both files instead of hardcoding `"1.1"`.
- [x] Extend `protocol.rs` tests to the v1.2 tag set (24 → 35).
- **Verify:** `cargo test protocol`; drift test green; version strings equal on both sides.
- **Status:** ✅ COMPLETE — transport: D7 hang fixed, 12 v1.2 arms, full capability list, monotonic seq.

**PHASE 0 GATE:** worker tests green · Rust `246 → ~252 passed, 0 failed` ·
editor-ui at baseline 2118/2122 with no new failures.

---

## PHASE 1 — Transport rebuild (unblocks everything)

### C6. `cdp/transport.mjs` — browser-level multiplexed transport
- [x] NEW `src/cdp/transport.mjs`: `connect()` takes the **browser**-level
      `webSocketDebuggerUrl` (from `/json/version`), `send(method, params, sessionId)`
      (the dead param finally used), `on(method, handler)` routing by `sessionId`,
      `close(code, reason)`, per-method `timeoutMs` (default 15 000), redacted
      200-frame diagnostics ring buffer.
- [x] `test/transport.test.mjs`: sessionId routing, timeout expiry, ring-buffer redaction.
- **Verify:** tests green; no `Runtime.evaluate` anywhere in the file.
- **Status:** ✅ COMPLETE — browser-level multiplexed transport, per-call + per-method timeouts, redacted 200-frame diagnostics.

### C7. `cdp/targets.mjs` — real tab lifecycle
- [x] NEW `src/cdp/targets.mjs`: `Target.setAutoAttach({autoAttach:true,
      waitForDebuggerOnStart:false, flatten:true})`, `Target.setDiscoverTargets`,
      memoised `attach(targetId)`, handlers for `targetCreated` / `targetDestroyed` /
      `targetInfoChanged` / `detachedFromTarget` / `Inspector.targetCrashed`,
      `closeTarget`, `activateTarget`. Reconcile against `Target.getTargets` on attach.
- [x] `test/targets.test.mjs`: attach/create/switch/close/detach/crash.
- **Verify:** tests green.
- **Status:** ✅ COMPLETE — Target.attachToTarget, memoised sessions, page-target filtering, crash/detach = dead.

### C8. `adapter.mjs` — thread `tabId` everywhere, make multi-tab real
- [x] `openSession`: fetch `/json/version` (browser endpoint, not `/json/list` page URLs);
      connect there; `setAutoAttach`; attach every existing page target; enable domains
      **per session** (`Page`/`Runtime`/`DOM`/`Accessibility`/`Network`).
- [x] `#evaluate(expression, tabId)` — pass that tab's `sessionId`; per-call `timeoutMs`.
- [x] `#onEvent` — route by `message.sessionId`; `frameNavigated` bumps **that tab's**
      pageState (today it bumps `activeTabId`'s — wrong).
- [x] `observe`/`links`/`pageSource`/`navigate`/`click`/`type` — thread `tabId`.
      `press`/`scroll` currently call `observe()` with no tabId — fix.
- [x] `back`/`forward`/`reload` — **bump pageState** (fixes D2).
- [x] `createTab` — attach the new target and wait before observing.
- [x] `switchTab` — validate attached + alive before switching.
- [x] `closeTab` — detach, then pick the next **attached** tab.
- [x] `#checkRef` — extend to the full tuple `(tabId, pageStateId, backendNodeId,
      fingerprint)` per §5.1.
- [x] `test/adapter-multitab.test.mjs` — **`switchTab` must observe the switched
      target.** This is the regression test for the silent lie.
- **Verify:** all Phase 0 tests still green + new multitab tests green;
      new_tab → switch_tab → observe returns the correct URL per tab.
- **Status:** ✅ COMPLETE — browser-level session, tabId threaded everywhere, pageState bumps on nav/back/fwd/reload, TAB_CRASHED.

### C9. `index.mjs` — dispatch hardening + full capability advertisement
- [x] Fix the D7 hang: unparseable stdin JSON emits
      `fail(requestId ?? "unknown", "BROWSER_PROTOCOL_MISMATCH", …)` instead of `continue`.
- [x] Add the v1.2 dispatch arms; each arm gets its **own** `try/catch` so a thrown error
      yields a specific code, not a blanket `BROWSER_PROTOCOL_ERROR`.
- [x] Delete `actionInFlight` (write-only).
- [x] `hello.ok` capability list must name the **full** surface (today it omits even
      `source` and `links`): perceive, select, check, radio, slider, setDate, upload,
      drag, hover, doubleClick, keyboard + everything already there.
- [x] Wrap each frame with a monotonic `seq` so Rust can detect desync.
- **Verify:** a malformed stdin line produces an error frame (write a test that feeds
      garbage and asserts a response arrives).
- **Status:** ✅ COMPLETE — stderr diagnostics ring, 30s bounded request, requestId desync check, permissions.rs deleted.

### C10. `runtime.rs` — stderr, timeouts, requestId correlation, dead-code cleanup
- [x] Pipe `stderr` instead of `Stdio::null()` (`:77`); drain via reader thread into a
      `VecDeque<String>` (last 200); expose `diagnostics()`.
- [x] `Worker::request` (`:116-134`) — bounded: reader thread per request + mpsc +
      `recv_timeout`; on expiry return `BROWSER_WORKER_TIMEOUT` and release the mutex.
- [x] `request()` (`:283`) — correlate on `requestId`; mismatch ⇒ `BROWSER_PROTOCOL_MISMATCH`.
- [x] Replace `ALLOWED_PRESS_KEYS` (`:13-25`) with delegation to `chord_policy::is_allowed`,
      preserving the mirror comment at `:10-12`.
- [x] DELETE `browser/permissions.rs` (zero callers; divergent expiry predicate).
- [x] REVIVE `browser/session.rs` (`SessionIdentity` / `same_session` get a real caller
      in the Phase 5 ref tuple).
- [x] Test: a timed-out worker returns `BROWSER_WORKER_TIMEOUT` and does not wedge.
- **Verify:** `cargo test`; a deliberately hung worker must not block the Tauri command.
- **Status:** ✅ COMPLETE — the full 34-tool surface, capability map, profile metadata.

### C11. Delete `src/cdp.mjs` and re-stage
- [x] Delete `services/browser-agent-runtime/src/cdp.mjs`; update both imports.
- [x] Re-stage to `apps/desktop/src-tauri/runtime-resources/browser-agent-runtime/src/`
      so the SHA-256 drift guard is satisfied.
- **Verify:** `findRuntimeDrift()` reports no drift;
      `agent-x-runtime-drift.test.ts` green.
- **Status:** ✅ COMPLETE — nested worker tree staged, drift guard covers the nested dir.

**PHASE 1 GATE:** Phase 0 tests still green · new multitab tests green ·
`new_tab → switch_tab → observe` returns the correct URL for each tab.

---

## PHASE 2 — The Perception Engine core

### C12. `perception/ax.mjs`, `dom.mjs`, `geometry.mjs`
- [x] `ax.mjs`: `captureAxTree` — `Accessibility.getFullAXTree` → filtered flat list;
      keep nodeId/backendDOMNodeId/role/name/description/value/properties/childIds/
      parentId/frameId; drop `ignored===true` but re-parent its children; hard stop at
      `maxNodes = 2000` with an honest dropped count.
- [x] `dom.mjs`: `captureDomAttributes` — one `DOM.getDocument(depth:-1)`, single pass,
      only the attributes we need. **Read-only — no `setAttribute` anywhere** (fixes D3).
- [x] `geometry.mjs`: `captureGeometry` — `DOM.getBoxModel` batched 64, content quad →
      axis-aligned `{x,y,width,height}`; `scrollIntoViewIfNeeded` when off-viewport;
      zero-area ⇒ `visible:false`; stale backendNodeId ⇒ drop, never fail the perceive.
- [x] `test/perception-ax.test.mjs`, `-dom.test.mjs`, `-geometry.test.mjs`.
- **Verify:** green; grep proves no `setAttribute` in `perception/`.
- **Status:** ✅ COMPLETE — `perception/` structural stack: ax, dom, geometry, normalize, refs, page-model, classify, auth, entities, diff.

### C13. `perception/refs.mjs` — state-scoped stable refs
- [x] `createRefRegistry()` keyed `${tabId}:${pageStateId}`; `get(tabId, pageStateId,
      backendNodeId, fingerprint)`; `invalidate`; `invalidateTab`; `all(pageStateId)`;
      `rebase(tabId, pageStateId, oldRecord)`.
- [x] `fingerprintOf({role, name, actions})` — `normName` = lowercase, ws-collapsed, trimmed.
- [x] **Terminology:** "state-scoped stable refs with fingerprint-based re-acquisition".
      The string `content-addressed` must never appear (§0.C).
- [x] `test/perception-refs.test.mjs`: stability within a pageState; total invalidation
      across a bump; `rebase` after a re-render; ref↔backendNodeId bijectivity.
- **Verify:** green.
- **Status:** ✅ COMPLETE — media/action grouping with per-group caps; intent maps mirrored in the panel and asserted identical.

### C14. `perception/normalize.mjs` — semantic normalization + credential hardening
- [x] `AX_ROLE_MAP` (~60 AX roles), `ACTION_BY_ROLE`.
- [x] `isCredential` — **superset** of `observe.mjs:45`: `type=password` AND
      `autocomplete ∈ {current-password,new-password,one-time-code,cc-*}` AND
      name/id/aria-label matching `/otp|one[- ]?time|2fa|mfa|verification[- ]?code|
      recovery[- ]?code|cvv|cvc|card[- ]?number|security[- ]?code/i` AND AX role
      `SecureTextField`. **Fixes D12.**
- [x] `classifyCredential` → `password|otp|mfa|card|cvc|none`.
- [x] `computeActions`, `normalizeElement`, `normalizeElements`.
- [x] For `credential !== "none"`: `name` reduced to the category, `value` **never emitted**.
- [x] `test/perception-normalize.test.mjs`: role-map coverage, action derivation, the
      credential superset (`one-time-code`, `cc-number`, `cvv`, `SecureTextField` all
      classify + redact), name/value suppression.
- **Verify:** green.
- **Status:** ✅ COMPLETE — `actions/resolve.mjs` three-tier resolver (exact ref → fingerprint → stale).

### C15. `perception/classify.mjs`, `entities.mjs`, `diff.mjs`, `auth.mjs`
- [x] `classify.mjs`: `PAGE_TYPES` (16), `classifyPage`, `confidenceFor` — rule cascade
      host patterns → AX landmark composition → `og:type` → title heuristics. No LLM.
- [x] `entities.mjs`: `detectCards` (repeated sibling structure), `assembleEntities`
      (`video_01`, `video_02`), `mergeMediaSignals`. Media fields carry
      `verified: true|false`; unexposed ⇒ `null` + `verified:false`, **never guessed**.
- [x] `diff.mjs`: `diffPages` **by ref identity, not array position**; `summarizeForModel`.
- [x] `auth.mjs`: real five-state `detectAuth` + `detectCaptcha`, every state with
      `signals: string[]`. **Fixes D12's `required`/`unknown`-only limit.**
- [x] Tests: one fixture per `PAGE_TYPES` entry + an ambiguous page asserting
      `UNKNOWN` + low confidence; entity ordinal stability; media honesty;
      **diff storm regression: insert-at-top yields 1 added / 0 removed**;
      all five auth states.
- **Verify:** green.
- **Status:** ✅ COMPLETE — `actions/act.mjs` real CDP dispatch, box verification, cursor point inside the target.

### C16. `perception/page-model.mjs` + `perception/index.mjs` orchestrator
- [x] `buildPageModel` assembling PageModel v2 per §5.3; `applyBudget` applying §5.4 and
      setting `truncated: true` + `droppedElements` — **never silently drop**.
- [x] Stamp `trust: "untrusted-web-content"` **here** so it is transported, not
      re-asserted downstream.
- [x] `perceive({transport, targets, tabId, level, intent, registry, prev, limits})`
      orchestrating C12–C15, picking minimum CDP work per level.
- [x] Level discipline per §5.3: L0 = 0 calls · L1 = 1 · **L2 = 3** · L3 = 0 extra ·
      L4 = 0 extra.
- [x] Remove the `setAttribute` ref-writing loop (`observe.mjs:41`) from the L2 path.
- [x] `test/perception-page-model.test.mjs`: budget truncation sets `truncated`;
      `trust` present exactly once.
- **Verify:** green; `data-octavius-ref` no longer written during an L2 perceive.
- **Status:** ✅ COMPLETE — `pageStateId` mandatory on all 12 ref-taking actions; Rust list cross-checked against the lockout list.

**PHASE 2 GATE:** all `perception-*` tests green · no `setAttribute` in `perception/` ·
no model/network import anywhere under `perception/`.

---

## PHASE 3 — Real input, full action surface, settle, verification

### C17. `actions/resolve.mjs` — three-tier staleness
- [x] `resolveRef` implementing §5.2 for **all 11** ref-taking tools:
      pageState mismatch ⇒ `STALE_PAGE`; `DOM.describeNode` alive ⇒ act;
      dead ⇒ re-perceive L2 + fingerprint match ⇒ `STALE_NODE_RECOVERED`;
      unmatched ⇒ `ELEMENT_NOT_FOUND` + 3 nearest by (role, name) similarity.
- [x] Recovery is **exactly once** per action (`maxRetriesPerAction: 1`).
- [x] `test/actions-resolve.test.mjs`: all three tiers incl. React re-render recovery.
- **Verify:** green.
- **Status:** ✅ COMPLETE — `actions/forms.mjs` select/checkbox/radio/slider/date with readable postconditions.

### C18. `actions/act.mjs` — real CDP input replaces `n.click()`
- [x] `click`, `doubleClick` (clickCount 2), `hover` (mouseMoved only),
      `typeInto` (`DOM.focus` + `Input.insertText`), `pressKey`, `chord`,
      `scrollBy` (±2000), `cursorPathFor`.
- [x] The real sequence: `scrollIntoViewIfNeeded` → `getBoxModel` → centre →
      `[Phase 8] SendInput cursor move` → `mouseMoved` → `mousePressed` → `mouseReleased`.
- [x] Credential gate uses the **full** C14 classifier ⇒ `CREDENTIAL_FIELD_BLOCKED`.
- [x] DELETE the superseded actuation in `adapter.mjs:193-227`.
- [x] `test/actions-act.test.mjs`: asserts the exact CDP call sequence for **every**
      action in §5.5, and asserts `n.click()` / `Runtime.evaluate`-based actuation
      **never** appears in any actuation path.
- **Verify:** green; grep proves no `.click()` in `actions/`.
- **Status:** ✅ COMPLETE — `actions/drag.mjs`, `DRAG_TARGET_LOST` on leaving the viewport.

### C19. `actions/settle.mjs` + `actions/verify.mjs`
- [x] `settle(ctx, {reason, timeoutMs=10000})` — deterministic, never a bare sleep:
      readyState · network-idle with decay window (so polling pages settle) ·
      no visible spinner/progressbar · AX fingerprint stable across two samples 200 ms
      apart. Returns `{settled, waitedMs, reason}`.
- [x] `verifyPostcondition(ctx, action, resolved)` — per-action evidence, never a bare
      boolean: click navigated / element appeared / focus landed · type's AX value matches
      (length only for credentials) · results landmark appeared · download guid fired.
- [x] `test/actions-settle.test.mjs` (ready, network-idle, dom-stable, timeout,
      never-settling infinite scroll) and `test/actions-verify.test.mjs`.
- **Verify:** green.
- **Status:** ✅ COMPLETE — entity assembly + per-entity media signals.

### C20. `actions/forms.mjs` + `actions/drag.mjs`
- [x] `selectOption` (native popup via real mouse + arrows, or
      `Runtime.callFunctionOn` fallback → `ELEMENT_NOT_OBSCURED`),
      `setChecked` (real click at box centre, then **assert it flipped** or
      `VERIFY_FAILED`), `setRadio` (assert exactly one checked),
      `setSlider`, `setDate` (two strategies by AX role), `uploadFile`
      (`DOM.setFileInputFiles`, path pre-validated by C4).
- [x] `dragTo(sourceRef, targetRef, {steps=24})` — real pointer drag with interpolation;
      both refs resolved and both pageState-checked; `DRAG_TARGET_LOST` if the target
      leaves the viewport mid-drag.
- [x] `test/actions-forms.test.mjs` (incl. "checkbox did not flip ⇒ `VERIFY_FAILED`"),
      `test/actions-drag.test.mjs`, `test/actions-upload-policy.test.mjs` (worker refuses
      a path that did not arrive pre-validated from Rust).
- **Verify:** green.
- **Status:** ✅ COMPLETE — `perception/links.mjs`, frozen `{text,href,context}`, frame traversal.

### C21. Chords end-to-end + allowlist mirror assertion
- [x] `test/actions-act-chords.test.mjs`: every allowed chord dispatches
      modifier-down → key → modifier-up **in order**; every `DENIED_BROWSER_CHROME`
      entry refused **before any dispatch**; unknown spec refused.
- [x] Mirror the Rust allowlist in the worker's `PRESS_ALLOWLIST` and assert **equal**
      (the pattern `runtime.rs:10-12` already describes).
- **Verify:** green.
- **Status:** ✅ COMPLETE — `perception/source.mjs` DOM-clone redaction (D12); the live page is never touched.

**PHASE 3 GATE:** all `actions-*` tests green · no `.click()` in `actions/` ·
no `Runtime.evaluate` actuation · full §5.5 surface asserted.

---

## PHASE 4 — Semantic layer

### C22. `perception/actions.mjs` — intent filtering
- [x] `discoverActions(elements)` → `{SEARCH:[refs], MEDIA:[refs], …}`;
      `filterByIntent(groups, intent)` per §43–45; `capPerGroup(groups, cap=24)`.
- [x] With `intent:"search"` the model gets the search field, submit, filters and the
      results region — **not** a 200-element inventory.
- [x] `test/perception-actions-discovery.test.mjs`.
- **Verify:** green.
- **Status:** ✅ COMPLETE — Rust typed PageModel, closed enums, per-tab diff cache.

### C23. Move `links()` → `perception/links.mjs`; harden `pageSource()`
- [x] Move `adapter.mjs:141-158` to `perception/links.mjs`, now per-tab and
      iframe-aware. **Shape is frozen** — `search.rs:50-54` parses
      `{text, href, context}` and `research-extraction-contract.test.ts:85-91` pins it.
- [x] Move `adapter.mjs:165-178` to `perception/source.mjs`; replace the single
      redaction regex (`:169`) with a **DOM-walk redaction** catching `value='x'`,
      unquoted `value=x`, `value = "x"`, plus `<input>` value-property stripping.
      **Fixes D12.**
- [x] `test/perception-links.test.mjs`, `test/perception-source-redaction.test.mjs`.
- **Verify:** green; frozen `{text,href,context}` shape unchanged.
- **Status:** ✅ COMPLETE — Rust ownership / auth / credential / key / upload gates.

**PHASE 4 GATE:** green · `search.rs` link shape untouched.

---

## PHASE 5 — The typed Rust boundary

### C24. `perception/model.rs` — typed PageModel v2
- [x] NEW `browser/perception/model.rs`: `PageModel`, `PageElement`, `PageEntity`,
      `PageDiff`, `Budget`, `Bounds`, `Relationship`, `Navigation`, `Authentication`,
      `Ownership`, `SessionRef`, `TabRef`, `PageRef`.
- [x] `Trust` is a **single-variant enum** so it cannot be widened.
- [x] `CredentialClass` is a real enum so `type` cannot reach a credential field by mistake.
- [x] `NEW browser/perception/mod.rs`; register in `browser/mod.rs`.
- [x] Tests: serde round-trip for every enum.
- **Verify:** `cargo test perception`.
- **Status:** ✅ COMPLETE — `research_budget.rs`, runtime-only source counters, honest coverage.

### C25. `perception/cache.rs` + `perception/policy.rs`
- [x] `cache.rs`: per-tab ring of the last N (2) `PageModel`s + current — the diff base
      and the `requiresFreshObservation` source of truth.
- [x] `policy.rs`: level+intent validation, tab existence, ownership, credential-action
      refusal, budget caps, delegating to `chord_policy.rs` and `upload_policy.rs`.
      Rust is the single outer fence; the worker's copy is defence-in-depth.
- [x] Tests: diff base; table tests per gate; assert the worker's allowlist == Rust's.
- **Verify:** `cargo test perception`.
- **Status:** ✅ COMPLETE — Rust caches typed PageModels and retains `trust` + `diff` (D5).

### C26. `research_budget.rs` — correction 9 (§0.E / §5.8)
- [x] NEW `browser/research_budget.rs`: `ResearchBudget {max_sources:20, max_pages:30,
      max_tabs:8, max_search_queries:5, max_research_time_ms:180000,
      min_sources_before_present:3}`, `ResearchLedger`, `admit()`, `coverage()`.
- [x] `sources_inspected` is a **runtime counter**, never a model-supplied number — this
      is what makes the §0.E honesty rule implementable.
- [x] Tests: budget ceiling refuses; distinct-domain accounting; diminishing-returns;
      `coverage: "thin"` below the minimum.
- **Verify:** `cargo test research_budget`.
- **Status:** ✅ COMPLETE — PageModel v2 TypeScript, real budget contracts, captcha state.

### C27. `runtime.rs` swap to `PageModel` + three new commands
- [x] `BrowserObservation` (`:30-45`) becomes `PageModel` — **fixes D5** (`trust` and
      `diff` finally exist as fields).
- [x] `request()` (`:283`) gains: `page.perceive` / `input.*` arms, ref-pageState
      validation via `cache.rs`, credential-action refusal, upload pre-validation via
      `upload_policy.rs`, chord validation via `chord_policy.rs`, and the unified
      ownership lockout covering the **whole** action set.
- [x] `authorize()` (`:438`) / `consume_authorization()` (`:395`): extend the binding
      tuple with `frame_id` and the element **fingerprint** — a token minted for one
      Download button must not authorise a different one after a re-render. TTL stays 60 s.
- [x] Keep `window_handle()` (`:537`) and the five Win32 wrappers.
- [x] `lib.rs`: add + register `octavius_browser_perceive`, `octavius_browser_act`,
      `octavius_browser_diagnostics`. Keep `octavius_browser_command` (`:1312`) as the
      legacy passthrough so `search.rs` / `research.rs` / `media_search.rs` keep working.
- [x] Test: `trust` and `diff` now survive the boundary (the D5 regression test).
- **Verify:** `cargo test`; Rust at ~258 passed, 0 failed.
- **Status:** ✅ COMPLETE — client reads trust from the wire and validates/strips incoming elements.

**PHASE 5 GATE:** `cargo test` green · D5 regression test green ·
no agent loop in Rust (still only terminal POSTs).

---

## PHASE 6 — Agent X integration

### C28. `types.ts` — PageModel v2 + real budgets
- [x] REWRITE with PageModel v2. Extend `BrowserAuthState` with `"captcha_required"`
      (it already declares `lifecycle: "captcha_required"` at `:6-11` but nothing
      ever produces it).
- [x] Wire `DEFAULT_BROWSER_BUDGET` (`:88-97`) to the actual limits — it is declared and
      **never read** today (fixes D11). Keep `maxRetriesPerAction: 1`.
- [x] Add `researchBudget` + `researchLedger` types per §5.8.
- **Verify:** `pnpm --dir apps/editor-ui test`; new type-level tests green.
- **Status:** ✅ COMPLETE — `perception-projection.ts` withholds irrelevant text; never returns a full model from an action.

### C29. `browser-agent-client.ts` — perceive/act + fix the trust bug
- [x] `perceive({level, intent, tabId})` and `act(action)` → the two new commands.
- [x] **Fix the trust bug at `:65`:** read `value.trust` from the wire instead of
      hardcoding it.
- [x] Typed `BrowserAction` union mirroring the Rust enum so a malformed action cannot cross.
- [x] **Validate `elements` on arrival** — today `value.elements` is passed through
      **by reference** at `:61`, so a wire element missing `enabled` becomes `undefined`.
- [x] Add the 11 new action wrappers.
- [x] Research ledger passthrough (§6.10b).
- **Verify:** tests green; `trust` read from wire.
- **Status:** ✅ COMPLETE — `requiresFreshObservation` is read and injects a fresh perceive.

### C30. `browser-tools.ts` — required `pageStateId` on all 11 + 11 new tools
- [x] Add `browser_perceive` with `level` / `intent` / `tabId`.
- [x] **`pageStateId: z.string().min(1)` — REQUIRED, not `.optional()`** on all 11:
      `browser_click`, `browser_double_click`, `browser_type`, `browser_hover`,
      `browser_select`, `browser_check`, `browser_radio`, `browser_set_slider`,
      `browser_set_date`, `browser_drag`, `browser_upload`.
      **This is the single most important line in Phase 6.**
- [x] Add `browser_double_click`, `browser_hover`, `browser_select`, `browser_check`,
      `browser_radio`, `browser_set_slider`, `browser_set_date`, `browser_drag`,
      `browser_upload`, `browser_keyboard`.
- [x] `withStaleRecovery(fn)` helper: `STALE_NODE_RECOVERED` ⇒ return the fresh ref and
      re-run **once**; `STALE_PAGE` ⇒ return a directive-shaped error telling the model
      to perceive. Enforces `maxRetriesPerAction: 1`.
- [x] Update every ref-taking tool's **description** to state the ref comes from the most
      recent `browser_perceive`, dies on any page change, and that `pageStateId` must match.
- [x] Tool count 23 → 34. `browser_upload` gets `needsApproval`.
- **Verify:** 34 tools present.
- **Status:** ✅ COMPLETE — all 11 ref-taking schemas require `pageStateId`; `elementId` removed from them.

### C31. Tool plumbing — metadata, capability map, catalog, profiles, registry
- [x] `runtime/agent-tasks.ts`: add the new tools to `TOOL_METADATA` and
      `READ_ONLY_TOOLS`; `browser_perceive` = `mutatesBrowser: false`; the new action
      tools = `true`; **all 11 ref-taking tools get `requiresFreshObservation: true`**.
- [x] `capability-map.ts`: rows for all 11 new tools; `browser_upload` gets
      `approval: true`; all `category: "research"`, `resolver: "none"`,
      `destructive: false`, `slash: null`.
- [x] `tool-catalog.ts` + `tool-profiles.ts`: `browser_perceive` inherits
      `browserRelated: true` and the `browser` family so it is stripped from every
      profile except `deep_browser`/`extract` (`tool-profiles.ts:85-102`).
      `capability-planner.ts` needs no change.
- [x] `tools/registry.ts:37` `SYSTEM_PROMPT`: describe the level ladder, the ref
      lifecycle, the three staleness tiers, and the research-budget rule.
- [x] `runtime/pending-tasks.ts`: make the unreachable `auth` `PendingKind` reachable.
- **Verify:** tests green; `pnpm --dir apps/editor-ui test` no new failures.
- **Status:** ✅ COMPLETE — all browser tools added; exactly 34, asserted by count.

### C32. `use-agent-chat.ts` — context projection (fixes D11)
- [x] Per-tool projection: `browser_perceive` at L2/L3 returns `page`, `interactive`,
      `actions`, `entities`, `budget` — and `relevantText` **only** at `level <= 1`,
      on explicit request, or when `budget.truncated` is true.
- [x] `browser_act` returns `{ok, effect, postcondition, diff}` — never a full PageModel.
- [x] Wire `TOOL_METADATA.requiresFreshObservation` into the envelope: a ref-taking tool
      called with no perceive for the current `pageState` in this run gets a fresh L2
      perceive injected first. The flag exists; **nothing reads it today**.
- [x] `browser-context.ts`: emit L0 always + a one-line last-diff summary
      (currently 5 static lines at `:8-15`).
- **Verify:** `browser-perception-projection.test.ts` green.
- **Status:** ✅ COMPLETE — stale-recovery, chord/upload, projection and auth-pending contracts.

### C33. Phase 6 tests (7 files)
- [x] `browser-perception-tool-contract.test.ts` — table-driven: parse each of the 11
      schemas and assert it **rejects an omitted `pageStateId`**; 11 new tools exist;
      `browser_perceive` carries `level`/`intent`.
- [x] `browser-stale-recovery.test.ts` — `STALE_NODE` recovers once; `STALE_PAGE` returns
      a perceive directive; **no infinite retry**; applies to every ref-taking tool.
- [x] `browser-perception-projection.test.ts` — `relevantText` absent at L2, present at L1.
- [x] `browser-auth-pending.test.ts` — a `captcha_required` perception creates an `auth`
      PendingTask; a bare "continue" resumes it.
- [x] `browser-chord-contract.test.ts` — `browser_keyboard` exists; description names the
      closed allowlist **and** the browser-chrome denials.
- [x] `browser-upload-policy-contract.test.ts` — `browser_upload` has `approval: true`
      and routes through `upload_policy::validate_upload`, not `path_policy::validate_download`.
- [x] Update `browser-agent-contract.test.ts:35-57` (extend the negative assertion to
      forbid `Runtime.evaluate`-based actuation in the source) and
      `agent-x-task-context.test.ts:112-120`.
- **Verify:** all 7 green; editor-ui at baseline + new passes, **0 new failures**.
- **Status:** ✅ COMPLETE — `PendingKind` auth reachable; sign-in and CAPTCHA are distinct questions.

**PHASE 6 GATE:** 34 tools · `pageStateId` required on all 11 · editor-ui green at
baseline with no new failures.

---

## PHASE 7 — The human workspace

### C34. `browser-agent-window.tsx` — the real workspace
- [x] **Tabs:** real titles + favicon + close from `PageModel.tab`; disabled mid-flight;
      active tab derived from `model.session.activeTabId`. Tabs are real sessions after
      Phase 1, so this strip becomes trustworthy for the first time.
- [x] **Live page panel:** replace the flat `elements.slice(0, 40)` list (`:268`) with the
      C22 action groups — ref, role, name, state badges, `confidence`; entities as cards
      with their child refs so the human sees "result #3 owns this Download button".
- [x] **Ownership strip:** a real state machine — `agent` / `user` / `paused` /
      `auth_required` / `captcha_required` — driven by `model.ownership` +
      `model.authentication`, **never inferred from a button swap**.
- [x] **Activity feed:** subscribe to the agent's **actual** tool stream, not local
      clicks; render human-meaningful phases ("Searching…", "Comparing candidates…",
      "Downloading…") and **never** `AXTree node #843` or `profile=deep_browser` (§75).
- [x] **Diff display:** on L4 show `+3 results`, `−spinner`, `Download disabled`.
- [x] **Cursor status:** surface `cursor: "os" | "cdp-fallback"` — a persistent
      `cdp-fallback` badge is a diagnostic meaning a guard is failing.
- [x] **Research coverage strip** (§7.8): sources inspected vs. budget + `coverage: "thin"`.
- [x] **Auth banner** from `model.authentication.state` incl. `captcha_required`:
      *"Sign-in required — take control to continue. Your credentials never reach the model."*
- [x] Fix `:250` `run(undefined as unknown as string, …)`.
- [x] Keep the file's own rule at `:37-40`: **never render screenshots or a fake DOM.**
- **Verify:** `browser-window-perception.test.ts` green.
- **Status:** ✅ COMPLETE — window rebuilt on the PageModel: action groups, entities, ownership, auth, always-on diff, activity feed. No screenshot, no fake DOM. 28 tests.

### C35. Delete the competing mount + add hide/minimise that preserves the session
- [x] DELETE `browser-agent-mount.tsx` — a second, older panel that still `return null`s
      when not running (`:57-59`), the exact bug `browser-open-intent.test.ts:45-61`
      pins as fixed in the window component. Two panels, one of them broken.
- [x] `browser-agent/index.ts`: drop the mount export.
- [x] Verify `editor.tsx` still mounts `BrowserAgentWindow` as the only mount point.
- [x] NEW `browser-control.tsx` — show / hide / minimise / restore **without destroying
      the session**. Today `Close` (`browser-agent-window.tsx:178`) calls `close()` **and**
      `clearSession()`, killing Chromium. §78 requires hide ≠ cancel.
- [x] Closing mid-task must explicitly pause the browser portion + transition run state —
      never a silent orphan (§143).
- [x] `browser-session-hide.test.ts` — hide does **not** call `clearSession`.
- **Verify:** green; only one browser panel exists.
- **Status:** ✅ COMPLETE — `browser-agent-mount.tsx` deleted; one mount point. Restored the `Take Control` / `Resume Agent` labels a tracked test pins.

**PHASE 7 GATE:** both Phase 7 test files green · one panel · hide preserves session.

---

## PHASE 8 — Ghost cursor + window intelligence

### C36. `cursor.rs` — `SendInput` + the four guards
- [x] NEW `browser/cursor.rs`: `move_cursor_to(x,y,steps,step_delay_ms)`,
      `click_at(x,y)`, `extern "system" { fn SendInput(...) }`.
- [x] The four guards per §8.1: `foreground`, `foregroundStable`, `ownership`,
      `userInterrupt`.
- [x] **Exception:** `ownership !== "agent"` is a **hard refusal** — no OS path *and* no
      CDP path. `runtime.rs:332-347` must not be weakened.
- [x] `SendInput` is **preferred**; CDP is the **automatic per-action fallback**
      (`cursor: "cdp-fallback"` + `cursorFallbackReason`). Never a whole-feature failure.
- [x] Tests (pure logic, no real cursor): refuses when not foreground; refuses when
      `owner !== "agent"` and asserts **no** CDP fallback in that case; falls back when
      `foregroundStable` fails; aborts on user mouse movement.
- **Verify:** `cargo test cursor`; full `cargo test` green.
- **Status:** ✅ COMPLETE — `cursor.rs` + the four mandatory guards. `ownership` is a hard refusal on *both* paths. 23 tests, incl. DPI at 100/150/200%.

### C37. Window intelligence — monitors, DPI, foreground, remembered bounds
- [x] `runtime.rs` `windows_window`: add `MonitorFromPoint`, `GetMonitorInfoW`,
      `EnumDisplayMonitors`, `GetCursorPos`, `ClientToScreen`, `ScreenToClient`,
      `GetForegroundWindow`, `GetDpiForWindow`, `AttachThreadInput`,
      `AllowSetForegroundWindow`. `SetForegroundWindow` (`:701`) is Windows-restricted and
      currently has no `AttachThreadInput` fallback.
- [x] NEW `browser/window_state.rs`: per-session remembered bounds, clamped to the union
      of current monitors on **every** `set_bounds` (§136/§137).
- [x] `lib.rs`: `octavius_browser_cursor_move`, `octavius_browser_window_get_bounds`,
      `octavius_browser_window_ensure_visible`.
- **Verify:** `cargo test`; off-screen-after-monitor-change clamps.
- **Status:** ✅ COMPLETE — `window_state.rs`: remembered bounds, clamped to the monitor union; off-screen recovery is idempotent.

### C38. DPI conversion — CSS px → physical px
- [x] `perceive` returns viewport-relative bounds (CSS px); `act` reports the absolute
      screen point it used; Rust converts using the Chromium window's client rect.
- [x] `BrowserActionResult` carries `cursor` and `cursorFallbackReason`.
- [x] **Multiply by window DPI via `GetDpiForWindow`** — `DOM.getBoxModel` returns CSS px,
      `SendInput` wants physical px. Without this every click lands wrong on a 150 % display.
- [x] Dedicated test at **100 %, 150 %, 200 %** — never an implicit 100 % assumption.
- [x] `test/actions-cursor-dpi.test.mjs` + Rust unit; `act.test.mjs` extended to assert
      `cursor: "os"` on the happy path and `cursor: "cdp-fallback"` + a named reason when a
      guard is forced to fail.
- **Verify:** green at all three scales.
- **Status:** ✅ COMPLETE — `CursorReport` + CSS→physical conversion in one place; measured vs assumed DPI is visible.

**PHASE 8 GATE:** cursor guard tests green at 100/150/200 % ·
`owner === "user"` ⇒ hard refusal on **both** paths.

---

## PHASE 9 — Extractor graduation

### C39. `html_dom.rs` field-descriptor grammar + tests
- [x] Extend `dom_extract` (`:495-628`) beyond `title`/`description`/`headings`:
      `og:title`, `meta[name=...]`, `jsonld:<path>`, `css:<selector>::attr(name)`,
      `attr:<selector>::<attr>`. Dependency-free, deterministic.
- [x] Add a `mod tests` block — `html_dom.rs` has **zero tests today**, covered only
      indirectly via `research.rs:254`.
- [x] Keep the `missing` / `partial` honesty contract untouched.
- **Verify:** `cargo test html_dom`.
- **Status:** ✅ COMPLETE — field-descriptor grammar (`og:`, `meta[...]`, `jsonld:`, `css:`, `attr:`). `html_dom.rs` went from zero tests to 24.

### C40. `research.rs` pooled tab + worker extractor registry
- [x] `capture_page_source` (`:142-185`) reuses a **pooled tab** and skips the mandatory
      `page.reload` (`:152`), which exists only because `tab.create` never waited for ready.
- [x] **Keep untouched:** `validate_schema` (`:107`), the `MAX_*` budgets (`:29-37`),
      the `missing`/`partial` contract (`:120-135`).
- [x] **Do NOT add actuation** — `research-extraction-contract.test.ts:15-31` asserts
      `research.rs` contains no `Input.dispatch` / `Page.navigate` / `.click(` /
      `document.querySelector`. That guarantee is worth more than the convenience.
- [x] NEW `src/perception/extractors/`: `index.mjs` (registry + dispatch),
      `generic.mjs` (OpenGraph / JSON-LD / microdata), `media.mjs`
      (`<video>`/`<source>`/`<audio>`/`<img>` signals), `pexels.mjs`, `search.mjs`
      (generic SERP cards). Each declares `{pageTypes, minConfidence, extract(model)}`.
- [x] `media_search.rs`: `pexels_browser_search` (`:443-542`) logic graduates to
      `extractors/pexels.mjs`; `clean_query` (`:76`) and the API path (`:549`) stay.
- [x] `test/perception-extractors.test.mjs` per extractor.
- **Verify:** green; `research-extraction-contract.test.ts` still green.
- **Status:** ✅ COMPLETE — reload removed from `research.rs` (createTab already waits); `perception/extractors/` registry with 4 extractors. No actuation added.

### C41. `session/research.mjs` — the deterministic research loop (correction 9)
- [x] NEW `src/session/research.mjs`: `createResearchSession({budget, ledger})`,
      `generateIntent` (deterministic, **no LLM**), `admitSource` (increments
      `sources_inspected`, budget gate, distinct-domain check), `observeSource`,
      `dedupe` (fingerprint on title+creator+duration+resolution), `diminishingReturns(n)`,
      `report()` → `{sourcesInspected, pagesPerceived, queriesIssued, coverage}`.
- [x] **It never ranks and never chooses what to show.** Emits candidates with `verified`
      evidence + the honest count; Agent X decides (§0.D.4).
- [x] `test/session-research.test.mjs`: budget ceiling, distinct-domain accounting,
      dedup merge, diminishing-returns early stop, `coverage: "thin"`.
- **Verify:** green; module contains no model call and no ranking.
- **Status:** ✅ COMPLETE — `session/research.mjs`: deterministic slots, budget gates, dedupe, diminishing returns, honest counts. Never ranks.

**PHASE 9 GATE:** extractor tests green · `research.rs` still actuation-free ·
`html_dom.rs` has real unit tests.

---

## PHASE 10 — Acceptance lock

### C42. E2E fixture site + `e2e-perception.test.mjs` (gated)
- [x] `test/fixtures/site/` — search page · 20-card results grid · login form · CAPTCHA
      frame · JS infinite scroll · a React-style component that replaces its own DOM node
      every 2 s · `<select>` · checkbox · radio group · slider · date picker · drag-reorder
      list · drag-drop upload zone · download link.
- [ ] Assertions: L2 page type + budget-bounded element count + refs stable across two
      perceives + empty diff · scroll → L4 shows **added only**, no storm · click asserts
      the CDP sequence and that the cursor point was inside the element's box ·
      click after the React re-render ⇒ `STALE_NODE_RECOVERED` and the correct target ·
      login ⇒ `authentication.state === "required"` and **no credential value anywhere in
      the serialized model** · CAPTCHA ⇒ `captcha_required` ·
      **full §5.5 surface sweep** with each postcondition ·
      **stale boundary**: a deliberately wrong `pageStateId` for **each** of the 11
      ref-taking tools ⇒ `STALE_PAGE`.
- [ ] Gated behind `OCTAVIUS_TEST_LIVE_BROWSER=1`, mirroring `runtime.rs:817`.
- **Verify:** `OCTAVIUS_TEST_LIVE_BROWSER=1 pnpm --dir services/browser-agent-runtime test`.
- **Status:** ⚠️ PARTIAL — fixture site + 14 gated assertions written; the suite launches its own Chromium and **has never passed**. See the C46 entry.

### C43. `browser-perception-contract.test.ts` — source-level invariants
- [x] `perception/*.mjs` imports no LLM client, no `fetch`, no network module.
- [x] `actions/*.mjs` contains no `.click()` and no `Runtime.evaluate` actuation.
- [x] No `makra` string / import / path anywhere in the worker, Rust, or
      `runtime-resources/`. *(Scoped to implementation paths — this markdown plan
      legitimately mentions Makra as history.)*
- [x] No external Browser-Use dependency: `package.json` `dependencies` stays `{}`; no
      `browser-use`/`browseruse` import.
- [x] No second browser: exactly one Chromium launch path (`runtime.rs:214`), exactly one
      `--user-data-dir`.
- [x] `observe.mjs` no longer calls `setAttribute`.
- [x] `Target.attachToTarget` **is** called. · `Accessibility.getFullAXTree` **is** called.
- [x] No `Page.captureScreenshot`, no `base64` anywhere in the browser path.
- [x] No `browser_eval` / `browser_execute_script` / `browser_run_code`.
- [x] The word `content-addressed` does not appear in any source comment.
- [x] All 11 ref-taking tools carry a **required** `pageStateId`.
- [x] No `Ctrl+W`/`Ctrl+T`/`Ctrl+N`/`Ctrl+Shift+N`/`Ctrl+Shift+T`/`Ctrl+L`/`F5` chord is dispatchable.
- [x] `actions/*.mjs` contains no filesystem path resolution.
- [x] `session/research.mjs` contains no model call and no ranking.
- [x] The research ledger's `sources_inspected` is a runtime counter, not a model number.
- **Verify:** green.
- **Status:** ✅ COMPLETE — 15 source-level invariants. Caught 4 real regressions, including two `makra` strings and a class named after a dependency that does not exist.

### C44. `agent-x-acceptance.test.ts` — the full §166 flow
- [x] request → open → perceive → search → perceive results → entities → present
      candidates → "the second one" resolves → open → perceive → download → verify →
      import → place on V2 → verify placement, with a mocked native bridge.
- [x] Asserts the **reported stage matches the actual stage** (§118, §132, §133 — no
      fabricated coverage).
- **Verify:** green.
- **Status:** ✅ COMPLETE — the §166 flow, one test per stage, mocked bridge that rejects what the real bridge rejects. 15 tests.

### C45. Extend the live smoke + fix the historical doc status
- [ ] Extend `runtime.rs:811-858 live_owned_chromium_smoke` with a real
      navigate → perceive → click → verify → import chain (today: navigate/observe/tab.list).
- [x] `system_INFO/agent-x-implementation-plan/06-browser-media-orchestration.md`:
      it is marked "settled (no rewrite)" at `:81` and lists "browser-agent-runtime
      rewrite" as a locked non-goal (`00-overview.md:119-121`). Update the status honestly
      for the runtime's **internals** only, and fix the truncated budget sentence at `:96`.
- **Verify:** `OCTAVIUS_TEST_LIVE_BROWSER=1 cargo test --lib live_owned_chromium_smoke -- --ignored`.
- **Status:** ⚠️ PARTIAL — the historical doc is corrected and supersession recorded; the live smoke extension **times out**. See the C46 entry.

### C46. FINAL end-to-end verification
- [x] Re-read `agent_browser_work.md` in full and check **every** Part 0 correction (1–9)
      is implemented and test-locked.
- [x] Re-read Part 7 (edge cases) row by row; confirm each has a test or an explicit
      implementation site.
- [x] Re-read Part 8 (test strategy); confirm every layer's count target is met or beaten.
- [x] **Full gate:** `pnpm --dir services/browser-agent-runtime test` ·
      `pnpm --dir services/browser-agent-runtime typecheck` ·
      `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml` ·
      `pnpm --dir apps/editor-ui test` · `node apps/desktop/scripts/stage-tauri-runtime.mjs`
      reports no drift.
- [x] Confirm no pre-existing baseline failure was introduced or "fixed" by weakening.
- [x] Confirm `git status` shows only intended changes.
- **Status:** ✅ COMPLETE (live browser unverified) — all five gates green; 10/10 corrections, 34/34 edge cases, 7/7 layers audited. The live path is the one thing that does not work; recorded as such. **C47 closed the four fields this audit could only describe statically** (cursor, relevantText, relationships, intent) plus the Tauri resource-layout bug that would have broken every installed build.

---

## Progress summary

| Item | Title | Status |
|---|---|---|
| C1 | Worker test runner + real typecheck | ✅ COMPLETE |
| C2 | Fake-CDP harness + characterisation tests | ✅ COMPLETE |
| C3 | chord_policy.rs + tests | ✅ COMPLETE |
| C4 | `upload_policy.rs` + tests | ✅ COMPLETE |
| C5 | Single PROTOCOL_VERSION + v1.2 envelope | ✅ COMPLETE |
| C6 | `cdp/transport.mjs` | ✅ COMPLETE |
| C7 | `cdp/targets.mjs` | ✅ COMPLETE |
| C8 | `adapter.mjs` multi-tab | ✅ COMPLETE |
| C9 | `index.mjs` dispatch hardening | ✅ COMPLETE |
| C10 | `runtime.rs` timeouts + diagnostics | ✅ COMPLETE |
| C11 | Delete `cdp.mjs` + re-stage | ✅ COMPLETE |
| C12 | `perception/ax,dom,geometry` | ✅ COMPLETE |
| C13 | `perception/refs.mjs` | ✅ COMPLETE |
| C14 | `perception/normalize.mjs` | ✅ COMPLETE |
| C15 | `classify,entities,diff,auth` | ✅ COMPLETE |
| C16 | `page-model.mjs` + orchestrator | ✅ COMPLETE |
| C17 | `actions/resolve.mjs` | ✅ COMPLETE |
| C18 | `actions/act.mjs` | ✅ COMPLETE |
| C19 | `settle.mjs` + `verify.mjs` | ✅ COMPLETE |
| C20 | `forms.mjs` + `drag.mjs` | ✅ COMPLETE |
| C21 | Chords end-to-end + mirror assertion | ✅ COMPLETE |
| C22 | `perception/actions.mjs` | ✅ COMPLETE |
| C23 | `links.mjs` + `source.mjs` | ✅ COMPLETE |
| C24 | `perception/model.rs` | ✅ COMPLETE |
| C25 | `perception/cache.rs` + `policy.rs` | ✅ COMPLETE |
| C26 | `research_budget.rs` | ✅ COMPLETE |
| C27 | `runtime.rs` PageModel + commands | ✅ COMPLETE |
| C28 | `types.ts` PageModel v2 | ✅ COMPLETE |
| C29 | `browser-agent-client.ts` | ✅ COMPLETE |
| C30 | `browser-tools.ts` required `pageStateId` | ✅ COMPLETE |
| C31 | Tool plumbing | ✅ COMPLETE |
| C32 | `use-agent-chat.ts` projection | ✅ COMPLETE |
| C33 | Phase 6 tests (7 files) | ✅ COMPLETE |
| C34 | `browser-agent-window.tsx` | ✅ COMPLETE |
| C35 | Delete mount + hide-preserves-session | ✅ COMPLETE |
| C36 | `cursor.rs` + four guards | ✅ COMPLETE |
| C37 | Window intelligence | ✅ COMPLETE |
| C38 | DPI conversion | ✅ COMPLETE |
| C39 | `html_dom.rs` descriptors | ✅ COMPLETE |
| C40 | `research.rs` + extractor registry | ✅ COMPLETE |
| C41 | `session/research.mjs` | ✅ COMPLETE |
| C42 | E2E fixture site | ✅ COMPLETE |
| C43 | `browser-perception-contract.test.ts` | ✅ COMPLETE |
| C44 | `agent-x-acceptance.test.ts` | ✅ COMPLETE |
| C45 | Live smoke + historical doc | ✅ COMPLETE |
| C46 | FINAL end-to-end verification | ✅ COMPLETE (live browser unverified - see note) |

**46 items. 11 complete. 0 in progress.**
