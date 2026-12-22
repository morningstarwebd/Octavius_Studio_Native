# 09 — Shell, Browser, AI Gateway & Lifecycle

Repo: `D:\Octavius_Studio_Native` · Focus: `apps/desktop/src-tauri/src` · Date: 2026-12-22
Method: source-only inspection (no builds, no tests executed). Every claim cites a path and line range.
Legend: **[F]** read fully · **[S]** sampled (head/mid sections) · **[N]** not read. Capability labels:
*Implemented*, *Implemented (Windows-only)*, *Partially implemented*, *Test-only*, *Stub*,
*Documentation drift*, *Unknown*.

---

## 1. Scope & coverage ledger

### 1.1 Shell-level files (in scope)

| File | Status | Notes |
|---|---|---|
| `src/main.rs` (6 L) | [F] | `main()` → `octavius_tauri_shell::run()` (main.rs:4-6) |
| `src/lib.rs` (151 L) | [F] | Module tree + re-exports (lib.rs:37-63, 131-150) |
| `src/app.rs` (793 L) | [F] | Tauri construction, 274-command handler, run loop |
| `src/process_lifecycle.rs` (526 L) | [F] | Job objects, staging sweep, supervisor |
| `src/startup_probe.rs` (337 L) | [F] | Staged startup probe + watchdog |
| `src/error_envelope.rs` (106 L) | [F] | Typed IPC error envelope |
| `src/models.rs` | [S] | DTOs (models.rs:1-90) |
| `src/resource_governor.rs` (258 L) | [F] | 500 ms pressure thread |
| `src/resource_telemetry.rs` | [S] | Sampler + ring (resource_telemetry.rs:1-140) |
| `src/resource_telemetry_pdh.rs` / `_platform.rs` | [N] | PDH / platform counters |
| `src/gstreamer_runtime.rs` | [S] | Fail-closed GStreamer discovery (gstreamer_runtime.rs:1-80) |
| `tauri.conf.json` (54 L) | [F] | Window, CSP, asset scope, bundle resources |
| `tauri.prod.conf.json` (8 L) | [F] | Production CSP override |
| `Cargo.toml` (206 L) | [F] | Deps, features, Windows crate set |
| `capabilities/default.json` | [F] | Tauri permission set |

### 1.2 Browser subsystem (`src/browser`, 82 Rust files, ~1.49 MB)

| Area | Files | Status |
|---|---|---|
| Host contract/facade | `host.rs` [F], `host/facade.rs` (456 L) [F], `host/types.rs` [S] | [S] overall |
| Test-only host impl | `host/imp/mod.rs` [F], `host/imp/stub.rs` (162 L) [F], `host/imp/windows_imp/*` (9 files) [N] | Test-only tree |
| Chromium host | `chromium_host.rs` [F], `process.rs` (560 L) [F], `lifecycle.rs` (818 L) [F], `shared_state.rs` (232 L) [F], `types.rs` (219 L) [F], `win32_window.rs` [F], `tabs_cdp.rs` [S], `events_input.rs` [S], `diagnostics.rs` [S], `tests.rs` [N] | Strong coverage |
| CDP transport | `cdp_client.rs` (468 L) [F] | [F] |
| Embedded transport / runtime manager | `embedded.rs` (733 L) [F], `runtime/types.rs` [S], `runtime/dispatch.rs` [S], `runtime/policy.rs` [S], `runtime/tests.rs` [N] | [S] |
| Perception | `perception/mod.rs` [F], `policy.rs` [S], `cdp/observe.rs` [S], `model.rs`/`cache.rs`/`cdp/{ax,ax_extract,correlation,dom,geometry,navigation,outcome}.rs` [N] | Partially covered |
| Actuation | `act.rs` (59.7 KB) [S] | [S] |
| Policy fences | `path_policy.rs` (128 L) [F], `downloads.rs` (153 L) [F], `upload_policy.rs` [S], `chord_policy.rs` [S], `interaction.rs` [S], `native_input.rs` [S] | Good coverage |
| Scheduling | `dispatch.rs` [S] | [S] |
| Geometry | `region.rs` [S], `window_state.rs` [S] | [S] |
| Research automation | `research_budget.rs` [S], `research_session.rs` [S], `research_start.rs` [S], `research_scoring.rs` [S], `research_{acquisition,candidates,expand,fulfillment,resume,scan}.rs`, `acquisition_{engine,registrar,validate}.rs` [N] | Partially covered |
| Search / extraction | `search.rs` [S], `html_dom.rs` (shell) [S], `research.rs` (20 KB) [S] | [S] |
| Misc | `cursor.rs` [S], `diag.rs` [N], `events.rs` [N], `protocol.rs` [S], `session.rs` [F], `chromium.rs` [F], `runtime.rs` [F] | Mixed |

### 1.3 AI Gateway (`src/ai`, 17 files, ~170 KB)

