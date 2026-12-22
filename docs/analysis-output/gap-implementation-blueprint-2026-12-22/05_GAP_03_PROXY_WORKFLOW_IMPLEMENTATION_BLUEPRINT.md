# 05 · GAP-03 PROXY WORKFLOW IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell), inspected 2026-12-22.
- **Mode:** read-only repo inspection. No builds, no tests, no source modification.
- **Target hardware for budgets:** 8 GB RAM, GTX 1650-class GPU, Windows
  (baseline `i5-10300H/GTX 1650`, `analysis-output/forensic-2026-12-21/BENCHMARK_BASELINE.json`).
- **Companion inputs:** drafts 04 and 07, `GAP_ANALYSIS_CODE_LEVEL.md` GAP-03.
  Every anchor below was re-opened in source; where a draft anchor was stale it is corrected here.
- **Correction to the input gap analysis:** it names `active_proxy_path`. No symbol with that
  name exists. The real method is `AssetRegistry::effective_playback_path`
  (`rust/engine/crates/octavius-media/src/registry.rs:206`). The conclusion (zero production
  callers) is unchanged and re-verified.

## Evidence legend

| Label | Meaning |
|---|---|
| **VERIFIED** | Read directly in source at the cited `path:line`. |
| **PARTIALLY VERIFIED** | Some anchors read; the rest of the area only sampled. |
| **INFERRED** | Conclusion reasoned from verified facts; not itself in source. |
| **NOT FOUND** | Absent from a stated search boundary; the boundary is recorded. |
| **NOT TESTED** | No runtime/build executed; behaviour unproven. |
| **BLOCKED** | Cannot be settled on this host (no runtime, no benchmark). |

Everything proposed in E2–E8 is **PROPOSED** and **NOT TESTED**. No performance number is measured.

---

## E1 · EXISTING IMPLEMENTATION MAP

### E1.1 The proxy data model that exists (VERIFIED, unwired)

`rust/engine/crates/octavius-media/src/registry.rs`:

```rust
// registry.rs:64-71
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyBinding {
    pub original_id: AssetId,
    pub proxy_path: String,
    pub width: u32,
    pub height: u32,
    pub active: bool,
}
```

```rust
// registry.rs:85-89 - the registry itself is NOT serializable
#[derive(Debug, Default)]
pub struct AssetRegistry {
    assets: HashMap<String, AssetRecord>,
    proxies: HashMap<String, ProxyBinding>,
}
```

```rust
// registry.rs:188-213
pub fn attach_proxy(&mut self, binding: ProxyBinding) -> Result<(), RelinkError> {
    if !self.assets.contains_key(&binding.original_id.0) {
        return Err(RelinkError::AssetNotFound(binding.original_id.0));
    }
    self.proxies.insert(binding.original_id.0.clone(), binding);
    Ok(())
}
pub fn set_proxy_active(&mut self, id: &AssetId, active: bool) -> Result<(), RelinkError> {
    let proxy = self.proxies.get_mut(&id.0)
        .ok_or_else(|| RelinkError::AssetNotFound(id.0.clone()))?;
    proxy.active = active;
    Ok(())
}
/// Returns the proxy path when an active proxy is attached, else the original path.
pub fn effective_playback_path(&self, id: &AssetId) -> Option<&str> {
    if let Some(proxy) = self.proxies.get(&id.0) {
        if proxy.active {
            return Some(proxy.proxy_path.as_str());
        }
    }
    self.assets.get(&id.0).map(|r| r.path.as_str())
}
```

Consumers: **none outside the crate's own test** (`registry.rs:290,334-347`).
Search method: case-insensitive `proxy` over all `*.rs` in `rust/` (109 raw hits), then each hit
classified; `attach_proxy`, `set_proxy_active`, `effective_playback_path` appear only at the
definitions and the unit test. In `apps/desktop/src-tauri/src` (15 hits) and
`apps/editor-ui/src` (9 hits) every `proxy` hit is an unrelated word ("download proxy",
"AI proxy", "dispatch-to-callback proxy", a debug-log category) — **no proxy management UI or
command exists** (VERIFIED).

`AssetRegistry` is not persisted: it has no `Serialize`/`Deserialize` derive
(`registry.rs:85`), and its only production export is a re-export
(`octavius-media/src/lib.rs:25`). The project is what persists, and the project model has no
proxy field:

```rust
// rust/engine/crates/octavius-core/src/model.rs:1067-1115 (abridged, field lines exact)
pub struct MediaAsset {
    pub id: String,            // :1068
    ...
    pub asset_ref: Option<String>,    // :1084
    pub decode_strategy: Option<String>, // :1086
    pub native_path: Option<String>,  // :1088
    ...
    pub storage_mode: Option<StorageMode>, // :1099
    pub content_hash: Option<String>,     // :1105
    pub size_bytes: Option<u64>,           // :1110
    pub source_review: Option<SourceReview>, // :1114
}
```

VCS confirms the absence from the other side:
`octavius-vcs/src/adapter/media.rs:12-18` ("proxies (no proxy field exists)"),
`octavius-vcs/src/schema/media_schema.rs:22-23`.

