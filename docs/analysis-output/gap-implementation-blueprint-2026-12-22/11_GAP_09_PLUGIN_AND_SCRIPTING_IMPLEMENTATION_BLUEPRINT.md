# 11 · GAP-09 PLUGIN & SCRIPTING IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification.
  This document is one of the only two writes of the session.
- **Companion inputs:** drafts 09 and 07, `GAP_ANALYSIS_CODE_LEVEL.md`; all GAP-09
  anchors below were re-verified against source before citing.
- **Target hardware:** 8 GB RAM, GTX 1650-class GPU, Windows.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary is recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host. |

Everything described as future architecture is **PROPOSED**. Nothing in E3-E8 exists.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 Three different things are called "plugin" today

This disambiguation is mandatory before designing an extension system.

| Term in repo | What it is | Evidence |
|---|---|---|
| **Tauri plugin** | Host-framework extension (`dialog`, `fs`) | `app.rs:446-448` (only two registered) |
| **SoundCraft DSP plugin** | Internal audio effect/instrument implementing a Rust trait | `soundcraft-dsp/src/lib.rs:195`, `plugins.rs:19-52` |
| **Rack effect stage** | Internal per-clip export DSP stage keyed by kind string | `rust/export/crates/audio/src/rack/types.rs:64`, `rack/builder.rs:304-572` |
| **External / third-party plugin** | Does **not exist** | E1.6 |

Only the first is a loading mechanism, and it is Tauri's own compile-time plugin
set. The second and third are internal Rust abstractions with no dynamic loading.

### E1.2 Internal command interface (the strongest existing contract)

- One native reducer store: `Store::dispatch(&mut self, cmd: EditorCommand) -> bool`
  (`octavius-app/src/dispatch.rs:115`), with history-excluded commands reducing
  directly (`:119-126`) and undoable commands capturing bounded inverses
  (`:182-243`).
- One IPC entry point for editor intents:

  > `apps/desktop/src-tauri/src/commands/dispatch.rs:163-168`
  > ```rust
  > #[tauri::command]
  > pub(crate) fn octavius_dispatch(
  >     app: tauri::AppHandle,
  >     state: State<'_, AppState>,
  >     command: serde_json::Value,
  > ) -> Result<bool, String> {
  > ```

  It deserialises the JSON into `EditorCommand` and rejects invalid payloads
  (`dispatch.rs:182-184`), and refuses everything except a small view/transport
  allow-list while a historical preview is active (`:169-181`).
- A fenced, idempotent variant already exists:
  `Store::dispatch_fenced(tx_id, expected: RevisionFence, cmd)` returns a
  `TransactionReceipt` and enforces epoch/revision lineage and idempotent
  tx-id reuse (`octavius-app/src/dispatch_fenced.rs:211-235`).
- Every `EditorCommand` variant is classified once in an exhaustive registry with
  `OperationClass` (Content / PersistentUi / TransportMirror / NonUndoableContent /
  ProjectLifecycle) and `Reachability` (`octavius-core/src/command_registry.rs:17-44`).
  The registry size is pinned by test: `assert_eq!(COMMAND_REGISTRY.len(), 118)`
  (`command_registry.rs:464-465`), and adding a variant without registry entry is
  a compile error (`:10-11`).

**Assessment:** this is a real, typed, versionable command contract with
classification, idempotency and receipts. It is the natural seed for a public
scripting API. It is currently **internal** (frontend-only) with no stability
promise to external users.

### E1.3 Tauri IPC surface

- **274 registered commands**, all unique, declared in one macro
  (`app.rs:13-407`; verified by counting `octavius_*` entries: 274 total,
  274 unique). The macro is shared with headless IPC tests so registration
  drift is caught (`app.rs:8-13`).
- `tauri.conf.json` registers only window/security config; capabilities grant
  `core:default`, window title/max/min/toggle, `dialog:default`, `fs:default`
  (`capabilities/default.json:1-15`).
- Dev CSP allows `'unsafe-inline'` scripts and broad `https:`/`wss:`/localhost
  connect-src, with an asset protocol scope over AppData, temp export, and user
  media folders (`tauri.conf.json:22-36`). A production override file exists
  (`tauri.prod.conf.json`, per draft 09 §2.2) but its application depends on the
  packaging script (NOT TESTED).
