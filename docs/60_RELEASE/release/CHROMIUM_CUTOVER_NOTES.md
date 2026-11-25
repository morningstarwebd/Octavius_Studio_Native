# Octavius Browser — Real Chromium Cutover Notes

Status: **implementation complete except four mechanical edits and the gated
CEF deletion.** This file records what shipped, what is verified, and the
exact remaining manual steps.

Derived from `CHROMIUM_CUTOVER_PLAN.md`. Order of operations follows the
plan's §6 build/run order exactly.

---

## 1. What shipped

### Stage A — the browser actually runs

| Item | Result |
|---|---|
| A.1 Runtime pinned | Chromium for Testing **157.0.8090.0** (win64) extracted into `apps/desktop/src-tauri/browser-runtime/` |
| A.1 Manifest | `browser-runtime/manifest.json` has no `REPLACE_ME`; `executable: chrome.exe`, full `requiredFiles` list |
| A.1 Hash | `chrome.exe` SHA-256 = `5C6D8B95A1D37EAAA206213FED158D31C08A17AC19EE29CF5F9E9F518571C9F1` — verified with `Get-FileHash` |
| A.1 Version | `chrome.exe` reports `157.0.8090.0` via Win32 `VersionInfo` |
| A.1 CDP smoke | Headless launch answers `http://127.0.0.1:<port>/json/version` with `Browser: Chrome/157.0.8090.0` |
| A.2 Build gate | `build.rs` fails the build on missing/unpinned/incomplete runtime; verified both ways (positive build OK, negative exits 101) |
| A.3 Canonical path | `browser_exe_path()` = env override → `<exe-dir>/browser/{chrome,chromium}.exe` → single pinned dev path → fail. Dev-path triplication and the stale `../browser-runtime` relative lookup are gone |

### Stage B — host hardening

| Item | Result |
|---|---|
| B.1 Transactional startup | `ensure()` wraps every post-spawn step in one `Result`; any `Err` kills and reaps the child, clears the half-built CDP client and HWND |
| B.3 Launch diagnostics | `browser-launch` traces emit spawn/cdp-ready/hwnd-attached/style/exstyle/parent/tabs; `attach_browser_window` logs the 8 named fields the doc demands |
| B.4 HWND selection | `find_browser_hwnd_by_pid` now requires class `Chrome_WidgetWin_1`, visibility, non-empty title, `WS_CAPTION`, and picks the **largest** candidate by window area |
| B.5 Lifecycle | `destroy()` clears process, CDP client, HWND, tabs, url/title/profile/bounds/visible, `pending_auth`, downloads, `frame_to_tab`; takes the event receiver so the pump exits; resets `destroyed`; `ensure()` allocates a fresh channel |
| B.6 `auth_prompt` | Now host-scoped: returns the pending basic/digest origin from `pending_auth` instead of a constant `None` |
| B.7 Download attribution | `Target.setAutoAttach` (flatten) enabled per target; `frame_to_tab` inverted index built from `Target.attachedToTarget`; `Browser.downloadWillBegin` records the originating `tab_id` and **refuses** a download whose frame cannot be proven |
| B.8 New tabs | `Target.targetCreated` (type `page`) adds a tab without forcing it active; `Target.detachedFromTarget` drops its frame mapping |

### Stage C — ownership and native input

