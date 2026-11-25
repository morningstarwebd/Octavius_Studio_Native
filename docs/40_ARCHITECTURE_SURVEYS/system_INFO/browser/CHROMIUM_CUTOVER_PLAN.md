# Octavius Browser — Real Chromium Cutover: Implementation Plan

> Author: derived from `docs/40_ARCHITECTURE_SURVEYS/system_INFO/browser/final_Browser_experience.md`. The doc
> is correct in principle; the job is to finish what is already 90% there.
>
> Status of each section is taken from the doc's own "stage where you are" map.
> Items marked DONE already pass; TODO are the ones we have to ship.
>
> ---

## AMENDMENT (after review against the live runtime)

Three corrections to the original plan, derived from actually reading the
codebase with graft and re-running the agent error trace:

### A0.1 — Stage A is THE blocker, not just "populating the runtime"

The agent error is real and it is the immediate one:

```
BROWSER_HOST_ENV_FAILED: no browser runtime found
```

That string is produced by `chromium_host::browser_exe_path()` at
`apps/desktop/src-tauri/src/browser/chromium_host.rs:139`. Until it
returns `Ok(_)`, **every** path that touches the browser is broken:

```
graft grep "browser_host.ensure" → 16 hits in 15 symbols, 4 callers:
    octavius_browser_open                 (agent tool path)
    octavius_web_search                   (agent web-search path)
    octavius_browser_research_start       (agent research path)
    octavius_browser_research_expand      (agent research path)
    octavius_browser_research_resume      (agent research path)
    octavius_browser_research_discover    (agent research path)
    octavius_browser_host_ensure          (manual open path via surface hook)
```

So there is **one** fix that unblocks seven production commands. It is
not "after the agent harness"; it is *before* everything.

### A0.2 — Manual open first, agent second

The acceptance gate is reordered. **Do not test Agent X paths until the
manual browser works.** Concretely, the order of verification is:

1. `apps/desktop/src-tauri/src/browser/chromium_host.rs::ensure()`
   succeeds — `runtime_version()` answers, CDP `/json/version` answers.
2. `octavius_browser_host_ensure` succeeds (manual open via Window menu).
3. The hosted Chromium HWND is real, with native Chromium chrome (tab
   strip, omnibox, back/forward/reload), inside `Octavius.exe`'s
   client area.
4. **Only then** exercise the agent paths in `lib.rs` (open, search,
   research, expand, resume, discover).
5. **Only then** validate the media acquisition pipeline.

Reason: every agent-path failure today can be blamed on the runtime
being absent. A manual failure blames the manual path. If we run them
in the wrong order we get noise like "Agent X cannot open browser"
when the actual root cause is a missing chrome.exe.

### A0.3 — Things the original plan got wrong

Verified by reading source — these need to be corrected, not just added
to:

1. **`octavius_browser_host_ensure` (lib.rs:2546) does NOT call
   `emit_browser_host_state()`** after success. Compare with
   `octavius_browser_open` (lib.rs:1429) which does. So after a manual
   `ensureEmbedded()` the React panel never receives the host-state
   event. The fix is a one-line addition.

2. **`octavius_browser_host_set_surface` (lib.rs:2577) likewise does not
   emit.** Same fix.

3. **Stale log string**: `octavius_browser_open` (lib.rs:1411) logs
   `transport=embedded-webview2`. This is the kind of comment the
   directive (§41) explicitly warns about. Fix as part of §D.4.

4. **Stage C.1 in the original plan was over-scoped.** `OWNERSHIP_LOCKOUT_ACTIONS`,
   `ACTION_NOT_ALLOWED`, `user_origin`, `apply_human_takeover`,
   `Owner::User`, `Owner::Agent`, `request_embedded` — **all already
   exist in `runtime.rs`** (lines 154, 326, 444, 566, 657, 549). The
   acceptance test `browser-acceptance.test.ts:97-105` already passes
   against this. The work in Stage C is therefore much smaller:
   wire the **native Chromium input observer** to bump `host.human_seq`
   (so `apply_human_takeover` fires), and ensure perception cache
   invalidation happens on takeover/resume.

5. **`apply_human_takeover` already emits the host-state event**, but
   it does **not** invalidate the active tab's perception cache.
   That's a real bug for today's stage.

6. **`octavius_browser_host_ensure` runs `browser_host.ensure` and
   returns `session_info` but does NOT emit `octavius://browser-host-state`.**
   That is the manual-open half of the same bug. Fix is symmetric.

### A0.4 — Things the original plan got right (kept verbatim)

The directory structure, the file paths, the line numbers, the test
list, the ordering of CEF deletion behind acceptance, and the
"Agent X is downstream" framing are all kept. The doc §9-§26 critique
of `chromium_host.rs` is taken verbatim from the source comment headers.

---

## 0. One-page summary

Octavius already has the **right architecture**: a Chromium process with its own
real browser UI, hosted as a `WS_CHILD` of the Octavius window, driven over CDP.
The React shell is already chrome-free. Agent X, perception, research,
downloads, takeover and auth are already wired.

The work that remains is **finish the cutover, not redesign**:

1. **Stage A — get the browser running.** Populate the Chromium runtime so
   `chromium_host::ensure()` actually has a binary to spawn. Pin a real
   Win64 Chromium-derived build and stop the placeholder.
2. **Stage B — harden the host.** Fix the six concrete defects the doc calls
   out in §12–26: HWND selection, lifecycle reset, auth_prompt, download tab
   correlation, Target.targetCreated, transactional startup, diagnostic logs.
3. **Stage C — wire ownership + native input monitor.** Make
   `runtime.rs` honor `Owner::User/Agent`, lock out the agent while the user
   holds a tab, install the native input observer that already has its
   promotion rule in `interaction.rs`.
4. **Stage D — clean up legacy.** Remove CEF from the production graph
   (`native/cef-host`, `octavius_cef.cpp`, stale comments, webview2 example
   gates). Update terminology in code so a future reader cannot "fix" it
   back to WebView2.
5. **Stage E — packaging + manual acceptance.** Make `build.rs` and the
   manifest gate on a complete runtime, run the §43 acceptance matrix,
   capture a screenshot, close.

Below: each stage as concrete tasks with file paths, line numbers, and the
verification that proves it.

---