### E1.2 `decode_strategy` exists but selects nothing (VERIFIED)

`MediaAsset.decode_strategy` (`model.rs:1086`) is persisted, VCS-validated against
`browser|native|transcode|unsupported` (`adapter/media.rs:193-195`) and merged
(`merge/media.rs:69`), but a repo-wide search for readers finds only those
validation/merge/serialization sites and tests. No decoder-selection code reads it.
This is the natural existing field for "proxy vs original" policy, and it is currently inert.

### E1.3 Import and persistence (VERIFIED)

- Import builds a `MediaAsset` and dispatches `AddMediaAsset` through the reducer:
  `octavius-app/src/media_ops.rs:396-435`; the reducer arm is
  `octavius-core/src/reducer/reduce.rs:844`; the command is
  `octavius-core/src/commands.rs:457`.
- The imported record carries `native_path` (the stored copy or the linked external file),
  `asset_ref`, `storage_mode`, `content_hash` (`media_ops.rs:417-429`).
- Clip creation writes only `details.src` (and metadata) from the drop intent:
  `octavius-app/src/timeline_ops/drop.rs:298-315`, `:346-361`.
- Project-scoped asset resolution reads the project's `MediaAsset.native_path` and never
  substitutes another project's file (`apps/desktop/src-tauri/src/media_providers/resolution.rs:208-332`,
  asset-record path at `:259-282`).
- Export staging is content-addressed by SHA-256 (`rust/export/crates/runtime/src/assets.rs:52-88`).

### E1.4 Decode selection today (VERIFIED)

**Preview (program monitor, source monitor, stills, bake):**

```
preview_pipeline/snapshot.rs:452   media.snapshot_with_deadline(&project, deadline)
media_providers/cache.rs:210      snapshot_with_deadline
media_providers/slots.rs:98-112   allocate_provider_slots(project)   // keyed on details.src + clip id
media_providers/cache.rs:274      resolve_slot_source(project, slot, assets_dir)
media_providers/resolution.rs:433-471  -> resolve_clip_asset_in_project (:208-332)
media_providers/cache.rs:367-400  path = resolved path (or typed refusal)
media_providers/slots.rs:141-157  open_provider_with_timeout(path, ...)
media_providers/slots.rs:133-137  GStreamerVideoProvider::open_blocking_with_timeout
```

- `provider_key` is `ner_evaluation::provider_key_for(src, clip_id)`; the renderer looks up by
  that key and falls back to bare `src` (`media_providers.rs:23-25`, `provider_map.rs:5-10`).
- Cursor reuse compares the slot token and, only for "base-dependent" sources, the assets dir
  (`cache.rs:285-301`). **The resolved file path is not part of the KEEP decision** for
  absolute sources. If a proxy selection changed the path while `details.src` stayed the same,
  the old cursor would keep serving the old file. Any proxy design must close this.
- GStreamer is the only video decoder in the preview path
  (`media_providers/slots.rs:125-137`, `:151-155`). FFmpeg is used for probing, thumbnails,
  audio extraction and preview-cache encoding, not for program-monitor video.

**Export:**

```
runtime/src/pipeline.rs:647       build_provider_map(&mut asset_store, &project)
runtime/src/provider_map.rs:129-168  per cursor slot: asset_store.open_provider(&slot.src)
decoder/src/asset_store.rs:238-300   resolve_path(src) -> StreamingVideoProvider / ImageProvider
decoder/src/asset_store.rs:120-134   nativePath first, then src forms
runtime/src/pipeline.rs:688-712     missing in-range media fails the job
```

Neither path consults any proxy binding. **Conclusion (VERIFIED): proxies are stored only in an
in-memory, unpersisted registry API; they are never generated, never selected by playback and
never respected by export. There is no proxy workflow at all, only a dormant data model.**

### E1.4b Preview-cache ("bake") identity and proxy state (VERIFIED)

- Segment key: schema version + renderer build id + codec profile + canonical chunk projection
  + profile hash (`octavius-preview-cache/src/key.rs:81-111`), schema v3 (`key.rs:38`).
- The chunk projection hashes each clip's `details.src` as `source_path` and an
  `AssetFingerprint { import_sha256, size_bytes, mtime_unix_ms }`
  (`deps.rs:60-94`, `:483-524`, `:648-656`).
- The fingerprint index is built from `details.src` only; non-`runtime://sha256:` sources are
  not fingerprinted (`apps/desktop/src-tauri/src/preview_render/isolate.rs:60-104`; test
  `:208-212`).
- Consequence (INFERRED from verified code): flipping proxy state would not change the bake
  key, so a baked segment produced while the proxy was active could be served after the flip
  (or the reverse). Any proxy integration must add proxy identity to the projection and bump
  the schema.

### E1.5 Blob registry, leases and GC (VERIFIED, unwired)

`octavius-media/src/blob_registry.rs` already contains the exact primitives a proxy store needs:

- `DerivationType::{Original, ExtractedAudio, Proxy, CleanedAudio}` (`:21-27`) and
  `MediaAssetEntry { asset_id, blob_id, ..., source_asset_id, derivation_type }` (`:37-45`).
- Three-level registry with reference-counted GC (`:55-124`).
- `LeasedBlobStore` with RAII leases (`:290-315`, `:383-396`), durable reclaim markers,
  startup reconciliation and quarantine/repair (`:318-543`); GC skips leased blobs
  (`:416-463`).

Consumers: **none**. Repo-wide search for `LeasedBlobStore|ThreeLevelMediaRegistry|DerivationType`
in `*.rs` returns only the definitions, the module re-exports and the crate's own tests
(`octavius-media/src/lib.rs:21-24`). The module is the right foundation, but nothing uses it today.

### E1.5b Transcode infrastructure that can be reused (VERIFIED)

- The preview-cache codec already encodes all-intra H.264 MP4 with `-fps_mode passthrough`
  and even dimensions: `PreviewCodecPolicy::ProxyH264 { crf }`
  (`octavius-preview-cache/src/codec.rs:42-62`, `:97-101`, argv `:108-193`). It is named
  "proxy" but it encodes *composited timeline segments*, not source proxies.
- FFmpeg binaries are bundled and their identity is cached
  (`apps/desktop/src-tauri/src/app.rs:569-579`; draft 04 §2.2).
- The heavy media slot serialises import/blob work (`commands/media.rs:648-656`,
  `media_slot_metrics.rs:33-38`), and audio extraction has its own lane
  (`commands/media.rs:1018-1036`). There is **no** transcode/proxy job type: `SlotOp` has
  exactly `Import, BlobFinish, Thumbnail, AudioExtract` (`media_slot_metrics.rs:33-38`), and
  `transcode` appears only as a `decode_strategy` string in VCS validation
  (`octavius-vcs/src/adapter/media.rs:194-195`) (VERIFIED).

### E1.6 Relink and missing-media behaviour (VERIFIED)

- Rust: `AssetRegistry::detect_offline` (`registry.rs:136-145`) and `relink_from_directory`
  (`:149-186`) exist with no production caller (only `:328-331` test).
- The actual user-facing relink lives in TypeScript:
  `apps/editor-ui/src/features/editor/bridge/media-reconciliation.ts:450-641`
  (`relinkUploadMedia`, called from `panels/project-panel.tsx` import at `:44`). It rewrites
  the upload/clip source, not a proxy.
- Missing media is otherwise reported through typed `AssetResolutionError`s
  (`resolution.rs:29-112`) and per-source failure backoff (`cache.rs:38-59`).

### E1.7 Capability classification (the honest starting point)

| Capability | State | Evidence |
|---|---|---|
| Proxy binding data type | Implemented, unpersisted | `registry.rs:64-71`, `:85-89` |
| Attach/toggle/effective-path API | Implemented, unwired | `registry.rs:188-213` |
| Proxy generation (per source) | **NOT FOUND** | No transcode job; `SlotOp` has no proxy variant (`media_slot_metrics.rs:33-38`) |
| Proxy selected by preview decode | **NOT FOUND** | `cache.rs:274-400` resolves originals only |
| Proxy selected by export | **NOT FOUND** | `provider_map.rs:129-168`, `asset_store.rs:238-300` |
| Proxy UI / commands | **NOT FOUND** | Shell/UI `proxy` hits all unrelated (search boundary above) |
| Proxy persistence / VCS | **NOT FOUND** | `model.rs:1067-1115`; `adapter/media.rs:12-18` |
| Blob lease + GC for derived media | Implemented, unwired | `blob_registry.rs:318-543` |
| Relink (original media) | Implemented in TS UI; Rust registry unused | `media-reconciliation.ts:514-641`; `registry.rs:149-186` |
| Preview bake identity aware of source choice | **NOT FOUND** | `deps.rs:483-524`, `:648-656`; `isolate.rs:71-104` |

---

## E2 · CHANGE INVENTORY

