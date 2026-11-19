# Octavius Page Perception Engine — Implementation Plan

**Status: LOCKED — implement end to end (Phases 0–10, one implementation).**

---

## Part 0 — Locked implementation contract

### 0.A Implementation target

The target is the **complete browser system**, not a perception engine that stops short:

```text
Transport
→ Multi-tab
→ Perception
→ Semantic model
→ Actions
→ Verification
→ Rust boundary
→ Agent X
→ Browser UI
→ Human takeover
→ Ghost cursor
→ Media extraction
→ E2E acceptance
```

Phases 0–10 are retained because the dependency structure requires that order and because each phase needs its own TDD gate. They are **not** product milestones. There is no "stop after perception" state, and no phase ships alone.

### 0.B The nine locked contract corrections

| # | Correction | Where it lands |
|---|---|---|
| 1 | Implement the complete plan end to end. Do not split into separate product milestones. | §0.A, Phase 0 header, Risk 2, Part 10 |
| 2 | `pageStateId` is **mandatory on every ref-taking mutating action**, not only `browser_click` / `browser_type`. | §0.B.2 below, §5.1, §5.2, §5.5, §6.3, §6.11 |
| 3 | The ref system is **"state-scoped stable refs with fingerprint-based re-acquisition"**. The term "content-addressed" is withdrawn. | §0.C, Part 4, §5.1 |
| 4 | The **full required browser interaction surface** lands in this implementation. Drag, upload, select, slider, double-click, hover, radio, date-picker are not a separate project. | §5.5, §5.6, Phase 3, Phase 6 |
| 5 | **Ghost-cursor behaviour is part of the final product**, with CDP fallback only when a safety guard prevents OS input. | §5.7, Phase 8, Part 7, Risk 5 |

Corrections 1–5 came from the plan review. A second review added three further corrections, resolved in **§0.D**:

| # | Correction | Where |
|---|---|---|
| 6 | **Makra is gone** — removed completely, no rung, nothing to install. L4 is *Agent X reasoning*, not a perception tier. | §0.D.4 |
| 7 | **`BrowserUsePiAdapter` is our own deterministic CDP layer** — the class name is historical; no external Browser-Use library is or ever was installed. | §0.D.2 |
| 8 | **The real browser surface is a hard product guarantee** — real Chromium floating inside Octavius, same session for both operators, plus four explicit prohibitions with regression tests. | §0.D.3 |
| 9 | **Bounded multi-source research depth is a locked product requirement** — an explicit `researchBudget`, a 10-step research loop, dedup, evidence-backed ranking, and honest source counts. Never a hard-coded "exactly N websites". | §0.F |

| 10 | **There is no perception level 4** - `perceive` accepts `level` 0-3 only. The identity-aware diff costs zero CDP calls, so it is emitted on every perceive that has a previous model rather than being a tier the model must know to request. This resolves the conflict between A0.E (L4 = Agent X reasoning, Correction 6) and the A5.3 ladder, in favour of Correction 6. | A0.E.4, A5.3 |

**0.B.2 — the universal stale boundary.** `pageStateId` is a **required** schema field on all **11** ref-taking mutating tools:

```text
browser_click
browser_double_click
browser_type
browser_hover
browser_select
browser_check
browser_radio
browser_set_slider
browser_set_date
browser_drag          (two refs, one pageStateId)
browser_upload
```

Every one of these resolves its ref against `(tabId, pageStateId, backendNodeId, fingerprint)`. A missing `pageStateId` is a schema rejection, not a runtime warning. This makes `STALE_PAGE` (§5.2) a universal boundary rather than a per-tool convention.

`browser_authorize_action` is deliberately **excluded**: it takes a `targetId` ref but does not mutate the browser. Its token already binds the current page state server-side at `runtime.rs:459`, so the binding is inherently page-state-scoped and adding the field to the tool would be redundant.

Non-ref tools (`browser_scroll`, `browser_press`, `browser_keyboard`, `browser_navigate`, `browser_back`, `browser_forward`, `browser_reload`, `browser_download`, the three tab tools, `browser_wait`) take no ref and therefore need no `pageStateId`.

### 0.C Terminology lock

**Use:** *state-scoped stable refs with fingerprint-based re-acquisition.*

**Do not use:** *content-addressed refs.* The design is `tabId + pageStateId + backendNodeId + fingerprint` with a generated `e17`-style handle. The behaviour was always correct; only the name was misleading, because "content-addressed" implies the ref is derived from the content itself and would survive a page-state change. It does not. It dies wholesale on every page-state bump.

### 0.D Locked architecture

This section is normative. It exists because three separate documents had drifted on these points, and an implementer reading the wrong one would build the wrong thing.

**0.D.1 The end-to-end architecture**

```text
                         USER
                           │
                           ▼
                  ┌─────────────────┐
                  │    Agent X      │   the ONLY reasoner
                  │  Reasoning      │   (ToolLoopAgent, use-agent-chat.ts:185)
                  │  Planning       │
                  │  Tool selection │
                  └────────┬────────┘
                           ▼
                 BrowserService / Tools
                 browser-tools.ts + browser-agent-client.ts
                           ▼
                 Rust Browser Authority
                 lib.rs commands · runtime.rs policy · perception::policy
                           ▼
                 Browser Worker Process
                 services/browser-agent-runtime (node, env_clear)
                           ▼
              Browser Automation Adapter
              BrowserUsePiAdapter — OUR custom CDP layer (§0.D.2)
                           ▼
                    CDP connection
                           ▼
              ┌─────────────────────────┐
              │   OWNED CHROMIUM        │   octavius-owned binary,
              │                         │   octavius-owned profile
              │  Real webpage           │   (chromium.rs:71-89 enforces)
              │  Real DOM               │
              │  Real JavaScript        │
              │  Real cookies/session   │
              │  Real downloads         │
              │  Real authentication    │
              └───────────┬─────────────┘
                          │
             ┌────────────┴─────────────┐
             │                          │
             ▼                          ▼
      STRUCTURED STATE             HUMAN VIEW
      PageModel v2 (§5.3)                │
             │                            ▼
             │                 Real Chromium window
             │                 floating in Octavius
             ▼                 (§0.D.3, Phase 7)
        Agent X context
```

**No screenshot is required for normal navigation, and none is used.** The user sees the actual Chromium renderer. The model sees structured browser state. That separation is the whole design.

**0.D.2 `BrowserUsePiAdapter` — what it is and is not**

The class name is historical. **No external Browser-Use library, npm package, or service is installed, vendored, or invoked. There is nothing to "install".**

| It IS | It is NOT |
|---|---|
| Our deterministic browser-control layer | an external/third-party Browser-Use product |
| Translates Agent X operations → CDP commands | a planner, reasoner, or LLM |
| Owns navigation, tabs, actuation, downloads, takeover | given any model, API key, or endpoint |
| `services/browser-agent-runtime/src/adapter.mjs` | a second agent brain (hard-locked, §87) |
| Zero dependencies (`package.json` `dependencies: {}`) | anything requiring a hosted service |

Its header comment (`adapter.mjs:1-9`) already states this: *"the ONLY browser-operation layer… It holds no model, no planner, no conversation and no editor access."* Preserve that property through every phase. A test asserts `src/perception/**` and `src/actions/**` import no model or network client (10.3).

**0.D.3 The real browser surface — hard guarantees**

The user gets a **real Chromium window inside the Octavius experience**, not a rendering of one. This is a product requirement, not an implementation detail:

```text
                    OCTAVIUS STUDIO
┌─────────────────────────────────────────────┐
│                                             │
│  Editor                                     │
│                                             │
│        ┌──────────────────────────────┐     │
│        │     AGENT X BROWSER          │     │
│        │                              │     │
│        │  tabs                         │     │
│        │  address / navigation         │     │
│        │                              │     │
│        │  REAL CHROMIUM PAGE           │     │
│        │                              │     │
│        │  ownership: agent | user      │     │
│        └──────────────────────────────┘     │
│                                             │
└─────────────────────────────────────────────┘
```

Every one of the following is guaranteed and each has a named owner in the file-by-file plan:

| Guarantee | Owner |
|---|---|
| Real Chromium rendering — real DOM, real JavaScript, real CSS, real animations | `chromium.rs:71-89` (owned binary), Phase 1 |
| Real cookies / session / local storage, isolated from the user's own browser | `runtime.rs:190` (`browser-profile` under `%APPDATA%/Octavius`) |
| Real media playback, real forms, real scrolling | Phase 3 real input (`Input.dispatchMouseEvent`) |
| Real downloads into controlled staging | `session/downloads.mjs`, `path_policy.rs:7-32` |
| Real authentication, entered by the **human** into real Chromium | `perception/auth.mjs` (§2.10), Phase 7 auth handoff |
| Real mouse **and** keyboard interaction from both operators | Phase 3 (`act.mjs`), Phase 8 (OS cursor) |
| User can manually control the browser at any time | `browser_take_control` / `browser_pause` |
| Agent X controls **the same session** — one browser, two operators | `runtime.rs:332-347` ownership lockout is the enforcement point |
| Agent can pause; user can take over; user can give control back | Phase 7 ownership state machine |
| Browser can be hidden / minimised **without destroying the session** | 7.5 `browser-control.tsx` (§78) |
| Browser appears automatically when web work starts; need not exist visibly otherwise | §80, `browser_open` tool |

**Explicitly forbidden — each has a regression test:**

| Forbidden | Test |
|---|---|
| A screenshot stream used to build the browser UI | 10.3 — no `Page.captureScreenshot`, no `base64` anywhere in the browser path |
| A fake React recreation of the page ("real browser chrome + text dump + fake buttons") | `browser-agent-window.tsx:37-40` keeps this rule; 7.1 preserves it |
| A second hidden browser alongside the visible one | one adapter, one session; `chromium.rs` ownership invariant |
| Any tool that hands raw CSS selectors to the model | 10.3 — no `browser_eval` / `browser_execute_script` / `browser_run_code`; refs only |

**0.D.4 Perception ladder — no Makra, and none ever**

Makra has been **removed completely**. There is nothing to install, integrate, or stub:

| Removed | Evidence |
|---|---|
| `services/makra/` | deleted |
| `runtime-resources/makra/` | deleted |
| `makra.rs` | deleted |
| hosted Makra extraction service | deleted with it |
| gateway-LLM extraction through that path | deleted with it |
| Makra SDK vendored files | deleted (`chore: delete vendored Makra SDK file …`, `3b02efd6` and neighbours) |

What remains is **our own local deterministic DOM extraction** — `html_dom.rs` + `research.rs`, no network request, no API key, no model call (`research.rs:11-23`). That is retained and extended in Phase 9.

The ladder this plan implements, with **no Makra rung**:

```text
L0  page/session status      url · title · loading · owner · auth · scroll
L1  links / SERP structure   perception/links.mjs  (shape frozen: search.rs:50-54)
L2  AX + DOM + geometry      the workhorse → refs, bounds, actions   (~3 CDP calls)
L3  deterministic local extraction   perception/extractors/ + html_dom.rs   (0 extra)
L4  Agent X reasoning        when L0–L3 are insufficient — Agent X's job, not the
                             perception layer's. The perception engine never
                             decides, ranks, or recommends (§88, hard-locked)
```

Note the difference from the old ladder: **L4 is Agent X's reasoning, not a perception tier.** The perception engine emits data only. Classification, extraction and diffing are deterministic; interpreting "which of these 12 results matches *cinematic mountain sunset*" is the model's job.

`research_extract` / `octavius_research_extract` remain as the explicit L3 entry point (5-call per-run budget, `research-tools.ts:16`) with its `missing`/`partial` honesty contract intact (`research.rs:120-135`) — that contract is §50 working correctly.

**0.D.5 Acceptance suite**

The T1–T12 native-Tauri suite in `system_INFO/agent-x-implementation-plan/09-acceptance-suite.md` stays as written — **no Playwright, no new browser dependency** (`10-file-by-file-build-order.md:112`, F27). Three cases carry directly into this plan:

| Test | Flow | Contract it locks |
|---|---|---|
| **T5** | *"Find me some scenic city sunset skyline footage."* (no "browser" word) → intent understood → browser capability granted → owned Chromium appears → search performed → structured observation → candidates identified | §80 — the agent opens the browser without being asked |
| **T6** | *"Use the second one."* → stored candidates → candidate #2 → **current `pageStateId`** → validated element → click → fresh observation | §41, §61, §128 — resolved from stored candidates, **never from guessed coordinates**, and always validated against the live page state |
| **T10** | auth-gated site → agent stops → browser stays visible → user takes control → user logs in → user returns control → **fresh observation** → agent continues | §9, §10, §40, §104, §167 — same session, no credential through the model, mandatory re-perceive |

Phase 10.4's `agent-x-acceptance.test.ts` is the TypeScript-side mirror of T5/T6/T10 with a mocked native bridge, asserting the reported stage matches the actual stage (§118, §132, §133).

### 0.E Web research depth — bounded, multi-source, honest

The product requirement is *"go through around 15–20 websites and find what I'm looking for."* The infrastructure for multi-tab browsing, entities, extraction and candidate presentation exists after Phase 3, but **without an explicit depth policy the agent will stop at the first page that looks adequate.** This section locks the policy.

**Do not hard-code "exactly 20 websites."** Some requests have three meaningful sources; some have hundreds. What is locked is the *loop*, the *budget*, and the *honesty*:

```text
WEB RESEARCH DEPTH — the 10-step loop

 1. Generate the search intent.                    (deterministic: intent + slots)
 2. Search through the real browser.               (browser_perceive L2 → SEARCH_RESULTS)
 3. Identify candidate sources.                    (entities + action groups)
 4. Open multiple relevant sources/tabs.           (browser_new_tab, ≤ maxTabs)
 5. Inspect each source structurally.              (browser_perceive L2/L3 per tab)
 6. Extract candidate entities.                    (entities[], verified fields only)
 7. Deduplicate candidates.                        (fingerprint on title+creator+duration+resolution)
 8. Verify important metadata.                     (re-perceive the detail page; verified flags)
 9. Rank candidates against the user's request.    (AGENT X — §0.D.4, never perception)
10. Present the strongest candidates to the user.  (with evidence + source count)
```

**The budget is explicit, per-run, and enforced in Rust** (`browser/research_budget.rs`):

```text
researchBudget:
  maxSources:        20    distinct websites/domains actually inspected
  maxPages:          30    total perceives across all tabs
  maxTabs:            8    concurrent open source tabs
  maxSearchQueries:   5    distinct queries issued
  maxResearchTimeMs: 180000
  minSourcesBeforePresent: 3   below this, say coverage is thin — never pad
```

Three rules make this honest rather than decorative:

| Rule | Requirement |
|---|---|
| **Diminishing returns** | Stop early when the last N sources produced no new candidate entities. `maxSources` is a ceiling, never a quota to fill. |
| **Honest counts** | The presentation states the truth: *"I searched 14 relevant sources"*, never *"20"*. The count is `researchBudget.sourcesInspected`, a real counter incremented per inspected source. |
| **Thin coverage is declared** | If `sourcesInspected < minSourcesBeforePresent`, the result carries `coverage: "thin"` with the reason. Never fabricate coverage to satisfy a number. |

