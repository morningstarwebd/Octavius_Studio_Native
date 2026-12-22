# GAP-10 · Delivery and DCP Implementation Blueprint

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Date:** 2026-12-22
- **Mode:** read-only inspection. No build, no test run, no source modification. The only writes are this document.
- **Evidence drafts read first:** `analysis-output/competitive-intelligence/drafts/07-export-runtime.md`, `08-vcs-connector-tools.md`, `03-app-dispatch-persistence.md`, `GAP_ANALYSIS_CODE_LEVEL.md`.
- **Verification rule:** every repository anchor below was re-read in source in this session before being cited.
- **Classification vocabulary:** `VERIFIED` · `PARTIALLY VERIFIED` · `INFERRED` · `NOT FOUND` · `NOT TESTED` · `BLOCKED`. External DCP standards knowledge is labelled **EXTERNAL STANDARD KNOWLEDGE** because no DCP implementation exists in this repository to verify against.

## 0. Verdict

| Question | Answer | Classification |
|---|---|---|
| Does a file-based export engine exist? | Yes: submit → frozen project → FIFO claim → render → FFmpeg mux → ffprobe/decode validation → backup-swap promotion. | `VERIFIED` |
| Is there a render queue? | A **basic in-memory FIFO** exists (`ExportManager`), single-flight. The GAP analysis says "a render queue is absent"; that is too strong. What is absent is persistence, retry, delivery and DCP. | `PARTIALLY VERIFIED` (correcting the draft) |
| Is there a delivery/upload pipeline? | No. Delivery presets are advertised names with no implementation; upload hits in source are media ingest or browser upload policy, not delivery. | `NOT FOUND` |
| Is there DCP authoring? | No. `\bdcp\b` = 0 hits in `rust/`, `apps/editor-ui/src/`, `apps/desktop/src-tauri/src/`, `connector/`. | `NOT FOUND` |
| Can the current export produce DCP-usable essence? | Partially: FFmpeg can encode JPEG 2000 into MXF, but the settings are generic (yuv422p, `intra_frame: false`) and nothing constrains them to DCI/SMPTE DCP. | `PARTIALLY VERIFIED` |
| Is there an MXF writer that could be extended? | Yes, `craft-media`'s `MxfWriter` writes OP1a/OP-Atom for VC-3, ProRes, AVC, CinemaDNG and PCM — **not** JPEG 2000 picture essence. | `VERIFIED` |

---

## E1 · Existing implementation map (exact-line excerpts)

### E1.1 Job state and queue

```rust
// rust/engine/crates/octavius-app/src/export_manager.rs:17-28
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExportStatus {
    #[default]
    Idle,
    Queued,
    Running,
    Done,
    Failed,
    /// User asked to stop. Distinct from `Failed` so the queue panel can show
    /// "cancelled" instead of an error the user should investigate.
    Cancelled,
}
```

```rust
// rust/engine/crates/octavius-app/src/export_manager.rs:114-121
    pub fn start_next(&mut self) -> Option<String> {
        // Single-flight: never run two renders at once. They would fight over
        // CPU/GPU and both get slower, and the frozen pipeline has no shared
        // scheduler to arbitrate. Making this structural (not a shell-side
        // check) means even two worker threads can't run exports in parallel.
        if self.has_running() {
            return None;
        }
```

The queue is process memory only:
```rust
// apps/desktop/src-tauri/src/commands/export.rs:581-590
/// The export queue: engine-owned job state + shell-owned render params, under
/// one lock so they can never drift apart.
#[derive(Debug, Default)]
pub struct ExportQueue {
    pub manager: ExportManager,
    pub requests: HashMap<String, ExportRequest>,
    /// Live pipeline cancellation tokens, so cancel works even when the job
    /// is stuck between progress callbacks (e.g. in the audio mix).
    pub cancel_tokens: HashMap<String, tokio_util::sync::CancellationToken>,
}
```
`ExportQueue` is held in `AppState.export: Mutex<ExportQueue>` (`state/core.rs:114-117`). There is no serialization to disk anywhere in this path.

### E1.2 Submission, freeze, worker

```rust
// apps/desktop/src-tauri/src/commands/export.rs:1106-1120
    // Submit under one lock, and learn whether a worker is already draining.
    let job_id = {
        let mut q = state.export.lock();
        let id = q.manager.submit_range(&name, range_in_ms, range_out_ms);
        q.manager.set_output(&id, &output_path);
        q.requests.insert(id.clone(), request);
        id
    };
    let needs_worker = !state.export.lock().manager.has_running();

    // One worker at a time drains the FIFO (ExportManager::start_next is
    // single-flight, so even a stray second worker can't run two renders).
    if needs_worker {
        spawn_export_worker(app);
    }
```