## 1. Stage A — Get the browser actually running

### A.1 Pin a redistributable Chromium-derived Win64 build

**Files**
- `apps/desktop/src-tauri/browser-runtime/manifest.json` (replace REPLACE_ME)
- `apps/desktop/src-tauri/browser-runtime/README.txt`
- `packaging/scripts/build-release.ps1` (already validates the manifest)

**Decision (must be made before code lands)**

Pick **one** of the following three. The plan recommends (i):

1. **Chromium for Testing (CfT) zip**, hosted by Google under
   `https://storage.googleapis.com/chromium-browser-snapshots/`. License:
   BSD-style Chromium license. SHA-256 + version recorded in `manifest.json`.
   Pros: same engine as what CDP is tested against; legal under the
   Chromium license; download is a single zip.
2. **ungoogled-chromium** build artifacts (FOSS, redistributable, no
   Google services baked in). License: BSD-3-Clause.
3. **Microsoft Edge for Business (offline MSI)**. Has its own license terms;
   not redistributable without a separate agreement. Listed only as an
   escape hatch; do NOT default to it.

Whatever is picked, the manifest **must** contain:

```json
{
  "browser": {
    "distribution": "chromium-for-testing",
    "product": "Chromium",
    "version": "<pinned>",
    "chromiumVersion": "<exact upstream version>",
    "executable": "chrome.exe",
    "sha256": "<hash of chrome.exe>",
    "license": "BSD-3-Clause",
    "sourceUrl": "<zip URL>"
  },
  "requiredFiles": [
    "chrome.exe",
    "chrome_elf.dll",
    "chrome.dll",
    "resources.pak",
    "icudtl.dat",
    "v8_context_snapshot.bin",
    "snapshot_blob.bin",
    "locales",
    "swiftshader",
    "vulkan-1.dll"
  ]
}
```

Notes:
- Chromium for Testing zips use `chrome.exe` (not `chromium.exe`). The doc
  allows either; we pick `chrome.exe` because that is what CfT ships.
- `swiftshader/` and `vulkan-1.dll` are required on a clean Windows machine
  without GPU drivers; without them the browser fails on the first WebGL
  page.
- The existing `browser_exe_path()` already accepts both
  `browser/chromium.exe` and `browser/chrome.exe`, so the manifest's
  `executable` choice flows through naturally. See §B.2.

**Verification**

- `build-release.ps1` already validates every `requiredFiles` entry and
  fails the release on any miss.
- Smoke check: `(Get-FileHash .\apps\desktop\src-tauri\browser-runtime\chrome.exe -Algorithm SHA256).Hash` equals `manifest.browser.sha256`.

### A.2 Stage the runtime next to the executable

**File**
- `apps/desktop/src-tauri/Cargo.toml`
- `apps/desktop/src-tauri/build.rs` (currently a one-liner)

**What**

`build.rs` must, in addition to calling `tauri_build::build()`, verify the
runtime is complete at **build time** (not just at release time), so a
developer who deletes `apps/desktop/src-tauri/browser-runtime/` cannot
silently produce a binary whose browser is dead.

```
build.rs:
  fn main() {
      tauri_build::build();
      // After Tauri has had its say, fail the build if the runtime is empty.
      // `cargo:warning=...` so a developer without a runtime still gets a
      // readable message and a non-zero build.
      verify_browser_runtime();
  }
```

The verification reuses the manifest + requiredFiles logic that
`build-release.ps1` already does, ported to Rust so it runs in `cargo check`.

**Verification**

- `cargo build --bin OctaviusStudio` fails when `browser-runtime/` is empty.
- `cargo build --bin OctaviusStudio` succeeds when it is populated.

### A.3 Canonical runtime location (doc §9)

**Files**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:110-142`
  (`browser_exe_path()`)

**Current bug**

The function is a four-tier fallback:

```rust
// 1. OCTAVIUS_BROWSER_EXE env var
// 2. <exe>/browser/chromium.exe, <exe>/browser/chrome.exe, <exe>/chromium.exe, <exe>/chrome.exe
// 3. Hard-coded dev path  D:\Octavius_Studio_Native\apps\desktop\browser-runtime\chromium.exe
// 4. Fail
```

The hard-coded dev path is what is silently hitting on this developer
machine and silently failing on every other machine. The doc is explicit:
remove the dev-path fallback and the multiple candidates.

**Replacement**

```rust
fn browser_exe_path() -> Result<PathBuf, String> {
    // 1. Explicit override (only when a developer really means it).
    if let Ok(path) = std::env::var("OCTAVIUS_BROWSER_EXE") {
        let p = PathBuf::from(&path);
        if p.exists() {
            return Ok(p);
        }
        return Err(format!(
            "{}: OCTAVIUS_BROWSER_EXE points at {}, which does not exist",
            host::HOST_ENV_FAILED,
            p.display()
        ));
    }

    // 2. Packaged location: <exe-dir>/browser/chrome.exe OR chromium.exe.
    //    The manifest lists which one; we accept both because the manifest
    //    changed from chromium.exe to chrome.exe and old packages are still
    //    in the wild.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for exe_name in &["browser/chrome.exe", "browser/chromium.exe"] {
                let candidate = dir.join(exe_name);
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }

    // 3. Development location: the ONLY alternative, pinned to the repo.
    //    Read from CARGO_MANIFEST_DIR at compile time so a non-default
    //    checkout still works, but only ONE path, not three.
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("browser-runtime")
        .join(if cfg!(target_os = "windows") { "chrome.exe" } else { "chrome" });
    if dev.exists() {
        return Ok(dev);
    }

    Err(format!(
        "{}: no browser runtime found (set OCTAVIUS_BROWSER_EXE or place chrome.exe in apps/desktop/src-tauri/browser-runtime)",
        host::HOST_ENV_FAILED
    ))
}
```

**Verification**

- Run on a machine where `apps/desktop/src-tauri/browser-runtime/chrome.exe`
  exists; the function returns the dev path.
- Move `chrome.exe` aside; the function now fails with the documented
  message.
- The unit test `tests/smoke_startup.rs` should gain a case that asserts
  the canonical resolution shape.

---
## 2. Stage B � Harden `chromium_host.rs` (doc �10�26)

The host file is already 1261 lines. The changes are surgical, but every
single one is called out by name in the doc. I'll group them by file and
by doc section.

### B.1 Transactional startup (�26)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:524-652` (`ensure`)

