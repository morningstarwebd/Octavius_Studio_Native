# Octavius Studio — Final Browser Integration / Merge Directive

## 0. DECISION — DO NOT CONTINUE THE CURRENT CEF CHROME-RUNTIME ARCHITECTURE

After reviewing the current source context and the observed runtime behavior, the final product requirement has a hard conflict with the current CEF design.

The current React browser shell explicitly renders its own tab strip and address bar, while the CEF browser backend lives separately underneath it. The current project tree contains the CEF browser files under `apps/desktop/src-tauri/src/browser/` and the browser UI under `apps/editor-ui/src/features/browser-agent/`. The browser UI currently renders the tabs and address bar itself rather than receiving those controls from the native browser surface.

More importantly, CEF's Chrome runtime cannot host multiple Chrome-style `CefBrowserView` instances in one `CefWindow`. CEF's maintainer explicitly states that multiple Chrome-style BrowserViews cannot be added to a single Window; multiple BrowserViews in one Window require Alloy. The official CEF example also creates a new top-level `CefWindow` for a popup BrowserView. Therefore the current model of “one CEF BrowserView per logical tab + Chrome runtime + one native browser window with a native tab strip” cannot satisfy the complete requested UX without recreating the tab strip ourselves.

That means the final solution is NOT another CEF patch.

## FINAL TECHNOLOGY CHOICE

Use a complete Chromium-based desktop browser runtime as an internal component of Octavius.

Preferred product form:

- Chromium-based open-source browser binary with its own full browser UI and true multi-tab browser window.
- Prefer an ungoogled/open Chromium distribution for the first packaged runtime if a suitable pinned Win64 build is chosen and checksum-pinned.
- Do not depend on an installed Chrome or Edge.
- Do not use the user's Chrome or Edge profile.
- Do not rebuild browser chrome in React.
- Do not use WebView2 as the browser.
- Do not use CEF Chrome runtime as the final browser surface.
- Do not create a second hidden automation browser.

The browser may run as an internal child process because Chromium is intrinsically multi-process. Product-level behavior must still be ONE OCTAVIUS application, ONE browser workspace, ONE taskbar entry.

The browser process is an internal Octavius runtime, not a separately installed product.

---

# 1. FINAL USER EXPERIENCE

The user launches only:

`Octavius Studio`

Windows taskbar:

`[ Octavius Studio ]`

No second browser taskbar icon.

Inside Octavius:

```text
Octavius Studio
|
+-- Editor
|
+-- Browser workspace
|     |
|     +-- real Chromium browser window
|           |
|           +-- real tabs
|           +-- real new-tab button
|           +-- real address bar
|           +-- real back/forward/reload
|           +-- real browser menu
|           +-- real downloads
|           +-- real authentication
|           +-- real cookies/storage/profile
|           +-- real web page
|
+-- Agent X
```

Agent X and the user control the EXACT SAME browser.

There is never:

```text
User Browser A
+
Agent Browser B
```

There is never:

```text
React Browser UI
+
Real hidden Browser
```

There is never:

```text
Octavius
+
separate visible browser application
```

---

# 2. WHAT REMAINS UNCHANGED

Do not redesign these:

- Agent X reasoning
- agent tool catalog
- Agent X capability planning
- BrowserGateway command vocabulary
- `request_embedded` funnel
- PageModel v2
- perception model
- `collect.rs`
- `act.rs` behavior
- ownership state machine
- takeover/resume semantics
- authentication UX
- media discovery
- acquisition pipeline
- result representation
- media validation
- timeline import
- provenance
- editor UI outside the browser
- browser workspace visibility intent
- existing activity feed
- existing agent task UI

The browser substrate changes underneath them.

---

# 3. NEW BROWSER ARCHITECTURE

```text
React/Tauri editor
      |
      +---------------------------+
      |                           |
      v                           v
Browser workspace             Agent X
      |                           |
      |                      BrowserGateway
      |                           |
      |                      BrowserSession
      |                           |
      +------------+--------------+
                   |
             BrowserHost
                   |
           ChromiumProcess
                   |
          +--------+---------+
          |                  |
    Native Browser HWND     CDP
          |                  |
          |                  +--> tab-1
          |                  +--> tab-2
          |                  +--> tab-3
          |
       Chromium
          |
     real browser UI
     real browser tabs
     real browser state
```

