# Detailed Engineering Remediation Plan — Open Source & Production Distribution

**Status:** PLAN ONLY. No source file, config or workflow was changed by this document.
**Date:** 2026-11-26
**Basis:** `docs/FINAL_SECURITY_DISTRIBUTION_AND_OPEN_SOURCE_REVIEW.md` (cross-verified, read-only).
**Skills applied:** reverse-engineer-anything (staged evidence workflow), craft-anything (brief → hypotheses → findings → handoff; Observed/Derived/Inferred), octavius-studio-engineering (fail-closed integrity, candidate-project rule, typed ownership, test cascade, eight-state reporting).

---

## 0. Read this before anything else

### 0.1 One decision you must make first

You said: *"we are open sourcing this just because we don't want it to get reverse engineered."*

Those two goals conflict. **Open sourcing publishes the source.** After you push the repository, a person does not need to reverse engineer anything — they run `git clone`. Your own design document already records the correct engineering position (`docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/implementation/VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md:66,756,2196,3148`): "Preventing reverse engineering. Not achievable for a local desktop application… cost-raising only."

| Goal | What actually achieves it |
|---|---|
| Transparency, community trust, outside bug reports, contributor base | Open source the repository with clean licenses, notices, CONTRIBUTING/SECURITY docs |
| Stop people reading/stealing your logic | **Not achievable** in a client-side desktop app; only raise cost (strip symbols, no source maps, no raw `.ts` in bundle, server-side secrets). Do not open source. |
| Both | Open source the **engine/format** and keep a small proprietary distribution layer — but this must be a deliberate license/architecture decision, not an accident. |

**Gate 0 decision:** choose one. Every later work package assumes "open source the repository"; if you choose anti-reverse-engineering instead, skip WP-16/WP-17 publication steps but keep WP-18.

### 0.2 Scope of this plan

Prior audits excluded `connector/`, `filmcraft-main/`, `native/`, `packaging/`, `power-word-detection/`. **You cannot publish "the entire repository" and keep those excluded.** Before publication they must be audited for: secrets, licenses, binaries, personal data, build necessity, and proprietary labels. In particular `packaging/` contains the release/MSI scripts that the review flagged as broken (README `:1720-1721`) — it is **required scope** for WP-09 even though it was previously excluded.

`docs/AGENTS.md` is a pasted audio prompt that `docs/00_INDEX.md:21` marks "record only, not instructions". It is not an instruction source for this work.

### 0.3 How to use this plan

Each work package (WP) has: **Why**, **Current evidence**, **Target**, **Implementation steps**, **Tests**, **Acceptance**, **Dependencies**. Do not mark a WP done on "code written" — mark it done only when its acceptance evidence is pasted into the maintenance log. Per the project standard, distinguish: `Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`.

---

## 1. Engineering principles for the remediation (non-negotiable)

1. **Correctness before convenience. Data integrity before successful execution.** Never weaken validation to make a test pass.
2. **Fail closed.** Invalid state → typed error → preserve original → publish nothing partially valid. No `let _ =` on durable writes.
3. **Candidate-project rule for all mutations** (clone → mutate candidate → validate → publish). The shell currently uses plain `save_version` on a live clone (README `:1722`): close that gap or document it as accepted.
4. **One owner per persistent property.** Typed identifiers; no untyped JSON as authoritative model.
5. **Bounded reads, bounded decompression, canonical containment, OS-kernel locks, hash verification on read.**
6. **The UI never overrides authoritative native state.** One write path; errors surfaced accurately.
7. **Every change gets a test at the matching level** plus a negative test. A green suite is not integration evidence.
8. **Line limits:** ≤320 lines compliant, 321–400 warning, >400 not permitted without recorded exception. Checker: `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py rust/engine/crates/octavius-vcs`.
9. **Verification cascade:** `cargo check` per edit → targeted test binary for touched behavior → affected crate → workspace only at acceptance. Do not run the full suite mid-flight.
10. **Honest reporting:** exact test counts, verbatim tails, stated limitations; "compiles" ≠ "production-ready".

---

## 2. Phase map and gates

