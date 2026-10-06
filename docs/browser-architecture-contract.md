# Octavius Browser — Architecture Contract

Authoritative. Derived from `Improvement of  browser capabilities for agent x.md`.

The webpage is **native WebView2 (Edge engine)** in a Win32 `WS_CHILD` window
(`browser/host.rs`). React renders only the host shell. There is no React
webpage, no iframe, and no second browser.

---

## 1. Product invariants

These are not aspirational. Each one is enforced by a test named in brackets.

Status column is honest: **live** = a test enforces it today,
**pending** = the checklist phase that will add it.

| # | Invariant | Enforced by | Status |
|---|---|---|---|
| 1 | **ONE OCTAVIUS BROWSER** — one `BrowserHost`, one WebView2 environment | `agent_browser_commands_never_touch_the_worker` | live |
| 2 | **ONE BROWSER SESSION** — one profile dir, one `session_generation` | `host` profile tests | live |
| 3 | **ONE TAB REGISTRY** — one `Vec<Tab>` on the host | `host` tab tests | live |
| 4 | **NO SECOND BROWSER** — no external Chromium, ever | `agent_browser_commands_never_touch_the_worker` | live (phase 1 tightens) |
| 5 | **NO STANDALONE BROWSER WINDOW** — no taskbar entry | `host.rs` `create_child` (WS_CHILD only) | live |
| 6 | **USER CAN BROWSE WITHOUT AGENT** — manual open path | `browser-product-contract.test.ts` | pending (phase 2) |
| 7 | **AGENT CAN CONTROL SAME BROWSER** | `agent-x-embedded-routing.test.ts` | live |
| 8 | **USER CAN TAKE CONTROL** | `the_lockout_covers_keyboard_scroll_navigation_and_download` | live |
| 9 | **AGENT CAN RESUME SAME SESSION** | `agent-x-resume.test.ts` | live |
| 10 | **BROWSER SURVIVES AGENT STOP** | `browser-lifetime.test.ts` | pending (phase 3) |
| 11 | **RESEARCH DOES NOT OWN BROWSER** | `lib.rs` guard over research modules | live |
| 12 | **MEDIA RESEARCH DOES NOT CREATE BROWSER** | same guard, `media_search.rs` included | live |

## 2. The chrome rule

> The browser chrome is only an integration shell around the browser engine.
> **It must never grow into a second browser implementation.**

WebView2 is a browser *engine*, not a browser *product*. It exposes no tab
model, no address bar, no history UI, no download shelf and no permission UI.
Octavius therefore **must** supply those, and that is not a violation of the
rule above. What the rule forbids is re-implementing browser **semantics** in
React: cookies, cache, networking, navigation engine, authentication, download
engine, permissions, storage, lifecycle.

## 3. Layer ownership

### 3.1 Native substrate (WebView2 / Chromium) owns

```
rendering · JavaScript · CSS · networking · TLS · cookies · cache · storage
profile · authentication/session · media playback · page lifecycle
browser security primitives · JavaScript execution
```

### 3.2 Octavius browser host owns (only what WebView2 does not provide)

```
tab registry (1 HWND + 1 controller = 1 tab)
tab strip · address bar · nav chrome · window presentation · visibility
history presentation · ownership · user/agent handoff · browser events
download integration · permission integration · Octavius browser commands
```

### 3.3 Agent X owns

```
intent · planning · research decisions · source selection · candidate evaluation
when to intervene · when to stop · what media to acquire · what to import
what to place
```

Agent X does **not** own: WebView2 init, cookies, profile, tab rendering,
browser state, browser lifetime.

### 3.4 Research owns

```
query generation · DuckDuckGo research · source discovery · candidate extraction
candidate ranking · coverage · research budget
```

### 3.5 Media pipeline owns

```
candidate · acquisition · validation · hashing · registration · import
timeline placement
```

## 4. Lifetime independence

```
BrowserHost lifetime ≠ React component lifetime
BrowserHost lifetime ≠ Agent X lifetime
BrowserHost lifetime ≠ ResearchTask lifetime
```

The native session survives: agent stopped · browser UI closed · browser UI
reopened · React rerender · agent disconnected · research completed.

Explicit close **hides**. Only an explicit destroy tears down the profile.

> **Status:** host lifetime already survives a React remount. It does **not**
> yet survive React's `!running → return null` path, whose hook cleanup issues a
> native hide. Phase 3 and Phase 4 close that.

## 5. Ownership model

```
Owner::None    browser exists, nobody is currently driving it
Owner::Agent   the agent has authority to act
Owner::User    the human holds it; agent commands are refused
Owner::Paused  agent input stopped; not a takeover
```

Invariant: `Owner::User` (or `Paused`) ⇒ every command in
`OWNERSHIP_LOCKOUT_ACTIONS` is refused for that tab.

> **Status:** `Owner::None` does not exist yet. Today "nobody took control"
> and "the agent may act" are the same state (`Agent` is the default when the
> map has no entry), which is why `browser_research_expand` cannot tell an idle
> tab from a driven one. Phase 7 adds it.

Ownership must be promoted from a **real, tested human signal** — never from
one arbitrary browser event. A lone scroll must not steal the tab from the agent.

> **Status:** the ownership *gate* is live. The transition *into* `Owner::User`
> is only reachable today through an explicit `session.take_control`, because
> the embedded path lost the trusted-input detection the legacy runtime had.
> Phase 7 restores it. Until then the panel can under-report the human, which
> is the dangerous direction.

## 6. Evidence discipline (research/media)

Metadata is **not** download evidence.

A `direct_media_url` may only come from a media resource the browser actually
observed on the source page. Never from: the page URL, a poster, an
`og:image`, a JSON-LD `contentUrl`, or a guessed extension.

A candidate with no title and no preview is not presentable.

## 7. Anti-goals

```
no browser engine built from scratch
no React browser / iframe browser
no second Chromium process
no provider-specific browser      (no PexelsBrowserHost)
no research-specific browser      (no ResearchBrowserHost)
no second media pipeline
no second timeline pipeline
```

## 8. Where the rules live in code

| Rule | File |
|---|---|
| One host, no second browser | `apps/desktop/src-tauri/src/lib.rs` (`agent_browser_commands_never_touch_the_worker`) |
| Geometry contract | `apps/desktop/src-tauri/src/browser/region.rs` |
| Readiness machine | `apps/desktop/src-tauri/src/browser/host.rs` |
| CDP fair queue | `apps/desktop/src-tauri/src/browser/dispatch.rs` |
| Ownership gate | `apps/desktop/src-tauri/src/browser/runtime.rs` |
| Evidence rule | `apps/desktop/src-tauri/src/browser/research_candidates.rs` |
| Chrome shell | `apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx` |
| Geometry loop | `apps/editor-ui/src/features/browser-agent/embedded-surface.ts` |