Actions are **PROPOSED**; nothing in this table exists yet. "Why" names the verified fact it responds to.

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `octavius-core/src/model.rs` | `MediaAsset.proxy: Option<MediaProxy>` + `ProxyStatus` | MODIFY | Only project state persists; `AssetRegistry` does not (`registry.rs:85`) | E3.1 |
| `octavius-core/src/commands.rs` | `AttachProxy`, `DetachProxy`, `SetProxyActive` command variants | EXTEND | Proxy state must be undoable and go through the reducer (`commands.rs:457`) | E3.2 |
| `octavius-core/src/reducer/reduce.rs` | Reducer arms for the three commands | EXTEND | Same reducer as `AddMediaAsset` (`reduce.rs:844`) | Commands |
| `octavius-core/src/command_registry.rs` | TS/Rust command-name mapping | EXTEND | Every command is registered (`:280-281`, `:403-404`) | Commands |
| `octavius-media/src/registry.rs` | Replace `proxy_path: String` with a validated reference; expose `select_playback_source` | MODIFY | Dormant API is the right shape but path-only and unvalidated (`:64-71`, `:205-213`) | E3.1 |
| `octavius-media/src/proxy.rs` (new) | `ProxyProfile`, `ProxyMediaRef`, identity hash, validation | CREATE | One owner for proxy identity/format | E3.1 |
| `octavius-media/src/blob_registry.rs` | Use `DerivationType::Proxy` + `LeasedBlobStore` for proxy blobs | CONNECT | Primitives already exist and are unused (`:21-27`, `:318-543`) | Proxy store |
| `apps/desktop/src-tauri/src/media_providers/resolution.rs` | `select_playback_source` in `resolve_slot_source`/`resolve_clip_asset_in_project` | MODIFY | This is the single decode-selection point (`:208-332`, `:433-471`) | E3.3 |
| `apps/desktop/src-tauri/src/media_providers/cache.rs` | Record resolved path per cursor; KEEP requires path equality | MODIFY | Cursor reuse ignores the resolved path today (`:285-301`) | E3.3 |
| `apps/desktop/src-tauri/src/media_providers/slots.rs` | Optional proxy-aware opener seam | MODIFY | GStreamer-only open lives here (`:141-157`) | Resolution |
| `apps/desktop/src-tauri/src/commands/media.rs` | Proxy generate/cancel/status/relink/delete commands; `SlotOp::Proxy` lane | EXTEND | Import/media slot is here (`:648-656`) | E3.4 |
| `apps/desktop/src-tauri/src/media_slot_metrics.rs` | `SlotOp::Proxy` | EXTEND | Slot op enum is closed (`:33-38`) | Commands |
| `apps/desktop/src-tauri/src/proxy/` (new) | Job queue, single-flight, cancel tokens, encode+validate+commit, progress events | CREATE | Mirrors export queue discipline; no proxy job exists | E3.4 |
| `apps/desktop/src-tauri/src/app.rs` | Register commands, own `ProxyJobs`, GC at startup | MODIFY | Command registration is here | Commands |
| `octavius-app/src/media_ops.rs` | Attach/detach helpers used by commands | EXTEND | Import path owns `MediaAsset` construction (`:396-435`) | Model |
| `octavius-preview-cache/src/deps.rs` | Add proxy identity to `ClipProjection` and canonical write | MODIFY | Bake identity hashes only `details.src` (`:648-656`) | E3.5 |
| `octavius-preview-cache/src/key.rs` | Bump `PREVIEW_CACHE_SCHEMA_VERSION` 3 → 4 | MODIFY | Projection meaning changes (`:38`) | deps.rs |
| `apps/desktop/src-tauri/src/preview_render/isolate.rs` | Feed proxy identity/fingerprint into the projection | MODIFY | Fingerprint index is built here (`:60-104`) | deps.rs |
| `octavius-vcs/src/adapter/media.rs` + `schema/media_schema.rs` + `merge/media.rs` | Own `MediaAsset.proxy` field | MODIFY | Adapter explicitly says no proxy field (`media.rs:12-18`) | Model |
| `apps/editor-ui/src/features/editor/bridge/...` + project panel | Proxy status/toggle/generate UI | CREATE | No proxy UI exists | Commands |
| `rust/export/crates/runtime/src/pipeline.rs` | Assert export never opens a registered proxy blob | MODIFY | Export must stay original-only | E3.6 |
| `rust/export/crates/runtime/src/provider_map.rs` | Export a test seam that records the opened path | MODIFY | `open_provider(&slot.src)` is the only selection (`:139`) | Export test |

---

## E3 · PROPOSED CONTRACTS

All items below are **PROPOSED** and do not exist. Names are suggestions; the invariants are the contract.

### E3.1 Proxy identity and relationship (Rust, PROPOSED)

```rust
// PROPOSED - does not exist. octavius-media/src/proxy.rs
pub const PROXY_SCHEMA_VERSION: u32 = 1;

/// A proxy is a DERIVED asset of exactly one original. It never replaces it.
pub struct ProxyMediaRef {
    /// Stable id of the derived asset in the three-level registry.
    pub proxy_asset_id: String,
    /// Content hash of the proxy bytes (blob identity, GC handle).
    pub blob_hash: String,
    /// Absolute path of the proxy file, always inside the project proxy dir.
    pub path: String,
    pub width: u32,
    pub height: u32,
    /// Hash of the profile that produced these bytes.
    pub profile_id: String,
    pub generator_version: u32,
    /// Original identity the proxy was made from (content hash when managed).
    pub source_content_hash: Option<String>,
    /// Per-asset activation. The global switch is separate (E3.3).
    pub active: bool,
    pub status: ProxyStatus,
}

pub enum ProxyStatus {
    Ready,
    /// File gone or hash mismatch; playback falls back to the original.
    Missing { checked_at_ms: u64 },
    /// Original changed since generation.
    Stale { reason: String },
    Failed { reason: String },
}

/// Resolution is content-based, never path-based:
/// proxy_id = sha256("proxy:v1", original_identity, profile_hash, generator_version)
pub fn proxy_identity(
    original_identity: &OriginalIdentity,
    profile: &ProxyProfile,
) -> String;

pub struct ProxyProfile {
    pub id: &'static str,          // e.g. "h264-mp4-aac-none-720p-crf20"
    pub codec: ProxyCodec,        // H264
    pub container: &'static str,   // "mp4"
    pub pixel_format: &'static str, // "yuv420p"
    pub max_long_edge: u32,       // 1280
    pub crf: u8,                 // 20
    pub gop: u32,                // 1 (all-intra, seek-exact) for v1
    pub audio: ProxyAudio,        // None (audio stays on the original path)
    pub generator_version: u32,
}
```

