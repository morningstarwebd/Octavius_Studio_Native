Octavius Studio Native — Professional-Ready Audit
Mode: read-only investigation. No file in the repository was edited, created, built or tested.
Scope: timeline engine · media management · interchange · native command infrastructure · packaging & security · CI & release verification.
Evidence rule: source code is truth; documentation is a claim to verify. Every finding below is grounded in file:line citations from source reading. I re-verified the highest-impact claims myself (FFmpeg staging vs resolver, roll/slip test presence, connector XML writer, empty octavius-compat).
Evidence states used: Verified in source · Static inference (runtime confirmation needed) · Not measured · User-stated, not verified.
0. Executive verdict
The kernel is real. The professional workflow around it is not yet assembled.
Octavius has a genuinely well-guarded editing core: one Rust project writer, a bounded undo system with a byte budget, a well-reasoned cancellation-epoch design, content-addressed ingest with hash-before-publish, canonicalising path guards, and an OS-keyring credential vault. Those are not demo-quality; they are keeper engineering.
But measured against what Premiere Pro and DaVinci Resolve actually do, the product is missing whole responsibilities, not just features:
Professional responsibility	Octavius today	Verdict
Editorial proxy media	No proxy system at all (only a preview-frame cache)	Missing
Native relink / offline media	TS per-row relink of uploads only; no native command	Partial
NLE timeline import	No importer for any format	Missing
OTIO / AAF / OMF	None	Missing
Bins / smart bins / metadata search	Flat folders; ephemeral filename filters	Minimal
Graceful shutdown of workers	No shutdown token; most threads never exit	Defective
Windows CI for the shipped product	No Windows runner anywhere	Missing
Clean-machine release correctness	Ships FFmpeg where the runtime cannot find it; dev CSP; no WebView2 bootstrap	Broken
Verified Premiere/Resolve round-trip	Never demonstrated	Unproven
And several things that look present are not reachable: roll/slip/slide commands have no caller, insert has no command, "FCPXML" export is not FCPXML, the "destination" choice changes nothing, smart bins vanish on reload, and 31 VCS commands sit behind a kill switch.
The single most dangerous pattern: the shipped platform is invisible to CI. No Windows job exists, the shell is never compiled, and the engine's 2,844 tests never run. Every defect in this report can regress silently.
1. Method, evidence states and limits
- Six parallel read-only investigators, one per domain, each required to cite file:line and quote code. Their findings were cross-checked; where I found a discrepancy I say so (e.g. roll/slip do have unit tests).
- I fetched the Blackmagic Resolve Edit page and the PugetBench page live. Web search was unavailable (payment required; Firecrawl search is cloud-only here), so Adobe help pages and benchmark methodology details could not be independently re-verified.
- No build, test or benchmark was run. Performance numbers, NLE import acceptance, packaged CSP enforcement and the bake wire mismatch are therefore static conclusions, each labelled.
- The 8 GB / GTX 1650 host constraints are real: the repo records that the full playback suite OOMs single-process (KI-01) and that Resolve's PugetBench Basic config specifies 16 GB RAM / 6 GB VRAM. Competitive performance comparison needs a Tier B workstation; this machine stays a constrained-hardware compatibility target.
2. Repository reality (measured now)
Fact	Measured value
HEAD	e0e39ab8d on production-readiness
Working tree	72 changes: 48 modified, 24 untracked
octavius-core	59,884 lines / 153 files
octavius-app	14,007 lines / 33 files
octavius-vcs	25,857 lines / 123 files (src)
rust/export/crates	201,738 lines / 501 files
Cargo workspaces	Three (engine, export, shell) plus an empty root Cargo.toml
Tauri commands	272 registered = 272 defined (Readme badge still says 249)
EditorCommand variants	120 Rust wire variants vs 96 TS (Readme says 112/89)
This is not a codebase where "just optimize what exists" is cheap. It is ~300k lines across 1,700+ Rust files and a 1,411-file TypeScript editor. The Readme's own counts are already stale against the tree, which is exactly why this campaign re-derived everything.
The 400-line standard is widely violated (KI-21 records 371 Rust files over it; the audit found audio/src/lib.rs 3,778, gstreamer_provider.rs 3,421, pipeline.rs 2,140, dispatch.rs 2,191, reducer.ts 2,332, history.rs 2,075...).
3. What "professional" means here (the reference column)
Verified live from Blackmagic's official Edit page: DaVinci Resolve provides insert, overwrite, replace, fit-to-fill, place-on-top, append, ripple-overwrite, and smart trim that switches between roll, ripple, slip and slide; keyframe animation of clip/effect parameters; speed ramps with optical flow/frame blending; media pool with folder structure; multicam; subtitle generation.
Verified live from Puget Systems: PugetBench for Creators is a host-application benchmark suite for Premiere Pro and DaVinci Resolve with a public results database, real-world (not synthetic) workloads, and free personal use with commercial licensing.
User-stated but not independently verified in this session (web search unavailable): Premiere's Media Browser / metadata search / proxy attach / offline relink / consolidation; Resolve's Smart Bins and Power Bins, checksum-verified cloning, timecode/waveform sync; Resolve OTIO import/export; PugetBench's 4K Null Encoder methodology and its ~1–2 % (Premiere) / ~2–3 % (Resolve) run variation. I treat these as the working benchmark hypothesis, not as proof.
What this implies for acceptance targets: neither vendor publishes universal p95 timeline-command latency targets. We must therefore (a) run the same workloads on the same hardware with published PugetBench scores as the external anchor, and (b) set our own thresholds only after our fixture measurements exist. No invented "professional latency" numbers.
4. Master architecture (as actually built)
React UI (Next.js)  ── dispatchEditorCommand ──► TS reducer (optimistic preview, skipHistory)
   │                                                    │
   │                                                    ▼
   └── invoke("octavius_dispatch") ──► Tauri IPC (272 commands, origin/ACL checked)
                                            │
                                            ▼
                              octavius-app::Store  (the one project writer)
                                   │            │
                                   ▼            ▼
                        octavius-core::reduce   History (120 steps / 64 MiB)
                                   │
                                   ▼
                        Project (f64 ms wire model)
                                   │
        ┌──────────────────────────┼──────────────────────────┐
        ▼                          ▼                          ▼
  preview workers            export runtime             VCS engine
  (GStreamer decode,         (FFmpeg decode/encode,      (production
   wgpu/CPU render,           wgpu/CPU render,            kill-switch OFF)
   ring → FrameStream)        mux → validate → promote)
Seven worker loops feed preview; only two of them (render scheduler pool, still executor) have a real lifecycle.
5. DOMAIN A — Timeline editing engine
5.1 Architecture (actual)
React timeline gestures
  └─ dispatchEditorCommand ──► dispatch-facade.ts
       ├─ LOCAL LEG:  engine-core/reducer.ts (2,332 lines)  ── preview only
       └─ NATIVE LEG: invoke octavius_dispatch
              └─ Store::dispatch (octavius-app/src/dispatch.rs:101)
                    └─ octavius-core/src/reducer/reduce.rs:25
                          ├─ timeline_ops.rs (overwrite/roll/slip/slide)
                          ├─ reducer/{trim,clips,keyframes,transitions,locks,...}.rs
                          └─ ripple_delete/{planner,state}.rs
                    └─ History (history.rs)
                    └─ Project (model.rs)