**Ranking is Agent X's job, and it is evidence-backed.** Perception emits entities with `verified: true|false` per field (§0.D.4 / §2.7). Agent X ranks against the user's request and cites which entity field satisfied which part of the request. An entity whose `title` is unverified cannot be presented as a confident match.

This composes with the existing `DEFAULT_BROWSER_BUDGET` in `types.ts:88-97` — `researchBudget` is a *sub-budget* of the run's `maxActions` / `maxRuntimeMs`, not a replacement.

### 0.F Phase gate discipline

The acceptance surface is large and the stale-boundary change is deliberately breaking. Phase gates are the safety net:

- No phase begins until the previous phase's named gate passes.
- Every phase ends with its own gate, not one gate at the end.
- Phase 6 (Agent X) does not start until Phase 5's gate passes.

---

## Part 1 — Verdict on your PRD
Your architecture is correct. Adopt it. But six things in it cannot be built on top of the current code as-is, and one thing you listed as "not doing" is already half-wired in a way that helps you.
Already in your favour — verify this: the accessibility tree is not an idea you're introducing. It is already the locked rung #1 in `system_INFO/AGENT_X_BROWSER_IMPLEMENTATION_PLAN_TRD.MD:343`, and `adapter.mjs:51` already calls `Accessibility.enable`. The result is simply never consumed. `DOM.enable` on the same line is equally unused — zero `DOM.*` methods exist in the repo. **You are finishing a half-wired design, not replacing one.** That materially de-risks this.

Six corrections, each with the code that proves it:

| Your PRD says | Reality |
|---|---|
| §22, §33 multi-tab research tabs | `Target.attachToTarget` is **never called**. `cdp.mjs:24` welds one WebSocket to `pages[0]` forever. `switchTab` (`adapter.mjs:238`) flips a variable and then reads the *old* page — it returns a page model that lies about which tab it's on. Multi-tab is fiction. |
| §20 ref lifetime = safety boundary | `pageStateId` is `.optional()` (`browser-tools.ts:110,135`) so the model may omit it; `back`/`forward`/`reload` never bump pageState (`adapter.mjs:189-191`); and `STALE_ELEMENT` appears **zero times** in `apps/editor-ui/src`. The boundary exists on paper only. |
| §13, §74 the human sees real behaviour | `adapter.mjs:198` is `n.click()` — a synthetic DOM call. No cursor, no hit-testing, no overlays. `observe()` also writes `data-octavius-ref` onto 160 live nodes per call (`observe.mjs:41`), so perception mutates the page it's observing. |
| §26, §59 page diffs | The worker emits 17 fields; `runtime.rs:30-45` declares 14. `serde` silently drops `trust` and `delta`. The diff you're designing has nowhere to live. |
| §105–109 failure modes, §153 diagnostics | `Worker::spawn` sets `stderr(Stdio::null())` (`runtime.rs:77`) — worker diagnostics are discarded at birth. `Worker::request` (`runtime.rs:116`) is a blocking `read_line` with no timeout, holding the `AppState.browser` mutex. |
| §14–§24 the perception engine | The worker has **zero tests and no test runner**. `package.json` has no `test` script; `tsc --noEmit` is a no-op (`.mjs`, no `checkJs`). All existing coverage is regex over source text. |
One addition you should take: §29's optional Windows `SendInput` ghost cursor is not optional if you want §74's transparency promise, but it **must live in Rust, not the worker** — the worker runs under `env_clear()` (`runtime.rs:78`) with only `SystemRoot`/`WINDIR`/`TEMP`/`TMP`, so it has no window handles. `runtime.rs:630-645` currently declares six Win32 functions and no monitor APIs at all, so §137 multi-monitor recovery is also unimplementable today.

**Verdict: build it.** Sequence it so the transport is fixed first, because the AX tree is per-page-target and cannot be read for tab 2+ on a single socket.

---

## Part 2 — Verified current state

```text
USER ──natural language──► Agent X
                          use-agent-chat.ts:185  ToolLoopAgent
                          stopWhen: stepCountIs(20 | 12 for free models)   :189
                          prepareStep: grant → planContext → buildBrowserContext  :193-362
                          │  NO agent loop in Rust (verified: gateway.rs:588/658 are terminal POSTs)
                          ▼
   browser-tools.ts (23 tools) · research-tools.ts · web-search-tools.ts
                          │  envelope: agent-tasks.ts withAgentTaskEnvelope  :420
                          ▼
   browser-agent-client.ts:116 browserService.*   →  snake→camel mapper :49
                          ▼
   lib.rs:1312  octavius_browser_command  (raw serde_json::Value passthrough)
                          ▼
   runtime.rs:283  BrowserRuntimeManager::request   ← the policy choke point
                          │  SSRF :290 · press allowlist :297 · scroll bound :306
                          │  authz consume :315 · ownership lockout :332
                          ▼  NDJSON stdin/stdout, NO timeout  (runtime.rs:116)
   index.mjs:32  handle()  — 24 wire types, serial for-await
                          ▼
   adapter.mjs  BrowserUsePiAdapter  — OUR deterministic CDP control layer (§0.D.2).
                          │          No external Browser-Use library. No planner. No LLM.
                          ▼
   cdp.mjs:24   ONE WebSocket → Chromium page target #0.  sessionId param: DEAD
                          ▼
   OWNED CHROMIUM   runtime.rs:214  --remote-debugging-port=0 --user-data-dir=<own profile>
                          │
                          ├──► PIXELS ──► HUMAN WINDOW   (runtime.rs:512-535 Win32)
                          └──► (nothing structured leaves this node today)
Folder/file relationship of everything this touches:
services/browser-agent-runtime/          ← Node worker (source of truth, 546 LOC, 4 files)
  src/{index,adapter,cdp,observe}.mjs
  package.json  tsconfig.json  pnpm-lock.yaml
                     │ cpSync recursive (stage-tauri-runtime.mjs:109)
                     │ SHA-256 drift guard, walks src/ recursively (:54-85)
                     ▼
apps/desktop/src-tauri/runtime-resources/browser-agent-runtime/src/   ← staged copy, git-tracked, byte-identical today

apps/desktop/src-tauri/src/
  browser/
    mod.rs (8)  chromium.rs (177)  downloads.rs (40)  path_policy.rs (59)
    permissions.rs (11, DEAD)  session.rs (16, DEAD)
    protocol.rs (295 — WorkerRequest DEAD outside its own tests)
    runtime.rs (859)  search.rs (470)
  research.rs (357)  html_dom.rs (628)  media_search.rs (737)  lib.rs (9,709)

apps/editor-ui/src/
  features/browser-agent/
    types.ts (97)  browser-agent-client.ts (217)
    browser-context.ts (19)  browser-agent-window.tsx (338)
    browser-agent-mount.tsx (legacy, competing)
  features/editor/ai/
    hooks/use-agent-chat.ts (569)
    tools/{browser-tools.ts (466), research-tools.ts (90), capability-map.ts, agent-tasks.ts, tool-catalog.ts, tool-profiles.ts}
    runtime/{pending-tasks.ts, capability-grant.ts, agent-tasks.ts, context-plan.ts}
apps/editor-ui/tests/  185 files
```

---

## Part 3 — The twelve verified defects
| # | Defect | Evidence |
|---|---|---|
| D1 | Transport welded to one target; `sessionId` param has no callers; no event routing | `cdp.mjs:24,33,21`; `adapter.mjs:48,229-250`; `Target.attachToTarget` absent repo-wide |
| D2 | `STALE_ELEMENT` opt-in + leaky; `requiresFreshObservation` read by nobody | `browser-tools.ts:110,135`; `adapter.mjs:108-116,189-191`; `agent-tasks.ts:348-370` |
| D3 | `observe()` writes 160 attributes into the live page; refs positional → diff storms | `observe.mjs:41`; `observe.mjs:7-13` |
| D4 | Synthetic `n.click()` — no hit-testing, no cursor, no overlays | `adapter.mjs:198` (vs `adapter.mjs:217` which does use real `Input.dispatchKeyEvent`) |
| D5 | `trust` + `delta` dropped at Rust boundary | `observe.mjs:14-29` (17 fields) vs `runtime.rs:30-45` (14) |
| D6 | Zero worker tests, no runner, no-op typecheck | `services/browser-agent-runtime/package.json`; `tsconfig.json` |
| D7 | Dead/divergent code + a hang: malformed worker input ⇒ no response ⇒ Rust blocks forever | `protocol.rs:11-160`; `permissions.rs`; `session.rs`; `index.mjs:142`; `runtime.rs:126` |
| D8 | Win32 layer too thin: no `SendInput`, no monitor enumeration, restricted `SetForegroundWindow`, stderr discarded | `runtime.rs:630-645,701,77` |
| D9 | No timeout anywhere on the worker channel | `runtime.rs:116-134` |
| D10 | L3 extraction is nearly empty; the real extractor is hardcoded to Pexels and burns 24 round-trips | `html_dom.rs:495-628` (only title/description/headings); `media_search.rs:443-542` |
| D11 | 6000 chars of `body.innerText` on every observe, always into context; budgets declared but never read | `observe.mjs:50`; `types.ts:88-97` |
| D12 | `detectAuthState` can only return `required`/`unknown`; `type()` blocks only `type==='password'` while `observe()` flags a much wider set; `page.source` redaction is one regex | `observe.mjs:67-71`; `adapter.mjs:209` vs `observe.mjs:45`; `adapter.mjs:169` |
## Part 4 — Target architecture

```text
USER ──natural language──► AGENT X  (unchanged, still the only reasoner)
                            │
                            │  browser_perceive(level, intent) / browser_act(action, ref, …)
                            ▼
        ┌───────────────────────────────────────────────┐
        │ editor-ui  ·  types.ts  PageModel v2          │
        │ browser-agent-client.ts  perceive() / act()   │
        │ browser-tools.ts  34 tools                   │
        │   pageStateId REQUIRED on all 11 ref-taking  │
        │   mutating tools (§5.5)                      │
        │ use-agent-chat.ts  per-step projection +      │
        │                    stale auto-recovery        │
        └───────────────────┬───────────────────────────┘
                            │ octavius_browser_perceive (typed)
                            │ octavius_browser_act      (typed)
                            │ octavius_browser_command  (legacy passthrough, retained)
                            ▼
        ┌───────────────────────────────────────────────┐
        │ Rust  src-tauri/src/browser/                   │
        │   runtime.rs    policy · authz · ownership ·  │
        │                  timeouts · diagnostics · Win32│
        │   perception/   ← NEW                          │
        │     model.rs    typed PageModel, PageElement, │
        │                  PageEntity, PageDiff, budgets│
        │     policy.rs   perception ↔ action gates     │
        │   protocol.rs   the ONE typed envelope (v1.2) │
        └───────────────────┬───────────────────────────┘
                            │ NDJSON v1.2, requestId-correlated, bounded
                            ▼
        ┌───────────────────────────────────────────────┐
        │ Node worker  services/browser-agent-runtime/  │
        │                                               │
        │  index.mjs            dispatch only           │
        │  cdp/transport.mjs    browser socket, per-    │
        │                       target sessionIds,      │
        │                       timeouts, diagnostics   │
        │  cdp/targets.mjs      autoAttach, tab lifecycle│
        │  perception/ax.mjs        getFullAXTree → filter
        │  perception/dom.mjs       DOM attributes supplement
        │  perception/geometry.mjs  getBoxModel per backendNodeId
        │  perception/normalize.mjs AX+DOM+geometry → PageElement
        │  perception/refs.mjs      state-scoped stable ref  │
        │                           registry (fingerprint    │
        │                           re-acquisition) §0.C    │
        │  perception/classify.mjs  deterministic classifier
        │  perception/entities.mjs  repeated-card → entity assembly
        │  perception/actions.mjs   semantic action discovery + grouping
        │  perception/diff.mjs      identity-aware diff
        │  perception/page-model.mjs assembly, budgets, trust tag
        │  actions/act.mjs          click · dblclick · type ·│
        │                           keyboard · scroll · hover│
        │  actions/forms.mjs        select · checkbox · radio│
        │                           slider · date · upload   │
        │  actions/drag.mjs         pointer drag             │
        │  actions/resolve.mjs      3-tier staleness         │
        │  actions/settle.mjs       deterministic settle     │
        │  actions/verify.mjs       evidence-based postcond. │
        │  session/ownership.mjs    owner FSM, auth/captcha
        │  session/downloads.mjs    download lifecycle
        │  test/*.test.mjs          ← NEW node:test suite
        └───────────────────┬───────────────────────────┘
                            │ one browser-level WebSocket, multiplexed sessions
                            ▼
                   OWNED CHROMIUM
                     │                    │
              PIXELS │                    │ structured PageModel
                     ▼                    ▼
               HUMAN WINDOW          AGENT X  (never a screenshot)
```

**Invariant preserved throughout:** the perception layer emits **data only**. It never decides what to click. A test asserts no network/LLM/model import exists anywhere under `src/perception/`.

---

## Part 5 — The core contracts

### 5.1 State-scoped stable refs with fingerprint-based re-acquisition

*(Terminology per §0.C — this was previously mislabelled "content-addressed refs".)*

```text
RefRegistry
  key   = `${tabId}:${pageStateId}`
  value = Map<backendNodeId, RefRecord>

RefRecord = {
  ref,                  // "e17" — base36 counter, STABLE for the life of the pageState
  backendNodeId,        // the real join key to the DOM
  role, name,           // from AX
  fingerprint,          // `${role}|${normName}|${sortedActions}`  → identity for diff + re-acquisition
  actions,              // ["click"] | ["type","clear"] | …
  bounds,               // {x,y,width,height} from DOM.getBoxModel, viewport CSS px
  frameId,              // iframe context — §57
  credential,           // CredentialClass enum → value never emitted, never typeable
  confidence,           // §55: "high" | "medium" | "low"
}
```

Every ref-taking mutating tool resolves against the **full tuple** `(tabId, pageStateId, backendNodeId, fingerprint)`. See §5.5 for which tools require `pageStateId`.

Why this fixes everything:

- **Ref ↔ `backendNodeId` is a stable bijection within a pageState.** Re-perceiving an unchanged page returns the *same* refs → the diff is empty, not a 200-element storm.
- `backendNodeId` is stable for the document's lifetime but **dies when a framework replaces the node** (React re-render). That is not a failure — it is the signal for tier-2 recovery.
- Refs die wholesale on pageState bump. `back`/`forward`/`reload` **must** bump pageState (fixes D2).

### 5.2 Three-tier staleness (replaces today's single `STALE_ELEMENT`)
ref submitted with pageStateId R
        │
        ├─ R ≠ current pageState ──────────► STALE_PAGE      hard reject
        │                                     "page changed — perceive again"
        │
        └─ R = current pageState
             │
             ├─ backendNodeId alive ────────► act, then verify postcondition
             │
             └─ backendNodeId dead
                  │
                  ├─ re-perceive L2, fingerprint match found
                  │      └─► STALE_NODE_RECOVERED   act on the NEW ref,
                  │                                 return fresh ref to the model
                  │
                  └─ no match ─────────────────► ELEMENT_NOT_FOUND
                                                 + 3 nearest candidates by role+name