| Phase | Name | Contents | Exit gate (all required) |
|---|---|---|---|
| **0** | Decide & prepare | Gate 0 decision; audit newly in-scope folders; set up LICENSE/NOTICE skeleton; branch strategy | Written decision; no unaudited folder in publication set |
| **1** | P0 active security | WP-01…WP-08 | Every P0 WP has acceptance evidence; independent re-audit of the production call paths |
| **2** | Safe distribution | WP-09, WP-10, WP-18 | Signed artifact produced; updater verified end-to-end; gate green; audits in CI; release profile applied |
| **3** | Open-source publication | WP-16, WP-17 | Licenses/notices compliant; history scanned; personal data scrubbed; docs present; fresh-clone build passes on new host |
| **4** | Code maturity debt | WP-12…WP-15 | All silent-success paths removed; bounded reads; facade sole write path |
| **5** | VCS re-enable (later) | WP-11 | Dormant defects fixed + independent audit + full E2E (create→save→branch→merge→restore→fresh process) |

**Rule:** Phase 2 must not start until Phase 1's gate is green. Phase 3 must not start until Phase 2's gate is green.

---

## 3. Work packages

### WP-01 — Make "VCS disabled" a real boundary; fix destructive recovery
**Why (Critical, live):** `VCS_ENABLED=false` is checked only in `state/core.rs:439` and the TS client (`native-vcs-client.ts:29,37`), but `app.rs:137-170` registers ≈256 handlers including 35 VCS commands; four skip the guard (`commands/vcs.rs:469,481,527,551`). Two delete a file, all siblings and the parent directory (`vcs.rs:491-517`, `527-546`) with swallowed errors and unconditional success.

**Target:** no VCS/recovery command can be invoked in a release build without the feature; recovery accepts a session ID and cannot touch anything outside the app-owned Recovery folder; errors propagate.

**Steps:**
1. Add a Cargo feature `vcs` (default **off** in the desktop shell). Wrap the 35 VCS command functions *and* their `generate_handler!` entries in `#[cfg(feature = "vcs")]`. Do the same for the four recovery commands unless recovery is explicitly re-enabled.
2. If recovery must remain available while VCS is off, keep only `scan_recovery` and `trigger_recovery_snapshot`; remove/recover-gate `recover_candidate`/`discard_recovery_candidate` until fixed.
3. Change both destructive commands to take `session_id: String`; derive `path = recovery_root(&base_dir).join(validated_session_id)`; validate the ID as `^[0-9]+-[0-9]+$`; `canonicalize` and require `starts_with(canonical_recovery_root)`; delete **only** that session dir.
4. Replace every `let _ = std::fs::remove_file/remove_dir_all/atomic_write` in those commands with `?` or explicit error collection; return `Ok(false)`/`Err` on failure.
5. Remove the client-side-only no-op (`native-vcs-client.ts:29,37`) as the *security* mechanism; keep it only as UX.
6. Add UI warning if a user tries a disabled command, derived from a native capability query, not a constant.

**Tests:** unit (session-ID validator rejects `..`, separators, absolute, drive letters); contract (command with `session_id` outside Recovery root returns error and filesystem unchanged); integration (create two sessions, discard one, other intact); E2E (invoke via Tauri IPC from a test page → rejected/absent); negative (crafted path `C:\Users\...\Documents\notes.txt` deletes nothing).

**Acceptance:** `cargo check -p octavius-tauri-shell`; targeted test binary; `node verify/bridge-wiring-gate.mjs --recount` still parses; paste verbatim output. No VCS command appears in the release binary (`strings` on built exe must not contain `octavius_vcs_discard_recovery_candidate`).

**Dependencies:** none. **Do this first.**

---

### WP-02 — Authenticate the export runtime
**Why (Critical):** `session.rs:56-58` ignores token; `server.rs:49` `is_allowed_origin` has zero call sites (compiler warning exists in build logs); `server.rs:85-99` names `_allowed_origins`; CLI has no `--token` (`main.rs:28-51`).

**Target:** every WS connection presents a token in the first message and an allowed Origin; mismatches close the connection.

**Steps:**
1. Add `--token` to the runtime CLI (`main.rs`) and pass it to `server::run`; remove the 86,400 s default override (`main.rs:40-42,190`) in favour of `config.rs:3` 300 s or a documented value.
2. In `session.rs`, change `ClientMessage::Hello` to carry `{ token }`; compare with constant-time equality against the server-held token; reject before any `ExportSubmit` is accepted.
3. Call `is_allowed_origin(...)` in `handle_connection` **before** `accept_async`; delete the comment "deferred to browser".
4. Bind token to connection state; re-check on every subsequent message.
5. Fix `bootstrap/src/launcher.rs:36,47,55-58`: pass token over stdin/0600 file, not `--token` argv and not `println!`.