The render input is frozen at submission, not re-read at claim:
```rust
// export.rs:592-607 (doc + body)
/// Freeze the project revision a queued export will render (EA-01).
...
pub(crate) fn freeze_submission_project(
    state: &AppState,
    project_override: Option<octavius_core::model::Project>,
) -> octavius_core::model::Project {
    match project_override {
        Some(project) => project,
        None => state.store.lock().project.clone(),
    }
}
```

### E1.3 Cancellation and watchdog

```rust
// apps/desktop/src-tauri/src/commands/export.rs:1338-1350
pub(crate) fn octavius_export_cancel(state: State<'_, AppState>, job_id: String) -> bool {
    let (accepted, token) = {
        let mut q = state.export.lock();
        let accepted = q.manager.request_cancel(&job_id);
        (accepted, q.cancel_tokens.get(&job_id).cloned())
    };
    // Cancel the pipeline directly: a job stuck in the audio mix or mux wait
    // produces no progress callback, so flag-only cancellation never reached it.
    if let Some(token) = token {
        token.cancel();
    }
    accepted
}
```

```rust
// apps/desktop/src-tauri/src/commands/export_watchdog.rs:28-33
/// Silence before a heartbeat is emitted.
pub const HEARTBEAT_AFTER: Duration = Duration::from_secs(60);
/// Silence before the job is declared stalled and failed.
pub const STALL_LIMIT: Duration = Duration::from_secs(15 * 60);
/// Watchdog polling interval.
const POLL: Duration = Duration::from_secs(5);
```
The watchdog fails the job and emits exactly one terminal event via `done_emitted.swap` (`export_watchdog.rs:93-121`; worker side `export.rs:1314-1322`).

### E1.4 Output location, validation and promotion

```rust
// export.rs:5-18 (abridged)
/// Resolves the ONLY location an export worker may write to.
///
/// The caller's path is deliberately ignored: the final destination is chosen
/// by the user in `octavius_export_save`'s native dialog and copied afterwards.
pub(crate) fn export_work_output(caller_output_path: &str, job_id: &str) -> std::path::PathBuf {
    let ext = std::path::Path::new(caller_output_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let container = ner_runtime::native_config::ContainerKind::from_str_lossy(ext);
    ner_runtime::NativeDirs::standard().output_for_container(job_id, container)
}
```

The work-root extension table covers only six kinds:
```rust
// rust/export/crates/runtime/src/native_config.rs:44-52
    pub fn output_for_container(&self, job_id: &str, container: ContainerKind) -> PathBuf {
        match container {
            ContainerKind::Mp4 => self.work_root.join(format!("{job_id}.mp4")),
            ContainerKind::Mov => self.work_root.join(format!("{job_id}.mov")),
            ContainerKind::Webm => self.work_root.join(format!("{job_id}.webm")),
            ContainerKind::Mkv => self.work_root.join(format!("{job_id}.mkv")),
            ContainerKind::PngSequence => self.work_root.join(format!("{job_id}-%06d.png")),
            ContainerKind::JpgSequence => self.work_root.join(format!("{job_id}-%06d.jpg")),
        }
    }
```
`ContainerKind` has exactly those six variants (`native_config.rs:56-65`); `from_str_lossy` falls back to `Mp4` for everything else (`:67-78`). So an MXF/JPEG 2000 export is staged under a `.mp4` name today. This is the D6 defect recorded in draft 07, re-verified here.

Post-mux validation is real and strict:
```rust
// rust/export/crates/runtime/src/validate.rs:129-142 (abridged)
    // A missing/zero container duration is never acceptable: it is exactly
    // how a truncated or still-being-written file looks. One frame of slack
    // covers container timebase rounding without hiding a short export.
    let dur_ms = probe.duration_ms.ok_or_else(|| {
        fail("ffprobe reported no finite, positive output duration".to_string())
    })?;
    ...
    if (dur_ms - exp.total_ms).abs() > duration_tolerance {
```
```rust
// validate.rs:143-153
    // The strongest truncation guard: a file can have a plausible container
    // duration while missing most of its frames.
    if let Some(frames) = probe.frame_count {
        let allowed = exp.expected_frames.max(1);
        let drift = (frames as i64 - allowed as i64).abs();
        if drift > 1 {
            return Err(fail(format!(
                "output has {frames} frames, expected {allowed} (drift {drift})"
            )));
        }
    }
```