`STALE_PAGE` is unrecoverable and mandatory. `STALE_NODE` auto-recovers exactly once per action, matching the already-declared-but-unread `maxRetriesPerAction: 1` (`types.ts:96`). This is what makes React-heavy sites actually work instead of failing on every render.

**This applies to all 11 ref-taking mutating tools**, not just click and type — see §0.B.2 and §5.5. The tier-2 recovery is why the universal boundary is safe to enforce: a stale ref degrades to "one transparent retry, then a directive", never to a silent wrong-target click.

### 5.3 PageModel v2 — the only thing Agent X receives
type PerceptionLevel = 0 | 1 | 2 | 3 | 4;
type PerceptionIntent = "generic" | "search" | "media_research" | "auth" | "navigation";

interface PageModel {
  trust: "untrusted-web-content";          // ALWAYS present, never re-hardcoded downstream
  session: { sessionId: string; surfaceId: string; activeTabId: string };
  tab:     { tabId: string; index: number; total: number; role: string | null };
  page: {
    stateId: string;                       // "page-184" — the ref epoch
    url: string; origin: string; title: string;
    type: PageType;                        // SEARCH_RESULTS | MEDIA_DETAIL | LOGIN | …
    typeConfidence: "high" | "medium" | "low";
    loading: boolean; lifecycle: BrowserLifecycle;
    scroll: { y: number; height: number; viewport: number; atBottom: boolean };
  };
  navigation: { canGoBack: boolean; canGoForward: boolean; historyLength: number };
  authentication: {
    state: "none" | "required" | "authenticated" | "captcha_required" | "unknown";
    signals: string[];                     // which rule fired
  };
  ownership: { owner: "agent" | "user"; since: number };
  interactive: PageElement[];              // budgeted, intent-filtered, sorted by reading order
  actions: Record<string, string[]>;       // group → refs   {"SEARCH": ["e17","e18"], …}
  entities: PageEntity[];                  // repeated-card detection
  relationships: Array<{ parent: string; child: string; relation: string }>;
  relevantText: string;                    // ONLY at level 1/3 or explicit request
  diff: PageDiff | null;                   // ONLY at level 4
  budget: { level, axScanned, elementsEmitted, entitiesEmitted, bytes, truncated };
}
Level discipline — what each level costs in CDP calls:

| Level | CDP calls | Contents | Model cost |
|---|---|---|---|
| L0 | 0 (cached) | page identity, owner, auth, scroll | ~80 tok |
| L1 | 1 (`Runtime.evaluate` links) | hrefs + destinations | ~400 tok |
| **L2** | **3** (`getFullAXTree` + `getDocument` + batched `getBoxModel`) | **elements, refs, bounds, actions** | **~1.5–5k tok** |
| L3 | 0 extra (runs on L2 capture) | classifier + entities + relationships | ~1–3k tok |
| diff | 0 extra | identity-aware diff vs previous | ~150 tok |

L2 is the workhorse and always includes L3's classification because it costs nothing extra. This is your §25 progressive escalation, implemented as a real parameter rather than prose.

**The diff is not a level (Correction 10).** It costs zero CDP calls, so gating it behind a level the model must know to ask for would only teach it to over-request, and 0.E reserves L4 for Agent X's own reasoning - "the perception engine never decides, ranks, or recommends" (88). perceive therefore accepts level **0-3**; level: 4 is rejected as an unknown level. The diff is attached to the model whenever a previous model exists, and diffPages treats a change of page.stateId as 
avigation: true with no element churn, because a new document makes every ref from the old epoch dead.

### 5.4 Budgets (all enforced in-worker, asserted in tests)

```text
MAX_AX_NODES_SCANNED     2000     hard stop on the AX walk
MAX_ELEMENTS_EMITTED      200     after intent filtering + reading-order sort
MAX_ENTITIES_EMITTED       40
MAX_ACTIONS_PER_GROUP      24
MAX_NAME_CHARS            160      unchanged from observe.mjs:5
MAX_RELEVANT_TEXT_CHARS  6000      only at L1/L3
MAX_PAGE_MODEL_BYTES    24000      ≈ 6k tokens worst case
MAX_IFRAMES_PER_PERCEIVE    4      §57 — never recurse unboundedly
GEOMETRY_BATCH_SIZE        64      getBoxModel round-trips per batch
```

### 5.5 The complete browser action surface *(NEW — locked per correction 4)*

This is the canonical mapping from PRD §6 to implementation. **Nothing in §6 is deferred to a later project.** Every ref-taking mutating tool carries `pageStateId` as a required schema field.

| PRD §6 capability | Worker module | Tool | `pageStateId` | Guard |
|---|---|---|---|---|
| click | `actions/act.mjs` | `browser_click` | **required** | ownership, one-time authz |
| double-click | `actions/act.mjs` | `browser_double_click` *(new)* | **required** | ownership |
| type | `actions/act.mjs` | `browser_type` | **required** | ownership, credential gate |
| keyboard (single key) | `actions/act.mjs` | `browser_press` *(extended)* | n/a | closed key allowlist |
| keyboard (chords, copy/paste, shortcuts) | `actions/act.mjs` | `browser_keyboard` *(new)* | n/a | closed chord allowlist (§5.6) |
| scroll | `actions/act.mjs` | `browser_scroll` | n/a | ±2000 bound |
| hover | `actions/act.mjs` | `browser_hover` *(new)* | **required** | ownership |
| select (dropdown / combobox / listbox) | `actions/forms.mjs` | `browser_select` *(new)* | **required** | ownership |
| checkbox (toggle) | `actions/forms.mjs` | `browser_check` *(new)* | **required** | ownership |
| radio | `actions/forms.mjs` | `browser_radio` *(new)* | **required** | ownership |
| slider | `actions/forms.mjs` | `browser_set_slider` *(new)* | **required** | ownership |
| date picker | `actions/forms.mjs` | `browser_set_date` *(new)* | **required** | ownership |
| drag-and-drop | `actions/drag.mjs` | `browser_drag` *(new, two refs)* | **required** | ownership |
| upload (local asset) | `actions/forms.mjs` | `browser_upload` *(new)* | **required** | ownership, `approval: true`, `path_policy.rs` |
| tabs (create / switch / close / identify) | `adapter.mjs` | `browser_new_tab` / `_switch_tab` / `_close_tab` | n/a | tab existence, per-tab session |
| navigation (url / back / forward / reload / redirect) | `adapter.mjs` | `browser_navigate` / `_back` / `_forward` / `_reload` | n/a | SSRF + scheme allowlist |
| download (start / track / detect) | `session/downloads.mjs` | `browser_download` | n/a | `approval: true`, one-time token, verify-on-complete |
| perception (all levels) | `perception/index.mjs` | `browser_perceive` *(new)* | n/a (produces it) | level + intent validation |

**Tool count: 23 → 34** (11 new). Of these, **11 are ref-taking mutating tools requiring `pageStateId`**.

**`browser_upload` is the one genuinely new capability with its own security surface.** It reads the local filesystem, which no existing browser tool does. `path_policy.rs:7-32` currently allowlists 14 extensions for *inbound-to-OCTAVIUS* downloads. Upload needs a **separate outbound allowlist** — a file that is safe to write into the download root is not automatically safe to hand to a remote website. Implement `validate_upload()` as a distinct policy; do not reuse `validate_download()`. `browser_upload` gets `approval: true` in `capability-map.ts`.

### 5.6 Closed keyboard chord allowlist *(NEW — locked per correction 4)*

§6 requires copy/paste and keyboard shortcuts. `runtime.rs:13-25` holds an 11-key fence whose comment at `runtime.rs:10-12` states it exists so a compromised caller cannot bypass the tool layer by speaking the worker protocol directly. Chords are therefore added as an **explicit, small, closed extension** — not a wildcard:

```text
single keys   Enter  Tab  Escape  ArrowUp  ArrowDown  ArrowLeft  ArrowRight
              PageUp  PageDown  Home  End  Space
chords        Ctrl+A  Ctrl+C  Ctrl+X  Ctrl+V  Ctrl+Z  Ctrl+Y  Ctrl+S
              Shift+Tab  Ctrl+Enter  Alt+ArrowLeft  Alt+ArrowRight
function keys F1 … F12
```

Nothing outside this set is dispatchable. The list is mirrored in the worker's `PRESS_ALLOWLIST` (`adapter.mjs:11-14`) and asserted **equal** by test (the same way the Rust allowlist mirrors the worker today). `Ctrl+W`, `Ctrl+T`, `Ctrl+N`, `Ctrl+Shift+N`, `Ctrl+Shift+T`, `Ctrl+L` and `F5` are deliberately **excluded** — they are browser-chrome shortcuts that would let the agent escape the page or spawn untracked tabs, and tab control belongs to `browser_new_tab` / `_switch_tab` / `_close_tab` where pageState and ownership are enforced.

### 5.7 Ghost-cursor contract *(NEW — locked per correction 5)*

`SendInput` is the **preferred** path; CDP is the **fallback**. The fallback is a contract, not an error path:

```text
act(ref)
  │
  ├─ Phase 8 available AND all four guards pass
  │     → SendInput cursor path        → result.cursor = "os"
  │
  └─ Phase 8 unavailable OR any guard fails
        → Input.dispatchMouseEvent at the SAME coordinates
                                        → result.cursor = "cdp-fallback"
                                          result.cursorFallbackReason = <failed guard>
```

The fallback is **per-action and automatic**, so a mid-task focus loss degrades to invisible-but-correct rather than aborting the workflow. The four mandatory guards:

| Guard | Fails when |
|---|---|
| `foreground` | the Octavius Chromium HWND is not the foreground window |
| `foregroundStable` | the foreground window changed between guard and dispatch |
| `ownership` | `owner !== "agent"` |
| `userInterrupt` | the user moved the mouse during the cursor animation |

The `userInterrupt` guard is what makes the visible cursor safe: if the human grabs the mouse mid-animation, the agent stops immediately rather than fighting for control.

Every `BrowserActionResult` carries `cursor: "os" | "cdp-fallback"`. The agent never sees a failed action because the cursor was unavailable — it sees a successful action plus an honest note about why the cursor was not driven.
---

## Part 6 — File-by-file implementation, phase by phase

> **These phases are an implementation order, not product milestones** (§0.A, §0.F). All eleven land in one implementation. Each phase ends with its own gate and the next does not begin until that gate passes (§0.F).

### PHASE 0 — Make it safe to change (no behaviour change)

Nothing in Phase 0 alters perception. Without it, every later phase is unverifiable — and because this is now a single end-to-end implementation rather than a series of shippable milestones, Phase 0 is not optional scaffolding. It is the precondition for the whole thing.
**0.1 `services/browser-agent-runtime/package.json`**

Add `"test": "node --test test/"`, `"test:watch"`, and `"engines": {"node": ">=22"}`. Keep `dependencies: {}` — the worker ships under `env_clear()` (`runtime.rs:78`) and must stay dependency-free. *Why:* `node:test` is built in; Node 24.12.0 is present. *What it does:* makes D6 fixable. *Human/agent interaction:* none — invisible.

**0.2 `services/browser-agent-runtime/tsconfig.json`**

Add `"allowJs": true, "checkJs": true` so `tsc --noEmit` actually typechecks the `.mjs` sources. *Why:* today it is a silent no-op, which is why D7's divergences went unnoticed. *What it does:* turns on a real static gate. Expect this to surface pre-existing errors — fix them in 0.2 before proceeding.

**0.3 `services/browser-agent-runtime/test/harness.mjs`** — NEW

A fake CDP: `createFakeCdp()` returning a scripted `send(method, params, sessionId)` recorder with per-method canned responses and a call log. Plus `loadModule()` that imports worker modules with injected fakes. *Why:* lets you unit-test the adapter's orchestration without Chromium. *What it does:* the substrate for every orchestration test.

**0.4 `services/browser-agent-runtime/test/observe.test.mjs`** — NEW

Characterisation tests pinning today's behaviour *before* you change it: `buildObservation` delta math, `sanitizeElementId` injection guard, `detectAuthState` reachable set, `MAX_ELEMENTS` truncation. *Why:* these are the only executable spec that exists today. *What it does:* gives you a green baseline so Phase 2's diff is provably intentional.

**0.5 `services/browser-agent-runtime/test/protocol.test.mjs`** — NEW

Assert the worker's dispatch tags equal the Rust `WorkerRequest` variants by parsing both. **24 at v1.1 → 36 at v1.2** — the prose here said 35, but the code block below lists twelve additions and 24 + 12 = 36. The code block is normative. *Why:* today that parity is only checked by Rust-side serde round-trip (`protocol.rs:195-304`) plus one hardcoded `"1.1"` string match (`agent-x-runtime-drift.test.ts:103-115`). *What it does:* makes cross-language drift a test failure on both sides.
**0.6 `apps/desktop/src-tauri/src/browser/protocol.rs`**

Delete the duplicate `PROTOCOL_VERSION` here or in `runtime.rs:8` — keep exactly one. Add `#[serde(deny_unknown_fields)]`? **No** — deliberately not; the worker is versioned separately. Instead add the v1.2 variants that Phase 1–5 need:

```text
page.perceive    input.act          input.select
input.check      input.radio        input.slider
input.setDate    input.upload       input.drag
input.hover      input.doubleClick  input.keyboard
```

plus `PerceiveRequest` / `ActRequest` payload structs carrying the universal ref tuple `(tabId, pageStateId, ref)` and `element_ref` + `target_ref` for drag. Bump `PROTOCOL_VERSION` to `"1.2"` (24 → 36 variants).

*Why:* `runtime.rs:8` and `protocol.rs:7` are two private copies of the same constant; one already ships. *What it does:* creates the single source of truth and gives the new action surface a typed envelope instead of another `serde_json::Value` passthrough. *Interaction:* none.

**0.7 `apps/desktop/src-tauri/src/browser/chord_policy.rs`** — NEW

```rust
pub const ALLOWED_SINGLE_KEYS:     &[&str] = &[ /* Enter Tab Escape … F12 */ ];
pub const ALLOWED_CHORDS:          &[&str] = &[ /* Ctrl+A Ctrl+C … Alt+ArrowLeft */ ];
pub const DENIED_BROWSER_CHROME:   &[&str] =
    &[ /* Ctrl+W Ctrl+T Ctrl+N Ctrl+Shift+N Ctrl+Shift+T Ctrl+L F5 */ ];
pub fn is_allowed(key_spec: &str) -> bool
pub fn denial_reason(key_spec: &str) -> Option<&'static str>
```

*Why:* `runtime.rs:13-25` is a bare `&[&str]` with no deny-list and no reason codes. Adding chords without a denial reason means a future agent can attempt `Ctrl+W` and receive an opaque `ACTION_NOT_ALLOWED`. *What it does:* the fence becomes self-explaining, and the denied list is a test-asserted constant rather than an absence. *Interaction:* `browser_keyboard` errors name the exact reason.

