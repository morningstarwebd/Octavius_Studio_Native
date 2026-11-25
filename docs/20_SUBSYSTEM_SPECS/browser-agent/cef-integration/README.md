# Octavius Studio — CEF Browser Integration

Companion to `docs/20_SUBSYSTEM_SPECS/browser-agent/browser-architecture-contract.md`. That file remains the
**frozen product contract** (the twelve invariants it states are unchanged).
This file records the **engine swap**: the same twelve invariants, same
Agent X behaviour, same User/Agent takeover, same downloads, same media
pipeline *semantics* — underneath, the engine moves from the ad-hoc embedded
WebView2 host to an embedded Chromium browser provided by CEF.

This is Phase 0 of the CEF migration: the contract is frozen, the swap seam
is a fixed C ABI, and every remaining phase preserves the behaviour pinned
by the architecture contract and its tests.

## 1. What is being replaced — and what is NOT

### Replaced
- The embedded-browser *engine* and its Win32 child-window wiring
  (`apps/desktop/src-tauri/src/browser/host.rs`, around the live WebView2
  path) is re-hosted on CEF.
- The browser chrome *semantics* stay the same, but rendering them moves from
  the React/WebView2 shell to CEF's **Chrome runtime** (full Chrome-style UI:
  tab strip, address bar, navigation, context menus, permission prompts), per
  the plan's hard rule that React must not grow into a second browser.

### NOT replaced (behaviour unchanged)
- The Agent X contract: `agent_browser_request` remains the single funnel.
  The internal flows (`octavius_web_search`, `octavius_media_search`,
  `octavius_research_extract`), authorize tokens, ownership gate, cursor
  policy, scroll/key validation, and download ledger in
  `apps/desktop/src-tauri/src/browser/runtime.rs` are untouched.
- PageModel v2 / perception / `collect.rs` / `act.rs` / `perception/**`
  (they drive CDP).
- Downloads → validation → one SHA-256 → registration → timeline pipeline.
- The React **editor** UI. React still renders agent status, result cards,
  ownership indicator, download progress — never cookies/navigation/auth.

## 2. The seam: a fixed C ABI

`native/cef-host/include/octavius_cef.h` is the only boundary between Rust
and CEF. It mirrors the existing `BrowserHost` primitives (`ensure`,
`create_tab`, `switch_tab`, `close_tab`, `list_tabs`, `set_region`,
`set_visible`, `navigate`, `session_info`, `downloads_snapshot`, `cdp`,
`enable_domains`, `take_events`, `runtime_version`) and adds:

- `octavius_cef_execute_process()` — must be called at the top of `main`
  before any Tauri/Rust init. Returns `>= 0` for a CEF subprocess (exit
  immediately) and `-1` for the main process.
- `octavius_cef_initialize(parent_hwnd, profile_dir, subprocess_path)`
- `octavius_cef_shutdown()`

CEF's WebView2-compatible CDP is what makes this a drop-in: WebView2 exposed
`CallDevToolsProtocolMethod`, CEF exposes `CefBrowserHost::ExecuteDevToolsMethod`
/ `SendDevToolsMessage`. The perception layer does NOT change.

## 3. Threading model (settled after Phase-1 verification)

- CEF runs with `multi_threaded_message_loop = true`: CEF owns its browser UI
  thread; Tauri keeps its own main loop. (The `external_message_pump` path
  crashed at `CefInitialize` in this environment and is NOT used.)
- Every call touching a `CefBrowser` is marshalled onto CEF's UI thread by
  `PostToUiAndWait`. State reads (`session_info`, `downloads_snapshot`,
  `take_events`) are mutex-protected and safe from any thread.

## 4. Engine properties carried over from the invariants

| # | Invariant | CEF mechanism |
|---|---|---|
| 1 | One Octavius browser | single `CefBrowser`, single `HostState::tabs` |
| 2 | One session/profile | `root_cache_path` fixed to `Octavius/browser/profiles/default` (persistent across restart) |
| 3 | One tab registry | `HostState::tabs`, Chrome runtime renders the tab strip |
| 4 | No second browser | `octavius-cef-host.exe` launches Chromium child processes only |
| 5 | No standalone window | `CefWindowInfo::SetAsChild(parent, bounds)` → `WS_CHILD` |
| 7 | Agent drives same browser | CDP via `ExecuteDevToolsMethod` |
| 8/9 | User/Agent ownership | `session.take_control`/`resume`/`pause` are Rust-side state, browser object unchanged |
| auth | User logs in; session persists | authentication stays in the real profile; host never invents credentials |
| downloads | One pipeline, validated | `CefDownloadHandler` records; media pipeline validates |

## 5. Phasing (from the plan, contracted)

1. **Phase 1 — standalone Chrome-runtime POC**: verified — a native CEF app
   builds, launches Chromium multi-process, and renders (`cefsimple`).
2. **Phase 2 — embed CEF into the Tauri window**: `native/cef-host` builds;
   `octavius-cef-host.exe` initialises CEF, creates the browser as a child
   HWND with the Chrome runtime, and stays alive; `HostClient` wires
   lifespan/load/display/download/permission/request handlers.
3. **Phase 3** — persistent profile across restart. **4** — handlers
   (download/permission/request/lifecycle). **5** — Rust transport
   (`BrowserService`) calling the C ABI instead of the embedded WebView2
   transport. **6** — User/Agent takeover/resume. **7** — auth flows.
   **8** — downloads→media pipeline. **9** — result representation.
   **10** — golden E2E. **11** — packaging (CEF binary distribution +
   resources + sandbox bootstrap).

## 6. Sandbox status

The host is built with `USE_SANDBOX=OFF` and runs as an ordinary executable
with `settings.no_sandbox = true`. OS-level renderer sandboxing is deferred to
Phase 11 packaging (it requires CEF's bootstrap-DLL launch pattern). Web
security (TLS, origin isolation) is not weakened.

## 7. Open items to verify in the follow-up phases

- Tab operations are Chrome-runtime-owned; `create_tab`/`switch_tab`/
  `close_tab`/`list_tabs` must be reconciled with the Chrome tab strip
  (Phase 5 maps them onto `OnChromeCommand`-style commands).
- The CDP channel must satisfy `collect.rs`/`act.rs` (PageModel v2) byte-for-byte.
- Geometry DPI contract (`browser/region.rs`) applies to the CEF child HWND
  (`set_region`).