- The command surface is a typed boundary but not a **stable** one: command
  names are Tauri string literals, payloads are ad-hoc serde structs, errors are
  mostly `String`, and nothing declares a version.

### E1.4 SoundCraft plugins, effect catalogue, render graph

- SoundCraft host trait: `pub trait Plugin: Send` (`soundcraft-dsp/src/lib.rs:195`)
  with `prepare/process/params/state/editor` lifecycle (`:195-274`).
- 31 built-ins in a `pub(crate)` static registry (`plugins.rs:19-52`), exposed
  only through `plugins()`, `create(id)`, `plugin_info(id)`
  (`lib.rs:352-368`). There is no registration function for an outside plugin.
- `PluginInfo` metadata is compile-time static (`&'static str`,
  `&'static [ParamInfo]`, `lib.rs:151-163`).
- Effect catalogues: 29 audio effect definitions generated into
  `octavius-core/src/audio_registry.rs:1-8` (header: generated from the TS
  registry, 29 entries), and 63 video effects mirrored in
  `octavius-core/src/effects.rs:3-9`.
- Render graph: `RenderNode` is a fixed 14-variant enum
  (`render-graph/src/types.rs:139-312`) built programmatically from the timeline
  (`builder.rs:32-434` per GAP analysis). There is no user-authored graph.
- Export rack: `Stage: Send + Sync` (`rack/types.rs:64`) instantiated by a
  `match` on a kind string (`rack/builder.rs:304-572`).

### E1.5 Dynamic-loading / ABI inventory (the decisive evidence)

A scoped search over first-party `*.rs` for `libloading|Library::new`, and for
`no_mangle`, gives:

| Location | Use | Classification |
|---|---|---|
| `rust/export/crates/mask-intel/src/ort_probe.rs:6`, `:55` | Load `onnxruntime.dll` and resolve `OrtGetApiBase` | ONNX probe only |
| `rust/export/crates/mask-intel/tests/performance_benchmarks.rs:71`, `:76` | Load `dxgi.dll` for a GPU factory benchmark | Test benchmark only |
| `rust/export/crates/curves-wasm/src/lib.rs:62-64`, `68`, `92`, `116` | `#[no_mangle] extern "C"` numeric exports for the editor's wasm build | Internal wasm facade, not an extension point |

No `libloading` exists in `rust/engine` or in the Tauri shell. There is no
plugin entry-point macro, no `extern "C"` host ABI, no manifest loader, no
discovery directory, no plugin permission model. **External plugin ABI: NOT
FOUND** in the boundary above.

### E1.6 OFX / VST / AU status

| Format | Repo evidence | Reality |
|---|---|---|
| VST3 | Only comments: "Hosted plugins pass it on (VST3 `processMode`, CLAP `clap.render`)" (`soundcraft-dsp/src/lib.rs:199`), and `idle()` mentions hosted plugins (`:213-216`) | No host code, no SDK, no loader. **NOT FOUND** |
| CLAP | Same comments only | **NOT FOUND** |
| OFX | No occurrence in first-party source | **NOT FOUND** |
| AU | No occurrence; AU is macOS-only, while the host is Windows-only (draft 09 §4.9) | **NOT FOUND** and out of platform scope |

The SoundCraft trait was *written to be hostable* by such a host (latency,
offline mode, editor handle, state blobs are all present), but no host exists.
This is a design seam, not an implementation.

---

## E2 · CHANGE INVENTORY

Staged so that each layer ships value before the next depends on it. All actions
are PROPOSED.

