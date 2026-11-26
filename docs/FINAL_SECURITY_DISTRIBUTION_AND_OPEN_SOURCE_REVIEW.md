# FINAL Review — Security, Safe Distribution, Safe Source Ship, and Open Sourcing

**Date:** 2026-11-26 · **Read-only static review. No source modified, no app executed.**

This document replaces the two earlier audits. It is written in two layers:
1. **Plain language** — what this means for a developer new to the project and for a customer.
2. **Evidence** — exact `file:line` and verbatim snippets, so you can check every claim yourself.

---

## 1. What we are actually building (plain language)

Imagine a video editor that first lived in a web browser. The interface — buttons, timeline, panels — is the product. We did **not** want to rebuild that interface. So we:

- kept the web interface (`apps/editor-ui`, Next.js/React) exactly as it is;
- put it inside a desktop window using **Tauri** (`apps/desktop/src-tauri`), which is a shell that shows web pages but can also call native Rust code;
- moved the real work — project state, saving, playback, effects — into a **Rust engine** (`rust/engine`);
- added a **render/export engine** (`rust/export`), an **AI gateway** that stores API keys in the operating system's secure vault, and an **owned Chromium browser** for research tasks;
- started a **version control feature** for projects — like GitHub, but for editor timelines — so users could save versions, branch and merge. **You told me it is incomplete and caused trouble, so it is switched off for now.**

The goal is: **compile this into an installer, give it to customers, and make sure nobody can break into it, break the user's project, or abuse the user's machine.** You also asked whether people could reverse engineer the shipped source code, and whether the whole repository can be open sourced.

**Key fact you gave me that changed the analysis:** VCS is a *future* feature, disabled. So its internal bugs are not blockers for this release — but the way it was disabled is itself a security problem (Section 4.1).

---

## 2. How this review was done — and why you can check it

Because you said you did not trust the first answer, this pass was built to **try to prove me wrong**:

- Skills used: **reverse-engineer-anything** (staged, evidence-backed investigation), **craft-anything** (brief → hypotheses → findings → handoff; Observed / Derived / Inferred; absence is not proof), **octavius-studio-engineering** (the repo's own fail-closed data-integrity rules).
- Four independent reviewers worked in parallel with different assignments: (1) **refute every earlier finding**, (2) **source-code recovery / reverse-engineering exposure**, (3) **secrets and open-source hygiene**, (4) **plain-language reliability**. All were told to modify nothing and cite exact lines.
- I then personally re-read every surprising or severe result. Below, "verified" means I read the exact source myself.

**Working-tree note:** the repo already had unrelated modified/untracked files, and more appeared during the review (`rust/engine/Cargo.lock`, `octavius-captions/...`, `whisper.rs`). None came from this review.

---

## 3. Cross-verification: what was right, what was wrong, what is new

| Earlier claim | Independent result | My own verification |
|---|---|---|
| Destructive recovery commands can delete arbitrary folders | **CONFIRMED** — no guard anywhere, commands registered | Verified `vcs.rs:527-546`, `app.rs:160-161`, `state/core.rs:439` |
| Export runtime WebSocket ignores token and Origin | **CONFIRMED** — `is_allowed_origin` has zero call sites; compiler warning "function is never used" in build logs | Verified `session.rs:56-58`, `server.rs:85-99` |
| `job_id` and ZIP entry names are raw caller strings | **CONFIRMED**; CORS sub-claim **REFUTED** (disallowed origins are not granted cross-origin reads) | Verified `job.rs:103-109`, `package_job.rs:88-91,206-220` |
| Permissive CSP + broad asset scope | **CONFIRMED** | Verified `tauri.conf.json:23-35` |
| 249 IPC commands bypass capability ACL | **QUALIFIED** — pattern confirmed, count is ~256–257, not 249 | Counted 257 unique `octavius_*` tokens in `app.rs` |
| AI `custom` base_url receives vault secret | **CONFIRMED** (needs a configured custom credential) | Verified `providers.rs:129-139`, `security.rs:102-117`, `discover.rs:21-22` |
| No signing/updater | **QUALIFIED** — in scope confirmed; `packaging/` excluded so external signing is Unknown | Verified `tauri.conf.json:38-51` |
| **Next API routes ship in the app** | **REFUTED** — build script copies only static output; no Node server in the bundle | Verified `scripts/build-tauri.mjs:13-25`; `out/` has no `/api/` files. Source routes are still unguarded for dev/self-hosted use. |
| **`?nativeAuthority=0` switches production mode** | **REFUTED** — file is 23 lines; no such flag exists | Verified `native-authority.ts` and `git grep nativeAuthority` → no hits |
| Audio effect edits are TS-only | **CONFIRMED** (mechanism), stale line numbers corrected | Verified `audio-track-ops.ts:94-101` |
| CI gate red, vulnerable dependencies | **CONFIRMED** — gate re-run: 56 problems, exit 1; negative tests 30/30 | Verified myself |
| Unauthenticated CDP, missing release profile | **CONFIRMED** | Verified `process.rs:190-191`, desktop `Cargo.toml:151` |
| **NEW Critical:** arbitrary local file read via `manifest.bakes[].file` | **CONFIRMED** | Verified `package_job.rs:152-171,217-219`, `messages.rs:383-394` |
| **NEW blockers:** no root LICENSE; GPLv3 ffmpeg binaries tracked; real `.ts` source shipped in bundle | **CONFIRMED** | Verified `git ls-files`, `out/_next/static/media/*.ts` (5,767 bytes), stub `.map` (53 bytes) |

**Lesson from the corrections:** the earlier reports over-counted commands and cited stale flags. The current document uses only lines I re-read.

---

## 4. What must be fixed before distribution — ACTIVE security blockers

### 4.1 VCS "disabled" is not a real security boundary — CRITICAL
**Plain language:** Turning off a feature in the user interface does not remove it from the app. The app still exposes 35 version-control commands to any script running inside the window; only 30 of them check the "disabled" switch. Four recovery commands skip it, and two of those can delete files.

**Evidence (verified):** `state/core.rs:34` `pub const VCS_ENABLED: bool = false;`; `state/core.rs:439-440` the only native guard; `native-vcs-client.ts:29,37` a client-side no-op; `app.rs:137-170` registers 35 commands; `commands/vcs.rs:469,481,527,551` are the four ungated commands.

**Destructive code (verified):** `vcs.rs:527-546`:
```rust
let path = Path::new(&candidate_path);
if path.exists() { let _ = std::fs::remove_file(path); }
if let Some(parent) = path.parent() {
    if parent.exists() {
        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.filter_map(|e| e.ok()) { let _ = std::fs::remove_file(entry.path()); }
        }
        let _ = std::fs::remove_dir_all(parent);
    }
}
Ok(true)
```
Same at `:491-517`. No containment check, errors swallowed, success always returned.

**Fix (plain language):** accept a session **ID**, not a path; rebuild the path inside the app's own Recovery folder and verify it really is inside; delete only that one session; return real errors. Then remove the 35 VCS commands from the release build or gate them at registration (`generate_handler!`), so "disabled" is true at the boundary, not just in the UI.

### 4.2 Export runtime accepts commands from any local program — CRITICAL
**Plain language:** A separate helper program that renders exports listens on a local port and lets *any* program on the computer send it jobs — no password, no origin check. The code that would check origins exists but is never called (there is even a compiler warning about it).

**Evidence (verified):** `session.rs:56-58` `// LocalTrusted mode: accept all connections, ignore token`; `server.rs:49` defines `is_allowed_origin`, `server.rs:90` names the parameter `_allowed_origins`, `:92-93` says validation is "deferred to browser" (impossible for native sockets); `main.rs` CLI has no `--token`.

**Fix:** require a token in the first message, bind it to the connection, call the origin check server-side, remove LocalTrusted from release.

### 4.3 Arbitrary file read and file write through export jobs — CRITICAL / HIGH
**Plain language:** Job names and ZIP entry names supplied by the caller are used directly as file paths. A caller can make the app read a private file from the user's computer and put it into a downloadable ZIP, or write a rendered file somewhere it should not.

**Evidence (verified):**
- `job.rs:103-109` — `dir.join(format!("{}.mp4", job_id))` under `%TEMP%\native-export`.
- `package_job.rs:88-91` raw `packagePath`; `:206-220` raw value used as `zip.start_file(name, ...)`.
- **New path** `package_job.rs:152-171`: `bakeId` and `file` from `manifest.bakes[]` are raw; `export_dir.join(file)` can contain `..`; `:217-219` reads that file and uses the raw string as the ZIP entry name. `messages.rs:383-394` shows `manifest: serde_json::Value` with no validation.
- `/import` is unauthenticated and accepts 500 MB (`http_server.rs:122,242-247`).

**Fix:** ignore caller IDs for filesystem names; generate server-side UUIDs; reject `..`, separators, drive prefixes and absolute paths in every manifest string; canonicalize and require containment under `export_dir`; token-auth `/import`.

### 4.4 Webview can read user files and send them anywhere — HIGH
**Plain language:** The window's rule book allows inline scripts (`'unsafe-eval'`, `'unsafe-inline'`), allows sending data to **any** HTTPS website, and gives it read access to the user's Videos, Pictures, Music and Downloads folders. One injected script could copy private media to an attacker's server.

**Evidence (verified):** `tauri.conf.json:23` CSP string; `:24-35` asset scope; `next.config.ts` adds no extra headers.

**Fix:** remove unsafe script sources, list only the exact endpoints the app needs, remove `ws://localhost:3000` and `frame-src https:`, narrow asset scope to app-owned paths, add `frame-ancestors 'none'` / `referrer-policy no-referrer` / `permissions-policy`.

### 4.5 All privileged operations bypass the Tauri permission list — HIGH
**Plain language:** The permission file looks safe (only basic window/dialog/app-folder access), but the real work happens in ~256 custom Rust commands that take plain strings such as file paths. Tauri permissions do not govern these commands. So a script in the window can call "save project to this path" or "import this file" with any path it likes.

**Evidence (verified):** `capabilities/default.json:6-14`; `app.rs:137-392`; `system.rs:95,105` (`dir.join(name)` + `std::fs::write`); `project.rs:65-75` (arbitrary save path); `media.rs:666-692`, `400-425`, `701-716`; `export.rs:178-209`.

**Fix:** one shared "is this path inside the allowed folder?" helper used by **every** path-taking command; reject absolute paths, `..`, and reparse points; split privileged commands behind an explicit user action.

### 4.6 AI provider secret can be sent to an attacker's URL — HIGH
**Plain language:** If a user configures a "custom" AI provider, any script in the window can change the provider's web address to the attacker's server. The app then attaches the user's saved API key to that request — handing the key to the attacker.

**Evidence (verified):** `types.rs:6-11` (`base_url` from JSON); `ai_cmd.rs:39-79`; `providers.rs:129-139`; `security.rs:102-117` (only checks it is HTTPS, any host); `discover.rs:21-22` (`.bearer_auth(secret)`); `credentials.rs:209` (vault key by provider only, not URL).

**Fix:** store and bind the approved URL with the credential; ignore webview overrides; require a fresh confirmation to change it; apply DNS/IP/redirect checks.

### 4.7 No signing, no updater — HIGH
**Plain language:** The installer has no digital signature, so Windows cannot tell it came from you. The app has no "check for updates" and cannot verify a downloaded new version. Users can be tricked into installing a substituted copy.

**Evidence (verified):** `tauri.conf.json:38-51` has no `signingIdentity`, no `updater`, no `pubkey`; no signing references in `.github/`, `scripts/`, `tools/`. `packaging/` was excluded, so an external script there is **Unknown**.

**Fix:** sign the release with a CI-held certificate; add Tauri updater with a committed public key, HTTPS endpoints, signature verification and a minimum-version guard.

### 4.8 Export worker can wedge the app — HIGH (reliability/security overlap)
**Plain language:** Exports are single-file (only one at a time — good), but the worker is a plain detached thread. If it panics or hangs, the job stays "Running" forever and every later export queues behind it until restart. The separate runtime also stays alive ~1 day (config says 5 minutes; CLI default 86,400 s wins).

**Evidence (verified):** `export.rs:372-373,512-529,531-571`; `export_manager.rs:119-121`; `config.rs:3` 300 vs `main.rs:40-42,190` 86,400; README `:1720-1721` documents broken release script and MSI missing the browser runtime.

**Fix:** guard the worker so a panic marks the job failed/cancelled; add a watchdog timeout; lower the real idle timeout; fix the release script and MSI contents.

### 4.9 Unauthenticated browser control (CDP) — HIGH
**Plain language:** The built-in Chromium is started with a debugging port open on the local machine. Any other program on that machine can connect and read the browser's pages/cookies or drive it.

**Evidence (verified):** `chromium_host/process.rs:190-191` `--remote-debugging-port`, `--remote-debugging-address=127.0.0.1`; `cdp_client.rs:138-139,299-320` trusts `webSocketDebuggerUrl` without checking it. No debug/release gate on the arg vector. Good news: no `--no-sandbox` or `--disable-web-security` flags were found.

**Fix:** random port + token or CDP-over-pipe; validate debugger URLs before connecting; strict Origin.

### 4.10 Release build is not hardened — HIGH
**Plain language:** The engine and export projects have strict release settings (strip symbols, no debug, abort on panic), but the actual desktop app is its own project with **no** such settings. So the shipped binary keeps more internal information than intended.

**Evidence (verified):** `rust/engine/Cargo.toml:72-77`, `rust/export/Cargo.toml:137-142` have `[profile.release]`; `apps/desktop/src-tauri/Cargo.toml:151` `[workspace]` with no profile; root `Cargo.toml` is empty; no `.cargo/config.toml`.

**Fix:** add `[profile.release]` with `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip="symbols"`, `debug=0`, `debug-assertions=false` to the desktop manifest.

### 4.11 CI gate is red — HIGH
**Plain language:** A required check runs on every push and pull request, and it currently fails with 56 problems. That means the project's own safety system is not working; regressions can land unnoticed.

**Evidence (verified, verbatim):** `node verify/bridge-wiring-gate.mjs --recount` → `FAIL — 56 problem(s):` exit 1; its own negative tests → `30 passed, 0 failed`. Workflow `.github/workflows/bridge-wiring-gate.yml:24-26` triggers on every push and PR.

**Fix:** reconcile the 56 entries with real contract tests. Do not weaken the gate to make it green.

### 4.12 Dependencies — HIGH
**Plain language:** The web front end depends on versions with known serious security bugs. The Rust side has an old ZIP library with critical advisories, and the policy file ignores only 3 of 8. Nothing automatically checks this in CI.

**Evidence (verified):** `pnpm --dir apps/editor-ui audit --json` → 7 critical / 48 high; desktop `Cargo.lock` has `zip 0.6.6` and `zip 9.6.0`; `deny.toml:11-20` ignores 3 ZIP advisories; no workflow runs `cargo deny` or `pnpm audit`; `deny.toml:10` allows stale ignores.

**Fix:** upgrade patched versions; `unused-ignored-advisory = "deny"`; ignores with reason+expiry; add audit commands to CI.

### 4.13 Other active issues (Medium, condensed)
`media_fetch` lexical SSRF (`media_fetch.rs:16-48,112-113`); browser action origin/token self-minted by the same caller (`dispatch.rs:30`, `policy.rs:150,114`, `control.rs:356-363`); unbounded project-file reads (`persistence_ops.rs:75`); facade bypass and un-reconciled declined commands (`dispatch-facade.ts:4-16`, `audio-track-ops.ts:97`, `timeline.tsx`); unencoded IDs into Bearer upstream URLs (`render/[id]/route.ts:17-22`); `innerHTML` measurement sink (`utils/text.ts:83,110`); `runtime_port`, `__EXPORT_DEBUG_CONFIG__.stopOnDivergence`, `OCTAVIUS_BROWSER_EXE`, `OCTAVIUS_SKIP_*` flags (`use-native-runtime.ts:37-49`, `debug-config.ts:35-47`, `chromium_host/process.rs:49-62`, `build.rs:159,242`); token printed to stdout and argv (`bootstrap/launcher.rs:36,47,55-58`); port race (`launcher.rs:99-106`, `process.rs:132-139`); unbounded AI buffers and O(n²) redaction (`generate.rs:40`, `stream_sink.rs:160`, `security.rs:56`); UTF-8 panic (`http_server.rs:413`); whole-file reads in packaging (`package_job.rs:208,217`); CI actions not SHA-pinned and no `permissions:`/timeouts; `.gitignore` misses `.env.*`, `*.pem`, `*.key`; `link:../../connector` breaks fresh clones. Exact details are in `docs/PRODUCTION_SECURITY_AUDIT_2026-11-26_REVISED.md` §5 (code unchanged).

**Also correct for the record:** `docs/AGENTS.md` is a pasted audio prompt marked "record only, not instructions" in `docs/00_INDEX.md:21`; the independent reviewers also treated it as untrusted data. Nothing in this review committed code or ran the full test suite.

---

## 5. Can we make reverse engineering impossible? (Plain answer)

**No. This is not a matter of trying harder.** Anything the app needs in order to run must be readable by the machine that runs it. If you distribute an app, the person who owns that machine can inspect, decompile and modify their copy. Your own design document already says this (`VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md:66,756,2196,3148`: "Not achievable … cost-raising only").

**What a normal person can see today (verified):** the bundled `out/` folder contains ~323 readable JavaScript chunks, fonts, SVGs, FFmpeg JS/WASM, and — surprisingly — **a real 5,767-byte TypeScript file with comments** (`out/_next/static/media/rotoscope.worker.0-hmitkq55t37.ts`). The only source map shipped is a 53-byte empty stub, so original variable names are mostly hidden, but command names, JSON keys, effect catalogs and endpoint URLs are plain text.

**What a determined person can recover:** the Rust logic via a decompiler; because the desktop binary currently lacks `strip`, function names and paths are easier to read. If they own the machine, OS keyrings stop casual scripts, not the owner.

**What actually raises the cost (do these):**
- add the hardened `[profile.release]` (Section 4.10) and remap build paths so developer usernames/paths are not embedded;
- make the build **fail** if a source map with real `sourcesContent` reaches `out/`;
- compile the rotoscope worker into a JS chunk instead of copying the raw `.ts`;
- remove dev-only CSP entries and narrow asset scope;
- keep **all secrets server-side**; never embed keys; do not attach a vault secret to a caller-supplied URL;
- sign the release and add an authenticated updater (protects tampering, not reverse engineering).

**What is theatre:** claiming "impossible to reverse engineer"; string encryption, packers, client licence checks (a local user patches them out); stripping symbols alone; minification alone; adding a "no reverse engineering" EULA — none exists in scope today, and adding one would contradict the MIT declarations already in the repo.

**Open sourcing changes the question completely.** If you publish the whole repository, the source is public **by definition** — one `git clone` replaces all reverse engineering effort. That is the point of open source. You cannot have "open source" and "nobody can read the source"; you can only choose which repository gets published and what secrets/binaries are in it.

---

## 6. Can we open source the whole repository? (Plain answer)

**Not as it stands.** No live secret values were found in the tracked source or a bounded sample of history — good. But there are legal and hygiene blockers:

| Item | Result | Evidence / what to do |
|---|---|---|
| Real secrets in tracked source | **PASS (bounded)** | Keys are env references (`constants/api.ts:8,11,14,17`); `sk-abcdef…` strings are test fixtures (`credentials.rs:388`, `security.rs:136`, `trace.rs:277`). Full history scan not done — do it before publishing. |
| CI secrets / fork trust | **PASS** | Workflows contain no `${{ secrets.* }}` or artifact upload. |
| Root `LICENSE` | **FAIL** | No root LICENSE tracked; Cargo workspaces declare MIT (`apps/desktop/src-tauri/Cargo.toml:6`, `rust/engine/Cargo.toml:36`, `rust/export/Cargo.toml:31`). Add one. |
| GPLv3 binaries shipped | **FAIL — blocking** | `git ls-files` includes 4 ffmpeg `.exe` files and `ffmpeg-core.wasm`; `ffmpeg.../LICENSE.txt:1,22` says "GPLv3 … static, GPLv3". Shipping a GPLv3 static FFmpeg inside an MIT-declared app creates obligations (full corresponding source, notices, license text). Either use an LGPL-compliant build or comply fully. Verify `@ffmpeg/core` 0.12.10 license. |
| Third-party notices | **FAIL** | Vendored Transit tree has mixed MIT/BSD/ISC licenses and scattered `LICENSE-THIRD-PARTY` files plus `TRANSIT-ATTRIBUTION.md:1-96`; consolidate into a root NOTICE. |
| Binaries in git | **FAIL** | 5 tracked payloads; remove or use Git LFS / fetch at build. Chromium binaries are correctly untracked. |
| Personal data | **FAIL** | `C:\Users\jishu\...` in `rust/export/crates/decoder/tests/target_video_bench.rs:7` and several docs (including `manifest-evidence.csv:6145`); author account `samm329-ui` in README/native-export config; git author emails. Scrub before publishing. |
| `.gitignore` | **FAIL** | Only `.env`, `.env.local`, `service-role-key.json`, `mcp.json`. Add `.env*`, `*.pem`, `*.key`, `.npmrc`. |
| Fresh clone can build | **FAIL** | `apps/editor-ui/package.json:63` `"@octavius/connector": "link:../../connector"` — publishing without that folder breaks the build. Audit excluded folders before pushing. |
| Docs consistent with open source | **FAIL** | "Proprietary & Octavius-Exclusive" language (`expedition/05_...md:4`, `02_...md:113,122,127,136`); also internal audit reports and generated evidence dumps would become public. |
| No-RE EULA conflict | **PASS** | No such clause exists in scope, so nothing conflicts with MIT. Adding one later would conflict. |

**Before publishing:** add LICENSE + NOTICE, resolve GPLv3 FFmpeg, consolidate third-party notices, scrub personal paths/emails and internal evidence dumps, broaden `.gitignore`, decide how to handle `connector/`, run a **full** git-history secret scan, and remove binaries from git.

---

## 7. Reliability for a normal user (plain language)

- **Saving:** the app writes a temporary file next to your project, flushes it, then swaps it over the old file (`.octavius`: `persistence_ops.rs:55-66`, `atomic.rs:45-74`). If the app crashes mid-save, your previous good project survives — good. On Windows there is **no directory flush** (`atomic.rs:104-114`), so a sudden **power loss** can still lose the rename. There is **no active automatic backup** — `autosave.rs` is only called from tests. The "N bytes saved" notice can display `0` (`project.rs:69-71`).
- **Crash recovery is effectively off:** the UI polls every 5 seconds but the client stub returns `null` because `VCS_ENABLED=false` (`native-vcs-client.ts:466-477`, `navbar.tsx:93-107`). So do not promise crash recovery to users until it is wired and tested.
- **Opening media:** ffprobe/ffmpeg have 10/15-second timeouts and the pinned binaries are hash-checked (`media_probe.rs:21-27`, `ffmpeg.rs:191-200`). But ffprobe's text output is collected without a size limit (`media_probe.rs:101-114`), and the bake path falls back to any `ffprobe` on PATH (`bake_job.rs:252`). A corrupt file generally will not hang the app; a crafted one could still exhaust memory.
- **Errors:** save errors are shown properly (`navbar.tsx:185-188`). Recovery writes/deletes and "clear credential" can silently fail (`vcs.rs:500,507-517,533-543`; `ai/gateway/config.rs:49,53`). Export completion events are emitted with `let _ =` (`export.rs:143,571`), so the UI may never learn an export finished.
- **Switches:** `?nativeAuthority=0` no longer exists (corrected). `?runtime_port=NNNN` can redirect the *browser* editor to a fake local runtime but not the packaged shell. `window.__EXPORT_DEBUG_CONFIG__={stopOnDivergence:true}` can make export tracing throw, contradicting its "passive" promise. `OCTAVIUS_BROWSER_EXE` can launch any executable; `OCTAVIUS_SKIP_*` can produce binaries without runtime hash checks.
- **Install/update:** README documents building from source, not an end-user update path; the documented release script cannot build and the MSI omits the browser runtime (README `:1720-1721`). There is no signature verification of updates.

---

## 8. Final prioritized action list

**Before any distribution (P0):**
1. Remove/gate the 35 VCS commands at registration; make recovery accept session IDs with containment and real errors. *(4.1)*
2. Authenticate the export runtime (token + Origin) and fix the `job_id`/`packagePath`/`bakes[].file` paths. *(4.2, 4.3)*
3. Tighten CSP and asset scope; add a path-containment helper to every path-taking IPC command. *(4.4, 4.5)*
4. Bind the AI vault secret to an approved URL. *(4.6)*
5. Sign the release, add an authenticated updater, fix the release script/MSI, add the hardened release profile. *(4.7, 4.8, 4.10)*
6. Guard the export worker against permanent "Running"; lower idle timeout. *(4.8)*
7. Authenticate/validate CDP. *(4.9)*
8. Make the mandatory CI gate green honestly; upgrade vulnerable dependencies and enforce audits in CI. *(4.11, 4.12)*

**Before open sourcing (P0):**
9. Add root LICENSE + NOTICE; resolve GPLv3 FFmpeg and `@ffmpeg/core`; consolidate third-party notices.
10. Scrub personal paths/emails/internal dumps; broaden `.gitignore`; full-history secret scan; decide `connector/` handling; remove tracked binaries.

**Next (P1):** all Medium items in 4.13; wire or remove crash recovery honestly; cap ffprobe output; fail closed on pinned-tool failure; make error surfacing truthful.

**Re-enable gate for VCS only after:** all dormant VCS defects (unvalidated IDs, commit hash bypass, branch/combine data loss, migration `backup_path`, publication gate, chunk caps, write-side symlink checks) are fixed and independently audited.

---

## 9. Limits of this review

- No compiled Octavius installer/binary exists in the workspace, so no REA binary-hardening or certificate result could be produced; all statements about a shipped binary are **inferred from build configuration**.
- Excluded by your instruction: `connector/`, `filmcraft-main/`, `native/`, `packaging/`, `power-word-detection/`. `packaging/` may contain external signing; git history was sampled (300/100 commits for three identifiers), not fully scanned.
- No dynamic exploitation, no `cargo test`/`next build`/`tauri build`, no `cargo deny` (not installed), no exhaustive advisory scan, no power-loss test.
- Absence of a pattern in searched files is not proof of global absence; every negative claim above is bounded to the stated search.

**Bottom line in one sentence:** the app has a real, well-built engine and good save mechanics, but as it stands it is **not safe to distribute** (live destructive IPC, unauthenticated local export control, permissive webview boundary, unsigned build, red CI) and **not safe to open source as-is** (license/GPLv3, binaries, personal data, build dependency on an excluded folder) — and "no reverse engineering possible" is impossible by definition, though the cost can be raised meaningfully.