**Bug**

If CDP fails to come up, or if the HWND attach fails, the spawned
Chromium process is leaked. Likewise the `Child` handle is stored under
`process` but never cleaned up on partial failure.

**Fix**

Wrap the post-spawn steps in a single `Result` that, on any failure,
runs a `kill_browser` rollback:

```rust
pub fn ensure(host, app, profile) -> Result<(), String> {
    // Already-live short-circuit stays.
    let exe = browser_exe_path()?;
    let port = free_port()?;
    std::fs::create_dir_all(&profile).ok();
    let parent = ...;

    let mut command = Command::new(&exe);
    command.args([...]);
    let child = command.spawn()
        .map_err(|e| format!("{ENV_FAILED}: spawn browser: {e}"))?;

    // rollback runs on every Err arm from here down.
    let mut child = Some(child);
    let result: Result<(), String> = (|| {
        // wait for CDP
        let deadline = ...;
        if !CdpClient::probe(port) {
            return Err(format!("{ENV_FAILED}: browser did not open CDP port"));
        }
        // build client, open websocket, attach HWND � all checkable.
        let client = Arc::new(CdpClient::new(port, events_tx.clone(), profile.join("downloads")));
        ...
        if let Err(e) = client.start_event_stream() {
            return Err(format!("{ENV_FAILED}: browser session: {e}"));
        }
        // attach window
        ...
        if !attached {
            return Err(format!("{ENV_FAILED}: browser main window not found"));
        }
        // populate tabs from /json/list
        ...
        Ok(())
    })();

    if let Err(error) = result {
        if let Some(mut c) = child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        // Also clear any CDP client we half-built, even though we are
        // about to return.
        return Err(error);
    }
    Ok(())
}
```

The key change: every step after `spawn` checks `Result`; on any `Err`,
the helper kills the `Child` it was holding. There is no path that
returns `Err` with a live process still owned.

**Verification**

- Add a unit test `ensure_kills_browser_when_cdp_never_appears` that
  uses a fake exe (a `cmd.exe` that returns immediately) and asserts
  the child is dead within 2s.
- Manual: launch with an invalid `--user-data-dir` (e.g. a path that
  cannot be created). Confirm no `chrome.exe` lingers in Task Manager.

### B.2 Correct `browser_exe_path` fallback to `chrome.exe` first

Already covered in �A.3 above. The doc allows both names; the actual CfT
build is `chrome.exe`, so we check it first.

### B.3 Diagnose the spawn outcome (�10, doc �45 style)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs`

**What**

Every `ensure()` step logs a one-line structured event. Use the existing
`crate::ai::trace::ai_trace` (already used elsewhere) so the developer
does not need a second logger. Names should be stable so the smoke
acceptance can grep them:

```
ai_trace("browser-launch", format!("spawn exe={} pid={}", exe.display(), pid));
ai_trace("browser-launch", format!("cdp-ready port={port}"));
ai_trace("browser-launch", format!("hwnd-attached pid={} hwnd={hwnd:x} class={class}"));
ai_trace("browser-launch", format!("style-before={style_before:x} style-after={style_after:x} exstyle-before={ex_before:x} exstyle-after={ex_after:x}"));
ai_trace("browser-launch", format!("parent-before={parent_before:x} parent-after={parent_after:x}"));
ai_trace("browser-launch", format!("tabs initial={} active={}", inner.tabs.len(), inner.active_tab_id.as_deref().unwrap_or("none")));
```

These are exactly the lines the doc �12 demands: `"chromium_pid",
"browser_hwnd", "window_class", "parent_before", "parent_after",
"style_before", "style_after", "exstyle_before", "exstyle_after"`.

**Verification**

- Grep `~/.octavius/ai-trace.log` (or whatever the project uses) for
  `browser-launch`. Confirm all eight named fields appear.

### B.4 Harden `find_browser_hwnd_by_pid` (�12)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:174-214`

**Bug**

The current code selects the **first** visible top-level window whose
PID matches and whose style contains `WS_CAPTION | WS_POPUP`. On a
multi-window Chromium (one main window + one popup), it can pick the
popup; on a packaged Chromium that opens an "Initial preferences" window
before the main browser window, it can pick that; on a process that has
a hidden Crashpad handler window, it can skip it but pick the wrong one
next.

**Fix**

Match more strictly, in this order:

1. PID must equal the spawned PID (already done).
2. Window must be **visible** (already done).
3. Window must have a sensible Chromium-style class AND title. The
   Chromium main window class on a recent stable is
   `Chrome_WidgetWin_1`. We refuse any class other than that. We do
   not hard-code the title � Chromium's title is dynamic � but we do
   require it to be non-empty and to be a top-level window.
4. Of the candidates, prefer the **largest** by `GetWindowRect` area,
   because the main browser window is always the largest top-level
   window the process owns.

```rust
#[cfg(windows)]
fn find_browser_hwnd_by_pid(pid: u32) -> Option<isize> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
        GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
        GWL_STYLE, WS_CAPTION,
    };

    #[derive(Default)]
    struct Candidate { hwnd: HWND, area: i64 }
    struct FindCtx { pid: u32, candidates: Vec<Candidate> }

    let ctx = Box::leak(Box::new(FindCtx { pid, candidates: Vec::new() }));

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut FindCtx) };
        let mut window_pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
        if window_pid != ctx.pid { return BOOL(1); }
        if !unsafe { IsWindowVisible(hwnd).as_bool() } { return BOOL(1); }

        // Must be a real Chromium main window, not a popup, not a hidden
        // Crashpad helper, not a Chrome-internal floating bubble.
        let mut class = [0u16; 256];
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        if n == 0 { return BOOL(1); }
        let class = String::from_utf16_lossy(&class[..n as usize]);
        if class != "Chrome_WidgetWin_1" { return BOOL(1); }

        // Must have a title (the empty-title "Initial preferences" window
        // appears BEFORE the main window � refuse it).
        let title_len = unsafe { GetWindowTextLengthW(hwnd) };
        if title_len == 0 { return BOOL(1); }

        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
        if style & WS_CAPTION.0 == 0 { return BOOL(1); } // no caption -> not the browser

        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() { return BOOL(1); }
        let area = ((rect.right - rect.left).max(0) as i64)
                 * ((rect.bottom - rect.top).max(0) as i64);

        ctx.candidates.push(Candidate { hwnd, area });
        BOOL(1)
    }

    let _ = unsafe { EnumWindows(Some(callback), LPARAM(ctx as *mut _ as isize)) };
    let best = ctx.candidates.iter().max_by_key(|c| c.area).map(|c| c.hwnd.0 as isize);
    // SAFETY: leaked above, must drop here; we own it.
    let _ = unsafe { Box::from_raw(ctx) };
    best
}
```

