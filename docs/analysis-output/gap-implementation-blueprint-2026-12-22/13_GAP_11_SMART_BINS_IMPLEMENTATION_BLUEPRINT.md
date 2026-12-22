# GAP-11 · Smart Bins and Metadata Media Management Implementation Blueprint

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Date:** 2026-12-22
- **Mode:** read-only inspection. No build, no test run, no source modification. The only write is this document.
- **Evidence drafts read first:** `analysis-output/competitive-intelligence/drafts/01-frontend-editor-ui.md`, `04-media-playback-preview.md`, `09-shell-browser-ai-lifecycle.md`, `03-app-dispatch-persistence.md`, `GAP_ANALYSIS_CODE_LEVEL.md`.
- **Verification rule applied:** every anchor below was re-checked against source in this session before being cited.
- **Classification vocabulary:** `VERIFIED` (read directly in source), `PARTIALLY VERIFIED` (some part read, rest not established), `INFERRED` (reasoned from verified facts, not direct evidence), `NOT FOUND` (absent within a stated search boundary), `NOT TESTED` (exists but not executed here), `BLOCKED` (cannot proceed without a decision or external dependency).

## 0. Verdict

| Question | Answer | Classification |
|---|---|---|
| Do folders/bins exist? | Manual, single-level folders exist end to end (model → command → reducer → panel). | `VERIFIED` |
| Do *smart* (query-driven) bins exist? | No. The project panel has ephemeral local "bins" whose query is a filename substring, held in React `useState` and never persisted. | `VERIFIED` |
| Does a metadata index exist? | No persisted index. Rich probe metadata exists per asset; the only Rust search is `AssetRegistry::search` (path/id substring) and it has no consumer outside its own crate. | `VERIFIED` |
| Cross-project collections? | No. Media bytes are project-scoped (`project-<id>/assets`). | `VERIFIED` |
| Is the data needed for smart bins present? | Mostly yes: probe JSON, dimensions, duration, fps, size, content hash, folder id, storage mode, source path, provenance. Tags/ratings/people are absent. | `PARTIALLY VERIFIED` |

The gap is therefore **not** "no metadata". The gap is: no normalized metadata type, no index, no query representation, no saved query, no dynamic bin, and no cross-project identity.

---

## E1 · Existing implementation map (exact-line excerpts)

### E1.1 Project model: flat folders, two parallel asset collections

```rust
// rust/engine/crates/octavius-core/src/model.rs:890-897
/// TS `ProjectFolder` (engine-core.ts:105).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFolder {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}
```

There is no `parent_id`: folders are flat. The project root holds all three collections:

```rust
// rust/engine/crates/octavius-core/src/model.rs:1196-1201
    #[serde(default)]
    pub uploads: Vec<UploadedFile>,
    #[serde(default)]
    pub folders: Vec<ProjectFolder>,
    #[serde(default)]
    pub media_assets: Vec<MediaAsset>,
```

Two asset collections coexist:

- `uploads: Vec<UploadedFile>` (`model.rs:850-887`) — what the Project panel renders.
- `media_assets: Vec<MediaAsset>` (`model.rs:1067-1115`) — the canonical asset row (probe, storage mode, content hash, size, source review).

```rust
// rust/engine/crates/octavius-core/src/model.rs:1067-1110 (abridged)
pub struct MediaAsset {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)] pub duration: Option<f64>,
    #[serde(default)] pub width: Option<u32>,
    #[serde(default)] pub height: Option<u32>,
    #[serde(default)] pub fps: Option<f64>,
    #[serde(default)] pub probe: Option<serde_json::Value>,
    #[serde(default)] pub persist_status: Option<String>,
    #[serde(default)] pub asset_ref: Option<String>,
    #[serde(default)] pub decode_strategy: Option<String>,
    #[serde(default)] pub native_path: Option<String>,
    #[serde(default)] pub source_url: Option<String>,
    #[serde(default)] pub provenance: Option<AssetProvenance>,
    pub storage_mode: Option<StorageMode>,
    pub content_hash: Option<String>,
    pub size_bytes: Option<u64>,
    pub source_review: Option<SourceReview>,
}
```

The TS mirror declares both (`apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts:57-91` for `UploadedFile` + `ProjectFolder`, `:93-122` for `MediaAsset`) and `Project.mediaAssets: MediaAsset[]` (`part_01.ts:26`).

