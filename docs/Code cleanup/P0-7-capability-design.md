# P0-7 — Dialog-consent capability design (DESIGN ONLY)

> **Status: DESIGN.** Nothing in this document has been implemented. P0-7 remains
> **PARTIALLY VERIFIED** until the design is implemented and its tests pass.
> This document is the small design review requested before coding a security
> boundary. It is intentionally narrow: no general filesystem permission
> framework, no project-manager redesign, no unrelated dialog changes, no new
> dependency.

## 1. Affected-command inventory — every external filesystem path

| # | Command / operation | Who chooses the path today | Current protection | Target state |
|---|---|---|---|---|
| 1 | `octavius_export_start` → worker render write | Renderer (`outputPath`) / export config | **Fixed + tested**: worker ignores caller path, writes `NativeDirs::standard().output_for(job_id)` | Unchanged; keep Rust-owned staging |
| 2 | `octavius_export_save(output, suggestedName)` | Destination: native dialog. **Source: renderer** (`output`), checked only with `is_file()` | Destination consented; source injectable | Renderer supplies **job id**; Rust resolves artifact to Rust-owned work path |
| 3 | `octavius_project_save(state, path)` | Renderer supplies arbitrary write path | None beyond file-format validation | Native save dialog → Rust retains path → renderer receives opaque single-use token |
| 4 | `octavius_project_load(app, state, path)` | Renderer supplies arbitrary read path | None beyond file-format validation | Native open dialog → Rust retains path → renderer receives opaque single-use token |
| 5 | `octavius_pick_project_file(kind)` | Native dialog, path returned to renderer | Consent for selection only; path is then reusable forever | Folded into the begin-dialog commands below; no raw path handed to renderer |
| 6 | `octavius_pick_media()` | Native dialog, path returned to renderer | Selection consent only | Out of scope (read-only import; no write authority). Unchanged |
| 7 | `octavius_recording_save_diagnostics()` | Native dialog → direct write | Correct: cancel = no write | Unchanged |
| 8 | `octavius_resource_report(file_name?)` | App-data dir + `safe_report_name` | Correct: renderer cannot traverse | Unchanged |
| 9 | VCS durable writes (`persist_project_file`) | `AppState.current_project_path` (Rust-owned) | Correct: helper consolidates all six writes | Unchanged |

**Conclusion:** gaps #2, #3, #4 are genuine filesystem-authorization gaps. A
native dialog alone does not authorize subsequent writes/reads because the path
is handed back to the renderer and can be substituted.

## 2. Export final save — resolve by job id, not by path

Change the command shape:

```rust
#[tauri::command]
pub(crate) fn octavius_export_save(
    state: State<'_, AppState>,
    job_id: String,
    suggested_name: String,
) -> Result<Option<String>, String>
```

Resolution rules, all in Rust:

1. `state.export.lock().manager.get(&job_id)` must exist and have
   `status == ExportStatus::Done`. Unknown id, `Failed`, `Cancelled` or
   in-flight job → `Err` naming the cause.
2. Artifact path is **always**
   `ner_runtime::NativeDirs::standard().output_for(&job_id)`. Do **not** trust
   `ExportJob.output`: `set_output` currently records the caller-supplied
   request path, which can differ from the staging path the worker actually
   wrote. The deterministic Rust-owned path is the only source.
3. Require `artifact.is_file()`; otherwise `Err`.
4. Open the native save dialog with a safe suggested name; cancel → `Ok(None)`,
   no write.
