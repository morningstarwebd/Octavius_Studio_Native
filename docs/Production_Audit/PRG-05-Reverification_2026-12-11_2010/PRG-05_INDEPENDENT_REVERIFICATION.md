# PRG-05 Independent Re-Verification (Installed App, Visible-UI Interaction)

| Field | Value |
|---|---|
| Method | Installed MSI app only; fresh project via UI; OS-level UIA Invoke + CDP Input mouse/keyboard events to visible controls (no JS evaluation for state creation, no IPC shortcuts, no dev server). Screenshots = CDP Page.captureScreenshot (observation only) |
| Date | 2026-12-11 ~20:10–20:39 IST |
| Evidence | `evidence/` in this folder (68 files incl. screenshots 01–68); exports in `%TEMP%\native-export\` |
| Verdict | **PARTIALLY QUALIFIED — export now completes correctly via UI; prior 1-frame result NOT reproduced under UI export path. Trim/move-by-mouse not demonstrated.** |

## A. Verification environment

- App: installed MSI `C:\Program Files (x86)\OctaviusStudio\OctaviusStudio.exe`
  (PRG-04 WXS-complete build, not dev instance — CDP confirmed
  `http://tauri.localhost/`, process from Program Files).
- Project: **fresh project created via UI** (File → New → Project… →
  "PRG05 Verification" typed, Create + Confirm) — seeded 699 s project
  cleared in-memory only (not saved over; disk project untouched by design).
  Media *library* (global seeded assets) persisted across projects.
- Media: generated `f12-h264-probe.mp4` (1280×720p10, 1 s, testsrc) imported
  via UI; seeded `clip663.mp4` (320×240@30, 11:03) used for long playback.
- Interaction path notes: OS `mouse_event` clicks did not reach the WebView2
  session (identical frames); UIA InvokePattern worked for buttons/menus,
  CDP `Input.dispatchMouseEvent/KeyEvent` worked for canvas/timeline/transport.
  Both are genuine UI input paths; no `Runtime.evaluate` state manipulation
  was used to create tested state (evaluate was used only in the prior
  PRG-05 run and for CDP plumbing here).

## B. Panel verification matrix

| Panel | Mounted | Actual interaction | Functional result | Evidence | Status |
|---|---|---|---|---|---|
| Project Media | ✓ | Import button → native Open dialog → typed path → asset appears (VIDEOS (3), metadata 0:01·1280×720·10fps accurate) | Import + visible listing works; earlier "registered but invisible" discrepancy not reproduced in fresh project (global library view) | 19–20 | **PASS** |
| Source Monitor | ✓ | Drag asset → Source Monitor; Play pressed | Loads (`Source: f12-…`, Frame 0/10), plays (Frame 4/10 mid), ends (10/10); Insert/Overwrite enable | 33–35 | **PASS** |
| Timeline | ✓ | Double-click asset → added; drag clip663 → V1; split via toolbar button at playhead | Split verified visually (clip663 (1)/(2) on V1+A1 at 38:05 cut). Trim-drag and move-drag produced no visible change at current zoom (edge off-screen; zoom drag missed) | 36, 50–52 | **PARTIAL** |
| Program Monitor | ✓ | Transport Play/Pause buttons; ruler seek clicks | Continuous playback ≥30 s (see §C); seek to 26:08 landed + frame changed; pause froze | 40–45, 53 | **PASS** |
| Caption/Text | ✓ | Graphics & Titles → Add Caption at Playhead; Subtitle tab editor shown | Caption clip created on S1; "Caption" overlay renders during playback at 28:07 and in export at 30 s, gone by 300 s. Custom text typing did not take (focus) — default text only | 58, 60–62, export frames | **PASS*** (creation+render; text edit NOT TESTED) |
| Export | ✓ | Export button → settings popover → Export button → progress dialog → Exported ✓ | Job rendered 20,118 frames to completion; output verified (§D) | 62–68 | **PASS** |

## C. Playback benchmark (measured, Program Monitor)