The native browser HWND is embedded into the Octavius browser workspace.

React only provides the rectangle/host region and editor-level controls. It does not draw browser chrome.

---

# 4. FILE-BY-FILE MERGE MAP

## A. REMOVE THE CEF BROWSER AS THE PRODUCTION BROWSER

### `native/cef-host/`

Retire the CEF browser host from production.

Do not delete it until the new browser path is compiling and the existing Agent X browser contract is running against the replacement.

After cutover, this directory should no longer be a production dependency.

The CEF POC can remain in history or under a clearly non-production POC directory, but it must not be launched by Octavius.

Specifically eliminate production use of:

- `octavius_cef_initialize`
- `octavius_cef_ensure`
- `octavius_cef_create_tab`
- `octavius_cef_switch_tab`
- `octavius_cef_close_tab`
- `octavius_cef_set_region`
- `octavius_cef_set_visible`
- `octavius_cef_cdp`
- `octavius_cef_take_events`
- CEF runtime DLL loading
- CEF window creation
- CEF subprocess bootstrap

Do not replace these with another browser UI implementation.

---

## B. ADD A NEW NATIVE CHROMIUM PROCESS HOST

### `apps/desktop/src-tauri/src/browser/chromium_host.rs`

Create the new production browser backend.

Responsibilities:

1. Locate the packaged Chromium browser executable.
2. Create a dedicated Octavius browser profile directory.
3. Allocate an available loopback CDP port.
4. Launch Chromium with the dedicated profile and CDP enabled.
5. Pass a unique Octavius browser instance marker.
6. Disable first-run/setup pages.
7. Prevent the user's installed Chrome/Edge from being used.
8. Wait for the real Chromium browser window to exist.
9. Identify the Chromium browser main HWND by PID.
10. Reparent that HWND into the native Octavius browser-host region.
11. Remove taskbar/application-window ownership from the Chromium window.
12. Make the Chromium window the only visual browser surface.
13. Resize it from `set_region`.
14. Show/hide it without destroying the Chromium process.
15. Keep the browser process alive independently of React and Agent X.
16. Shut it down only on explicit browser/session destruction.

The native API should preserve the public functions currently provided by `cef_host.rs` so upper layers do not need to change their behavior.

Keep the existing public contract:

```rust
is_live()
active_tab_id()
active_child_handle()
runtime_version()
ensure()
create_tab()
switch_tab()
close_tab()
list_tabs()
set_region()
set_visible()
focus_active_tab()
set_surface()
cdp()
cdp_for()
navigate()
session_info()
downloads_snapshot()
waiting_for_user()
auth_prompt()
set_popup_policy()
tab_url()
tab_title()
note_agent_action()
human_seq()
configure_input()
destroy()
cancel()
reset_cancel()
is_cancelled()
cancellation()
perceive_slot()
admission_floor()
perception_in_flight()
geometry_proof()
```

The implementations change, not the contract.

---

# 5. NATIVE WINDOWS HOSTING

The browser executable owns its own real browser window.

Octavius must host that actual window.

Target:

```text
Octavius HWND
    |
    +-- BrowserHost HWND
            |
            +-- Chromium main browser HWND
```

Do not place a browser screenshot, canvas, iframe, or React surface here.

Use the real browser window.

On Windows the host must:

1. Find Chromium main HWND.
2. Change window style to child-compatible style.
3. Set Octavius browser-host HWND as parent.
4. Remove the browser window's taskbar/app-window semantics.
5. Set clipping styles.
6. Position it in the browser workspace rectangle.
7. Keep the Chromium browser's client content intact.
8. Handle WM_SIZE / host resize through explicit `set_region`.
9. Preserve keyboard focus.

Do not assume the browser's window styles before checking them.

The implementation must preserve the browser's own toolbar/tab UI.

---

# 6. ONE CHROMIUM BROWSER WINDOW — REAL MULTI-TAB

This is the critical difference from the CEF implementation.

Do not model:

```text
tab-1 = browser-window-1
tab-2 = browser-window-2
tab-3 = browser-window-3
```