### Stage 0 · Contract hardening (no plugin code)

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-core/src/command_registry.rs` | 118-command classification | Modify | Add explicit API-stability flag per wire command | CMD-01 |
| `rust/engine/crates/octavius-app/src/dispatch_fenced.rs` | Fenced dispatch + receipts | Modify | Guarantee one semantics descriptor for ordinary and fenced paths | CMD-01 |
| `apps/desktop/src-tauri/src/error_envelope.rs` | Typed IPC errors | Modify | Public error taxonomy is a prerequisite for any SDK | CMD-01 |
| `rust/engine/crates/octavius-core/src/commands.rs` | Wire schema | Modify | Version the serde representation (unknown fields preserved) | CMD-01 |

### Stage 1 · First-party scripting API (in-process)

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-sdk/` (new) | Public, semver'd facade over the engine (project read, command submit, media read) | Create | One supported surface instead of exposing `octavius-core` internals | Stage 0 |
| `rust/engine/crates/octavius-script-host/` (new) | Embedded script runtime + sandbox | Create | User scripts without a native ABI | Runtime decision (PD-07) |
| `apps/desktop/src-tauri/src/commands/script.rs` (new) | Tauri commands: list/run/cancel scripts | Create | Follows existing single-flight worker patterns | Script host |
| `apps/desktop/src-tauri/src/app.rs` | Register new commands | Modify | 274-command macro is the single registration point (`app.rs:13-407`) | Commands final |
| `apps/editor-ui/src/features/editor/...` | Script panel | Create | Discoverability | UI design |

### Stage 2 · Declarative extension packs (no code execution)

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-core/src/audio_registry.rs` + `effects_registry.rs` | Effect definitions | Modify | Allow manifest-supplied *data-only* presets/definitions with provenance | Stage 0 |
| `apps/desktop/src-tauri/src/extension_manifest.rs` (new) | Parse/validate manifests | Create | One validator, fail-closed | Media/path policy |
| `%APPDATA%/Octavius/extensions/` (runtime dir) | Discovery root | Create at runtime | Matches AppData conventions (`tauri.conf.json:26-35`) | Installer |

### Stage 3 · Sandboxed out-of-process plugins (the real extension ABI)

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `apps/desktop/src-tauri/src/plugin_host/` (new: `manifest.rs`, `discovery.rs`, `supervisor.rs`, `rpc.rs`, `permissions.rs`, `limits.rs`) | Plugin process lifecycle, JSON-RPC, job-object limits, quarantine | Create | Process isolation is the only ABI that survives Rust/C++/version churn | `process_lifecycle.rs` job-object pattern |
| `apps/desktop/src-tauri/src/plugin_host/rpc.rs` | Versioned request/response over stdio or named pipe | Create | Stable wire, not in-process ABI | Envelope contract |
| `apps/desktop/src-tauri/src/state/core.rs` | Hold plugin host registry | Modify | One authority per process | Supervisor |
| `apps/desktop/src-tauri/src/commands/plugin.rs` (new) | Install/enable/list/disable/remove/permissions | Create | User-controlled trust | Manifest |
| `sdk/` (new repo dir) | JSON schema, TypeScript/Rust/Python client stubs, example plugin | Create | Documented SDK | RPC frozen |

### Stage 4 · Native media plugin hosting (separate investigation)

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/export/crates/audio/src/plugin_host_vst/` (new, SPIKE ONLY) | VST3/CLAP adapter | Investigate | Real-time audio inserts need in-process DSP | Feasibility report first |
| `rust/export/crates/render-graph/` / renderer | OFX adapter | Investigate | OFX is image-effect shaped | C++ bridge decision |

**Explicitly out of scope until proven:** binary compatibility with VST3, CLAP,
AU or OFX. No such promise is made by this blueprint.

---

## E3 · PROPOSED CONTRACTS

All PROPOSED. Nothing below exists in source.

### E3.1 API version and capability model

```rust
// PROPOSED: octavius-sdk
pub const API_SEMVER: (u16, u16, u16) = (1, 0, 0); // major.minor.patch

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct HostInfo {
    pub api_version: String,
    pub app_version: String,
    pub capabilities: Vec<Capability>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    ProjectRead,
    CommandSubmit,       // via the existing EditorCommand wire
    MediaRead,
    MediaImport,
    AudioProcessBatch,   // not realtime
    EffectContribute,    // data-only definitions
    PanelContribute,
    NetworkAccess,       // never granted by default
}
```

Rules: unknown capabilities are ignored on read and never silently granted;
`CommandSubmit` is always mediated by the host's permission check, never a raw
pointer to the store.

