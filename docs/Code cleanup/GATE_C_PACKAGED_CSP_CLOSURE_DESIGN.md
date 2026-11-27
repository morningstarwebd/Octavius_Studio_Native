# Gate C — packaged WebView and strict-CSP closure design

**Status: DESIGN ONLY — awaiting review. No build, install or launch was
performed.** Scope: P0-8, currently BLOCKED. A configuration gate is explicitly
not a substitute for a packaged WebView smoke test.

## 1. Required build commands

1. `pnpm --dir apps/editor-ui build:tauri`
   - `package.json:10` → `node scripts/build-tauri.mjs`.
   - On Windows the script runs `pnpm build` via `cmd.exe`
     (`build-tauri.mjs:11-16`), where `build` = `tsc -p ../../connector/tsconfig.json && next build` (`package.json:9`).
   - `:17` throws if `.next/server/app/index.html` is absent; `:18-22` recreates
     `out/` and copies `.next/static → out/_next/static`, the prerendered HTML →
     `out/index.html`, and `public/` → `out/`; `:23-26` optional `edit.html`.
2. `pnpm --dir apps/desktop tauri build --config src-tauri/tauri.prod.conf.json`
   (`verify/production-csp-gate.mjs:5-6`; `IMPLEMENTATION_PROGRESS.md:429`).
   - Ensure Rust bin is on PATH first: `$env:PATH = "C:\Users\jishu\.cargo\bin;" + $env:PATH`
     (`docs/60_RELEASE/release/PACKAGING_BUILD_HANDOFF.md:15`).
   - Note `tauri.conf.json:10` `beforeBuildCommand` also runs `build:tauri`, so
     `tauri build` regenerates `out/`; Tauri deep-merges the override config —
     **the merge has not been runtime-verified**.
   - Do **not** use `packaging/scripts/build-release.ps1`: it targets a
     nonexistent `OctaviusStudio` bin (`build-release.ps1:17-21` vs
     `apps/desktop/src-tauri/Cargo.toml:11-13`).

## 2. Build prerequisites

- `node v24.12.0`, `pnpm 10.30.2` (verified earlier).
- `LIBCLANG_PATH` with `libclang.dll` — present at
  `C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native`
  (stable) and at the env-reported temp path; `CARGO_TARGET_DIR=D:\octavius-tauri-target`.
- `build.rs:158-224` verifies `browser-runtime/manifest.json` and every required
  file (307 files / 443 MB; Chromium pin 157.0.8090.0). `build.rs:241-299`
  verifies FFmpeg 9.0.2 binaries by SHA-256 (3 files / 201 MB). Do not use the
  `OCTAVIUS_SKIP_*` bypasses — they would weaken the build gate.
- Windows SDK `rc.exe` (`build.rs:136-152`; missing only warns).
- WebView2 runtime 158.0.4370.33 installed (`docs/70_ULTIMATE_STRESS_TEST/01_PLAN/ENVIRONMENT.md:14`);
  bundle uses `webviewInstallMode: offlineInstaller` (`tauri.conf.json:48-50`).
- No release profile in the shell `Cargo.toml` (`:147-153` workspace root only);
  default opt-level 3, codegen-units 16, no LTO/strip.

## 3. Expected output directories

- `apps/editor-ui/out/` with `index.html`, `_next/static/`, `public/` assets.
- `D:\octavius-tauri-target\release\octavius-tauri-shell.exe`.
- `D:\octavius-tauri-target\release\bundle\msi\Octavius Studio_0.1.0_x64_en-US.msi`
  and `…\nsis\Octavius Studio_0.1.0_x64-setup.exe` (historical sizes: MSI 549 MB,
  NSIS 465 MB, exe 95 MB — `PACKAGING_BUILD_HANDOFF.md:28-30`).
- Bundled `browser/` and `ffmpeg-9.0.2-essentials_build/bin/{ffmpeg,ffprobe}.exe`.
- Currently: no `out/`, `.next` has only `dev/`, and no `release/bundle/` exists.

## 4. How CSP is enforced

- Base `tauri.conf.json:23` is permissive (`unsafe-eval`, inline scripts,
  wildcard `https:` connect, `wss:`, dev `ws://localhost:3000`, remote frames).
- Strict override `tauri.prod.conf.json:5`: no `unsafe-eval`/inline scripts;
  `connect-src` limited to self/IPC/asset/`https://api.pexels.com`;
  `frame-src 'self'`; `frame-ancestors 'none'`; `form-action 'none'`.
- Tauri injects the resolved CSP into the WebView at startup; the base packaged
  build would **not** be strict. Gate C must prove `--config` actually took
  effect, e.g. by inspecting the built HTML's CSP meta and runtime behaviour.
- Known risk the config gate cannot catch: strict `media-src` omits `https:`, so
  remote Pexels CDN video previews (`pexels.ts:147,149`) are likely blocked;
  `img-src https:` still allows thumbnails. Same-origin `/api/pexels*` calls are
  absent from `out/` (`PACKAGING_DELIVERY_INVESTIGATION.md:41-52`) — distinguish
  those failures from CSP.

## 5. How CSP violations will be observed

1. First attempt the documented dev-style CDP route on the **packaged exe**:
   `$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'`,
   then `Invoke-RestMethod http://127.0.0.1:9222/json`.
