# Production Security & Readiness Audit — Octavius Studio Native

> **SUPERSEDED.** This report treated the built-in VCS as an active shipped feature. The user has since clarified that VCS is incomplete and disabled (confirmed in source: `state/core.rs:34` `VCS_ENABLED = false`, `native-vcs-client.ts:29`). Use `docs/PRODUCTION_SECURITY_AUDIT_2026-11-26_REVISED.md` instead. The findings here are retained as evidence of what must be fixed **before VCS is re-enabled**, not as current release blockers.

**Date:** 2026-11-26 · **Mode:** static, read-only. No application code was executed and no source file was modified by this audit.

## 0. Scope, skills, and method

**Skills used, honestly:**
- **reverse-engineer-anything** — staged, evidence-backed investigation workflow (checklist → smallest overview → follow each question to its source → corroborate → distinguish observation/inference/unknown). Applied to source because REA's own rule says source questions are answered from source; its binary tooling was used earlier for the installer investigation, not re-run here.
- **craft-anything** — evidence discipline: brief → plan → hypotheses → findings → handoff; `Observed` / `Derived` / `Inferred` labels; "absence is not proof"; state search boundaries. Its MCP tools are **not registered** in this session, and the skill itself says a question about source is answered by reading the source, so the method was applied manually. Working record: `REA/PRODUCTION_AUDIT_BRIEF.md`.
- **octavius-studio-engineering** — the repository's mandatory rules: fail-closed data integrity, candidate-project rule, publication gate, typed ownership, bounded reads, path containment, eight-state reporting. Its §18 "known open" list was treated as claims to verify, not facts.

**In-scope:** all tracked source except the folders you excluded. Interpretation of your list: `filmcraft-main/`, `native/`, `packaging/`, `power-word-detection/`, `connector/` (there is no root folder named `main`; if you meant something else, tell me). Tracked in-scope files: **6,419** (2,644 `.rs`, 970 `.ts`, 461 `.tsx`, 513 `.json`, 499 `.md`, …). Also skipped as non-source: `.git/`, `REA/` (our own artifacts).

**Method:** five independent, parallel deep audits (Tauri shell/IPC; engine + VCS integrity; frontend sinks; export/AI/browser runtime; build/release/dependencies), then independent re-reading of every high-severity claim. Evidence is cited as `path:line`. Commands re-run verbatim: `node verify/bridge-wiring-gate.mjs --recount` (FAIL, 56 problems), `git status --short`, lockfile/profile greps.

**Eight-state rule:** nothing here is "production-ready" because it compiles. Findings are `Implemented` source facts; none were dynamically exploited. Tests and runtime behavior are reported only where actually observed.

> Working-tree note: pre-existing modifications were present before the audit. During the audit, additional unrelated changes appeared (`rust/engine/Cargo.lock`, `rust/engine/crates/octavius-captions/...`, a new `whisper.rs`). These were **not** made by this audit; the report describes source as read at audit time.

---

## 1. Executive verdict

**NOT production-ready. Do not ship or distribute this build yet.**

There are **5 Critical** and **13 High** verified issues. The most dangerous combination is:

> A permissive webview CSP (`'unsafe-eval'`, `'unsafe-inline'`, `connect-src https:`) + a broad asset-protocol scope over user media folders + **249 native IPC commands that take raw paths/JSON and bypass the Tauri capability ACL** + an **unauthenticated local export runtime WebSocket** + **caller-controlled AI base URLs that receive the vault bearer secret**.

One injected script in the webview — or one local unprivileged process — can therefore read/write arbitrary files, overwrite the authoritative project, exfiltrate media and provider credentials, and submit export/package jobs with attacker-chosen output paths and ZIP entry names. Separately, ordinary user flows can silently lose edits (combine dialog defaults to "ours"; branch switch hydrates live state; audio effect edits are TS-only in default native-authority mode), and the mandatory CI gate is red with 56 violations while the shipped dependency graph contains unignored High/Critical advisories.

**Threat model observed:** (a) compromised renderer/webview (XSS or malicious frontend content), (b) malicious/corrupted project or recovery metadata on disk, (c) unprivileged local process on the same machine, (d) compromised upstream release/dependency. Several findings require one of these preconditions; they are labelled `Inferred` where the precondition was not verified.

---

## 2. P0 — Release blockers (Critical)

### C-1. Export runtime WebSocket accepts unauthenticated commands; token and Origin checks are dead code
**Observed.**
- `rust/export/crates/runtime/src/session.rs:55-58` — `ClientMessage::Hello => { // LocalTrusted mode: accept all connections, ignore token`.
- `rust/export/crates/runtime/src/server.rs:48-83` defines a complete `is_allowed_origin(...)`, but `server.rs:85-99` names the parameter `_allowed_origins` and comments "Origin validation will be enforced at the application level in the browser". A browser cannot enforce WebSocket Origin for a native socket client.
- `rust/export/crates/runtime/src/main.rs` CLI has no `--token`; nothing is passed to the handshake. `config.rs` loads `allowed_origins` but it is discarded.