**0.8 `apps/desktop/src-tauri/src/browser/upload_policy.rs`** — NEW

```rust
pub const UPLOAD_ALLOWED_EXTENSIONS: &[&str] =
    &[ /* png jpg jpeg webp gif svg mp4 mov webm mp3 wav m4a pdf */ ];
pub const MAX_UPLOAD_BYTES: u64 = 200 * 1024 * 1024;
pub fn validate_upload(root: &Path, path: &Path) -> Result<PathBuf, String>
```

Canonicalises both sides, requires containment under the controlled root, requires an allowlisted extension and the size cap.

*Why:* §5.5. `path_policy.rs:7-32` validates **inbound** downloads into Octavius. Upload is the reverse direction with the opposite risk profile — it hands a local file to a remote site. Reusing the download validator would accept the 14 download extensions for a purpose they were never sized for, and would emit misleading error codes (`DOWNLOAD_PATH_REJECTED` on an upload is actively wrong). *What it does:* a distinct fence with distinct codes (`UPLOAD_PATH_REJECTED`, `UPLOAD_TYPE_REJECTED`, `UPLOAD_TOO_LARGE`). *Interaction:* invisible until used; then a precise refusal.

**0.9 `apps/editor-ui/tests/agent-x-runtime-drift.test.ts`**

Update the `"1.1"` assertion to read the constant from both files rather than hardcoding. *Why:* the test is what enforces §12's two-copies-identical invariant. *What it does:* keeps that guard honest across the version bump.

**0.10 Tests**

- `chord_policy.rs` — every chord in `ALLOWED_CHORDS` passes; every entry in `DENIED_BROWSER_CHROME` is rejected with a reason; an unknown chord is rejected.
- `upload_policy.rs` — accepts an allowlisted file under the root; rejects `..` escape, a symlink escape, a disallowed extension, an oversize file.
- `test/protocol.test.mjs` — extended to the v1.2 tag set (24 → 36 tags).

**Gate:** `pnpm --dir services/browser-agent-runtime test` green; `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml` green (246 → 296 passed); `pnpm --dir apps/editor-ui test` at its current 2118/2122 baseline with no new failures.
### PHASE 1 — Transport rebuild (unblocks everything)

**This is the phase the AX tree depends on.** `Accessibility.getFullAXTree` is scoped to a page target. On one socket you can only ever read tab 1.

**1.1 `services/browser-agent-runtime/src/cdp/transport.mjs`** — NEW, replaces `cdp.mjs`

```js
export function createTransport() {
  // connect() now takes the BROWSER-level webSocketDebuggerUrl
  // send(method, params, sessionId)   ← the dead param finally used
  // on(method, handler)               ← per-sessionId event routing
  // close(code, reason)
  // timeouts: per-method override, default 15_000
  // diagnostics: ring buffer of the last 200 frames (redacted)
}
```

*Why:* `cdp.mjs:33` already accepts `sessionId` and writes it onto the message (`cdp.mjs:37`) — the transport is 90% there. It has zero callers. *What it does:* routes responses by `id` **and** events by `sessionId` (`cdp.mjs:21` currently dumps everything into one handler). Adds the timeout D9 lacks and the diagnostics ring buffer D8/§153 needs. *Interaction:* invisible.
**1.2 `services/browser-agent-runtime/src/cdp/targets.mjs`** — NEW

```js
export function createTargetManager(transport) {
  // Target.setAutoAttach({ autoAttach: true, waitForDebuggerOnStart: false, flatten: true })
  // Target.setDiscoverTargets({ discover: true })
  // attach(targetId)  → sessionId, memoised per tab
  // on targetCreated / targetDestroyed / targetInfoChanged → tab lifecycle
  // closeTarget, activateTarget
}
```

*Why:* `Target.attachToTarget` is absent repo-wide; `createTab` (`adapter.mjs:231`) creates a target that is never attached. *What it does:* makes every tab a first-class session. Handles `Target.detachedFromTarget` → mark tab dead rather than silently reading the wrong page. *Edge cases:* target created before autoAttach lands → reconcile against `Target.getTargets` on attach; renderer crash → `Inspector.targetCrashed` → `TAB_CRASHED`.

**1.3 `services/browser-agent-runtime/src/cdp.mjs`** — DELETE

Replaced by `cdp/transport.mjs`. Update both imports (`adapter.mjs:8`, staged copy).

**1.4 `services/browser-agent-runtime/src/adapter.mjs`** — HEAVY EDIT

- `openSession` (`:41-63`): fetch `/json/version` for the **browser** endpoint instead of `/json/list` page URLs; connect there; `Target.setAutoAttach`; attach every existing page target; enable domains **per session** (`Page.enable`, `Runtime.enable`, `DOM.enable`, `Accessibility.enable`, `Network.enable`) rather than once on the socket.
- `#evaluate(expression, tabId)` (`:86-90`): pass `tabId`'s `sessionId`. Add a per-call `timeoutMs`.
- `#onEvent` (`:65-84`): route by `message.sessionId` → the right tab. `frameNavigated` bumps **that tab's** pageState, not `activeTabId`'s (`:81` is wrong today).
- `observe`/`links`/`pageSource`/`navigate`/`click`/`type` (`:118-213`): thread `tabId` everywhere. `press`/`scroll` (`:215-227`) currently call `this.observe()` with no tabId — fix.
- `back`/`forward`/`reload` (`:189-191`): **bump pageState.** Mandatory — fixes D2.
- `createTab` (`:229-236`): attach the new target, wait for it, then observe. Today it observes the wrong page.
- `switchTab` (`:238-242`): validate the tab is attached and alive before switching.
- `closeTab` (`:243-250`): detach, then pick the next **attached** tab.
- `#checkRef` (`:108-116`): extend from pageState-only to the full tuple `(tabId, pageStateId, backendNodeId, fingerprint)` per §5.1.

*Why:* D1. *What it does:* makes multi-tab real. *Human interaction:* `browser_new_tab` / `browser_switch_tab` / `browser_close_tab` stop lying; the window's tab strip becomes trustworthy.

**1.5 `services/browser-agent-runtime/src/index.mjs`** — EDIT

- Fix the D7 hang: unparseable stdin JSON must emit `fail(requestId ?? "unknown", "BROWSER_PROTOCOL_MISMATCH", …)` instead of `continue` (`:142`). Otherwise Rust's `read_line` (`runtime.rs:126`) blocks forever.
- Add the v1.2 dispatch arms; give every arm its own `try/catch` so a thrown error yields a specific code instead of collapsing to `BROWSER_PROTOCOL_ERROR` (`:132`).
- Delete `actionInFlight` (`:6`, write-only).
- Advertise the full action surface in the `hello.ok` capability list (`:37` currently omits `source` and `links` despite both existing, and must now also name `perceive`, `select`, `check`, `radio`, `slider`, `setDate`, `upload`, `drag`, `hover`, `doubleClick`, `keyboard`).
- Wrap each frame with a monotonic `seq` so Rust can detect desync.

**1.6 `apps/desktop/src-tauri/src/browser/runtime.rs`** — EDIT

- `Worker` gains `stderr: ChildStderr` piped instead of `Stdio::null()` (`:77`), drained by a reader thread into a `VecDeque<String>` ring buffer (last 200) exposed via a new `diagnostics()` accessor. Fixes D8/§153.
- `Worker::request` (`:116-134`): bounded. Spawn a reader thread per request with an mpsc channel and `recv_timeout`; on expiry return `BROWSER_WORKER_TIMEOUT` and mark the worker suspect. Fixes D9 — today a hung page hangs the Tauri command thread while holding `AppState.browser`.
- `request()` (`:283`): correlate on `requestId`, verify it matches; reject a mismatched frame as `BROWSER_PROTOCOL_MISMATCH`.
- Replace `ALLOWED_PRESS_KEYS` (`:13-25`) with a delegation to `chord_policy.rs::is_allowed` (0.7), preserving the mirror comment at `:10-12`.
- Keep the ownership lockout (`:332-347`) but source `owner` from the richer model.

**1.7 `apps/desktop/src-tauri/src/browser/protocol.rs`** — EDIT

Make `WorkerRequest` **live**: `runtime.rs::request` deserializes the incoming command into it for validation, and `WorkerRequest::type_tag()` becomes the authoritative dispatch list. *Why:* D7 — it is currently a spec no code obeys.

**1.8 `apps/desktop/src-tauri/src/browser/session.rs`** — REVIVE

`SessionIdentity` + `same_session` finally get a caller: the ref-authorization tuple in Phase 5. *Why:* D7 — 16 lines of dead code that describe exactly the invariant you need.

**1.9 `apps/desktop/src-tauri/src/browser/permissions.rs`** — DELETE

`create_authorization` / `is_expired` have zero callers; `runtime.rs:438`/`:395` are the live path. Deleting removes a second, divergent expiry predicate.

**1.10 Tests**

- `test/transport.test.mjs` — sessionId routing, timeout, ring buffer redaction.
- `test/targets.test.mjs` — attach/create/switch/close/detach/crash against the fake CDP.
- `test/adapter-multitab.test.mjs` — asserts `switchTab` observes the **switched** target, i.e. the regression test for the silent lie.
- `runtime.rs` — a test that a timed-out worker returns `BROWSER_WORKER_TIMEOUT` and does not wedge the mutex.

**Gate:** Phase 0 tests still green; new multitab tests green; `browser_new_tab` → `browser_switch_tab` → `browser_observe` returns the correct URL for each tab.

---

### PHASE 2 — The Perception Engine core

This is the deliverable. D3 dies here.

**2.1 `services/browser-agent-runtime/src/perception/ax.mjs`** — NEW

```js
export async function captureAxTree(send, sessionId, { maxNodes = 2000 } = {})
// Accessibility.getFullAXTree → flat AXNode[]
// Keep: nodeId, backendDOMNodeId, role.value, name.value, description.value,
//       value.value, properties[], childIds, parentId, frameId, ignored
// Drop: ignored===true (but keep as a parent for child re-parenting)
// Hard stop at maxNodes, record how many were dropped
```

*Why:* rung 1, already `Accessibility.enable`d and never used (`adapter.mjs:51`). *What it does:* replaces `querySelectorAll` guessing with real semantics. *Bounds:* `getFullAXTree` on a heavy page can return 10k+ nodes; `maxNodes` with an honest `budget.axScanned` count is what keeps §159 honest.

**2.2 `services/browser-agent-runtime/src/perception/dom.mjs`** — NEW

```js
export async function captureDomAttributes(send, sessionId, backendNodeIds)
// DOM.getDocument(depth:-1, pierce:false) once, then a single pass
// extracting only the attributes we need for the ids we already have:
//   href, src, type, name, id, class (truncated), alt, title,
//   aria-*, data-*, role, type=password, contenteditable, download
```

*Why:* §17 — the AX tree alone misses sites with poor semantics. *What it does:* fills AX gaps without a second `Runtime.evaluate`. **Critically it is read-only — no attribute writes anywhere.** *Interaction:* invisible to the page, which is the point: perception must be side-effect-free.

**2.3 `services/browser-agent-runtime/src/perception/geometry.mjs`** — NEW

```js
export async function captureGeometry(send, sessionId, backendNodeIds, { batch = 64 })
// DOM.getBoxModel({ backendNodeId }) → model.content quad (8 pts)
// → axis-aligned { x, y, width, height }
// DOM.scrollIntoViewIfNeeded when the quad is outside the viewport
// Elements with no box (display:none, detached) → visible:false, dropped
```

*Why:* §21/§122 geometry as *supporting* information; `backendDOMNodeId` is the AX↔DOM join key. *What it does:* gives "meaning AND physical location" with zero extra JS injection — no `getBoundingClientRect` polling, no synthetic scroll hacks. *Edge cases:* zero-area quad → treat as invisible; quad larger than viewport → clamp and flag `confidence: "low"`; stale `backendNodeId` → CDP error → drop the element, do not fail the perceive.

**2.4 `services/browser-agent-runtime/src/perception/refs.mjs`** — NEW

```js
export function createRefRegistry() {
  // key = `${tabId}:${pageStateId}`
  // get(tabId, pageStateId, backendNodeId, fingerprint) → existing ref | new ref
  // invalidate(tabId, pageStateId)
  // invalidateTab(tabId)
  // all(pageStateId) → RefRecord[]
  // rebase(tabId, pageStateId, oldRecord) → new ref after a soft re-render
}
export function fingerprintOf({ role, name, actions })   // normName = lowercase, ws-collapsed, trimmed
```

*Why:* §19/§20 plus D3, and the naming contract in §0.C. *What it does:* implements **state-scoped stable refs with fingerprint-based re-acquisition** — stable within a pageState, fingerprint-recovered after a framework re-render, dead across a pageState bump. This single file is what turns the diff from a storm into a signal. *Interaction:* Agent X now sees `e17` mean the same thing across repeated perceives of the same page — which is what makes "the second one" (§41, §61) reliable.

**2.5 `services/browser-agent-runtime/src/perception/normalize.mjs`** — NEW

```js
export const AX_ROLE_MAP = { /* ~60 AX roles → octavius roles */ };
export const ACTION_BY_ROLE = { /* role → allowed actions */ };
export function isCredential(axNode, domAttrs)   // §102
export function classifyCredential(role, domAttrs) // password | otp | mfa | card | cvc | none
export function computeActions(role, domAttrs, axProps)
export function normalizeElement(axNode, domAttrs, box, frameId)
export function normalizeElements(axNodes, domById, geometryById, opts)
```

*Why:* §18 semantic normalization. *What it does:* `<button>`, `<a>`, `<div role=button>` all → `role: "button", actions: ["click"]`. `<input>`, `<textarea>`, `[contenteditable]` → `role: "textbox", actions: ["type","clear"]`.

**Credential hardening (fixes D12):** `isCredential` must cover `type=password` **and** `autocomplete` in `{current-password,new-password,one-time-code,cc-cs otp}` **and** name/id/aria-label matching `/otp|one[- ]?time|2fa|mfa|verification[- ]?code|recovery[- ]?code|cvv|cvc|card[- ]?number|security[- ]?code/i`, **and** AX role `SecureTextField` — a superset of today's `observe.mjs:45`. `classifyCredential` then returns a *category* so the agent can reason ("this is a card number field") without ever seeing the value. §102 satisfied by construction: for `credential !== "none"`, `name` is redacted to the category and `value` is never emitted.

**2.6 `services/browser-agent-runtime/src/perception/classify.mjs`** — NEW

```js
export const PAGE_TYPES = ["SEARCH_RESULTS","MEDIA_DETAIL","MEDIA_LIBRARY","LOGIN","SIGNUP",
  "CHECKOUT","ARTICLE","VIDEO_PLAYER","IMAGE_GALLERY","MUSIC_LIBRARY","DOCUMENT",
  "FORUM","PROFILE","PRODUCT","HOME","UNKNOWN"];
export function classifyPage({ axTree, dom, url, title, entities })
export function confidenceFor(classifyResult)
```