### E3.2 Versioned command envelope (PROPOSED)

```json
{
  "api_version": "1.0",
  "tx_id": "018f...uuid",
  "fence": { "epoch": "uuid", "revision": 42 },
  "command": { "type": "ADD_CLIP", "...": "same wire shape as octavius_dispatch" }
}
```

Response:

```json
{
  "api_version": "1.0",
  "tx_id": "018f...uuid",
  "status": "applied",
  "applied": true,
  "fence": { "epoch": "uuid", "revision": 43 },
  "changed_slices": ["project"],
  "error": null
}
```

`status ∈ {applied, declined, diverged, denied, error}`. This mirrors the
verified fenced dispatch (`dispatch_fenced.rs:211-235`) and the existing
`Value → EditorCommand` deserialisation (`commands/dispatch.rs:182-184`).
The envelope itself is new and must be versioned from day one.

### E3.3 Plugin manifest (PROPOSED)

`%APPDATA%/Octavius/plugins/<plugin-id>/plugin.json`:

```json
{
  "schema_version": "1.0.0",
  "id": "studio.example.speech-stats",
  "name": "Speech Stats",
  "version": "1.2.0",
  "publisher": "Example",
  "api_version": { "min": "1.0", "max": "1.9" },
  "runtime": { "kind": "sidecar", "entry": "bin/stats.exe", "args": [] },
  "permissions": ["project-read", "command-submit"],
  "limits": { "max_memory_mb": 512, "max_cpu_ms_per_call": 30000, "max_open_files": 64 },
  "contributes": {
    "commands": [{ "id": "speech-stats.run", "title": "Speech statistics" }],
    "effects": []
  }
}
```

Validation is fail-closed: unknown `runtime.kind`, bad semver, path traversal in
`entry`, duplicate ids, or a permission outside the known set → the plugin is
listed as **Blocked** with a reason, never partially loaded.

### E3.4 Runtime kinds and ABI strategy

| Option | Mechanism | Isolation | Verdict (PROPOSED) |
|---|---|---|---|
| A · In-process Rust dylib | `cdylib` + C ABI | None (memory-unsafe, panics unwind into host) | **Reject for third parties**; first-party statically linked only |
| B · In-process wasm component | wasmtime/component model | Strong sandbox, deterministic | **Candidate for pure functions** (analysis, exporters); not for realtime DSP or GUI |
| C · Out-of-process sidecar | JSON-RPC over stdio/named pipe, job objects | Strong (OS process), crash-isolated | **Recommended first ABI** for scripting and batch plugins |
| D · Native media plugin host | VST3/CLAP (audio), OFX (video) | Low (DLL in-process) | **Separate feasibility spike only**; no compatibility promise |

Why C first (INFERRED from verified facts): the shell already runs untrusted-ish
children with job objects (`process_lifecycle.rs:108-171`, `commands/media.rs:92`),
already has a supervisor with cancellation and bounded joins
(`WorkerSupervisor`, `process_lifecycle.rs:321-526` per draft 09 §6.2), and the
command wire is already JSON. A process boundary reuses all three and avoids
defining a Rust ABI that cannot be stable. The cost is IPC latency, which is
irrelevant for batch/analysis and disqualifying for realtime audio inserts.

### E3.5 Permissions and sandboxing

- Permission set is an enum owned by the host, not a string blob supplied by the
  plugin. Unknown permission → reject manifest.
- Default: no network, no filesystem outside the plugin's own data dir, project
  access only through the command envelope.
- Path access reuses the canonicalise-and-contain discipline already proven in
  the browser's `path_policy.rs:1-58` and `upload_policy.rs:1-110` (per draft 09
  §4.7).
- The plugin receives a project view DTO, never `AppState` handles or mutexes.
- User consent is per plugin, shown at install, revocable, persisted.

### E3.6 Resource limits

Enforced by the host: job-object memory limit, kill-on-close, CPU time per
call, wall-clock timeout, max IPC message size, max concurrent calls (1),
process count, and open-file budget. The existing FFmpeg job object
(`process_lifecycle.rs:108-171`) is the concrete precedent. Audio processing
gets the same audio-lane discipline (`commands/media.rs:66-76`) plus a hard
window cap so a plugin cannot request an unbounded buffer.