Instead:

```text
browser-process
   |
   +-- one real browser window
         |
         +-- real tab 1
         +-- real tab 2
         +-- real tab 3
```

The browser itself owns its tab strip.

The browser's Ctrl+T creates a real new tab.

The browser's Ctrl+W closes a real tab.

The browser's Ctrl+Tab switches real tabs.

The browser's Ctrl+L focuses the real address bar.

Octavius should not intercept and recreate these browser behaviors.

---

# 7. CDP ARCHITECTURE

### `apps/desktop/src-tauri/src/browser/cdp_client.rs`

Create a small Rust CDP client/transport.

Use:

- browser discovery endpoint for target enumeration;
- WebSocket CDP connections;
- browser-level CDP for target management;
- per-tab target/session routing.

Do not use Playwright.

Do not use Python.

Do not reintroduce the old Node browser worker.

The architecture is:

```text
Agent X
  |
BrowserGateway
  |
BrowserSession
  |
CDP Client
  |
Chromium
```

For tabs:

```text
logical_tab_id
      |
      +-- CDP targetId
      +-- websocket endpoint
      +-- URL
      +-- title
      +-- state
```

Logical tab IDs remain stable inside Octavius.

CDP target IDs are implementation identities.

---

# 8. TAB REGISTRY

### `apps/desktop/src-tauri/src/browser/session.rs`

Keep the existing session abstraction.

Extend its browser-specific state to hold:

```rust
BrowserSession {
    browser_process_id,
    browser_window_hwnd,
    cdp_endpoint,
    profile_dir,
    tabs,
    active_tab_id,
    owner,
    session_generation,
}
```

Each tab:

```rust
Tab {
    id,
    target_id,
    url,
    title,
    state,
    created_seq,
}
```

The native browser is authoritative for actual tabs.

Rust maps Chromium target identities into the existing Octavius tab contract.

Do not let React become the source of truth.

---

# 9. `tab.create`

### `apps/desktop/src-tauri/src/browser/chromium_host.rs`

Implement:

```text
tab.create
    |
    +-- Browser.createTarget / equivalent CDP target creation
    |
    +-- discover new target
    |
    +-- assign Octavius tab ID
    |
    +-- optionally navigate to provided URL
    |
    +-- activate target
```

Do NOT create a new Chromium process.

Do NOT create a new top-level Windows browser window.

The visible result must be a new tab in the existing browser window.

---

# 10. `tab.switch`

Activate the real Chromium target using CDP.

Then let Chromium update its own real tab strip.

Rust state is updated from target events.

No React tab switching UI remains.

---

# 11. `tab.close`

Close the target through CDP.

Then:

```text
target destroyed
  |
Rust removes tab
  |
Chromium selects the next tab
  |
React receives state update only
```

No browser process restart.

---

# 12. BROWSER EVENTS

### `apps/desktop/src-tauri/src/browser/events.rs`

Keep the existing event abstraction.

Change the source from CEF callbacks to:

- CDP Target events
- CDP Page events
- browser-process/window events
- filesystem/download events where appropriate

Continue emitting:

```text
BrowserReady
TabCreated
TabClosed
TabActivated
NavigationStarted
NavigationCompleted
TitleChanged
DownloadStarted
DownloadProgress
DownloadCompleted
AuthRequired
PermissionRequired
BrowserClosed
BrowserCrashed
```

The upper layers should not care whether the source is CEF or Chromium.

---

# 13. NAVIGATION

### `apps/desktop/src-tauri/src/browser/cef.rs`

Do not keep CEF-specific naming after migration.

Rename to:

### `apps/desktop/src-tauri/src/browser/chromium.rs`

Implementation:

```rust
navigate(tab_id, url)
```

routes through the corresponding CDP target.

Navigation state is observed from CDP Page/Target events.

The existing address normalization function in the React layer should be removed along with the React address bar. Navigation input will now be entered into Chromium's real omnibox.

The strict URL validation remains for Agent X browser tools.

---

# 14. PERCEPTION

Do NOT rewrite the existing perception model.

Keep:

```text
collect.rs
act.rs
perception/cdp/*
perception/model.rs
perception/cache.rs
perception/policy.rs
```

