# Shell IPC / Security Investigation (delegated deep review, spot-checked by lead)

**Scope:** `apps/desktop/src-tauri/src/{app,lib,main,commands,state,media_fetch,browser,ai,html_dom,error_envelope,process_lifecycle}`, `tauri.conf.json`, capabilities, TS invoke side.
**Method:** read-only source trace, cross-checked against Tauri 2.11.5 crate source in the local registry. Lead re-checked the SSRF fetch path.

## Measured IPC surface
| Metric | Value |
|---|---|
| Unique commands registered in `generate_handler!` (`app.rs:15-408`) | **275** |
| `#[tauri::command]` definitions in shell | **275** (0 unregistered, 0 unregistered-but-defined, 0 duplicates) - independently cross-checked by the lead |
| `#[cfg(not(test))]`-gated commands | 115 (headless harness reaches 160) |
| Sync commands (main thread) / async | 165 / 110 |
| Literal `invoke("octavius_...")` in editor-ui | 193 unique (217 sites) |
| Registered commands never mentioned in editor-ui/src | 56 |
| AppState fields (`state/core.rs:55-403`) | **72** (Readme says 54) |

## Specific verifications
| Claim | Verdict | Evidence |
|---|---|---|
| D-39 SSRF literal-IP-only | **CONFIRMED and worse** | `media_fetch.rs:17-48` checks the host only when it parses as an IP literal; `fetch_to_file` (`:147-160`) sends (following redirects) then validates only the final URL; `hardened_fetch_client` (`:77-91`) has **no caller** (lead confirmed); `acquisition_engine.rs:246-255` never validates the final URL; browser navigation fence is string-prefix based and misses IPv4-mapped IPv6, `[::]`, ULA/link-local, `100.64/10`, numeric IPv4 and DNS-name bypasses. |
| D-40 CSP/asset scopes | **CONFIRMED, path-resolution correction** | `tauri.conf.json:23-36`: `script-src 'unsafe-eval' 'unsafe-inline'`, `connect-src https:`, `frame-src https:`, asset scopes over user media dirs. In Tauri `$APPDATA` = app_data_dir (identifier included), so `$APPDATA/studio.octavius.editor/**` resolves to a doubled nonexistent path, and `$APPDATA/Octavius/**` does not cover the real `%APPDATA%\Octavius\browser-downloads`. `fs:default` is granted though the UI never uses the fs plugin; it grants recursive read of app-data dirs (Chromium profile, projects, recovery, AI trace). |
| D-32 shell shutdown | **CONFIRMED** | `RunEvent::Exit` clears the decode marker only (`app.rs:683-700`); coordinator only in its test; no preview service shutdown; Chromium teardown only via an explicit destroy command with no caller; only one job-object assignment (`commands/media.rs:92`). |
| D-27 VCS kill-switch | **CONFIRMED with correction** | One Rust constant (`state/core.rs:46`) plus its TS copy (`native-vcs-client.ts:29`). Recovery commands are functional in Rust (exempt from `ensure_vcs_engine`) but gated by the TS client. |

## Other confirmed defects (high confidence)
1. Heavy work in 165 sync IPC commands on the main thread (examples: full WAV decode, browser search over CDP, project file read+parse, preview RGBA→base64, scope computation).
2. Browser diagnostics holds the host lock across CDP probes with multi-second timeouts on the main thread.
3. Matte tracking ONNX inference inline on the async runtime, and `let _ = stager.finish(...)` swallows promotion failure → command returns Ok with no matte staged.
4. Mask segment/refine inference inline / unbounded on the main thread.
5. AI gateway provider responses unbounded (`response.text()`, `.json()`, SSE line buffer) while request size is capped; an endless SSE line grows without bound.
6. Browser `ensure` has no single-flight guard; two callers can spawn two Chromiums and the first is overwritten (drop closes only the handle).
7. AI stream channel send errors swallowed → provider stream consumed to completion after the webview is gone.
8. VCS conflict response serialization failure yields `null` partial project (`unwrap_or_default`).
9. `octavius_project_hydrate` skips the publication gate used by file load/recovery.
10. AI clear takes the vault lock twice.
11. VCS change notifications duplicated (module-level listener + per-call notify vs 16 Rust emits).
12. `octavius_ai_trace` lets the renderer write arbitrary lines into the AI trace log (redacted, rotated).
13. Browser authorization map never pruned.
14. Blob upload `.part` staging files never swept after a crash.
15. No navigation guard on the main webview (ACL blocks IPC from remote origin, verified in Tauri source; `frame-src https:` still permits remote iframes).
16. Production browser substrate is Chromium/CDP; the WebView2 host implementation is `#[cfg(test)]` while docs describe the old design.

## Verified non-issues
- `session.open` ignores renderer-supplied `cdp_url`/`download_path` (inert).
- Upload paths are validated against the download root before use.
- Project I/O uses single-use, TTL-bound, operation-bound tokens; export destinations are Rust-owned.
- Secrets use `Zeroizing` + OS keyring with redaction tests.

## Unverifiable here
Lock-order safety (72 mutexes; static reading only, no deadlock proven), Chromium orphan survival after exit, SSRF exploitability against a live service, cookie decryptability, 60 s JS invoke timeout on long commands, exact listener multiplicity at runtime.