5.2 What is implemented and trustworthy
- Rust is the sole writer. The facade states it (dispatch-facade.ts:32-41); Store owns project + history + clipboards and delegates to one reducer.
- History design is sound: MAX_DEPTH=120, MAX_HISTORY_BYTES=64 MiB (history.rs:45,52), bounded delta entries (ClipDelta, ClipPatch, SplitDelta) for the seven hottest commands, eviction across both stacks (:657-677).
- Core operations exist and are contract-tested: trim, split, move, link/unlink, merge, ripple delete, transitions, effects, keyframes, masks, markers, clipboard.
5.3 What is wrong, and why
#	Finding	Evidence	Why it matters
A1	Canonical state is f64 milliseconds. TimeRange { from: f64, to: f64 }; Tick(i64) is not used by any model field	model.rs:136-137,179-183; time.rs:26-28	The exact time machinery exists but doesn't govern the model, so every edit is exposed to float rounding
A2	Edit paths use float fps while the render clock uses exact rational. Razor: js_round(cursor_ms/1000*fps)/fps*1000	timeline_ops/clips.rs:107-108,295-297; ripple_delete/planner.rs:38-43 vs selectors.rs:258	At 23.976 the frame length differs by ~1e-6 relative → ~3.6 ms/hour; one frame after ~10 h. Cuts can land one frame off the exact grid
A3	Unit bug: source_duration is seconds, but slip_edit treats it as ms → slip clamps to 0	timeline_ops.rs:736-739; clips.rs:110; drop.rs:376	Slip is broken by construction if ever wired
A4	Roll has no handle bounds; roll/slip/slide never retime keyframes or transitions. slide_edit/marker_seek panic on NaN (partial_cmp().unwrap())	timeline_ops.rs:714-724,742-743,762,790-807; timeline_ops/markers.rs:40	Trimming a clip with animation desynchronises its keys
A5	Phantom capability: RollClip/SlipClip/SlideClip are Rust-only, with no caller; slide has no test (roll and slip do, timeline_ops_tests.rs:77-101). OverwriteClip is constructed only in a test. Insert has no command at all; insert_source_clips is test-only. Rate-stretch doesn't exist despite the module doc	commands.rs:142-157; reduce.rs:183-194; source_edit.rs:80,283-312; timeline_ops.rs:3	The product's real editing surface is smaller than the code suggests; planning based on the enum is planning on fiction
A6	No-op commands return true and enter history (UnlinkClips always; several with missing targets), and delete_clips_linked returns true when nothing was deleted	reduce.rs:244-251,611-614,797-805,831-841,962-967; reducer/clips.rs:8-21	Undo history fills with entries that change nothing
A7	UI-only commands push full snapshots in Rust but not in TS (pinned by a test: SetZoom makes can_undo() true)	helpers.rs:117-146 vs store.ts:43-52,372-378; dispatch.rs:746-753	Two history authorities disagree; every zoom consumes the 64 MiB budget
A8	Snapshot cost: non-delta commands serialize the whole project (~0.8 MB for 500 clips). Effective depth is ~20–80, not 120	history.rs:630-633,679-687; parity project 8,168 bytes for 4 clips	The depth limit is nominal; the byte budget is the real one
A9	No executing parity harness between the two reducers. Only variant-name parity is tested; N4_TIMELINE.md:18 still lists "identical project JSON + undo depth" as unchecked	native-command-scope-contract.test.ts:111-127	The TS preview can diverge from Rust truth with no gate to notice
A10	Trim gesture divergence at speed ≠ 1: TS converts display delta through the clip rate; Rust adds it straight to the source trim	timeline-trim-handler.ts:62-72 vs timeline_ops/clips.rs:297-307	Native trim moves the wrong source edge on retimed clips
A11	Keyframe systems disagree: 13 Rust interpolation names vs 7 TS vs ner_curves; core sample_number sorts+clones per sample (O(n log n)), drops preset_params, and reads the left key's in-handle where TS fixed that bug. Both bugs are pinned by tests	keyframes.rs:40-57,495-513,602-605,964-1006,1044-1099; part_01.ts:28,224-226; curves/sampler.rs:27-44	Preview and export can render different animation from the same project
A12	Same-time keyframe replacement uses exact f64 equality	keyframes.rs:349; part_01.ts:321	1-ULP differences create duplicate keys instead of replacing
A13	Two rational types and two fps derivations that disagree at 23.98 (1199/50 vs 24000/1001)	time.rs:116-159; timebase.rs:7-84	Same input, different exact timebase depending on code path
A14	Stale ripple plan reports an applied edit (Some(state.clone()))	ripple_delete/planner.rs:350-378	False success
A15	Duplicate stores: two keyframe maps (keyframes + keyframes_by_clip + Clip.keyframe_ids), two marker stores, MIN_CLIP_MS/js_round/EPSILON_MS each declared twice	model.rs:1147,1163,1149,1169; reducer/clips.rs:99; ripple_delete/types.rs:5	Two owners per concept → guaranteed drift
A16	unsafe raw-pointer layout patch where field matching suffices	reducer/helpers.rs:221-260	Avoidable UB surface
5.4 Decisions
Component	Decision
time.rs (Tick, rational FrameRate)	KEEP
f64-ms wire model	DEFER (it is a TS-parity format contract; changing it is a project-format migration)
Exact FrameRate at every edit boundary	ADOPT
timebase.rs vs time.rs; SequenceTimebase vs FrameRate	CONSOLIDATE
No-op honesty, is_undoable, roll/slip/slide correctness before wiring, commit_trim, command-enum split, dispatch.rs test extraction	REPAIR
history.rs design	KEEP
Keyframe sampler and interpolation vocabularies; ripple-delete twins; legacy keyframe/marker maps	CONSOLIDATE
TS reducer as second writer	CONSOLIDATE now, DEFER deletion until parity harness + cutover
Source Insert/Overwrite	PILOT a real UI path before claiming it
OverwriteClip dead variant; UiState manual fallback	REMOVE
6. DOMAIN B — Media management and asset intelligence
6.1 Architecture (actual)
apps/editor-ui
  project-panel.tsx ── Project.uploads + folders      (library view, ephemeral bins, relink, missing badge)
  source-monitor/*  ── Project.mediaAssets            (recent/AI tools read a DIFFERENT inventory)
  media-reconciliation.ts ── adoption + findMissing + relinkUploadMedia (TS only)
  native-media-client.ts ── IPC
        │
apps/desktop/src-tauri
  commands/media.rs (1,701 lines) ── pick/probe/import/blob/thumbnail/drop/metrics
  commands/audio.rs ── waveform bytes/peaks + byte-LRU cache
  commands/project.rs ── load/hydrate + storage-mode materialization
        │
rust/engine
  octavius-media  ── SHA-256 · ffprobe · ffmpeg thumbs · unwired AssetRegistry · source resolver
  octavius-app    ── media_ops · asset_store(+staging) · persistence_ops
  octavius-core   ── Project { uploads, folders, mediaAssets, assets } · MediaAsset
  octavius-vcs    ── MediaAdapter (media_assets) · LibraryAdapter (folders+uploads)
6.2 What is strong
- Ingest is the best-engineered part of the domain: single-pass copy+hash, .part staging, destination verified by full re-hash (not size), atomic rename with truncation refusal, cooperative cancellation, and a pid-aware staging sweep (asset_store.rs:188-385; staging.rs:30-44,84-110,232-284).
- The probe is robust: 10 s timeout, pipe draining, cancellation, kill/reap, sane-rate gating, rotation-aware geometry (media_probe.rs:27-167,221-379).
- Source resolution is project-scoped and contained (source.rs, media_providers/resolution.rs:490-545) — a security-relevant strength.
- Waveform peaks cache has a correct invalidation key and byte-accounted LRU (audio.rs:775-804,1094-1156).
- VCS media/library validation is fail-closed (adapter/media.rs:198-231).
6.3 What is wrong, and why
#	Finding	Evidence	Why it matters
B1	No editorial proxy system. No proxy field/generator/attach/toggle anywhere. ProxyH264 is only the preview-cache codec for composited timeline segments	model.rs:1021-1071; adapter/media.rs:12-13; preview-cache/src/lib.rs:5-10	4K editing on the 8 GB target hardware is not viable; this is the biggest professional gap
B2	Library is split three ways: uploads (project panel), mediaAssets (source monitor/AI), opaque assets bag. MediaAsset has no folder field; mediaAssets rows that have no upload row cannot be relinked	model.rs:1139,1153,1157; project-panel.tsx:755; SourceMonitor.tsx:44; reduce.rs:807-811	No single library exists, so no single operation can be correct for all media
B3	Bins are flat folders; smart bins are ephemeral React state; search is filename substring only; the native row filter has no caller	model.rs:890-897; project-panel.tsx:768-769; project-panel-menu-model.ts:14-17; media_ops.rs:545-556	No metadata search is possible by construction
B4	Probe metadata is discarded at the model boundary. AssetRecord keeps only five fields; commit_import writes probe: None; the export UI reads an always-None field for audio channel/sample-rate inference	media_probe.rs:451-474; registry.rs:37-62; media_ops.rs:395; source-metadata.ts:61-67	Measured data is thrown away and downstream consumers silently degrade
B5	Identity layers are unjoined: random UUID per import, SHA-256 stored, 16-hex truncated on disk, full hash in runtime://. Re-importing identical bytes creates a second MediaAsset	media_ops.rs:284; asset_store.rs:158-159; source.rs:124-135; reduce.rs:843-855	Duplicate library rows; content addressing stops at the filesystem
B6	16-hex on-disk name: on a prefix collision the second ingest deletes the existing destination and renames over it	asset_store.rs:158-159,363-373	Low probability, but the failure mode is silent data loss
B7	No hash verification after import. content_hash is written once and only format-validated	adapter/media.rs:198-206; persistence_ops.rs:275-282	Corruption is undetectable
B8	Relink is TS-only, per-row, upload-only, and verifies nothing about the replacement beyond a successful probe. The spec'd octavius_media_relink command does not exist	media-reconciliation.ts:514-648; docs/...BRIDGE_ENDPOINTS_SPECIFICATIONS.md:207	Cannot repair a real project reliably; a different clip can be relinked silently
B9	No file watching / provider invalidation on modify. Frame-provider cache keys by src only; waveform TS LRU keys by path only	media_providers/cache.rs:94-97,226-259; audio-data-loader.ts:43-45	Replaced files serve stale decodes/audio for the session
B10	No media garbage collection. Removing a row or clearing uploads leaves files on disk; failed imports leave orphans	reduce.rs:807-817; only staging sweep exists	Storage grows without bound
B11	Missing-media detection fully hashes every upload on every change	project-panel.tsx:961-975; commands/media.rs:167	A 50 GB source is re-hashed for a badge
B12	Native thumbnail command has no consumer and no invalidation; the browser canvas path is the used one	native-media-client.ts:185-192; commands/media.rs:926-970	Dead surface with stale artifacts
B13	mediaAssets is typed as an array but indexed as a record in the properties dialog	part_01.ts:26; adoption-dialogs.tsx:120	Asset lookup always returns undefined
B14	Unconditional debug eprintln! in the probe; module doc claims a text fallback that does not exist; parity test writes into the repo and skips silently	media_probe.rs:1-4,453-462; probe_parity.rs:20-41	Noise and false claims
6.4 Decisions
Area	Decision
Ingest, probe, source resolution, waveform cache, staging sweep, VCS validation	KEEP
Proxy media	ADOPT (design), PILOT (generation on 4K using the existing encode path)
First-class metadata model + search index	ADOPT
Native relink workflow (locate, directory search, verify identity)	REPLACE the per-row TS path
One media library model (media_assets authoritative; uploads as ingest sessions)	CONSOLIDATE
AssetRegistry, search, thumbnails, Pexels providers	CONSOLIDATE / REMOVE the unwired copies
Persist probe, dedupe by hash, cascade delete, GC, full-hash filenames, provider invalidation, smart bins, indexing bug, empty probe, kind classifier, debug print/doc, thumbnail wiring, waveform LRU key	REPAIR
Checksum-verified consolidation/backup	ADOPT
Timecode/waveform sync, multicam, persisted offline state, export-runtime source unification	DEFER
7. DOMAIN C — Project interchange and interoperability
7.1 Architecture (actual)
Editor UI
 ├─ menu "Octavius → Premiere…" / "→ Resolve…"   (destination is cosmetic)
 ├─ interchange/adapter.ts ── createExportSnapshot → classify → buildPackage
 │      ├─ @octavius/connector (TS): XMEML writer · SRT · manifest
 │      └─ optional WS ws://127.0.0.1:9876 ──► native-export-runtime (external process)
 │                                               bake_job → ProRes MOV
 │                                               package_job → ZIP (XML+SRT+manifest+media+baked)
 └─ menu-adoption/interchange.ts ── EDL text · "FCPXML" text

Return path: NONE.  manifest.imports = {}  "never read in V1".
7.2 What is real
- XMEML v5 export with video/audio tracks, basic clip timing, trims, media refs, a few effects, and cross-dissolve transitions (xmeml-writer.ts:206-313).
- SRT caption export and SRT/VTT caption import (the one working inbound interchange).
- Manifest with SHA-256 media identity and per-object decisions.
- The TransferPlan classifier is the soundest architectural idea in the domain: classify each object NATIVE/TRANSLATE/BAKE/MANUAL, enforce coverage, report warnings.
7.3 What is wrong, and why
#	Finding	Evidence	Why it matters
C1	There is no NLE import at all. The XML utility is write-only (verified: escapeXml, tag, selfTag, cdata only); no parser for XMEML/FCPXML/EDL/AAF/OTIO exists. octavius-compat is an empty directory (verified)	connector/src/utils/xml.ts:1-24; repo-wide grep	"Interchange" is one-way export. Round-trip is impossible
C2	The bake submit payload is camelCase TS into a snake_case Rust struct (no rename_all). Serde rejects it; the server replies export_rejected and the adapter catches it	adapter.ts:127-144; protocol/messages.rs:510-517; protocol/snapshot.rs:113-149; runtime/server.rs:181-192	Static inference: every baked clip submission is rejected
C3	Transition-only bake groups prune away all clips and tracks before rendering	bake-groups.ts:58-66; bake-helpers.ts:27-39,86	Baked transitions cannot render
C4	Baked transitions are never referenced by project.xml (only TRANSLATE decisions emit transitionitems)	xmeml-writer.ts:85-89,167-183; manifest-writer.ts:50-60	Orphan MOVs in the ZIP
C5	The JS fallback ZIP omits baked files but the XML references them, and the manifest lists them	xmeml-writer.ts:44-50; adapter.ts:42-71; package-builder.ts:55-67	Broken media links on import
C6	A failed bake returns success with a transparent ProRes placeholder	bake_job.rs:85-148	Silent fake output
C7	Classifier promises translations the writer does not deliver: volume, audio-volume, crop are TRANSLATABLE but unwritten (no audio-level filter exists); dip-to-black becomes a cross dissolve; IN/OUT placement ignored; static playbackRate invisible	rules.ts:7-32,71-85; xmeml-writer.ts:175-181,286-313; commands/part_01.ts:203-204	"Nothing disappears silently" holds only for object identity, not features
C8	XMEML omissions: markers, keyframes, speed, track mute/lock/hidden (always TRUE/FALSE), sequence timecode, audio file media characteristics, shared file IDs, A/V links (code unreachable from the real snapshot)	xmeml-writer.ts:131-231; snapshot.ts:139-145,187-245	Imported sequences lose state and duplicate media
C9	The "Final Cut Pro XML" exporter emits a <fcpxml version="1.8"> header with XMEML <clipitem> vocabulary	interchange.ts:47-84	It will not open as FCPXML
C10	EDL export is barely usable: reel always AX, no clip-name comments, audio always A, fractional frames at NTSC	interchange.ts:16-45	Cannot conform audio or relink
C11	No OTIO anywhere. Extension classification treats .otio as text → Caption asset; OTIO is mentioned only in proposed decision registers. AAF/OMF have no serializer	extension-tables.ts:51-54; formats.rs:221-269; registry.rs:26-33; 02_DECISION_REGISTER.md:192-200; ENGINEERING_DECISION_REGISTER.md:60 (PROPOSED)	The professional hub format is absent
C12	Runtime integration is an external WS process, not Tauri-managed, and packaged CSP (connect-src without ws://127.0.0.1:9876) is expected to block it	rust/export/README.md:31; commands/mod.rs:3-34; tauri.conf.json:23; tauri.prod.conf.json:5; runtime-client.ts:37-43	The connector's native half depends on a manually started process and a blocked origin
C13	Tests are substring checks against hand-written 22–29-line fixtures. No real NLE-generated XMEML exists in the repo. The "E2E-tested connector" report evidence was produced by the stress driver itself (hand-written XMEML literal + tar.exe), and its WS submit uses a dot-notation message name that the Rust enum rejects; the reply is not asserted	m1-gate.test.ts:218-255; connector/fixtures/premiere-reference.xml:3; docs/70_ULTIMATE_STRESS_TEST/tools/driver_p09_export.mjs:91-110,224-262; FINAL_REPORT.md:150	The only claimed end-to-end evidence does not survive source inspection
C14	Snapshot types are hand-mirrored and have already drifted (fps rationals, master volume, track solo/effects/format)	connector/src/types/snapshot.ts:13-47 vs render/export/types.ts:102-151	Wire contract is copy-maintained
7.4 Decisions
Area	Decision
TransferPlan + manifest audit architecture, XMEML export, SRT import/export	KEEP
Bake wire boundary, bake groups, baked-transition references, placeholder honesty, classifier/writer contract, XMEML media semantics, EDL, runtime integration, test evidence, manifest honesty	REPAIR
One snapshot type; one export entry point (destination currently changes nothing)	CONSOLIDATE
Timeline import into the canonical Project (start with XMEML v5)	ADOPT
OTIO as interchange hub with round-trip diff report	PILOT
AAF / OMF	DEFER
Dead bake/naming/wordLevel/marker-placeholder surface	REMOVE
8. DOMAIN D — Native application and command infrastructure
8.1 Architecture (actual)
React
 └─ dispatchEditorCommand
     ├─ local TS reducer (optimistic preview, skipHistory)
     └─ nativeContentRouter → CommandMailbox (bounded, priority lanes)
          └─ invoke octavius_dispatch ──► Tauri IPC (origin/ACL checked)
               └─ AppState.store.lock()
                   └─ Store::dispatch → reduce
                   ├─ soft invalidation + waker
                   └─ emit octavius://project-changed

Typed lanes into the same Store:
  octavius_keyframe_*/mask_*/clipboard_* → HARD invalidation
  octavius_undo/redo
  octavius_playback_* (transport mirrors, 10 Hz SetPlayhead)
  octavius_project_* (capability tokens)