### E3.7 Compatibility policy

- Host API uses semver: `major` breaks, `minor` adds, `patch` fixes.
- A plugin declares `min`/`max`; the host refuses outside the range with a typed
  error and a suggested update.
- Deprecations stay for at least two minor releases and are reported by
  `octavius_plugin_list`.
- A conformance test kit (golden manifests and golden envelopes) is part of the
  SDK; a plugin that passes it is "SDK-compatible", not "certified".

### E3.8 SDK documentation and example plugin

- `sdk/README.md`, `sdk/manifest.schema.json`, `sdk/rpc.schema.json`, language
  stubs, and a migration guide.
- Example plugin (PROPOSED): `examples/timeline-report` — a sidecar that reads a
  project view, computes per-track clip counts and gaps, and writes a JSON
  report; it requests only `project-read`. A second example,
  `examples/declarative-preset`, contributes a data-only audio preset.
- Rustdoc on `octavius-sdk` with `#![deny(missing_docs)]`.

---

## E4 · INTEGRATION PATH

1. **Freeze the contract (Stage 0).** `CMD-01` must land first: one
   `CommandSemantics` descriptor shared by `is_undoable` and `OperationClass`,
   because a public API that inherits two disagreeing classifications is not a
   contract (`16_FOUNDATION_AND_EXISTING_WORKFLOW_GAPS.md` §1).
2. **Publish the SDK crate (Stage 1)** as the only supported import path. The
   SDK wraps `Store` and the wire types; it does not expose `AppState`.
3. **Add the script host** as a `spawn_blocking` worker with a cancel token,
   following the Audio Lab/clipping worker pattern. Scripts are user files under
   AppData, never fetched.
4. **Add the sidecar host (Stage 3)** in the shell with a supervisor entry per
   plugin process, a JSON-RPC loop, and permission checks at the broker.
5. **Contribute effects declaratively** into the existing registries; DSP for
   third-party effects only arrives with a proven sandbox (Stage 4).
6. **UI:** a Plugins panel listing installed/blocked/allowed plugins, their
   permissions, and a log viewer. No silent auto-install.
7. **Native media plugin spike** stays behind a feature flag and a report; it
   does not block Stages 0-3.

---

## E5 · LIFECYCLE

### E5.1 Plugin lifecycle (PROPOSED)

```
Discovered -> Validated -> Blocked(reason)          (bad manifest)
                 |            -> PermissionPending  (user consent)
                 v
              Enabled -> Starting -> Handshake -> Ready
                                          |  ^
                              Executing --+  | (idle timeout)
                                          v
                                      Suspended
                                          |
              Stopping -> Stopped         | crash
                     ^                    v
                     +--- Restarting <- Quarantined (max N restarts)
```

- Install is explicit (user drops a folder or uses `octavius_plugin_install`);
  discovery is a scan of fixed roots only.
- Enable/disable persists per user; disabling kills the process.
- Crash backoff: restart at most 3 times in 10 minutes, then quarantine until
  the user re-enables.
- Upgrade: the new version is validated before the old one is stopped; a failed
  upgrade keeps the old version.

### E5.2 Script lifecycle

```
Submitted -> Validated -> Running -> Completed
                        \-> Cancelled (token per statement/window)
                        \-> Failed(typed)
```

Scripts are bounded by wall clock and memory; output is returned as typed JSON,
never as raw process handles.

---

## E6 · CONCURRENCY / PERFORMANCE

### E6.1 Rules

1. **Never on the audio callback or the preview render thread.** Plugin calls
   run on worker threads or out of process; the realtime callback only drains
   the ring (`audio_session.rs:385-408`).
2. **One in-flight call per plugin**, with a bounded queue; excess requests are
   rejected, not queued without limit.
