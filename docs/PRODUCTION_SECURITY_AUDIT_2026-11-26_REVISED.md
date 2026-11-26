# Production Security & Readiness Audit — REVISED (VCS-disabled reality)

> **SUPERSEDED by `docs/FINAL_SECURITY_DISTRIBUTION_AND_OPEN_SOURCE_REVIEW.md`.** An independent adversarial pass refuted two claims here (the Next API routes do not ship; `?nativeAuthority=0` does not exist) and found a new Critical (arbitrary file read via `manifest.bakes[].file`). Use the final document.

**Date:** 2026-11-26 · **Mode:** static, read-only; no source modified; application not executed.
**Supersedes:** `docs/PRODUCTION_SECURITY_AUDIT_2026-11-26.md` (that report incorrectly treated VCS as shipped).

---

## 1. The goal, as understood and now corrected

**What it was.** A browser-first, timeline-based video editor. The Next.js/React UI is the product's identity and was deliberately **not** to be recreated.

**What has been done.** The same UI was wrapped in a Tauri 2 desktop shell, and a Rust engine/backend was built to take state authority crate-by-crate away from TypeScript. Added: 249 `octavius_*` IPC commands, an export runtime, an AI gateway with OS-vault credentials, an owned Chromium browser, and a GitHub-for-video-editors version control system (DAG, snapshots, branches, merge, adapters, publication gate) intended to maintain timeline/project history.

**What was wanted.** A compiled desktop app that can be distributed to production users, with no way for anyone to hack into or break into the system, no silent data-loss weak points, and healthy production-ready source code — while keeping the existing UI unchanged.

**Your correction.** The VCS feature is **incomplete, caused trouble, and is disabled for now**. It is a future feature, not part of the active production surface. Therefore its internal defects are **dormant**, not release blockers. The correct analysis separates:
- **Active shipped surface** — Tauri shell/IPC, CSP/asset protocol, Next API routes, export runtime, AI gateway, browser/CDP, audio/editor data paths, dependencies, CI, signing/release.
- **Dormant surface** — VCS history engine; to be audited again *before re-enabling*, not before this release.

---

## 2. Verification of "VCS is disabled" — what is actually true in source

| Check | Evidence | Finding |
|---|---|---|
| Native kill-switch | `apps/desktop/src-tauri/src/state/core.rs:30-34` — `/// Built-in VCS kill-switch ... Disabled. No repository is ever opened or initialized` and `pub const VCS_ENABLED: bool = false` | **Observed.** No `.octavius-vcs` history is created through the engine. |
| Native enforcement point | `state/core.rs:436-440` — `ensure_vcs_engine()` returns `Err("Octavius built-in VCS is disabled in this build.")` | **Observed.** This is the *only* native check (`grep VCS_ENABLED` = 3 matches total: declaration, comment, this guard). |
| Frontend kill-switch | `apps/editor-ui/src/features/editor/bridge/native-vcs-client.ts:24-38` — `const VCS_ENABLED = false; ... if (!VCS_ENABLED) return null;` | **Observed.** UI VCS calls become no-ops; shell is not invoked from the normal UI path. |
| Command registration | `apps/desktop/src-tauri/src/app.rs:137-170` — **35** VCS commands still in `generate_handler!` | **Observed.** Disabling the UI does **not** remove the commands from the IPC surface. |
| Coverage of guard | `commands/vcs.rs`: 30 of 35 VCS commands call `ensure_vcs_engine()?` (lines 80,121,176,185,196,220,249,265,292,316,364,416,431,447,760,776,788,798,819,853,869,884,895,907,917,929,957 …) | **Observed.** Those 30 fail closed with the "disabled" error. |
| **Bypassing commands** | `commands/vcs.rs:469` `scan_recovery`, `:481` `recover_candidate`, `:527` `discard_recovery_candidate`, `:551` `trigger_recovery_snapshot` do **not** call `ensure_vcs_engine()` | **Observed.** The crash-recovery quartet remains live independent of VCS. |
| Recovery path safety | `octavius-format/src/recovery.rs:161-175` — session ids are `format!("{now}-{pid}")`, not `project_id`; `scan_recovery` (`vcs.rs:469-477`) reads under `assets_base` only | **Observed.** No caller-controlled path in `scan`/`trigger`. |
| Recovery path danger | `vcs.rs:491-517` and `:527-546` take raw `candidate_path: String` and delete the file + siblings + parent directory | **Observed.** Live even with VCS disabled. |