5. Destination comes **only** from the dialog. `fs::copy` remains the promotion
   primitive; document explicitly that it overwrites an existing destination
   (the dialog itself is the user's overwrite confirmation) and is **not atomic
   across filesystems** — staging is `%TEMP%`, destination is arbitrary, so a
   failed copy can leave a partial destination file. Mitigation: copy to a
   sibling temp file in the destination directory and rename on success;
   clean up the sibling temp on failure. This is part of the implementation.

The frontend already receives `job_id` in the `octavius://export-done` payload
(`ExportDone.job_id`); `use-download-state.ts` only needs to carry it alongside
`localPath`. No event-shape change is required.

## 3. Project save/load — dialog-issued capabilities

### 3.1 State

In `AppState`:

```rust
pub struct ProjectIoCapability {
    pub path: PathBuf,
    pub operation: ProjectIoOperation,
    pub expires_at: std::time::Instant,
}
pub enum ProjectIoOperation { Save, Load }

project_io_caps: Mutex<HashMap<String, ProjectIoCapability>>,
```

### 3.2 Token

- `uuid::Uuid::new_v4().to_string()` — CSPRNG-backed (uuid `v4` is already a
  direct dependency; **no new crate**).
- Opaque: the token never encodes or contains the filesystem path.
- Bound to exactly one operation (`Save` or `Load`) and one exact path held in
  Rust.
- Single-use: removed from the registry at the **start** of consumption, before
  any serialization or I/O. Failure still consumes it — the caller must open a
  new dialog and get a new token.
- Short-lived: 5-minute TTL. Expired entries are swept on issue and on consume.
- Invalidated on successful use, cancellation (no token is issued), failure and
  expiry.
- Wrong-operation use (`Save` token presented to load, or vice versa) → `Err`.
- Unknown / reused / malformed token → `Err`. The renderer cannot supply a
  path; it can only present a token, so path substitution is structurally
  impossible.

### 3.3 Begin commands (dialog + registration)

```rust
// Returns None on cancel. `display` is for UI labelling only; the path is
// retained in Rust and never returned.
#[tauri::command]
fn octavius_project_io_begin(
    state: State<'_, AppState>,
    operation: String,          // "save" | "open"; unknown -> Err (fail closed)
) -> Result<Option<ProjectIoBeginResponse>, String>;
// ProjectIoBeginResponse { token: String, display: String }
```

Save validation before registering:

- parent exists and is a directory;
- file name is non-empty, not `.`/`..`, contains no separators, and passes a
  `path_guard`-style safe-name check;
- canonicalized parent is used as the stored path base; reparse-point/junction
  escape is rejected the same way `validate_recovery_candidate` rejects it.

Load validation before registering:

- selected file exists and is a regular file;
- acceptable extension (`octavius` / `json`), matching the picker filter;
- canonical path is retained.

### 3.4 Consume commands

- `octavius_project_save(state, token)` — token consumed first, then the
  existing authoritative-store write via `persistence_ops::save_project_to_file`
  runs. Returns the existing `ProjectIo`.
- `octavius_project_load(app, state, token)` — token consumed first, then the
  existing loader/hydration runs. Returns the existing project JSON.

Both commands no longer accept a `path` argument at all.

## 4. Tests to add (all must run before P0-7 can close)

1. Token format is opaque (no path substring) and two issues produce distinct
   tokens.
2. Save token consumed by load → `Err`; load token consumed by save → `Err`.
3. Reused token → `Err`; unknown token → `Err`.
4. Expired token → `Err` (TTL injected/overridden in test).
5. Dialog cancellation → `Ok(None)`, registry unchanged, no file written.
6. Path substitution: attempting to call the consume command with a path-shaped
   string instead of a token → `Err`; no file at that path is touched.
7. Save target validation: missing parent, unsafe name, junction escape → no
   token issued.
8. Load target validation: missing file, wrong extension → no token issued.
9. Export: unknown/non-Done job id → `Err`; missing artifact → `Err`; dialog
   cancel → `Ok(None)`, no copy.
10. Export: renderer path cannot redirect the source (extend
    `export::path_tests` to assert resolution ignores any caller string).
11. Promotion: sibling temp file removed on copy failure; existing destination
    behaviour explicit; no partial artifact left behind.

## 5. Renderer call sites that must change (in scope, not unrelated UI work)

| File | Change |
|---|---|
| `src/features/editor/bridge/native-persistence-client.ts` (lines ~94/97/100) | Call `octavius_project_io_begin`, then pass token to save/load |
| `src/features/editor/download-progress-modal.tsx` (line ~53) | Pass `jobId` instead of `output.path` to `octavius_export_save` |
| `src/features/editor/store/use-download-state.ts` (line ~119) | Carry `jobId` alongside `localPath` |
| `tests/native-persistence-contract.test.ts` | Update expected command/args |
| `tests/export-workspace-contract.test.ts`, `tests/native-export-driver-contract.test.ts` | Update expected save args |

## 6. Explicit non-goals

- No general-purpose filesystem permission framework.
- No project-manager redesign or change to what a project file contains.
- No changes to the media picker, recording diagnostics dialog or resource
  report path.
- No dependency additions, downgrades or feature flags.
- No change to P0-9, Phase 2, audio, colour or interchange work.

## 7. Gate for closing P0-7

P0-7 becomes **VERIFIED CLOSED** only when:
- all three gaps (#2, #3, #4) are implemented as above;
- all tests in §4 pass in the rebuilt shell test binary;
- the renderer call sites in §5 are updated and their contract tests pass;
- the complete save-dialog lifecycle (request → staging → dialog → cancel /
  promote → cleanup) is demonstrated by tests, not source inspection.

Until then P0-7 stays **PARTIALLY VERIFIED**.
