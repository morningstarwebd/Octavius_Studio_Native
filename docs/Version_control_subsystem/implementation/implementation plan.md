# Project Octavius — Version Control System
## Complete Senior-Level Implementation Plan

**Who this is for:** The AI coding agent implementing this system end-to-end.

**What this is:** A definitive, ordered, logic-first implementation guide. Every decision is explained. Every edge case is covered. Every connection between the backend engine, the Tauri bridge, and the React UI is described. The agent should read this entirely before writing a single line of code.

**The goal in one sentence:** Build a production-quality, single-user, fully GUI-driven version control system for Project Octavius, layered entirely on top of the FilmCraft-migrated persistence foundation, such that an editor with zero technical knowledge can safely manage a complete version history of their project with branches, milestones, comparisons, merges, and rollbacks — all through visual controls with no commands of any kind.

---

## PART 0 — WHAT YOU ARE WORKING WITH: UNDERSTAND THIS FIRST

Before you touch any file, internalize the following reality about the codebase. This is not background information — it is load-bearing context for every decision you will make.

### 0.1 The Two Codebases

**FilmCraft** is a separate, well-architected Rust video editor. Its persistence layer is production-hardened. You are NOT building from FilmCraft's codebase. You are migrating specific files from it into Octavius and adapting them to wrap Octavius's own project model. The FilmCraft project model (its sequences, tracks, effects, keyframes, time model) is completely irrelevant to this work. You are only taking the persistence machinery.

**Octavius** is the target system. It is built as: Rust engine (Tauri backend) + Next.js/React/TypeScript frontend. The Rust side has a `Project` model in `rust/engine/crates/octavius-core/src/model.rs` that uses f64 milliseconds for time and HashMap-based collections. This model must never change as part of this implementation.

### 0.2 The Current State of Octavius's Save System

Right now, Octavius's `persistence_ops.rs` does exactly this: `fs::write(path, serde_json::to_string_pretty(project)?)`. That is it. There is no envelope, no schema version written on save (a v1 envelope was attempted and reverted), no atomic write, no auto-save, no crash journal, no version history of any kind. The save produces bare TS-shaped Project JSON because the project model is a 1:1 Rust port of the TypeScript engine's project shape, and byte-identical interchange with the TypeScript web editor was an explicit design goal.

### 0.3 The Critical Compatibility Constraint

The existing `.octavius` file format is bare Project JSON. Any TypeScript reader (the web editor, export tools, anything else) reads it directly. You must never break that. When you introduce an envelope wrapper, old bare files must still load. When you introduce version-control repository structures, they must be in a separate directory alongside the project file, not inside the `.octavius` file itself. The `.octavius` file remains the "main project file" that any tool can open. The version control repository is an additional structure that Octavius itself manages.

### 0.4 What FilmCraft Files You Are Migrating

Exactly these, and nothing else:

| FilmCraft source | Where it goes in Octavius | What it provides |
|---|---|---|
| `crates/format/src/atomic.rs` | `rust/engine/crates/octavius-format/src/atomic.rs` | Atomic write: temp file → flush → rename → sync_dir |
| `crates/format/src/autosave.rs` | `rust/engine/crates/octavius-format/src/autosave.rs` | Auto-save ring: naming, rotation, pruning, timestamp math |
| `crates/format/src/lib.rs` | `rust/engine/crates/octavius-format/src/lib.rs` | Envelope, schema detection, migration framework, FormatError |
| `crates/engine/src/autosave.rs` (worker/journal/candidates) | `rust/engine/crates/octavius-format/src/recovery.rs` + an app-level service | Recovery journal: session locking, candidate scanning, crash recovery |

**You are NOT migrating:** FilmCraft's project model, time model (Tick/FrameRate), effects, masks, multicam, keyframe structures. Those are feature-model concerns and have nothing to do with saving.

### 0.5 What You Are Building New

On top of the migrated persistence foundation, you are building a completely new crate: `rust/engine/crates/octavius-vcs/`. This is the version control engine. It has no FilmCraft equivalent. It implements: immutable snapshots, commit DAG, branch references, HEAD tracking, tag/milestone system, merge engine, cherry-pick, revert, and the diff engine. Everything in this crate is new code, informed by Git's conceptual model but implemented specifically for Octavius's project structure.

### 0.6 The Three Saving Systems — Keep Them Completely Separate

This is the most important conceptual distinction in the entire system. Confusing these will break everything.

**System 1 — Crash Recovery (auto-save journal):** Runs silently every 30-60 seconds when the project is dirty. Writes to a `Recovery/<session>/` directory. Purpose: protect against crash/power failure. These are NEVER shown in the version history. They are consumed only on the next launch to offer recovery. After recovery, they are discarded or archived. They do not create commits.

**System 2 — Version Saves (the VCS commits):** Created by explicit user action (Ctrl+S with the dialog, or Quick Save). These are permanent, immutable, and shown in the Version History panel. They live in the `version-control/` repository structure. Every meaningful save creates one. Identical saves do not create duplicates (content hash check prevents this).

**System 3 — The Main Project File:** The `.octavius` file that sits at the project path. It always reflects the current HEAD state of the current active version line. It is updated atomically on every version save and on every version line switch. It is the "working copy." A tool that doesn't know about version control can still open this file and get the current editing state.

These three systems share the atomic write module but are otherwise completely independent. The recovery system feeds into System 3 only (restoring a crash recovery restores the working copy; if the user then saves, that creates a version save in System 2). This is the pipeline: Recovery → Working Copy → Version History. One direction only.

---

## PART 1 — PHASE 1: MIGRATE AND BUILD `octavius-format`

### Why this is first

You cannot build version control on top of a broken save foundation. FilmCraft's persistence layer solves problems that Octavius currently has open: torn writes, no crash recovery, no schema management. These must be solved before any version history logic runs. If the save fails mid-write and corrupts the project file, the version history is useless.

### 1.1 Create the crate