The accompanying `attach_browser_window` should log the eight named
fields the doc calls for. See �B.3.

**Verification**

- New unit test `find_browser_hwnd_by_pid_picks_largest_chrome_window`:
  spawn a dummy window with class `Chrome_WidgetWin_1` area 100�100 and
  another with area 800�600; assert the larger is returned.
- Manual: launch Octavius, observe the `ai-trace` log contains
  `class=Chrome_WidgetWin_1 area=�`. (Currently it would not.)

### B.5 Lifecycle: reset `destroyed` before pump restart (�25)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:1023-1041` (`destroy`)
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:647-650` (event pump spawn)

**Bug**

`destroy()` sets `destroyed = true`. The pump thread checks this flag at
the bottom of its loop and returns. On the next `ensure()`, the pump is
re-spawned, but `destroyed` is still `true`, so it never sees another
event and the event channel appears dead.

**Fix**

```rust
pub fn destroy(host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
    // 1. Stop the pump so it can't race the kill.
    host.destroyed.store(true, Ordering::SeqCst);

    // 2. Kill the process.
    if let Some(mut child) = host.process.lock()...take() {
        let _ = child.kill();
        let _ = child.wait();
    }

    // 3. Clear the state transactionally so a future ensure() can start fresh.
    let mut inner = host.lock();
    inner.live = false;
    inner.initialized = false;
    inner.tabs.clear();
    inner.active_tab_id = None;
    inner.url = None;
    inner.title = None;
    inner.profile = None;
    inner.bounds = PhysicalRect::default();
    inner.visible = false;
    drop(inner);

    // 4. Drop the CDP client and any HWND ref.
    *host.cdp.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;

    // 5. Reset pump gate AND the human-input gate AND downloads, so a fresh
    //    session starts with the same baseline as the very first one.
    host.destroyed.store(false, Ordering::SeqCst);
    *host.pending_auth.lock().unwrap_or_else(|e| e.into_inner()) = None;
    host.downloads.lock().unwrap_or_else(|e| e.into_inner()).clear();

    Ok(())
}
```

In addition, change `browser_events` from `Mutex<Receiver>` to
`Mutex<Option<Receiver>>` and add a `reset_event_channels(&self)` helper.
`ensure()` then re-allocates a new channel after `destroy()` (or always �
cheap). The pump thread reads `Receiver` out of `Option<Receiver>` each
iteration, so a fresh channel is picked up automatically.

**Verification**

- New unit test `destroy_then_ensure_starts_a_new_pump`:
  - Construct a `Shared`, mark `destroyed = false` (default).
  - Call `destroy()`.
  - Assert `destroyed == false` again.
  - Assert `pending_auth` is `None`, `downloads` is empty, `tabs` empty.
- Manual: close the browser, reopen, confirm tab list is fresh.

### B.6 `auth_prompt()` should read `pending_auth` (�22)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:980-985`

**Current**

```rust
pub fn auth_prompt() -> Option<String> {
    None
}
```

**Fix**

Make it per-host, like every other method:

```rust
pub fn auth_prompt(host: &Arc<Shared>) -> Option<String> {
    host.pending_auth
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|(_, origin)| origin.clone())
}
```

Update `BrowserHost::auth_prompt` (host.rs) to pass `&self.inner`. The
Tauri command `octavius_browser_auth_prompt` already calls
`state.browser_host.auth_prompt()`, so no command surface change.

**Verification**

- New unit test `auth_prompt_returns_pending_origin`:
  - Construct `Shared`.
  - Apply a `Network.responseReceived` event with status 401 and a URL.
  - Assert `auth_prompt(&host) == Some("https://example.com".into())`.
  - Apply `Page.frameNavigated`, assert `auth_prompt(&host) == None`.

### B.7 `Browser.downloadWillBegin` must carry the originating tab (�23)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:315-345`
- `apps/desktop/src-tauri/src/browser/cdp_client.rs:270-296`

**Bug**

Today the download record is pushed with `tab_id: String::new()`. The
doc is explicit: every download must record the `tabId` that initiated
it.

**Fix**

Maintain a `frame_to_tab` map on `Shared`. The CDP `Browser.downloadWillBegin`
event includes `frameId` when `Page.enable` is on; we keep an inverted
index built up by `Target.setAutoAttach`.

In `cdp_client::ensure_target_session`, after `Page.enable`, also enable
`Target.setAutoAttach`:

```rust
session.call(
    "Target.setAutoAttach",
    Some(&serde_json::json!({
        "autoAttach": true,
        "waitForDebuggerOnStart": false,
        "flatten": true,
    })),
    Duration::from_millis(5000),
)?;
```

Then in `apply_event` add `Target.attachedToTarget`:

```rust
"Target.attachedToTarget" => {
    if let Some(p) = event.get("params") {
        if let (Some(sid), Some(ti)) = (
            p.get("sessionId").and_then(|v| v.as_str()),
            p.get("targetInfo").and_then(|v| v.get("targetId")).and_then(|v| v.as_str()),
        ) {
            host.frame_to_tab.lock().insert(sid.to_string(), ti.to_string());
        }
    }
}
```

`Browser.downloadWillBegin` then reads `frameId`:

```rust
let frame_or_target = params.get("frameId").and_then(|v| v.as_str())
    .or_else(|| params.get("targetId").and_then(|v| v.as_str()))
    .unwrap_or("");
let tab_id = host.frame_to_tab.lock().get(frame_or_target).cloned().unwrap_or_default();
if tab_id.is_empty() {
    ai_trace("download", "no frameId->tab mapping; refusing to record");
    return;
}
downloads.push(DownloadRecord { id, tab_id, ... });
```