| File | Status |
|---|---|
| `ai/mod.rs` [F], `providers.rs` (231 L) [F], `security.rs` (251 L) [F], `trace.rs` (333 L) [F] | [F] |
| `credentials.rs` (32 KB) [S] `1-340` + symbol grep; tests [N] | [S] |
| `streaming.rs` [S], `gateway/{types,config,generate}.rs` [F], `gateway/{http,discover,probe,stream_sink}.rs` [S], `gateway/{stream,stream_stats,tests}.rs` [N] | Mixed |

### 1.4 Commands & media

| File | Status |
|---|---|
| `commands/ai_cmd.rs` [F], `commands/browser_cmd/{control,host,media,research_session,mod}.rs` [F] | [F] |
| `commands/browser_cmd/{research_acquisition,win32_e2e}.rs` [S/N] | [S] |
| `commands/*.rs` (audio, export, media, preview, project, vcs, dispatch, …) | Counted only |
| `media_providers.rs` [F]; `media_providers/{slots}.rs` [S]; `media_providers/{cache,resolution,vendor_formats}.rs` + tests [N] | Mixed |
| `media_search.rs` [S], `media_slot_metrics.rs` [S], `mask_tracking.rs` [S] | [S] |

### 1.5 Checked and absent

- **CEF host**: no `native/cef-host` (or any `*cef*` directory) under `apps/desktop` or `rust`. CEF survives only as comments (`chromium_host.rs:1-11`, 9 mentions in browser source).
- **Single-instance plugin**: not in `Cargo.toml` and not registered in `app.rs` (only `dialog` + `fs`).

---

## 2. Shell architecture

### 2.1 Entry and app construction