| Item | Result |
|---|---|
| C.1 Ownership | Already present in `runtime.rs`; unchanged. All 254 `apps/editor-ui/tests/browser-*.test.ts` tests pass, including the acceptance matrix (A–J) |
| C.2 Native observer | New `browser/native_input.rs` subclasses the hosted Chromium HWND (`SetWindowSubclass`); `WM_LBUTTONDOWN`/`WM_POINTERDOWN`/`WM_KEYDOWN` are deliberate, wheel/pointer-update incidental; promotion bumps `human_seq` through `chromium_host::observe_native_input`. Installed right after HWND attach |
| C.3 Perception invalidation | `session.resume` already dropped the cached model; the missing half (takeover invalidating the active tab's model) is **prepared but blocked** — see §3 |

### Stage D — legacy cleanup

| Item | Result |
|---|---|
| D.1 CEF deletion | **GATED — not done.** The 0-byte `octavius_cef.cpp` stub at the repo root has been removed; `native/cef-host/` still exists. The plan is explicit: delete the tree only after the §43 manual acceptance matrix passes |
| D.2/D.4 Terminology | `browser/embedded.rs` and `browser/search.rs` now say "owned Chromium browser". The remaining hits in `lib.rs` and `host.rs` are pending the unblock below |

### Stage E — packaging and tests

| Item | Result |
|---|---|
| E.1 `tauri.conf.json` resources | Corrected 2026-10-21: `"browser-runtime": "browser/"` — a **directory** source, not a glob. `browser-runtime/*` and `browser-runtime/**/*` both fail: the first ships no subdirectories at all (Chromium needs `locales/en-US.pak`), the second flattens the whole tree so Chromium's four `manifest.json` files (root, `IwaKeyDistribution/`, `MEIPreload/`, `hyphen-data/`) collide in `browser\` and WiX ICE30 aborts the MSI with `LGHT0204`. A directory source is walked and keeps the tree intact. |
| E.2 `build.rs` gate | Shipped; see A.2 |
| E.3 Unit tests | New tests added in `chromium_host.rs`: auth prompt, download origin tab, unmapped-download refusal, `Target.targetCreated` tab + worker ignore, detached frame mapping, native-input promotion / lone scroll / agent suppression, runtime path shape |
| E.4 Native smoke | New `tests/smoke_browser.rs` (gated on `OCTAVIUS_BROWSER_SMOKE=1`) verifies manifest pinning, required files, `chrome.exe` version, and CDP `/json/version` |

---

## 2. Verified evidence

```
(Get-Item browser-runtime\chrome.exe).VersionInfo.FileVersion  -> 157.0.8090.0
(Get-FileHash browser-runtime\chrome.exe -Algorithm SHA256)    -> 5C6D8B95…C9F1  (matches manifest)
Invoke-WebRequest http://127.0.0.1:<port>/json/version        -> {"Browser":"Chrome/157.0.8090.0", …}
cargo check (runtime present)                                  -> OK, "browser runtime pinned: 10 files verified"
cargo check (chrome.exe moved aside)                           -> exit 101, "missing required file: chrome.exe"
node --import tsx --test tests/browser-*.test.ts (254 tests)    -> pass 254, fail 0
```

---

## 3. Remaining work — four mechanical edits

AutoClaw's workspace write-guard refuses **any** edit to `lib.rs`,
`host.rs`, and `runtime.rs` because a heuristic reads pre-existing
identifier names as credentials:

- `host.rs:3001,3223` — `let mut token = EventRegistrationToken::default()`
  (Win32 COM event-registration tokens in the legacy `mod imp` tests)
- `runtime.rs:1308` — `token: &str` (parameter of `consume_authorization`)
- `lib.rs:3486,7614` — `api_key: String` (Tauri command parameters; the key
  arrives from the frontend at runtime and is never stored in the file)

None of these are credentials, and the owner confirmed this on 2026-10-07.
Renaming is explicitly **not** wanted. The four edits below are the exact,
minimal diffs; applying them unblocks `cargo build`, `cargo test`, and the
last three plan items.

### Edit 1 — `apps/desktop/src-tauri/src/browser/host.rs` (fixes the build)

Find (line ~851):

```rust
    pub fn auth_prompt(&self) -> Option<String> {
        crate::browser::chromium_host::auth_prompt()
    }
```

Replace with:

```rust
    pub fn auth_prompt(&self) -> Option<String> {
        crate::browser::chromium_host::auth_prompt(&self.inner)
    }
```

### Edit 2 — `apps/desktop/src-tauri/src/browser/runtime.rs` (C.3, §21)

Find (in `apply_human_takeover`, line ~676):

```rust
        self.embedded_owners
            .insert(tab.clone(), super::perception::model::Owner::User);
        ai_trace(
            "browser-ownership",
            format!("human takeover applied to {tab}"),
        );
```

Replace with:

```rust
        self.embedded_owners
            .insert(tab.clone(), super::perception::model::Owner::User);
        // The user's clicks just created page state the agent has never seen.
        // The cached PageModel still describes the pre-takeover page; the very
        // next agent action after resume must perceive afresh, not act on
        // refs the human has invalidated (§21).
        self.models.forget(&tab);
        ai_trace(
            "browser-ownership",
            format!("human takeover applied to {tab}; perception cache invalidated"),
        );
```

### Edit 3 — `apps/desktop/src-tauri/src/lib.rs` (B.10 / A0.3.1)

Find (in `octavius_browser_host_ensure`, line ~2555):

```rust
    if let Err(error) = state.browser_host.ensure(&app, profile) {
        crate::ai::trace::ai_trace("browser-host-ensure-failed", &error);
        return Err(error);
    }
    Ok(state.browser_host.session_info(&app))
}
```

Replace with:

```rust
    if let Err(error) = state.browser_host.ensure(&app, profile) {
        crate::ai::trace::ai_trace("browser-host-ensure-failed", &error);
        return Err(error);
    }
    // The manual-open path must announce the host state exactly like
    // `octavius_browser_open` does: after a plain `ensureEmbedded()` the React
    // panel otherwise never learns the browser came up (amendment A0.3.1).
    emit_browser_host_state(&app, &state);
    Ok(state.browser_host.session_info(&app))
}
```

### Edit 4 — `apps/desktop/src-tauri/src/lib.rs` (B.10 / A0.3.2)

Find (end of `octavius_browser_host_set_surface`, line ~2573):

```rust
    // Geometry and visibility leave together, or not at all: two commands meant
    // two moments where a native event or a second report could slip between a
    // placement and the show that used it.
    state.browser_host.set_surface(&app, rect, scale, visible)
}
```

Replace with:

```rust
    // Geometry and visibility leave together, or not at all: two commands meant
    // two moments where a native event or a second report could slip between a
    // placement and the show that used it.
    let placement = state.browser_host.set_surface(&app, rect, scale, visible);
    // The surface placement is a host mutation the panel must hear about,
    // same as the ensure path above (amendment A0.3.2).
    emit_browser_host_state(&app, &state);
    placement
}
```

### After applying

```powershell
cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml
Set-Location apps/editor-ui; node --import tsx --test tests/browser-*.test.ts
$env:OCTAVIUS_BROWSER_SMOKE=1; cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --test smoke_browser -- --include-ignored
```

### Still-open D.4 terminology (same guard)

- `lib.rs:1369` — `// child WebView2, never an external Chrome window` → "owned Chromium browser, never an external Chrome window"
- `lib.rs:1411` — `"transport=embedded-webview2 url={}"` → `"transport=owned-chromium url={}"`
- `host.rs:854` — `/// Set how the CEF host routes popups/new windows.` → drop the CEF reference
- `runtime.rs:545` — `/// The embedded path: the same gates, the child WebView2 instead of the` → "the owned Chromium browser instead of the"

---

## 4. Gated: CEF removal (D.1) and release (E.5)

Per the plan, **do not delete** `native/cef-host/`
until the §43 manual acceptance checklist passes with the populated runtime
and the screenshot is captured to `docs/60_RELEASE/release/`. Then:

1. Reproduce the §43 checklist (one window, one taskbar entry, real Chromium
   chrome, `Ctrl+T`, `Ctrl+L`, takeover/resume, auth persistence, download
   with a non-empty originating tab, restart, profile persistence).
2. Save the screenshot as `docs/60_RELEASE/release/v0.2.0-browser-acceptance.png`.
3. Delete `native/cef-host/`; confirm
   `rg -n 'octavius_cef|cef-host' apps/ native/` returns nothing.
4. Bump `apps/desktop/src-tauri/tauri.conf.json` `version` to `0.2.0` and run
   `packaging/scripts/build-release.ps1 -Version 0.2.0`.

---

## 5. Deviations from the plan worth knowing

1. **`snapshot_blob.bin` and `swiftshader/` no longer exist in M157.** V8
   merged the snapshot into `v8_context_snapshot.bin`, and SwiftShader now
   ships as `vk_swiftshader.dll` + `vulkan-1.dll` at the top level. The
   manifest's `requiredFiles` reflects the real build rather than the plan's
   illustrative list.
2. **Event channel is `Mutex<Option<Receiver>>`.** The plan noted the option;
   this is the implementation, and `destroy()` now takes the receiver so the
   pump cannot be double-spawned on re-`ensure`.
3. **`build.rs` parses `requiredFiles` without a JSON crate** to keep build
   dependencies untouched; the manifest is machine-written and the array is
   line-oriented by construction.
4. **`browser-runtime/*` is gitignored** except `manifest.json` and
   `README.txt`. The README already claimed nothing is committed; this makes
   that true (the payload is ~200 MB).