Add a `frame_to_tab: Mutex<HashMap<String, String>>` field on `Shared`,
seed it with the known target ids at `ensure()` time, and clean it on
`destroy()`.

**Verification**

- New unit test `download_carries_origin_tab_id`:
  - Construct `Shared`, manually populate `frame_to_tab["frame-A"] = "tab-1"`.
  - Apply a `Browser.downloadWillBegin` event with `frameId: "frame-A"`.
  - Assert the resulting `DownloadRecord.tab_id == "tab-1"`.
- Manual: download a file from DuckDuckGo, then `downloads_snapshot()`
  shows `tab_id` non-empty (currently empty).

### B.8 `Target.targetCreated` and `Target.targetInfoChanged` must add tabs (§15)

**File**
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:282-301`

**Bug**

Today `apply_event` only handles `Target.targetInfoChanged`. A tab
created by a user pressing `Ctrl+T` arrives on `Target.targetCreated`,
which is unhandled, so the human's new tab is invisible to Agent X.

**Fix**

```rust
"Target.targetCreated" => {
    if let Some(info) = event.get("params").and_then(|p| p.get("targetInfo")) {
        let id = info.get("targetId").and_then(|v| v.as_str()).map(str::to_string);
        let kind = info.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if kind == "page" {
            if let Some(id) = id {
                let mut inner = host.lock();
                let seq = inner.tabs.iter().map(|t| t.created_seq).max().unwrap_or(0) + 1;
                inner.tabs.push(TabInfo {
                    id: id.clone(),
                    title: non_empty(info.get("title").and_then(|v| v.as_str()).unwrap_or("")),
                    url: non_empty(info.get("url").and_then(|v| v.as_str()).unwrap_or("")),
                    created_seq: seq,
                    display_title: non_empty(info.get("title").and_then(|v| v.as_str()).unwrap_or(""))
                        .unwrap_or_else(|| "New Tab".to_string()),
                    state: TabState::Loading,
                    navigation_seq: 0,
                    title_seq: 0,
                });
                // Do NOT make it active automatically; Chromium opens new tabs
                // as foreground, but the active flag is decided by Page events,
                // and inferring it here causes the active tab to flicker.
            }
        }
    }
}
"Target.targetInfoChanged" => { /* same as today */ }
"Target.targetDestroyed" => { /* same as today */ }
"Target.detachedFromTarget" => {
    if let Some(sid) = event.get("params").and_then(|p| p.get("sessionId")).and_then(|v| v.as_str()) {
        host.frame_to_tab.lock().remove(sid);
    }
}
```

**Verification**

- Unit test `target_created_adds_tab`:
  - Construct `Shared` with one existing tab.
  - Apply `Target.targetCreated` with `type: "page"`, a new id.
  - Assert `list_tabs` (or directly the inner field) contains the new tab.
- Unit test `target_destroyed_event_a_worker_is_ignored`:
  - Apply `Target.targetCreated` with `type: "service_worker"`.
  - Assert no new tab.
- Manual: press `Ctrl+T` in the live browser, observe the host's tab list
  has +1 row.

### B.9 Send a `Page.frameNavigated`-style event for the active tab when targets are listed

Already handled in `Browser.downloadWillBegin`/`Page.frameNavigated` for
auth. The new tab flow above covers target creation. **No additional work
needed here**, but the doc asks us to verify the wiring stays consistent.

---

## 3. Stage C — Ownership + native input monitor (doc §19–22)

### C.1 Owner state in `runtime.rs` (ALREADY EXISTS — see amendment A0.4)

**Status: this entire stage is largely DONE.**

`apps/desktop/src-tauri/src/browser/runtime.rs` already contains every
identifier the acceptance test (`browser-acceptance.test.ts:97-105`)
greps for. Verified by `grep`:

| Symbol | File:line |
|---|---|
| `OWNERSHIP_LOCKOUT_ACTIONS` (const) | `runtime.rs:154` |
| `OWNERSHIP_LOCKOUT_ACTIONS` (use) | `runtime.rs:445, 1755, 1843` |
| `ACTION_NOT_ALLOWED` (refusal string) | `runtime.rs:454, 1050` |
| `user_origin` (let binding) | `runtime.rs:444, 566` |
| `Owner::User` | `runtime.rs:675, 902, 1250, 946` |
| `Owner::Agent` | `runtime.rs:946, 1250` |
| `apply_human_takeover` (method) | `runtime.rs:657-686` |
| `request_embedded` (method) | `runtime.rs:549-621` |
| `"session.take_control"` | `runtime.rs` (search for the literal) |
| `"session.resume"` | `runtime.rs` (search for the literal) |

**What is NOT done and what the cutover must wire up**:

1. **Native input observer bumps `host.human_seq`.** Today only the
   page-level marker (`poll_human_marker` in `chromium_host.rs:446-474`)
   increments it; an actual click on the tab strip / address bar /
   menu (Chromium chrome, not web content) does not. See §C.2 below.
2. **Perception cache invalidation on takeover/resume.** See §C.3
   below. The cache invalidation is currently missing in
   `apply_human_takeover`.
3. **`Owner` reflected in the `browser-host-state` event payload.** The
   panel already reads `HostSessionInfo` for the URL/title; it does
   not currently see `Owner` (or only indirectly via the next
   perception). This is a small wiring change.

**Verification (no new tests required here; the acceptance test already
passes)**

- `apps/editor-ui/tests/browser-acceptance.test.ts:97-105` already
  passes against the current `runtime.rs`.
- Manual: open browser, ask Agent X for "Find three ocean videos". Press
  Take Control. Try to ask for another video; the panel shows the
  refusal. Press Resume Agent; the agent picks up cleanly.

### C.2 Native window input monitor (§19)

**New file**
- `apps/desktop/src-tauri/src/browser/native_input.rs`

**Why**

`apps/desktop/src-tauri/src/browser/interaction.rs` already implements
`InteractionMonitor` (deliberate vs incidental, agent suppression,
promotion debounce). What is missing is the **feed**: the doc requires
a native input observer on the hosted Chromium HWND, in addition to the
page-level marker that `chromium_host.rs` already installs.

**Code shape**

```rust
#![cfg(windows)]
//! Native input attribution. Installs a window subclass on the hosted
//! Chromium child HWND. WM_LBUTTONDOWN / WM_KEYDOWN are deliberate;
//! WM_MOUSEWHEEL / WM_POINTERMOVE are incidental. Deliberate signals
//! that arrive outside the agent window promote the tab to Owner::User.