3. **Bounded messages.** JSON payload cap (PROPOSED 8 MiB, matching the AI
   gateway's request cap in draft 09 §5.3), streaming for larger data by file
   reference.
4. **Bounded buffers.** Audio handed to a plugin is windowed (5-10 s) with a
   hard cap; the existing whole-buffer guard is 30 minutes (`process.rs:62-68`)
   and the export window is 240,000 frames (`rust/export/crates/audio/src/lib.rs:184`).
5. **8 GB budget:** sidecar memory caps (PROPOSED 256-512 MB), at most 2 plugin
   processes resident, model/inference plugins share the speech-inference permit
   from the GAP-06 blueprint. No plugin may keep a full-resolution frame buffer.
6. **GTX 1650:** GPU access for plugins is denied by default. A plugin that
   needs neural inference must go through the host's inference service (one
   session, one device), not create its own DirectML/CUDA context. This prevents
   VRAM oversubscription.
7. **Startup cost:** plugins are spawned lazily on first use; a broken plugin
   never delays app startup.
8. **Measure, don't assume:** per-call latency and RSS are recorded (existing
   telemetry pattern, `resource_telemetry.rs` per draft 09 §6.4) and surfaced in
   the plugin panel.

### E6.2 Budget table (PROPOSED, NOT TESTED)

| Resource | Limit |
|---|---|
| Sidecar RSS | 256 MB default, 512 MB max on request |
| CPU time per call | 30 s default, capped |
| Wall-clock per call | 60 s |
| Concurrent plugin processes | 2 |
| Concurrent calls per plugin | 1 |
| IPC message | 8 MiB |
| Audio window | 10 s |
| GPU | Host inference service only |

---

## E7 · FAILURE HANDLING

| Failure | Behaviour | Never do |
|---|---|---|
| Invalid manifest | Listed `Blocked` with field-level reason; no spawn | Partially load |
| Incompatible `api_version` | Typed `IncompatibleApi { min, max, host }` with update hint | Guess compatibility |
| Permission not granted | `PermissionDenied` at the broker, with the capability name | Let the plugin touch the resource anyway |
| Plugin crash | Process marked dead, supervisor restarts with backoff, then quarantine; editor unaffected | Take down the shell |
| Hung call | Timeout kills the call (and the process after repeated timeouts) | Block the UI thread |
| Malformed RPC | Parser rejects, error returned, offending plugin logged; fuzz-tested | Panic on JSON |
| Memory/CPU limit exceeded | Job object terminates the process; typed `ResourceLimitExceeded` | Retry in a loop |
| Command divergence | `status: "diverged"` with host fence; plugin must resync | Apply optimistically without a fence |
| Plugin writes corrupt data | Project writes only through the reducer/receipt path; backup/recovery session (`recovery_session`, draft 09 §6.3) remains authoritative | Direct file writes |
| Upgrade failure | Old version kept running | Delete the old install first |
| Untrusted path | Canonicalise + containment, refuse | Follow symlinks out of the sandbox |

Error codes are a closed, documented enum; messages are human hints only.

---

## E8 · MEASURABLE TESTS / ACCEPTANCE

All PROPOSED; runtime execution is BLOCKED on this host (EN-01/EN-04).

### E8.1 Contract tests

| Test | Assertion |
|---|---|
| Manifest schema | Every field validated; unknown runtime kind rejected |
| Version negotiation | Host 1.4 accepts plugin `min 1.0 max 1.9`, rejects `min 2.0` |
| Permission matrix | A plugin without `command-submit` cannot dispatch |
| Envelope round-trip | Golden JSON for v1 parses identically in TS and Rust |
| Unknown fields | Forward-compatible read preserves unknown fields |
| Idempotency | Same `tx_id` + same payload returns the same receipt (`dispatch_fenced.rs:221-229` pattern) |
| Registry stability | Changing a public wire command without a version bump fails a test |

### E8.2 Isolation and resource tests

- **Crash isolation:** a plugin that panics/aborts is restarted; the shell's test process stays alive.
- **Memory cap:** a plugin allocating beyond its limit is killed by the job object, with a typed error.
- **Timeout:** a sleeping plugin is killed at the deadline; no UI thread blocked (assert by a watchdog).
- **IPC fuzz:** arbitrary bytes never panic the parser; bounded allocation.
- **Concurrency:** 2 plugins × 10 calls do not deadlock; excess calls are rejected.
- **Path escape:** `..\..\Windows\System32` in a media path is refused (same discipline as the browser path policy).
- **No-GPU default:** a plugin cannot create a GPU context without the host's inference permit (assert by capability absence, not by trusting the plugin).