**Shape inconsistency found while mapping:** both reducers treat `mediaAssets` as an array (`reduce.rs:869-872` inserts at index 0; `reducer.ts:2092-2100` prepends), but two consumers index it as a map: `(ctx.project as any)?.mediaAssets?.[c.assetId]` (`menu-adoption/adoption-dialogs.tsx:120`) and `Object.values(project.mediaAssets ?? {})` (`export-workspace/source-metadata.ts:61`). The first would resolve `undefined` for any id; the second happens to work on arrays. Classification: `VERIFIED` (lines read); impact not tested.

### E1.2 Folder commands and reducer semantics (the whole folder feature)

```rust
// rust/engine/crates/octavius-core/src/commands.rs:445-455
    #[serde(rename = "ADD_FOLDER")]
    AddFolder { folder: ProjectFolder },
    #[serde(rename = "REMOVE_FOLDER")]
    RemoveFolder { id: String },
    #[serde(rename = "RENAME_FOLDER")]
    RenameFolder { id: String, name: String },
    #[serde(rename = "MOVE_FILE_TO_FOLDER")]
    MoveFileToFolder {
        fileId: String,
        folderId: Option<String>,
    },
```

```rust
// rust/engine/crates/octavius-core/src/reducer/reduce.rs:819-843 (abridged)
EditorCommand::AddFolder { folder } => {
    project.folders.push(folder);
    true
}
EditorCommand::RemoveFolder { id } => {
    project.folders.retain(|f| f.id != id);
    for u in project.uploads.iter_mut() {
        if u.folder_id.as_deref() == Some(id.as_str()) {
            u.folder_id = None;
        }
    }
    true
}
EditorCommand::RenameFolder { id, name } => { ... true }
EditorCommand::MoveFileToFolder { fileId, folderId } => {
    if let Some(u) = project.uploads.iter_mut().find(|u| u.id == fileId) {
        u.folder_id = folderId;
    }
    true
}
```

Facts that matter for smart bins:

- `MoveFileToFolder` updates **only `uploads`**, never `media_assets` (`reduce.rs:838-843`).
- `RemoveFolder` clears membership on uploads only (`:823-830`).
- `ClearUploads` wipes `uploads`, `folders` **and** `media_assets` in one command (`:813-818`); TS mirrors it (`reducer.ts:2056`).
- `AddUpload` prepends (`:794-797`), so the collection is newest-first, not sorted.
- `AddMediaAsset` is an idempotent, non-destructive merge by id (`:844-873`).
- TS command factories: `add_folder` etc. at `commands.rs:1283-1307`; TS mirror reducer at `reducer.ts:2086-2112`.

The legacy single-folder browser view still exists as UI state: `SET_FOLDER_STATE { valueFolder, folderVideos }` (`commands.rs:428-434`; reducer `reduce.rs:782-792`; model `UiState.value_folder`/`folder_videos` at `model.rs:654-656`; TS `setFolderState` at `engine/commands/part_03.ts:245-249`). It is a view of one folder, not a bin system.

### E1.3 Metadata that already exists (and where it is produced)

Probe extraction is real and ffprobe-backed:

```rust
// apps/desktop/src-tauri/src/commands/media.rs:133-137
#[tauri::command]
pub(crate) async fn octavius_probe_media(path: String) -> ProbeResult {
    tauri::async_runtime::spawn_blocking(move || probe_media_blocking(path))
```

- Probe fields verified in the Rust extractor: duration, dimensions, fps, rotation, VFR and the stream inventory (`rust/engine/crates/octavius-media/src/media_probe.rs:287-406`; `probe_to_record_with_metadata` `:447-486`). Codec, bitrate, sample-rate and channel detail is carried in the TS `MediaProbeResult` and its stream info (`apps/editor-ui/src/features/editor/media/types.ts:165-200,248-265`).
- Native record: `AssetRecord { id, kind, path, hash, duration_ms, width, height, fps, rotation_deg, vfr }` (`octavius-media/src/registry.rs:37-62`).
- TS canonical probe output: `MediaProbeResult` with `container`, `streams`, `durationMs`, `frameRate`, `vfr`, `rotation`, `color`, `creationTime`, `timecode`, `bitrate`, `fileSize`, `diagnostics` (`apps/editor-ui/src/features/editor/media/types.ts:248-265`; stream info `:165-200`).
- Import never fabricates: `media_ops.rs:14-16` states "NO-FAKE-PARITY"; `ImportedAsset` carries real size/hash/fps/rotation/vfr (`media_ops.rs:28-60`).