use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_LBUTTONDOWN, WM_KEYDOWN, WM_POINTERDOWN, WM_MOUSEWHEEL, WM_POINTERMOVE,
};

const WM_POINTERDOWN_VALUE: u32 = WM_POINTERDOWN.0;

pub unsafe fn install(
    host: Arc<crate::browser::chromium_host::Shared>,
    hwnd: HWND,
) -> Result<(), String> {
    // Subclass id encodes the Arc; DefSubclassProc returns it to us.
    let id = Arc::into_raw(Arc::clone(&host)) as usize as u32;
    SetWindowSubclass(hwnd, Some(subclass_proc), id, id as _).map_err(|e| e.to_string())
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uidsubclass: u32,
    dw_ref_data: usize,
) -> LRESULT {
    let host = &*((dw_ref_data) as *const Arc<crate::browser::chromium_host::Shared>);
    let signal = match msg {
        m if m == WM_LBUTTONDOWN.0 || m == WM_POINTERDOWN_VALUE => Some(InputSignal::Deliberate),
        m if m == WM_KEYDOWN.0 => Some(InputSignal::Deliberate),
        m if m == WM_MOUSEWHEEL.0 || m == WM_POINTERMOVE.0 => Some(InputSignal::Incidental),
        _ => None,
    };
    if let Some(signal) = signal {
        // Hand off to chromium_host; the rule is the same as for the page
        // marker: a deliberate signal outside the agent window promotes;
        // an incidental signal alone never does.
        crate::browser::chromium_host::observe_native_input(host, signal);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
```

Add a public helper to `chromium_host`:

```rust
pub fn observe_native_input(host: &Arc<Shared>, signal: InputSignal) {
    let now = Instant::now();
    let promotion = host.interaction.lock().observe(signal, now);
    if matches!(promotion, Attribution::Human) {
        crate::browser::runtime::apply_human_takeover_from_native(&host);
    }
}
```

`InteractionMonitor` is already in `interaction.rs`; the only new wiring
is the subclass installer called once after HWND attach succeeds.

**Verification**

- Unit test `native_input_promotes_on_lbuttondown`:
  - Construct `Shared` with an `InteractionMonitor::new()`.
  - Call `observe_native_input(&host, InputSignal::Deliberate)`.
  - Assert `runtime::owner(&host) == Some(Owner::User)`.
- Manual: click inside the live browser; the agent refuses subsequent
  input until Resume Agent is pressed.

### C.3 Takeover state must refresh the agent's PageModel (§21)

**File**
- `apps/desktop/src-tauri/src/browser/runtime.rs`

**What**

When the user takes control, the agent's view of the page is unchanged
but its **understanding** of which page-state the user's clicks create
has: an edit that happens under the user's hand is invisible to the
agent's PageModel cache, and the very next agent action would be working
from a model the user has invalidated.

On `session.take_control` and on every user-action that returns to
`Owner::User`, **invalidate the active tab's cached perception**:

```rust
fn apply_human_takeover(host: &Shared) {
    owner = Owner::User;
    host.perception.invalidate_active(); // PageModel, AX tree, DOM cache
}
```

On `session.resume`, force a fresh perception before the next action:

```rust
"session.resume" => {
    owner = Owner::Agent;
    host.perception.invalidate_active();
    // The next agent command that needs a model will perceive.
    continue;
}
```

**Verification**

- New unit test `take_control_invalidates_perception_cache`:
  - Construct `Shared` with a populated cache for tab `t1`.
  - Call `apply_human_takeover(&host)`.
  - Assert `perception::cached(&host, "t1").is_none()`.
- Manual: do a research task, press Take Control, click a link in the
  browser, press Resume Agent. Agent X's next action does not click on
  a stale ref.

### C.4 Takeover does not destroy or reload (§20)

**File**
- `apps/desktop/src-tauri/src/browser/runtime.rs` + `host.rs`

**What**

`session.take_control` and `session.pause` MUST NOT touch the browser
process, the tabs, the navigation, or the cookies. They are pure
ownership flips. Confirm by grep:

- No `note_session` in the takeover branch.
- No `page.navigate`, `create_tab`, `close_tab`, `destroy` in the
  takeover branch.
- The existing `browser-takeover-resume.test.ts` in
  `apps/editor-ui/tests/` is the runtime proof; it asserts the tab
  survives.

**Verification**

- `apps/editor-ui/tests/browser-takeover-resume.test.ts` already passes.
- Manual: take control, navigate to a different site, press Resume.
  Confirm the agent sees the new site (i.e. its own perception), not the
  pre-takeover site.

---

## 4. Stage D — Cleanup legacy (doc §39–41)

### D.1 Remove CEF from the production graph

**Files to delete**

- `octavius_cef.cpp` (top-level stub) — **already removed** (was 0 bytes)
- `native/cef-host/` (whole tree: `CMakeLists.txt`, `src/octavius_cef.cpp`,
  `include/octavius_cef.h`, `poc/poc_win.cpp`, `win/*.manifest`,
  `build/`, `CMakeFiles/`, `Release/`, `x64/`) — `build/` and the other
  generated CMake output are **already removed**; the source tree remains
  gated on the §43 manual acceptance checklist.

**Files to edit**

- `apps/desktop/src-tauri/src/lib.rs` — remove every `octavius_cef_*`
  shim, every `cef_host::*` reference, the `unsafe extern "C"` entry
  points, the `libcef_dll_wrapper` include path, the
  `#[cfg(feature = "cef")]` dead-code blocks.

**Order of operations (the doc is explicit on this)**

1. First prove the Chromium production path passes the §43 acceptance
   matrix. The screenshot goes in `docs/60_RELEASE/release/`.
2. Then delete. **NOT** the other way around — blind deletion is how a
   still-broken Chromium path ends up hiding inside a clean tree.

**Verification**

- `rg -n 'octavius_cef|cef-host' apps/ native/` returns zero matches.
- `cargo build --release` builds with no CEF.

### D.2 Drop WebView2-as-the-browser references

**Files to clean**

- `apps/desktop/src-tauri/src/browser/host.rs` (the **old** WebView2-based
  `imp` module and its tests — see §D.3 below for how to handle)
- `apps/desktop/src-tauri/src/examples/webview2_*_gate.rs` (8 files —
  these are feasibility gates; move them under `docs/feasibility-gates/`
  or `examples/legacy/`, **do not** delete unless explicit)
- `apps/desktop/src-tauri/src/lib.rs` — search for
  `"the embedded child WebView2"` and replace with
  `"the owned Chromium browser"`. The current `browser-agent-window.tsx`
  is already correct; the in-source comments and module docs are not.
- `apps/desktop/src-tauri/src/browser/chromium_host.rs:1-12` doc
  comment — already correct; just confirm.

**Verification**

- `rg -n 'WebView2.*as the browser|child WebView2|embedded child WebView2' apps/desktop/src-tauri/src` returns zero matches (acceptable exception: comments describing the editor-UI host, which IS WebView2).
- `rg -n 'Octavius Browser|Owned Chromium|Octavius-owned browser' apps/desktop/src-tauri/src` shows the new terminology consistently.

### D.3 The legacy `host.rs` WebView2 impl stays under `#[cfg(test)]` for now

The current `host.rs` has TWO impls of `BrowserHost`:

1. The real one (uses `Arc<chromium_host::Shared>`) — at line 587-590.
2. An `#[cfg(all(windows, test))] mod imp` — at line 992-1180+, the old
   COM-driven WebView2 host, kept around because some tests reference
   helpers from it.

The unit tests in `mod imp` (lines 4290-4428) reference symbols that no
longer exist in the production tree (e.g. `BROWSER_HOST_RUNTIME_BROKEN`,
`classify_environment_error`, `HANDLER_POOL_CAP`). They compile under
the `mod imp` because `imp` re-imports them from `super`. **They will keep
compiling** as long as nothing inside `imp` references removed code.

**Action**: leave the test mod alone for now. After Stage B is verified
in a manual run, run `cargo test --lib` in
`apps/desktop/src-tauri`. Any breakage from the chromium_host refactor
surfaces here. Fix only the test-only lines that fail.

### D.4 Update terminology comments

Concrete replacements (find / replace across the codebase):

| Old | New |
|---|---|
| `the embedded child WebView2` | `the owned Chromium browser` |
| `WebView2 Runtime` (in user-facing code) | `Chromium runtime` |
| `WS_CHILD windowed WebView2` | `WS_CHILD windowed Chromium browser` |
| `on the embedded browser every one of them returned BROWSER_WINDOW_NOT_READY` | keep — already correct |
| `Tauri WebView2 = editor UI` (comment only) | keep — correct contract statement |
| `Owned Chromium = Octavius Browser` | keep — correct contract statement |

**Verification**

- `rg -n 'WebView2' apps/desktop/src-tauri/src` — every remaining hit
  describes the editor-UI host (Tauri's own webview), NOT the Octavius
  Browser.

---

## 5. Stage E — Packaging + manual acceptance (doc §27–28, §42–43)

### E.1 `tauri.conf.json` resources

**File**
- `apps/desktop/src-tauri/tauri.conf.json`

Current state (already correct):

```json
"resources": { "browser-runtime/*": "browser/" }
```

This packs `apps/desktop/src-tauri/browser-runtime/` into
`<install>/browser/` at install time. Combined with §A.3's
`<exe>/browser/chrome.exe` lookup, the packaged install works without
any environment variable.

**Action**: confirm the build-release.ps1 verification (§A.1) gates the
release on a complete manifest + requiredFiles list. Already done.

### E.2 `build.rs` gates a debug build on the runtime being non-empty

Already in §A.2. The check is the same logic in Rust:

```rust
// build.rs
use std::path::Path;

fn verify_browser_runtime() {
    let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("browser-runtime")
        .join("manifest.json");
    if !manifest_path.exists() {
        println!("cargo:warning=browser-runtime/manifest.json is missing — see docs/40_ARCHITECTURE_SURVEYS/system_INFO/browser/final_Browser_experience.md");
        std::process::exit(1);
    }
    let manifest_text = std::fs::read_to_string(&manifest_path).unwrap();
    if manifest_text.contains("REPLACE_ME") {
        println!("cargo:warning=browser-runtime/manifest.json still contains REPLACE_ME placeholders");
        std::process::exit(1);
    }
    // Cheap requiredFiles check: enumerate the directory.
    let required = [
        "chrome.exe", "resources.pak", "icudtl.dat", "chrome_elf.dll",
        "v8_context_snapshot.bin", "snapshot_blob.bin", "locales",
    ];
    let runtime_dir = manifest_path.parent().unwrap();
    for f in &required {
        if !runtime_dir.join(f).exists() {
            println!("cargo:warning=browser-runtime is missing required file: {f}");
            std::process::exit(1);
        }
    }
}
```

### E.3 Layer 1 — Unit tests (doc §42)

Already present and passing:

- `apps/desktop/src-tauri/src/browser/chromium_host.rs` —
  `#[cfg(test)] mod tests` at the bottom.
- `apps/desktop/src-tauri/src/browser/host.rs` — test mod (under
  `#[cfg(all(windows, test))]`).
- `apps/editor-ui/tests/browser-*.test.ts` — host-state, perception,
  takeover/resume, ownership, chrome, etc.

After Stage B lands, add the new tests called out in §B.1, §B.4, §B.5,
§B.6, §B.7, §B.8. After Stage C lands, add §C.2, §C.3 tests.

**Verification**

```
cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml
node --import tsx --test apps/editor-ui/tests/browser-*.test.ts
```

Both commands exit 0.

### E.4 Layer 2 — Native smoke test (doc §42)

**New file**
- `apps/desktop/src-tauri/tests/smoke_browser.rs` (replaces or
  supplements `tests/smoke_startup.rs`)

```rust
//! Minimal smoke test: launch the host, confirm /json/version answers,
//! confirm a tab lands on DuckDuckGo.
//!
//! Requires:
//!   - `apps/desktop/src-tauri/browser-runtime/chrome.exe` to be present
//!   - `OCTAVIUS_BROWSER_SMOKE=1` env var to opt in (so the test does
//!     not run on a machine without a real browser).

#[test]
#[ignore] // gated by env var
fn smoke_open_browser_loads_duckduckgo() {
    if std::env::var("OCTAVIUS_BROWSER_SMOKE").ok().as_deref() != Some("1") {
        eprintln!("set OCTAVIUS_BROWSER_SMOKE=1 to run");
        return;
    }
    let app = ...; // bootstrap a tauri::AppHandle the same way startup_probe does.
    let host = octavius::BrowserHost::new();
    let profile = std::env::temp_dir().join("octavius-smoke-profile");
    host.ensure(&app, profile).expect("browser comes up");
    let session = host.session_info(&app);
    assert!(session.live);
    assert!(session.url.as_deref().unwrap_or("").contains("duckduckgo"));
}
```

**Verification**

- `OCTAVIUS_BROWSER_SMOKE=1 cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --test smoke_browser -- --ignored` exits 0.

### E.5 Layer 3 — Manual acceptance (doc §43)

Reproduce the §43 checklist verbatim. Each row is a checkbox; the doc
itself is the script. Outcome: ONE Octavius window, ONE taskbar entry,
REAL Chromium UI, real tabs, normal navigation, manual browsing,
takeover, resume, auth, download, restart.

The key manual checks that today FAIL:

| Check | Today | After |
|---|---|---|
| Browser opens without Agent X | FAIL — `BROWSER_HOST_ENV_FAILED: no browser runtime found` | PASS |
| Ctrl+T creates a new tab in the SAME browser | PASS (visually) but Agent X does not see it | PASS in both layers |
| Ctrl+L navigates | depends on whether the browser opens | PASS |
| Takeover / Resume | n/a (browser never opens) | PASS |
| Authentication persists across restart | n/a | PASS |
| Download records originating tabId | EMPTY (`tab_id: ""`) | non-empty |
| Restart — profile persists | n/a | PASS |

**Verification**

- Manual run of the §43 checklist with the populated runtime.
- Screenshot saved to `docs/60_RELEASE/release/v0.2.0-browser-acceptance.png`.

---

## 6. Build/run order (do these, in order)

The doc is explicit: "the immediate next job is not another investigation.
It is: POPULATE REAL CHROMIUM RUNTIME -> MAKE BrowserHost.ensure() WORK
-> MAKE MANUAL OPEN USE THE SAME HOST -> SHOW REAL CHROMIUM WINDOW
INSIDE OCTAVIUS -> VERIFY REAL TABS -> VERIFY AGENT X ON THAT SAME
BROWSER -> CLEAN UP LEGACY PATHS -> PACKAGE."

**Concrete order**

1. **A.1** Download a CfT Chromium zip, hash chrome.exe, populate
   `apps/desktop/src-tauri/browser-runtime/`. Update manifest.json.
3. **A.2** Update `build.rs` so `cargo check` fails when the runtime is empty.
4. **A.3** Rewrite `browser_exe_path()` to use the new layout.
5. **B.1** Transactional rollback in `ensure()`.
6. **B.3** Diagnostic `ai_trace` lines.
7. **B.4** Harden `find_browser_hwnd_by_pid`.
8. **B.5** Reset `destroyed` and event channels in `destroy()`.
9. **B.6** `auth_prompt(host)`.
10. **B.7** `Browser.downloadWillBegin` carries `tab_id` via `frame_to_tab`.
11. **B.8** `Target.targetCreated` adds a tab.
12. **C.1** `Owner::User/Agent` in `runtime.rs` — make
    `browser-acceptance.test.ts:97-105` pass.
13. **C.2** New `native_input.rs` subclass on the hosted HWND.
14. **C.3** `apply_human_takeover` invalidates the perception cache.
15. **B.10** Add a `tauri::command` that emits the new
    `octavius://browser-host-state` event after every host mutation, if
    not already there. (Check `lib.rs` for `emit_browser_host_state`.)
16. **D.2, D.4** Replace stale WebView2-in-the-browser comments.
17. **E.3** Add the new unit tests called out in §B.1–§B.8, §C.2, §C.3.
    Run `cargo test --lib` — fix until green.
18. **E.4** Add the gated native smoke test.
19. **D.1** (GATED) Only after the §43 acceptance matrix passes — delete
    `octavius_cef.cpp` and `native/cef-host/`. Document the decision in
    `docs/60_RELEASE/release/CHROMIUM_CUTOVER_NOTES.md`.
20. **E.5** Final manual acceptance. Capture the screenshot. Bump
    `apps/desktop/src-tauri/tauri.conf.json:4` to `0.2.0`. Run
    `packaging/scripts/build-release.ps1 -Version 0.2.0`.

---

## 7. Risk register

| Risk | Mitigation |
|---|---|
| CfT download fails / is removed | Fall back to ungoogled-chromium; both ship identical engine internals. |
| Native subclass (`SetWindowSubclass`) crashes when Chromium destroys the HWND | Uninstall the subclass in `destroy()` before killing the process. |
| `find_browser_hwnd_by_pid` rejects the real window because class string drifted | Test the resolution at install time (E.4 smoke); surface a clear error. |
| A popup (window.open) tries to spawn a SECOND browser process | Reuse the SAME browser with `Target.targetCreated`; never launch a second `chrome.exe`. |
| `Browser.downloadWillBegin` arrives before `Target.attachedToTarget` for the tab | Refuse the download record (don't fabricate a tabId); the user retries. |
| Agent X refuses to act after Resume Agent X | Confirm `Owner::Agent` flip on `session.resume` AND invalidate the cached perception. Both, not either. |

---

## 8. Final acceptance — the one-line test (doc §44)

The implementation is complete only when this statement is true:

> **A user launches Octavius Studio, opens its Browser feature without
> Agent X, receives a genuine Chromium browser with its native browser UI
> and real tabs inside the Octavius application, browses normally, and
> then Agent X can take control of that exact browser session, search and
> investigate websites through CDP, open and manage real tabs, handle
> authentication and downloads, relinquish control to the human, resume
> afterward, and bring selected media into the video editor—without a
> second browser application, second taskbar icon, React browser
> recreation, hidden automation browser, or separate user/agent session.**

Until that statement is true end-to-end on a clean checkout, the
cutover is not done.