**Impact (Derived):** any local TCP client on `127.0.0.1:<port>` (default 9876) can complete `Hello` and issue `ExportSubmit`, `ExportCancel`, `ConnectorPackageSubmit`, `ConnectorBakeSubmit`. Combined with C-4/C-5 this is arbitrary file write and ZIP entry injection. **Precondition:** local process (`Inferred` for drive-by via web page).

**Fix:** require a capability token in the first message and bind it to the connection; call `is_allowed_origin` server-side before `accept_async`; remove "LocalTrusted mode" from release builds.

### C-2. Arbitrary recursive file/directory deletion from a Tauri command
**Observed and independently re-read** — `apps/desktop/src-tauri/src/commands/vcs.rs:527-546`:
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
The same pattern is in `octavius_vcs_recover_candidate` at `vcs.rs:491-517` (after reading the caller-supplied path).

**Impact:** the named file **and every sibling file** are deleted and the parent directory is removed. No containment against `recovery_root()` exists. A webview IPC caller — or a crafted path propagated from persisted recovery metadata — can destroy arbitrary user directories. Errors are swallowed (`let _ =`), so the caller always gets `Ok(true)`.

**Fix:** accept only a `session_id`; re-enumerate candidates under `recovery_root(base_dir)`; require canonical containment; delete only that session directory; propagate errors.

### C-3. Unvalidated identifiers from persisted JSON become filesystem paths
**Observed.**
- `rust/engine/crates/octavius-core/src/model.rs:947-950` — `Project { pub id: String, ... }` with no validation.
- `apps/desktop/src-tauri/src/state/core.rs:442-471` — `base.join("projects").join(format!("project-{proj_id}"))` and `VcsEngine::open_or_init(&proj_dir, &proj_id)`.
- `rust/engine/crates/octavius-vcs/src/operations/mod.rs:57`, `save.rs:194-195` — `working_file = repo.project_dir.join(format!("{}.octavius", repo.meta.project_id))`.
- `rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs:239-260` re-read: `serde_json::from_slice(&bytes)` then only `manifest.validate_head_ref()?`; `:430-482` uses map keys directly as path components (`heads_dir.join(b_id)`, `fs::remove_file(&ref_path)`, `heads_dir.join(format!("{b_id}.meta.json"))`). `atomic_write` creates missing parents (`octavius-format/src/atomic.rs:46-49`).

**Impact:** a crafted `.octavius` / `refs.json` in a shared or synced project folder (e.g. `"id": "../../../../Documents/Holiday"`, branch key `..\..\..\..\evil`) makes the engine create VCS directories and write/delete files **outside** the repository root. Absolute paths on Windows replace the base entirely. Note `asset_store.rs:69-74` sanitizes the same ID for media paths — the VCS path does not.

**Fix:** validate `Project.id` and every ref ID as a safe token (UUID/64-hex) at deserialization; reject `..`, separators, absolute paths; canonicalize and check containment before every write/delete.

### C-4. No code signing, no updater, no key pinning, no downgrade protection
**Observed** — `apps/desktop/src-tauri/tauri.conf.json:38-51` has `bundle` with `targets: "all"` and resources, but no `signingIdentity`, no `updater`, no `pubkey`, no endpoint. Grep over `.github/`, `verify/`, `scripts/`, `tools/`, `specs/`, `tauri.conf.json` for `updater|pubkey|TAURI_SIGNING|signingIdentity|minisign|codesign|signtool` → **no matches**; no updater plugin in `src-tauri/Cargo.toml`.

**Impact:** distributed binaries are unsigned (SmartScreen "unknown publisher", no tamper guarantee); no authenticated update path exists, so users must fetch new installers manually from an unverified channel. `packaging/` was excluded, so any external signing script there was not reviewable.

**Fix:** add `bundle.windows.signingIdentity` with a CI secret; Tauri updater plugin with committed minisign public key, HTTPS endpoints, signature verification and `minVersion` downgrade guard; signed-release workflow with least-privilege secrets.

### C-5. Unauthenticated `/import` + client-controlled `job_id` and ZIP entry names (export runtime)
**Observed.**
- `rust/export/crates/runtime/src/job.rs:102-109`:
  ```rust
  let dir = std::env::temp_dir().join("native-export");
  dir.join(format!("{}.mp4", job_id))
  ```
  No validation of `job_id` in `messages.rs:95-104` or `session.rs:78-97`.
- `rust/export/crates/runtime/src/package_job.rs:86-91` takes `packagePath` from client JSON; `:206-220` uses it verbatim as a ZIP entry name (`zip.start_file(format!("{}/{}", package_name, rel), ...)`). `sanitize_package_name` (`:262-280`) sanitizes only the package root.
- `http_server.rs:120-127,242-247,345-373` — `/import` accepts up to 500 MB with no auth/rate limit; CORS `:56-69` falls back to an allowed origin even for **disallowed** origins.