The current project already contains these modules in the browser tree and they should remain the stable agent-facing layer.

Replace the old backend transport with the new CDP transport.

Target:

```text
Page
  |
Chromium CDP
  |
existing collect.rs
  |
PageModel v2
  |
Agent X
```

The PageModel contract remains unchanged.

Credential values remain blocked.

The agent does not receive password/OTP values.

---

# 15. AUTHENTICATION

### `apps/desktop/src-tauri/src/browser/auth.rs`

Create a browser authentication adapter around CDP.

Preferred mechanism:

```text
Fetch.enable
  |
authRequired
  |
policy decision
  |
Fetch.continueWithAuth
```

For manual authentication:

```text
Agent reaches login
  |
Octavius detects auth requirement
  |
Agent pauses
  |
USER CONTROLS SAME BROWSER
  |
User logs in
  |
Chromium profile retains session
  |
RESUME AGENT
```

For automated basic authentication, support the same behavior that was previously verified through the CEF auth callback, but implement it through the Chromium CDP Fetch authentication flow.

Do not expose passwords to the LLM.

---

# 16. PERMISSIONS

### `apps/desktop/src-tauri/src/browser/permissions.rs`

Use Chromium/DevTools permission APIs where available.

Support:

- camera
- microphone
- geolocation
- notifications
- clipboard-related browser behavior
- media permissions

Policy:

```text
normal safe permission
    -> configured policy

sensitive permission
    -> user takeover

agent never silently escalates privilege
```

The browser itself remains a normal browser.

Octavius controls application-level policy.

---

# 17. DOWNLOADS

### `apps/desktop/src-tauri/src/browser/downloads.rs`

Keep the existing `DownloadRecord` shape.

Replace CEF handlers with Chromium CDP browser events.

Use:

- `Browser.setDownloadBehavior`
- `Browser.downloadWillBegin`
- `Browser.downloadProgress`

where supported by the selected Chromium runtime.

Each record must retain:

```text
downloadId
tabId
url
filename
path
state
bytesReceived
totalBytes
error
```

The originating tab must remain known.

Pipeline:

```text
Chromium download
    |
Download event
    |
Rust DownloadManager
    |
asset validation
    |
asset registration
    |
Media Library
```

The browser owns downloading.

Octavius owns media ingestion.

---

# 18. DOWNLOAD EVENTS TO REACT

Keep the current event architecture.

Ensure:

```text
Chromium
  -> Rust
  -> browser event stream
  -> BrowserAgentWindow / Agent UI
```

React must never inspect the filesystem to guess which download happened.

The event must contain the authoritative:

```text
downloadId
tabId
state
filename
progress
```

---

# 19. PROFILE / COOKIES / PERSISTENCE

### `apps/desktop/src-tauri/src/browser/profile.rs`

Launch Chromium with:

```text
--user-data-dir=<Octavius-managed-profile>
```

The profile is owned by Octavius.

It must persist:

- cookies
- localStorage
- IndexedDB
- browser history
- authenticated sessions
- site permissions
- cached content

The profile must not be the user's Chrome/Edge profile.

Lifecycle:

```text
Hide Browser
    -> keep Chromium alive

Agent stops
    -> keep Chromium alive

React hot reload
    -> keep Chromium alive

Octavius browser close
    -> explicit destroy

Octavius restart
    -> open same profile
```

---

# 20. HUMAN TAKEOVER

### `apps/desktop/src-tauri/src/browser/interaction.rs`

Do not delete this module.

Change the observation mechanism if it is currently CEF/child-HWND specific.

Preferred first mechanism for page input:

Inject a browser-side trusted-input marker with CDP:

```javascript
if (!window.__octaviusUserInputBound) {
    window.__octaviusUserInput = false;

    document.addEventListener(
        "pointerdown",
        (e) => {
            if (e.isTrusted) window.__octaviusUserInput = true;
        },
        true
    );

    document.addEventListener(
        "keydown",
        (e) => {
            if (e.isTrusted) window.__octaviusUserInput = true;
        },
        true
    );

    window.__octaviusUserInputBound = true;
}
```

Install this on every new document using the Chromium DevTools mechanism for new-document scripts.

The native/agent layer polls this marker after an agent action.