Create `rust/engine/crates/octavius-format/` with a `Cargo.toml` that declares:
- Dependencies: `serde`, `serde_json`, `thiserror`, the `octavius-core` crate (for the `Project` type)
- No UI dependencies whatsoever
- `unsafe_code = "forbid"` in the workspace config (same as FilmCraft's policy)

The crate structure:
```
octavius-format/
  src/
    lib.rs        ← envelope, schema detection, encode/decode, FormatError, migrations
    atomic.rs     ← atomic write (migrated from FilmCraft)
    autosave.rs   ← autosave ring (migrated from FilmCraft)
    recovery.rs   ← crash journal and candidate scanning (adapted from FilmCraft)
```

### 1.2 Migrate `atomic.rs`

Copy FilmCraft's `atomic_write` function. Understand exactly what it does: it creates a temp file named `{original_name}.{pid}-{counter}.tmp` in the same directory as the destination, writes all bytes, calls `sync_all()` on the file handle to flush OS buffers to disk, then calls `rename()` to atomically replace the destination. On platforms that support it, it then calls `sync_dir()` on the parent directory (on Windows, this is a documented no-op, which is acceptable). Finally it removes any stale temp files from previous failed operations by scanning for `*.tmp` in the directory. 

The critical insight: `rename()` is atomic on all major filesystems (NTFS, APFS, ext4). Either the old file exists or the new file exists. Never a partial state. This is what prevents corruption on crash.

When adapting for Octavius: the function signature should accept `path: &Path` and `bytes: &[u8]`. It returns a `Result<(), FormatError>`. The temp file naming should use the Octavius project's PID and a global atomic counter.

### 1.3 Migrate `autosave.rs`

This provides auto-save ring management. Copy the naming function: it takes a `project_name: &str` and produces a timestamped filename like `{project_name}-YYYY-MM-DD_HH-MM-SS.octavius`. The timestamp math uses Howard-Hinnant civil date math (already in FilmCraft's source) — copy this exactly, do not reimplement it.

The rotation logic: maintains a maximum of 20 auto-save files in the `<project_dir>/Auto-Save/` directory. When a new one is written, it scans the directory, sorts by timestamp in the filename (not by OS modification time — OS times can be wrong), and deletes the oldest if count exceeds 20. The deletion is best-effort; a failure to delete an old auto-save is logged and ignored — never abort saving because cleanup failed.

When adapting: the extension changes from `.fcproj` to `.octavius`. The directory is `<project_dir>/Auto-Save/`. All other logic is identical.

### 1.4 Build `lib.rs` — The Envelope and Migration Framework

This is the most important part of `octavius-format`. It defines the wire format for ALL files that Octavius writes: project saves, version snapshots, and repository metadata.

**The Envelope structure:**

Every file written by `octavius-format` has this shape:
```json
{
  "format": "octavius.project",
  "schema_version": 1,
  "generator": "Octavius 0.1.0",
  "project": { ...bare Project JSON... }
}
```

The `format` field identifies what kind of file this is. For project files it is `"octavius.project"`. For VCS snapshot objects it will be `"octavius.snapshot"`. For commit objects it will be `"octavius.commit"`. Each type has its own schema version counter and migration table. They are independent.

**The decode logic (load path):**

When reading a file, the decoder must handle three cases in order:
1. Check if the file starts with `{` and has a `"format"` key. If yes, it's an enveloped file. Read `schema_version`, check it against `CURRENT_SCHEMA_VERSION`. If `found > supported`, return `FormatError::TooNew { found, supported }` — never partially read a newer format. If `found == current`, deserialize directly. If `found < current`, run the migration chain.
2. Check if the file has a `{"schemaVersion": 1, "project": {...}}` shape. This is the legacy Octavius envelope that was briefly used and then reverted. Accept it: extract the inner `project` JSON and treat it as schema_version 1.
3. If neither of the above, attempt to deserialize the entire file as a bare `Project` directly. This handles all existing `.octavius` files created before this system. If deserialization succeeds, treat as schema_version 1.

If all three attempts fail, return `FormatError::Corrupt`.

**The encode logic (save path):**

Always write the full envelope. Never write bare JSON after this crate is adopted. The envelope's `generator` field includes the Octavius version string.

**The migration framework:**

Start with an empty migration table: `static MIGRATIONS: &[fn(serde_json::Value) -> Result<serde_json::Value, String>] = &[];`

The current `SCHEMA_VERSION` is `1`. There is nothing to migrate yet because all existing files are effectively at schema version 1 (they're just not labeled).

The migration runner, when `found < current`, applies functions from `MIGRATIONS[found..current]` sequentially, each taking the JSON Value and returning a new JSON Value. If any step returns `Err`, propagate as `FormatError::Migration`. After all steps, the resulting Value is deserialized into the `Project` type.

**The FormatError type:**

```rust
#[derive(thiserror::Error, Debug)]
pub enum FormatError {
    #[error("File was created by a newer version of Octavius (format version {found}, this version supports up to {supported})")]
    TooNew { found: u32, supported: u32 },

    #[error("File could not be read: {0}")]
    Corrupt(String),

    #[error("Migration from version {from} failed: {reason}")]
    Migration { from: u32, reason: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
```

### 1.5 Build `recovery.rs` — Crash Journal

The recovery system protects against application crashes between auto-save intervals.

**Session concept:** When Octavius opens a project, it creates a "session" in `<data_dir>/Recovery/<session_id>/`. The session ID is `<unix_timestamp>-<pid>`. A lock file `session.lock` is created in this directory. The session directory also contains `session.json` (metadata: project path, project id, start time) and `snapshot.octavius` (the latest crash recovery snapshot).

**Writing recovery snapshots:** A background Tokio task (the "persistence worker") runs while a project is open. It listens on a channel for `Dirty` signals. The `Dirty` signal is sent by the store whenever the project revision changes. The worker debounces: after receiving a Dirty signal, it waits 30 seconds (configurable). If another Dirty arrives during the wait, the timer resets. After the debounce interval, it serializes the current project using `octavius-format`'s encode function (but with `format: "octavius.recovery"` to distinguish) and writes it to `Recovery/<session_id>/snapshot.octavius` using atomic write. It also updates `session.json` with the latest snapshot timestamp.

**Scanning for recovery candidates on launch:** On application start, before opening any project, the app calls `scan_candidates()`. This function:
1. Reads the `<data_dir>/Recovery/` directory
2. For each subdirectory, attempts to read `session.lock`
3. Checks if the PID in the lock is currently running (using platform-specific process existence check). FilmCraft has this code — copy it.
4. If the PID is NOT running, this session was abandoned (crash). Attempt to read `session.json` and `snapshot.octavius`. If both parse successfully, add to the candidates list.
5. If the PID IS still running, this session is live — skip it entirely (this handles the case where the same project is open in another window).
6. Return the list of viable recovery candidates.

**Presenting recovery to the user:** If `scan_candidates()` returns any entries, the UI shows a recovery dialog on launch (described in the UI spec). If the user chooses to recover, the recovery snapshot is loaded as the working project. The session directory is then cleaned up. The project is opened in a "dirty" state (the save button shows the amber unsaved indicator) because the recovery snapshot was not a saved version — the user must explicitly save a version to commit it to history.

**Critical:** A recovery restore does NOT create a VCS commit. It just restores the working file. If the user saves after recovery, that creates a commit.

### 1.6 Update `persistence_ops.rs` to Use `octavius-format`

After `octavius-format` is working, update `rust/engine/crates/octavius-app/src/persistence_ops.rs`:

`save_project_to_file` now calls:
1. `octavius_format::encode(&project)` to get the envelope bytes
2. `octavius_format::atomic_write(&path, &bytes)` instead of `fs::write`
3. Returns the bytes for further use (the VCS layer will need them)

`load_project_from_file` now calls:
1. `fs::read(&path)` to get raw bytes
2. `octavius_format::decode(&bytes)` which handles all three cases (new envelope, legacy envelope, bare JSON)
3. Returns the Project

This is a thin adapter. All logic lives in `octavius-format`.

### 1.7 Testing Phase 1

Before moving to Phase 2, verify:
- An existing bare `.octavius` file loads without error
- A project saved with the new system loads back identically
- All fields are preserved: `details.volume`, transform data, effects, keyframe blobs, everything
- The TypeScript web editor can still open a file saved by the new system (it just ignores the envelope keys)
- Kill the process mid-write (simulate crash): the original file must be intact
- Recovery: crash during a session, relaunch, the recovery dialog appears with the unsaved changes

---

## PART 2 — PHASE 2: BUILD `octavius-vcs` — THE VERSION CONTROL ENGINE

This is the core new crate. It lives entirely in Rust. It has no UI knowledge. It takes project snapshots in and produces commit graphs out.

### 2.1 Create the crate

Create `rust/engine/crates/octavius-vcs/` with:
- Dependencies: `serde`, `serde_json`, `sha2` (for content hashing), `hex`, `uuid`, `chrono`, `thiserror`, `octavius-core` (for the Project type), `octavius-format` (for encoding/decoding)
- No Tauri, no UI, no async runtime dependencies at this layer

The repository lives alongside the project file:
```
<project_dir>/
  MyProject.octavius          ← the working copy (main project file)
  Auto-Save/                  ← auto-save ring (managed by octavius-format)
  .octavius-vcs/              ← the version control repository
    repository.json           ← repo metadata: project id, schema version, creation date
    HEAD                      ← plain text file: "refs/heads/main" (current branch ref)
    refs/
      heads/
        main                  ← plain text: commit ID (SHA-256 hex, first 40 chars)
        social-cut            ← plain text: commit ID
        directors-version     ← plain text: commit ID
      tags/
        client-review-v1      ← plain text: commit ID
        final-delivery        ← plain text: commit ID
    objects/
      snapshots/
        ab/cd1234...          ← two-char prefix directory, rest of hash as filename
      commits/
        ef/gh5678...          ← same structure
    metadata/
      summaries/
        ef/gh5678.json        ← lightweight summary for graph display (no project data)
    thumbnails/
      ef/gh5678.png           ← 480x270 JPEG thumbnail for the version
    transactions/
      pending.json            ← exists only during an in-progress save
    reflog/
      heads/
        main                  ← append-only log: "old_commit new_commit timestamp action"
```

The `.octavius-vcs/` directory is hidden on Unix (leading dot). On Windows, you can mark it as a system/hidden directory after creation. This prevents users from accidentally opening it in a file browser.

### 2.2 Understand the Storage Architecture

**Snapshots** are content-addressed. A snapshot is the serialized, canonicalized project state, compressed, stored at a path derived from its SHA-256 hash. The first two characters of the hash are the directory name, the rest is the filename. This is exactly Git's object storage model. Two identical project states produce identical snapshot hashes — the second save of an unchanged project finds the snapshot already exists and creates a commit pointing to the existing snapshot. No duplicate storage.

**Commits** are also content-addressed. A commit is a small JSON object (see structure below) that references a snapshot by hash, one or more parent commits by hash, and metadata. Commits are immutable. Once written, never modified.

**Branch refs** are mutable pointers. A branch ref file contains only a single commit hash. When you save a new version on a branch, you overwrite the ref file with the new commit's hash. The reflog appends an entry recording the transition (for potential future use and debugging).

**Tags** are immutable pointers. Once created, the ref file is never overwritten. To "delete" a tag, delete the ref file.

### 2.3 The Canonical Serializer — Critical Detail

Here is a problem that will break everything if you don't handle it: `HashMap` in Rust (and JavaScript objects in TypeScript) do not have a guaranteed iteration order. If you serialize a `HashMap<String, Clip>` twice with the same contents, you may get different JSON with keys in different orders, producing different SHA-256 hashes, incorrectly indicating that the project changed when it didn't.

The canonical serializer must:
1. Take the `Project` struct
2. Serialize it to a `serde_json::Value`
3. Recursively walk the entire Value tree and sort all object keys alphabetically
4. Re-serialize to a compact JSON string (no pretty-printing — whitespace is irrelevant for hashing)
5. Hash the resulting bytes with SHA-256

This canonical form is ONLY used for hashing (no-op save detection) and snapshot storage. The format that gets written to the `.octavius` file is still the normal pretty-printed JSON with the envelope, for human readability.

Also: identify which fields in the Project should be EXCLUDED from the canonical snapshot. Specifically: UI state that doesn't represent editing decisions. Look at the `UiState` field — scroll position, zoom level, playhead position, panel sizes, current selection — these should not create a new commit just because the user scrolled the timeline. Define a `SnapshotScope` that strips these before canonicalization. The agent must inspect `model.rs` and identify all fields that are transient UI state vs. editing content. Err on the side of including things in the snapshot rather than excluding them — it's better to have one extra version save than to miss a real change.

### 2.4 The Snapshot Object

```rust
// This is not the Project itself — it's the wrapper that lives in objects/snapshots/
#[derive(Serialize, Deserialize)]
struct SnapshotObject {
    format: String,              // "octavius.snapshot"
    schema_version: u32,         // 1
    created_at: i64,             // Unix timestamp ms
    project_schema_version: u32, // The schema_version of the project inside
    content: serde_json::Value,  // The canonically-serialized project, stored as-is
}
```

When storing a snapshot:
1. Canonicalize the project (sort keys, strip UI state, compact JSON)
2. Compute SHA-256 of the canonical bytes
3. Check if `objects/snapshots/<hash[0..2]>/<hash[2..]>` exists. If yes, skip writing (dedup).
4. If not, wrap in `SnapshotObject`, compress with zstd or gzip (keep it simple — zstd is better but gzip is universally available in Rust), and write the compressed bytes to the path. Use atomic write.

When loading a snapshot:
1. Read the file, decompress, deserialize `SnapshotObject`
2. Deserialize `content` into `Project` using `octavius-format::decode` (handles migrations)
3. Return the Project

### 2.5 The Commit Object

```rust
#[derive(Serialize, Deserialize, Clone)]
struct CommitObject {
    format: String,                  // "octavius.commit"
    schema_version: u32,             // 1
    id: String,                      // SHA-256 of this commit's canonical form
    parents: Vec<String>,            // 0 for initial, 1 for normal, 2 for merge
    snapshot_id: String,             // SHA-256 of the snapshot object
    sequence_number: u64,            // monotonic counter within the branch (for display as v1, v2, etc.)
    created_at: i64,                 // Unix timestamp ms
    message: Option<String>,         // User-provided note
    project_schema_version: u32,     // What version the project was at save time
    application_version: String,     // Octavius version string
    branch_id: String,               // Which branch this commit was made on
}
```

The commit's `id` is computed by:
1. Serializing the CommitObject with `id: ""` (empty, as a placeholder)
2. Sorting keys canonically
3. SHA-256 of the resulting bytes
4. Setting the `id` field to the hex string of that hash

This means the commit ID is determined by its content — parents, snapshot, timestamp, message. Two identical commits (rare but possible in theory) produce the same ID, which is fine.

### 2.6 The Commit Summary (Lightweight Metadata)

The full commit object references only snapshot hashes. To render the history graph without loading every snapshot (which could be megabytes each), store a separate lightweight summary for each commit:

```rust
#[derive(Serialize, Deserialize)]
struct CommitSummary {
    commit_id: String,
    created_at: i64,
    message: Option<String>,
    sequence_number: u64,
    branch_id: String,
    parent_ids: Vec<String>,
    // Human-readable change summary — generated at save time
    diff_summary: DiffSummary,
    // Whether this commit has a milestone tag attached
    has_milestone: bool,
    milestone_name: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct DiffSummary {
    clips_added: u32,
    clips_removed: u32,
    clips_modified: u32,
    audio_tracks_changed: u32,
    effects_changed: u32,
    // Human-readable list (max 5) for the expanded view in the UI
    descriptions: Vec<String>,
}
```

The summary is stored at `metadata/summaries/<hash[0..2]>/<hash[2..]>.json`. The history panel loads summaries — it never needs to load full snapshots just to display the graph.

The `DiffSummary` is computed at save time by comparing the new commit's snapshot against its parent's snapshot. This is where the diff engine runs. See Part 3 for the diff engine.

### 2.7 The Branch Structure

```rust
#[derive(Serialize, Deserialize, Clone)]
struct BranchRef {
    id: String,            // UUID, stable identifier even if branch is renamed
    name: String,          // Display name ("Main", "Social Cut", etc.)
    color: String,         // Hex color ("#4ECDC4") — matches UI spec Section 1.1
    head_commit_id: String, // Currently points to this commit
    created_from_commit_id: String, // The commit this branch diverged from
    created_at: i64,
    updated_at: i64,
    archived: bool,
    // "protected" means the Go Back To rollback is blocked on milestones
    // This is not a separate flag — it's derived from milestone tags at read time
}
```

Branch refs are stored in two places:
1. `refs/heads/<branch-id>` — plain text file containing just the head commit ID. Used for fast HEAD resolution.
2. `refs/heads/<branch-id>.meta.json` — the full `BranchRef` struct. Used for display metadata.

This split is intentional: the plain text ref is cheap to read and write atomically (a single atomic rename of a small file). The metadata is read less frequently.

The `HEAD` file at the root of the repository contains: `refs/heads/<branch-id>` — the path to the currently active branch's ref. When you switch branches, you rewrite HEAD to point to the new branch. Rewriting HEAD is atomic (rename), so there is never a state where HEAD points to a non-existent branch.

### 2.8 The Repository Struct

```rust
pub struct Repository {
    pub root: PathBuf,              // Path to .octavius-vcs/
    pub project_id: String,         // UUID from the Project.id field
    pub schema_version: u32,        // Repository schema version (independent of project schema)
    pub created_at: i64,
    pub application_version: String,
}
```

`repository.json` stores the Repository metadata. On `Repository::open(path)`, this file is read and validated. If missing, `Repository::init(path, project_id)` creates it with a default `main` branch.

The `VcsEngine` struct is the main interface that the app layer uses. It holds a `Repository` and provides all operations. All operations are synchronous from the VcsEngine's perspective — async happens at the app layer.

### 2.9 The `VcsEngine` Public API

These are the methods the Tauri command handlers will call:

```
VcsEngine::open(project_dir: &Path) -> Result<VcsEngine, VcsError>
  Opens or initializes the repository. If no .octavius-vcs/ exists, creates one.

VcsEngine::current_state() -> RepositoryState
  Returns: current branch info, current commit, HEAD commit ID, dirty status.

VcsEngine::save_version(project: &Project, message: Option<String>) -> Result<CommitId, VcsError>
  The main save operation. Full flow described in Part 4.

VcsEngine::get_graph() -> Result<Vec<CommitSummary>, VcsError>
  Returns all summaries needed to render the history graph. Lightweight.

VcsEngine::get_commit_details(commit_id: &str) -> Result<CommitDetails, VcsError>
  Returns full summary + thumbnail + parent info for the inspector panel.

VcsEngine::list_branches() -> Result<Vec<BranchRef>, VcsError>

VcsEngine::create_branch(name: &str, from_commit_id: &str, color: &str) -> Result<BranchRef, VcsError>

VcsEngine::switch_branch(branch_id: &str) -> Result<Project, VcsError>
  Returns the Project state of the branch's HEAD. App applies this to the store.

VcsEngine::rename_branch(branch_id: &str, new_name: &str) -> Result<(), VcsError>

VcsEngine::archive_branch(branch_id: &str) -> Result<(), VcsError>

VcsEngine::delete_branch(branch_id: &str) -> Result<(), VcsError>
  Returns VcsError::BranchHasUnmergedHistory if not merged, forcing UI to confirm.

VcsEngine::load_commit(commit_id: &str) -> Result<Project, VcsError>
  Loads the full project state for a commit. Used by preview mode.

VcsEngine::compare_commits(a: &str, b: &str) -> Result<DetailedDiff, VcsError>
  Returns the full diff between two commits for the Compare view.

VcsEngine::create_tag(commit_id: &str, name: &str) -> Result<(), VcsError>

VcsEngine::delete_tag(name: &str) -> Result<(), VcsError>

VcsEngine::export_commit(commit_id: &str, dest_path: &Path) -> Result<(), VcsError>
  Writes the commit's project state to dest_path as a normal .octavius file.

VcsEngine::prepare_merge(source_branch_id: &str, target_branch_id: &str) -> Result<MergePreview, VcsError>

VcsEngine::apply_merge(merge_state: &ResolvedMerge) -> Result<CommitId, VcsError>

VcsEngine::prepare_cherry_pick(commit_id: &str, target_branch_id: &str) -> Result<CherryPickPreview, VcsError>

VcsEngine::apply_cherry_pick(cherry_pick_state: &ResolvedCherryPick) -> Result<CommitId, VcsError>

VcsEngine::prepare_revert(commit_id: &str) -> Result<RevertPreview, VcsError>

VcsEngine::apply_revert(revert_state: &ResolvedRevert) -> Result<CommitId, VcsError>

VcsEngine::rollback_to(commit_id: &str) -> Result<Project, VcsError>
  Destructive. Moves branch HEAD back. Updates reflog. Returns the restored Project.

VcsEngine::verify_integrity() -> Result<IntegrityReport, VcsError>

VcsEngine::optimize(options: OptimizeOptions) -> Result<OptimizeReport, VcsError>
  Cleans up unreachable objects (grace period respected), compresses, removes old auto-saves.
```

---

## PART 3 — THE DIFF ENGINE

The diff engine computes what changed between two project snapshots. It is used in three places:
1. At save time: to generate the `DiffSummary` stored in the commit summary
2. In the Compare view: to produce `DetailedDiff` for the UI timeline overlay
3. During merge/cherry-pick/revert: to compute change sets

### 3.1 Entity Identity

The Octavius project model uses stable UUIDs as keys for clips, tracks, sequences, effects, etc. This is the foundation of the diff engine. You never compare by position or order — you always compare by ID.

Given two `Project` states A and B:
- An ID that exists in A but not B: that entity was REMOVED
- An ID that exists in B but not A: that entity was ADDED
- An ID that exists in both: compare the entity's fields to determine if it was MODIFIED

### 3.2 The Diff Algorithm

For `HashMap<String, Clip>`:
```
removed_clips = keys(A.clips) - keys(B.clips)
added_clips = keys(B.clips) - keys(A.clips)
shared_clips = keys(A.clips) ∩ keys(B.clips)
for id in shared_clips:
    clip_diff = diff_clip(A.clips[id], B.clips[id])
    if clip_diff is not empty:
        modified_clips.push((id, clip_diff))
```

The same pattern applies to tracks, sequences, transitions, effects, keyframes, markers, captions.

### 3.3 Entity-Level Diffs

For clips, compare the semantically meaningful fields:
- `start` (timeline position in ms): if changed → "Clip '{name}' moved +{delta}ms"
- `duration`: if changed → "Clip '{name}' duration changed"
- `source_in`, `source_out` (trim points): if changed → "Clip '{name}' trimmed"
- `details.volume`: if changed → "Clip '{name}' volume adjusted"
- effects list: compare by effect ID, detect additions/removals/parameter changes
- `track_id`: if changed → "Clip '{name}' moved to different track"
- `enabled`: if changed → "Clip '{name}' toggled"

For each field that changed, produce a `FieldChange { field, old_value, new_value, human_description }`.

The `human_description` is used in the UI's bullet list. It must be in plain language, not field paths. "Clip 'Interview_03' trimmed by 2.3 seconds" not "clip.source_in changed from 1230.5 to 3530.5".

### 3.4 The DiffSummary (Lightweight, Always Generated)

This is what gets stored with every commit:
```rust
DiffSummary {
    clips_added: count of added clips,
    clips_removed: count of removed clips,
    clips_modified: count of modified clips,
    audio_tracks_changed: count of audio tracks with any change,
    effects_changed: count of effect parameter changes across all clips,
    descriptions: first 5 human-readable descriptions from all changes,
}
```

This is generated quickly at save time. It does NOT require loading anything — you have both project states in memory during a save.

### 3.5 The DetailedDiff (Full, Generated On Demand)

This is the full diff for the Compare view. It is expensive (full project comparison) and only computed when the user explicitly opens the Compare view. It returns:

```rust
DetailedDiff {
    added_clip_ids: Vec<String>,     // For green highlighting
    removed_clip_ids: Vec<String>,   // For red highlighting
    modified_clips: Vec<ClipDiff>,   // For yellow highlighting
    added_track_ids: Vec<String>,
    removed_track_ids: Vec<String>,
    modified_tracks: Vec<TrackDiff>,
    timeline_changes: Vec<TimelineChange>, // Ordered by timeline position
    // ... etc for other entity types
}
```

The `timeline_changes` list is what drives the "1 of 5 changes" navigation in the Compare view. Each entry has a `timecode_ms` so the UI can scrub to it.

### 3.6 The Three-Way Diff (For Merge)

Merge requires comparing three versions: BASE (common ancestor), THEIRS (source branch HEAD), OURS (target branch HEAD).

```
Changes in source = diff(BASE, THEIRS)
Changes in target = diff(BASE, OURS)
```

For each changed entity:
- If only in source changes → auto-apply (no conflict)
- If only in target changes → keep as-is (no conflict, target already has it)
- If in both changes AND they made the SAME change to the same property → auto-apply (no conflict, they agree)
- If in both changes AND they made DIFFERENT changes to the same property → CONFLICT

Finding the common ancestor: traverse the commit graph from both branch HEADs, finding the most recent commit that is in both ancestors. This is the Lowest Common Ancestor (LCA) algorithm. Implement a simple BFS from each HEAD, intersect the sets. The most recent common commit is the BASE.

---

## PART 4 — THE SAVE TRANSACTION: THE MOST CRITICAL FLOW

This is the exact sequence of operations when the user presses Save Version. If this is wrong, data will be lost or corrupted. Every step must be in this exact order.

### 4.1 The Full Save Sequence

```
1. CAPTURE: Take an immutable snapshot of the current project state.
   - This is done by cloning the project from the store (copy-on-write via Arc in Rust).
   - The UI can continue being used after this point. The captured state is fixed.

2. CANONICALIZE: Produce the canonical form for hashing.
   - Apply SnapshotScope (strip UI-only state).
   - Sort all HashMap keys recursively.
   - Compact JSON serialization.
   - Compute SHA-256 → snapshot_hash.

3. DEDUP CHECK: Compare snapshot_hash against current branch HEAD's snapshot_id.
   - Load the HEAD commit, get its snapshot_id.
   - If snapshot_hash == snapshot_id → project hasn't changed → ABORT (no duplicate version).
   - Show feedback: brief toast "No changes to save" if this was a conscious action.
   - If no HEAD commit exists (initial save) → proceed.

4. WRITE SNAPSHOT OBJECT (if new):
   - Check if objects/snapshots/<hash[0..2]>/<hash[2..]> exists.
   - If not: wrap in SnapshotObject, compress, atomic_write.
   - If yes: skip (dedup).

5. GENERATE DIFF SUMMARY:
   - Load the parent commit's snapshot (if any parent exists).
   - Run the lightweight diff to get DiffSummary.
   - If no parent: DiffSummary is all zeros (initial commit).

6. GENERATE THUMBNAIL:
   - Request a thumbnail from the preview subsystem.
   - If unavailable, use a placeholder.
   - Write to thumbnails/<commit_hash>.jpg.

7. BUILD COMMIT OBJECT:
   - Assemble CommitObject with: snapshot_hash, parent commit ID (current HEAD), message, timestamp, sequence_number (HEAD's sequence_number + 1), branch_id.
   - Compute commit_id (hash of canonical commit).
   - Write commit object to objects/commits/<hash[0..2]>/<hash[2..]>.

8. BUILD COMMIT SUMMARY:
   - Assemble CommitSummary with DiffSummary, commit metadata.
   - Write to metadata/summaries/<hash[0..2]>/<hash[2..]>.json.

9. WRITE TRANSACTION JOURNAL:
   - Write transactions/pending.json:
     {
       "old_head": "<current HEAD commit id or null>",
       "new_head": "<new commit id>",
       "branch_id": "<branch id>",
       "snapshot_id": "<snapshot hash>",
       "project_file_path": "<absolute path to .octavius file>",
       "started_at": <unix ms>
     }
   - This file must be written BEFORE steps 10 and 11.

10. ATOMIC SAVE OF PROJECT FILE:
    - Encode the project with octavius-format (envelope + atomic write).
    - This writes the current state to the .octavius file.

11. UPDATE BRANCH REF:
    - Atomic write to refs/heads/<branch_id>: the new commit hash.
    - Append to reflog/heads/<branch_id>: "<old_head> <new_head> <timestamp> save"

12. COMPLETE TRANSACTION:
    - Delete transactions/pending.json (or rename to transactions/completed/<timestamp>.json for a brief grace period, then prune).

13. NOTIFY UI:
    - The Tauri command returns success with the new CommitSummary.
    - The UI animates the new node into the Version Track.
    - Toast notification fires.
```

### 4.2 Transaction Recovery on Launch

On every launch, BEFORE opening any project, check if `transactions/pending.json` exists in the relevant project's VCS repository.

**Case A: Snapshot written, commit written, project file written, branch ref NOT updated.**
You can detect this because: `pending.json` exists, the commit object exists, the project file exists and its content matches the snapshot. Action: write the branch ref to point to the new commit. Delete `pending.json`. The save completed successfully.

**Case B: Snapshot written, commit written, project file NOT written (crash between steps 9 and 10).**
The project file still has the old content. The new commit exists but the branch ref doesn't point to it yet. Action: the project file is valid (old state). The new commit is an orphan. Delete `pending.json`. The orphaned commit will be cleaned up by GC after the grace period. The user loses only the in-progress save (which is normal crash behavior — they also have crash recovery from System 1 to restore the working state).

**Case C: Nothing was written (crash during steps 1-8).**
No `pending.json` exists or it's corrupt. The repository is in its last valid state. Nothing to do.

**Case D: Everything written, `pending.json` exists but step 12 failed.**
Identical to Case A — complete the transaction cleanup.

The key invariant: the project file and the branch ref must always agree. If they don't, `pending.json` contains enough information to resolve the discrepancy.

---

## PART 5 — THE TAURI COMMAND LAYER

This is the bridge between the Rust VcsEngine and the React UI. It lives in `apps/desktop/src-tauri/src/commands/vcs.rs`.

### 5.1 State Management

Add `VcsEngine` to Tauri's managed state. It is initialized when a project is opened and set to `None` when no project is open:

```rust
// In the Tauri app state:
struct AppState {
    store: Arc<Mutex<Store>>,        // existing
    vcs: Arc<Mutex<Option<VcsEngine>>>, // new
}
```

When `octavius_project_load` runs (a project is opened), after loading the project into the store, initialize the VcsEngine:
```rust
let vcs_engine = VcsEngine::open(&project_dir)?;
// Handle the first-open case: if no repository exists, it's created by open()
*state.vcs.lock() = Some(vcs_engine);
```

### 5.2 The Save Flow Integration

When the user presses Ctrl+S, the Tauri command sequence is:

```
1. Frontend sends: vcs_save_version { message: Option<String> }

2. Tauri handler:
   a. Lock the store, clone the current project (Arc::clone)
   b. Get the VcsEngine from state
   c. Call vcs_engine.save_version(&project, message)
      This does all 13 steps from Part 4.
   d. Get the CommitSummary from the result
   e. Update the store's saved_revision to match the new commit
   f. Return the CommitSummary to the frontend

3. Frontend receives CommitSummary:
   a. Animates new node onto Version Track
   b. Updates history panel
   c. Shows toast notification
   d. Clears the unsaved-changes amber indicator
```

### 5.3 All Tauri Commands for VCS

Each VcsEngine method gets a corresponding Tauri command. The naming follows the UI spec's terminology (no Git terms):

```rust
// Status
#[tauri::command] vcs_get_status(state) -> RepositoryState
#[tauri::command] vcs_get_storage_stats(state) -> StorageStats

// History
#[tauri::command] vcs_get_graph(state) -> Vec<CommitSummary>
#[tauri::command] vcs_get_commit_details(state, commit_id: String) -> CommitDetails
#[tauri::command] vcs_compare_commits(state, commit_id_a: String, commit_id_b: String) -> DetailedDiff

// Saving
#[tauri::command] vcs_save_version(state, message: Option<String>) -> CommitSummary
#[tauri::command] vcs_quick_save(state) -> CommitSummary  // same as save_version but with None message

// Version lines (branches)
#[tauri::command] vcs_list_version_lines(state) -> Vec<BranchRef>
#[tauri::command] vcs_create_version_line(state, name: String, from_commit_id: String, color: String) -> BranchRef
#[tauri::command] vcs_switch_version_line(state, branch_id: String) -> SwitchResult
  // SwitchResult contains the new Project state AND all metadata needed to update the store
#[tauri::command] vcs_rename_version_line(state, branch_id: String, new_name: String) -> ()
#[tauri::command] vcs_archive_version_line(state, branch_id: String) -> ()
#[tauri::command] vcs_delete_version_line(state, branch_id: String, force: bool) -> DeletionResult

// Preview (read-only time travel)
#[tauri::command] vcs_load_version_preview(state, commit_id: String) -> Project
  // Does NOT change store state. Returns project for UI preview only.
#[tauri::command] vcs_exit_preview(state) -> ()  // stateless, UI-only signal

// Milestones (tags)
#[tauri::command] vcs_mark_milestone(state, commit_id: String, name: String) -> ()
#[tauri::command] vcs_delete_milestone(state, name: String) -> ()

// Export
#[tauri::command] vcs_export_version(state, commit_id: String, dest_path: String) -> ()

// Go Back (destructive rollback)
#[tauri::command] vcs_rollback_to(state, commit_id: String) -> Project
  // Destructive. UI must show the full confirmation flow before calling this.

// Undo this save's changes (revert)
#[tauri::command] vcs_prepare_revert(state, commit_id: String) -> RevertPreview
#[tauri::command] vcs_apply_revert(state, preview_id: String, resolved: Option<Vec<ConflictResolution>>) -> CommitSummary

// Combine (merge)
#[tauri::command] vcs_prepare_combine(state, source_branch_id: String, target_branch_id: String) -> MergePreview
#[tauri::command] vcs_apply_combine(state, preview_id: String, resolutions: Vec<ConflictResolution>) -> CommitSummary

// Bring a change over (cherry-pick)
#[tauri::command] vcs_prepare_cherry_pick(state, commit_id: String) -> CherryPickPreview
#[tauri::command] vcs_apply_cherry_pick(state, preview_id: String, resolutions: Vec<ConflictResolution>) -> CommitSummary

// Maintenance
#[tauri::command] vcs_optimize(state) -> OptimizeReport
#[tauri::command] vcs_verify_integrity(state) -> IntegrityReport
```

### 5.4 Events (Backend → Frontend)

The backend emits events for long-running operations:

```rust
app.emit_all("vcs:save-started", payload)?;
app.emit_all("vcs:save-completed", CommitSummaryPayload)?;
app.emit_all("vcs:switch-progress", ProgressPayload { percent: 0-100 })?;
app.emit_all("vcs:switch-completed", SwitchCompletedPayload)?;
app.emit_all("vcs:optimize-progress", ProgressPayload)?;
app.emit_all("vcs:optimize-completed", OptimizeReportPayload)?;
app.emit_all("vcs:recovery-found", RecoveryCandidatesPayload)?;  // on launch
app.emit_all("vcs:auto-save-completed", ())?;  // silent, just to update status indicator
```

The frontend subscribes to these with Tauri's `listen()` API.

---

## PART 6 — THE REACT/TYPESCRIPT FRONTEND

This is the UI layer. Every UI component described in the UI spec (document 4) is implemented here. The UI never touches the file system or VCS repository directly — it only calls Tauri commands and listens to events.

### 6.1 State Structure

Add VCS state to the React store (Zustand or whatever state management Octavius uses):

```typescript
interface VcsState {
  // Repository state
  currentBranch: BranchRef | null;
  currentCommitId: string | null;
  isDirty: boolean;  // true = unsaved changes exist
  isInPreviewMode: boolean;
  previewCommitId: string | null;

  // Graph data (lightweight summaries)
  commits: Record<string, CommitSummary>;
  branches: BranchRef[];

  // Operation state
  isSaving: boolean;
  isSwitching: boolean;
  switchProgress: number;

  // Compare state
  compareCommitA: string | null;
  compareCommitB: string | null;
  compareDiff: DetailedDiff | null;

  // Merge/cherry-pick/revert pending state
  pendingOperation: MergePreview | CherryPickPreview | RevertPreview | null;
}
```

### 6.2 The Dirty State Tracking

The `isDirty` flag is the most important piece of state for the save button behavior.

It must be set to `true` whenever:
- Any project edit is made (any store mutation that changes editing content)
- The project is loaded via crash recovery

It must be set to `false` when:
- A version save completes successfully
- The user discards changes during a version line switch

Implement a `useVcsDirtyTracker` hook that wraps the project store's mutation dispatcher. Every time the project revision increments, set `isDirty = true`. When a save completes (event `vcs:save-completed`), set `isDirty = false`.

### 6.3 Component Architecture

The main VCS UI components, and where they live:

**`<VcsTopBar />`** — Rendered inside the top menu bar. Contains:
- `<CurrentVersionIndicator />` — shows "v12 · 2 hours ago"
- `<VersionLineSwitcher />` — the branch dropdown
- `<SaveVersionButton />` — the primary CTA with dirty indicator

**`<VersionTrack />`** — Rendered as the first row inside the timeline component, above all video/audio tracks. Contains:
- Multiple `<VersionRail color={lineColor} />` components, one per active version line
- `<VersionNode commit={summary} />` dots on each rail

**`<VersionHistoryPanel />`** — The collapsible right sidebar (Zone 5). Contains:
- `<VersionLineTabs />`
- `<VersionSearchBar />`
- `<VersionList />` with `<VersionEntry />` cards
- Toggle between list view and `<VersionTreeView />`

**`<SaveVersionDialog />`** — Modal dialog for saving

**`<MilestoneDialog />`** — Modal for marking milestones

**`<CreateVersionLineDialog />`** — Modal for new branch creation

**`<ManageVersionLinesModal />`** — Full modal for branch management

**`<PreviewBanner />`** — Top banner during preview mode

**`<CombineFlow />`** — Multi-step modal for merge

**`<ConflictResolutionModal />`** — Full-screen conflict resolver

**`<CherryPickDialog />`** — Dialog for cherry-pick

**`<RevertDialog />`** — Dialog for revert

**`<RollbackConfirmation />`** — Two-step confirmation for hard rollback

**`<CompareBar />`** — Top bar during compare mode

**`<CompareDiffOverlay />`** — Timeline overlay component showing green/red/yellow highlights

**`<CompareSummaryPanel />`** — Floating summary during compare

**`<StorageManagementDialog />`** — Optimize storage modal

**`<RecoveryDialog />`** — Shown on launch when recovery candidates exist

### 6.4 The Version Tree View Renderer

The tree view is the most technically complex UI component. It renders the commit graph as an SVG or canvas element.

**Layout algorithm:**
1. Load all `CommitSummary` objects (sorted by `created_at`)
2. Group by `branch_id` to determine column positions
3. The `main` branch always gets the leftmost column
4. Other branches get columns ordered by their creation time
5. For each commit, compute its `(column, row)` position. Row = sequence within the branch. Column = branch's column index.
6. For each commit's parents: draw a line from parent's `(column, row)` to this commit's `(column, row)`. If parent is on a different column (merge or branch-off), draw a diagonal/curved bezier.
7. The active branch's column is at full opacity. All others at 50% opacity.

**Interaction:**
- Each commit node is clickable (triggers selection → shows details panel)
- Hover shows tooltip
- Column headers are clickable (switches active version line)
- Zoom: scale the entire SVG coordinate space
- Pan: translate the SVG viewport

Use virtualization: only render nodes that are within the visible viewport + a buffer. For projects with hundreds of versions, rendering all nodes at once will be slow.

### 6.5 The Compare Diff Overlay

When the compare mode is active, the timeline component receives the `DetailedDiff` and renders overlays:

For each clip in `added_clip_ids`: find the React DOM element for that clip in the timeline, add a `rgba(81,207,102,0.25)` overlay div positioned to match it, with a "Added in v{B}" badge.

For each clip in `removed_clip_ids`: same but `rgba(255,107,107,0.25)` and "Removed after v{A}" badge.

For each clip in `modified_clips`: `rgba(255,212,59,0.8)` outline border, with a badge showing the first change description.

The overlay divs are absolutely positioned within the timeline scroll container, using the clip's `start` and `duration` to compute their left/width in the timeline's coordinate system (pixels per second × clip start/duration).

### 6.6 Keyboard Shortcuts

Implement all shortcuts from the UI spec (Section 20) using a global keyboard handler. All shortcuts must work regardless of focus state, with standard exceptions for text input fields (when a text input is focused, Ctrl+S should still work because it's a save shortcut, but it should not interfere with text editing shortcuts like Ctrl+A for select-all).

### 6.7 The Recovery Dialog

On application launch, before the main editor renders, subscribe to the `vcs:recovery-found` event. If it fires with candidates:

Show a full-screen modal:
```
┌──────────────────────────────────────────────────────┐
│                                                      │
│  Octavius found unsaved work                        │
│                                                      │
│  It looks like Octavius closed unexpectedly.        │
│                                                      │
│  Project: "Documentary Edit"                        │
│  Last auto-saved: 2 minutes ago                     │
│                                                      │
│  [ Recover unsaved work ]    [ Start fresh ]        │
│                                                      │
└──────────────────────────────────────────────────────┘
```

"Recover unsaved work": loads the recovery snapshot, sets `isDirty = true` immediately. The editor opens with the amber save indicator showing. The user must save a version to commit the recovery to history.

"Start fresh": discards the recovery candidate. Opens the project from the last saved version. Cleans up the recovery session directory.

---

## PART 7 — ADVANCED OPERATIONS: MERGE, CHERRY-PICK, REVERT

### 7.1 The "Combine" Operation (Merge)

The merge flow is multi-step and the backend does the heavy lifting. Here is the complete logic:

**Step 1: Find common ancestor**
Call `find_lca(source_head, target_head)` which does BFS from both heads through the `parents` links. The first commit found in both ancestor sets is the LCA. Store this commit as `BASE`.

**Step 2: Compute change sets**
```
source_changes = diff(BASE_project, SOURCE_HEAD_project)
target_changes = diff(BASE_project, TARGET_HEAD_project)
```
Both diffs produce a `ChangeSet` which is a map from entity_id+property_path to `{old_value, new_value}`.

**Step 3: Classify each change**
```
for each change in source_changes:
    if entity_id+property not in target_changes:
        → AUTO_APPLY (source changed it, target didn't)
    else if source_changes[k].new_value == target_changes[k].new_value:
        → AUTO_APPLY (both made the same change, no conflict)
    else:
        → CONFLICT (both changed it differently)

for each change in target_changes:
    if entity_id+property not in source_changes:
        → KEEP_OURS (target changed it, source didn't)
    (if in source_changes, already handled above)
```

**Step 4: Build MergePreview**
```rust
MergePreview {
    id: uuid,   // For correlating prepare → apply
    source_branch: BranchRef,
    target_branch: BranchRef,
    base_commit_id: String,
    auto_applicable_changes: Vec<Change>,
    conflicts: Vec<MergeConflict>,
}
```

**Step 5: UI presents conflicts to user**
For each conflict, the user sees the two versions side-by-side and picks one. The chosen resolution is sent back as `Vec<ConflictResolution>` where each resolution is `{conflict_id, chosen: "source" | "target"}`.

**Step 6: Apply merge**
- Start with the TARGET branch's current project state (as the base to apply into)
- Apply all `AUTO_APPLY` changes
- Apply all `KEEP_OURS` (no-op, target already has these)
- Apply all resolved conflicts using the user's choice

The application of changes is a mutation of the project's JSON structure. For each change with path `clips.{id}.start`, set that value in the target project.

**Step 7: Validate the merged result**
Run a consistency check: do all clip references in the merged project point to clips that exist? Do all track references exist? Are there any duplicate position overlaps (if the editor's rules forbid overlapping clips)? If validation fails, surface errors before creating the commit.

**Step 8: Create merge commit**
Call `vcs_engine.apply_combine()` which:
- Saves the merged project as a new snapshot
- Creates a commit with TWO parents: `[target_head_commit_id, source_head_commit_id]`
- Updates the target branch HEAD to the new commit

### 7.2 The "Bring a Change Over" Operation (Cherry-Pick)

Cherry-pick is simpler than merge because it targets a specific commit's changes, not an entire branch.

**Step 1: Compute the commit's delta**
```
commit_changes = diff(PARENT_of_commit_project, COMMIT_project)
```
This gives you exactly what that one commit introduced.

**Step 2: Check for asset dependencies**
For each clip referenced in `commit_changes`, verify the clip's `asset_id` (if any) exists in the current target project's assets. If not → dependency warning.

**Step 3: Apply to current state**
Apply `commit_changes` to the current HEAD's project state. Detect conflicts (same as merge step 3 but simpler: `conflict = change targets an entity that was also changed between BASE and current HEAD`).

**Step 4: Create cherry-pick commit**
One parent: the current HEAD. The snapshot is the merged result. The commit message is auto-prefixed: "Brought in: {source_commit_message} (from {source_branch_name})".

### 7.3 The "Undo This Save's Changes" Operation (Revert)

Revert creates a new commit that is the inverse of a specific old commit.

**Step 1: Compute the inverse change set**
```
commit_changes = diff(PARENT_of_commit_project, COMMIT_project)
inverse_changes = for each change: {old_value: change.new_value, new_value: change.old_value}
```
The inverse change set, when applied to the current HEAD, would undo what that commit introduced.

**Step 2: Detect conflicts**
Apply the inverse changes against the current HEAD. If the current HEAD no longer has the original value (something later changed it further), that's a conflict.

For example: the commit being reverted changed clip A's duration from 10s to 8s. The current HEAD has clip A at 6s (someone trimmed it further). The inverse change wants to set it back to 10s. Conflict: the reverted value (8s) doesn't match the current value (6s) — we can't simply restore the original 10s without violating the later editing intent.

**Step 3: Present conflicts if any**
Same conflict resolution UI as merge.

**Step 4: Create revert commit**
One parent: current HEAD. Message is auto-prefixed: "Undid: {original_message}".

---

## PART 8 — EDGE CASES AND THEIR EXACT HANDLING

Every item here has a specific behavior. The agent must implement all of them.

### 8.1 Save-Related Edge Cases

**Identical save (no content change):** The canonical hash matches HEAD's snapshot_id. Do NOT create a new commit. If triggered by Ctrl+S with the dialog open, close the dialog and show brief toast: "Nothing changed since last save." If triggered by Quick Save, show brief toast: "No changes to save." The unsaved indicator behavior: if there are truly no content changes but `isDirty` is true (e.g., user changed timeline scroll position), `isDirty` should return to false since there's nothing meaningful to save.

**Save while a previous save is in progress:** The VcsEngine holds a save mutex. The second save waits until the first completes. The UI shows a subtle "Saving..." spinner during the wait. After the first save completes, if the project state hasn't changed since the first capture, the second save detects this (same hash) and shows "Already saved."

**User edits during background serialization:** The captured state is fixed at step 1 of the save sequence (Arc clone). Later edits go to the store but don't affect the captured state. The `isDirty` flag stays true during serialization because newer edits exist. After the save completes, the flag reflects the state relative to the NEWLY saved commit.

**Application crash during save:** See Part 4.2 (Transaction Recovery). The application always recovers to a consistent state.

**Disk full during save:** The atomic write's temp file write will fail with an IO error. `atomic_write` returns this error. The VcsEngine returns `VcsError::DiskFull`. The Tauri command returns this error to the frontend. The frontend shows a persistent error toast: "Save failed — disk may be full. Free up space and try again." The project file is intact (the temp file failed, the original was never touched). `isDirty` remains true.

### 8.2 Version Line Switch Edge Cases

**Unsaved changes on switch:** The UI shows the "You have unsaved changes" dialog BEFORE calling `vcs_switch_version_line`. Only if the user chooses "Discard" or completes "Save first" does the Tauri command run.

**Switch to a version line with missing media:** The branch's project state may reference media files that don't exist on disk. After switching, run a media reference check. If missing media is found, show the relink dialog. The project loads regardless — clips with missing media show as offline (standard editor behavior), they don't prevent the switch.

**Switch to a version line with an unavailable effect plugin:** Same pattern — show warning, load anyway, affected clips show with a "Plugin unavailable" badge.

**Large project switch (>3 seconds):** After 3 seconds of loading, show "Loading a large project — almost there..." text over the progress bar. After 8 seconds: add a cancel button. Cancelling a switch restores the previous branch state (which is still valid — you haven't changed anything yet).

### 8.3 Version Line Management Edge Cases

**Delete the last remaining version line:** `vcs_delete_version_line` returns `VcsError::CannotDeleteLastBranch`. The UI shows: "You can't delete the only remaining version line." The delete button is disabled if there's only one version line.

**Delete the currently active version line:** Returns `VcsError::CannotDeleteActiveBranch`. The UI shows: "Switch to a different version line before deleting this one."

**Delete a version line with unmerged commits:** Returns `VcsError::BranchHasUnmergedHistory { unmerged_count: N }`. The UI shows: "This version line has {N} saves that haven't been combined into another line. Deleting it will permanently remove them." With two options: "Delete anyway" and "Archive instead" (safe). The "Delete anyway" button is in accent-tertiary (red).

**Delete a version line that has a milestone:** The milestone tag in `refs/tags/` points to a commit ID. The commit object still exists on disk even after branch deletion — only the branch ref is deleted. The milestone tag continues to be valid and the commit is reachable through the tag. The UI shows: "This version line contains the milestone '{name}'. The milestone will be kept." After deletion, the milestone appears in a special "Archived milestones" section in the milestone view.

**Rename a version line to an existing name:** The `vcs_rename_version_line` command returns `VcsError::BranchNameConflict`. The inline edit field shows error state: "A version line with this name already exists." Comparison is case-insensitive.

### 8.4 Preview Mode Edge Cases

**User tries to save while in preview mode:** The Save Version button is disabled in preview mode. If somehow triggered (keyboard shortcut), show: "You're previewing an older version. Go back to your current version to save." `isDirty` state is frozen in preview mode — it reflects what was dirty before entering preview.

**User switches version lines while in preview mode:** Force exit preview mode first. The current working branch state is restored, then the version line switch happens normally.

**Preview of a version with missing media:** Show the media offline indicator, same as a normal switch with missing media.

**Preview of the current version:** If the user clicks "Preview" on the most recent commit (the current HEAD), this is a no-op effectively. Show a brief tooltip: "You're already on this version."

### 8.5 Rollback (Go Back) Edge Cases

**Rollback to a version that is the current HEAD:** Block this action. The option shows as greyed out with tooltip: "This is already your current version."

**Rollback past a milestone tagged "Delivered" or "Final":** The `vcs_rollback_to` command checks if any commit between the target and the current HEAD has a milestone tag matching these keywords (case-insensitive). If found, it returns `VcsError::RollbackBlockedByMilestone { milestone_name }`. The UI shows the lock state as described in the UI spec Section 11.5.

**Rollback on the last remaining commit (initial commit):** Rollback to the initial commit is effectively a full project reset to the initial state. This is valid but requires the full two-step confirmation.

### 8.6 Merge/Combine Edge Cases

**Combine a version line into itself:** Blocked at the UI level — the "Bring changes from" and "Into" selectors cannot be set to the same line.

**Combine when source or target has no commits:** If a version line was just created and has no saves, there's nothing to combine. The UI hides the combine option for empty version lines.

**Combine when common ancestor is not found:** This theoretically shouldn't happen in a single-project repository (all branches share the initial commit as an ancestor). If it somehow occurs (repository corruption), return `VcsError::NoCommonAncestor` and show: "Cannot combine these version lines — their histories appear to be unrelated. Run a repository integrity check."

**User cancels mid-conflict-resolution:** The pending operation state is cleared. The target branch HEAD is unchanged. No partial changes are applied.

**Combine creates a merge commit that results in overlapping clips:** After the merge, run the editor's timeline validation rules. If the merged state would have overlapping clips on the same track (if the editor disallows this), surface these as additional conflicts in the resolution UI rather than silently creating an invalid project.

### 8.7 Repository Integrity Edge Cases

**Repository metadata is corrupt but project file is fine:** `VcsEngine::open()` returns `VcsError::CorruptRepository`. The Tauri handler catches this and still loads the project file normally (project opening is independent of VCS). The UI shows a non-blocking warning banner: "Version history couldn't be loaded. Your project is still open. [Run repair →]"

**A commit object file is missing:** Detected during `verify_integrity()`. The commit is marked as unreachable. The history graph shows a gap or broken connection at that point. A warning appears: "Some version history may be damaged. Earlier versions might not be accessible."

**A snapshot object file is missing:** If the snapshot for a commit is missing, that commit cannot be loaded (preview, restore, etc.). Operations that require loading that snapshot show: "This version's data is unavailable. It may have been removed." Other operations (the graph display, navigation) still work.

**The HEAD file points to a non-existent branch ref:** Detected on `VcsEngine::open()`. Auto-repair: scan all branch refs, find the most recently updated one, set HEAD to that branch. Log the repair. The UI shows a brief toast: "Version history was repaired. Please verify your work is intact."

### 8.8 Thumbnail Edge Cases

**Thumbnail generation fails or times out:** Use a placeholder thumbnail (a dark frame with the project name). Never abort a save because thumbnail generation failed. The save must complete regardless.

**Thumbnail for a recovered crash session:** Generate from the current timeline state when the user clicks into that version in the history panel (lazy generation), not at recovery time.

### 8.9 Export Edge Cases

**Export from a version with missing media:** Show a pre-export warning dialog listing all missing media files. User can choose to proceed (offline clips appear as black in the export) or cancel to relink the media first.

**Export while a current-version export is in progress:** Each export creates an isolated render session from the immutable snapshot. Multiple exports can run simultaneously — they don't interfere with each other or with the current editing session.

---

## PART 9 — STORAGE AND GARBAGE COLLECTION

### 9.1 The Reachability Principle

An object (snapshot or commit) is reachable if it can be reached by:
1. Walking from any branch HEAD through `parents` links — all commits on all active branches
2. Walking from any tag ref — the tagged commit
3. Walking from any commit reachable by rule 1 or 2 — all ancestors

An object is unreachable if no reference leads to it. Unreachable objects can be candidates for deletion AFTER a grace period (default: 30 days). This grace period protects against accidental branch deletion.

### 9.2 The Optimize Operation

When the user triggers "Optimize project storage":

1. **Enumerate all reachable objects:** Walk all branch heads and tag refs through the parent chain. Collect all snapshot_ids referenced by reachable commits. This gives the set of reachable commit IDs and reachable snapshot IDs.

2. **Find unreachable objects:** Scan `objects/commits/` and `objects/snapshots/` on disk. Anything not in the reachable sets is unreachable.

3. **Apply grace period:** For each unreachable object, check its `created_at` timestamp. If it was created less than 30 days ago, skip it. If older than 30 days, mark for deletion.

4. **Delete unreachable old objects:** Delete the marked object files. Log each deletion.

5. **Clean up orphaned summaries and thumbnails:** If a commit no longer has its object file, delete its summary and thumbnail too.

6. **Prune old auto-saves:** Delete auto-save ring files older than 30 days.

7. **Report:** Return how many bytes were freed.

Never delete: recovery session data (that's managed separately), any object reachable from active branches or tags, any object within the grace period.

### 9.3 Storage Stats

For display in the settings panel:
- Count bytes in `objects/snapshots/` → "Version snapshots: X MB"
- Count bytes in `objects/commits/` + `metadata/` → "Version metadata: X MB"  
- Count bytes in `thumbnails/` → "Thumbnails: X MB"
- Count bytes in `Auto-Save/` → "Auto-saves: X MB"
- Count bytes in `Recovery/` → "Recovery data: X MB"
- Total: sum of all above

---

## PART 10 — IMPLEMENTATION ORDER (CRITICAL: DO NOT SKIP STEPS)

This is the exact order the agent must work in. Each phase has an acceptance criterion. Do not start the next phase until the acceptance criterion is met.

### Phase 1 — Persistence Foundation
**Work:** Create `octavius-format` crate, migrate FilmCraft's atomic.rs and autosave.rs, build the envelope/decode/migration framework in lib.rs, build recovery.rs, update persistence_ops.rs.
**Acceptance criterion:** All existing `.octavius` project files load without error. A project saved with the new system can be reopened. The TypeScript web editor still opens files saved by the new system. Atomic write works (verify with manual kill-during-save test). Recovery works (simulate crash, verify recovery dialog on relaunch).

### Phase 2 — VCS Object Layer
**Work:** Create `octavius-vcs` crate, implement repository structure, canonical serializer, snapshot objects, commit objects, commit summaries, branch refs, HEAD management, tag refs, reflog.
**Acceptance criterion:** A project can be initialized as a repository. A version can be saved (creating snapshot + commit). The commit can be loaded back and the project reconstructed identically. The canonical hash is deterministic (saving the same project twice produces the same snapshot hash). The branch HEAD moves forward correctly.

### Phase 3 — Save Integration
**Work:** Implement the full 13-step save transaction in `VcsEngine::save_version()`, implement transaction journal, implement transaction recovery on launch, add `vcs_save_version` Tauri command, connect to frontend `isDirty` tracking and Save button.
**Acceptance criterion:** Ctrl+S creates a version. Identical saves don't duplicate (hash check works). Interrupted saves recover correctly (test by killing process at each step). The Version History Panel shows the new commit after save.

### Phase 4 — Branch Management
**Work:** Implement create branch, switch branch, rename, archive, delete. Implement the branch switch flow with dirty-state protection. Connect all Tauri commands. Build `<VersionLineSwitcher />`, `<CreateVersionLineDialog />`, `<ManageVersionLinesModal />`.
**Acceptance criterion:** Multiple version lines can be created. Switching between them loads the correct project state. Unsaved changes are protected. All error cases handled (last branch, active branch, unmerged history).

### Phase 5 — History UI
**Work:** Build the Version Track in the timeline, `<VersionHistoryPanel />`, version list, version entry cards, expanded entries, tree view graph renderer, tooltips, context action popups.
**Acceptance criterion:** The full history is visible and navigable. The tree view correctly shows branch/merge relationships. Nodes are clickable. The panel updates in real time after saves.

### Phase 6 — Milestones, Preview, Export
**Work:** Implement milestone tagging, preview mode (load commit without changing store), export from any version. Build `<MilestoneDialog />`, `<PreviewBanner />`, modify export dialog.
**Acceptance criterion:** Milestones appear on nodes with green star. Preview mode loads old state, blocks edits, restores on exit. Export from any version produces a valid `.octavius` file.

### Phase 7 — Compare View
**Work:** Implement `compare_commits` in VcsEngine, implement DetailedDiff computation, build `<CompareBar />`, `<CompareDiffOverlay />`, `<CompareSummaryPanel />`.
**Acceptance criterion:** Selecting two versions in the history shows green/red/yellow highlights on the correct clips in the timeline. Navigation through changes works. Cross-branch comparison works.

### Phase 8 — Go Back (Rollback)
**Work:** Implement `VcsEngine::rollback_to()` with reflog update. Build the two-step confirmation dialog with milestone blocking and the 2-second delay button.
**Acceptance criterion:** Rollback moves the branch HEAD back. Later commits become unreachable. The milestone blocking works. The destructive path requires the full confirmation sequence.

### Phase 9 — Revert and Cherry-Pick
**Work:** Implement prepare_revert and apply_revert. Implement prepare_cherry_pick and apply_cherry_pick. Build dialog UIs. Implement the conflict resolution flow.
**Acceptance criterion:** Revert creates a new commit that is the inverse of the targeted commit. Cherry-pick brings a specific commit's changes across. Both handle conflicts correctly.

### Phase 10 — Combine (Merge)
**Work:** Implement LCA algorithm, three-way diff, auto-resolution, conflict detection. Implement prepare_combine and apply_combine. Build the full merge UI flow including `<CombineFlow />` and `<ConflictResolutionModal />`.
**Acceptance criterion:** Non-conflicting changes are auto-applied. Conflicts are surfaced one by one. Resolved merge creates a two-parent commit. The tree view shows the merge connection line.

### Phase 11 — Storage and Maintenance
**Work:** Implement reachability scanner, garbage collection with grace period, storage stats, optimize operation. Build the storage management UI.
**Acceptance criterion:** Optimize correctly identifies unreachable objects. Reachable objects are never deleted. Storage stats are accurate. The UI shows current usage and allows one-click optimization.

### Phase 12 — Polish and Edge Cases
**Work:** Handle all edge cases from Part 8. Run through all error states. Test recovery scenarios. Verify all keyboard shortcuts. Verify the onboarding tooltip. Verify all toast notifications.
**Acceptance criterion:** Every scenario in Part 8 produces the correct behavior. No error state shows a blank screen or frozen UI.

---

## PART 11 — WHAT NEVER TO DO

These are non-negotiable rules. Violating any of them breaks the system.

1. **Never expose Git terminology in the UI.** Not in button labels, not in error messages, not in tooltips. Use the terminology map from the UI spec Section 23 without exception.

2. **Never modify a committed snapshot.** Once a snapshot object is written to disk, it is immutable. Never rewrite it. If you need to "update" something, create a new snapshot.

3. **Never modify a committed commit object.** Same rule. A commit's content hash is its identity. Rewriting it changes its ID and breaks all parent references to it.

4. **Never apply changes to the live store during an operation that might be cancelled.** Merge, cherry-pick, revert — all of these work on a COPY of the project state, not the live store. Only apply to the live store when the user confirms and the commit is created.

5. **Never let recovery data pollute version history.** The `Recovery/` directory is completely separate from `.octavius-vcs/`. A recovery restore loads into the working copy. Only a subsequent explicit save creates a version commit.

6. **Never delete objects without reachability analysis.** You cannot delete a commit just because its branch was deleted. You must verify no tag, no other branch, no other commit references it.

7. **Never load a project file without going through `octavius_format::decode`.** This ensures the three-case compatibility logic runs. Directly deserializing the raw JSON bypasses migration and legacy format handling.

8. **Never block the UI thread during VCS operations.** All Tauri commands are async. The VcsEngine methods are sync (they run in a thread pool). Long operations emit progress events. The UI never freezes.

9. **Never show raw technical data to the user.** Commit hashes, snapshot IDs, parent arrays — these are implementation details. The UI shows version numbers (v1, v2), human-readable names, relative timestamps, and plain-language change descriptions.

10. **Never skip the transaction journal.** The journal exists for crash recovery. Skipping it for "speed" means a crash at the wrong moment corrupts the repository.

---

## PART 12 — VERIFICATION CHECKLIST

Before declaring implementation complete, verify every item:

**Persistence:**
- [ ] Existing bare `.octavius` files load without error
- [ ] New saves are atomic (kill during save → old file intact)
- [ ] TypeScript web editor opens files saved by new system
- [ ] Crash recovery works end-to-end
- [ ] Auto-save ring rotates correctly (max 20 files)

**VCS Core:**
- [ ] Canonical hash is deterministic for identical project states
- [ ] Different project states produce different hashes
- [ ] Snapshot deduplication works (saving same state twice doesn't create two snapshot files)
- [ ] Commit parent chain is correct
- [ ] Branch ref updates are atomic
- [ ] Reflog records every HEAD change
- [ ] Transaction recovery handles all crash scenarios

**UI Completeness:**
- [ ] All 23 sections of the UI spec are implemented
- [ ] No Git terminology appears anywhere in the UI
- [ ] All keyboard shortcuts work
- [ ] All toast notifications fire correctly
- [ ] All error states show appropriate messages
- [ ] All dialogs handle Escape key correctly
- [ ] Version Track shows dots at correct timeline positions
- [ ] Tree view correctly shows branch relationships and merge connections
- [ ] Compare diff overlay correctly highlights changed clips

**Edge Cases:**
- [ ] All items in Part 8 produce the correct behavior
- [ ] Storage optimization runs without deleting reachable objects
- [ ] The onboarding tooltip shows once and never again

---

*This document is the complete, authoritative implementation guide for the Octavius Version Control system. The agent should read every section before beginning and reference specific sections as needed during implementation.*