What is **NOT** in the model today (`NOT FOUND` across `octavius-core`, `octavius-media`, `upload-store.ts`, `project-panel.tsx`): user tags, star ratings, people/face labels, scene markers per asset, "date created" as an indexed field (probe `creationTime` is inside JSON only), comments, or any per-asset custom metadata.

### E1.4 Search and indexing today

Three disconnected mechanisms, none of them a metadata index:

1. **Rust asset registry search** (unused by the product):

```rust
// rust/engine/crates/octavius-media/src/registry.rs:122-133
/// Deterministic search by substring (filename/path) and optional kind.
pub fn search(&self, query: &str, kind: Option<AssetKind>) -> Vec<&AssetRecord> {
    let q = query.trim().to_lowercase();
    let mut matches: Vec<&AssetRecord> = self
        .assets
        .values()
        .filter(|r| kind.is_none_or(|k| r.kind == k))
        .filter(|r| q.is_empty() || r.path.to_lowercase().contains(&q) || r.id.0.to_lowercase().contains(&q))
        .collect();
    matches.sort_by(|a, b| a.id.0.cmp(&b.id.0));
    matches
}
```

   The same registry has `find_by_hash` (`:109-120`), `detect_offline` (`:136-145`), `relink_from_directory` (`:149-186`) and proxy methods (`:188-213`). Repo-wide grep over all first-party `*.rs` for `AssetRegistry` returns only `octavius-media` itself and a comment in `octavius-app/src/media_ops.rs:4` ("existed in `octavius-media` but was **not** reachable"). Classification: `VERIFIED` (library island, no shell consumer).

2. **Project panel client-side filter** (filename only):

```ts
// apps/editor-ui/src/features/editor/panels/project-panel-menu-model.ts:14-17
export function matchesQuery(file: AssetLike, query: string): boolean {
  const q = query.trim().toLowerCase();
  return !q || file.fileName.toLowerCase().includes(q);
}
```

   Sorting covers `name | mediaType | duration | size` (`:19-31`); display metadata covers duration/dimensions/fps/size (`:33-43`).

3. **Ephemeral "bins" in the panel** (a filename filter with a name, not persisted):

```ts
// apps/editor-ui/src/features/editor/panels/project-panel.tsx:768-769
const [bins, setBins] = useState<{ id: string; name: string; query: string }[]>([]);
const [activeBin, setActiveBin] = useState<string | null>(null);
// :779-780
const activeQuery = activeBin ? (bins.find((b) => b.id === activeBin)?.query ?? "") : search;
const filtered = sortAssets(uploads.filter((f) => matchesQuery(f, activeQuery)), sort);
```

   They match only `UploadedFile.fileName`, never probe metadata, folder, hash, or media type; they vanish on reload (plain `useState`, no storage call in the file).

No embedded database exists anywhere: grep over every `*.toml` in the repository for `rusqlite|sqlite|sled|tantivy|redb` returns **0** matches. Classification: `VERIFIED` absence (boundary: all Cargo manifests).

### E1.5 Missing media and relink (the closest thing to an offline index)

```ts
// apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts:481-506
/**
 * Upload ids whose stored source path no longer resolves (probe error).
 * Rows with no filesystem path (web blobs) are skipped ...
 */
export async function findMissingUploads(...): Promise<string[]> {
  ...
  if (probe && probe.error) missing.push(upload.id);
```

`relinkUploadMedia` (`:514+`) re-probes, re-imports and re-points clips only after success ("nothing is dispatched until the replacement has been probed AND imported successfully", `:456-460`). The panel re-probes on every upload-set change (`project-panel.tsx:955-969`) and shows a missing marker (`:770-771`). Native offline detection exists but is unwired (`registry.rs:136-145`; draft 04 §2.2).

### E1.6 Persistence boundary

The whole `Project` (including `uploads`, `folders`, `media_assets`) is serialized into the versioned project envelope (`rust/engine/crates/octavius-format/src/lib.rs:133-156`) and autosaved to `localStorage` under `acs_project_v1` with a recovery backup (`apps/editor-ui/src/features/editor/layout/editor-storage.ts:15-17,85-120`). Any new saved-query field with `#[serde(default)]` is therefore backward compatible in both paths. Media bytes are project-scoped content-addressed files (`octavius-app/src/asset_store.rs:126-160`).

### E1.7 Absence evidence

