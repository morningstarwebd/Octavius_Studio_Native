# PRG-05 — Packaged Application End-to-End Qualification

| Field | Value |
|---|---|
| Scope | Installed app (PRG-04 MSI): launch → import → edit → play/seek → export → output validation. No automatic code changes |
| Date | 2026-12-11 |
| Report created | 2026-12-11 19:57:13 +05:30 (IST) |
| Verdict | **PARTIALLY QUALIFIED** — stages 1–4 pass (with recorded exceptions); stage 5 export completes with a defective output (application defect, root cause not isolated); stage 6 confirms the defect |
| Next step | Awaiting review. Export-termination investigation needs separate authorization. |

## Method

Installed MSI app (`C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe`)
launched with CDP (`--remote-debugging-port=9227`), driven via
`Runtime.evaluate` → `__TAURI_INTERNALS__.invoke` (the UI's own IPC surface):
`octavius_import_media`, `octavius_dispatch` (ADD_CLIP / TRIM_CLIP /
SPLIT_CLIP / MOVE_CLIP / APPLY_EFFECT / caption ADD_CLIP),
`octavius_playback_{play,seek,pause,get_transport}`,
`octavius_export_{start,status}`. Output validated with ffprobe/ffmpeg.
Project at start: seeded workspace, 46 pre-existing clips, marks null,
timeline span 699,333 ms. Probe media: generated 1280×720 H.264 1 s mp4.

## Stage results

| # | Stage | Result | Evidence |
|---|---|---|---|
| 1 | Launch installed app | **PASS** | Embedded UI `tauri.localhost`, title Octavius Studio; `octavius_preview_stream_status → true` (stream attached) |
| 2 | Import media | **PASS** | `ImportResult` full metadata (1280×720, 10 fps, 1000 ms), managed stored copy under app-data project assets |
| 3a | Place clip (ADD_CLIP) | **PASS** (applied=true) | Clip present in native project |
| 3b | Trim (TRIM_CLIP 0–800) | **PASS** (true) | — |
| 3c | Split at 400 ms | **PASS** (true) | Post-state: two clips from our asset at 0–400 and 400–800 (generated ids) |
| 3d | Move clip | **PASS*** (true) | *Move targeted the first clip found ≠ original id (a pre-existing 600 ms clip) — dispatch applied, but our split-half kept its range; recorded as drive imprecision, not app failure |
| 3e | Effect modification | **FAIL (payload)** | `APPLY_EFFECT lumetri-color` with partial nested params returned **false** (declined). Classified: application/payload-contract failure — reducer declines partial lumetri params; not pursued (no automatic fixes authorized) |
| 3f | Caption | **PASS** (true) | Caption clip (100–700 ms) present post-state — satisfies "effect or caption" via caption branch |
| 4a | Play + preroll promotion | **PASS** | Armed (`playing:false`), promoted by 942 ms poll with playhead advancing (351 ms) |
| 4b | Seek | **PASS with note** | Seek to 300 ms landed exactly; returned `playing:true` (continues playing; doc comment says seek pauses — observed discrepancy, minor) |
| 4c | Pause | **PASS** | `playing:false`, playhead frozen, sequence advanced |
| 5 | Export completion | **FAIL — output defective** | Job reached `Done`, progress 1.0, error null in ~20 s; artifact `%TEMP%\native-export\b939d694….mp4` is **1 frame / 0.033 s** (14,019 B) vs expected ≥0.8 s for our segment (timeline natural end 699 s). Job submitted with no explicit range; marks null → window should resolve to natural end. Root cause NOT isolated (see below) |
| 6 | Output validation | **FAIL (consequent)** | ffprobe: h264 1280×720@30 + AAC stereo streams present, decodable; duration 0.033 s wrong. Frame 0 extracted: non-black testsrc content but occupying only top-left quarter (320×240-ish region) — possible scale/transform artifact of my minimal clip payload OR render defect; unverified either way |

## Failure classification

- **Application defect (stage 5):** export pipeline reports Done after
  exactly one frame. Window math on paper resolves to the natural end
  (marks null → 699,333 ms → ~20,980 frames @30fps), yet output contains
  one frame and the job finished in ~20 s. Suspects for a follow-up
  investigation (not pursued here): snapshot `total_frames` at runtime
  claim differing from `resolve_export_window` result, frame-loop early
  termination on evaluation result, or encoder EOS after first frame.
  This is precisely the PRG-02 export-completion gap — now **confirmed
  as a real output defect**, not merely unverified.
- **Payload contract failure (stage 3e):** partial lumetri params
  declined silently (bool false, no error surfaced to caller beyond bool).
- **Drive imprecision (stage 3d):** move targeted a pre-existing clip;
  recorded, editing mechanics themselves applied=true throughout.
- **Environment:** none blocking this run (installed app, no dev server).

## Qualification verdict

**PARTIALLY QUALIFIED.** Launch, IPC, import, timeline editing
operations (place/trim/split/move/caption), playback promotion, seek and
pause are runtime-verified in the installed application (A). Export
completion is **failed** — job completes but output is a single frame —
and output integrity therefore fails. Full golden workflow remains
**not qualified** until the export-termination defect is isolated and
fixed under separate authorization, then re-run end-to-end (ideally on a
clean project with explicit range/marks and a full-size transform clip
payload to remove payload-artifact ambiguity from frame-0 scaling).

## Artifacts / evidence

- Export: `%TEMP%\native-export\b939d694-3a4f-4535-ab2f-c687cbfa7c61.mp4` (14,019 B, 0.033 s)
- Frame 0: `%TEMP%\opencode\prg05-frame0.png` (20,627 B)
- Drive scripts: `%TEMP%\opencode\prg05-golden.mjs`, `prg05-poll.mjs`, `prg05-state*.mjs`
- App process shut down after qualification; installed app remains installed.
- No source changes made under PRG-05.

**Stopping here.**
