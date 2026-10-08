// Octavius Studio — CEF native browser host, C ABI.
//
// This is the boundary the Tauri/Rust `BrowserService` speaks to. It is
// deliberately a C ABI (not C++) so the Rust side links a stable, unmangled
// surface and never has to touch CEF's C++ headers or object lifetimes.
//
// Design rules (see docs/cef-browser-integration.md):
//   1. The caller owns the thread. CEF is driven by an EXTERNAL message pump:
//      `octavius_cef_pump_message()` must be called repeatedly on the thread
//      that created the host. The Tauri app runs this on its main/event loop.
//   2. Every op returns a heap-allocated JSON string (UTF-8) or NULL on
//      failure; the caller frees it with `octavius_cef_string_free`.
//   3. Browser commands are addressed by (session_id, tab_id) exactly like the
//      existing WebView2 `BrowserHost`, so the Rust transport contract does
//      not change when the engine swaps.
//
// The engine surface mirrors the primitives the existing Rust `BrowserHost`
// already exposes: ensure, create/switch/close/list tab, navigate, session
// info, downloads snapshot, plus a raw Chrome DevTools Protocol (CDP) channel
// (`cdp`) which is what `collect.rs` / `act.rs` / `perception/**` drive today.
// CEF forwards CDP over `CefBrowserHost::SendDevToolsMessage`, so the entire
// perception/actuation layer stays byte-for-byte the same.

#ifndef OCTAVIUS_CEF_H_
#define OCTAVIUS_CEF_H_

#include <stdint.h>

#if defined(_WIN32)
#define OCTAVIUS_CEF_EXPORT __declspec(dllexport)
#define OCTAVIUS_CEF_CALL __cdecl
#else
#define OCTAVIUS_CEF_EXPORT
#define OCTAVIUS_CEF_CALL
#endif