Promotion preserves the previous good file:
```rust
// validate.rs:356-360
/// Promote a validated temp file to its final destination using a backup swap.
/// A previous output is renamed aside (not deleted) before the temp file is
/// moved in, so a failure at any step leaves the previous good file either
/// untouched or restored. The previous output is only ever deleted after the
/// new file is durably in place.
```
Pipeline call sites: `pipeline.rs:744-749` (job-unique temp), `:998-1004` (size sanity), `:1010` (validation), `:1027` (promotion).

### E1.5 The encoder is FFmpeg; JPEG 2000 is already a wire codec

```rust
// rust/export/crates/muxer/src/profiles.rs:227-231
        VideoCodec::Jpeg2000 => T {
            pixel_format: "yuv422p",
            alpha: false,
            intra_frame: false,
            keeps_alpha: false,
        },
```
```rust
// profiles.rs:371-374
    (
        VideoCodec::Jpeg2000,
        &[Container::Mxf, Container::Mov, Container::Mkv],
    ),
```
```rust
// profiles.rs:537
        VideoCodec::Jpeg2000 => &["mjpeg2000", "jpeg2000"],
```
MXF audio is PCM only:
```rust
// profiles.rs:650-654
        // MXF takes PCM ONLY. This was AAC here until a real encode refused
        // it: ffmpeg's MXF muxer routes the audio through a `pcm_rechunk`
        // bitstream filter that accepts PCM sample formats and nothing else.
        // XF-AVC and XDCAM are PCM/A-law/mu-law formats; AAC is not one of them.
        Container::Mxf => &[A::Pcm, A::None],
```

### E1.6 MXF writing capability in the engine

```rust
// rust/engine/crates/craft-media/src/mxf/mod.rs:16-17
//! [`MxfWriter`] ([`mod@write`]) writes OP1a and OP-Atom files (VC-3, ProRes, AVC byte stream, PCM)
//! with index tables and start timecode, streaming to any `Write + Seek` sink.
```
```rust
// rust/engine/crates/craft-media/src/mxf/write.rs:106-120 (abridged)
/// Picture essence coding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureCoding {
    /// SMPTE VC-3 (DNxHD / DNxHR) with its compression id (e.g. 1272 = DNxHR HQ).
    Vc3 { cid: u32 },
    /// Apple ProRes; ...
    ProRes { profile: u8 },
    /// H.264 / AVC Annex B byte stream; ...
    Avc { profile_idc: u8, intra: bool },
    /// CinemaDNG ...
    CinemaDng { linear_raw: bool },
}
```
No `Jpeg2000` variant exists in the writer. The demuxer *does* recognise JPEG 2000 (`mxf/essence.rs:26`, `:117`, `:140`) and declares the JPEG 2000 subdescriptor (`mxf/meta.rs:52`), so read support exists without write support.

### E1.7 Credentials, presets, UI

```rust
// apps/desktop/src-tauri/src/ai/credentials.rs:1-10 (abridged)
//! Central credential vault for the Rust AI Gateway.
...
//! 3. ... goes to the OS credential store (Windows Credential Manager, DPAPI
//!    protected) via the `keyring` crate ...
```
Delivery presets are names only:
```rust
// rust/export/crates/muxer/src/capabilities.rs:228-236
        presets: vec![
            "custom".into(),
            "youtube".into(),
            "instagram".into(),
            "tiktok".into(),
            "vimeo".into(),
            "broadcast".into(),
            "archive".into(),
        ],
```
A grep of `rust/` for these preset names finds this list only in the export path (`capabilities.rs:230-235`); the other matches are unrelated font categories. No code maps a preset name to settings. The queue panel is a real UI over `octavius_export_status` (`apps/editor-ui/src/features/editor/export-workspace/queue-panel.tsx:36-100`; client calls at `export-client.ts:178-184`).

### E1.8 Retry and recovery

- Grep of `rust/export/crates/runtime/src` for `retry|reconnect|resume`: **0 matches** (2026-12-22). `NOT FOUND`.
- `export.rs` has no retry either; its only "watch" hits are the watchdog wiring (`:748-756`, `:1235-1248`, `:1314-1322`).
- A queued job is lost when the process exits because the queue is in-memory (`export.rs:583-590`, `state/core.rs:117`). `INFERRED` from those two facts; not exercised.