**Impact (Derived):** `job_id = "..\\..\\..\\Users\\Public\\Desktop\\x"` escapes `%TEMP%\native-export` and the muxer writes there; a `packagePath` containing `../../` produces a ZIP that can escape on extraction ("zip slip"), with attacker-controlled bytes staged through `/import`. Since C-1 makes the endpoint unauthenticated, a local attacker can trigger both.

**Fix:** generate output names server-side (UUID); ignore client IDs for filesystem/URL construction; reject any ZIP entry containing `..`, separators, drive prefixes or absolute paths; require runtime token on `/import` and WebSocket; reject unlisted CORS origins; lower size cap and add rate limiting.

---

## 3. P0 — Release blockers (High)

### H-1. Webview CSP disables script isolation and permits arbitrary egress
**Observed** — `tauri.conf.json:23`:
```
script-src 'self' 'unsafe-eval' 'unsafe-inline'; ... connect-src ... https: blob: wss: ws://localhost:3000; frame-src 'self' https:;
```
`next.config.ts` and `src/app/layout.tsx` add no CSP or security headers. Removing `'unsafe-eval'/'unsafe-inline'` is the single most important anti-XSS boundary here; `connect-src https:` lets any injected script POST stolen data anywhere. `ws://localhost:3000` is a dev artifact in the production CSP.

**Fix:** remove unsafe script sources (nonce/hash if unavoidable), enumerate exact `connect-src` hosts, drop `frame-src https:` and the dev websocket, add `frame-ancestors 'none'`, `referrer-policy no-referrer`, `permissions-policy`; use a dev-only config overlay.

### H-2. Asset-protocol scope exposes user media trees
**Observed** — `tauri.conf.json:24-35` scopes `asset:` to `$APPDATA/projects/**`, `$TEMP/native-export/**`, `$HOME/Videos/**`, `$HOME/Pictures/**`, `$HOME/Music/**`, `$HOME/Downloads/**` (and a documented-dead `$APPDATA/Octavius/**`; `tests/asset_protocol_scope.rs:131-136`).

**Impact (Derived):** with `img-src/media-src/connect-src asset:` and HTTP(S) egress, injected webview code can read those directories and exfiltrate them. Scope is static and never retracted when a project closes.

**Fix:** narrow to `$APPDATA/projects/**`; grant specific user-picked files at runtime via `asset_protocol_scope().allow_file()` (the code already does this at `commands/media.rs:425`).

### H-3. The 249 IPC commands bypass the Tauri capability ACL
**Observed** — `app.rs:136-386` registers 249 `octavius_*` handlers; `capabilities/default.json:6-14` grants only `core:default`, four window commands, `dialog:default`, `fs:default`. The real file/network work is done in Rust via `std::fs`, `reqwest`, `Command` — none consult capabilities. Examples re-read:
- `commands/system.rs:81-106` — `dir.join(file_name)` then `std::fs::write`; absolute `file_name` replaces `dir`.
- `commands/project.rs:65-75` — `octavius_project_save(state, path: String)` writes authoritative project JSON to a verbatim caller path.
- `commands/media.rs:666-692` — `out_dir` + `asset_id` -> output PNG path; both caller-controlled.
- `commands/media.rs:400-425`, `701-716`, `commands/project.rs:88-94` — arbitrary paths read/imported.
- `commands/export.rs:178-209`, `commands/vcs.rs:302-352` — caller-supplied `output_path`.

**Impact (Derived):** renderer compromise = native-level arbitrary file read/write (including UNC paths on Windows) and media exfiltration into the asset scope. `preview_perf.rs:268-278` shows the correct pattern (`sanitise_file_name`, tested against `../escape`); it is not applied here.

**Fix:** one shared containment helper (`canonicalize` + `starts_with(allowed_root)` + reject symlinks/reparse points + reject absolute/`..`) called by **every** path-taking command; split privileged handlers behind explicit user gesture.

### H-4. Custom AI provider base URL receives the vault bearer secret
**Observed.** `ai/gateway/types.rs:6-11` — `LlmRequest` has `base_url: Option<String>` from webview JSON. `commands/ai_cmd.rs:39-79` exposes `octavius_ai_stream/discover/stream_probe` with `base_url`. `ai/providers.rs:129-139`:
```rust
if provider_id == "custom" {
    let base = base_url_override.unwrap_or_default().trim();
    crate::ai::security::validate_provider_url(base)?;
    return Ok(ResolvedEndpoint { ..., chat_url: join(base, "chat/completions"), ... });
}
```
`ai/security.rs:99-118` accepts **any** `https://` host (only scheme/`@`/loopback-http checks). `ai/gateway/discover.rs:13-23` then does `client.get(&endpoint.models_url).bearer_auth(secret.as_str())`; `ai/credentials.rs:203-228` loads the secret from the OS vault keyed by `llm/<provider>`.