8.2 What is strong
- One registration source: octavius_registered_commands! (app.rs:13-15,618), also used by the real IPC boundary test (tests/ipc_boundary_tests.rs:30). Measured 272 registered = 272 defined, no duplicates.
- One project writer (Store), no reducer logic in the shell.
- Capability-token project I/O, canonicalising path guards with junction-escape tests, origin/ACL rejection proven through the real dispatcher (project.rs:52-73; path_guard.rs:11-51; ipc_boundary_tests.rs:137-290).
- Epoch cancellation is the best-reasoned design in the repo: generation + snapshot revision identity, separate live/still tokens, still epoch allocated before submission (fixing a self-cancel bug), soft vs hard invalidation with documented rationale (state/core.rs:717-1077).
- Bounded lifecycles where they exist: render scheduler and still executor cancel per job, join on Drop, and quarantine a non-cooperative decoder with a bounded join (render_scheduler.rs:416-508; still_acquisition_types.rs:33-47).
- Export watchdog with exactly-once terminal event (export_watchdog.rs:28-158).
- Preview ring bounded 4–8 slots with memory admission (preview_pipeline/ring.rs:12-15,240-453).
- Job object with kill-on-close (process_lifecycle.rs:108-166).
8.3 What is wrong, and why
#	Finding	Evidence	Why it matters
D1	No graceful shutdown. Render worker, playback clock, delivery worker, warmer, rebuilder, status flusher have no exit predicate and are never joined. PreviewRenderHolder::shutdown (documented as the hook) has zero production callers. Running exports are not cancelled at exit	preview_loop/render.rs:182; playback_clock.rs:385; delivery.rs:148; warmer_and_rebuilder.rs:31,124; preview_render/service.rs:188-193; app.rs:621-687	Shutdown is crash-recovery, not lifecycle. Data can be lost mid-export
D2	Panic handling is inverted: preview workers re-panic and die permanently with only an internal counter and no user event; export and clipping workers are entirely unguarded, so a panic strands a job Running	preview_diag.rs:1188-1216,605-615; commands/export.rs:1122-1318; commands/clipping.rs:173-217	A frozen monitor with no explanation; hung exports
D3	resource_telemetry::stop_sampler stops nothing — the loop never reads running, and each start/stop spawns another permanent thread	resource_telemetry.rs:141-160	Confirmed leak
D4	Dual invalidation policy for the same command: octavius_dispatch is soft; typed keyframe/mask/clipboard wrappers are hard and wipe the raster cache	commands/dispatch.rs:243-255 vs :485-492	KeyframeUpdate behaves differently depending on which lane it takes
D5	162 synchronous commands share the main thread, including project load/hydrate/get (whole-project serialization) and VCS save	audio.rs:32-36 contract; project.rs:212-318,443; vcs.rs:134-204	UI stalls on large projects
D6	A blocking render call runs inside async_runtime::spawn instead of spawn_blocking	commands/preview_stream.rs:59-90 vs state/render.rs:243-245	Can starve the async runtime
D7	Timeout ≠ cancellation. invokeNative rejects the caller at 45 s but the Rust command may still apply; the facade treats a rejected leg as "applied nothing"	native-invoke.ts:67-90; dispatch-facade.ts:297-311	TS and Rust can disagree after a timeout
D8	Four error channels: Result<T,String>, VcsCommandError, in-band error fields, bool declines. VCS categories are derived from message substrings	vcs.rs:681-726; media.rs:134-155; source_monitor_dto.rs:48	Brittle, untyped failure handling
D9:	Path policy is uneven: octavius_probe_media(path) and octavius_import_media(path) accept raw renderer paths while project I/O refuses them	media.rs:133-137,632-636 vs project.rs:382-396	Two opposite policies for the same class of input
D10	Four copies of the project-install sequence (new/load/hydrate/VCS broadcast); hydrate already skips the publication gate that load applies	project.rs:17-44,231-263,292-317; vcs.rs:55-74	One forgotten step = inconsistent state
D11	Frame-stream in-flight accounting includes a monotonic forgiven_bytes in the hard cap	frame_stream.rs:272-284,387-424	Repeated attach/detach can ratchet the effective cap to zero and permanently backpressure
D12	process_lifecycle doc claims every ffmpeg child is in the job object; the only call site is media.rs:92; decoder children use taskkill /F /T instead	process_lifecycle.rs:7-10; media.rs:92; decoder/src/ffmpeg.rs:83-101	Doc overstates a real safety mechanism
D13	Dead parallel ownership: a full Slint-era layout port in octavius-app (uncalled outside its tests) with no Slint dependency and an empty GPUI skeleton; 31 VCS commands (≥25 permanently failing behind the kill switch); 194 of 272 commands allowlisted as UI-wired, with dead surfaces like octavius_playback_tick	shell_bindings.rs:57,327; state/core.rs:36-46,569-573; app.rs:15-402; bridge-wiring-gate.mjs:15-31	The tree carries whole subsystems no shipped build can reach
D14	Two TS mirror implementations (facade batch mirror vs drag-session mirror) plus direct engineStore.dispatch bypasses	dispatch-facade.ts:380-462; timeline-drag-session.ts:119-158; store.ts:327-330	The drift risk the facade was created to remove
D15	render_worker_main is one 1,890-line function; shell dispatch.rs mixes dispatch with mask tracking; commands/media.rs is 1,701 lines	preview_loop/render.rs:71-1961; commands/dispatch.rs:270-343; commands/media.rs	The hardest code to review or change safely
D16	112 of 272 commands are compiled out of test builds, so IPC coverage is 160/272; only one exclusion is documented	app.rs:15-402; ipc_boundary_tests.rs:314-320	The boundary tests cover less than they appear to
8.4 Decisions
Area	Decision
Registration source, capability I/O, epoch cancellation, bounded media lanes, scheduler/still lifecycles, watchdog, preview ring, Store kernel	KEEP
Shutdown token, holder shutdown wiring, exit path, unguarded workers, panic visibility, resource sampler, invalidation policy, frame-stream accounting, spawn_blocking misuse, sync-heavy commands, render worker split, media.rs split, timeout semantics, raw-path policy, VCS error typing, duplicate cfg	REPAIR
One typed error envelope; one TS gesture-mirror primitive; one install_project; shell dispatch split	CONSOLIDATE
Job object extension to decoder children	PILOT
Reducer duplication (until parity harness + cutover), dead command surfaces, VCS product decision, resource governor	DEFER
Slint-era port (confirm with coordinator: public crate surface)	REMOVE
9. DOMAIN E — Installation, distribution and security
9.1 Install/runtime trust boundary
DEV INPUTS                                   SHIPPED
browser-runtime 443 MB  (sha256 pinned, manually verified)
gstreamer-runtime 1.09 GB (presence-checked)
ffmpeg-9.0.2 201 MB      (sha256 enforced at build)
editor-ui/out 59 MB     (embedded at compile)
        │
        ▼  build-release.ps1