**Tests:** unit (origin matcher: localhost/127.0.0.1 allowed, evil.example rejected, port mismatch rejected); contract (Hello with wrong token → `HelloRejected`, no job accepted); integration (submit export without token → no output file created); negative (Origin spoof, replayed token on second connection).

**Acceptance:** verbatim test output; grep shows zero `LocalTrusted mode: accept all` comments in release path.

---

### WP-03 — Remove caller-controlled paths and ZIP entry names
**Why (Critical):** `job.rs:103-109` raw `job_id`; `package_job.rs:88-91,206-220` raw `packagePath`; **new** `package_job.rs:152-171` raw `bakeId`/`file` → `export_dir.join(file)` → `std::fs::read` → ZIP entry; `messages.rs:383-394` `manifest: serde_json::Value` unvalidated; `/import` unauthenticated 500 MB (`http_server.rs:122,242-247`).

**Target:** no filesystem path or ZIP entry name derives from an untrusted string.

**Steps:**
1. Create a shared validator in `protocol`/`runtime`: `safe_component(s)` → only `[A-Za-z0-9._-]`, length 1–128, reject `..`, `.`/`..` components, separators, `:` and absolute prefixes.
2. `job.rs`: generate output file name server-side (`Uuid::new_v4()`), ignore client `job_id` for filesystem/URL.
3. `package_job.rs`: validate `packagePath`, `bakeId`, `file` and `media_id` with `safe_component`; use `Path::new(x).file_name()` for names; assert joined path still `starts_with(package_name)` before `start_file`.
4. `manifest.bakes[].file`: resolve `export_dir.join(file)`, canonicalize, require containment under canonical `export_dir`; missing file → typed error, no ZIP.
5. `http_server.rs`: require runtime token on `/import`; reject unlisted CORS origins (no fallback at `:56-69`); keep existing containment at `:150-170` and hash-based uploads at `:326-346`.
6. Stream staged assets with `std::io::copy` and enforce total byte/entry budgets (`package_job.rs:208,217`).
7. Fix UTF-8 panic at `http_server.rs:413` with `chars().take(16).collect::<String>()`.