**Impact (Inferred; precondition: a configured `custom` credential):** injected renderer calls `octavius_ai_discover` with `base_url="https://attacker.example/v1"` → the user's provider API key is sent to the attacker. Preset providers are pinned (`ai/providers.rs:145-151`, tests `:175-190`), so this is specific to `custom`.

**Fix:** bind the secret to an approved URL stored with the credential; ignore webview-supplied overrides for configured providers; require fresh OS confirmation to change the endpoint; apply DNS/IP/redirect SSRF checks even for HTTPS custom URLs.

### H-5. Success reported when the durable working-file write fails
**Observed** — `commands/vcs.rs:276, 383, 457, 500, 712, 730` all use `let _ = atomic_write(path, &bytes);` then set `saved_revision` and emit success (e.g. `:279-281`, `:503-504`).

**Impact:** disk-full/read-only project file during restore/combine/rollback/revert/cherry-pick → refs and snapshot are durable, pretty JSON working file stays old, command returns `Ok`, `is_dirty` becomes false. Next launch loads stale working file; the user's restored/merged edits are gone.

**Fix:** propagate `atomic_write` errors; update `saved_revision` and emit success only after all representations are durable; mark `RecoveryRequired` when refs were already published.

### H-6. Commit hash verification bypass on the legacy read path
**Observed** — `octavius-vcs/src/repository/reader.rs:253-263`:
```rust
if let Ok(c) = serde_json::from_slice::<CommitObject>(&bytes) {
    if c.id == hash { return Ok(c); }
}
Err(ObjectReadError::IntegrityViolation { ... })
```
`CommitObject.id` is `#[serde(default)]` and deserializable (`objects.rs:172-193`).

**Impact:** a crafted file at `objects/commits/ab/<rest>.json` can claim any `id` equal to the requested hash without `SHA-256(canonical_payload)` verification, forging parents/snapshot references and rewriting perceived history.

**Fix:** recompute `CommitPayload::compute_id()` from the parsed object and compare; remove the fallback or restrict it to verified v1 envelopes.

### H-7. Branch switch and Combine dialog still lose edits
**Observed.**
- `octavius-vcs/src/operations/branch.rs:64-83` guards on the VCS-owned pretty working file hash vs. the canonical snapshot hash; `commands/vcs.rs:221-231` then unconditionally hydrates the live store. The UI calls it without a dirty check (`combine/history-workspace-modal.tsx:282-296`). Two-sided failure: unsaved in-memory edits pass the guard and are discarded; after an ordinary File Save, pretty bytes ≠ canonical hash so a clean branch switch is falsely rejected.
- `apps/editor-ui/src/features/editor/history/combine-dialog.tsx:108-111` calls `combineBranches(head, resolutions)` with **no** `expectedHeadCommitId` (client supports it at `native-vcs-client.ts:390-399`; engine enforces at `operations/combine.rs:55-64`); `:125-130` preselects every conflict as `"ours"`.

**Impact:** normal user workflows silently discard incoming branch edits and ignore staleness detected while reviewing conflicts.

**Fix:** guard on authoritative live state (`store.revision() != saved_revision`) at the Tauri boundary; canonicalize before hashing; require an explicit choice per conflict and pass `expectedHeadCommitId`; disable Apply until all conflicts are explicitly resolved.

### H-8. Destructive migration recovery trusts `backup_path` from JSON
**Observed** — `octavius-vcs/src/migration/recovery.rs:15-22` deserializes `backup_path: PathBuf`; `:205-230` does `fs::remove_dir_all(&p)` over the repo root and `copy_dir_all(&marker.backup_path, &root)`; else `fs::remove_dir_all(&marker.backup_path)`.

**Impact:** a crafted `migration.active` pointing at another project wipes the active repository and replaces it, or deletes the external directory if no `repository.json` exists there.

**Fix:** derive the backup location deterministically from `repo_root`; never trust a path from the marker; canonical containment before any copy/delete.

### H-9. Two unauthenticated Next API routes in the shipped frontend
**Observed and re-read.**
- `src/app/api/caption-backend/route.ts:50` `POST()` with no auth, no `NODE_ENV` gate, no rate limit; `:93-99` `spawnSync(sysPython, ["-m","venv","venv"], { shell: os.platform() === "win32" })`; `:117-122` `pip install -r requirements.txt` with 600 s blocking timeout (event-loop DoS); `:134-149` `spawn(venvPython, ..., { env: {...process.env}, detached: true })`, then `:176-182` returns `stderr` and absolute `logPath`. `findSystemPython()` resolves bare `python`/`py` from `PATH` (`:34-42`).
- `src/app/api/research/download/route.ts:9-21` denylist-only `isAllowedUrl` (misses `169.254.169.254`, `0.0.0.0`, IPv6-mapped loopback, decimal/hex IPs, DNS rebinding); `:40-44` `fetch(url, { redirect: "follow" })`; `:53,103` reflects upstream `content-type`; `:121-126` a GET variant turns it into a one-click SSRF URL.