Relationship invariant: `MediaAsset.proxy: Option<ProxyMediaRef>` plus the original
`MediaAsset.native_path` are both retained; the proxy is addressed by `proxy_asset_id` and
`blob_hash`, and `source_asset_id` in `MediaAssetEntry` records the original
(`blob_registry.rs:37-45`).

### E3.2 Project state and commands (Rust, PROPOSED)

```rust
// PROPOSED - model.rs
pub struct MediaAsset {
    // ... existing fields unchanged ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxyMediaRef>,
}

// PROPOSED - commands.rs
pub enum EditorCommand {
    // ...
    AttachProxy { asset_id: String, proxy: ProxyMediaRef },
    DetachProxy { asset_id: String },
    SetProxyActive { asset_id: String, active: bool },
}
```

Reducer rules (PROPOSED): `AttachProxy` requires the asset to exist and the proxy to be
`Ready`; `SetProxyActive` is a no-op error when no proxy is attached; `DetachProxy` keeps the
blob registered until GC. All three are undoable like `AddMediaAsset` (`reduce.rs:844`).

### E3.3 Decode selection (Rust, PROPOSED)

```rust
// PROPOSED - octavius-media/src/proxy.rs
pub enum ProxyMode { Off, Auto, ForceOriginal }

pub enum PlaybackSource {
    Original { path: PathBuf },
    Proxy { path: PathBuf, proxy_asset_id: String, blob_hash: String },
}

/// Pure, table-testable. Healthy proxy + active + global Auto => Proxy.
/// Missing/stale/failed proxy => Original with a status event; NEVER an error frame.
pub fn select_playback_source(
    asset: Option<&MediaAsset>,
    original: &Path,
    mode: ProxyMode,
) -> PlaybackSource;
```

Integration rule: `resolve_slot_source` (`resolution.rs:433-471`) returns the original path
exactly as today, then the proxy selector may replace it with the proxy path. The provider key
(`provider_key_for(src, clip_id)`) stays based on `details.src`, so renderer lookups and the
frame identity do not change; only the bytes behind the cursor do. Security rule: a proxy path
is accepted **only** from the project's `MediaAsset.proxy` record (validated to the project proxy
directory), never from `details.src` or `details.nativePath`, which are UI-writable.

### E3.4 Generation job (Rust, PROPOSED)

```rust
// PROPOSED - apps/desktop/src-tauri/src/proxy/jobs.rs
pub struct ProxyJob {
    pub id: String,
    pub asset_id: String,
    pub cancel: Arc<AtomicBool>,
    pub state: ProxyJobState, // Queued | Running { percent } | Done | Cancelled | Failed { reason }
}

pub struct ProxyJobs {
    queue: VecDeque<ProxyJob>,
    running: Option<ProxyJob>,
}
```

Commands (PROPOSED): `octavius_proxy_generate { assetId, profileId? }`,
`octavius_proxy_cancel { jobId }`, `octavius_proxy_set_active { assetId, active }`,
`octavius_proxy_set_mode { mode }`, `octavius_proxy_status { assetId? }`,
`octavius_proxy_relink { assetId, path }`, `octavius_proxy_delete { assetId }`.
Events (PROPOSED): `octavius://proxy-progress`, `octavius://proxy-done`.

Generation pipeline (PROPOSED): resolve original through the project-scoped resolver →
acquire the proxy lane (`SlotOp::Proxy`) → FFmpeg encode to a job-unique temp file in the
project proxy dir → ffprobe validate (codec, dimensions, duration within one frame, frame
count) → hash the bytes → `LeasedBlobStore::register_blob_generation` (`blob_registry.rs:342-363`)
→ `add_reference` (`:365-373`) → dispatch `AttachProxy`. Cancel kills the child and removes the
temp; no state is written.

### E3.5 Cache identity (Rust, PROPOSED)

```rust
// PROPOSED - octavius-preview-cache/src/deps.rs
pub struct ProxyIdentity {
    pub active: bool,
    pub proxy_blob_hash: Option<String>,
    pub profile_id: Option<String>,
}
// ClipProjection gains `pub proxy: ProxyIdentity`,
// written in ChunkProjection::write_canonical after source_path/fingerprint.
```

`PREVIEW_CACHE_SCHEMA_VERSION` becomes 4 (`key.rs:38`). A proxy flip, a proxy regeneration or a
proxy missing→ready transition changes the dependency hash, so the bake cannot serve frames
composited from a different source than the one playback would use. The same identity must be
part of the live frame-cache/composition identity if that identity is derived from
`details.src` alone (see E3.3 path-equality rule).