#ifdef __cplusplus
extern "C" {
#endif

// ---------------------------------------------------------------------------
// Subprocess entry point
// ---------------------------------------------------------------------------

// CEF runs its renderer/GPU/utility work in separate processes spawned from
// this same executable. The host application MUST call this at the very top of
// its entry point (before any Tauri/Rust initialisation):
//
//   int code = octavius_cef_execute_process();
//   if (code >= 0) return code;   // this process IS a CEF subprocess
//   // ... otherwise continue as the main application
//
// Returns -1 when the current process is the main (browser) process and normal
// startup should continue; otherwise the subprocess exit code.
OCTAVIUS_CEF_EXPORT int OCTAVIUS_CEF_CALL octavius_cef_execute_process(void);

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

// Initialise CEF once for the process. `parent_window` is the native handle
// (HWND) of the Octavius top-level window; the CEF browser is created as a
// child of it. `profile_dir` is the Octavius-owned Chromium profile (cookies,
// cache, localStorage, IndexedDB). `subprocess_path` is the path to the
// octavius-cef-host executable used for CEF's child processes.
//
// Returns 1 on success, 0 on failure. Must be called before any other function.
OCTAVIUS_CEF_EXPORT int OCTAVIUS_CEF_CALL octavius_cef_initialize(
    void* parent_window,
    const char* profile_dir,
    const char* subprocess_path);

// Pump CEF's message loop once. Call this from the host thread's message loop
// whenever `octavius_cef_do_message_loop_work` requests it. Returns 1 if work
// was performed.
OCTAVIUS_CEF_EXPORT int OCTAVIUS_CEF_CALL octavius_cef_do_message_loop_work(void);

// True while CEF wants the external pump to keep ticking.
OCTAVIUS_CEF_EXPORT int OCTAVIUS_CEF_CALL octavius_cef_do_message_loop_work_needed(void);

// Tear down every browser and shut CEF down. Blocks until child processes exit.
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_shutdown(void);

// ---------------------------------------------------------------------------
// Session / tabs
// ---------------------------------------------------------------------------

// Ensure a session exists and is placed over the parent window's client area.
// `profile_id` names the Octavius profile. Idempotent. Returns a JSON
// session-info object (see below) or NULL on failure (fail-closed).
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_ensure(void);
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_create_tab(const char* url);
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_switch_tab(const char* tab_id);
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_close_tab(const char* tab_id);
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_list_tabs(void);

// Place/show/hide the browser surface. Bounds are device pixels relative to
// the parent client area (matches the existing `region::PhysicalRect`).
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_set_region(
    int x, int y, int width, int height, double scale);
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_set_visible(int visible);

// Navigate the active tab, then return once the document has settled.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_navigate(const char* tab_id, const char* url);

// A compact, sequence-numbered view snapshot: tabs, active tab, URL, title,
// readiness. This is the `HostSessionInfo` the React panel renders from.

// Give the active browser's native surface keyboard focus (used by the
// 'focus the browser' chrome control). Returns a small JSON acknowledgement.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_focus(void);

OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_session_info(void);

// The native window handle (HWND) of the browser child, as a decimal string,
// without any CDP round trip. Empty string when no browser is live. Used by the
// cursor-probe path that needs a window to move the pointer over before it
// perceives.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_child_handle(void);

// ---------------------------------------------------------------------------
// Human/agent input attribution (Phase 7)
// ---------------------------------------------------------------------------

// Configure the native input watchdog that watches the browser child window for
// real human input (mouse/keyboard). It runs entirely inside the CEF host; the
// Rust side only reads the sequence below. `agent_window_ms` is how long after
// an agent action its own synthetic input is still attributed to the agent.
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_configure_input(int agent_window_ms);

// Tell the input watchdog that the agent is acting, so the synthetic input it
// produces (CDP or the OS queue) cannot be mistaken for a person's.
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_note_agent_action(void);

// A monotonic sequence that advances only on a genuine, deliberate human action
// (a click or key press outside an agent window). The Rust runtime compares
// this to its last-seen value to apply a takeover it has not honoured yet.
OCTAVIUS_CEF_EXPORT uint64_t OCTAVIUS_CEF_CALL octavius_cef_human_seq(void);

// ---------------------------------------------------------------------------
// Authentication prompts (Phase 7)
// ---------------------------------------------------------------------------

// Outstanding HTTP basic/digest auth challenges, waiting for the human. Rust
// reads this to know a login prompt is open (the native CEF Views dialog is
// shown by the host itself; this is the Rust-visible mirror for status).
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_auth_prompts(void);

// ---------------------------------------------------------------------------
// Popup policy (Phase 4/29)
// ---------------------------------------------------------------------------

// Set how new-window/popup requests are handled. `policy` is one of
// "same_browser" (default: open a tab in the one browser), "allow_window"
// (let CEF open a Chrome-style popup window), or "deny". Returns the applied
// policy as JSON.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_set_popup_policy(const char* policy);

// ---------------------------------------------------------------------------
// Chrome DevTools Protocol
// ---------------------------------------------------------------------------

// Send one CDP method and return its result synchronously (bounded wait).
// `method` is e.g. "Runtime.evaluate"; `params_json` is the CDP parameter
// object. Blocks the calling thread up to `timeout_ms`. Returns the CDP
// response as JSON, or NULL if the method errored / timed out.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_cdp(
    const char* tab_id, const char* method, const char* params_json, int timeout_ms);

// Subscribe to DevTools events (Page.*, Network.*, Runtime.*). Events are
// queued internally and drained by `octavius_cef_take_events`.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_enable_domains(const char* tab_id);

// Drain queued CDP events as a JSON array. Returns "[]" when empty.
OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_take_events(void);

// ---------------------------------------------------------------------------
// Downloads
// ---------------------------------------------------------------------------

OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_downloads_snapshot(void);

// ---------------------------------------------------------------------------
// Utility
// ---------------------------------------------------------------------------

OCTAVIUS_CEF_EXPORT char* OCTAVIUS_CEF_CALL octavius_cef_runtime_version(void);
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_string_free(char* value);

// Block on CEF's single-threaded message loop until the browser closes.
// The embedder (POC/Tauri) calls this on the main thread after initialize.
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_run_message_loop(void);

#ifdef __cplusplus
}
#endif

#endif  // OCTAVIUS_CEF_H_