**Impact:** anyone who can reach the Next server can spawn processes / run `pip install` / read paths and stderr, or use the proxy to fetch internal metadata/services and receive the body. Whether these routes are network-reachable in the packaged Tauri build was **not verified** (`Inferred` precondition); the code is present and unguarded.

**Fix:** remove/gate both routes in production; no `shell: true`; absolute controlled interpreter; no reflected stderr/paths; resolve DNS and re-validate every redirect hop; allowlist hosts; sanitize `fileName`; remove the GET passthrough.

### H-10. Default authority mode silently loses audio effect edits
**Observed and re-read** — `src/features/editor/bridge/native-authority.ts:65` sets `NATIVE_AUTHORITY_DEFAULT = "native-authority"`; `src/features/editor/engine/audio-track-ops.ts:94-101`:
```ts
function setChain(trackId: string, effects: AppliedEffect[], label: string): void {
  engineStore.beginBatch();
  try { engineStore.dispatch(setTrackEffects(trackId, effects)); }
  finally { engineStore.endBatch(label); }
}
```
called from `:117,135,146,167,181,200,215`; a second instance at `audio-workspace/audio-browser.tsx:210-212`. No native router/facade call in this file.

**Impact:** with Rust as the sole writer of record, these edits exist only in the TS mirror and vanish at the next authoritative hydrate (normal user action, no attacker needed).

**Fix:** route all content mutations through the facade/`applyAtomicCommands`; in native-authority mode make local-only content dispatch an explicit error, not a silent success.

### H-11. CI gate red, vulnerable dependencies, no advisory enforcement
**Observed (re-run verbatim).** `node verify/bridge-wiring-gate.mjs --recount` exits **1** with **56 problems**: 36 unwired UI invocations, 3 unwired `octavius://` events, 8 stale allow-list entries, 8 allow-list entries naming contract tests that never reference the surface. The gate runs on every push and PR (`.github/workflows/bridge-wiring-gate.yml:24-45`), so **no green release pipeline exists**. Its own negative tests pass 30/30.

Dependencies: `pnpm --dir apps/editor-ui audit --json` → **7 critical / 48 high** advisories (production `next@16.2.9`, `axios@1.18.1`, `undici@7.29.0`, `sharp@0.34.5`, `extract-zip`…); `apps/desktop` audit → all zero. Desktop `Cargo.lock` contains `zip 0.6.6` (also `zip 9.6.0`); OSV query returned 8 advisories for 0.6.6 (including CRITICAL 9.1 `RUSTSEC-2026-0369` and CRITICAL dual-header `0548`), only 3 of which are ignored in `deny.toml:11-20`; `rustls 0.23.45`, `tokio 1.53.1`, `url 2.5.8` also have unignored advisories. `cargo deny` is not installed and **no CI workflow invokes it**; `unused-ignored-advisory = "allow"`, `wildcards = "allow"`, `multiple-versions = "warn"`.

**Fix:** repair the 56 gate findings (do not weaken the gate); upgrade `next`/`axios`/`undici`/`sharp`, `zip >= 9.0.5`, `rustls >= 0.23.46`, `tokio >= 1.53.3`, `url >= 2.5.9`; convert ignores to `{id, reason, expiry}`; run `pnpm audit --prod --audit-level=high` and `cargo deny check advisories` for **all three** workspaces in CI; SHA-pin actions, set `permissions: contents: read`, add timeouts.

### H-12. Unauthenticated CDP control channel and unvalidated WebSocket URLs
**Observed** — `browser/chromium_host/process.rs:183-199` launches Chromium with `--remote-debugging-port={port}` and `--remote-debugging-address=127.0.0.1` (no sandbox/web-security flags disabled — good). CDP has no application authentication. `browser/cdp_client.rs:135-141` connects to `webSocketDebuggerUrl` values taken verbatim from CDP `/json/version` and `/json/list` (`:299-320`) with no loopback/URL validation.

**Impact (Inferred, local attacker):** any local process can attach and read DOM/cookies, navigate, or evaluate script in the agent browser; a port-squatted listener can feed the client arbitrary URLs. Chromium ≥111's Origin check reduces browser-based exploitation; local native processes remain.

**Fix:** per-launch random port plus local authentication or CDP-over-pipe; validate every debugger URL is `ws://127.0.0.1:<expected port>/...` before connecting; strict Origin on handshake.