### E3.6 Export-original policy (Rust, PROPOSED)

Invariant: **a proxy must never silently become the export source.**

- Export continues to resolve `details.src` / `details.nativePath` only
  (`asset_store.rs:120-134`, `:238-300`).
- Add a defensive check in `run_export_job`: for every snapshot clip, if its resolved path is a
  registered proxy path/hash for the active project, fail the job with a typed
  `ExportError::Asset` naming the asset. This turns a future wiring mistake into a loud failure.
- `PD-08` (unresolved): whether an explicit "export using proxy" option is ever offered. Default
  proposed: always original.

### E3.7 TypeScript mirror (PROPOSED)

```ts
// PROPOSED - does not exist
export type ProxyStatus = "none" | "generating" | "ready" | "missing" | "stale" | "failed";
export interface MediaProxyInfo {
  proxyAssetId: string;
  width: number;
  height: number;
  active: boolean;
  status: ProxyStatus;
  profileId: string;
}
export interface MediaAsset {
  // ... existing fields ...
  proxy?: MediaProxyInfo;
}
export type ProxyMode = "off" | "auto" | "forceOriginal";
```

The TS model must mirror the Rust serde shape (`#[serde(rename_all = "camelCase")]`) exactly,
as the existing `MediaAsset` does (`model.rs:1065-1066`).

---

## E4 · EXACT INTEGRATION PATH

### E4.1 Generate

1. UI → `octavius_proxy_generate { assetId }` (PROPOSED command).
2. `AppState.store.lock()` → read `MediaAsset` → resolve original through
   `resolve_clip_asset_in_project` (`resolution.rs:208-332`) → release lock.
3. Enqueue `ProxyJob`; worker takes the proxy lane (`SlotOp::Proxy`) and runs FFmpeg to a temp
   file; progress parsed from FFmpeg output; cancel flag checked at each progress chunk.
4. Validate with ffprobe; hash; register blob + reference (`blob_registry.rs:342-373`).
5. Lock store once → dispatch `AttachProxy` → reducer (`reduce.rs`, new arm) → unlock.
6. Emit `proxy-done`; the next preview snapshot sees the new binding.

### E4.2 Playback

1. `preview_pipeline/snapshot.rs:452` → `MediaProviderCache::snapshot_with_deadline` (`cache.rs:210`).
2. `allocate_provider_slots` (`slots.rs:98-112`) unchanged (identity stays `details.src` + clip id).
3. `resolve_slot_source` (`resolution.rs:433-471`) → original path (unchanged).
4. **NEW** `select_playback_source(asset, original, mode)` → proxy path when eligible.
5. Cursor KEEP decision (`cache.rs:285-301`) extended: compare the resolved path recorded at open
   time (`token_source: HashMap<String, PathBuf>`) with the selected path; a mismatch retires
   the cursor exactly like a wrong-project base does today (`cache.rs:320-332`).
6. `open_provider_with_timeout` (`slots.rs:141-157`) opens the selected file; GStreamer decodes
   it like any source (the proxy is a normal MP4).
7. Renderer lookup by `provider_key` is unchanged (`provider_map.rs:5-10`).

### E4.3 Source monitor / stills / bake

All share `MediaProviderCache` (source monitor: `source_monitor.rs:5-8`; stills:
`state/still_acquisition_provider.rs:155-236`; bake: `isolate.rs:146-160`). They inherit the
selection automatically. The bake key additionally changes through E3.5.

### E4.4 Export

`pipeline.rs:647` → `provider_map.rs:129-168` → `asset_store.rs:238-300`. No proxy code runs.
The defensive check (E3.6) runs before the frame loop; the regression test asserts the opened
path equals `native_path`.

### E4.5 Relink

- Original relink (existing TS): `media-reconciliation.ts:514-641` rewrites source paths.
  After it, `MediaAsset.proxy.status` is re-evaluated (original identity changed → `Stale`).
- Proxy relink (PROPOSED): `octavius_proxy_relink` verifies the candidate against
  `blob_hash` (SHA-256), then updates `path` through an undoable command; a mismatch is a
  typed refusal, never an attach.

---

## E4.6 · MERMAID DIAGRAM