2. If exposed, attach to the existing editor target (adapt
   `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/tools/cdp-client.mjs:7-60`,
   which currently opens a *new* tab via `/json/new`), enable `Runtime`/`Log`/
   `Network` **before reload**, and collect `Runtime.consoleAPICalled`,
   `Runtime.exceptionThrown`, `Log.entryAdded` and `securitypolicyviolation`
   events (via `Page.addScriptToEvaluateOnNewDocument`) during all smoke steps.
3. **Documented blocker:** `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_DIAGNOSIS_FINAL_REPORT.md:144`
   records two failed attempts to expose CDP from the packaged binary; only
   `tauri dev` WebView2 exposed it. If the endpoint is again unavailable, no
   in-repo facility can observe packaged-WebView violations. Possible remedies
   (Tauri `additionalBrowserArgs`, or a temporary
   `securitypolicyviolation` listener + diagnostic command) all require source
   changes to the frozen tree and a second release build — they need explicit
   approval. Otherwise report **unverifiable**, never PASS.
4. Static inspection of `out/index.html` for an injected CSP meta is supporting
   evidence only, not runtime proof.

## 6. Required smoke-test interactions (under strict CSP)

1. Startup: window renders; `!!window.__TAURI_INTERNALS__` true
   (`native-event-bridge.ts:62-81`); boot ping `octavius_ping`
   (`native-event-bridge.ts:113-133`); zero CSP console errors.
2. Asset loading: `_next/static` chunks, fonts, `public/` images, local media
   through `convertFileSrc` / `http://asset.localhost` (`native-asset-url.ts:13-14,23,42-43,85-90`);
   confirm hydration of the prerendered HTML
   (explicitly unverified at `PACKAGING_DELIVERY_INVESTIGATION.md:67-68`).
3. IPC canaries: `octavius_assets_init`, `octavius_dispatch`,
   `octavius_render_frame`, `octavius_export_capabilities` — these previously
   timed out in dev (`docs/DESKTOP_E2E_VERIFICATION.md:21,34`).
4. Project I/O: `octavius_project_io_begin`, `save`, `save_current`, `load`,
   `new`, `get`, `hydrate` (`native-persistence-client.ts:104-126`). Native dialogs
   need a human; CDP cannot drive them.
5. Export: `octavius_export_start`, `status`, `cancel`; `octavius_export_save`
   only if a dialog operator is available.
6. Remote resources: Pexels search via `https://api.pexels.com`
   (`pexels.ts:85-91`, needs API key), remote thumbnail images; explicitly note
   any blocked remote video preview as a strict-CSP finding, not a flake.

## 7. Memory, disk, concurrency

- Point-in-time: ~1.49 GB free RAM of 8.03 GB; C: 31.57 GB free; D: 71.31 GB free.
  `D:\octavius-tauri-target` is 19.27 GB (release subtree 2.56 GB, no bundle).
- External `cargo` processes were running during investigation and must not be
  killed. Before any build: ensure no cargo/rustc builds are in flight, use
  serial builds (`-j 1`), and reuse the stabilization flags recorded for this
  host (`CARGO_INCREMENTAL=0`, `-Zthreads=1`, `-C debuginfo=0`) where applicable.
- Historical `cargo check --release` ≈7 min; full release link + WiX/NSIS bundle
  is materially heavier (`BENCHMARK_NOTES.md:49`). With ~1.5 GB free RAM this is
  the dominant risk: if insufficient, **stop and retain BLOCKED** — do not
  destabilize the environment.
- A browser-runtime pin check and FFmpeg SHA check run on every build; do not
  bypass them to save time.

## 8. Failure recovery and cleanup

- Generated paths are gitignored: `.next/` (`.gitignore:14`), `out/` (`:15`),
  `target/` (`:186`), `dist/` (`:190`), logs (`:62`).
- The working tree is frozen and dirty (828 porcelain entries at assessment;
  Cargo.lock SHA-256 `7CA31B92…4B5A`, pre-existing diff 34/0). Snapshot and
  restore `apps/desktop/src-tauri/Cargo.lock` byte-for-byte after every cargo
  invocation; write logs to `%TEMP%`, not new repo files; never clean with git.
- Failed `pnpm build` leaves partial `.next`/connector `dist` (ignored);
  `build-tauri.mjs:18` deletes `out/` at start, so a mid-copy failure leaves a
  partial ignored `out/`. Failed `tauri build` leaves partial `release/bundle`.
  These may be removed only if created by this gate.

## 9. Exact acceptance criteria

Gate C closes only when all of the following are demonstrated:
1. `pnpm --dir apps/editor-ui build:tauri` exit 0 and `out/index.html` exists.
2. `tauri build` with `tauri.prod.conf.json` exit 0 and the packaged exe/MSI/NSIS
   exist.
3. Packaged application actually launched, WebView initialized, and strict CSP
   confirmed in effect (not merely present in JSON).
4. Startup, asset load, IPC canaries and at least one editor workflow succeed.
5. CSP violations / blocked requests observed and recorded; no unexpected
   violation in the exercised flows; permitted resources still work, or a
   concrete CSP regression is reported.
6. Evidence (exact commands, exit codes, logs, screenshots if possible) stored in
   `%TEMP%` and summarized in the ledger.
7. Windows-only result is labelled as such — no cross-platform claim.

If any step is blocked, retain P0-8 **BLOCKED** with the exact failing command,
exit code and limitation. No development-mode test, frontend typecheck, or
configuration unit test may be substituted.