### H-13. Hardened release profile does not apply to the shipped Tauri binary
**Observed** — `rust/engine/Cargo.toml:72-77` and `rust/export/Cargo.toml:137-142` set `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`. `apps/desktop/src-tauri/Cargo.toml:140-146` declares its own `[workspace]` and has **no** `[profile.release]`; root `Cargo.toml` is 0 bytes. Grep found no profile settings in the desktop manifest.

**Impact:** the distributed shell is built with default release settings (`panic=unwind`, no LTO, no strip), not the audited hardened profile.

**Fix:** add `[profile.release]` with the same settings (plus `debug=0`, `debug-assertions=false`) to `apps/desktop/src-tauri/Cargo.toml`.

---

## 4. P1 — Fix before or immediately after release (Medium)

| ID | Finding | Evidence | Fix |
|---|---|---|---|
| M-1 | `media_fetch` SSRF fence is lexical only — no DNS/IP normalization, no redirect re-validation; `application/octet-stream` accepted | `media_fetch.rs:16-49,53-70,111-117`; `commands/browser_cmd/media.rs:81-105` | Resolve DNS; reject loopback/private/link-local incl. IPv6-mapped; `redirect: Policy::none()` or re-check every hop; host allowlist |
| M-2 | Browser actions trust caller-supplied `"origin":"user"` and self-minted authorization tokens | `browser/runtime/dispatch.rs:30,54-60`; `policy.rs:150-165,311-425`; `commands/browser_cmd/control.rs:143-159,357-363` | Derive origin from a native input token; do not let the same IPC caller mint its own authorization |
| M-3 | Publication gate bypass on restore/rollback/switch | `validate_publication_gate` only in `save.rs:66`, `combine.rs:176`, `delta_apply.rs:233`; not in `history.rs:21-89,101-273` or `branch.rs:60-158` | Call gate before staging/materializing on all three paths |
| M-4 | Unowned clip scalars and wholesale defaults on subsystem state | `merge/entity.rs:303-320` conflicts recorded but no schema owner for `metadata`, `is_merged`, `source_fps`, …; `adapter/clip.rs:258-265,284-305` `unwrap_or`/defaults | Give each persistent field exactly one owner; fail closed on missing/invalid |
| M-5 | Aggregate decompression unbounded across chunked snapshots | `objects_chunked.rs:206-233` — 64 MiB per chunk, total checked only after all chunks; manifest up to 4 MiB | Running global cap + max entry count checked before each read |
| M-6 | Write-side symlink/junction gap; object writers skip `verify_secure_path` | `secure_path.rs:15-81`; `repository/objects.rs:26-59`; `objects_chunked.rs:52-59,145-170`; `atomic.rs:46-49` | Call `verify_secure_path` before every object/chunk/manifest write; non-following temp handles |
| M-7 | Unbounded project-file and recovery-candidate reads | `octavius-app/persistence_ops.rs:74-84`; `octavius-format/src/lib.rs:140-142`; `commands/vcs.rs:491` | Bounded reads (64/256 MiB) at these boundaries |
| M-8 | Facade is not the only write path; declined commands not reconciled | `dispatch-facade.ts:1-10,168,192-203`; `menu-bar.tsx:857-867`; `timeline.tsx:244-253`; `timeline-drag-session.ts:91-110`; `atomic-commands.ts:19-39` | One exported batch helper owning begin→dispatch→decline→cancel→reconcile; enforce `skipHistory` in router |
| M-9 | Unencoded IDs injected into upstream URLs carrying Bearer secrets | `constants/api.ts:40,41,46`; `api/render/route.ts:32,36,68-73`; `api/render/[id]/route.ts:17-23` (hardcoded host + `COMBO_SK`); `api/transcribe/[id]/route.ts:17-19` | Validate ID shape; `encodeURIComponent`; use configured base URL everywhere |
| M-10 | No webview CSP/security headers in the Next shell | `next.config.ts:3-68`; `app/layout.tsx:39-61` | Strict CSP + `frame-ancestors`/`referrer-policy`/`permissions-policy`; remove the static inline-style sinks first |
| M-11 | `innerHTML` text-measurement sink attaches unfiltered markup to `document.body` | `utils/text.ts:47-63,79-83,110,133-159`; caller `scene/interactions.tsx:631-647`; no DOMPurify in `src/` | Use `textContent` for measurement or an allowlist sanitizer |
| M-12 | Production behavior mutable via URL/console flags | `native-authority.ts:49-50,87-101` (`?nativeAuthority=0` → dual-writer mirror); `render/shared/debug-config.ts:35-47`; `use-native-runtime.ts:37-49` (`runtime_port`); `next.config.ts:8-13` keeps console.error/warn | Dev-only gating + persistent visible warning; ignore port override in production |
| M-13 | Model-controlled URLs/commands forwarded with only `z.string().url()` | `ai/tools/browser-tools.ts:443-453`; `research-tools.ts:37-64`; `native-content-driver.ts:186-188` | HTTPS-only + IP/private denylist before invoke; runtime schema validation |
| M-14 | Local-trust WebSocket handshakes have no token/origin; server-supplied paths/URLs consumed | `use-native-runtime.ts:37-49,65,137-161`; `interchange/runtime-client.ts:37-43,162-219,306-309` | Per-session token; validate returned paths inside expected output dir; verify build_id |
| M-15 | Session token exposed in argv/stdout and a printed URL | `bootstrap/src/launcher.rs:26-36,44-58` (`--token`, `println!("Token: {}", token)`) | Pass over stdin/protected file; never print |
| M-16 | Ephemeral port TOCTOU (bootstrap + browser host) | `bootstrap/src/launcher.rs:99-106`; `chromium_host/process.rs:132-139` — bind/read/drop then child binds | Hold listener until child inherits socket; verify owner |
| M-17 | Unbounded AI response/SSE buffers; O(n²) redaction | `ai/gateway/http.rs:38-52` caps requests only; `generate.rs:39-42`; `streaming.rs:81-106`; `ai/security.rs:56` | Cap response bytes; cap SSE partial buffer; linear-time case-insensitive scan |
| M-18 | UTF-8 boundary panic in `/check-asset` | `http_server.rs:400-416` — `&req.hash[..req.hash.len().min(16)]` | `chars().take(16).collect()` |
| M-19 | Package job reads entire staged assets into memory; no count/size budget | `package_job.rs:76-81,208,217` with 500 MB staged assets | Stream with `io::copy`; enforce total budget and max entries |
| M-20 | CI hardening gaps | `.github/workflows/*.yml` — mutable action tags, no `permissions:`, no timeouts, untrusted PR JS; asymmetric canonical-parity push filters (`canonical-parity.yml:8-16` vs `:19-31`) | SHA-pin actions; `permissions: contents: read`; tokenless PR job; timeouts; symmetric filters |
| M-21 | Dependency policy too permissive | `deny.toml:10,41-46` — stale ignores allowed, wildcards allowed, multiple versions warn; `package.json` caret/major pins, `link:../../connector`, `.npmrc legacy-peer-deps=true` | Enforce exact pins, `deny`, reason+expiry on ignores |