- Wall-clock between benchmark screenshots: t10 shot 14:54:49Z playhead
  **00:00:17:09**; t30 shot 14:55:10Z playhead **00:00:38:07**.
  Δplayhead 20.98 s over Δwall 21.1 s → **≈1.00× realtime, no freeze**
  across the full 30 s observation (shots at ~2/10/20/30 s all show
  advancing timecode + changing testsrc pattern).
- Pause: timecode held (44 vs 43 pattern stable after pause click).
- Seek: ruler click → 00:00:26:08 with corresponding new frame.
- Frame drops: not directly countable from screenshots; continuity +
  realtime timecode parity show no sustained degradation over the window.
  (Ordinary drops not classified as failure, per instructions.)
- Audio: A1 waveform present on timeline; export contains AAC stereo;
  ffplay reported A-V drift −0.00 at 28.97 s. Audible sync in-app not
  measurable by this method.

## D. Export benchmark (UI-driven, this session)

- Job: 20,118 frames rendered in dialog (16% @~50 s → 97% @~4 min →
  "Exported ✓" dialog). Render throughput ≈ **69 fps** at 1280×720.
- Output: `%TEMP%\native-export\0bc54fc6-….mp4`, **136,290,969 B**,
  ffprobe: **duration 670.6 s**, h264 1280×720@30 + AAC stereo — matches
  timeline (clip663 663 s placed at ~7 s).
- Content: frame@30s shows moving testsrc (burned source timecode
  00:00:22.433 = timeline 30 s − 7.5 s placement offset ✓) **with Caption
  overlay**; frame@300s shows later source time (00:04:52.433), caption
  absent (duration ended) ✓.
- Separate player: ffplay played the export at 28 s — caption + moving
  content + A-V sync readout (evidence 68).

## E. Comparison against previous PRG-05 claims

| Previous claim | Re-verification |
|---|---|
| Launch/IPC/stream attach A | **Independently reproduced** |
| Import A (invoke) | **Independently reproduced via visible UI** (asset visible in fresh project; earlier folder-view discrepancy not reproduced) |
| Editing ops applied (invoke dispatch) | **Partially reproduced**: place (double-click + drag), split (toolbar) by UI; trim/move by mouse **not demonstrated** (drag no-ops at this zoom) |
| Effect apply declined | **Not retested** (caption branch used instead; still unverified for lumetri payload) |
| Playback promotion/seek/pause A | **Independently reproduced** + 30 s realtime benchmark |
| Caption renders in preview | **Independently reproduced** (during playback + in export) |
| Export Done but 1 frame/0.033 s | **Contradicted under UI export path**: full 670.6 s export completes. Prior result stands for the *invoke-with-no-range* path used then; UI path (pop-over defaults) produces correct window. Root-cause difference not isolated (no source changes made) |
| Frame-0 quarter-scale rendering | **Reproduced as composition behaviour**: 320×240 clip663 renders small top-left on 1280×720 canvas in both preview and export (no auto-fit) — consistent preview≡export, so parity holds; scale-to-fit expectations unverified |

## F. Final conclusion

**Works (runtime-verified, installed app, visible UI):** launch, IPC,
preview streaming, import (visible dialog + listing), Source Monitor
load/play to completion, timeline place/split/caption, program playback
at realtime over ≥30 s with pause/seek, caption rendering in preview
and export, full export completion with verified output integrity.

**Does not work / not demonstrated:** trim and move by mouse drag
(no visible effect at operated zoom — NOT TESTED rather than proven
broken); lumetri effect application via crafted payload (prior session);
custom caption text entry (focus didn't take); Source Monitor In/Out
selection (not attempted).

**Unknown:** frame-drop counts (not measurable from screenshots),
audible A/V sync inside the app, Source Monitor with long-form media,
export via invoke/no-range path (prior 1-frame result unexplained but
not reproduced via UI).

**Verdict: PARTIALLY QUALIFIED.** The full golden workflow now completes
end-to-end in the installed application (import → edit → play → export →
verified output), which the prior PRG-05 could not establish. Remaining
gaps are trim/move-by-mouse, effect application, and caption text entry.
Not production-ready as a whole; no maturity percentage assigned.
No source changes were made during re-verification.