**Tests:** unit (`safe_component` table incl. `..\`, `C:`, `/`, `baked/../../secret`); contract (package with malicious `bakes[].file` → rejected, no file read); integration (ZIP listing contains no `..` and no absolute entry); negative (unauthenticated `/import` → 401).

**Acceptance:** verbatim test output; ZIP produced from a fixture manifest listed with `unzip -l` showing only flat safe names.

---

### WP-04 — Webview security boundary
**Why (High):** `tauri.conf.json:23` `'unsafe-eval'`, `'unsafe-inline'`, `connect-src https: … wss: … ws://localhost:3000`, `frame-src 'self' https:`; `:24-35` asset scope includes user Videos/Pictures/Music/Downloads; `next.config.ts` adds no headers.

**Target:** no inline/eval script, explicit network allowlist, asset scope only app-owned data.

**Steps:**
1. Remove `'unsafe-eval'` and `'unsafe-inline'` from `script-src`; move any inline handlers into bundled scripts or nonce/hash them.
2. Replace `connect-src https:` with exact hosts actually used (list them in a comment and in SECURITY.md); remove `ws://localhost:3000`, `wss:`, and `frame-src https:` from production config; move dev values to a dev-only config overlay.
3. Narrow `assetProtocol.scope` to `$APPDATA/projects/**` and a strictly paired `$TEMP/native-export/**`; grant user-picked media at runtime with `asset_protocol_scope().allow_file()` (pattern already at `commands/media.rs:425`).
4. Add `frame-ancestors 'none'`, `referrer-policy no-referrer`, `permissions-policy` via `next.config.ts` `headers()` or Tauri config.

**Tests:** contract (CSP parser asserts forbidden tokens absent); integration (navigate to a page with inline script → blocked); E2E (asset URL to `$HOME/Downloads/...` → denied).

**Acceptance:** verbatim CSP string in config; test output.

---

### WP-05 — One path-containment helper for every IPC path
**Why (High):** `capabilities/default.json:6-14` grants little, but ≈256 custom commands take raw strings and use `std::fs` directly: `system.rs:95,105`, `project.rs:65-75`, `media.rs:666-692`, `400-425`, `701-716`, `export.rs:178-209`, `vcs.rs:302-352`.

**Target:** no command accepts an arbitrary absolute/`..` path.

**Steps:**
1. Implement `fn contained_path(root: &Path, raw: &str) -> Result<PathBuf, DomainError>` in a shared shell module: reject absolute, `..`, UNC, reparse points; `canonicalize` both; require `starts_with`.
2. Apply to every path-taking command; whitelist roots per command (`assets_base`, `app_data_dir`, chosen project dir, export temp dir).
3. For "save project" keep user-chosen path but require an explicit native dialog token or containment in the current project directory.
4. Add a contract test that enumerates all registered commands with a `path`/`output_path`/`out_dir` argument and asserts each calls `contained_path` (or is explicitly allow-listed with a reason).

**Tests:** unit (traversal/absolute/UNC cases); contract (each path command rejects malicious input); integration (save/export to allowed path succeeds); E2E (drag a file from outside → error shown).

**Acceptance:** gate script output listing all path commands covered; verbatim test tail.

---

### WP-06 — Bind AI credentials to an approved endpoint
**Why (High):** `ai/gateway/types.rs:6-11` accepts `base_url`; `ai/providers.rs:129-139` any HTTPS host; `ai/security.rs:102-117` scheme-only; `ai/gateway/discover.rs:21-22` attaches bearer secret; `credentials.rs:209` keyring entry by provider only.

**Target:** a credential cannot be sent to a URL the user did not approve natively.

**Steps:**
1. Persist `base_url` with the `custom` credential (keyring entry `llm/custom` value includes approved URL); ignore webview-supplied `base_url` for a configured provider.
2. Require an OS-level confirmation to change the approved URL; log the change (redacted).
3. Add DNS resolution + IP classification to `validate_provider_url`: reject loopback, private, link-local, multicast, IPv6-mapped forms; re-check after redirects; `redirect: Policy::none()` or revalidate each hop.
4. Cap response/SSE bodies (`generate.rs:40`, `stream_sink.rs:160`) and make redaction O(n) (`security.rs:56`).
5. Cap concurrent streams (`credentials.rs:327-334`) with a semaphore.

**Tests:** unit (URL validator table); contract (webview override ignored); integration (request to attacker host never carries bearer); negative (DNS rebinding / redirect to 127.0.0.1 blocked).

**Acceptance:** verbatim tests; no live secret value in logs or handoff (craft-anything rule).

---

### WP-07 — CDP control channel
**Why (High):** `chromium_host/process.rs:190-191` debugging port on loopback, no app auth; `cdp_client.rs:138-139,299-320` trusts `webSocketDebuggerUrl` verbatim.

**Target:** only the app's own browser can be controlled.

**Steps:** random port; local token or CDP-over-pipe; validate debugger URL is `ws://127.0.0.1:<expected-port>/...` before connect; strict Origin; keep no `--no-sandbox`/`--disable-web-security`; forbid `OCTAVIUS_BROWSER_EXE` in release or require the same completeness/hash checks (`process.rs:49-62,78-100`).

**Tests:** contract (attacker WS endpoint rejected); integration (browser still starts and agent can navigate); negative (local process without token cannot attach).

---

### WP-08 — Export worker reliability
**Why (High):** `export.rs:372-373` detached thread; `export_manager.rs:119-121` single-flight; if it panics the job stays Running and blocks all later exports; `config.rs:3` 300 s vs `main.rs:40-42,190` 86,400 s; README `:1720-1721` release script broken, MSI omits browser runtime.

**Target:** a failed worker never blocks the queue; one documented install/update path.

**Steps:**
1. Wrap worker body in a guard that marks the current job `Failed/Cancelled` on panic/timeout and releases the running slot; re-spawn on next submit.
2. Add a watchdog (e.g. 2× expected max) that kills and settles a stuck job.
3. Align idle timeout; `let _ = app.emit(...)` (`export.rs:143,571`) → retry/log so UI learns completion.
4. Fix release script and MSI staging (in-scope expansion to `packaging/`); add a smoke test that installs the artifact and starts the browser runtime.

**Tests:** unit (queue state machine); integration (force worker failure → second export runs); E2E (install artifact → export a 5 s clip → output exists).

---

### WP-09 — Release engineering: signing, updater, hardened profile
**Why (High):** `tauri.conf.json:38-51` no `signingIdentity`/`updater`/`pubkey`; desktop `Cargo.toml:151` own workspace with no `[profile.release]`; engine/export profiles at `rust/engine/Cargo.toml:72-77`, `rust/export/Cargo.toml:137-142` do not apply to the shell.

**Steps:**
1. Add to `apps/desktop/src-tauri/Cargo.toml`: `[profile.release]` `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip="symbols"`, `debug=0`, `debug-assertions=false`, `incremental=false`.
2. Add `tauri-plugin-updater` with committed minisign public key, HTTPS endpoints, signature verification and `minVersion` downgrade guard.
3. Add `bundle.windows.signingIdentity`; store certificate in CI secrets; sign MSI/NSIS.
4. Add `--remap-path-prefix` via `.cargo/config.toml` to remove developer paths.
5. Forbid `OCTAVIUS_SKIP_BROWSER_VERIFY`/`OCTAVIUS_SKIP_FFMPEG_VERIFY` (`build.rs:159,242`) in release CI.
6. Produce an SBOM (`cargo sbom`/Syft) and attach to release.

**Tests:** contract (updater rejects tampered/unsigned payload and older version); integration (build release → `strings` shows no developer path); E2E (install signed artifact → update end-to-end).

---

### WP-10 — CI and dependency enforcement
**Why (High):** `node verify/bridge-wiring-gate.mjs --recount` → FAIL 56 problems on every push/PR; `pnpm audit` 7 critical/48 high; `zip 0.6.6` with unignored critical advisories; no `cargo deny` in CI; actions not SHA-pinned; no `permissions:`/timeouts; asymmetric parity push filters.

**Steps:**
1. Fix the 56 gate findings with real contract tests (36 unwired invokes, 3 events, 8 stale entries, 8 non-provable contract tests). Never add an entry without reason + ledger + real test.
2. Upgrade `next`, `axios`, `undici`, `sharp`, `zip ≥ 9.0.5`, `rustls ≥ 0.23.46`, `tokio ≥ 1.53.3`, `url ≥ 2.5.9`; pin exact versions; remove stale ignores.
3. `deny.toml`: `unused-ignored-advisory = "deny"`, `wildcards = "deny"`, `multiple-versions = "deny"` where feasible; ignores must be `{id, reason, expiry}`.
4. CI: SHA-pin actions, `permissions: contents: read`, `timeout-minutes`, tokenless untrusted-PR job, `pnpm audit --prod --audit-level=high`, `cargo deny check advisories` for all three workspaces, symmetric parity filters.
5. Make the gate a required status check on the new host.

**Tests:** gate verbatim green; `pnpm audit --prod` clean at high; `cargo deny check advisories` clean.

---

### WP-11 — Dormant VCS defects (Phase 5 only)
Fix before re-enabling: unvalidated `Project.id`/`refs.json` IDs (`model.rs:947-950`, `refs_manifest.rs:239-260,430-482`), commit hash bypass (`reader.rs:253-263`), swallowed working-file writes (`vcs.rs:276,383,457,500,712,730`), branch-switch R2 (`branch.rs:64-83`), Combine "ours"/expected-head (`combine-dialog.tsx:108-111,125-130`), migration `backup_path` (`migration/recovery.rs:15-22,205-230`), publication-gate bypass, unowned scalars, chunk decompression cap, write-side symlink containment. Add the negative tests listed in `docs/PRODUCTION_SECURITY_AUDIT_2026-11-26.md` §6 and run a full E2E in a fresh process. Do not re-enable on a green unit suite alone.

---

### WP-12 — API routes are dev-only
They do **not** ship (`build-tauri.mjs:13-25`), but `caption-backend/route.ts:50,93-149` and `research/download/route.ts:9-21,40-44,121-126` are unguarded if someone runs `next start`. Add `if (process.env.NODE_ENV === "production") return 404/410`, remove `shell: true`, use a fixed interpreter, cap/sanitize SSRF with DNS resolution and revalidated redirects, remove the GET passthrough. This is source hygiene for open source, not a shipped-app blocker.

---

### WP-13 — Error surfacing: remove silent success
**Evidence:** `vcs.rs:500,507-517,533-543`; `ai/gateway/config.rs:49,53`; `export.rs:143,571`; `atomic.rs:68,109`; `autosave.rs:126`; `recovery.rs:279`; `project.rs:69-71` (0-byte notice).
**Target:** no operation reports success when a durable effect failed.
**Steps:** replace `let _ =` on durable operations with `?`/error aggregation; make `bytes` reflect actual bytes written; emit/retry UI events; replace `.expect`/`.unwrap` on cross-thread paths (`still_acquisition.rs:91-96`, `video_provider.rs:812-815`) with returned errors; add a dirty indicator from `store.revision()` vs `saved_revision` (not from disabled VCS state). **Tests:** fault-injection (read-only project file, disk-full simulation) → visible error, no success notice.

---

### WP-14 — Bounded reads and trustworthy tools
**Evidence:** `persistence_ops.rs:75` whole-file `fs::read`; `media_probe.rs:101-114` unbounded `read_to_end`; `bake_job.rs:252` fallback to PATH `ffprobe`; `media.rs:342-346` asset-sync failure logged only.
**Steps:** 64/256 MiB bounded reads; cap ffprobe pipe drain and kill child on overflow; fail closed when pinned tool missing; surface asset-sync failure to UI; keep 2 GiB upload cap and 10/15 s timeouts; cap preview edge via documented env only in dev.

---

### WP-15 — One write path, typed boundaries
**Evidence:** `dispatch-facade.ts:1-16,168,192-203` claims to be the only boundary; bypasses at `audio-track-ops.ts:94-101,117…215`, `audio-browser.tsx:211`, `menu-bar.tsx`, `timeline.tsx:244-253`, `timeline-drag-session.ts`, `atomic-commands.ts`.
**Target:** every content mutation goes through one helper that owns begin → dispatch → decline check → cancel → reconcile.
**Steps:** export a single `mirrorBatch`/`createEditorBatchDispatcher`; move `skipHistory` enforcement into the router; make local-only content dispatch an error in native-authority mode; add contract tests asserting no direct `engineStore.dispatch(setTrackEffects…)` outside the facade. Note `native-authority.ts:1-23` has no mode flag — do not reintroduce one.

---

### WP-16 — Open-source publication hygiene
**Blocking items:**
1. Add root `LICENSE` (MIT, matching Cargo declarations) and `NOTICE`.
2. Resolve GPLv3: tracked `ffmpeg.exe`/`ffprobe.exe` ×2 and `ffmpeg-core.wasm`; `ffmpeg.../LICENSE.txt:1,22` says static GPLv3. Either replace with LGPL-compliant builds or ship full GPLv3 text + source offer + attribution; verify `@ffmpeg/core` 0.12.10 license.
3. Consolidate `TRANSIT-ATTRIBUTION.md:1-96`, `LICENSE-THIRD-PARTY` files, cpAL/opus licenses into root NOTICE.
4. Remove 5 tracked binaries from git (Git LFS or fetch at build); Chromium binaries already correctly untracked.
5. Scrub personal data: `C:\Users\jishu\...` in `rust/export/crates/decoder/tests/target_video_bench.rs:7`, `docs/00_GOVERNANCE/PATH_MIGRATION.md:4`, `VERIFICATION.md:23`, `docs/10_UI_PORT_ATLAS/DEEP_ANALYSIS/06_EVIDENCE_INDEX/manifest-evidence.csv:6145`; author `samm329-ui` in README/native-export config; git author emails (rewrite history only if required).
6. Broaden `.gitignore` to `.env*`, `.npmrc`, `*.pem`, `*.key`; full git-history secret scan (prior sample bounded to 300/100 commits); rotate only if values found.
7. Replace `link:../../connector` (`package.json:63`, lockfile `:129-130`) with a published package or include/audit `connector/`; audit all newly in-scope folders.
8. Remove GitHub-specific nodes: `.github/` workflows must be re-authored for the new host; README badges pointing at `github.com/samm329-ui` (`:9-10`); git remotes; any "adopted"/vendored files you do not intend to publish. Decide history: squash/rewrite vs preserve — record the decision.
9. Rewrite "Proprietary & Octavius-Exclusive" docs (`expedition/05_...:4`, `02_...:113,122,127,136`) or remove them; retire internal audit dumps that leak paths/claims.

**Acceptance:** fresh clone on the new host builds without the excluded folders; `git ls-files` contains no secret values, no unintended binaries; license check passes; `pnpm audit --prod` and `cargo deny` clean.

---

### WP-17 — Governance and documentation for a well-maintained repo
Add: root `LICENSE`, `NOTICE`, `README` (updated, no stale counts), `CONTRIBUTING.md`, `SECURITY.md` (how to report, supported versions, response time), `CODE_OF_CONDUCT.md`, `CHANGELOG.md`, issue/PR templates for the new host, `MAINTAINERS.md`, release checklist, `docs/00_INDEX.md` regenerated, master implementation checklist with the eight states, and a maintenance log per change (implementation report + independent audit + checklist line + handover). Require every PR to update the relevant doc set. Keep `docs/AGENTS.md` explicitly labelled as historical record only.

---

### WP-18 — Source-recovery cost raising (not prevention)
1. Apply WP-09 release profile (`strip`, remap paths) — raises decompilation cost.
2. Add a build assertion in `scripts/build-tauri.mjs`: fail if any `.map` in `out/` has non-empty `sources`/`sourcesContent` (today: one 53-byte stub, verified).
3. Compile `out/_next/static/media/rotoscope.worker.0-hmitkq55t37.ts` (5,767 bytes, real source with comments) into a JS chunk; do not ship raw `.ts`.
4. Keep no secrets in client; endpoint inventory is public anyway.
5. Record in SECURITY.md: "Client-side code is extractable; we raise cost, not prevent." Do not add a no-RE EULA (conflicts with MIT declarations).

---

## 4. Verification protocol (mandatory)

- Per edit: `cargo check` (targeted workspace).
- Per WP: targeted test binary for the touched behavior; paste verbatim tail.
- Per phase: affected crate suites → workspace suite only at acceptance; `node verify/bridge-wiring-gate.mjs --recount`; `node verify/bridge-wiring-gate.test.mjs`; `node verify/upload-store-facade-gate.mjs`.
- Negative tests must be proven to redden when the guard is broken (mutation check), then restored and green.
- No "green" claim without verbatim output; killed/incomplete runs are "no result".
- Never quote Defender-scanned benchmark numbers as clean (docs/AGENTS.md historical rule — treated as data, but the discipline is sound).
- Line-limit checker at acceptance, not mid-flight.

---

## 5. Definition of done (per phase)

- [ ] Every WP acceptance evidence pasted into `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/` using the established pattern.
- [ ] Eight state per item recorded; no "production-ready because it compiles".
- [ ] Master checklist updated; `INDEX_AND_HANDOVER.md` updated.
- [ ] Independent audit performed by a session that did **not** implement the change, asking "what silent data loss is still possible?".
- [ ] Remaining limitations and unknowns written down, not omitted.
- [ ] No commit of docs-with-code without explicit approval (project rule: previous maintenance docs were uncommitted by user instruction) — confirm current commit policy with you before committing.

---

## 6. Risk register

| Risk | Mitigation |
|---|---|
| Removing VCS commands breaks a UI path that still calls them | TS client already no-ops (`native-vcs-client.ts:37`); add native capability query + UX message; run gate |
| Tightening CSP breaks inline styles/scripts | Move to bundled/nonce scripts; test in packaged shell before merge |
| Upgrading dependencies changes behavior | Pin exact versions, staged upgrades, full acceptance per upgrade |
| Signing key compromise | CI secret, least privilege, rotation procedure in SECURITY.md |
| Open sourcing exposes unknown history secret | Full history scan; rotate on finding; consider squashed history |
| GPLv3 non-compliance | Legal review + licensed alternative before publication |
| "Anti-RE" expectation unmet | Gate 0 decision recorded in writing; SECURITY.md states reality |

---

## 7. What this plan does not do

- It does not modify source, workflows, licenses or git history.
- It does not claim any test result; all verification above is a requirement, not a performed action.
- It does not cover the previously excluded folders beyond flagging them as required scope before publication.
- It does not resolve the Gate 0 decision for you.

**Immediate next action:** decide Gate 0 (open source vs anti-reverse-engineering), then I can implement WP-01 and WP-02 as the first code changes, with their tests and acceptance evidence, on your instruction.