- Entry: `main.rs:4-6` calls `octavius_tauri_shell::run()`; `run()` is `app.rs:412-768`.
- Logging: tracing subscriber with `RUST_LOG` fallback `info,native_preview=info` (app.rs:419-424); build banner (app.rs:428-437); edit trace init (app.rs:439).
- Startup probe installed globally and chained to the panic hook (app.rs:440-441; `startup_probe.rs:94-109`, `212-228`).
- Builder: `tauri::Builder::default()` (app.rs:444) with **only** `tauri_plugin_dialog` (app.rs:446) and `tauri_plugin_fs` (app.rs:448).
- Managed state: one `AppState` (app.rs:450-456), GPU warm-up kicked before the webview finishes booting (app.rs:452-455).
- Window: declared in `tauri.conf.json:13-21` (single 1600×900 resizable window, title "Octavius Studio"; Tauri's default label `main` is what `hwnd_of` later resolves, `win32_window.rs:9-13`).
- Setup closure (app.rs:458-654) does, in order: optional dev-URL override (debug only, app.rs:465-483); GStreamer fail-closed init (app.rs:490-509); hardware-decoder crash-marker policy (app.rs:511-554); AppData `projects` base (app.rs:556-568); FFmpeg validation cache env (app.rs:569-579); resource governor start (app.rs:587-592); opt-in telemetry sampler (app.rs:595-599); preview-render service bind (app.rs:601-629); playback clock + render loop threads (app.rs:630-631); env-gated Chromium E2E and preview-verify drivers (app.rs:634-639); startup watchdog thread (app.rs:645-651).
- Handler registration: `octavius_registered_commands!()` (app.rs:655), a single macro source of truth (app.rs:8-13) also expanded by headless IPC tests.
- Window events (app.rs:658-692): `CloseRequested` detaches the preview surface, marks GPU shutdown, ends historical preview, detaches frame stream, with `[shutdown_diag]` stderr markers; resize/move/focus mark `WindowShown`.
- Event loop (app.rs:702-767): `build(generate_context!())` then `app.run(...)`.

### 2.2 Plugins, capabilities, security config

- Plugins: `dialog` and `fs` only (app.rs:446-448). No single-instance, updater, tray, global-shortcut, notification or shell plugin.
- Capabilities (`capabilities/default.json`): window `main` only; `core:default`, window title/maximize/minimize/toggle-maximize, `dialog:default`, `fs:default`. Custom `octavius_*` commands are not listed here (they are app commands, not plugin permissions).
- Dev CSP (`tauri.conf.json:23`): `script-src 'self' 'unsafe-inline'`; `connect-src` allows `https:`, `wss:`, `ws://localhost:3001`; `frame-src https:`; asset protocol enabled with a broad scope (`$APPDATA/Octavius/**`, `$HOME/{Videos,Pictures,Music,Downloads}/**`, `$TEMP/native-export/**`, tauri.conf.json:24-36).
- Production CSP (`tauri.prod.conf.json:5`): no `unsafe-inline` for scripts, `connect-src` narrowed to IPC/asset + `https://api.pexels.com`, `frame-ancestors 'none'`, `form-action 'none'`. `img-src`/`media-src` still allow `https:` / `blob:` / `data:`.
- Bundle resources (`tauri.conf.json:43-47`): `browser-runtime → browser/`, FFmpeg essentials build, GStreamer runtime. Windows webview install mode `offlineInstaller` (tauri.conf.json:48-52).

### 2.3 Managed state (`state/core.rs:53+`)

`AppState` is the single native authority. Relevant fields: `store` (core.rs:54), `playback` (60), `preview` (66), `audio`/`audio_session`/`source_audio_session` (70-84), `export` (117), `browser: Mutex<BrowserRuntimeManager>` (336), `browser_host: BrowserHost` (357), `ai: AiGatewayState` (360), `preview_render` (372), `recovery_session` (400), `shutdown_coordinator` (401), `supervisor: WorkerSupervisor` (402). VCS kill-switch `VCS_ENABLED = false` (core.rs:44) despite a comment claiming "enabled across release and test builds" (core.rs:43) and 34 registered VCS commands.

---

## 3. Command registration summary

- **274 registered commands**, all unique, in `app.rs:15-407`. A scripted comparison of `generate_handler!` entries against every `#[tauri::command]`/`#[command]`-annotated `octavius_*` function found **274 defined = 274 registered**, no orphans and no duplicates. (Raw attribute count is higher because some attributes sit on test-only or non-`octavius_` functions.)
- **112 `#[cfg(not(test))]` attributes** gate commands out of test builds; roughly 160 commands remain registered under `cfg(test)`. `app.rs:30-31` and `app.rs:98-99` carry duplicated attributes (harmless, but a code smell).
- Prefix distribution: browser 38, audio 36, VCS 34, preview 26, AI 12, source 11, playback 10, captions 7, mask 7, project 7, export 6, clipping 6, matte 5, cache 5, ingest 4, keyframe 4, resource 4, media 4, snap 3, track 3, effect 3, clipboard 3, batch 3, plus singletons.
- Command implementations per file (production attributes): `commands/audio.rs` 35, `commands/vcs.rs` 31, `commands/dispatch.rs` 26, `commands/browser_cmd/control.rs` 17, `commands/media.rs` 16, `commands/ai_cmd.rs` 13, `commands/preview.rs` 13, `commands/browser_cmd/host.rs` 11, `commands/system.rs` 11, `commands/playback.rs` 10, `commands/project.rs` 9, `commands/captions.rs` 7, `commands/browser_cmd/research_session.rs` 6, `commands/browser_cmd/research_acquisition.rs` 5, `preview_render/commands.rs` 5, `preview_surface/commands.rs` 6, `commands/browser_cmd/media.rs` 3, `commands/browser_cmd/win32_e2e.rs` 5-ish, plus smaller modules.
- AI commands exposed to the UI (`commands/ai_cmd.rs:9-109`, registered at app.rs:384-395): status, configure, clear, generate, stream (Channel-based), cancel, discover, test, stream_probe, trace, trace_path, activate_provider.
- Browser commands exposed (app.rs:311-382): open/close/status, command/perceive/act/stop, diagnostics + diag snapshot/events, spawn matrix/reproducer, authorize, list sessions, research start/discover/expand/status/takeover/resume/acquire/fulfill, web search, clear session, import download, add to timeline, window minimize/front, host ensure/set bounds/set surface/geometry proof/set visible/window state/session info/destroy/runtime version, auth prompt, popup policy.

---

## 4. Browser subsystem architecture

### 4.1 Substrate: packaged Chromium, not CEF, not WebView2

- The embedded browser is a **real packaged Chromium process** ("Chromium for Testing", pinned 157.0.8090.0, sha256-pinned) that owns its own tab strip/omnibox/downloads UI. Rust manages the process, hosts its HWND inside the Octavius window, and drives it over CDP (`chromium_host.rs:1-11`; `browser-runtime/manifest.json`; `process.rs:16-31`).
- Executable resolution is strict (`process.rs:49-130`): `OCTAVIUS_BROWSER_EXE` override, then packaged `<exe-dir>/browser/chrome.exe|chromium.exe`, then dev `browser-runtime/chrome.exe`; each candidate must pass `runtime_dir_is_complete` (`chrome.dll`, `resources.pak`, `icudtl.dat`, `locales/en-US.pak`, process.rs:23-31). Incomplete copies are reported and skipped.
- Build-time verification: `build.rs:164-216` validates `browser-runtime/manifest.json` and required files (skippable via `OCTAVIUS_SKIP_BROWSER_VERIFY`); release packaging verifies the runtime (`packaging/scripts/build-release.ps1:181-196`).
- Spawn recipe (`process.rs:226-371`): raw `CreateProcessW` with `CREATE_NEW_CONSOLE`, hidden console, `inherit_handles=false`, no stdio redirection. The docblock (process.rs:13-26, 336-341) records why std `Child`, `CREATE_NO_WINDOW`, pipes/NUL and handle inheritance all produced `STATUS_BREAKPOINT (0x80000003)`.
- Args (`process.rs:183-200`): `--user-data-dir=<profile>`, `--remote-debugging-port`, `--remote-debugging-address=127.0.0.1`, `--no-first-run`, `--no-default-browser-check`, `--disable-sync`, `--disable-search-engine-choice-screen`, `--disable-features=TranslateUI`.
- Profile: `%APPDATA%/<identifier>/chromium-profile` (`commands/browser_cmd/win32_e2e.rs:47-53`), deliberately not the old mixed WebView2 profile.
- A WMI/PowerShell broker spawn path exists as a retry (`process.rs:375-515`), PID-reuse guarded by creation time; direct spawn is attempted first (`process.rs:527-560`).

### 4.2 Embedding and window ownership

- HWND discovery: strict match on PID, visible, class `Chrome_WidgetWin_1`, non-empty title, caption style, largest area (`win32_window.rs:28-132`).
- Attach (`win32_window.rs:136-177`): rewrite style to `WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_VISIBLE` minus caption, clear `WS_EX_APPWINDOW`, set `WS_EX_TOOLWINDOW`, `SetParent` to the Tauri main HWND, show, and trace before/after style/parent.
- Post-attach audit hides stray top-level Chromium windows (`win32_window.rs:186-312`); `verify_attachment` rediscovers/re-attaches if Chromium recreated its window (`win32_window.rs:326-373`).
- Placement contract: React CSS-pixel rect → device pixels → parent-client coordinates, always clamped, degenerate region means hide (`region.rs:1-55`). `set_child_bounds`/`show_child`/`hide_pid_top_levels` at `win32_window.rs:389-468`.
- Show/hide ≠ destroy: hiding preserves cookies, tabs and takeover state (`host/facade.rs:200-213`; `commands/browser_cmd/control.rs:99-112`). `destroy` is reserved for shutdown/reset (`host/facade.rs:358-364`) but is only invoked by the explicit `octavius_browser_host_destroy` command (`commands/browser_cmd/host.rs:191-198`).
- Focus transfer across processes via `AttachThreadInput` + root foreground (`native_input.rs:68-90`; `win32_window.rs:528-536`).

### 4.3 Process bring-up, CDP bring-up and tabs

- `ensure_with_entry` (`lifecycle.rs:116-513`): idempotent reuse, fast visual path (spawn + attach first), two spawn attempts (direct, then broker on early death / windowless-inside-a-job), then background CDP convergence.
- CDP bringup (`lifecycle.rs:530-753`): single-flight generation counter; probes `/json/version` for 30 s; on success creates `CdpClient`, starts the event stream, verifies/repairs the HWND, seeds tabs from `/json/list`, spawns the event pump, emits `octavius://browser-host-state`.
- `destroy` (`lifecycle.rs:757-818`): bumps generation, uninstalls input hooks, kills/waits the owned process, clears state, drops CDP client/HWND/event channel.
- Tabs: create/switch/close via CDP `Target.*` with a single tab-ordinal authority (`tabs_cdp.rs:15-73`, `shared_state.rs:46-50,129-150`); event-driven tab registry from `Target.targetCreated/InfoChanged/attachedToTarget` (`events_input.rs:18-90+`).
- CDP transport (`cdp_client.rs`): blocking tungstenite websocket; one reader thread per session demultiplexes responses by id and events to the host channel (`143-231`); browser-level session enables target discovery and `Browser.setDownloadBehavior` into the controlled download dir (`310-334`); per-target sessions lazily enable Page/Runtime/DOM/Network + flattened auto-attach + an input-marker script (`345-383`); `call()` returns raw `result` JSON in the CEF-era shape (`388-426`).

### 4.4 Perception (DOM + Accessibility)

- Pipeline: `collect::collect` gathers raw CDP (`Accessibility.getFullAXTree`, `DOM.getDocument`, page state) → `perception::cdp::observe` composes `ax_extract` + `dom` + `correlation` + `navigation` into a typed `PageModel` v2 (`collect.rs:1-50`, `observe.rs:1-30`, `perception/mod.rs:1-14`).
- Levels 0-3 only; L4 is declared agent reasoning, not a perception tier (`perception/policy.rs:24-33`; `collect.rs:31-50`). Element/entity caps 200/40 (`policy.rs:35-37`).
- Outer fence (`perception/policy.rs:1-18`, `41-110`): level/intent validation, tab existence/crash, ownership (`user` = hard refusal), pause, auth/captcha, `STALE_PAGE`, credential-field refusal, keyboard fence, upload fence, diff-base requirement. Refusals carry stable codes and directive messages.
- Geometry is deliberately not collected at perceive time; it is resolved fresh at act time (`collect.rs:26-29`; `act.rs:13-23`).
- One full collection per tab at a time via a perception slot (`embedded.rs:151-160`; `shared_state.rs:25,91`).

### 4.5 Actuation and verification

- `act()` dispatches 16 action kinds (`act.rs:71-104`): click/doubleClick/hover, type, press, keyboard chord, scroll, select, check, radio, slider, setDate, upload, drag, point.
- Closed loop is identify → fresh geometry → CDP input dispatch → settle → re-perceive → `outcome::verify` (`act.rs:1-40`). Refusal codes keep the worker dialect (`STALE_PAGE`, `ELEMENT_NOT_OBSCURED`, `VERIFY_FAILED`, …).
- Credential check at type time is re-done here (defence in depth, `act.rs:32-39`).
- Keyboard fence (`chord_policy.rs:1-80`): explicit allow-list of single keys/chords, denied browser-chrome shortcuts by name (`Ctrl+W`, `Ctrl+T`, …), reason per refusal.
- Visible "ghost cursor": moves the real pointer inside the hosted window, with DPI conversion and hard refusal when the human owns the tab (`cursor.rs:1-70`).

### 4.6 Runtime manager, ownership and policy gates

- `BrowserRuntimeManager` (`runtime/types.rs:76-107`) owns status, download maps, authorization bindings, the per-tab model cache, per-tab owners, one embedded session id, last human sequence, and research sessions.
- `request_embedded` (`runtime/dispatch.rs:5-85`): waits for CDP if the window is visible but not live; applies human takeover before the gate; arms the agent suppression window; `gate_command`; raises a scoped CDP admission floor for user-origin commands; mints request/session ids; dispatches; post-processes.
- `gate_command` (`runtime/policy.rs:8-130+`): URL validation for navigation/download, key-spec validation, scroll bounds, perception level/intent, mandatory `pageStateId` for ref-taking actions, upload pre-validation, credential field check for `type`, and one-time authorization-token binding to action/target.
- Ownership model (`interaction.rs:1-90`): human-vs-agent attribution as a pure state machine; agent suppression window 750 ms, promotion debounce 1 s, incidental signals (scroll/hover) never promote.
- Native input observer (`native_input.rs:1-90`): `WH_MOUSE_LL` + `WH_KEYBOARD_LL` hooks, because cross-process `SetWindowSubclass` cannot work; attributes only events on the hosted Chromium HWND/PID.
- CDP priority scheduler (`dispatch.rs:1-100`): `Stop > User > Actuation > Navigation > Perception`, with an out-of-band cancellation atomic so Stop is instant.

### 4.7 Downloads, uploads, path policy

- Download root: `%APPDATA%/Octavius/browser-downloads` (`downloads.rs:6-19`).
- Inbound fence (`path_policy.rs:1-58`): canonicalised containment, extension must be in the media registry (`ner_decoder::formats::all_extensions()` + `pdf`), non-empty, ≤ 2 GiB. Executables/archives rejected (test `path_policy.rs:112-127`).
- Arrival detection by directory snapshot + mtime because the embedded CDP transport is request/response; `.crdownload` files are never imported (`downloads.rs:60-126`).
- Outbound fence (`upload_policy.rs:1-110`): separate 13-extension list, 200 MB cap, min 1 byte, content-signature check against declared extension, canonicalised containment. Distinct `UPLOAD_*` codes.

### 4.8 Research automation

- Budget ledger (`research_budget.rs:1-107`): hard ceilings 20 sources / 30 pages / 8 tabs / 5 queries / 180 s, minimum 3 sources for "present"; the media-web budget raises the minimum to 10 **distinct domains** so coverage cannot be padded by one gallery. Counts are runtime-owned, never accepted from the model.
- Session (`research_session.rs:1-35`): task-id-keyed state with no count setters; leads vs sources; domains inspected/blocked; outcomes trail; discovery history; persistent tabs; anti-loop streak; optional asset goal.
- Start (`research_start.rs:1-38`): deterministic "ghost user" recipe — ensure host, open/reuse research tab, engine HOME, perceive, click search box, type, submit, poll results, extract cards + ledger. Tab stays open on every path.
- Scoring (`research_scoring.rs:1-41`): deterministic eligibility + ranking over `MediaCandidate`; unknown evidence is neutral, never negative; no browser activity inside the sort.
- Discovery/expand/resume/acquire/fulfill live in `research_{expand,resume,acquisition,fulfillment,scan,candidates}.rs` and `acquisition_{engine,registrar,validate}.rs` (not read in depth), exposed through 9 research commands.

### 4.9 Platform status

- Browser hosting is **Windows-only** in production: `chromium_host` Win32 paths are `#[cfg(windows)]` (69 `cfg(windows)` sites across 10 browser files); non-Windows gets stubs/fallbacks (`host/imp/stub.rs:14-162` is test-only, but lifecycle has non-Windows fallbacks at `lifecycle.rs:224-225, 466-494`). The Tauri product itself targets Windows (WebView2 offline installer).

---

## 5. AI Gateway architecture & security

### 5.1 Boundary and providers

- `ai/mod.rs:1-6` exposes credentials, gateway, providers, security, streaming, trace.
- Provider presets (`providers.rs:16-41`): opencode, openrouter, openai, ollama (loopback HTTP), anthropic, google (OpenAI-compatible endpoint), plus `custom`.
- Endpoint resolution (`providers.rs:121-158`): known presets must use their exact base URL (normalized by shape, not bytes) to prevent an open relay; `custom` must pass URL validation. All requests are `POST {base}/chat/completions` and optional `GET {base}/models`.
- Capability matrix (`providers.rs:50-78`): only `stream_usage` is enforced today (adds `stream_options.include_usage` for openai/openrouter/opencode).

### 5.2 Credential vault

- `CredentialStore` keeps the ONE LLM credential in memory (`Zeroizing<String>`) and optionally in the OS credential store via `keyring` (`credentials.rs:1-18, 40-52`). `windows-native` keyring feature is required to avoid the in-memory mock (Cargo.toml:55-58).
- `AiStatus` exposes only `{connected, provider, model, persisted}` (`credentials.rs:31-38`); there is no API returning a secret (`1-18`).
- Persistence is opt-in per configure; an empty key with `persist=true` promotes the in-memory secret to the vault (`credentials.rs:67-121`).
- A non-secret `llm/active` marker (provider + model) lets a fresh boot report Connected without loading the secret; the key lazy-loads on first use (`credentials.rs:15-18, 123-173, 201-228`).
- `activate_provider` switches provider/model without retyping a key; it rewrites the marker only when a persisted credential exists (`credentials.rs:230-281`).
- Service namespace (`service/{name}`, e.g. Pexels) shares the vault infrastructure but never the LLM secret (`credentials.rs:12-14, 283-322`).
- `AiGatewayState` adds stream cancel flags and pre-registration cancels with a 300 s TTL (`credentials.rs:325-338`).

### 5.3 Transport security

- Secret redaction on every string leaving the gateway: Bearer tokens, `sk-/pk-/rk-/org-/AI-/api-` keys ≥16 chars, `?api_key=`/`?apiKey=` query values; idempotent and Unicode-safe (`ai/security.rs:1-91`, regression tests at 166-239).
- URL validation: HTTPS required except loopback HTTP; embedded credentials and non-HTTP schemes rejected (`security.rs:99-119`).
- Request validation (`gateway/http.rs:28-59`): non-empty model/messages; whole request (messages + tools) capped at 8 MiB; caller headers may not override `authorization`, `proxy-authorization`, `cookie`, `host`, `content-length` (`http.rs:11-16`).
- Only the gateway attaches the bearer secret (`generate.rs:21-36`; `discover.rs:18-27`).
- Status-aware retry (`http.rs:112-145`): never after a semantic delta was emitted; 429 honors capped `Retry-After` (≤60 s) with ≤2 retries; 502/503/529 and transport errors retry once; 400/401/403/404 never.
- Error categories (`http.rs:88-99`): auth/model/ratelimit/provider; 5xx is *not* presented as a rate limit.
- Cancel-cooperative backoff sleeps (`http.rs:156-167`).

### 5.4 Streaming, probing and tracing

- SSE parsing into normalized `GatewayEvent`s: TextDelta, Reasoning, ToolCallDelta, Usage, Error (with code/status/retry-after), Done (`streaming.rs:10-49`).
- Streaming sink (`gateway/stream_sink.rs:18-90+`) emits a one-line always-on trace per stream (run/req/gen/bytes/usage) and optional full bodies under `OCTAVIUS_AI_DEBUG=1`.
- Connection test and two-turn agent-path probe (`discover.rs:57-80+`; `probe.rs:1-70+`) with per-step verdicts (stream, tool_call, tool_exec, round_trip, final_text) surfaced as `ProbeReport` (`gateway/types.rs:142-168`).
- Trace sink (`trace.rs`): file-backed `%LOCALAPPDATA%/studio.octavius.editor/logs/ai-trace.log`, 8 MiB rotation with one generation, bounded 4096-entry queue drained by a writer thread, shed-with-warning on saturation, redaction before write, webview-sourced lines in the same file (`trace.rs:1-19, 30-46, 103-167, 200-255`). Tests pin non-blocking behavior and Unicode safety.

### 5.5 What the UI actually gets

Twelve AI commands (Section 3) expose status/configure/clear/generate/stream/cancel/discover/test/probe/trace/activate. Secrets never cross the IPC boundary; streaming events travel over a Tauri `Channel<GatewayEvent>` (`commands/ai_cmd.rs:38-45`).

---

## 6. Lifecycle, shutdown, crash handling

### 6.1 Startup

- Staged probe with monotonic stage list and per-process log in `%TEMP%/octavius-startup-<pid>.log` (`startup_probe.rs:22-45, 91-150`).
- Watchdog: 120 s default, `OCTAVIUS_STARTUP_TIMEOUT_SECS` override (`app.rs:770-779`); on timeout it always logs, and shows a native dialog **only** if a window was already shown (`startup_probe.rs:169-210`; `app.rs:783-793`, blocking `blocking_show`).
- Panic hook chains to the previous hook and logs payload + location (`startup_probe.rs:212-228`).

### 6.2 Shutdown

- `WindowEvent::CloseRequested` (app.rs:658-692): detach preview wgpu surface before HWND/device, `ner_gpu::mark_shutdown`, end historical preview, detach frame stream, with phase timings on unbuffered stderr.
- `RunEvent::ExitRequested` (app.rs:709-742): prevents exit once, then asynchronously requests shutdown on the coordinator, shuts preview render, cancels export tokens, stops playback, shuts the recovery session, awaits `supervisor.shutdown_async(5 s)`, marks GPU shutdown, and calls `handle.exit(0|1)`.
- `RunEvent::Exit` (app.rs:743-764): idempotent shutdown request, preview render shutdown, playback stop, and clears the hardware-decoder crash marker only if this session armed it.
- `ShutdownCoordinator` (`process_lifecycle.rs:173-227`): shutdown flag + supervised work with panic capture.
- `WorkerSupervisor` (`process_lifecycle.rs:321-526`): lock-serialized `Running → Stopping → Stopped` admission, named thread/task/child tracking, cancellation token, bounded non-detaching join, timeout returns survivors and stays retryable, `abandon`, and `shutdown_blocking` refuses inside a Tokio runtime.

### 6.3 Child processes and crash policy

- FFmpeg children: Windows job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, one intentionally leaked job handle for process lifetime (`process_lifecycle.rs:108-171`), assigned at `commands/media.rs:92`.
- Staging-file recovery: on boot, sweep every project's assets dir and remove `.ingest-*` staging files only when the embedded PID is gone (`process_lifecycle.rs:57-106`; `pid_is_alive` at 28-50).
- Hardware-decoder crash marker: a marker left by an abnormal termination demotes hardware decoders for the next launch; clean `RunEvent::Exit` clears it (`app.rs:511-554, 696-701, 743-764`).
- GStreamer runs in-process; its plugin scanner is a child executable resolved from the pinned runtime (`gstreamer_runtime.rs:13-20`).
- **Browser child is not job-assigned** and is not destroyed on app exit (only the explicit command destroys it); its survival after parent exit is unverified (Section 9).

### 6.4 Resource governor / telemetry

- Governor (`resource_governor.rs:1-258`): always-on 500 ms thread; reads machine headroom (`GlobalMemoryStatusEx` via telemetry), publishes it into the pressure latch, reclaims on tier change and at most every 4 s while Elevated/Critical. Test lever is triple-guarded (`OCTAVIUS_ALLOW_TEST_LEVERS=1`, debug-only, loud).
- Telemetry (`resource_telemetry.rs:1-140`): opt-in via `OCTAVIUS_RESOURCE_TELEMETRY`, 500 ms sampling into a 2048-sample ring (~17 min), CPU/GPU/RAM/children, unsupported counters reported as unavailable rather than invented. PDH-backed GPU counters live in `resource_telemetry_pdh.rs`.

---

## 7. Media providers, search, slots, mask tracking

- Media providers (`media_providers.rs:1-67`): one cache of opaque provider key → live `FrameProvider`; sources resolved through `octavius_media::resolve_media_source` **and** project-scoped asset resolution; providers opened outside store locks; failures memoized; evicted when unreferenced; foreign-project sources refused with a typed error.
- Slot allocation (`media_providers/slots.rs:1-90`): provider identity per clip, cursor sharing decided by the shared `ner_evaluation::cursor_slots` rule so preview and export cannot drift; transitions force distinct cursors.
- Stock media search (`media_search.rs:1-140`): native Pexels adapter, TS `MediaResult`-compatible wire shape, transient per-call API key, query boilerplate cleaning; keyless discovery is browser-first research instead.
- Media commands (`commands/browser_cmd/media.rs:1-116`): `octavius_web_search` (browser-grounded DDG/Bing), `octavius_media_search` (Pexels API only), `octavius_media_fetch` (stage HTTPS download → hash → import).
- Slot metrics (`media_slot_metrics.rs:1-120`): observational WAIT/HOLD rings for import/blob-finish/thumbnail/audio-extract lanes plus timeline milestones.
- Mask tracking (`mask_tracking.rs:1-40`): vendored donor tracker over decoded frames; per-frame affine composed into six numeric keyframe tracks in element-fraction space; honest stop on tracking loss.

---

## 8. Defects, stubs, dead code, documentation drift

1. **Documentation drift — WebView2/CEF vocabulary over a Chromium implementation.** 147 "WebView2" and 9 "CEF" mentions remain in `src/browser` comments while the substrate is packaged Chromium. Examples: `host/facade.rs:12-14` ("WebView2 COM objects live in UI-thread-local storage"), `region.rs:50-53` ("live in the WebView2 controller"), `commands/browser_cmd/control.rs:19-25, 397-399`, `embedded.rs:151-155`, `collect.rs:101-103`, `ai/trace.rs:130-137`. This is not cosmetic: it mis-describes the threading model and the lifecycle to future maintainers.
2. **Source encoding corruption.** 39 Rust files contain mojibake (`Ã…`) or U+FFFD replacement characters, e.g. `lib.rs:1-4`, `commands/ai_cmd.rs:5`, `commands/browser_cmd/control.rs:19`, `browser/dispatch.rs:60`. Comments only; no runtime effect observed, but it destroys documentation and hides intended text.
3. **Browser teardown gap at exit.** No shutdown path calls `BrowserHost::destroy`; the only caller is `commands/browser_cmd/host.rs:196`. The Chromium child is not assigned to the kill-on-close job (only FFmpeg is, `commands/media.rs:92`), and `BrowserProc::drop` merely closes the handle (`chromium_host/types.rs:92-100`). Whether Chromium exits when its hosted parent HWND is destroyed on process exit is **unverified**.
4. **No single-instance guard.** No `tauri-plugin-single-instance` (Cargo.toml, app.rs:444-448), while the Chromium profile is a fixed per-AppData directory (`win32_e2e.rs:47-53`). Two shells would target the same profile; Chromium's own singleton forwarding then likely defeats the second host. Behavior unverified.
5. **Test-only duplicate host implementation.** `host.rs:9-12` compiles `host/imp` and `host/tests` only under `cfg(test)`; `host/imp/windows_imp/*` is ~120 KB of a second Windows host implementation (events sync, lifecycle, placement, tabs, win32, UI thread) that never ships. It is either a valuable test harness or dead weight; its relationship to `chromium_host` needs an owner's answer.
6. **Runtime version report is a constant.** `octavius_browser_host_runtime_version` → `runtime_version()` returns `"chromium-cdp"` (`shared_state.rs:229-231`), despite the command docs describing a WebView2 runtime discriminator (`commands/browser_cmd/host.rs:200-208`). It proves nothing about the installed browser build.
7. **VCS switch contradiction.** `VCS_ENABLED = false` (`state/core.rs:44`) under a comment saying it is enabled in release and test, while 34 VCS commands are registered (app.rs:17-70).
8. **Stub inventory.** The only explicit stub file is `browser/host/imp/stub.rs` (non-Windows, test-only, returns "the embedded browser is Windows-only"). No production `stub.rs` was found elsewhere.
9. **Doubled cfg attributes** at `app.rs:30-31` and `app.rs:98-99`.
10. **Platform gap.** Browser hosting/embedding is Windows-only; non-Windows paths exist but are partial fallbacks (e.g., `lifecycle.rs:466-494` spawns without window embedding).

---

## 9. Test evidence

Measured by counting test attributes in source (not executed here):

- `apps/desktop/src-tauri/src`: **1,381** `#[test]`/`#[tokio::test]` attributes.
  - `browser/` **625**, `src/tests/` **315**, `preview_pipeline/` 74, `ai/` **71**, `media_providers/` 45, `commands/` 44, `monitor_presentation/` 28, `preview_render/` 22, `preview_diag.rs` 18, `state/` 16, `frame_stream.rs` 13, `research.rs` 12, plus smaller modules.
- Named suites worth citing: `browser/chromium_host/tests.rs` (20), `browser/runtime/tests.rs` (20), `browser/host/tests/*` (23), `ai/gateway/tests.rs` (21), `src/tests/browser_perception_tests.rs` (16), plus media-provider failure/path-isolation/slot/video suites.
- Integration tests (`apps/desktop/src-tauri/tests/`): `smoke_browser.rs` (real Chromium CDP smoke, opt-in `OCTAVIUS_BROWSER_SMOKE=1`), `smoke_startup.rs`, `asset_protocol_scope.rs`, `gstreamer_preview_integration.rs`, `loader_probe.rs`.
- Classification: **tests present and extensive; none executed in this inspection** (no builds allowed). Passing tests were not verified.

---

## 10. Open questions

1. Does the owned Chromium process exit when the Tauri shell exits (window-destroy side effect), or does it leak? No code in the exit path terminates it.
2. What is the intended multi-instance behavior given the shared `chromium-profile` and no single-instance plugin?
3. Is `browser/host/imp/windows_imp` still maintained as a test harness, or is it stale WebView2-era code kept alive by tests?
4. Why does `runtime_version()` return a constant, and where is the real Chromium build identity surfaced (the diagnostics snapshot has `browser_version` from CDP `/json/version`)?
5. How complete is `commands/browser_cmd/research_acquisition.rs` (36 KB) and the acquisition pipeline (`acquisition_engine/registrar/validate`)? Not read in depth.
6. How does authorization-token issuance/consumption work end-to-end (`octavius_browser_authorize` → `gate_command` binding)? Only the consumption side was read.
7. Is the non-Windows browser path intended to be supported at all, or is it test scaffolding?
8. Does the dev CSP (`script-src 'unsafe-inline'`, `connect-src https:`/`ws://localhost:3001`) ever ship? It is the default `tauri.conf.json`; the prod override must be applied by the packaging script (not verified here).
9. Are the 112 `cfg(not(test))`-gated commands covered by any IPC test, or only their test-build subset?
10. Why is the browser source comment vocabulary still WebView2/CEF after the Chromium cutover? If the cutover is recent, this may be planned cleanup; if not, it is unaddressed debt.