**Conclusion:** the disable is real for the VCS history engine, but **incomplete as a security boundary**: 35 privileged commands remain callable from the webview, four of them ungated and two of those destructive. A compile-time feature gate or a single guard at registration would remove the whole surface; today there is only a client-side no-op plus one helper that four commands skip.

---

## 3. Revised verdict

**Still NOT production-ready — but the blockers have changed.**

Active release blockers: **1 Critical, 9 High** on the shipped surface, plus the live destructive recovery command (Critical). The VCS-internal defects are **dormant**: real work for the re-enable gate, not this release.

Total picture: 2 Critical live, 9 High live, 21 Medium live; ~8 former Critical/High now dormant.

---

## 4. P0 — ACTIVE release blockers

### A-1 (Critical, live) — Destructive recovery commands bypass the VCS kill-switch
`apps/desktop/src-tauri/src/commands/vcs.rs:527-546`:
```rust
pub(crate) fn octavius_vcs_discard_recovery_candidate(candidate_path: String) -> Result<bool, String> {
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
}
```
Same pattern at `:491-517` (`recover_candidate`). Neither checks `VCS_ENABLED`. Any webview IPC caller with a crafted path deletes that file, all sibling files, and the parent directory; errors are swallowed and success is always returned.
**Fix:** accept a `session_id`, re-enumerate under `recovery_root(base_dir)`, require canonical containment, delete only that session, propagate errors, and apply the same kill-switch guard (or remove recovery commands from the release build).

### A-2 (Critical) — Export runtime WebSocket accepts unauthenticated commands
`rust/export/crates/runtime/src/session.rs:55-58` — `// LocalTrusted mode: accept all connections, ignore token`. `server.rs:48-83` implements `is_allowed_origin` but `server.rs:85-99` discards `_allowed_origins` and accepts every connection; the CLI has no `--token` (`main.rs`). Any local process can call `Hello` then `ExportSubmit`/`ConnectorPackageSubmit`/`ConnectorBakeSubmit`.
**Fix:** token in first message bound to connection; call `is_allowed_origin` server-side; remove LocalTrusted from release.

### A-3 (High) — `job_id` and ZIP entry names are attacker-controlled
`rust/export/crates/runtime/src/job.rs:102-109` — `dir.join(format!("{}.mp4", job_id))` under `%TEMP%\native-export`; `package_job.rs:86-91,206-220` — raw `packagePath` used as ZIP entry name (`zip.start_file`). `sanitize_package_name` (`:262-280`) covers only the package root. `/import` is unauthenticated and accepts 500 MB with a CORS fallback that succeeds for disallowed origins (`http_server.rs:56-69,120-127,242-247`).
**Fix:** server-generated UUID output names; reject `..`, separators, absolute/drive paths in ZIP entries; token-auth `/import` and WS; reject unlisted origins; rate limit.

### A-4 (High) — Webview CSP and asset scope form an exfiltration chain
`tauri.conf.json:23` — `script-src 'self' 'unsafe-eval' 'unsafe-inline'`, `connect-src … https: … wss: ws://localhost:3000`, `frame-src 'self' https:`. `:24-35` — asset scope includes `$HOME/Videos/**`, `$HOME/Pictures/**`, `$HOME/Music/**`, `$HOME/Downloads/**`. `next.config.ts:3-68` and `layout.tsx` add no CSP/headers.
**Fix:** remove unsafe script sources and dev websocket; enumerate `connect-src` hosts; narrow asset scope to app-owned paths; add `frame-ancestors 'none'`, `referrer-policy`, `permissions-policy`.

### A-5 (High) — 249 IPC commands bypass the capability ACL; raw paths everywhere
`app.rs:136-386` registers 249 handlers; `capabilities/default.json:6-14` only grants `core:default`, 4 window commands, `dialog:default`, `fs:default`. Real file/network work uses `std::fs`/`reqwest`/`Command` directly: `system.rs:81-106` (`dir.join(file_name)`), `project.rs:65-75` (arbitrary save path), `media.rs:666-692` (arbitrary output), `media.rs:400-425,701-716`, `commands/export.rs:178-209`. Consequence: renderer compromise → native arbitrary file read/write and media exfiltration via the asset protocol.
**Fix:** one shared containment helper on **every** path-taking command; split privileged commands behind explicit user gesture; remove the 35 dormant VCS commands from the release binary.