*Why:* §13/§46 — deterministic first, never an LLM. *What it does:* rule cascade — URL host patterns → AX landmark composition (`search` landmark + list of `listitem` → `SEARCH_RESULTS`) → DOM meta (`og:type`) → title heuristics. Emits `typeConfidence`. §55 satisfied.

**2.7 `services/browser-agent-runtime/src/perception/entities.mjs`** — NEW

```js
export function detectCards(normalized, axTree)   // repeated sibling structure
export function assembleEntities(cards, normalized)
export function mergeMediaSignals(entities, dom)    // <video>/<source>/poster/download links
```

*Why:* §23, §34, §127 — "the second one" needs card identity. *What it does:* groups elements into repeated containers by structural signature (same role multiset + same child count + sibling adjacency), then assigns `video_01`, `video_02`. Attaches each card's child refs so `download` is known to belong to result #3 (§22). *Media fields:* only what the page actually exposes — `title`, `creator`, `duration`, `resolution`, `orientation`, `thumbnail`, `source`, `license` — each carrying `verified: true|false`. **§50 no-false-precision is a data-shape requirement, not a prompt requirement:** an unexposed field is `null` with `verified: false`, never guessed.

**2.8 `services/browser-agent-runtime/src/perception/diff.mjs`** — NEW

```js
export function diffPages(prev, next, { byRef = true } = {})
// → { added: ref[], removed: ref[], changed: [{ref, fields[]}],
//     textChanged, navigation, pageTypeChanged, entitiesAdded, entitiesRemoved }
export function summarizeForModel(diff)  // §26: compact, not a re-dump
```

*Why:* §26/§59, and it fixes D3's storm. *What it does:* diffs **by ref identity**, not by array position. An insertion at the top of the page produces `added: ["e200"]`, not 200 added + 200 removed. `changed` reports which fields flipped (`enabled`, `name`, `visible`, `bounds`) so the model learns "the Download button became disabled" rather than "something changed". `summarizeForModel` emits counts + names, never the whole payload.

**2.9 `services/browser-agent-runtime/src/perception/page-model.mjs`** — NEW

```js
export function buildPageModel({ session, tab, page, elements, entities, relationships,
                                actions, auth, navigation, ownership, scroll, diff, budget })
export function applyBudget(model, limits)   // truncate + set flags honestly
```