```mermaid
flowchart TD
  subgraph Project state (persisted, VCS-owned)
    MA[MediaAsset<br/>native_path + content_hash]
    PX[MediaAsset.proxy<br/>PROPOSED ProxyMediaRef]
    CMD[EditorCommand<br/>AttachProxy / SetProxyActive]
    MA --- CMD --> PX
  end
  subgraph Preview decode
    SNAP[snapshot_with_deadline<br/>cache.rs:210]
    SLOT[allocate_provider_slots<br/>slots.rs:98]
    RES[resolve_slot_source<br/>resolution.rs:433]
    SEL{select_playback_source<br/>PROPOSED}
    CACHE[MediaProviderCache<br/>cursor reuse: path equality]
    GST[GStreamerVideoProvider<br/>slots.rs:133]
    RING[PreviewRing / renderer<br/>provider_key unchanged]
    SNAP --> SLOT --> RES --> SEL
    SEL -- active + healthy --> PROXY[proxy path]
    SEL -- missing/stale/off --> ORIG[original path]
    PROXY --> CACHE
    ORIG --> CACHE
    CACHE --> GST --> RING
  end
  subgraph Export (never proxy)
    EXP[pipeline.rs:647]
    PM[build_provider_map<br/>provider_map.rs:129]
    AS[AssetStore.open_provider<br/>asset_store.rs:238]
    GUARD{proxy path?<br/>PROPOSED defensive check}
    EXP --> PM --> AS --> GUARD
    GUARD -- yes --> FAIL[typed export failure]
    GUARD -- no --> ENC[encoder / muxer]
  end
  subgraph Proxy job
    GEN[octavius_proxy_generate]
    FF[FFmpeg encode temp]
    VAL[ffprobe validate + hash]
    BLOB[LeasedBlobStore<br/>register + reference]
    GEN --> FF --> VAL --> BLOB --> CMD
  end
  PX -. identity .-> SEL
  PX -. proxy identity .-> BAKEKEY[Preview bake key<br/>deps.rs + schema v4]
```

---

## E5 · STATE / DATA LIFECYCLE

| State | Owner | Transition | Persistence |
|---|---|---|---|
| `None` | `MediaAsset.proxy = None` | attach → `Ready` | project JSON |
| `Generating` | `ProxyJobs` (runtime only) | done → attach; cancel/fail → `None` or previous ref | none (job) |
| `Ready` | `ProxyMediaRef.status` | active toggle; original change → `Stale`; file missing → `Missing` | project JSON |
| `Stale` | status | regenerate → `Ready` (new blob) | project JSON |
| `Missing` | status | relink → `Ready`; delete → `None` | project JSON |
| `Failed` | status (last reason) | regenerate | project JSON |

Invariants (PROPOSED):
1. A proxy always names exactly one original (`source_asset_id`), and the original is never
   deleted while a proxy references it.
2. `active` never changes the export path.
3. A missing proxy is a fallback to the original, never a black frame or an error frame.
4. A blob is deleted only when it has zero references **and** zero leases
   (`blob_registry.rs:416-463`); an open provider holds a lease.
5. Project deletion removes references; startup `reconcile_startup` (`blob_registry.rs:465-524`)
   resolves crash states before any proxy is served.
6. Proxy identity is content-based; renaming/moving a proxy invalidates `path` but not identity,
   so relink can repair it.

Disk lifecycle: proxies live under the project proxy directory (PROPOSED), bounded by an LRU
cap (PROPOSED 50 GiB, configurable). Regeneration with a new profile orphans the old blob,
which becomes GC-eligible. On project close, unreferenced blobs are collected with markers.

---

## E6 · CONCURRENCY / PERFORMANCE (8 GB RAM, GTX 1650 baseline)

- **One generation at a time** by default (PROPOSED): the media slot already serialises heavy
  work (`commands/media.rs:648-656`), and a second concurrent encode would compete with
  playback decode on a 4-core/8-thread i5 and 8 GB RAM.
- **Streaming by construction:** the encoder reads the original file and writes the proxy file;
  Rust never buffers whole frames beyond FFmpeg's pipe. Memory overhead is one child process +
  the existing import slot, comparable to audio extraction (`commands/media.rs:1000-1286`).
- **Playback win (INFERRED, NOT TESTED):** a 720p all-intra H.264 proxy decodes far less data
  than 4K originals; the decoder budget is bounded by source resolution (draft 04 §4). No
  number is claimed here. The GTX 1650 exposes d3d11 hardware decode through GStreamer when
  available (`gstreamer_provider.rs:1068-1070`, `:1227-1251` per draft 04).
- **No extra copies in the hot path:** selection returns a path before the provider opens; the
  renderer's `provider_key` and frame identity are unchanged, so no ring/IPC change is needed.
- **Cancellation latency:** checked at each FFmpeg progress chunk and at frame boundaries;
  child killed on cancel (same discipline as export cancellation, draft 07 §4.2).
- **RSS bound for the preview cache is untouched** (10 GiB artifact store is disk, not RAM,
  `octavius-preview-cache/src/store.rs:71-81` per draft 04).

---

## E7 · FAILURE HANDLING (NO PARTIALLY MUTATED STATE)

| Failure | Detection | Result |
|---|---|---|
| Original missing/unreadable | existing `AssetResolutionError` (`resolution.rs:29-112`) | Proxy is not attempted; existing missing-media behaviour; no state change |
| FFmpeg encode fails | child exit status + stderr tail | Job `Failed { reason }`; temp deleted; binding unchanged |
| Cancel | cancel flag | Child killed; temp deleted; job `Cancelled`; binding unchanged |
| ffprobe validation fails (dims/codec/duration) | validation step | `Failed`; temp deleted; nothing registered |
| Proxy file deleted after attach | `select_playback_source` existence check | Fall back to original; status `Missing` (reported, not silently served) |
| Proxy hash mismatch on relink | SHA-256 compare | Typed refusal; old binding kept |
| Original changed in place | content hash/size+mtime check (same idea as `deps.rs:60-94`) | Status `Stale`; still fall back to original, never mix |
| Blob GC races an open provider | lease held (`blob_registry.rs:383-396`) | GC skips; startup reconciliation repairs crash states (`:465-524`) |
| Crash mid-generation | marker/temp scan at startup | Temp removed; no binding written; no partial attach |
| Crash mid-attach | project persistence is atomic at the project level (existing persistence path) | Old or new project state, never a half-written asset |