## 5. P2 — Hardening / hygiene (Low / Info)

- `core:event` default includes `allow-emit`/`allow-emit-to` (`gen/schemas/acl-manifests.json:1`), so injected webview code can spoof `octavius://project-changed` etc.; no native listeners consume them outside tests (`Low`). Drop the permission if the UI only listens.
- Unconditional `eprintln!("[media-debug] …")` in `commands/media.rs:124,126,597,628,635-650` leaks full paths/asset IDs to logs; `RUST_LOG` from env (`app.rs:16-21`). Guard with `cfg!(debug_assertions)`.
- `apps/desktop/src-tauri/src/bin/chrome_launch_probe.rs:84-95,119-131` ships a binary that launches any `--exe` with arbitrary `--profile`; Cargo auto-discovers bins (`src-tauri/Cargo.toml:7-13`). Gate behind a non-default feature / `cfg(debug_assertions)`.
- `bake_job.rs:252` falls back to `ffprobe` from PATH if the pinned resolver fails; `OCTAVIUS_BROWSER_EXE` env override (`chromium_host/process.rs:51-62`) launches any executable. Fail closed in release.
- `bootstrap/src/install.rs:20-48` downloads and extracts a runtime ZIP from GitHub with no checksum/signature verification then executes it (TLS verified). Pin and verify SHA-256.
- `reader.rs:58-71` accepts uppercase object hashes while `operations/mod.rs:29-31` rejects them; `objects.rs:26-35`/`reader.rs:195-217` label gzip as `Zstd`; `atomic.rs:104-114` `sync_dir` is a no-op on Windows (no power-loss guarantee); `:118-164` timestamp-based temp cleanup can remove a slow writer's temp file; `objects.rs:26-35,41-43,54-56` short-circuit on `path.exists()` without verifying existing content.
- Documentation overstatement: `specs/canonical-text-schema/CONTRACT.md:3,95,99` claims "CLOSED … enforced" / "PRODUCTION-CERTIFIED"; `gap-audit.md:110-116` says "PRODUCTION-CERTIFIED" then "14/20 integration suites green"; `verify/parity/PARITY_REPORT.md:5-7,65-74` says GATE 2 "NOT RUN". These are dated claims, contradicted by the red mandatory gate on current HEAD.