| Claim | Boundary inspected | Method | Result |
|---|---|---|---|
| No smart bins / saved searches / power bins | all first-party `*.rs, *.ts, *.tsx` under `rust/`, `apps/` (excluding `vendor`, `node_modules`, `target`, `.next`) | repo-wide regex `smart.?bin`, `saved.?search`, `power.?bin`, `media.?index` | 0 hits (`metadata.?index` = 1 unrelated hit in `craft-media` hostile tests) |
| No metadata index database | every `*.toml` | grep for `rusqlite|sqlite|sled|tantivy|redb` | 0 hits |
| No tag/rating model | `octavius-core/src/model.rs`, `octavius-media/src`, `upload-store.ts`, `project-panel.tsx` | field inspection | not found |

---

## E2 · Change inventory

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-core/src/model.rs` | Project model | Add `SavedQuery`, `SmartBin`, `PowerBinRef`, `MediaTags` (all `#[serde(default)]`) | Persist query definitions with the project | serde defaults keep old projects loadable |
| `rust/engine/crates/octavius-core/src/commands.rs` | Command enum + factories | Add `ADD_SAVED_QUERY`, `UPDATE_SAVED_QUERY`, `REMOVE_SAVED_QUERY`, `SET_ASSET_TAGS`, `SET_SMART_BIN_VISIBLE` (names PROPOSED) | The only mutation path is a command | model types |
| `rust/engine/crates/octavius-core/src/reducer/reduce.rs` | Reducer | Reduce new commands; decide undoability | Both reducers must agree | commands |
| `rust/engine/crates/octavius-app/src/media_index.rs` (new) | Derived metadata index | Build/update/query over the project snapshot | Keep index out of the store lock | `octavius-core` types |
| `rust/engine/crates/octavius-media/src/registry.rs` | Asset registry | Extend `search` or expose a query hook (fill the metadata gap) | The crate already owns asset facts | none |
| `rust/engine/crates/octavius-app/src/dispatch.rs` | Store | Notify index invalidation on asset/folder/query changes | Incremental refresh | new module |
| `apps/editor-ui/src/features/editor/engine/engine-core/types/part_01.ts` | TS model mirror | Mirror new types | Parity | Rust model |
| `apps/editor-ui/src/features/editor/engine/engine-core/commands.ts` | TS command types | Mirror new commands | Parity | Rust commands |
| `apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts` | TS reducer | Mirror reduction | Parity | TS commands |
| `apps/editor-ui/src/features/editor/media/media-query.ts` (new) | Query AST + evaluator | Shared semantics for panel | One definition of a smart bin | TS types |
| `apps/editor-ui/src/features/editor/panels/project-panel.tsx` | Panel UI | Replace ephemeral bins with project-backed smart bins; add query editor | User surface | all above |
| `apps/editor-ui/src/features/editor/panels/project-panel-menu-model.ts` | Filter helpers | Delegate to `media-query.ts` | Avoid a second query dialect | new module |
| `rust/engine/crates/octavius-format` | Save/load | No change if fields are `serde(default)`; add round-trip test | Backward compatibility | model |
| `apps/editor-ui/tests/*` + `octavius-core` inline tests | Tests | Parity and semantics tests | Acceptance | all |

No change is proposed to `VCS_ENABLED`, the dispatch fence, or the preview pipeline.

---

## E3 · Proposed contracts (PROPOSED — none of these exists today)

### E3.1 Normalized metadata record

```rust
// PROPOSED
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaMetadataV1 {
    pub asset_id: String,
    pub name: String,
    pub kind: String,                 // video | image | audio | adjustment | colormatte
    pub folder_id: Option<String>,
    pub source_path: Option<String>,   // native_path first, object_url second
    pub storage_mode: Option<String>,
    pub content_hash: Option<String>,
    pub size_bytes: Option<u64>,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vfr: Option<bool>,
    pub rotation_deg: Option<f64>,
    pub container: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub bitrate: Option<f64>,
    pub imported_at: Option<i64>,
    pub tags: Vec<String>,
    pub rating: Option<u8>,
    pub missing: bool,                 // last probe outcome, never a guess
    pub probe_ok: bool,                // false = fields unknown, not zero
}
```

Rules:
- Unknown values are `None`, never `0`/`30`/`""` (mirrors `media_ops.rs:14-16`).
- `probe` JSON stays the raw source of truth; `MediaMetadataV1` is a projection, rebuildable.
- `asset_id` is `UploadedFile.id` for panel rows and `MediaAsset.id` for canonical rows; a reconciliation step must define which id a smart bin matches (see §Unresolved).