### A-6 (High) — `custom` AI provider base URL receives the vault bearer secret
`ai/gateway/types.rs:6-11` (`base_url` from JSON), `commands/ai_cmd.rs:39-79`, `ai/providers.rs:129-139` (any `https://` host accepted), `ai/security.rs:99-118` (scheme-only validation), `ai/gateway/discover.rs:13-23` (`bearer_auth(secret)`), `ai/credentials.rs:203-228` (OS vault).
**Fix:** bind secret to an approved URL stored with the credential; ignore webview overrides; require fresh OS confirmation; apply DNS/IP/redirect SSRF checks.

### A-7 (High) — No signing, updater, key pinning or downgrade guard
`tauri.conf.json:38-51` has no `signingIdentity`, no `updater`, no `pubkey`; grep over `.github/`, `verify/`, `scripts/`, `tools/`, `specs/` finds no signing/updater references. Distributed binaries are unsigned with no authenticated update path. (`packaging/` was excluded — any external signing there is unverified.)
**Fix:** signed release with CI secret; Tauri updater with committed minisign key, HTTPS endpoints, signature verification, `minVersion`.

### A-8 (High) — Two unauthenticated Next API routes in the shipped frontend
`src/app/api/caption-backend/route.ts:50,93-149` — unauthenticated `POST`, PATH-resolved Python, `spawnSync(..., shell: true on Win)`, `pip install` with 600 s blocking timeout, detached process, `stderr`/absolute `logPath` reflected. `src/app/api/research/download/route.ts:9-21,40-44,121-126` — denylist-only SSRF guard (misses `169.254.169.254`, IPv6-mapped loopback, decimal IPs, rebinding), `redirect: "follow"`, reflected `content-type`, one-click GET passthrough.
**Reachability from the packaged shell is unverified (Inferred precondition), but the code is unguarded.**
**Fix:** remove/gate both in production; no `shell: true`; fixed interpreter; DNS resolution + re-validate every redirect; host allowlist; sanitize `fileName`.

### A-9 (High) — Default authority mode loses audio effect edits
`native-authority.ts:65` defaults to `"native-authority"`; `audio-track-ops.ts:94-101` dispatches `setTrackEffects` only to the TS store (called at `:117,135,146,167,181,200,215`), with a second instance at `audio-browser.tsx:210-212`. No native router/facade call. With Rust authoritative, these edits vanish at the next hydrate.
**Fix:** route through the facade; make local-only content dispatch an explicit error in native-authority mode.

### A-10 (High) — CI gate red; vulnerable production dependencies
`node verify/bridge-wiring-gate.mjs --recount` (re-run) → exit 1, **56 problems** on every push/PR; negative tests 30/30 pass. `pnpm --dir apps/editor-ui audit --json` → **7 critical / 48 high** (production `next@16.2.9`, `axios@1.18.1`, `undici@7.29.0`, `sharp@0.34.5`, `extract-zip`). Desktop lock has `zip 0.6.6` (8 advisories, only 3 ignored; CRITICAL `0548` unignored), `rustls 0.23.45`, `tokio 1.53.1`, `url 2.5.8`. `cargo deny` not installed and not in CI; `deny.toml:10` allows stale ignores.
**Fix:** repair the 56 gate findings (do not weaken the gate); upgrade patched versions; add `pnpm audit --prod --audit-level=high` and `cargo deny check advisories` for all workspaces to CI; reason+expiry on ignores.

### A-11 (High) — Unauthenticated CDP control channel
`browser/chromium_host/process.rs:183-199` starts Chromium with `--remote-debugging-port` on `127.0.0.1` (no sandbox/web-security flags disabled — good) but no application authentication. `browser/cdp_client.rs:135-141,299-320` trusts `webSocketDebuggerUrl` from CDP verbatim, with no loopback/port validation. Local processes can attach and read DOM/cookies/navigate/evaluate.
**Fix:** per-launch random port + token or CDP-over-pipe; validate debugger URL before connect; strict Origin.

### A-12 (High) — Hardened release profile not applied to the desktop binary
`rust/engine/Cargo.toml:72-77` and `rust/export/Cargo.toml:137-142` set LTO/panic=abort/strip; `apps/desktop/src-tauri/Cargo.toml:140-146` is its own workspace root with **no** `[profile.release]`; root `Cargo.toml` is 0 bytes. The shipped shell builds with default release settings.
**Fix:** add the hardened `[profile.release]` to the desktop manifest.

---

## 5. P1 — ACTIVE fix-before/after-release (Medium, condensed)