*Why:* §24. *What it does:* assembles PageModel v2, applies §5.4 budgets, and stamps `trust: "untrusted-web-content"` **here** so it is transported rather than re-asserted (fixes D5's downstream half). **Critical:** when a budget truncates, it sets `budget.truncated: true` and `budget.droppedElements: n`. Silently dropping is how an agent hallucinates "there were only 12 results".

**2.10 `services/browser-agent-runtime/src/perception/auth.mjs`** — NEW

```js
export function detectAuth({ axTree, dom, url, elements })
// → { state: "none"|"required"|"authenticated"|"captcha_required"|"unknown", signals: [] }
export function detectCaptcha(...)
```

*Why:* §66/§67, fixes D12. *What it does:* real four-state detection. `required` = a `SecureTextField`/password AX role, or a form posting to an auth-looking path. `authenticated` = an AX `button`/`link` named sign-out/account/profile, or absence of credential fields on a known-authenticated route. `captcha_required` = AX/DOM signals for reCAPTCHA/hCaptcha/Turnstile/Cloudflare challenge. **Every state carries `signals: string[]`** so the agent's decision is auditable rather than magic.

**2.11 `services/browser-agent-runtime/src/perception/index.mjs`** — NEW

```js
export async function perceive({ transport, targets, tabId, level, intent, registry, prev, limits })
```

Orchestrates 2.1→2.10, picks the minimum CDP work for the requested level, applies intent filtering, returns `{ model, raw }`.

**2.12 `services/browser-agent-runtime/src/observe.mjs`** — REDUCE then DELETE

Phase 2 keeps `SCRAPER_SOURCE` alive for `browser_observe` compatibility (Phase 6 migrates callers), but the ref-writing loop at `:41` is removed from the L2 path **entirely**. After Phase 6 the file is deleted and `page.source`/`page.links` (the only remaining consumers) move to `perception/`.

*Why:* D3 — `setAttribute` on 160 live nodes per perceive is the single clearest violation of "perception must not perturb the environment", and it is what makes a page behave differently under the agent than under the human. That directly contradicts §13/§74.

**2.13 Tests** — `test/perception-*.test.mjs`

Fixture AX trees + DOM attribute maps + geometry, no Chromium:

- `ax.test.mjs` — filtering, `maxNodes` hard stop, ignored-node re-parenting, iframe `frameId` separation (§57).
- `normalize.test.mjs` — role map coverage, action derivation, **credential superset** (asserts `one-time-code`, `cc-number`, `cvv`, `SecureTextField` all classify and redact), the `name`/`value` suppression path.
- `refs.test.mjs` — stability within a pageState; total invalidation across a bump; `rebase` after a re-render; ref↔`backendNodeId` bijectivity.
- `diff.test.mjs` — the storm regression: insert-at-top yields 1 added / 0 removed.
- `classify.test.mjs` — one fixture per `PAGE_TYPES` entry + a deliberately ambiguous page asserting `UNKNOWN` + low confidence.
- `entities.test.mjs` — repeated-card grouping, ordinal stability, media field honesty (`verified:false` when absent).
- `auth.test.mjs` — all five states.
- `page-model.test.mjs` — budget truncation sets `truncated`; `trust` present exactly once.

---

### PHASE 3 — Real input, full action surface, settle, verification

**This phase delivers the complete §5.5 surface.** Nothing here is deferred.

**3.1 `services/browser-agent-runtime/src/actions/resolve.mjs`** — NEW

```js
export async function resolveRef({ transport, registry, tabId, pageStateId, ref, intent })
// 1. validate pageState        → STALE_PAGE
// 2. DOM.describeNode(backendNodeId) → alive?
// 3. if dead → re-perceive L2, fingerprint match → STALE_NODE_RECOVERED
// 4. if still unmatched → ELEMENT_NOT_FOUND + 3 nearest by (role, name) similarity
// → { record, recovered: boolean, previousRef }
```

*Why:* §5.2. *What it does:* implements the three-tier staleness that replaces today's single opt-in check (`adapter.mjs:108-116`), for **all 11** ref-taking tools. *Interaction:* Agent X either succeeds transparently, or gets told to re-perceive. It never silently clicks the wrong thing.

**3.2 `services/browser-agent-runtime/src/actions/act.mjs`** — NEW

```js
export async function click(ctx, resolved)          // Input.dispatchMouseEvent at box centre
export async function doubleClick(ctx, resolved)     // clickCount: 2
export async function hover(ctx, resolved)           // mouseMoved only
export async function typeInto(ctx, resolved, text, { clear = true })
export async function pressKey(ctx, key)             // single key, allowlisted
export async function chord(ctx, spec)               // "Ctrl+V" etc., closed set
export async function scrollBy(ctx, dx, dy)
export async function cursorPathFor(ctx, resolved)   // → screen points for Phase 8
```

*Why:* D4 + §74 + correction 4. *What it does:* replaces `n.click()` (`adapter.mjs:198`) with the real sequence:

```text
DOM.scrollIntoViewIfNeeded(backendNodeId)      → element is on screen
DOM.getBoxModel(backendNodeId) → centre
[Phase 8] SendInput cursor move                → OS cursor visibly moves; on guard failure
                                                 fall back to the dispatch below with
                                                 cursor:"cdp-fallback" (§5.8)
Input.dispatchMouseEvent(mouseMoved)           → CDP-level move
Input.dispatchMouseEvent(mousePressed, button:left, clickCount:1)
Input.dispatchMouseEvent(mouseReleased)
```

This gives real hit-testing (`elementFromPoint` semantics), correct overlay behaviour, and — the thing §74 actually promises — a cursor the user can watch move.

*Per-action specifics:*

| Action | Sequence | Note |
|---|---|---|
| `click` | pressed/released, `clickCount: 1` | default |
| `doubleClick` | pressed/released ×2, `clickCount: 2` | also fires `dblclick` DOM event; needed for list-item expanders |
| `hover` | `mouseMoved` only, no press | required before click on menu/hover-reveal UIs; also the §56 probe for hover-only controls |
| `typeInto` | `DOM.focus` + `Input.insertText` | handles React controlled inputs and IME correctly |
| `pressKey` | keyDown + keyUp, single allowlisted key | replaces `adapter.mjs:217-218` verbatim behaviour |
| `chord` | modifier-down → key → modifier-up | only the §5.6 closed set |
| `scrollBy` | clamped ±2000, `window.scrollBy` | unchanged bound |

**Accepted trade-off, recorded deliberately:** `typeInto` uses `Input.insertText`, which produces **correct** browser input but not a key-by-key visual typing animation. Functionally this is superior (IME, React, undo-stack correctness). The **ghost-user visual behaviour is delivered by cursor movement and clicking** (§5.8), which is what §74 actually asks for. Per-action `typeSlowly()` — dispatching synthetic `keyDown`/`char`/`keyUp` per character — is available behind the same chord policy but is *not* the default, because it is slower and strictly less correct for controlled inputs.

*Credential gate:* `resolved.record.credential !== "none"` resolves but rejects with `CREDENTIAL_FIELD_BLOCKED` — and unlike `adapter.mjs:209` it uses the **full** classifier from 2.5, so OTP/MFA/card/CVV fields are covered.

**3.3 `services/browser-agent-runtime/src/actions/settle.mjs`** — NEW

```js
export async function settle(ctx, { reason, timeoutMs = 10000 })
// deterministic, not a sleep:
//   1. document.readyState === "complete"|"interactive"
//   2. network idle: Network.requestWillBeSent / loadingFinished counter == 0
//      for 2 consecutive 150ms windows
//   3. no visible spinner/progress AX node (aria-busy, role=progressbar)
//   4. AX tree fingerprint stable across two samples 200ms apart
// → { settled: bool, waitedMs, reason: "ready"|"network-idle"|"dom-stable"|"timeout" }
```

*Why:* plan §1194–1202 "do not rely on arbitrary sleeps"; PRD §26 "wait for relevant settling"; PRD §108 "distinguish slow website from dead website". *What it does:* `browser_wait` (a bare `setTimeout`, `browser-tools.ts:204-207`) is retained for the **human** but the agent never uses it — every agent action calls `settle()` first. *Edge cases:* infinite scroll never settles → bounded by `timeoutMs`, then proceed with a visible `settled: false`; a page that polls forever → the network-idle counter must have a decay window or it never settles.

**3.4 `services/browser-agent-runtime/src/actions/verify.mjs`** — NEW

```js
export async function verifyPostcondition(ctx, action, resolved)
// per §89:
//   click  → did the target navigate / did the expected element appear /
//            did focus land where intended
//   type   → does the field's AX value now match (length only for credentials)
//   search → did a results landmark appear
//   download→ did a downloadWillBegin fire with a new guid
// → { satisfied: bool, evidence: {...}, observed: PageDiff }
```

*Why:* §89/§90 no-fake-success, §36 exact asset identification. *What it does:* every action returns evidence, not a boolean. This is the difference between "clicked Download" and "the download actually started" (§28's example). *Interaction:* Agent X can now say "I clicked Download and the file arrived" instead of "I clicked Download".

**3.5 `services/browser-agent-runtime/src/actions/forms.mjs`** — NEW

```js
export async function selectOption(ctx, resolved, valueOrLabel)
export async function setChecked(ctx, resolved, checked)      // checkbox toggle
export async function setRadio(ctx, resolved, groupValue)     // clears siblings
export async function setSlider(ctx, resolved, value, { min, max, step })
export async function setDate(ctx, resolved, isoDate)          // date picker
export async function uploadFile(ctx, resolved, stagedPath)    // Rust-validated
```

*Why:* §6 forms — selects, checkboxes, radios, sliders, date pickers, file upload. Today `select` is *observed* (`observe.mjs:40` includes `select`) but **never operable**, and its options are never read.

*Per-control mechanism:*

| Control | Mechanism |
|---|---|
| `<select>` | `DOM.getContentQuads` + `Input.dispatchMouseEvent` to open the native popup, then arrow keys + `Enter`; or `Runtime.callFunctionOn` on the resolved node for React-controlled selects. Options are read via `DOM.describeNode` children so the model can be told what choices exist. |
| checkbox | read `AXNode.properties.checked`, dispatch a real click at the box centre (not a synthetic `.click()`), then re-read `checked` and assert it flipped — a checkbox that did not change is `VERIFY_FAILED`. |
| radio | click the target, then assert exactly one member of `AXNode` radio group is checked. |
| slider | compute the target x from `min`/`max`/`step` and the box width, dispatch press/move/release along the track. Also accepts an absolute value and derives the point. |
| date picker | two strategies: type an ISO string into a text-backed date input via `Input.insertText`, or click the calendar cell whose `AXNode` name matches the day. Detect which by the AX role (`combobox` vs `grid`/`dialog`). |
| upload | `DOM.setFileInputFiles({ files })` with a path that has passed `upload_policy::validate_upload` (0.8) from **Rust** before the worker ever sees it. |

*Upload security:* the worker never resolves a path. Rust validates, then passes an already-canonicalised absolute path. The worker refuses anything that did not arrive via that channel. `path_policy.rs:3-5 ALLOWED_EXTENSIONS` is for inbound downloads and is **not** extended — `UPLOAD_ALLOWED_EXTENSIONS` (0.8) is a separate list. *Interaction:* enables §116 image/reference upload workflows.

**3.6 `services/browser-agent-runtime/src/actions/drag.mjs`** — NEW

```js
export async function dragTo(ctx, sourceRef, targetRef, { steps = 24 } = {})
```

`Input.dispatchMouseEvent` pressed → moved through interpolated points → released. *Why:* §6 drag-and-drop; §123 sliders. *What it does:* a **real pointer drag**, which is the only thing HTML5 drag-and-drop actually honours — a synthetic `DragEvent` is ignored by most real implementations. Interpolation over `steps` matters because a single jump is not recognised as a drag by several frameworks. *Interaction:* enables drag-to-reorder, slider-by-thumb, and file-drop-into-upload-zone.

**3.7 DELETE `adapter.mjs:193-227`** (`click`, `type`, `press`, `scroll`) — superseded by 3.2.

**3.8 Tests** — `test/actions-*.test.mjs`

- `resolve.test.mjs` — all three staleness tiers, including the React re-render recovery.
- `act.test.mjs` — asserts the exact CDP call sequence **for every action in §5.5**, and asserts `n.click()` / `Runtime.evaluate`-based actuation never appears in any actuation path. This is the regression lock for rule 9 ("no arbitrary JS to Agent X") — which today's code actually violates.
- `act-chords.test.mjs` — every allowed chord dispatches modifier-down/key/modifier-up in order; every denied chord from `DENIED_BROWSER_CHROME` is refused before any dispatch; an unknown spec is refused.
- `settle.test.mjs` — ready, network-idle, dom-stable, timeout, never-settling-infinite-scroll.
- `verify.test.mjs` — postcondition satisfied and unsatisfied for each action class.
- `forms.test.mjs` — select/checkbox/radio/slider/date/upload against fixture DOM, including "checkbox did not flip → `VERIFY_FAILED`".
- `drag.test.mjs` — interpolation count, press/move/release ordering, both refs resolved and both `pageStateId`-checked.
- `upload-policy.test.mjs` — the worker refuses a path that did not arrive pre-validated from Rust.

---

### PHASE 4 — Semantic layer

**4.1 `services/browser-agent-runtime/src/perception/actions.mjs`** — NEW

```js
export function discoverActions(elements)  // → { SEARCH: ["e17","e18"], MEDIA: [...], … }
export function filterByIntent(groups, intent)  // §43/44/45
export function capPerGroup(groups, cap = 24)
```

*Why:* §42 ("100 meaningless buttons") + §43–45 intent filtering. *What it does:* groups refs by semantic action class. With `intent:"search"` the model gets the search field, submit, filters and the results region — not a 200-element inventory. *Interaction:* this is the largest single token saving in the milestone, and it is driven by the `intent` argument on `browser_perceive`.

**4.2 Delete `adapter.mjs:141-158 links()`** → move to `perception/links.mjs`, now per-tab and iframe-aware. *Why:* `page.links` remains the L1 rung and `search.rs` depends on its `{text,href,context}` shape (`search.rs:50-54`) — so the **shape is frozen**, only the transport and traversal change. `research-extraction-contract.test.ts:85-91` also pins it.

**4.3 Move `adapter.mjs:165-178 pageSource()`** → `perception/source.mjs`, with the credential-redaction regex at `:169` replaced by a **DOM-walk redaction** that catches `value='x'`, unquoted `value=x`, and `value = "x"` (today's single regex misses all three — D12), plus `<input>` value-property stripping.

**4.4 Tests** — `test/actions-discovery.test.mjs`, `test/links.test.mjs` (asserts the `{text,href,context}` shape `search.rs` parses), `test/source-redaction.test.mjs`.

---

### PHASE 5 — The typed Rust boundary

**5.1 `apps/desktop/src-tauri/src/browser/perception/model.rs`** — NEW

Typed mirrors of PageModel v2:

```rust
pub struct PageModel { pub trust: Trust, pub session: SessionRef, pub tab: TabRef,
    pub page: PageRef, pub navigation: Navigation, pub authentication: Authentication,
    pub ownership: Ownership, pub interactive: Vec<PageElement>,
    pub actions: BTreeMap<String, Vec<String>>, pub entities: Vec<PageEntity>,
    pub relationships: Vec<Relationship>, pub relevant_text: Option<String>,
    pub diff: Option<PageDiff>, pub budget: Budget }
pub struct PageElement { ref_, role, name: Option<String>, value: Option<String>,
    credential: CredentialClass, actions: Vec<Action>, enabled, visible,
    confidence, bounds: Option<Bounds>, frame_id: Option<String> }
```

with `Trust` a single-variant enum (`UntrustedWebContent`) so it cannot be widened, and `CredentialClass` a real enum so `type` cannot reach a credential field even by mistake.

*Why:* `runtime.rs:42` currently types `elements` as `Vec<serde_json::Value>` — Rust does not model the element shape at all, so every guarantee must be re-established in TS. *What it does:* moves all guarantees into the type system at the trust boundary. *Interaction:* TS becomes a well-typed projection of a Rust-validated model rather than the only place validation happens.

**5.2 `apps/desktop/src-tauri/src/browser/perception/cache.rs`** — NEW

Per-tab ring of the last N (2) `PageModel`s plus the current one, for diffing and for `requiresFreshObservation` enforcement. *Why:* `status.observation` holds exactly **one** observation (`runtime.rs:56`), so there is no diff base and no way to answer "is this ref still current" in Rust. *What it does:* makes identity-aware diffs and stale enforcement native (the diff is not a level - Correction 10).

**5.3 `apps/desktop/src-tauri/src/browser/perception/policy.rs`** — NEW

The perception/action gates in one place: level+intent validation, tab existence, ownership, credential-action refusal, budget caps, **and chord/upload validation delegating to `chord_policy.rs` and `upload_policy.rs`**. *Why:* today the policy is smeared across `runtime.rs:290-347` and duplicated into the worker (`adapter.mjs:11-28`). Two copies drift — the comment at `runtime.rs:10-12` even says so. *What it does:* Rust is the single outer fence; the worker's copy becomes defence-in-depth and is asserted **equal** by a test.

**5.4 `apps/desktop/src-tauri/src/browser/runtime.rs`** — EDIT

- `BrowserObservation` (`:30-45`) becomes `PageModel` — which **fixes D5**, because `trust` and `diff` finally exist as fields.
- `request()` (`:283`) gains: `page.perceive` / `input.*` arms, ref-`pageState` validation via `cache.rs`, credential-action refusal, upload pre-validation via `upload_policy.rs`, chord validation via `chord_policy.rs`, and the unified ownership lockout covering the whole action set.
- `authorize()` (`:438`) / `consume_authorization()` (`:395`): extend the binding tuple with `frame_id` and the element's **fingerprint**, not just `target_id`. A token minted for one Download button must not authorise a different one after the page re-renders. TTL stays 60s (`runtime.rs:463`).
- Keep `window_handle()` (`:537`) and the five Win32 wrappers; Phase 8 extends them.

**5.5 `apps/desktop/src-tauri/src/lib.rs`** — EDIT

Add three commands and register them at `:5706-5724`:

```rust
octavius_browser_perceive(level: u8, intent: Option<String>, tab_id: Option<String>)
  -> browser::perception::model::PageModel
octavius_browser_act(action: BrowserAction) -> BrowserActionResult
octavius_browser_diagnostics() -> Vec<String>       // §153
```

Keep `octavius_browser_command` (`:1312`) as the legacy passthrough so `search.rs`, `research.rs` and `media_search.rs` keep working untouched during migration. *Why:* a phased migration needs a working old path. *Interaction:* §76's UI gets a typed command to call instead of raw JSON.

**5.6 Tests** — `perception/model.rs` serde round-trips for every enum; `cache.rs` diff base; `policy.rs` table tests for each gate; `runtime.rs` asserts `trust` and `diff` now survive the boundary (the D5 regression test).

**5.8 `apps/desktop/src-tauri/src/browser/research_budget.rs`** — NEW *(correction 9, §0.F)*

```rust
pub struct ResearchBudget {
    pub max_sources: u32,               // 20
    pub max_pages: u32,                 // 30
    pub max_tabs: u32,                  // 8
    pub max_search_queries: u32,        // 5
    pub max_research_time_ms: u64,      // 180_000
    pub min_sources_before_present: u32,// 3
}
pub struct ResearchLedger {
    pub sources_inspected: u32,
    pub pages_perceived: u32,
    pub queries_issued: u32,
    pub new_entities_last_n: Vec<u32>,  // for the diminishing-returns test
}
pub fn admit(ledger: &mut ResearchLedger, budget: &ResearchBudget) -> Result<(), String>
pub fn coverage(ledger: &ResearchLedger, budget: &ResearchBudget) -> Coverage  // "sufficient" | "thin"
```

`admit()` is the single gate every browser command consults when a run has an active research budget; `sources_inspected` is the number the agent is allowed to quote, so it is a real counter, not an estimate. *Why:* the honesty rule in §0.F is unimplementable without a counter the runtime owns — if the model tracked it, it would be a guess. *Interaction:* invisible; the only visible effect is the source count in the result and `coverage: "thin"`.

---

### PHASE 6 — Agent X integration

**6.1 `apps/editor-ui/src/features/browser-agent/types.ts`** — REWRITE

PageModel v2 in TS. Extend `BrowserAuthState` with `"captcha_required"` (it already declares `lifecycle: "captcha_required"` at `:6-11` but nothing ever produces it). Wire up `DEFAULT_BROWSER_BUDGET` (`:88-97`) to the actual limits — it is currently declared and never read (D11), so this also fixes the dead budget. *Why:* §159. *What it does:* makes the budgets real.

**6.2 `apps/editor-ui/src/features/browser-agent/browser-agent-client.ts`** — EDIT

- `perceive({level, intent, tabId})` and `act(action)` → the two new commands.
- **Fix the trust bug at `:65`:** read `value.trust` from the wire instead of hardcoding. With `Trust` now a Rust enum this becomes structurally safe.
- Add a typed `BrowserAction` union mirroring the Rust enum so a malformed action cannot cross.
- Validate `elements` on arrival (today `value.elements` is passed through **by reference** at `:61` with no validation — a wire element missing `enabled` becomes `undefined` at runtime).

**6.3 `apps/editor-ui/src/features/editor/ai/tools/browser-tools.ts`** — HEAVY EDIT

- Add `browser_perceive`:
  `z.object({ level: z.number().int().min(0).max(4).default(2), intent: z.enum([...]).optional(), tabId: z.string().optional() })`. Description states the escalation rule and the budget.
- **`pageStateId: z.string().min(1)` — REQUIRED, not `.optional()`, on all 11 ref-taking mutating tools:**

```text
browser_click        browser_double_click   browser_type       browser_hover
browser_select       browser_check          browser_radio       browser_set_slider
browser_set_date     browser_drag           browser_upload
```

This is the single most important line in the phase — it turns D2's opt-in guard into a hard boundary (§0.B.2). Today it is `.optional()` on click (`:110`) and type (`:135`), which means the model may omit it and the entire stale check is skipped. The model always has a valid `pageStateId` from the last perceive, so requiring it costs nothing in practice.

- Add `browser_double_click`, `browser_hover`, `browser_select`, `browser_check`, `browser_radio`, `browser_set_slider`, `browser_set_date`, `browser_drag`, `browser_upload`, `browser_keyboard`.
- Add a shared `withStaleRecovery(fn)` helper: on `STALE_NODE_RECOVERED` return the fresh ref and re-run **once**; on `STALE_PAGE` return a directive-shaped error telling the model to perceive. `maxRetriesPerAction: 1` is already declared (`types.ts:96`) — this finally enforces it.
- Update descriptions: every ref-taking tool's description must state that the ref comes from the **most recent** `browser_perceive`, dies on any page change, and that `pageStateId` must match it.

**6.4 `apps/editor-ui/src/features/editor/ai/hooks/use-agent-chat.ts`** — EDIT

The context-projection fix (D11). Tool results currently go to the model verbatim. Add a per-tool projection so:

- `browser_perceive` at L2/L3 returns `page`, `interactive`, `actions`, `entities`, `budget` — and `relevantText` **only** when `level <= 1`, when the caller explicitly asked, or when `budget.truncated` is true.
- `browser_act` returns `{ ok, effect, postcondition, diff }`, never a full PageModel.
- This is what makes §158's "fast state → fast semantic structure → deeper extraction only when necessary" real rather than aspirational.

Also: wire `TOOL_METADATA.requiresFreshObservation` (`agent-tasks.ts:348-370`) into the envelope — if a ref-taking tool is called with no perceive for the current `pageState` in this run, inject a fresh L2 perceive first. The flag exists; nothing reads it (D2).

**6.5 `apps/editor-ui/src/features/editor/ai/tools/agent-tasks.ts`** — EDIT

Consume `requiresFreshObservation`; add the new tools to `TOOL_METADATA` and `READ_ONLY_TOOLS`. `browser_perceive` = `mutatesBrowser: false`; the new action tools = `mutatesBrowser: true`. **Every one of the 11 ref-taking tools gets `requiresFreshObservation: true`** so the envelope can enforce the perceive-before-act ordering.

**6.6 `apps/editor-ui/src/features/editor/ai/capability-map.ts`** — EDIT

Add rows for all 11 new tools. `browser_upload` gets `approval: true` (§5.5 — it reads the local filesystem and hands the file to a remote site). All `category: "research"`, `resolver: "none"`, `destructive: false`, `slash: null`.

**6.7 `apps/editor-ui/src/features/editor/ai/tools/tool-catalog.ts` + `tool-profiles.ts`** — EDIT

`browser_perceive` must inherit `browserRelated: true` and the `browser` family so it is stripped from every profile except `deep_browser`/`extract` (`tool-profiles.ts:85-102`). §119 is a planning decision, not a tool decision, so `capability-planner.ts` needs no change — but AUDIT-2 (`capability-planner.test.ts:489-498`) already asserts observe+search co-grant, which is the behaviour §80 depends on.

**6.8 `apps/editor-ui/src/features/browser-agent/browser-context.ts`** — EDIT

Emit L0 always (page identity, owner, auth, pageState, tab count, scroll) plus a one-line summary of the last diff. Currently 5 lines of static header (`:8-15`) — the model gets no sense of what changed.

**6.9 `apps/editor-ui/src/features/editor/ai/registry.ts`** — EDIT

Update `SYSTEM_PROMPT:91` to describe the level ladder, the ref lifecycle, and the three staleness tiers. Remove the prose-only rule that is now machine-enforced.

**6.10 `apps/editor-ui/src/features/editor/ai/runtime/pending-tasks.ts`** — EDIT

The `auth` `PendingKind` (`:23`) and `awaiting-user-auth` run state (`agent-run.ts:35`) are **unreachable today** — no browser tool ever creates an `auth` pending; only tests do. With `auth.captcha_required` from 2.10, `browser_perceive` can now return `needsInput: { kind: "auth" }` when it sees a login or CAPTCHA wall, and `agent-tasks.ts` `registerPending` handles the rest. §40/§167 become real instead of aspirational.

**6.10b `browser_perceive` surfaces the research ledger** *(correction 9, §0.F)*

`browser_perceive` returns `research: { sourcesInspected, pagesPerceived, queriesIssued, maxSources, coverage }` whenever a research budget is active for the run. `browser-tools.ts` then states the honest count in the tool result — *"I searched 14 relevant sources"* — and `coverage: "thin"` when `sourcesInspected < minSourcesBeforePresent`. This is what makes the §0.F honesty rule visible to Agent X instead of implicit.

**6.11 Tests** — new `apps/editor-ui/tests/` files

- `browser-perception-tool-contract.test.ts` — **`pageStateId` is required on all 11 ref-taking tools (table-driven: parse each schema and assert it rejects an omitted value)**; the 11 new tools exist; `browser_perceive` carries `level`/`intent`.
- `browser-stale-recovery.test.ts` — `STALE_NODE` recovers once; `STALE_PAGE` returns a perceive directive; no infinite retry; recovery applies to every ref-taking tool, not just click/type.
- `browser-perception-projection.test.ts` — `relevantText` absent from an L2 result, present at L1.
- `browser-auth-pending.test.ts` — a `captcha_required` perception creates an `auth` PendingTask and a bare "continue" resumes it.
- `browser-chord-contract.test.ts` — `browser_keyboard` exists; its description names the closed allowlist and the browser-chrome denials.
- `browser-upload-policy-contract.test.ts` — `browser_upload` has `approval: true` in the capability map and routes through `upload_policy::validate_upload`, not `path_policy::validate_download`.
- Update browser-agent-contract.test.ts:35-57 (it asserts exactly which browser_* tools exist and that browser_eval|browser_execute_script|browser_run_code are absent — that negative assertion is the reason Phase 3's actuation rewrite matters, and it must be extended to forbid Runtime.evaluate-based actuation in the source).
- Update agent-x-task-context.test.ts:112-120 (pinned pageStateId semantics).
### PHASE 7 — The human workspace

**7.1 `apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx`** — HEAVY EDIT
Current state: 338 lines, tabs are bare ids (`:186-198`), 40 elements hard-capped with no grouping (`:268`), activity log is local-only and records only the user's own clicks (`:56`, never subscribes to the agent's tool stream), `Observe` passes `undefined as unknown as string` (`:250`), and the takeover swap has no pending state (`:240-248`).

- **Tabs:** real titles + favicon + close from `PageModel.tab`; disabled while a tool is mid-flight; the active tab derived from `model.session.activeTabId`. Tabs are real sessions after Phase 1, so this strip becomes trustworthy for the first time.
- **Live page panel:** replace the 40-element flat list with the §4.1 action groups. Show the ref, role, name, state badges, and `confidence`. Show entities as cards with their child refs so the human can see "result #3 owns this Download button" (§22).
- **Ownership strip:** a real state machine — `agent` / `user` / `paused` / `auth_required` / `captcha_required` — driven by `model.ownership` + `model.authentication`, never inferred from a button swap (§141 visual transparency).
- **Activity feed:** subscribe to the agent's **actual** tool stream, not local clicks. Render §134 human-meaningful phases ("Searching…", "Comparing candidates…", "Downloading…") and never implementation details (§75 explicitly forbids `AXTree node #843`, `elementRef=e43`, `profile=deep_browser`).
- **Diff display:** whenever a diff is present, show `+3 results`, `−spinner`, `Download disabled`.
- **Cursor status:** surface `cursor: "os" | "cdp-fallback"` from §5.7 so the human can tell whether the agent is visibly driving the cursor or dispatching invisibly. A persistent `cdp-fallback` badge is a diagnostic, not noise — it means a guard is failing.
- Keep the file's own rule at `:37-40`: **never render screenshots or a fake DOM.**

**7.2 `apps/editor-ui/src/features/browser-agent/browser-agent-mount.tsx`** — DELETE

A second, older, competing panel that still `return null`s when not running (`:57-59`) — the exact bug `browser-open-intent.test.ts:45-61` pins as **fixed** in the window component. Two panels, one of them broken. Both are exported from `index.ts`. *Why:* §12/§77 one shell, one browser.

**7.3 `apps/editor-ui/src/features/browser-agent/index.ts`** — EDIT

Drop the mount export.

**7.4 `apps/editor-ui/src/features/editor/editor.tsx`** — VERIFY

Confirm `BrowserAgentWindow` is the only mount point (it already is, per the earlier read).

**7.5 `apps/editor-ui/src/features/browser-agent/browser-control.tsx`** — NEW

The §11/§78/§79/§143 shell controls: show, hide, minimise, restore — **without destroying the session**. Today `Close` (`browser-agent-window.tsx:178`) calls `close()` **and** `clearSession()`, which kills Chromium. §78 requires hide ≠ cancel, and §143 requires close during a task to pause the browser portion explicitly rather than leave the agent believing the browser exists. *Interaction:* the user's single most-requested affordance.

**7.6 Auth handoff** — EDITS to `browser-agent-window.tsx` + `browser-tools.ts`

Render the auth banner from `model.authentication.state` including `captcha_required`. §103: the human types the credential into **real Chromium**; the perception layer marks the field `credential` and never emits its value, so there is nothing for Agent X to leak. The window shows *"Sign-in required — take control to continue. Your credentials never reach the model."*

**7.7 Tests** — `browser-window-perception.test.ts` (groups render, entities render, ownership states render, credential fields show the placeholder and a disabled action, cursor-status badge renders), `browser-session-hide.test.ts` (hide does **not** call `clearSession`).

**7.8 Research coverage strip** *(correction 9, §0.F)*

The window shows the honest research state: sources inspected vs. budget, queries issued, and a `coverage: "thin"` warning when the agent stopped below `minSourcesBeforePresent`. The human must be able to see *"I looked at 14 sites"* without reading the chat transcript, and must be able to tell the difference between "I searched a lot" and "I gave up early" — §75 forbids showing implementation details, and these are product facts, not implementation details.

### PHASE 8 — Ghost cursor + window intelligence

**Correction 5 applies: this phase is part of the final product, not an optional flourish.** The CDP fallback (§5.8) is a contract, not an error path.

**8.1 `apps/desktop/src-tauri/src/browser/cursor.rs`** — NEW

```rust
pub fn move_cursor_to(x: i32, y: i32, steps: u16, step_delay_ms: u8) -> Result<(), String>
pub fn click_at(x: i32, y: i32) -> Result<(), String>
extern "system" { fn SendInput(n: u32, p: *mut INPUT, cb: u32) -> u32; }
```

**The four mandatory guards** (all must pass for the OS path; any failure → CDP fallback per §5.7):

| Guard | Fails when | Consequence |
|---|---|---|
| `foreground` | the Octavius Chromium HWND is not the foreground window | CDP fallback |
| `foregroundStable` | the foreground window changed between guard and dispatch | CDP fallback |
| `ownership` | `owner !== "agent"` | **hard refusal** — this is not a fallback case, the action must not run at all |
| `userInterrupt` | the user moved the mouse during the cursor animation | CDP fallback (no further OS cursor motion) |

`ownership` is the deliberate exception: if the human owns the browser, **no** input is dispatched by either path. `runtime.rs:332-347` already enforces this and it must not be weakened by the cursor work.

*Why:* §29/§139 — the agent's cursor movement must happen inside the real Chromium environment, not be simulated in React. *Interaction:* this is the difference between "a browser is open somewhere" and "I watched a ghost user work". *Why in Rust:* the worker runs under `env_clear()` (`runtime.rs:78`) and has no window handles.

**8.2 `apps/desktop/src-tauri/src/browser/runtime.rs`** — EDIT `windows_window`

Add `MonitorFromPoint`, `GetMonitorInfoW`, `EnumDisplayMonitors`, `GetCursorPos`, `ClientToScreen`, `ScreenToClient`, `GetForegroundWindow`, `GetDpiForWindow`, `AttachThreadInput`, `AllowSetForegroundWindow`.

*Why:* §136 remember position, §137 recover off-screen across monitor changes, §138 focus management. Today only six functions exist (`:630-645`) and `SetForegroundWindow` (`:701`) is Windows-restricted with no `AttachThreadInput` fallback, so "focus the browser" is unreliable.

**8.3 `apps/desktop/src-tauri/src/browser/window_state.rs`** — NEW

Per-session remembered bounds, clamped to the union of current monitors on every `set_bounds`. *Why:* §136/§137.

**8.4 `apps/desktop/src-tauri/src/lib.rs`** — EDIT

`octavius_browser_cursor_move`, `octavius_browser_window_get_bounds`, `octavius_browser_window_ensure_visible`. Register at `:5706-5724`.

**8.5 Worker — `perception/index.mjs` + `actions/act.mjs`**

`perceive` returns viewport-relative bounds; `act` reports the absolute screen point it used. The Rust side converts CSS px → screen px using the Chromium window's client rect. `BrowserActionResult` carries `cursor: "os" | "cdp-fallback"` and `cursorFallbackReason`.

**Edge case — device pixel ratio:** `DOM.getBoxModel` returns **CSS px**; `SendInput` wants **physical px**. Must multiply by the window DPI via `GetDpiForWindow`. Without it every click lands wrong on a 150% display. This is the single easiest thing to get wrong in this phase, so it gets a dedicated test with a non-1 DPI assumption rather than an implicit 100% scale.

**8.6 Tests**

- `cursor.rs` guard tests — refuses when not foreground; refuses when `owner !== "agent"` (and asserts **no** CDP fallback in that case); falls back when `foregroundStable` fails; aborts on user mouse movement. Pure logic, fully testable without a real cursor.
- `cursor-dpi.test.mjs` / Rust unit — CSS px → physical px conversion at 100%, 150%, 200%.
- `act.test.mjs` (extended) — asserts `cursor: "os"` on the happy path and `cursor: "cdp-fallback"` + a named reason when a guard is forced to fail.

---

### PHASE 9 — Extractor graduation (L3 that isn't Pexels)
**9.1 `apps/desktop/src-tauri/src/html_dom.rs`** — EXTEND

`dom_extract` (`:495-628`) currently understands only `title`, `description`, `headings`/`h1`/`h2`/`h3`. Add a **field-descriptor grammar**: `og:title`, `meta[name=...]`, `jsonld:<path>`, `css:<selector>::attr(name)`, `attr:<selector>::<attr>`. *Why:* §52 structured extraction on arbitrary pages, not just Pexels. *What it does:* keeps the module dependency-free and deterministic. *Note:* `html_dom.rs` has **zero tests today** — covered only indirectly via `research.rs:254`. Add a `mod tests` block.

**9.2 `apps/desktop/src-tauri/src/research.rs`** — EDIT

`capture_page_source` (`:142-185`) burns `tab.create` → `page.reload` → `page.source` → `tab.close` per URL. After Phase 1 it can reuse a **pooled tab** and skip the mandatory `page.reload` (`:152`), which exists only because `tab.create` never waited for ready. Keep `validate_schema` (`:107`), the `MAX_*` budgets (`:29-37`) and the `missing`/`partial` honesty contract (`:120-135`) **untouched** — that contract is §50 working correctly. **Do not add actuation:** `research-extraction-contract.test.ts:15-31` asserts `research.rs` contains no `Input.dispatch`, `Page.navigate`, `.click(`, or `document.querySelector`, and that guarantee is worth more than the convenience.

**9.3 `apps/desktop/src-tauri/src/media_search.rs`** — GRADUATE

`pexels_browser_search` (`:443-542`) is a hand-rolled Pexels extractor that opens up to 6 pages sequentially, one tab at a time, 4 round-trips each (~24 total). Its logic — `extract_video_page_urls`, `extract_video_file`, license constants (`:524-530`) — becomes `perception/extractors/pexels.mjs` in the worker, reachable through the generic L3 path. `media_search.rs` keeps `clean_query` (`:76`) and the API path (`:549`). *Why:* §161 — provider integrations are accelerators, not the foundation. And it stops `media_search.rs` from being the only place that knows how to read a media page.

**9.4 Worker `perception/extractors/`** — NEW

`index.mjs` (registry + dispatch), `generic.mjs` (OpenGraph / JSON-LD / microdata), `media.mjs` (`<video>`/`<source>`/`<audio>`/`<img>` signals → media entities), `pexels.mjs`, `search.mjs` (generic SERP card detection). Each declares `{ pageTypes: [...], minConfidence, extract(model) }`. *Why:* §23 semantic entities, §46 deterministic, §52 bounded. *What it does:* makes L3 a real extractor registry instead of a hardcoded Pexels path.

**9.5 Tests** — `extractors.test.mjs` per extractor; `html_dom.rs` unit tests for the new descriptors.

**9.6 `services/browser-agent-runtime/src/session/research.mjs`** — NEW *(correction 9, §0.F)*

The deterministic half of the research loop. Steps 1–8 and 10 of §0.F, **excluding step 9** (ranking), which is Agent X's:

```js
export function createResearchSession({ budget, ledger })
// generateIntent(request) → deterministic slots, no LLM
// admitSource(url)      → ledger.sources_inspected += 1, budget gate, distinct-domain check
// observeSource(tabId)  → browser_perceive L2/L3, merge entities
// dedupe(candidates)    → fingerprint on (title, creator, duration, resolution)
// diminishingReturns(n) → true when the last n sources added no new entities
// report()              → { sourcesInspected, pagesPerceived, queriesIssued, coverage }
```

It **never ranks and never chooses what to show** — it emits candidates with evidence and the honest source count, and Agent X decides. The module contains no model call; 10.3's assertion covers `session/**` alongside `perception/**`. *Interaction:* the agent sees the same data the window shows, so the chat answer and the UI can never disagree about coverage.

### PHASE 10 — Acceptance lock

**10.1 `services/browser-agent-runtime/test/e2e-perception.test.mjs`** — NEW, gated

A local fixture site (`test/fixtures/site/`) with: a search page, a results grid of 20 cards, a login form, a CAPTCHA frame, a JS-driven infinite scroll, a React-style component that replaces its own DOM node every 2s, a `<select>`, a checkbox, a radio group, a slider, a date picker, a drag-reorder list, a drag-drop upload zone, and a download link. Then:

- perceive L2 → assert page type, element count within budget, refs stable across two perceives, diff empty.
- scroll -> perceive again -> assert **added only**, no storm. (The diff is always on rather than gated behind a level; see Correction 10.)
- click a ref → assert the CDP sequence and that the cursor point was inside the element's box.
- click after the React re-render → assert `STALE_NODE_RECOVERED` and correct target.
- login → assert `authentication.state === "required"` and that **no credential value appears anywhere in the serialized model**.
- CAPTCHA → assert `captcha_required`.
- **full §5.5 surface sweep** → exercise `doubleClick`, `hover`, `select`, `check`, `radio`, `setSlider`, `setDate`, `drag`, `upload`, `keyboard` against the fixture, each with its `pageStateId` and each asserting its postcondition.
- **stale boundary** → re-issue a mutating action with a deliberately wrong `pageStateId` for **each** of the 11 ref-taking tools and assert `STALE_PAGE`.

Run under `OCTAVIUS_TEST_LIVE_BROWSER=1`, mirroring the existing gate at `runtime.rs:817`.

**10.2 Extend `runtime.rs:811-858 live_owned_chromium_smoke`** — add a real navigate → perceive → click → verify → import chain instead of the current navigate/observe/tab.list.

**10.3 `apps/editor-ui/tests/browser-perception-contract.test.ts`** — NEW

Source-level invariants that must never regress:

- `perception/*.mjs` imports no LLM client, no `fetch`, no network module. (§46, §160)
- `actions/*.mjs` contains no `.click()` and no `Runtime.evaluate` actuation. (rule 9, currently violated)
- **No `makra` string, import, or path exists anywhere in the repo** — not in the worker, not in Rust, not in `runtime-resources/`. (§0.D.4 — this is a deleted-subsystem regression guard)
- **No external Browser-Use dependency**: `services/browser-agent-runtime/package.json` `dependencies` stays `{}`, and no source file imports a `browser-use`/`browseruse` module. (§0.D.2)
- **No second browser**: exactly one Chromium launch path (`runtime.rs:214`), exactly one `--user-data-dir`. (§0.D.3)
- `observe.mjs` no longer calls `setAttribute`. (D3)
- `Target.attachToTarget` **is** called. (D1)
- `Accessibility.getFullAXTree` **is** called. (rung 1, finally)
- No `Page.captureScreenshot`, no `base64`, anywhere in the browser path. (§14, already true — lock it)
- No `browser_eval` / `browser_execute_script` / `browser_run_code`. (already asserted at `browser-agent-contract.test.ts:35-57` — keep)
- **The word `content-addressed` does not appear in any source comment.** (§0.C — the terminology lock must survive into the code)
- **All 11 ref-taking tools carry a required `pageStateId`.** (§0.B.2)
- No `Ctrl+W`/`Ctrl+T`/`Ctrl+N`/`Ctrl+Shift+N`/`Ctrl+Shift+T`/`Ctrl+L`/`F5` chord is dispatchable. (§5.6)
- `actions/*.mjs` contains no filesystem path resolution — upload paths arrive pre-validated from Rust. (§5.5)
- `session/research.mjs` contains no model call and no ranking: it emits candidates with `verified` evidence and an honest `sourcesInspected` count, never a "best match". (§0.F, §0.D.4)
- The research ledger's `sources_inspected` is a runtime counter, never a model- or prompt-supplied number. (§5.8)

**10.4 `apps/editor-ui/tests/agent-x-acceptance.test.ts`** — NEW

The §166 flow end to end with a mocked native bridge: request → open → perceive → search → perceive results → entities → present candidates → "the second one" resolves → open → perceive → download → verify → import → place on V2 → verify placement. Asserts the **reported stage matches the actual stage** (§118, §132, §133 — no fabricated coverage).

**10.5 `system_INFO/agent-x-implementation-plan/06-browser-media-orchestration.md`** — EDIT

It is marked "settled (no rewrite)" at `:81` and lists "browser-agent-runtime rewrite" as a locked non-goal (`00-overview.md:119-121`). This plan supersedes that for the runtime's **internals** only — the owned-Chromium invariant, the Agent-X-is-the-only-reasoner invariant, and the local-no-API-key invariant all survive unchanged. Update the status honestly, and fix the truncated budget sentence at `:96` that ends mid-clause.

---

## Part 7 — Edge cases, explicitly
| Case | Handling | Where |
|---|---|---|
| AX tree > 2000 nodes | hard stop; `budget.axScanned` reports the truth | `ax.mjs` |
| Budget truncation | `budget.truncated: true` + `droppedElements` — never silently drop | `page-model.mjs` |
| Element inside an iframe | `frameId` carried on every element; ≤4 frames; never recurse unboundedly | §57 |
| Cross-origin iframe contents | not in the AX tree; detected as a `WEBAREA` and reported as low-confidence rather than guessed | §56 |
| Canvas / visual-only control | no AX node → absent from `interactive`, surfaced as low confidence → agent asks for takeover rather than hallucinating coordinates | §56 |
| React replaces the node between perceive and act | `backendNodeId` dead → fingerprint re-acquisition → `STALE_NODE_RECOVERED` | §5.2 |
| Page reloads in the background | `Page.frameNavigated` → pageState bump → all refs die | §20 |
| User reloads / goes back | `back`/`forward`/`reload` now bump pageState (today they don't) | D2 |
| Human types mid-action | trusted-input probe flips `owner` to `user`; the in-flight action completes but the **next** one is refused by `runtime.rs:332` | existing, preserved |
| Infinite scroll never settles | `settle()` bounded by `timeoutMs`, returns `settled:false` visibly | `settle.mjs` |
| Page polls forever | network-idle counter has a decay window | `settle.mjs` |
| Download never completes | `downloads.mjs` state machine + bounded poll; `DOWNLOAD_FAILED` with the reason, not a retry loop | §68 |
| Worker hangs | Rust-side `recv_timeout` → `BROWSER_WORKER_TIMEOUT`, mutex released | D9 |
| Worker gets malformed input | responds with an error frame instead of silently dropping (today Rust blocks forever) | D7 |
| CDP target crashes | `Inspector.targetCrashed` → tab marked dead → `TAB_CRASHED`; agent may re-create it | Phase 1 |
| Screenshot-less site that needs vision | escalation ends in an honest takeover request, never a fabricated click | §54 |
| Prompt injection in page text | every model-visible field is under `trust: "untrusted-web-content"`; the perception layer **cannot emit instructions** by construction | §100/§101 |
| Credential field | `CredentialClass` enum; `name` reduced to a category; `value` never emitted; **every** actuation path refuses — including OTP/MFA/CVV, which today's `adapter.mjs:209` does not | §102 |
| Downloaded file is not the asset | `verify.mjs` requires a real download event **and** a file on disk through `path_policy.rs` | §36, §90 |
| High-DPI display | CSS px → physical px via `GetDpiForWindow` before `SendInput`; dedicated 100/150/200% test | §8.5 |
| Off-screen after monitor change | `window_state.rs` clamps to the monitor union on every `set_bounds` | §137 |
| `SetForegroundWindow` denied | `AttachThreadInput` + `AllowSetForegroundWindow` fallback | §8.2 |
| **Ghost cursor: not foreground** | CDP fallback at the same coordinates; `cursor: "cdp-fallback"` | §5.7 |
| **Ghost cursor: user grabs mouse mid-animation** | abort the OS path, CDP fallback, no further cursor motion | §5.7 |
| **Ghost cursor: `owner === "user"`** | **hard refusal — no OS path *and* no CDP path.** `runtime.rs:332` must not be weakened | §5.7, §8.1 |
| **Checkbox did not flip after click** | `VERIFY_FAILED` — never reported as success | §3.5, §90 |
| **Radio group ends with two checked** | `VERIFY_FAILED` | §3.5 |
| **Native `<select>` popup is intercepted by an overlay** | fallback to `Runtime.callFunctionOn` on the resolved node; if that also fails → `ELEMENT_NOT_OBSCURED` | §3.5 |
| **Drag target leaves the viewport mid-drag** | abort with `DRAG_TARGET_LOST`; never release outside the box | `drag.mjs` |
| **Upload path outside the controlled root** | `UPLOAD_PATH_REJECTED` in Rust before the worker ever sees it; the worker resolves no paths at all | §0.8, §5.5 |
| **Chord aimed at browser chrome** (`Ctrl+W`, `Ctrl+T`, `Ctrl+L`, `F5`, …) | `CHORD_DENIED_BROWSER_CHROME` with the reason; never dispatched | §5.6 |
| **Keyboard shortcut on a page that swallows it** | the page's own handler runs; `verify.mjs` checks the observable effect, so a swallowed shortcut reports unsatisfied rather than assumed | §3.4 |
| User closes the window mid-task | explicit pause of the browser portion + run-state transition; never a silent orphan | §143 |
| Duplicate media across sites | fingerprint on `(title, duration, resolution, creator)` → merge into one candidate with multiple sources | §71 |

---

## Part 8 — Test strategy

| Layer | Mechanism | Count target | Gate |
|---|---|---|---|
| Worker units | `node:test`, zero deps, fixture-driven | ~120 | `pnpm --dir services/browser-agent-runtime test` |
| Worker orchestration | fake-CDP harness | ~40 | same |
| Worker E2E | local fixture site + real Chromium, `OCTAVIUS_TEST_LIVE_BROWSER=1` | ~10 | manual + CI opt-in |
| Rust units | `#[cfg(test)]` | ~60 new | `cargo test` |
| Rust↔worker parity | both sides' dispatch tags parsed and compared | 2 | `pnpm test` |
| TS contract | source-level invariants + behavioural | ~40 new | `pnpm --dir apps/editor-ui test` |
| Acceptance | §166 flow, mocked bridge | ~15 | `pnpm test` |

**Baselines to preserve:** Rust **246 passed / 0 failed / 1 ignored**; editor-ui **2135 total / 2118 pass / 4 pre-existing failures** (`frontend-conventions`, `native-preview-contract`, `native-transport-contract`, `transport-entrypoint-parity-contract` — all unrelated; do not fix them here).

**New tests required by the corrected plan:** `chord_policy.rs` + `upload_policy.rs` (0.10); `act-chords.test.mjs`, `drag.test.mjs`, `upload-policy.test.mjs` (3.8); `browser-chord-contract.test.ts`, `browser-upload-policy-contract.test.ts`, table-driven `pageStateId`-required coverage across all 11 tools (6.11); cursor guard + DPI tests (8.6); and the §5.5 full-surface sweep in the E2E fixture (10.1). Totals above are the **floor**; the corrected surface adds roughly **+55** worker tests and **+22** TS tests.

---

## Part 9 — What this costs and what it risks

**Risk 1 — Phase 1 is the hard part and it is unglamorous.** Multi-target CDP with flattened sessions is fiddly (autoAttach races, detach handling, target-type filtering). Everything good is gated behind it. *Mitigation:* Phase 1 gets its own multitab regression test (1.10) before Phase 2 starts.

**Risk 2 — The worker is 546 lines with no tests and we are multiplying it ~8×.** *Mitigation:* Phase 0 is non-negotiable, and each new module is written test-first. **Scope-cutting is no longer offered** — corrections 1, 4 and 5 lock all eleven phases into one implementation (§0.A). If the schedule must flex, the schedule flexes; the tests and the full action surface do not.

**Risk 3 — Making `pageStateId` required on all 11 tools will break models that currently omit it.** This is intended (it's the D2 fix), but it will surface as a wave of `STALE_PAGE` returns on first run. *Mitigation:* the tool descriptions state the rule; the error message is a directive ("perceive again — the page changed"); and §5.2 tier-2 recovery hides most of it. Widening the rule from 2 tools to 11 multiplies the blast radius but does not change the mechanism.

**Risk 4 — Token cost could rise before it falls.** L2 is richer than today's flat 160-element list. It falls because of (a) intent filtering, (b) `relevantText` only at L1/L3, (c) always-on diffs. Phase 6.4 is what delivers that; measure it in the acceptance test rather than assuming.

**Risk 5 — `SendInput` moves a real cursor on the user's machine.** *Mitigation:* the four guards in 8.1 are non-negotiable and unit-tested, and per §5.7 the CDP fallback is automatic and per-action rather than a whole-feature failure. The one case that is **not** a fallback is `owner === "user"`, which is a hard refusal on both paths. Only §74's visual flourish is ever lost; the perception and action guarantees are unaffected.

**Risk 6 — `browser_upload` is new attack surface.** It is the only tool that reads the local filesystem and hands the file to a remote site. *Mitigation:* separate `upload_policy.rs` (0.8) with its own extension list, size cap, and error codes; `approval: true`; Rust validates before the worker sees the path; and the worker contains no filesystem resolution at all (asserted in 10.3).

**Not in scope, deliberately:** a second autonomous agent (§87 — hard-locked), screenshot fallback (§14 — hard-locked, and the contract test asserts `captureScreenshot` never appears), provider APIs as a foundation (§161), and any change to `chromium.rs`'s owned-browser invariant (§4, §106 — already correct and test-locked).
## Part 10 — Resolved decisions

Both questions previously raised at the end of this document are **closed**. Recorded here so the reasoning is not lost.

### 10.1 Phasing — RESOLVED: implement end to end

The original question was whether 0–5 (perception engine) should be a standalone milestone, separate from 6–7 (Agent X + human workspace), with 8 (ghost cursor) and 9 (extractors) independent.

**Decision:** implement the **complete** system, Phases 0–10, as one implementation. Phases are retained as an internal ordering and TDD mechanism because the dependency structure requires it (Phase 2 cannot run on a single-target socket; Phase 6 cannot ship before Phase 5's typed boundary exists). They are **not** product milestones and there is no "stop after perception" state.

*Rationale accepted:* the plan's own architecture already connects every piece end to end, so splitting would produce a partially-wired system that no user can exercise.

### 10.2 Full action surface — RESOLVED: land it all in this implementation

The original question was whether to land the perception plus the existing 23 tools first and defer the §6 gap-fillers.

**Decision:** land the **complete** required interaction surface now — `click`, `doubleClick`, `type`, `keyboard` (single key + chords), `scroll`, `hover`, `select`, `checkbox`, `radio`, `slider`, `date picker`, `drag`, `upload`, `tabs`, `navigation`, `download`. These are not a separate project.

*Accepted cost:* the regression surface in one change is large. *Mitigation adopted in its place of scope-cutting:* per-phase gates (§0.F), Phase 0's test harness as a hard precondition, and a table-driven test asserting the universal `pageStateId` boundary across all 11 ref-taking tools (6.11). **Scope flexes on schedule; the tests and the full action surface do not** (§0.A, Risk 2).

### 10.3 Net effect of the nine corrections on the file-by-file plan

| Correction | Files added | Files edited | Files deleted | Contract additions |
|---|---|---|---|---|
| 1. End to end | — | Part 6 preamble, Phase 0 header | — | §0.A, §0.F |
| 2. Universal `pageStateId` | — | `protocol.rs`, `adapter.mjs` `#checkRef`, `runtime.rs::request`, `browser-tools.ts`, `agent-tasks.ts`, tests | — | §0.B.2, §5.2, 11-tool test |
| 3. Terminology | — | Part 4 architecture box, §5.1 heading + body | — | §0.C, 10.3 terminology assertion |
| 4. Full action surface | `chord_policy.rs`, `upload_policy.rs`, `actions/drag.mjs`, 4 worker test files | `browser-tools.ts` (+11 tools), `capability-map.ts`, `tool-catalog.ts`, `tool-profiles.ts`, `act.mjs`, `forms.mjs`, `protocol.rs`, `index.mjs` | — | §5.5, §5.6, 3.2 per-action table, 3.5 per-control table |
| 5. Ghost cursor + CDP fallback | — | `runtime.rs` `windows_window`, `act.mjs`, `lib.rs` | — | §5.7, 8.1 guard table, 4 new Part 7 rows |
| 6. Makra removed; L4 is Agent X reasoning | — | this document only | — | §0.D.4 |
| 7. `BrowserUsePiAdapter` named accurately | — | Part 2 diagram, `adapter.mjs:1-9` header | — | §0.D.2 |
| 8. Real browser surface guaranteed | — | Part 2 diagram, Phase 7, Phase 10.3 | — | §0.D.3, 4 prohibition tests |
| 9. Bounded multi-source research depth | `browser/research_budget.rs` | `browser-tools.ts` `browser_perceive` result, `use-agent-chat.ts` projection | — | §0.F, §5.8, §6.10b |

**Net across all nine:** 4 new Rust/worker modules, 11 new tools (23 → 34), 2 new security policies, 1 new terminology lock, one universal invariant (`pageStateId` on every ref-taking mutating action) replacing a two-tool convention, and 3 architecture corrections that prevent an implementer building a system that no longer exists (Makra), a system that was never installed (external Browser-Use), or a screenshot/fake-DOM browser instead of real Chromium.

---

**Related locked documents — do not duplicate their content, cite it:**

| Document | Owns |
|---|---|
| `system_INFO/agent-x-implementation-plan/09-acceptance-suite.md` | T1–T12 definitions, no Playwright |
| `system_INFO/agent-x-implementation-plan/10-file-by-file-build-order.md` | F1–F28 ordered code tasks |
| `system_INFO/AGENT_X_BROWSER_IMPLEMENTATION_PLAN_TRD.MD:343` | the locked observation ladder — AX tree as rung 1, which this plan implements |

Note: those `system_INFO` docs are historical and still mention Makra and "Browser Use Pi" in places. **This document supersedes them on all three points** (§0.D.2, §0.D.4, and the ladder in §0.D.4). They were not rewritten in place because they are the historical record; where they conflict with §0.D, §0.D wins.

---

*Implementation target: Phases 0–10, end to end, per §0.A.*