### E3.2 Query representation

```rust
// PROPOSED
pub enum MediaQuery {
    All,
    And(Vec<MediaQuery>),
    Or(Vec<MediaQuery>),
    Not(Box<MediaQuery>),
    Text { term: String },                          // name/path/tag substring, case-folded
    Field { field: MediaField, op: FieldOp, value: FieldValue },
}

pub enum MediaField { Kind, Folder, Tag, DurationMs, Width, Height, Fps, SizeBytes, Missing, StorageMode, ContentHash }
pub enum FieldOp { Eq, Contains, In, Gte, Lte, Exists }
pub enum FieldValue { Text(String), Number(f64), Bool(bool), Set(Vec<String>) }
```

Semantics (must be pinned by tests):
- `Text` is case-insensitive substring over `name`, `source_path`, `tags`.
- Numeric comparisons on `None` are `false` (not "0 matches").
- `Folder` matches the explicit folder membership, not smart-bin membership (no recursion, because folders are flat).
- `Not(Missing)` excludes assets whose last probe failed; `Missing` alone is the "offline" bin.
- Query limits: max depth 8, max nodes 128, max text length 256 (validated, rejected with a typed error).

### E3.3 Saved query and dynamic bin

```rust
// PROPOSED
pub struct SavedQuery {
    pub id: String,
    pub name: String,
    pub query: MediaQuery,       // serde-tagged JSON
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct SmartBin {
    pub id: String,
    pub name: String,
    pub saved_query_id: String,
    pub icon: Option<String>,
    pub sort: Option<MediaSort>,
    pub visible: bool,
}
```

Project additions (PROPOSED):

```rust
// Project
#[serde(default)] pub saved_queries: Vec<SavedQuery>,
#[serde(default)] pub smart_bins: Vec<SmartBin>,
#[serde(default)] pub power_bin_refs: Vec<PowerBinRef>,
```

### E3.4 Folder vs bin relationship

| Concept | Membership | Mutability | Persistence |
|---|---|---|---|
| Folder (exists) | Explicit `folder_id` on the row | User moves files | Project |
| Smart bin (new) | Materialized from a query | Read-only view; "move" is refused or converts to a tag edit | Query + bin definition in project |
| Power bin (new) | Cross-project collection | Add/remove asset references | File outside the project (see E3.5) |

A file can appear in a folder and in any number of smart bins simultaneously; smart bins never own files.

### E3.5 Cross-project collections

```rust
// PROPOSED
pub struct PowerBinRef {
    pub asset_id: String,
    pub name: String,
    pub content_hash: Option<String>,
    pub kind: String,
    pub added_at: i64,
}
```

Storage proposal: `%APPDATA%/Octavius/power-bins/<bin-id>.json` (same app-data root already used by `state/core.rs:493`). Resolution rules:
- Match by `content_hash` when present; fall back to `(name, kind, size)` and mark `unresolved` otherwise.
- Never copy media bytes implicitly; "add to project" goes through the existing import path (`media_ops.rs`), because media storage is project-scoped (`asset_store.rs:126-142`).
- A power bin entry never grants external-file access by itself (same rule as `storage_mode` in `model.rs:1093-1099`).

### E3.6 Index API

```rust
// PROPOSED
pub struct MetadataIndex { /* BTreeMap or HashMap + sorted field columns */ }

impl MetadataIndex {
    pub fn rebuild(project: &Project) -> Self;             // O(n log n) worst case
    pub fn upsert(&mut self, row: MediaMetadataV1);
    pub fn remove(&mut self, asset_id: &str);
    pub fn query(&self, q: &MediaQuery) -> Vec<&MediaMetadataV1>; // deterministic id-sorted
    pub fn counts(&self) -> IndexCounts;
}
```

---

## E4 · Integration path

### E4.1 Target architecture

```mermaid
flowchart LR
    subgraph Authoritative[Rust shell]
        P[Project: uploads, media_assets, folders] --> R[Reducer]
        R --> S[Store]
        S -->|changed slices| IDX[MetadataIndex]
        SQ[SavedQuery / SmartBin definitions] --> R
        IDX --> Q[Query evaluator]
        Q --> VIEW[Materialized bin rows]
    end
    subgraph IPC
        VIEW -->|octavius_query_smart_bin| TS[Editor UI]
        R -->|octavius://project-changed| TS
        TS -->|ADD_SAVED_QUERY / UPDATE| R
    end
    PB[Power bin files] --> APPDATA[(APPDATA/Octavius/power-bins)]
```