When a real human gesture is observed:

```text
owner = USER
```

Agent commands are blocked.

The same browser remains alive.

---

# 21. OWNERSHIP

Keep the existing `ownership.ts` semantics and Rust ownership state.

Do not derive ownership from:

- button clicks alone;
- React state alone;
- screenshots;
- cursor position alone.

State must come from browser/session interaction state.

Desired:

```text
AGENT
  |
human gesture
  v
USER
  |
Resume Agent
  v
AGENT
```

The browser instance does not change.

---

# 22. `takeControl`

### Existing API

Keep:

```text
session.take_control
```

Implementation:

```text
owner = USER
agent interaction queue = blocked
browser continues running
```

Do not reload.

Do not create another tab.

Do not create another browser.

---

# 23. `resume`

Keep:

```text
session.resume
```

Implementation:

```text
owner = AGENT
agent re-observes active tab
agent continues
```

The re-observation step is mandatory because the user may have navigated or changed the page while in control.

---

# 24. REACT BROWSER UI — REMOVE BROWSER CHROME

### `apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx`

This file currently renders:

- tabs
- new-tab button
- back
- forward
- reload
- address bar
- browser title/status
- native browser surface

The code context explicitly shows the React tab strip and address bar being rendered in this component.

Change the component so React does NOT render:

```text
browser tabs
address bar
back
forward
reload
browser menu
```

Instead the structure becomes:

```tsx
<BrowserWorkspace>
    <NativeBrowserSurface />
    <AgentIntegrationPanel />
</BrowserWorkspace>
```

Keep:

- Agent X activity
- ownership state
- Take Control / Resume Agent
- authentication/permission attention
- result representation
- import/add-to-timeline controls
- browser open/hide/minimize intent
- PageModel inspector if desired
- errors/status

Do not render browser chrome.

---

# 25. `embedded-surface.ts`

Keep the geometry measurement concept.

React is allowed to report:

```text
x
y
width
height
scale
visible
```

to native.

It must not render:

```text
browser page
browser tabs
address bar
browser controls
```

The native Chromium HWND occupies the browser workspace rectangle.

---

# 26. `browser-agent-client.ts`

This should remain the stable browser API surface.

Keep:

```text
navigate
back
forward
reload
createTab
listTabs
switchTab
closeTab
takeControl
resume
pause
download
perceive
act
```

Do not expose CEF types.

Do not expose HWND details.

Do not expose Chromium-specific details to React.

Only browser domain data crosses this boundary.

---

# 27. `browser/cef_host.rs`

Rename:

```text
cef_host.rs
```

to:

```text
chromium_host.rs
```

Preserve its external function contract.

Replace only:

```text
C ABI -> CEF
```

with:

```text
Rust -> Chromium process + CDP + Win32 host
```

This is the central migration point.

---

# 28. `browser/cef.rs`

Retire this file.

Replace it with:

```text
browser/chromium.rs
```

It becomes the thin Rust-side browser backend.

All upstream imports should change:

```text
cef_host
```

to:

```text
chromium_host
```

and:

```text
cef
```

to:

```text
chromium
```

Do not leave ambiguous dual implementations.

---

# 29. `browser/mod.rs`

Replace:

```rust
pub mod cef;
pub mod cef_host;
```

with:

```rust
pub mod chromium;
pub mod chromium_host;
```

Do not expose CEF as a production module after migration.

The rest of the browser modules remain.

---

# 30. `browser/host.rs`

Keep the shared browser domain abstractions:

```text
BrowserReadiness
CdpPurpose
DownloadRecord
HostSessionInfo
SurfacePlacement
TabInfo
TabState
```

Remove only CEF-specific assumptions.

This file should remain browser-substrate-neutral.

---

# 31. `browser/embedded.rs`

Keep this module.

Its job remains:

```text
Agent X
 -> embedded transport
 -> BrowserHost/backend
```

The underlying transport is now Chromium/CDP.

Do not change Agent X's external semantics.

---

# 32. `runtime.rs`

Keep:

```text
request_embedded
dispatch_embedded
gate_command
ownership
perception
agent sequencing
```

Change only browser backend references.

The funnel remains:

```text
Agent X
 -> request_embedded
 -> BrowserGateway
 -> Chromium
```

No second browser launch path may return.

---

# 33. REMOVE THE OLD LEGACY WORKER PATH

The old Node/CDP browser worker must stay out of production.

Do not revive:

```text
services/browser-agent-runtime
node.exe
old Chromium worker
```

The target is:

```text
Rust
 +
internal Chromium browser process
 +
CDP
```

not:

```text
Rust
 +
Node worker
 +
Chromium
```

---

# 34. `Cargo.toml`

Add the direct Rust dependencies needed for the Chromium CDP client.

At minimum the implementation will need:

- asynchronous WebSocket transport;
- URL parsing;
- process management;
- Windows window management.

Keep the existing Tokio runtime.

Do not introduce Playwright or browser automation frameworks.

On Windows add the required `windows` features for:

```text
Win32_Foundation
Win32_UI_WindowsAndMessaging
Win32_System_Threading
Win32_System_ProcessStatus
Win32_UI_Input
```

Only enable the features actually used.

---

# 35. BROWSER EXECUTABLE PACKAGING

Create:

```text
apps/desktop/browser-runtime/
```

or the equivalent resources directory used by the current packaging architecture.

Expected runtime layout:

```text
browser/
    chromium.exe
    chrome_elf.dll
    icudtl.dat
    resources.pak
    chrome_*.pak
    v8_context_snapshot.bin
    snapshot_blob.bin
    locales/
    resources/
    *.dll
```

The exact files depend on the chosen Chromium-derived distribution.

The runtime must be pinned.

Record:

```text
browser version
Chromium version
source distribution
SHA-256
license metadata
```

---

# 36. `build.rs`

Remove CEF link/bootstrap assumptions from the production build.

Add only what is required to locate/package the Chromium browser runtime.

Rust should not link `libcef`.

The browser is an application/runtime process, not an in-process CEF library.

---

# 37. `tauri.conf.json`

Add the Chromium runtime as an internal packaged resource.

Do not:

```text
download browser at runtime
```

Do:

```text
ship pinned browser runtime with Octavius
```

The user installs one Octavius package.

---

# 38. `packaging/scripts/build-release.ps1`

Add a browser-runtime staging step:

```text
verify browser manifest
verify browser version
verify browser SHA-256
copy runtime
verify required files
build installer
```

Fail the build if the browser runtime is incomplete.

---

# 39. `packaging/wix/Product.wxs`

Package the browser runtime under the Octavius installation directory.

The installed product remains:

```text
Octavius Studio
```

Do not register a separate Start Menu application for the internal browser.

Do not create a second taskbar shortcut.

---

# 40. ONE BROWSER PROCESS PER OCTAVIUS BROWSER SESSION

The runtime should normally be:

```text
1 Chromium browser process tree
1 main browser window
N renderer processes
1 GPU process
other Chromium child processes as needed
```

N tabs are handled by Chromium.

Do not launch one Chromium process per tab.

This is a major improvement over the current CEF implementation.

---

# 41. BROWSER WINDOW / TASKBAR BEHAVIOR

When Chromium starts:

```text
Chromium native window created
```

Octavius immediately:

```text
find HWND by process ID
SetParent(hwnd, browserHostHwnd)
update window style
remove taskbar/app-window semantics
resize
show
```

The final user experience:

```text
Taskbar:
[ Octavius Studio ]

Desktop:
one Octavius window
    |
    +-- editor
    |
    +-- browser
```

There is no visible separate browser application.

---

# 42. POPUPS / NEW WINDOWS

Do not blindly turn every popup into a taskbar application.

Use a browser-window manager that discovers additional Chromium top-level windows created by the same browser process tree.

Policy:

```text
ordinary target=_blank / popup
    -> browser tab when Chromium itself handles it as a tab

genuine new window
    -> host as a secondary Octavius browser surface OR
       attach it to the browser workspace according to existing popup policy
```

Do not create a React popup browser.

---

# 43. RESULT REPRESENTATION

Keep the current Agent X result UI outside the native browser.

Example:

```text
Real Chromium Browser
        |
Agent X discovers 6 videos
        |
Agent X result representation
        |
+-----------------------------+
| Candidate                   |
| [Preview] [Open] [Import]  |
| [Add to Timeline]           |
+-----------------------------+
```

The browser remains a real browser.

The result card is an Octavius feature.

---

# 44. MEDIA SEARCH

Existing direct provider APIs remain allowed.

Use the browser when actual website interaction is necessary.

Use provider APIs when the existing direct API path is better.

Do not force every operation through the browser.

Target:

```text
Agent
  |
  +-- direct provider API
  |
  +-- real Chromium browser
```

Both feed the same media candidate/acquisition pipeline.

---

# 45. SECURITY RULES

Never allow the agent to become an unrestricted desktop automation process.

Agent capabilities remain:

```text
browser navigation
browser interaction
browser observation
downloads
editor integration
```

Do not give Agent X:

```text
arbitrary SetParent
arbitrary Win32 input
arbitrary file-system access
arbitrary process launch
```

The native browser host is an internal privileged component.

Expose only the narrow browser capability surface.

---

# 46. WHAT HAPPENS TO THE CURRENT CEF PROJECT

Do not continue investing in it as the production browser.

The exact current project tree contains the CEF-specific Rust and native host files alongside the browser UI and browser abstraction. The final migration should make Chromium the only production browser backend and leave no hidden CEF launch path.

The final production graph should be:

```text
Tauri
 |
Rust BrowserHost
 |
Chromium Browser Process
 |
real browser window
 |
real browser tabs
 |
CDP
 |
Agent X
```

---

# 47. IMPORTANT NON-NEGOTIABLES

### Never:

- recreate browser chrome in React;
- launch Chrome from the user's installation;
- launch Edge from the user's installation;
- use WebView2 as the browser;
- use CEF Chrome runtime as the final multi-tab browser;
- use one browser window per logical tab;
- launch one hidden browser for Agent X and another for the user;
- copy cookies between browsers;
- reopen tabs in a different browser after takeover;
- make the browser disappear because Agent X stopped;
- let a React tab model become the browser source of truth.

### Always:

- one internal Chromium browser window;
- real Chromium tabs;
- real Chromium address bar;
- real Chromium browser controls;
- same session for user and agent;
- persistent Octavius profile;
- CDP attached to that browser;
- browser remains usable without Agent X;
- Agent X can take control of the same browser;
- user can take control of the same browser;
- results can flow back into the editor.

---

# 48. FINAL ACCEPTANCE SCENARIO

The final test is not another giant artificial harness.

Manually:

1. Launch Octavius.
2. Open Browser from the Window menu.
3. Confirm only Octavius appears in the taskbar.
4. Confirm the browser shows its real tab strip.
5. Press Ctrl+T.
6. Confirm a real new tab appears in the same browser window.
7. Press Ctrl+L.
8. Navigate normally.
9. Open several tabs.
10. Log into a site.
11. Close/reopen Octavius.
12. Confirm browser state persists.
13. Ask Agent X to search.
14. Agent X operates the visible browser.
15. Take Control.
16. Click/type manually.
17. Resume Agent.
18. Agent continues in the same tab/session.
19. Download a media file.
20. Confirm download retains originating tab ID.
21. Confirm result representation.
22. Import/add to timeline.

That is the actual product test.

---

# 49. IMPORTANT SOURCE-BASED CONCLUSION

The current code context shows that the React `BrowserAgentWindow` currently owns the browser tab strip and address bar, while the native browser surface is separately hosted. This is exactly the architecture you have been trying to eliminate.

CEF's own documentation identifies `CefWindow` as a top-level Views window and CEF's example creates a new top-level window for popup BrowserViews. CEF's maintainer has explicitly stated that multiple Chrome-style BrowserViews cannot be added to one `CefWindow`; multiple BrowserViews in one window require Alloy.

Therefore:

**Do not spend another session trying to force CEF Chrome runtime into being a multi-tab browser window.**

The clean solution that satisfies ALL of the stated requirements is:

> **Ship a full Chromium-based browser application as an internal Octavius runtime, host its real browser HWND inside the Octavius browser workspace, and attach Agent X to that exact browser through CDP.**

This gives you the real browser UI and the real browser tab system without making your team maintain a browser UI.