**Positive controls observed (do not regress):**
- AI gateway: OS keyring storage, secrets zeroized and never returned to JS (`ai/credentials.rs:6-18`), redaction of Bearer/prefixed/`?api_key=` values (`ai/security.rs:16-91`), pinned preset endpoints, bounded/cancel-cooperative retries that refuse replay after output (`ai/gateway/http.rs:85-138`), 8 MiB rotating redacted trace queue (`ai/trace.rs:30-40,142-167`).
- Media/browser path containment with redacted error messages (`media_providers/resolution.rs:149-205`, `browser/path_policy.rs:33-57`); staging IDs validated (`mask-intel/staging.rs:119-178`).
- Pinned ffmpeg/ffprobe with SHA-256 validation (`decoder/src/ffmpeg.rs:181-222`); Chromium CDP bound to loopback with no sandbox-disabling flags.
- VCS: real OS-kernel locks, atomic write→fsync→rename, bounded/hash-verified reads, unique-MCA merge base in production combine (`operations/combine.rs:77-99`), engine-level staleness guard (`operations/combine.rs:55-64`), conflict recording for formerly silent scalars (`merge/entity.rs:254-320`).
- Preview isolation **is** enforced in both Rust and TS (`historical_preview.rs:1-7,60-117`, `store.ts:249-252`, `historical-preview.ts:92-152`); the old R1 note is stale.
- No hardcoded secrets or `.env` files found in `apps/editor-ui`; `dangerouslySetInnerHTML` uses only a static style constant; no `eval`/`new Function`/`postMessage` origin-handler found in searched `src/`.

**Known-issue verification (skill §18):**

| Item | Status | Evidence |
|---|---|---|
| R4 combine legacy merge-base | **FIXED** | `operations/combine.rs:77-99` uses `find_unique_merge_base`, rejects ambiguous/unrelated |
| R2 branch-switch guard | **OPEN** | H-7 above (`branch.rs:64-83`) |
| R1 Preview hydrates live store | **FIXED** | `historical_preview.rs`, `store.ts:249-252` |
| Combine defaults to "ours" | **OPEN** | H-7 (`combine-dialog.tsx:125-130`) |
| flip/anchor adapter ownership | **FIXED** | `schema/clip_transform_schema.rs:22-25`, `adapter/mod.rs:88` |
| Unowned clip scalars | **PARTIAL** | engine records conflicts, no owner for several fields (M-4) |
| Combine expected-head | **ENGINE FIXED, UI OPEN** | `combine.rs:55-64` enforces; dialog passes no third arg |

---

## 6. Prioritized remediation order

**P0 (before any distribution):** C-1…C-5, H-1…H-13. In particular: authenticate the export runtime; delete/replace the two destructive recovery commands; validate every persisted identifier; remove `'unsafe-eval'/'unsafe-inline'` and narrow asset/CSP scope; contain all path-taking IPC commands; bind AI secrets to approved URLs; propagate working-file write errors; recompute commit hashes; sanitize `job_id`/ZIP entries; gate the two Next API routes; route audio edits through the facade; fix the red CI gate and dependency advisories; add signing/updater; add the release profile.

**P1 (first patch release):** all M-1…M-21, with negative tests for each (unauthenticated `Hello`+`ExportSubmit` rejected; traversal in `job_id`/`packagePath` rejected; malformed `refs.json` rejected; failed working-file write returns error; dirty branch switch prompts; stale combine rejected; SSE without terminator truncated).

**P2 (hardening backlog):** Low/Info items plus re-verification of doc claims after P0/P1 land.

Per the project standard: **lose the speed, keep the data; show evidence, never claim done without it.**

---

## 7. Coverage, unknowns, and handoff

**Covered:** the five in-scope deep-audit subtrees (Tauri shell, engine/VCS, editor-ui, export/AI/browser, build/release/deps) plus targeted cross-checks of call paths. **Not covered by instruction:** `connector/`, `filmcraft-main/`, `native/`, `packaging/`, `power-word-detection/`. **Not covered generally:** `.next/`, `out/`, `node_modules/`, binary artifacts, Rust third-party crate internals, Chromium internals. **Not performed:** dynamic exploitation, `cargo test`, `next build`, `tauri build`, `cargo deny` (not installed), live network interception, exhaustive advisory scan (OSV batch of 35 selected desktop crates only), power-loss testing.

**Key unknowns:** (1) whether the shipped runtime is the in-repo `native-export-runtime` or the downloaded `trimora-runtime` — the latter may differ on token handling; (2) whether the two Next API routes are network-reachable from the packaged shell; (3) whether excluded `packaging/` supplies external signing/updater steps; (4) whether a `custom` provider credential is configured in real deployments; (5) actual runtime reachability of each 249 IPC command from UI code (the gate's 56 findings show drift but not exploitability).

**Handoff:** start with C-1/C-2/C-3/C-5 (authenticated runtime, destructive delete, persisted-ID containment, path/ZIP injection), then H-1/H-2/H-3/H-4 (webview boundary), then H-5/H-6/H-7/H-8 (silent data loss), then H-11/H-12/H-13 (release pipeline). Re-run `node verify/bridge-wiring-gate.mjs --recount` until it is green; re-audit the actual production call paths, not just the functions. Trap to avoid: treating the capability file as a security boundary — it covers Tauri core plugins only, not the 249 custom commands.