### E4.2 Phased path

1. **Phase A (model only):** add `MediaMetadataV1` projection + pure query evaluator in TS and Rust, with parity tests over a fixture project. No UI, no persistence.
2. **Phase B (persist definitions):** add `SavedQuery`/`SmartBin` types and commands; reducer + TS mirror; smart bins render in the panel next to folders; query editor (field picker + text).
3. **Phase C (index):** incremental `MetadataIndex` fed from `changed_slices` (`changed_slices.rs` already maps store changes, draft 03 §1); query evaluation behind one IPC command with a bounded result.
4. **Phase D (power bins):** APPDATA file store + resolution + "add to project" through the import path.
5. **Phase E (metadata growth):** tags/ratings commands, then people/scene metadata only if a model exists.

### E4.3 Why not just extend the panel filter

The panel filter sees only `uploads` and only `fileName` (`project-panel-menu-model.ts:14-17`). It cannot see probe fields, folders, hashes, or missing state, and it dies on reload (`project-panel.tsx:768-769`). Extending it would create a second, weaker query dialect next to the Rust reducer that owns project state (`dispatch.rs:32-69`).

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Ready: project load / rebuild
    Ready --> Updating: ADD_UPLOAD / ADD_MEDIA_ASSET / MOVE_FILE_TO_FOLDER / tags
    Updating --> Ready: incremental upsert (bounded)
    Ready --> Querying: user opens a smart bin
    Querying --> Ready: result materialized
    Ready --> Rebuilding: schema change / corrupt index / explicit refresh
    Rebuilding --> Ready: full rebuild from project
    Ready --> Degraded: probe failure (row kept, fields unknown)
    Degraded --> Ready: relink / re-probe