### E8.3 End-to-end

- Install the example plugin → run its command → project unchanged except through the receipt path → uninstall leaves no process.
- Script: a text-edit script that deletes a sentence dispatches ripple edits and the native store reflects them (the GAP-02 closure test can reuse this).
- Upgrade: v1 → v2 with a compatible manifest keeps the plugin enabled; incompatible v2 is blocked with both versions listed.

### E8.4 Acceptance gate (PROPOSED)

The SDK is "v1" only when: Stage 0 contract tests pass, the example plugin passes the conformance kit, crash/timeout/memory tests pass, and docs cover every public capability. Native VST3/CLAP/OFX support is "not promised" until a separate spike produces measured evidence (load, process, latency, editor embedding, crash containment).

---

## Mermaid · staged extension architecture

```mermaid
flowchart LR
  subgraph Host["Octavius shell (trusted)"]
    UI[Editor UI]
    IPC[Tauri commands<br/>274 today + plugin cmd]
    STORE[octavius-app Store<br/>dispatch / fenced receipts]
    REG[Command registry<br/>118 classified]
    SUP[WorkerSupervisor +<br/>job objects]
    BROKER[Plugin permission broker]
  end
  subgraph Ext["Extension surfaces (staged)"]
    S1[Stage 1<br/>first-party scripts]
    S2[Stage 2<br/>declarative packs]
    S3[Stage 3<br/>sandboxed sidecar plugins]
    S4[Stage 4<br/>VST3 / CLAP / OFX spike]
  end
  UI --> IPC --> BROKER
  BROKER -->|envelope v1| STORE
  STORE --> REG
  S1 -->|octavius-sdk| BROKER
  S2 -->|manifest data| REG
  S3 <-->|JSON-RPC| BROKER
  SUP -.->|limits / kill / restart| S3
  S4 -.->|feasibility only| Host
  subgraph Untrusted["Untrusted process boundary"]
    S3
    S1
  end
```

---

## Unresolved decisions

| ID | Decision | Current evidence | Options | Owner |
|---|---|---|---|---|
| PD-07 | Plugin/SDK strategy | Referenced in `21_UNRESOLVED_DECISIONS_AND_EVIDENCE_GAPS.md`; no ABI exists | Scripting only · scripting + sidecar ABI · native media plugins | Product |
| G9-01 | Script language/runtime | No scripting engine in repo | Embedded JS · Rhai/Lua · Python sidecar | Engineering |
| G9-02 | In-process wasm vs out-of-process sidecar | Both technically viable; no precedent beyond ORT probe | Sidecar first (recommended) · wasm first | Architecture |
| G9-03 | Trust model: signed plugins? | None | Unsigned with consent · signed publisher · both | Security |
| G9-04 | Which commands become public? | Registry has Reachability classes (`command_registry.rs:35-44`) | All `Reachable` · curated subset | CMD-01 owner |
| G9-05 | Stability promise and deprecation window | None today | 2 minor releases (proposed) · longer | Product |
| G9-06 | Extension distribution | No updater/marketplace | Manual folder · marketplace later | Product |
| G9-07 | Native media plugin scope | Only comments (VST3/CLAP in `soundcraft-dsp/src/lib.rs:199`); AU is macOS-only | None · VST3 · CLAP · OFX · each separately | Engineering |
| G9-08 | GPU access for plugins | Shared wgpu device exists (`state/core.rs:311`); no plugin arbiter | Deny · host inference service · per-plugin device | Architecture |
| G9-09 | Does a plugin ever get a UI panel? | No UI extension host | No · declarative panel · webview panel | Product + security |
| G9-10 | Contract order: CMD-01 vs SDK | `16_FOUNDATION` §1 shows semantics disagreement | CMD-01 first (recommended) · SDK shim | Architecture |

*End of blueprint. No repository files were modified besides this document.*