OctaviusStudio.exe + ffmpeg.exe/ffprobe.exe (FLAT, from PATH)  ← runtime wants ffmpeg-9.0.2-essentials_build/bin
                   + gstreamer-runtime/ + browser/
        │
        ├─ portable ZIP        └─ WiX MSI (perMachine, MajorUpgrade, no WebView2 bootstrap)
        ▼
%ProgramFiles%\OctaviusStudio  ──► WebView2 (OS Evergreen; not shipped)
                                  ──► user data %APPDATA%\studio.octavius.editor
RUNTIME TRUST:
 WebView2 renderer (untrusted) ──IPC──► Rust commands ──► guards (path_guard, recovery_paths,
     path_policy, upload_policy, ai/security)
 network fetch: validate_fetch_url (textual) ──► redirects NOT revalidated
9.2 What is strong
- Canonicalising containment guards applied before deletes, with junction-escape tests (path_guard.rs:40-51; recovery_paths.rs:25-45,142-184).
- Separate inbound/outbound browser fences with extension allowlists, size caps and signature checks (path_policy.rs:33-58; upload_policy.rs:48-93).
- Credential vault: OS keyring/DPAPI, zeroizing memory, no secret-returning API, UTF-8-safe redaction with regression tests (ai/credentials.rs:1-18,103-108; ai/security.rs:16-91,167-239).
- AI gateway: https-only except loopback, header override protection, 8 MiB body cap, no TLS bypass.
- cargo-deny policy is sound (deny.toml) — but not run in CI.
- GStreamer discovery is fail-closed and packaged-first (gstreamer_runtime.rs:95-138; app.rs:456-475).
- No live embedded credentials found by masked scan.
9.3 What is wrong, and why
#	Finding	Evidence	Why it matters
E1	Release ships FFmpeg flat; the runtime resolver only searches ffmpeg-9.0.2-essentials_build/bin. I verified all three sides myself. validated_runtime never honors the env/PATH override its doc comment claims	build-release.ps1:156-158; resolver.rs:81-98; ffmpeg.rs:348-365 (doc lie at :345-347)	Every clean-machine media import/probe/thumbnail/export fails. The dev machine masks it via compiled-in CARGO_MANIFEST_DIR
E2	Media-fetch HTTP client follows redirects without revalidation	media_fetch.rs:111; browser_cmd/media.rs:101-105	SSRF fence is first-hop only
E3	Authority parsing bypassable: https://public.example@127.0.0.1 and 127.0.0.1.nip.io pass the textual checks	media_fetch.rs:21-41	SSRF
E4	The hardened production CSP is never applied by the release path; the shipped app keeps 'unsafe-eval', 'unsafe-inline', connect-src https: wss:	tauri.conf.json:23 vs tauri.prod.conf.json:5; build-release.ps1:102-105	A compromised WebView can exfiltrate anywhere
E5	Two divergent packaging paths (Tauri bundler vs PS script) with different FFmpeg layout, WebView2 handling and version sources	tauri.conf.json:8,39-53; package.json:10; build-release.ps1:92-252	Root cause of E1, E6, E7
E6	Version identity split: binary/UI 0.1.0, MSI 0.2.0; same-version upgrades blocked by default MajorUpgrade	tauri.conf.json:4; Cargo.toml:3; package.json:3; build-release.ps1:3,245; Product.wxs:8	A release can refuse to upgrade itself
E7	No WebView2 bootstrap in the custom MSI. Clean Windows 10 install is non-launchable	Product.wxs:5-52; tauri.conf.json:49-51	Installer succeeds, app cannot start
E8	HKCU keypath inside a per-machine component (ICE57-class; only ICE08 suppressed)	Product.wxs:38-42; build-release.ps1:248	Multi-user uninstall leaves shortcuts behind
E9	Capability over-grant: fs:default + dialog:default while the UI uses neither plugin	capabilities/default.json:5-14; grep of editor-ui	Unnecessary attack surface
E10	Asset-protocol scope entry $APPDATA/Octavius/** matches neither the app data dir nor the browser download root	tauri.conf.json:24-36; commands/media.rs:273-277; browser/downloads.rs:12-19	Dead/misleading permission
E11	FFmpeg licence text is not shipped although FFmpeg binaries are redistributed	build-release.ps1:156-158; ffmpeg-.../LICENSE.txt	Compliance gap
E12	No signing, no release CI, no clean-VM smoke test. A 955 MB MSI sits untracked and unignored in the tree	tauri.conf.json:39-52; packaging/output.msi; .gitignore:192	SmartScreen distrust, unverified release, accidental-commit hazard
E13	Release script stages whatever FFmpeg is on PATH (hash not compared) and does not rebuild the frontend (stale out/); hard-coded developer GStreamer path	build-release.ps1:76-77,121-124,92-110	Unreproducible, stale, machine-specific release
E14	Browser/FFmpeg hashes are not automatically verified at package/runtime time	browser-runtime/manifest.json:8; build-release.ps1:187-198; build.rs:159-225	Tampered payload would not be caught
E15	Stale/contradictory docs: Product.wxs:7 says "Slint"; GStreamer README says opt-in with FFmpeg fallback; remediation report claims env override honored	Product.wxs:7; gstreamer-runtime/README.txt:3-4,18; REMEDIATION_REPORT.md:20	False claims propagate to agents and humans
9.4 Decisions
Area	Decision
Containment guards, credential vault, cargo-deny policy	KEEP
FFmpeg layout, redirect/authority SSRF, CSP, WebView2, version/upgrade, HKCU keypath, capability grant, asset scope, FFmpeg licence, stale docs, PATH staging, frontend rebuild, hash verification gaps	REPAIR
Packaging paths	CONSOLIDATE (one pipeline)
Automated hash verification, code signing, release CI	ADOPT
Clean-VM upgrade/downgrade/rollback matrix	PILOT
Cross-OS packaging/signing purchase, archive scaling	DEFER
Hard-coded GStreamer path, 955 MB MSI	REMOVE
10. DOMAIN F — CI and release verification
10.1 Gate topology (actual)
push/PR ─┬─ bridge-wiring-gate.yml  [ubuntu]  static: negative tests → real gate
         ├─ engine-workspace-gate.yml [ubuntu]
         │    ├─ vendored-deps-gate  (cpal digest, attribution)
         │    ├─ workspace-metadata  (cargo metadata/tree --locked; NO compile)
         │    └─ editor-typecheck    (pnpm install + tsc --noEmit; known red)
         └─ canonical-parity.yml    [ubuntu, path-filtered]
              ├─ rust-parity        canonical_parity_test + ner-evaluation --lib
              ├─ transition-parity  transition_parity_18 (GPU REQUIRED)
              └─ perf-budget        500 ms wall clock around a cargo test invocation

NOT IN ANY GATE
  rust/engine compile + 2,844 tests
  shell compile + 1,371 tests + smoke
  editor 377 test files
  export: 168 other integration tests, most crates
  packaging/release, signing, install smoke
  WINDOWS: no runner anywhere
10.2 What is wrong
#	Finding	Evidence
F1	No Windows runner anywhere, while the product is Windows-only (toolchain target, Win32 deps, WiX MSI, WebView2). The engine gate itself concedes full builds need Windows	all workflows runs-on: ubuntu-latest; rust-toolchain.toml:4; engine-workspace-gate.yml:14-18
F2	Shell never compiled/tested (1,371 tests unrun)	engine-workspace-gate.yml:66-82
F3	Engine never compiled/tested (2,844 tests unrun)	same
F4	Editor suite not gated (377 files); typecheck gate is known red (agent-harness.test.ts:360)	engine-workspace-gate.yml:20-22,107; CURRENT_PROJECT_STATE.md:167
F5	canonical-parity correctness holes: dead CANONICAL_PARITY_TEST env var; silent skip when fixtures are absent; GPU-required test labelled CPU fallback; no --locked on any test invocation; push/PR path filters diverge	canonical-parity.yml:53,75,87-99,7-31; canonical_parity_test.rs:46-49; transition_parity_18.rs:350-357
F6	500 ms perf budget times cargo startup, not the test	canonical-parity.yml:87-99
F7	Toolchain (stable) and GitHub Actions tags unpinned; three workspaces/three lockfiles; export lockfile never --locked-verified	rust-toolchain.toml:2; workflows
F8	Release path absent from CI: build-release.ps1, its Pester tests, MSI, ZIP, hashing, signing and the two unwired real guards (production-csp-gate.mjs, upload-store-facade-gate.mjs)	.github/workflows/
F9	Baseline drift: 7 documented deterministic editor failures vs 29 recorded later, no reconciliation	docs/BASELINE_TEST_FAILURES.md:14-22 vs CURRENT_PROJECT_STATE.md:138
F10	Empty root Cargo.toml contradicts the shell manifest's claim that no root manifest exists	Cargo.toml (0 lines); apps/desktop/src-tauri/Cargo.toml:167-169
10.3 Decisions
Area	Decision
Bridge-wiring gate, vendored-deps gate, committed lockfiles, --locked metadata checks, release-script preflight/ZIP validation, historical-instruction guard	KEEP
Windows runner; shell compile+test	REPLACE the Ubuntu-only native model
Engine CI	PILOT a pure-logic subset (octavius-core, octavius-format, octavius-vcs), DEFER the full matrix
Editor typecheck fix + maintained failure allowlist; canonical-parity holes; perf budget; path filters; pinning; export lockfile; stale ignore path; CI hardening; baseline reconciliation; bare #[ignore]	REPAIR
Three workspaces	CONSOLIDATE (at minimum document the map, delete/explain the empty root)
Real gates in verify/	ADOPT; junk probes REMOVE
Release MSI smoke test	PILOT; signing DEFER until a certificate exists (register it)
packaging/output.msi	REMOVE
11. Cross-cutting diagnosis: why the system is wrong
The six domains are not six separate problems. They share one cause and one consequence.
The cause: the TS → Rust migration was additive, and nothing enforces a single authority at the semantic level.
Concept	Owner #1	Owner #2	Owner #3
Timeline reducer	Rust reduce.rs	TS reducer.ts	drag-session mirror
Time	Tick exact	f64 ms model	FrameRate i64 vs SequenceTimebase u32
Media library	uploads	mediaAssets	opaque assets
Keyframes	keyframes map	keyframes_by_clip	Clip.keyframe_ids
Markers	markers	timeline_markers	—
Asset registry	Project.media_assets	unwired AssetRegistry	—
Packaging	Tauri bundler	build-release.ps1	WiX
FFmpeg location	pinned build dir	flat staging	PATH (doc)
Error channels	Result<String>	VcsCommandError	in-band field / bool
Cargo workspace	engine	export	shell (+ empty root)
The gates check names and structure (variant parity, substring XMEML, command registration), never behaviour (project JSON equality after a command sequence, real NLE import, clean-machine launch). So the two sides can drift while every gate stays green.
The consequence: capability is advertised faster than it is reachable.
ROLL_CLIP exists but no UI emits it. Insert has no command. "FCPXML" is XMEML. Smart bins vanish. OTIO/AAF appear in menus/docs without an implementation. VCS has 31 commands no production build can execute. 272 commands are registered while 194 are UI-wired. The destination parameter changes nothing. A bake failure returns a transparent MOV as success.
This is the classic failure mode you named: keeping a layer alive and optimizing it instead of deleting it. Your GStreamer preview lesson (remove the IPC/canvas/multi-loop stack, adopt the decoder that works) applies here five times over: the TS reducer twin, the Slint-era port, the second packaging path, the third media inventory, and the second rational type. None of those should be "optimized"; each should be consolidated or deleted once its replacement is proven.
But the same lesson cuts the other way too: do not delete what is load-bearing. History, cancellation epochs, ingest integrity, path guards, the credential vault and the bridge-wiring gate are correct designs; they should be kept and completed, not rewritten.
12. Benchmark programme (TL / MM / IX / APP / PKG / SEC / CI)
Legend: Host A = this 8 GB / GTX 1650 machine (compatibility target); Host B = Tier B workstation for competitive performance.
ID	Octavius today (evidence)	Reference capability	How to measure	Host
TL-01	trim/split/ripple/overwrite implemented; roll/slip/slide unreachable; insert no command	Resolve: 7 edit types + roll/ripple/slip/slide trim	20 tracks / 500 clips / 1,000 keyframes / 120 ops; project-JSON diff + p50/p95/p99 latency	correctness A, perf B
TL-02	undo/redo 120 steps / 64 MiB; snapshot cost ~0.8 MB/project; UI-only noise	Resolve/Premiere multi-track undo, linked clips	120-op then full undo/redo exactness; memory peak; linked-clip invariants	A
TL-03	rational time exists; model f64; float fps at edit boundaries; ~3.6 ms drift/hour	frame-exact at all broadcast rates	Cut positions at frame boundaries after 1 h and 10 h at 23.976/24/25/29.97/30/50/59.94/60	A
TL-04	structured keyframes; 13/7/ner_curves vocabularies; core sampler drops preset params, O(n log n)	Resolve keyframe/curve editor	Interpolation parity across vocabularies; 10k-key evaluation cost	A
MM-01	strong ingest; duplicate rows; no index	Premiere Ingest / Resolve Clone	Import 1,000 mixed assets incl. duplicates, renamed/moved dirs, corrupt files	A (scale may need B)
MM-02	ffprobe fields parsed then discarded; probe: None	Metadata panel	Probe accuracy vs raw ffprobe; unknown-value behavior	A
MM-03	flat folders; filename search; ephemeral bins	Media Pool / Smart+Power Bins	Bin/search retrieval tasks on 1,000 assets	A
MM-04	TS per-row upload-only relink; no native command	Locate/directory relink	Offline detection + relink 100 missing files incl. directory search	A
MM-05	absent	Proxy generate/attach/toggle	4K H.264/HEVC proxies at multiple resolutions; frame/timecode fidelity; toggle identity	pilot A, qualify B
MM-06	no watcher, no hash verify, no GC, no cascade	Media management	Move/modify/delete/duplicate scenarios; storage reclaimed	A
IX-01	XMEML export only	Resolve OTIO/AAF/EDL/XML; Premiere FCP XML/AAF/EDL	Export formats; import into real NLEs; OTIO round-trip	B (NLE required)
IX-02	no round trip	Full round-trip fidelity	10-min multi-track sequence w/ trims, speed, markers, transitions → NLE → back → diff	B
APP-01	272 commands; four error channels; dispatch correctness unit-tested	Professional command reliability	Dispatch correctness/errors/cancel/timeout matrix	A
APP-02	lifecycle gaps; no shutdown; unguarded panics	App stability	Kill/restart/shutdown/leak probes; panic injection	A
PKG-01	two paths; FFmpeg mismatch; no WebView2; dev CSP; unsigned	Professional installer	Clean Win10/Win11 VM install, offline launch, upgrade/downgrade/rollback	A (VM)
SEC-01	strong path guards; SSRF redirect/authority bypass; dev CSP in release	Hardened desktop app	Traversal/junction, malformed IPC, SSRF redirect vectors, CSP verification	A
CI-01	no Windows job; shell/engine/editor ungated	Reproducible release	Reproducible build + artifact hash + release gate	A
Stress fixtures to build: the 20-track/500-clip/1,000-keyframe/120-op timeline; 1,000-asset media set with duplicates, renames, moves, unsupported and corrupt files; 4K originals + multi-resolution proxies; 10-minute multi-track interchange sequence; malicious path/traversal/symlink/malformed-IPC/SSRF fixture set.
Rules: matching hardware and app versions for competitor scores; record published PugetBench scores and their references; run the same workload in Octavius on Host B; separate cold/warm/sustained; never invent professional latency numbers. Do not run Resolve's PugetBench on Host A (below published minimums).
13. Aggregate decision register
Decision	Subsystems / items
KEEP	Rust single-writer kernel; history design; epoch cancellation; bounded media lanes; scheduler/still lifecycles; watchdog; preview ring; ingest integrity; ffprobe parser; project-scoped source resolution; waveform cache; staging sweep; VCS media validation; capability-token I/O; path guards; credential vault; cargo-deny policy; GStreamer fail-closed discovery; bridge-wiring gate; vendored-deps gate; committed lockfiles; XMEML export; TransferPlan/manifest architecture; SRT captions; release-script preflight; cpal fork
REPAIR	No-op honesty; roll/slip/slide; commit_trim; is_undoable; keyframe sampler; no-op commands; bake boundary; bake groups; baked references; placeholder bakes; classifier/writer contract; XMEML semantics; FCPXML relabel; EDL; connector runtime; test evidence; manifest honesty; persisted probe metadata; duplicate assets; cascade delete; media GC; relink; full-hash filenames; provider invalidation; smart bins; mediaAssets indexing; empty probe; kind classifier; probe debug/doc; thumbnail wiring; waveform LRU; shutdown token; holder shutdown; exit path; unguarded workers; panic visibility; resource sampler; dual invalidation; frame-stream accounting; spawn_blocking misuse; sync-heavy commands; render worker split; media.rs split; timeout semantics; raw-path policy; VCS error typing; duplicate cfg; FFmpeg layout; SSRF redirect/authority; CSP; WebView2; version/upgrade; HKCU keypath; capability grant; asset scope; FFmpeg licence; stale docs; PATH staging; frontend rebuild; editor typecheck; canonical-parity holes; perf budget; path filters; pinning; export lockfile; stale ignore path; CI hardening; baseline reconciliation; bare #[ignore]
CONSOLIDATE	timebase derivations; two rational types; TS/Rust reducers (long term); ripple-delete twins; keyframe sampler authorities; interpolation vocabularies; legacy keyframe/marker maps; one media library model; unwired AssetRegistry; search implementations; thumbnail pipelines; Pexels providers; one snapshot type; one export entry point; one packaging pipeline; one error envelope; one TS gesture-mirror primitive; one install_project; shell dispatch module split; three Cargo workspaces
REMOVE	OverwriteClip dead variant; UiState manual fallback; dead bake/naming/wordLevel/marker-placeholder surface; filter_media_rows; unused native thumbnail if not wired; Slint-era port (coordinator confirmation); hard-coded GStreamer dev path; 955 MB packaging/output.msi; verify/ junk probes
REPLACE	TS per-row relink → native relink workflow; Ubuntu-only native CI model → Windows runner; shell-never-compiled → Windows compile+test
ADOPT	Exact FrameRate at edit boundaries; proxy media system; metadata model + search index; media consolidation/backup; timeline import (XMEML first); automated hash verification; code signing; release CI; real unwired gates
PILOT	Proxy generation on 4K; source Insert/Overwrite UI; engine CI subset; job-object extension; clean-VM release matrix; OTIO interchange hub
DEFER	f64-ms wire format migration; reducer deletion until parity harness + cutover; VCS product decision; dead command surfaces; resource governor ownership; timecode/waveform sync; multicam; persisted offline state; source-resolution unification; AAF/OMF; cross-OS packaging/signing purchase; archive scaling
Decision integrity: no PROPOSED entry in the engineering decision register was promoted. R-12 (remove TS reducer twin), R-14 (OTIO), R-15 (proxies), R-17 (CI gates) remain proposals; this audit supplies evidence for them but does not approve them. No accepted decision (AD-01…AD-16) was reversed. FilmCraft-derived code, RNNoise and other adopted components are not recommended for removal without provenance/usage verification and human approval (AD-05).
14. Recommended execution order
Phase 0 — Release integrity and data safety (must precede any feature work)
1. Fix the FFmpeg packaging layout (E1) and consolidate the two packaging paths (E5); version identity and WebView2 bootstrap (E6/E7).
2. Apply the production CSP (E4); fix SSRF redirect + authority parsing (E2/E3).
3. Repair silent data-loss/incorrectness: slip unit bug (A3), NaN panic (A4), no-op history entries (A6/A7), 16-hex collision deletion (B6), placeholder bake (C6), unguarded export/clipping workers (D2), broken resource sampler (D3).
4. Add the Windows CI job that compiles and tests the shell, and a pure-logic engine subset (F1–F3).
Phase 1 — Professional editing core
5. Establish an executing reducer parity harness before touching either reducer; then consolidate keyframe sampler/vocabularies and edit-boundary time math (A9–A13).
6. Native relink workflow + one media library model + probe metadata persistence + media GC (B2/B4/B8/B10).
7. Bake wire-boundary contract test and XMEML semantics (C2–C8); start XMEML import (C1).
8. Shutdown token and worker supervision (D1/D2).
Phase 2 — Product-grade operations
9. Proxy generation pilot, then system (B1/MM-05).
10. OTIO pilot; real NLE acceptance matrix on Host B (IX-01/02).
11. Metadata model, persisted smart bins, metadata search (B3).
12. Clean-VM install/upgrade matrix; signing; release CI (E12/F8).
13. Delete dead surfaces: Slint-era port, VCS decision, unused commands, empty compat, duplicate registries.
15. What remains unproven
- No build/test was executed in this campaign. Every statement about behaviour is source-derived; compile state and test pass counts were not re-established.
- Premiere/Resolve acceptance of the generated XMEML is unproven (the repo's own runbook forbids claiming it without a real import).
- CSP enforcement inside a packaged WebView is inferred from configuration, not observed.
- The bake camelCase/snake_case mismatch is a static conclusion; a hidden conversion would falsify it, and none was found.
- Performance: no latency, memory or throughput number exists yet. Competitive comparison requires Host B and published PugetBench anchors.
- The 8 GB host cannot run the full playback suite single-process and cannot run Resolve's PugetBench config; it remains a compatibility target, not the benchmark platform.
The repository was not modified in any way by this audit.