```

- **Boot:** project hydrate (`project.rs:304-339` in draft 03) → index rebuild from the in-memory project (no disk index in v1) → bins materialize on demand.
- **Import:** probe → asset row → reducer → changed slices → index upsert.
- **Metadata refresh:** explicit re-probe command (PROPOSED `octavius_reprobe_media_asset`) updates the asset row through `UPDATE_MEDIA_ASSET`-style command; the index follows. Today only missing-media probing exists (`media-reconciliation.ts:487-506`).
- **Missing media:** probe error marks `missing=true`; the row stays in every bin whose query does not exclude it; relink clears it (`relinkUploadMedia`).
- **Saved-query edit:** reducer updates the definition; dependent bins re-materialize lazily.
- **Cross-project:** on project switch the index is rebuilt from the new project; power-bin entries persist independently.

---

## E6 · Concurrency and performance

Existing constraints (verified):

- `AppState.store: Mutex<Store>` is the single project owner (`state/core.rs:54`); `store` and `playback` are never held together (`state/core.rs:54-60`).
- `octavius_dispatch` holds the store lock for the whole reduction (`commands/dispatch.rs:183-204`).
- Project-changed events are emitted after the lock is released (`models.rs:217-229`).
- The frontend has ~100+ store subscribers and suppresses playhead churn (`store.ts:295-319`).

Design rules for the index:

1. **Never hold the store lock while querying.** Take a cheap snapshot (or maintain the index incrementally inside the reducer where the cost is O(1) per changed row), then evaluate outside.
2. **Incremental by default:** `changed_slices` already reports which slices changed; asset/folder/query slices trigger upserts instead of a rebuild.
3. **Deterministic order:** results sorted by a stable key (name, then id) so the UI cannot flicker.
4. **Budgets (acceptance, PROPOSED):** 10,000 assets: incremental upsert ≤ 1 ms; full rebuild ≤ 150 ms on the reference machine; a 5-node query ≤ 16 ms; index memory ≤ 2 KB per asset.
5. **No new thread unless measured:** a worker is justified only if the rebuild budget is exceeded; the query itself should stay synchronous and bounded.
6. **No unbounded results over IPC:** cap at 2,000 rows or paginate.

---

## E7 · Failure handling

| Failure | Behaviour | Evidence basis |
|---|---|---|
| Probe fails at import | Import reports failure; no invented metadata | `media_ops.rs:14-16` |
| Probe fails later (file moved) | Row retained, `missing=true`, bin membership unchanged unless the query excludes missing | `media-reconciliation.ts:487-506` |
| Saved query JSON invalid / future version | Drop that bin from the view with a user notice; keep the raw JSON untouched in the project | Same "preserve future values" principle as `StorageMode::Unknown` (`model.rs:899-910`) |
| Query too deep / too long | Typed rejection before evaluation; editor shows the limit | New validation (PROPOSED) |
| Index out of sync | Detect by project revision stamp; rebuild silently, log a diagnostic | Revision fence exists (`dispatch_fenced.rs:22-34`) |
| Duplicate asset ids across `uploads` and `mediaAssets` | Deterministic precedence (canonical `mediaAssets` first) or a merge rule; never double-list | The two collections share native ids per draft 01 §2.10 |
| Power bin entry unresolved | Shown as unresolved; no silent substitution | Mirrors relink's explicit-pick rule (`media-reconciliation.ts:456-460,508-513`) |
| Corrupt power-bin file | Skip the file, keep the others, report once | Bounded failure, no project mutation |

No failure may mutate project state as a side effect of a *query*. Queries are read-only.

---

## E8 · Measurable tests and acceptance

1. **Model round-trip:** a project with saved queries, smart bins, tags and power-bin refs encodes and decodes through `octavius-format` with byte-stable fields; an old project (no fields) loads and saves unchanged except for omitted defaults. (`octavius-format` tests)
2. **Reducer parity:** for each new command, TS and Rust reducers produce deep-equal projects on the same fixture sequence (pattern: `octavius-app/tests/parity_replay.rs`, `bridge_wire_contract.rs`).
3. **Query semantics matrix:** one table-driven test per operator × field × `None` value; explicitly asserts numeric predicates on `None` are false.
4. **Deterministic ordering:** same input set in shuffled order returns identical sorted output.
5. **Index equivalence:** `query(rebuild(p))` equals `query(incremental(p from p0))` after a random command sequence (property test, 500 commands).
6. **Missing media:** removing a file marks it missing and it appears in `Missing = true`, disappears from `Missing = false`, and reappears after relink.
7. **Folder/bin independence:** moving a file out of a folder does not change a smart bin that does not reference folders; moving it into a folder satisfies `Folder Eq`.
8. **Power bin:** an entry resolves across a project rename and a file move by hash; an entry without a hash is marked unresolved rather than matched by name alone.
9. **Performance:** the budgets in E6 measured by a benchmark test (not run in this inspection).
10. **Persistence:** smart bin survives app restart through both `localStorage` (`acs_project_v1`) and the project file.
11. **No fabrication:** a failed probe yields `probe_ok=false` and no numeric fields; a bin query on `DurationMs` does not match it.
12. **UI acceptance:** create/edit/delete a smart bin; the panel shows it beside folders; a file can be in both; reload restores it; a missing file shows the offline badge.

---

## Unresolved decisions

1. **Identity source:** is a smart bin over `uploads` (what the panel shows) or `mediaAssets` (canonical) or their union? They share native ids but are separate arrays, and `MoveFileToFolder` touches only `uploads`. Decision needed before any index code.
2. **Index location:** Rust (authoritative, usable by export/AI) vs TS (simpler, matches today's panel). This blueprint proposes Rust for the index and TS for the editor UI, but that is a cost/benefit call.
3. **Persisted index vs rebuild:** rebuild-from-project is simple and always correct; a disk index is faster on huge projects and adds a cache-correctness surface. v1 should rebuild.
4. **Power-bin byte ownership:** references only (proposed) vs copying media into a global store. References follow the "never grant external access silently" rule.
5. **Query surface:** structured field predicates only, or also free text with operators (`type:audio duration>60`)? The AST supports both; the UI decides.
6. **Tag taxonomy:** free-form tags vs a controlled vocabulary; who owns the canonical list.
7. **Undo semantics:** should adding/removing a saved query be undoable like folder creation (`reduce.rs:819-822`)? Consistency suggests yes; it pollutes the undo stack for a view-only change.
8. **`mediaAssets` map-vs-array inconsistency** (E1.1): fix the two consumers or change the type? Out of scope here, but it will bite any id-keyed index.
9. **Refresh trigger:** should the index re-probe stale files automatically (mtime > recorded) or only on demand? Automatic probing can stall on network paths.
10. **Cross-project collision:** two projects may contain the same `content_hash` under different ids; power bins must key on hash, not id.