The commit point is the single reducer dispatch `AttachProxy`; everything before it is
reversible filesystem work, everything after it is project state. There is no multi-step
mutation of project state.

---

## E8 · MEASURABLE TESTS AND ACCEPTANCE CRITERIA

Static test inventory below is PROPOSED; none of it exists yet.

### Unit
1. `select_playback_source` table: (active, exists, mode) → proxy/original, and
   missing/stale/failed always → original.
2. `proxy_identity` is stable across path/mtime changes and changes when profile, generator
   version or original content hash changes.
3. Reducer: attach/toggle/detach are undoable and reject a proxy for an unknown asset.
4. Project JSON round-trip with `proxy` present and absent (serde default compatibility, like
   `MediaAsset` tests `model.rs:1699-1782`).
5. `ProxyProfile` dimensions: never upscale, even dimensions for yuv420p (same rule as
   `codec.rs:97-101`).

### Integration (Rust, injectable opener)
6. Build a project with an asset + attached proxy; `snapshot_with_deadline` with an injected
   opener records the opened path = proxy path when active, original path when inactive.
7. Flip active on the same `MediaProviderCache`: the cursor is rebuilt (path-equality rule) and
   the newly opened path is the new selection. This test must fail before the path-equality fix.
8. Bake key: `expected_segment_key` differs between proxy-active and proxy-inactive projections,
   and is equal for two identical states.
9. Export: with an active proxy in the project, `build_provider_map` opens `native_path` (or the
   runtime content hash of the original), never the proxy path; the defensive guard trips when a
   proxy path is deliberately injected.
10. GC: acquire a provider lease, run `collect_garbage_with_markers`, assert `skipped_leased == 1`
    and the file survives; drop the lease, run again, assert reclamation
    (extends `blob_registry.rs:182-244`).
11. Cancel: start a job against a slow/large fixture, cancel, assert no temp file, no binding,
    job state `Cancelled`.

### End-to-end (opt-in, requires FFmpeg; marked NOT TESTED here)
12. Import a real clip → generate a proxy → activate → program monitor opens the proxy
    (verified by the provider path in diagnostics, not by pixels) → export → ffprobe of the
    output reports the ORIGINAL's resolution (proxy must not leak into export).
13. Kill the proxy file while playing: playback continues from the original and the status
    reads `Missing`.
14. Move the original, relink through the existing TS flow, regenerate: proxy becomes `Stale`
    then `Ready` under a new identity.

### Acceptance criteria
- Zero export frames decoded from a proxy unless an explicit PD-08 option exists.
- Every proxy selection is observable in a diagnostic line (asset id, proxy id, path name).
- No black frame on any proxy failure; the original is always the fallback.
- Bake cache never mixes proxy and original pixels for the same key.
- Generation is cancellable within one FFmpeg progress interval and leaves no temp files.

---

## UNRESOLVED DECISIONS

| ID | Question | Options | Proposed default |
|---|---|---|---|
| PD-08 | May export ever use a proxy? | Always original · explicit "export proxy" option | Always original |
| PX-01 | Where do proxy files live? | Project dir (portable, VCS-ignored) · app cache (evictable) | Project `proxies/` dir, excluded from VCS |
| PX-02 | Proxy codec/profile v1 | All-intra H.264 CRF 20 · long-GOP H.264 · ProRes Proxy · DNxHR LB | All-intra H.264, 720p, CRF 20 |
| PX-03 | Activation scope | Per-asset only · global toggle only · both | Both (per-asset `active`, global `ProxyMode`) |
| PX-04 | Proxy audio | None · AAC stereo copy | None (audio uses the original path) |
| PX-05 | Is `MediaAsset.proxy` VCS-merged state? | Yes (project truth) · No (local cache) | Yes, metadata only; proxy binaries are not versioned |
| PX-06 | Regeneration policy | Manual only · auto when original changes | Manual, with a `Stale` badge |
| PX-07 | Disk budget | 50 GiB LRU · unlimited · per-project quota | 50 GiB LRU |
| PX-08 | Does the source monitor use the proxy? | Yes (shared cache) · No (full quality review) | Yes, with an explicit "Review original" override |
| PX-09 | Proxy path security | Project proxy dir only · any path recorded in asset | Project proxy dir only, validated by canonical containment |
| PX-10 | What generates the proxy? | Dedicated FFmpeg argv · `ner_muxer` profiles · preview-cache codec | Dedicated FFmpeg argv modelled on `codec.rs:108-193` |

---

*End of blueprint 05. Repository source was not modified; this document and blueprint 06 are the only writes.*