All M-1…M-21 from the original report remain active **except** M-3/M-4/M-5/M-6 (VCS-internal, now dormant). Active list: M-1 `media_fetch` lexical SSRF; M-2 browser `origin`/token self-minting; M-7 unbounded project-file reads; M-8 facade bypass/decline reconciliation; M-9 unencoded IDs into Bearer upstream URLs; M-10 missing webview security headers; M-11 `innerHTML` measurement sink; M-12 URL/console production flags; M-13 model-controlled URLs; M-14 local-trust WebSocket no token; M-15 token in argv/stdout; M-16 port TOCTOU; M-17 unbounded AI responses/O(n²) redaction; M-18 UTF-8 panic in `/check-asset`; M-19 package job unbounded memory; M-20 CI action pinning/permissions/timeout + asymmetric parity filters; M-21 permissive dependency policy. Exact file:line evidence for each is in the superseded report §4 — the code has not changed.

---

## 6. DORMANT — fix before VCS is re-enabled (not release blockers)

| Former ID | Defect | Why dormant |
|---|---|---|
| C-3 | Unvalidated `Project.id` and `refs.json` IDs → traversal writes/deletes | Refs paths only reached through the 30 gated commands; recovery uses generated session ids (`recovery.rs:173`) and stores `project_id` only as metadata (`recovery.rs:186`) |
| H-5 | Swallowed working-file writes (`vcs.rs:276,383,457,712,730`) | Gated commands; **except `:500` inside live `recover_candidate` — that one is active** |
| H-6 | Commit hash bypass (`reader.rs:253-263`) | Read path only from gated commands |
| H-7 | Branch-switch guard (R2) + Combine "ours"/no expected-head | Both gated; UI client is a no-op |
| H-8 | Migration marker `backup_path` destructive | Only reached through gated engine paths |
| M-3/M-4/M-5/M-6 | Publication-gate bypass, unowned scalars, unbounded chunk decompression, write-side symlink gap | Engine internals reached only via gated commands |

**Re-enable gate:** fix all of the above, add the negative tests listed in the original report §6, and re-run an independent audit against the production call paths.

---

## 7. Positive controls (unchanged, do not regress)

AI vault/redaction/rotation (`ai/credentials.rs`, `ai/security.rs`, `ai/trace.rs`), pinned preset endpoints and bounded retries (`ai/providers.rs`, `ai/gateway/http.rs`); media and browser path containment (`media_providers/resolution.rs:149-205`, `browser/path_policy.rs:33-57`); pinned ffmpeg/ffprobe SHA-256 (`decoder/src/ffmpeg.rs:181-222`); CDP bound to loopback; VCS atomicity/OS locks/unique-MCA merge base (`operations/combine.rs:77-99`); preview isolation enforced in both Rust and TS (`historical_preview.rs`, `store.ts:249-252`, `historical-preview.ts:92-152`) — the old R1 note is stale; no hardcoded secrets/`.env` in `apps/editor-ui`, static-only `dangerouslySetInnerHTML`, no `eval`/`new Function` found in searched `src/`.

---

## 8. Coverage, unknowns, handoff

**Covered:** five parallel subtree audits + independent re-read of every high-severity claim; VCS-disable verification (this revision). **Excluded by instruction:** `connector/`, `filmcraft-main/`, `native/`, `packaging/`, `power-word-detection/`. **Not done:** dynamic exploitation, `cargo test`, `next build`, `tauri build`, `cargo deny` (not installed), exhaustive advisory scan (35 selected desktop crates), power-loss tests.

**Unknowns:** whether the packaged shell reaches the two Next API routes; whether excluded `packaging/` supplies external signing/updater; whether the shipped runtime is the in-repo `native-export-runtime` or the downloaded `trimora-runtime` (token handling may differ); whether a `custom` AI credential exists in deployments.

**Handoff:** P0 order A-1 → A-2/A-3 → A-4/A-5/A-6 → A-7/A-8/A-9 → A-10/A-11/A-12. Structural fix to consider first: remove the 35 VCS commands from the release `generate_handler!` (or gate them at registration), which simultaneously reduces the IPC attack surface and makes "disabled" a real security boundary. Then re-run `node verify/bridge-wiring-gate.mjs --recount` to green. Trap: the capability ACL in `capabilities/default.json` protects Tauri core plugins only — it does not constrain custom commands.

**Goal reminder:** preserve the existing UI; make the desktop build safe to distribute; keep timeline data safe; re-enable the GitHub-like VCS only after its own gate is green.
