# CEF browser foundation — integration status

Agent X path: `agent_browser_request` -> `BrowserRuntimeManager::request_embedded` ->
`EmbeddedTransport` -> `BrowserHost` -> `cef_host` -> `octavius_cef` C ABI -> CEF/Chromium.

## Verified live (OCTAVIUS_CEF_E2E=1 driver, real app, real CEF)

- CEF starts, Chrome-runtime Chromium renders inside the Octavius window at the planned bounds.
- Real child HWND reported through the ABI (`childHandle`, `active_child_handle`).
- CDP works: navigate, perceive, tab.create/list, take_control, resume, observe.
- Ownership lockout: agent input refused while the user holds the tab; resume returns it. Same browser throughout.
- Download via CEF DownloadHandler lands in `%APPDATA%\Octavius\browser-downloads`, recorded Completed.
- Popup policy setter (`same_browser` / `allow_window` / `deny`).
- **Real multi-tab (plan s28).** One `CefBrowser` child window per tab; `Agent Tab ID -> CEF browser id -> browser host -> per-browser DevTools observer`. Live acceptance (tabs A/B/C = example.com / duckduckgo / example.org): distinct child HWNDs per tab; each tab keeps its own URL/title; `tab.switch` changes the visible child; an agent navigate on B leaves A and C untouched; `tab.close` B destroys only B and A/C keep answering CDP; `take_control`/`resume` on A keeps the same A browser (same HWND); downloads record the originating `tabId`.

## Bugs found and fixed this pass (all pre-existing)

1. CDP never worked: the `CefRegistration` returned by `AddDevToolsMessageObserver` was discarded, which unregisters the observer. Every CDP call timed out. Now held in `g_devtools_registration`; message ids are auto-assigned on the UI thread.
2. Native crash: `BuildSessionInfo` re-locked a non-recursive mutex held by `navigate`/`create_tab`/`switch_tab`/`close_tab` (surfaced as "Rust cannot catch foreign exceptions"). `HostState::mutex` is now recursive.
3. `set_region` clamped every rectangle to 0x0 because the viewport was taken from the browser's own (initially empty) bounds. It now uses the Octavius window client rect.
4. A popup browser could overwrite the session browser in `OnAfterCreated`; now only the first browser is the session browser.

## Implemented, not yet verified live

| Item | State |
|---|---|
| Human-input monitor (`octavius_cef_human_seq`, keyboard handler + child-window subclass, agent suppression window) | Coded. Needs a real click/keypress to see `humanSeq` advance. |
| HTTP-basic auth: native CEF Views dialog (`GetAuthCredentials`, UI-thread dialog, `waiting_for_user` mirrors pending challenges) | Coded. Needs a basic-auth URL to show it. |
| `octavius://browser-download` events (started/progress/completed/failed) | Emitted from `download.request` path; not observed in React. |
| Packaging manifests (tauri.conf resources, build.rs staging, build-release.ps1) | Present; not installed/launched from a clean directory. |

## Multi-tab design notes

- `g_browsers` (by CEF browser id) + per-browser `AddDevToolsMessageObserver` registrations kept alive in `g_registrations`.
- CDP waiters are keyed by `(browser id, message id)`; CEF numbers messages per browser.
- `ApplyTabLayout` shows the active tab's child at the host bounds and hides the rest; `set_region`/`set_visible`/`switch`/`close` all go through it.
- Closing every tab leaves the host initialized; the next `ensure` creates a fresh first tab.
- `OnAddressChange` keeps each tab's URL current.

## Known gaps against the plan

1. The Chrome toolbar/tab strip (plan s55) is not shown: the browser is a `SetAsChild` windowed browser. Needs a visual check; may require the Views `CefBrowserView` path.
2. Human-input monitor, basic-auth dialog, React delivery of download events, persistence across restart, manual login/OAuth, and packaged install on a clean directory are not yet verified live.
3. A popup under `allow_window` is not yet a tab.
4. `quarantine_profile` moves `cache/` aside (CEF layout); fine, not equivalent to WebView2 `EBWebView`.