### E1.9 DCP absence evidence

- **Method:** ripgrep for `\bdcp\b` (case-insensitive where applicable) over `rust/`, `apps/editor-ui/src/`, `apps/desktop/src-tauri/src/`, `connector/`, `tools/`.
- **Result:** 0 matches in the four source areas; 2 matches in `tools/analyze_repo.py:163,177` which describe competitor capabilities, not an implementation. `NOT FOUND`.
- **Directories inspected:** the four source areas above plus `tools/`. No `CPL`, `PKL`, `ASSETMAP` writer exists; `craft-xml` is a generic XML reader/writer (`rust/engine/crates/craft-xml/src/{read,write,tree,value}.rs`) with `quick-xml 0.41` (`craft-xml/Cargo.toml:10`).

---

## E2 · Change inventory

All entries are **PROPOSED** future work. Nothing below was changed in this pass.

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/engine/crates/octavius-app/src/export_manager.rs` | FIFO job state | **EXTEND**: add `Delivery` stage fields, attempt count, last error class, idempotency key, persisted record id | Queue exists but is non-persistent and render-only (`export_manager.rs:17-38`, `:114-129`) | Serialization types |
| `apps/desktop/src-tauri/src/commands/export.rs` | Tauri export commands and worker | **EXTEND**: load/save queue journal; recover `Running` jobs on boot; enqueue delivery after validation; expose retry/cancel per job | `ExportQueue` is memory-only (`export.rs:581-590`) | Queue journal module |
| `apps/desktop/src-tauri/src/commands/export_watchdog.rs` | Stall watchdog | **EXTEND**: per-stage deadlines (render vs upload), keep exactly-once terminal event | Today one 15-minute silence limit for all stages (`export_watchdog.rs:29-33`) | Stage events |
| `rust/export/crates/delivery/src/lib.rs` | Delivery domain | **CREATE** | No delivery code exists (`NOT FOUND`) | `ner_protocol`, `serde` |
| `.../delivery/src/presets.rs` | Preset → concrete settings mapping | **CREATE** | Preset names are advertised but unmapped (`capabilities.rs:228-236`) | Codec rulebook (`profiles.rs`) |
| `.../delivery/src/job.rs` | Durable job record and state machine | **CREATE** | No persistent queue | `serde` |
| `.../delivery/src/retry.rs` | Error classification, backoff, idempotency | **CREATE** | No retry anywhere in the export runtime (grep 0) | `job.rs` |
| `.../delivery/src/adapters/mod.rs` | `UploadAdapter` trait | **CREATE** | No upload adapters | `job.rs` |
| `.../delivery/src/adapters/local_folder.rs` | Watch/copy folder delivery | **CREATE** | No watch folders | `adapters/mod.rs` |
| `.../delivery/src/adapters/s3.rs`, `sftp.rs`, `http.rs` | Authenticated delivery targets | **CREATE** | No authenticated delivery | Credentials |
| `.../delivery/src/verify.rs` | Remote checksum/size verification | **CREATE** | Existing validation is local only (`validate.rs:77-178`) | Adapter read-back |
| `rust/export/crates/dcp/src/lib.rs` | DCP package orchestration | **CREATE** | `\bdcp\b` = 0 hits | `dcp-xml`, `muxer`, `craft-media` |
| `.../dcp/src/xml.rs` | CPL/PKL/ASSETMAP/VOLINDEX generation | **CREATE** | No DCP XML exists; `craft-xml` can write XML (`craft-xml/src/write.rs`) | `craft-xml` |
| `.../dcp/src/validate.rs` | Structural + essence validation | **CREATE** | Existing ffprobe validation does not know DCP constraints (`validate.rs:77-178`) | `dcp-xml`, MXF probe |
| `rust/export/crates/muxer/src/profiles.rs` | Codec rulebook | **EXTEND**: DCP-specific JPEG 2000 parameters; correct `intra_frame` for JPEG 2000 | Current entry is generic yuv422p/non-intra (`profiles.rs:227-231`) | DCP spec decisions |
| `rust/engine/crates/craft-media/src/mxf/write.rs` | MXF writer | **EXTEND** (or add a DCP-specific writer): JPEG 2000 picture coding + DCP essence container labels | Writer lacks JPEG 2000 (`write.rs:106-120`) | DCP validation |
| `apps/desktop/src-tauri/src/ai/credentials.rs` | OS credential vault | **ADAPT**: add delivery credential namespace (never return secrets to JS) | Vault exists for AI only (`ai/credentials.rs:1-18`) | `keyring` |
| `apps/editor-ui/src/features/editor/delivery/*` | Delivery UI: presets, queue, retry, destination picker | **CREATE** | No delivery UI | IPC |
| `apps/desktop/src-tauri/src/app.rs` | Command registration | **EXTEND**: register delivery commands | New IPC surface | `commands/delivery.rs` |

---

## E3 · Proposed contracts (PROPOSED — none exists today)

### E3.1 Delivery job record

```text
PROPOSED

DeliveryJob {
  job_id: uuid
  project_id: string
  artifact_path: string          // validated local output
  artifact_sha256: string
  artifact_bytes: u64
  preset_id: string
  target: DeliveryTarget       // platform / folder / server / dcp
  state: DeliveryState
  attempts: u32
  max_attempts: u32
  next_attempt_at_ms: Option<u64>
  last_error: Option<DeliveryError>
  created_at_ms: u64
  updated_at_ms: u64
  idempotency_key: string       // job_id + artifact_sha256
}

DeliveryState =
  Queued | Rendering | Validating | Packaging | Uploading | Verifying |
  Delivered | Failed | Cancelled | Blocked
```

Invariants:
1. A job in a terminal state is immutable except for explicit `retry`, which creates a new attempt record.
2. `artifact_sha256` is computed after post-mux validation and recorded before any upload.
3. `idempotency_key` is stable across retries; the remote side keys on it.
4. The journal is written with `octavius_format::atomic_write` (the same primitive the project save path uses, `persistence_ops.rs:80`).

### E3.2 Upload adapter

```rust
// PROPOSED (does not exist)
pub trait UploadAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn validate_target(&self, target: &DeliveryTarget) -> Result<(), DeliveryError>;
    fn begin(&self, job: &DeliveryJob) -> Result<UploadSession, DeliveryError>;
    fn upload_chunk(&self, session: &mut UploadSession, offset: u64, bytes: &[u8]) -> Result<(), DeliveryError>;
    fn finalize(&self, session: UploadSession) -> Result<RemoteArtifact, DeliveryError>;
    fn abort(&self, session: UploadSession) -> Result<(), DeliveryError>;
    fn verify(&self, remote: &RemoteArtifact, expected: &ArtifactDigest) -> Result<(), DeliveryError>;
}
```

### E3.3 DCP package contract

The DCP package is a directory named `<content_title>_<FSK>_<date>` containing:

| File | Role | Required content |
|---|---|---|
| `ASSETMAP.xml` | Maps asset UUIDs to file paths | `Id`, `AssetList` with `Path` + `Id`, `PackingList` flag |
| `VOLINDEX.xml` | Volume index | Volume number and asset map reference |
| `PKL.xml` | Packing list | `Id`, `AnnotationText`, `IssueDate`, `Issuer`, `Creator`, `AssetList` with `ChunkListEntry` (`Path`, `Id`, `OriginalFileName`, `Hash`, `Size`) |
| `CPL.xml` | Composition playlist | `Id`, `AnnotationText`, `IssueDate`, `Issuer`, `Creator`, `ContentTitleText`, `ContentKind`, `ReelList` with `MainPicture`/`MainSound` referencing MXF track files, `Duration` in edit units, `EditRate`, hashes |
| `<uuid>_F_<...>.mxf` | Picture essence | JPEG 2000 codestream in MXF |
| `<uuid>_A_<...>.mxf` | Sound essence | 24-bit linear PCM 48 kHz in MXF |

**EXTERNAL STANDARD KNOWLEDGE** (not verified in this repository; no DCP code exists):
- SMPTE DCP (ST 429-2) and Interop DCP are different variants and are not interchangeable; pick one.
- Picture: JPEG 2000, frame rates and resolutions constrained per profile (2K/4K), XYZ 12-bit, DCI bitrate cap (250 Mbit/s for 2K picture).
- Audio: 24-bit PCM, 48 kHz, channel assignment (5.1 or 7.1) must match the CPL.
- CPL/PKL/ASSETMAP are XML with mandatory IDs, hashes (SHA-1 historically for PKL/CPL) and durations in edit units.
- Optional encryption (KDM) is a separate key-management domain and a separate product decision.
- Frame count and edit rate must align exactly between CPL, PKL and both MXF files.

`INFERRED` from the repository: FFmpeg's generic `mxf` muxer (used by the current JPEG 2000 path, `profiles.rs:371-374`) is not by itself a DCP MXF writer. It writes a generic MXF, and DCP requires specific essence container labels, index tables and JPEG 2000 codestream constraints. `craft-media`'s writer has correct MXF structure experience but no JPEG 2000 coding (`write.rs:106-120`). Either path needs DCP-specific validation.

---

## E4 · Integration path

### E4.1 Target architecture

```mermaid
flowchart LR
  UI[Export / Delivery UI] -->|submit| Q[(Persistent queue journal<br/>atomic JSON)]
  Q --> W[Worker pool]
  W -->|render| P[ner-runtime pipeline]
  P --> M[FFmpeg muxer<br/>jpeg2000 / mxf / prores ...]
  M --> V[Post-mux validation<br/>ffprobe + decode]
  V -->|valid| A[Validated artifact<br/>sha256]
  A --> D{Delivery kind}
  D -->|platform| U[Upload adapter<br/>S3 / SFTP / HTTP / YouTube]
  D -->|watch folder| F[Atomic folder copy]
  D -->|cinema| C[DCP packager<br/>MXF + CPL + PKL + ASSETMAP]
  C --> CV[DCP validator]
  CV -->|valid| CD[(DCP package dir)]
  U --> R[Remote verification]
  R --> DONE[Delivered]
  F --> DONE
  CD --> DONE
  Q -.->|restart| REC[Recovery: Running → Interrupted → retry or fail]
  REC -.-> Q
```

### E4.2 Phased path

| Phase | Deliverable | Exit criterion | Depends on |
|---|---|---|---|
| D0 | Persistent queue journal + restart recovery + per-job retry/cancel | Kill the app mid-queue; on restart every job is `Queued`, `Interrupted` or `Failed` with no lost record and no duplicate render of a completed artifact | E3.1 |
| D1 | Preset mapping + local/watch-folder delivery + HTTP webhook | A preset renders the documented settings; a delivered file appears in the watch folder atomically (temp name then rename) | D0 |
| D2 | Authenticated adapters (S3/SFTP/HTTP) using the keyring vault | Credential never crosses IPC; upload verified by remote checksum; 401 is non-retryable and 5xx retries with backoff | D1 |
| D3 | DCP essence: JPEG 2000 picture MXF + PCM audio MXF with DCP constraints | One-second test composition produces MXF files whose essence is recognized and whose CPL/PKL hashes match | D2 |
| D4 | DCP XML packaging + full validation | Package validates structurally and against an external validator if available; negative fixtures rejected | D3 |
| D5 | Platform adapters (OAuth-based) | One platform end-to-end with resumable upload and metadata | D2 |
| D6 | Hardening: disk-space preflight, long-form, concurrency, audit | Long-form soak passes; disk headroom check prevents partial writes | D5 |

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
  [*] --> Queued
  Queued --> Rendering: worker claims (single-flight per render class)
  Rendering --> Validating: mux complete
  Validating --> Failed: post-mux validation failed
  Validating --> Packaging: valid artifact
  Packaging --> Uploading: package built and validated
  Packaging --> Failed: DCP validation failed
  Uploading --> Verifying: upload finalized
  Uploading --> RetryWait: retryable transport error
  Verifying --> Delivered: checksum confirmed
  Verifying --> RetryWait: retryable mismatch
  RetryWait --> Queued: backoff elapsed and attempts remain
  RetryWait --> Failed: attempts exhausted
  Queued --> Cancelled: user cancel
  Rendering --> Cancelled: cooperative cancel
  Uploading --> Cancelled: cancel at chunk boundary
  Failed --> Queued: user retry
  Delivered --> [*]
  Failed --> [*]
  Cancelled --> [*]
```

Recovery on startup (PROPOSED): a job recorded as `Rendering`/`Uploading` is moved to `Interrupted`. If the validated artifact exists and matches its recorded hash, the job resumes at delivery; otherwise it is re-queued for render. A job is never silently dropped.

---

## E6 · Concurrency and performance

| Concern | Today (verified) | Proposed design |
|---|---|---|
| Render parallelism | Structurally single-flight (`export_manager.rs:114-129`) | Keep single-flight render: renderer and FFmpeg already compete for CPU/GPU. Add a separate upload worker class so I/O overlaps with the next render. |
| Queue durability | In-memory only (`export.rs:581-590`) | Append-only journal + periodic compaction, atomic writes; fsync at state transitions only, not per frame. |
| Progress | Every 10 frames and stage boundaries (draft 07, `pipeline.rs:786`), Tauri events (`export.rs:783-794`) | Add delivery progress at chunk boundaries; keep 0-1 clamp (`export_manager.rs:141-151`). |
| Cancellation | Token checked every frame (`pipeline.rs:783-785`) and at stage boundaries; queued jobs cancel immediately (`export_manager.rs:156-174`) | Same token at upload chunk boundaries; `abort` the remote session on cancel. |
| Watchdog | One 15-minute silence limit (`export_watchdog.rs:29-33`) | Per-stage deadlines: render heartbeat vs upload heartbeat. |
| Memory | Desktop container export is streaming (draft 07 §4.5); sequence export buffers all frames | Delivery must stream from the validated file, never re-buffer frames. |
| Disk | Artifacts in `%TEMP%/native-export`; no quota | Preflight free-space check before render/package. DCP is large: at a 250 Mbit/s picture cap, one minute is ≈1.9 GB before audio and XML; a two-hour feature is hundreds of GB. `INFERRED` arithmetic from the bitrate cap (external standard), not measured. |
| Throughput | No benchmark in scope (draft 07 §4.6 `UNMEASURED`) | Add render/upload throughput and DCP package time to the benchmark harness. |

---

## E7 · Failure handling (no partially mutated state)

| Failure | Required behaviour | Existing basis |
|---|---|---|
| Render/mux failure | Temp file removed; previous final output preserved | `validate.rs:69-72`, `:81-87`; `muxer` drop cleanup |
| Validation failure | Temp removed; previous output untouched; job `Failed` | `validate.rs:77-178` |
| App crash while a job is queued/running | Journal replay marks it `Interrupted`; completed artifact is revalidated by hash before reuse | New; journal pattern from `transaction/manager.rs` |
| Upload interrupted | Remote staging key/partial object; no final key until checksum verified; resume or restart by idempotency key | New |
| Remote checksum mismatch | Retry (bounded) then `Failed`; final artifact never marked delivered | New |
| Auth failure (401/403) | Non-retryable `Failed` with actionable message; credentials untouched | New |
| Cancel during upload | `abort` remote session, delete staging object, job `Cancelled` | New |
| DCP packaging failure | Build in a staging directory; validate every file/hash; publish by directory rename only after full validation; delete staging | Same backup-swap principle as `validate.rs:361-395` |
| Disk full | Preflight refusal or clean failure; never a truncated MXF/CPL | New |
| Duplicate submission | Idempotency key dedupes; second submit returns the existing job | Receipt pattern in `dispatch_fenced.rs:111-153` |

Invariant: **a delivered artifact or DCP package is either complete and verified or absent.** No partial MXF, no CPL referencing a missing asset, no uploaded file without a verified checksum.

---

## E8 · Measurable tests and acceptance

| # | Test | Type | Acceptance |
|---|---|---|---|
| T1 | Submit 5 exports, kill the process mid-queue, restart | Integration | Exactly 5 jobs recovered; no job rendered twice; completed artifact hashes unchanged |
| T2 | Cancel queued, rendering and uploading jobs | Integration | Each reaches `Cancelled`; temp/staging files removed; no `export-done` duplicate (`done_emitted` invariant) |
| T3 | Transient 500 then success | Unit | Retries with backoff; final `Delivered`; attempt count recorded |
| T4 | 401 from adapter | Unit | No retry; `Failed` with auth message |
| T5 | Remote checksum mismatch | Integration | Retried bounded times, then `Failed`; final key absent |
| T6 | Watch-folder delivery | Integration | Destination never contains a partial file: only the complete file appears, via rename |
| T7 | Restart during upload | Integration | Resume from staging key or restart cleanly; no orphan final object |
| T8 | DCP structural test with a 1-second composition | Integration | CPL/PKL/ASSETMAP parse; all UUID references resolve; every PKL hash and size matches; CPL duration equals MXF frame count; picture and sound MXF essence recognized |
| T9 | Negative DCP fixtures: truncated MXF, wrong hash, missing asset, bad edit rate | Unit | Each is rejected with a named error; no package published |
| T10 | JPEG 2000 essence constraints | Integration | Picture is JPEG 2000, correct resolution and frame rate; bitrate under the configured cap |
| T11 | Audio channel mapping | Integration | 5.1 channel count and order match the CPL assignment |
| T12 | Long-form disk preflight | Perf | Insufficient space refused before render; adequate space completes |
| T13 | Queue journal corruption | Unit | Fails closed (jobs not silently lost); user is told |
| T14 | Concurrent render + upload | Perf | Upload of job N overlaps render of N+1 without exceeding configured bandwidth; render duration unchanged beyond budget |

`NOT TESTED` today: no delivery or DCP test exists; all are acceptance criteria for future work.

---

## Unresolved decisions

| # | Decision | Options | Blocks |
|---|---|---|---|
| U1 | DCP variant | SMPTE DCP (ST 429-2) / Interop DCP | E3.3, D4 |
| U2 | DCP resolution and rate | 2K or 4K; 24/25/30/48/60 fps profiles | D3 |
| U3 | Encryption | Unencrypted / encrypted with KDM workflow | D4 |
| U4 | DCP audio configuration | 5.1 / 7.1 / mono; channel assignment | D3 |
| U5 | Subtitle/closed-caption support in DCP | None / timed text | D4 |
| U6 | Delivery targets for v1 | Watch folder + generic HTTP/S3 first, or a specific platform first? | D1/D5 |
| U7 | Platform auth model | OAuth (user consent) / API keys / resumable upload protocols per platform | D5 |
| U8 | Queue persistence format and location | JSON journal in app data / SQLite | D0 |
| U9 | Retry policy | Max attempts, backoff base, cap, jitter | D0 |
| U10 | Where delivery runs | Tauri shell thread / separate service / headless CLI | D0 |
| U11 | Credential storage | OS keyring (exists for AI) vs environment variables | D2 |
| U12 | Whether DCP uses FFmpeg MXF or an extended `craft-media` writer | FFmpeg speed / native correctness and control | D3 |
| U13 | External DCP validator | asdcplib/dcp_inspect or an internal validator only | D4 |
| U14 | Disk retention policy for rendered artifacts and DCP packages | Keep / delete after delivery / user-managed | D6 |

---

## Appendix · Claim ledger

| Claim | Evidence | Classification |
|---|---|---|
| In-memory FIFO queue exists, single-flight | `export_manager.rs:17-38`, `:114-129`; `export.rs:1107-1120` | `VERIFIED` |
| Queue is not persisted | `export.rs:581-590`; `state/core.rs:114-117` | `VERIFIED` |
| No retry in the export runtime | grep `retry|reconnect|resume` over `runtime/src` = 0 matches | `NOT FOUND` |
| Watchdog exists with 60 s heartbeat / 15 min stall | `export_watchdog.rs:29-33`, `:93-121` | `VERIFIED` |
| Cancellation is cooperative and token-driven | `export.rs:1338-1350`; `export_manager.rs:156-174` | `VERIFIED` |
| Post-mux ffprobe + decode validation and backup-swap promotion exist | `validate.rs:77-178`, `:356-395`; `pipeline.rs:1010`, `:1027` | `VERIFIED` |
| Export target extension collapses to six kinds | `native_config.rs:44-65` | `VERIFIED` |
| JPEG 2000 is a supported wire codec over FFmpeg, generic settings | `profiles.rs:227-231`, `:371-374`, `:537` | `VERIFIED` |
| MXF audio is PCM-only | `profiles.rs:650-654` | `VERIFIED` |
| Native MXF writer lacks JPEG 2000 picture coding | `mxf/write.rs:106-120`; `mxf/mod.rs:16-17` | `VERIFIED` |
| Preset names are advertised without implementation | `capabilities.rs:228-236`; no consumer in `rust/` | `VERIFIED` |
| Credential vault exists for AI, not delivery | `ai/credentials.rs:1-18` | `VERIFIED` |
| No DCP code exists | `\bdcp\b` = 0 hits in the four source areas; 2 doc-only hits in `tools/analyze_repo.py` | `NOT FOUND` |
| No upload/delivery adapters exist | grep `upload` in export/shell: media ingest and browser upload policy only | `NOT FOUND` |
| FFmpeg MXF output is not automatically DCP-conformant | Reasoned from generic muxer path + external DCP constraints; not tested | `INFERRED` |
| DCP file structure and constraints | External standards knowledge; no code in repo to verify | `EXTERNAL STANDARD KNOWLEDGE` |
| All E3 contracts | None implemented | `PROPOSED` |
