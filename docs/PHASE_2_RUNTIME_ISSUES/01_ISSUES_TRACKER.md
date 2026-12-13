# Phase 2 Desktop Runtime — Issue Notes

Date opened: 2026-12-12. Source session: isolated Phase 2 diagnostic desktop runtime
(`codex/phase2b-color-matte` worktree @ `188b9d771`, diagnostic Tauri identifier
`studio.octavius.editor.phase2diag20261212`, production frontend served on port 3212,
diag project `Phase2NameTest.octavius` under
`C:\Users\jishu\.codex\diagnostics\octavius-phase2-20261212\Projects`).

Rules for this list:

- Each issue is recorded in the reporter's own terms first; agent hypotheses are kept
  separate and labelled as such.
- Status meanings: **Reported** (user-observed, not yet traced), **Reproduced**
  (user A/B or screenshot evidence), **Investigating**, **Confirmed root cause**,
  **Fixed + verified**. Nothing moves to "confirmed" without evidence.

**Codex investigation mode update:** After the user directed that no more computer interaction or runtime testing be done, Issues 3–11 were checked against this worktree's current source and official editor guides only. Their code findings do not claim a new current-build live reproduction. Issue 1's earlier fresh-source diagnostic observation and Issue 2's inconclusive menu trial are retained with their limits. The diagnostic process is stopped; the original UAT project and shared-cache index still match the exact handoff hashes. This worktree copy is the sole edited tracker; the main-checkout copy was not synchronized.

## Summary

| # | Area | Short title | Status |
|---|------|-------------|--------|
| 1 | Playback transport | Play/pause intermittently does nothing | Reproduced (delayed response); code-confirmed; reference-checked — root cause open |
| 2 | Timeline tracks | Delete/add track inaccurate (paired audio/video) | Code-confirmed semantics; reference-checked; live delete inconclusive |
| 3 | Adjustment Layer | Effect on adjustment layer shrinks/moves video | User A/B evidence; current-source cause unconfirmed; reference-checked |
| 4 | Effect Controls UI | Color-workspace card shown in Edit workspace (duplicate controls) | Code-confirmed; reference-checked |
| 5 | In/Out + pre-bake | In/Out correctness unverified; indicator yellow, expected green | Code-confirmed range/status path; reference-checked; runtime unverified |
| 6 | Timeline tools | Cut tool imprecise/intermittent | Code-confirmed click fallback; reference-checked; runtime unverified |
| 7 | Inbuilt browser | Minimized browser leaves floating pill over timeline | User screenshot + code-confirmed; reference-checked |
| 8 | Text/captions | Presets not producing intended look; control wiring doubted | Code-confirmed preset mismatches; reference-checked |
| 9 | Sequence Settings | Changing FPS/resolution/aspect may not update timeline/preview appropriately | Code-confirmed wiring; reference-checked; output unverified |
| 10 | Navbar menus | Menu options doubted — fear they do not handle their job appropriately | Code-confirmed miswires; reference-checked; runtime unverified |
| 11 | Export | Export speed slow; export format/codec/settings fidelity doubted | Code-confirmed export paths/gaps; reference-checked; speed unverified |

---

## Issue 1 — Play/pause intermittently does nothing

**Status (Codex, 2026-12-12): Reproduced (delayed response); code-confirmed;
reference-checked.** The stronger claim that a command is permanently lost remains
unproven. Investigation uses this worktree copy of the tracker; the copy in the main
checkout is not being edited.

**Current-source build and live data.** At `188b9d771`, `tsc -p
../../connector/tsconfig.json` and `next build --webpack` completed, and `out/` was
assembled from the new `.next` output. `tauri dev` launched that build with the
handoff's diagnostic identifier and port 3212. In the isolated diagnostic project,
the timeline contained `303976.mp4` (3840×2160, 25 fps, 214.4 MB), with the
playhead at `00:00:43:94` of `00:00:43:96`. Clicking Program Monitor Play left the
button labeled **Play** after 746 ms at the same timecode; the next observation
showed **Pause** and `00:00:03:53` (restart from the timeline end). While running,
a Space press left **Pause** after 1,302 ms as the displayed time moved from
`00:00:11:45` to `00:00:12:37`; the next observation showed **Play** at
`00:00:13:76`. Space in the focused media-search field left the paused transport
at `00:00:13:76`. These are observable delayed transitions, not proof of a dropped
command. The current-run log, `C:\Users\jishu\.codex\diagnostics\octavius-phase2-20261212\tauri-codex-issue1.log`,
contains one `2026-12-12T13:53:12.724096Z` live blocking fetch warning
(`fetch_us=64315`), but **zero** `GStreamer stream read timed out`,
`fallback=create_blank_texture reason=decode_failed`, or resource-governor
reclamation lines. The older handoff's decode-timeout hypothesis does not explain
this measured trial. The runtime log level did not emit transport/preroll transitions,
so gesture-to-IPC and IPC-to-visible-state latency remain unmeasured separately.

**Code path.** The Program Monitor button issues
`driveNativeTransport({type:"toggle", currentlyPlaying:isPlaying})` and a separate
audio intent (`apps/editor-ui/src/features/editor/scene/preview-transport.tsx:269-274`).
Space is guarded by `canHandleSurfaceShortcut` and routes through the timeline
header's `handlePlay`/`handlePause`
(`apps/editor-ui/src/features/editor/timeline/header.tsx:465-505,560-583`;
`apps/editor-ui/src/features/editor/hooks/surface-shortcut-guard.ts:47-61`).
The driver converts toggle to `octavius_playback_play` or `_pause`, maintains a
pending-play latch, and adopts the returned/event transport into the UI store
(`apps/editor-ui/src/features/editor/player/native-transport-driver.ts:144-153,264-343,438-529,593`).
Tauri IPC calls `transport_play_checked`/`transport_pause`
(`apps/desktop/src-tauri/src/commands/playback.rs:146-158`). Play can arm preroll
while the transport still reports paused; a matching preview frame or a 500 ms
deadline promotes it (`apps/desktop/src-tauri/src/state/transport.rs:89-190`;
`apps/desktop/src-tauri/src/state/core.rs:34`;
`apps/desktop/src-tauri/src/playback_clock.rs:169-225`). The preview loop reads the
transport and chooses playback quality (`apps/desktop/src-tauri/src/preview_loop/render.rs:211-213,461`);
the GPU media path can hold the last frame or fall back to blank on decode error
(`rust/export/crates/gpu/src/executor/media.rs:373-394`). This path has several
asynchronous states that can delay visible feedback; the exact delay source in
this trial is still open.

**Professional reference.** [Premiere Pro's Program Monitor guide](https://helpx.adobe.com/premiere/desktop/render-and-export/render-sequences-for-playback/play-active-sequence-in-program-monitor.html)
specifies Space or the Play-Stop Toggle to start, and Space or K to stop.
[Blackmagic's DaVinci Resolve 20 Editor's Guide, p. 53](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveEditorsGuide.pdf#page=53)
specifies Space to start/stop and viewer transport controls.
[Apple's Final Cut Pro guide](https://support.apple.com/en-gb/guide/final-cut-pro/ver90ba4ef0/mac)
specifies Space or the viewer Play button to start at the playhead and Space to stop.
For overload feedback, [Premiere's dropped-frame indicator](https://helpx.adobe.com/au/premiere/desktop/get-started/source-and-program-monitor-adjustments/enable-dropped-frame-indicator.html)
turns yellow and reports a count when frames drop;
[Final Cut Pro's playback settings](https://support.apple.com/en-kg/guide/final-cut-pro/verb8e60ab7/12.4/mac/26.6)
can stop and warn on a dropped frame. These references define command semantics and
visible performance feedback; they do not prescribe a universal response-time limit.

**Precise gap and proposed fix scope.** Both Octavius controls eventually toggled
as labeled, but the 746–1,302 ms intermediate states look like ignored gestures
and expose no pending/buffering explanation at the control. First instrument
gesture time, IPC issue/return, preroll arm/promotion, store adoption, and first
displayed frame in `preview-transport.tsx`, `timeline/header.tsx`,
`native-transport-driver.ts`, `commands/playback.rs`, and `playback_clock.rs`.
Then correct the measured slow segment and give the transport an immediate pending
state or explicit refusal/error indication. Keep decode recovery in scope only if a
repeatable trial correlates it with the command delay. No source fix is authorized
or made. Cross-link: Issue 6 (input responsiveness) and Issue 10 (menu shortcuts).

**User report:** Pressing space or clicking the play/pause button sometimes results in
nothing happening. Intermittent; observed for a long time. Sometimes the command takes,
sometimes it doesn't.

**Evidence:** user observation (multiple sessions). No dedicated capture yet.

**Agent observation (hypothesis only, from live diag log 2026-12-12 ~18:39 IST):**
repeated `MEDIA_DECODE … GStreamer stream read timed out fallback=create_blank_texture
reason=decode_failed` (frames 31, 32, 33…) plus repeated
`resource_governor: reclaimed under pressure (Elevated)` while a 4K clip
(`303976.mp4`) was on the timeline. Possible mechanism: playback/preview stalls waiting
on decode retries, so transport clicks appear ignored. **Not proven** — must be tested
against clip type, scrub position, and whether failure correlates with decode errors.

**Investigation needed:**

- Reproduce deterministically: which clips/positions fail; space vs button click; focus state.
- Check keyboard handler for space (focused button/input interference) and transport dispatch path.
- Correlate failures with preview-service decode timeouts in log.

## Issue 2 — Delete/add track inaccurate (paired audio/video)

**Status (2026-12-12, current-source diagnostic): Code-confirmed and reference-checked; live track-deletion reproduction blocked by UI response in this run.** The report's exact entry point remains unidentified. No protected project or cache was used.

**Data before conclusion:** The fresh `188b9d771` build displayed five lanes (S1, T1, V2, V1, A1) in the isolated diagnostic project. At a stationary playhead `00:00:13:76`, both accessibility and coordinate clicks on Sequence left the menu closed; a File menu click behaved the same way. The Program Monitor displayed `Buffering preview…`. No Delete Tracks dialog opened, no lane disappeared, and this run therefore provides **no evidence that track deletion itself failed**. The saved diagnostic project on disk is older than this unsaved live state, so its track counts cannot be used as a post-click check. The menu response needs a new controlled run before assigning a runtime root cause.

**Current code path:** Sequence → Delete Tracks dispatches `opendeletetrackmodal` ([`menu-bar.tsx:527-534,1104-1110`](../apps/editor-ui/src/features/editor/menu-bar.tsx)); the track header listens and opens `DeleteTrackModal` ([`track-headers/part_02.tsx:44-47,533-537`](../apps/editor-ui/src/features/editor/timeline/track-headers/part_02.tsx)). The dialog has independent video, audio, text and subtitle selections ([`delete-track-modal.tsx:22-58`](../apps/editor-ui/src/features/editor/timeline/delete-track-modal.tsx)). `handleDeleteTracks` loops over those types separately and dispatches `removeTrack(track.id)` ([`track-headers/part_02.tsx:112-180`](../apps/editor-ui/src/features/editor/timeline/track-headers/part_02.tsx)). The TypeScript reducer deletes precisely that track and its `clipIds` ([`reducer.ts:404-440`](../apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts)); the Rust mirror does the same ([`reduce.rs:41-55`](../rust/engine/crates/octavius-core/src/reducer/reduce.rs)). No paired lane is inferred. By contrast, the timeline delete-clip button dispatches `deleteClips` ([`timeline-toolbar.tsx:98-110`](../apps/editor-ui/src/features/editor/timeline-toolbar.tsx)); the TypeScript reducer expands linked IDs ([`reducer.ts:650-658`](../apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts)), and the Rust reducer calls `delete_clips_linked` ([`reduce.rs:178`](../rust/engine/crates/octavius-core/src/reducer/reduce.rs), [`clips.rs:8-20`](../rust/engine/crates/octavius-core/src/reducer/clips.rs)). Thus track deletion and linked-clip deletion are distinct commands in current source. Both are content commands mirrored through the native content router; neither invokes preview/export rendering directly.

**Professional reference:** [Adobe's Delete Tracks guide](https://helpx.adobe.com/premiere/desktop/edit-projects/change-clip-sequence/delete-tracks.html) specifies separate checkboxes for video and audio track types and choices for particular tracks; it describes removing empty tracks. [Adobe's clip-selection guide](https://helpx.adobe.com/premiere/desktop/edit-projects/change-clip-sequence/select-clips.html) says a linked clip selects both picture and sound by default, with Alt/Option or Linked Selection allowing one portion. [Blackmagic's Resolve 20 Beginner's Guide, p. 108](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-20-Beginners-Guide.pdf?_v=1757574015000#page=108) describes linked selection of both video and audio parts. [Apple's Final Cut Pro guide](https://support.apple.com/en-mt/guide/final-cut-pro/ver549f212d/mac) describes imported picture and sound as one clip, with expanded audio still attached until detached.

**Gap and contradicting evidence:** The specific expectation that deleting a video *track* must delete a matching audio *track* conflicts with Premiere's independent track controls. If the user's action was deleting a linked *clip*, current reducers already expand its link group; the reported orphan would then point to clip creation/link metadata, selection, or a different delete entry point, none proven yet. A mismatch in lane numbering alone is not proof of paired deletion failure. No live successful delete was observed in this run.

**Proposed fix scope after reproduction:** First capture the exact gesture and before/after track IDs, clip IDs, and link-group IDs in a fresh isolated project; inspect the menu mount and input response while preview is buffering. If clip deletion leaves a companion, repair link-group creation or the specific delete dispatch path (`timeline-toolbar.tsx`, menu/keyboard entry points, `engine-core/reducer.ts`, Rust `reducer/clips.rs`) and keep TypeScript/Rust parity. If the intended feature is paired lane deletion, expose that as an explicit dialog option and update `delete-track-modal.tsx`, `track-headers/part_02.tsx`, both reducers, and undo behavior rather than silently changing standard Delete Tracks semantics. No source edit made.

**User report:** Deleting one track, or multiple tracks from multiple lanes, does not
delete accurately. Examples given: delete intended for video leaves the audio;
delete intended for audio leaves the video. Paired lanes are not removed together cleanly.

**Evidence:** user observation. Exact delete action not yet specified (Delete key,
clip delete button, track-header delete — to be confirmed with reporter).

**Investigation needed:**

- Pin exact reproduction steps and which delete entry point was used.
- Trace paired-clip deletion logic (linked audio/video clip-group removal) in the
  editor reducer / upload store; check partial-selection and multi-track cases.

## Issue 3 — Adjustment Layer + effect shrinks/moves the video

**Status (current `188b9d771` source): Code-confirmed and reference-checked; reported geometry change not verified on this build.** No further computer interaction or runtime trial was performed after the user's direction to stop UI testing.

**Current code and evidence:** The old observation `SolidColor → Media → Transform → EffectStack → Composite` is not sufficient to identify the adjustment clip: the current render-graph builder has a distinct `ClipType::Adjustment` arm that feeds `__composite_accumulator` into `RenderNode::Adjustment` and does **not** create a Transform node for that clip ([`builder.rs:981-1004`](../rust/export/crates/render-graph/src/builder.rs)). The GPU executor copies a full `frame_width × frame_height` accumulator and applies the adjustment effects to that texture ([`composite.rs:600-669`](../rust/export/crates/gpu/src/executor/composite.rs)). The CPU export path likewise clones the full canvas, applies effects at `self.width × self.height`, then blends pixel by pixel ([`clips.rs:1085-1145`](../rust/export/crates/renderer/src/timeline/clips.rs)). Evaluation marks adjustment clips separately ([`clip_eval.rs:126,447`](../rust/export/crates/evaluation/src/clip_eval.rs)); preview's IPC snapshot carries `is_adjustment` ([`preview.rs:111,228`](../apps/desktop/src-tauri/src/commands/preview.rs)). This source contradicts the proposed explanation that the adjustment clip's own transform is deliberately applied to the underlying frame. It does not rule out an effect implementation, stale snapshot, or a different preview path defect. No current-build before/after pixel measurement or export comparison exists for this exact setup.

**Professional reference:** [Adobe Premiere](https://helpx.adobe.com/premiere/desktop/add-video-effects/apply-video-effects/create-adjustment-layers.html), [Blackmagic Resolve Editor's Guide, pp. 414–415](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-17-Editors-Guide.pdf?_v=1624410089000#page=414), and [Apple Final Cut Pro](https://support.apple.com/en-ie/guide/final-cut-pro/verfda63436e/mac) define an adjustment clip/layer as applying effects to clips below it. Adobe also documents that deliberate Scale/Position changes on an adjustment layer can change the affected area ([resize guide](https://helpx.adobe.com/premiere/desktop/add-video-effects/apply-video-effects/resize-adjustment-layers.html)). The user's test used Extract without an intentional geometry change, so a top-left shrink would be a gap if confirmed on current source.

**Proposed fix scope:** First compare one frame of base clip, Extract on clip, and Extract on adjustment from the same isolated project at the same playhead, plus the exported pixels. If only preview differs, inspect `commands/preview.rs`, render-graph construction, and GPU `render_adjustment`; if preview and export differ, inspect `evaluation/clip_eval.rs`, effect parameter mapping, GPU and CPU effect kernels. A transform change to the adjustment arm is unsupported by current code evidence. No source edit made.

**User report (A/B tested by user):**

- Created an Adjustment Layer, added an effect (Extract [Rust]) over it: preview video
  shrank into the top-left corner; size/aspect ratio manipulated.
- Deleted the adjustment layer: preview returned to normal position/size.
- Control test — same effect applied directly on the video clip: video stayed at correct
  position and aspect ratio, effect applied normally.
- User conclusion: **adjustment layer bug, not an effect bug.** Expected: adjustment-layer
  effect applies over the video without changing its size/position.

**Evidence:** user screenshots — (a) adjustment+effect: video small in corner,
(b) adjustment deleted: full-frame normal, (c) effect on clip directly: full-frame B&W correct.

**Agent observation (hypothesis only):** live log render graph for this state is
`SolidColor → Media → Transform → EffectStack → Composite → Output`. Prime suspect:
the adjustment clip's Transform (position/anchor/scale for a clip with no inherent
picture size) is being applied to the underlying media/composite incorrectly during
evaluation/compositing of `is_adjustment` clips.

**Investigation needed:**

- Trace evaluation of adjustment clips: transform inheritance into the composite.
- Confirm whether shrink reproduces in export as well as preview.
- Win condition: effect on adjustment layer == effect on clip, geometry unchanged.

## Issue 4 — Color-workspace card leaking into Effect Controls (UI)

**Status (current source): Code-confirmed and reference-checked; no new UI trial after user stopped computer interaction.**

**Current path and gap:** Edit's `EffectControlsInner` unconditionally renders `AdjustmentsSection` for video/image/adjustment/colormatte clips and `AppliedEffectsSection` for video/image/adjustment/audio clips; there is no workspace condition around either ([`effect-controls-inner.tsx:125-137`](../apps/editor-ui/src/features/editor/panels/effect-controls/effect-controls-inner.tsx)). `handleAdjustment` syncs the card's values into `appliedEffects`, so the card and effect list can address the same effect ([`effect-controls-inner.tsx:75-91`](../apps/editor-ui/src/features/editor/panels/effect-controls/effect-controls-inner.tsx), [`adjustment-effects`](../apps/editor-ui/src/features/editor/engine/adjustment-effects.ts)). This supports the user's duplicate-control report at code level. These are frontend controls that dispatch clip updates through the engine/native content mirror; the rendering engine sees one effect state, so the demonstrated problem is panel presentation, not evidence of duplicate image processing.

**Professional reference:** [Premiere's Effect Controls guide](https://helpx.adobe.com/ca/premiere/desktop/add-video-effects/apply-video-effects/view-effects-in-the-effect-controls-panel.html) shows applied effects and their adjustable properties together. [Adobe's Color Mode guide](https://helpx.adobe.com/premiere/desktop/correct-color/color-mode-fundamentals/work-in-color-mode.html) describes a separate color environment. [Resolve's reference manual](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveReferenceManual.pdf?_v=1788850812000#page=20) separates Edit and Color pages by workflow. [Final Cut Pro's inspector guide](https://support.apple.com/en-lamr/guide/final-cut-pro/ver15f87af2/mac) distinguishes Video, Audio, Text and other inspectors by selected item. These references support organized, contextual controls, but they do **not** establish a universal rule that a color effect's parameters must be absent from an Edit inspector. The user's stated workspace rule is the product requirement here.

**Proposed fix scope:** Gate or remove the duplicate `AdjustmentsSection` in Edit's `effect-controls-inner.tsx`, retain the single `AppliedEffectsSection` editor there, and keep the Color workspace's own controls connected through `adjustment-effects.ts`. Check effect state before/after switching workspaces; no Rust renderer change is indicated. No source edit made.

**User report:** The adjustments card created for the Color workspace (Levels-style
card) is shown inside the Effect Controls panel while working in the Edit workspace.
It should not be there: every workspace has its own identity. Similar cards exist for
multiple effects, producing a duplicated ("double look") parameter UI — effects appear
once in the Color card and again under Applied Effects. Purely a UI issue.

**Evidence:** user crops — (a) "Levels [Rust]" card with Input Black/White, Gamma,
Output Black/White, Mask, Blend Mode, Masks; (b) Applied Effects section showing the
same effect's parameters again (e.g. Extract [Rust]).

**Expected:** Effect Controls in Edit workspace shows only Edit-workspace controls;
Color-workspace adjustments card appears only in the Color workspace.

**Investigation needed:**

- Locate where the adjustments card is rendered inside Effect Controls; find the
  workspace gating condition (or its absence).
- Confirm no functional dependency (parameter editing must still work via Applied Effects).

## Issue 5 — In/Out points + pre-bake (preview render) unverified

**Status (current source): Code-confirmed and reference-checked; no fresh marked-range render or export measurement after user stopped computer interaction.**

**Current path:** Sequence → Render Previews In-to-Out dispatches `preview-render-in-to-out` ([`menu-bar.tsx:537-545`](../apps/editor-ui/src/features/editor/menu-bar.tsx)). The status hook takes event range if supplied or the current `markIn`/`markOut`, enables the cache and calls the native client ([`use-preview-render-status.ts:112-141`](../apps/editor-ui/src/features/editor/hooks/use-preview-render-status.ts), [`native-preview-render-client.ts:114-119`](../apps/editor-ui/src/features/editor/bridge/native-preview-render-client.ts)). Tauri's `octavius_preview_render_generate` enqueues that range ([`preview_render/commands.rs:42-67`](../apps/desktop/src-tauri/src/preview_render/commands.rs)). The service converts milliseconds to start/end frames, clamps to sequence length, then selects every cache **chunk that intersects** the requested range ([`preview_render/service.rs:367-425`](../apps/desktop/src-tauri/src/preview_render/service.rs)). Consequently cache work may extend to the edges of the first/last intersecting chunk; it is not proven to render *only* `[In, Out]`. Separately, export snapshot generation reads `markIn`/`markOut` to derive its start/end ([`render/export/snapshot.ts:97-107`](../apps/editor-ui/src/features/editor/render/export/snapshot.ts)); preview rendering and export range are different operations.

**Indicator data:** The dedicated three-pixel preview cache strip maps `ready` to green `#10b981`, `rendering` to amber `#f59e0b`, `queued` to translucent amber, `stale` to blue `#0ea5e9`, and `failed`/`cancelled` to red `#ef4444` ([`preview-render-bar.tsx:37-57,109-125`](../apps/editor-ui/src/features/editor/timeline/preview-render-bar.tsx)). It draws only when cache status is enabled and has segments. The In/Out range overlay is blue with white boundary lines ([`timeline-overlays-layer.tsx:76-114`](../apps/editor-ui/src/features/editor/timeline/timeline-overlays-layer.tsx)). A yellow line in the user's screenshot is therefore insufficient by itself to establish that a requested range was baked; it may be queued/rendering or a different UI bar. The current diagnostic window earlier exposed `Preview cache disabled`, so its bar could not validate green coverage.

**Professional reference and precise gap:** [Adobe Premiere's render guide](https://helpx.adobe.com/si/premiere/desktop/render-and-export/render-sequences-for-playback/render-a-section-of-a-sequence.html) defines red as likely needing render, yellow as unrendered but likely playable, and green as rendered; its Render In to Out command works within marks. [Resolve's cache manual](https://documents.blackmagicdesign.com/UserManuals/DaVinci_Resolve_19_Reference_Manual.pdf#page=198) uses red for needing cache and blue for cached; green is not universal. [Final Cut Pro's guide](https://support.apple.com/en-ca/guide/final-cut-pro/ver717f3ca3/mac) uses light gray dots for material requiring background render. Octavius defines green for validated `ready`, matching the user's desired completion signal; it uses amber for queued/rendering rather than Premiere's yellow meaning. The functional open question is whether marked coverage reaches `ready` and export start/end match the marks, not whether any yellow pixel is present.

**Proposed fix scope:** If a future isolated run shows missing coverage, inspect mark dispatch, `preview_render/service.rs` range/chunk selection and status publication. If users need exact cache boundaries, split the first/last chunks at the marks or describe chunk granularity clearly. If only the visual meaning is unclear, change `preview-render-bar.tsx` labels/tooltips and distinguish cache state from work range/playhead. Do not alter export until its separate range probe shows a mismatch. No source edit made.

**User report:** Not sure In/Out is absolutely working — needs checking. Pre-bake
rendering must be tested specifically with In/Out positions: is it correctly entering
(rendering) the intended range? Indicator doubt: expected a green light/color for the
rendered range, but only a yellow line shows in the timeline (bar under the ruler,
user screenshot), and there is also a red line. User doubts this heavily.

**Evidence:** user screenshot showing yellow range bar under ruler over the timeline;
red playhead/range line also visible. No controlled test performed yet.

**Investigation needed:**

- Controlled test: set In/Out to a known sub-range → run pre-bake → export →
  verify duration and content match the intended range.
- Code-trace what yellow vs green vs red indicators mean (rendered / rendering /
  playhead / in-out) and whether pre-bake respects In/Out boundaries.
- Win condition: pre-bake covers exactly [In, Out]; indicator color semantics match
  actual cache state (green when fully baked, per user expectation — confirm intended
  contract).

## Issue 6 — Timeline tools (cut) imprecise / intermittent

**Status (current source): Code-confirmed plausible cause; reference-checked; exact runtime frequency and error not measured.**

**Current path and precise risk:** Razor hover is calculated in a `requestAnimationFrame` callback from the last pointer position, converted to a frame with `Math.round(cursorMs / 1000 * fps)` ([`timeline-clip-interactions.ts:225-285,293-300`](../apps/editor-ui/src/features/editor/timeline/timeline-clip-interactions.ts)). On click, the code uses that **cached hover frame** if it belongs to the clip; otherwise it falls back to the **playhead time**, not the click coordinate, and silently ignores a cut at/outside the clip endpoints ([`timeline-clip-interactions.ts:138-146`](../apps/editor-ui/src/features/editor/timeline/timeline-clip-interactions.ts)). This supplies a concrete way for a click immediately after moving the pointer, or during a delayed animation frame, to cut at the wrong time or appear to do nothing. Audio split override instead computes from `e.clientX` directly ([`timeline-clip-interactions.ts:195-207`](../apps/editor-ui/src/features/editor/timeline/timeline-clip-interactions.ts)). `splitClip` then reaches the TypeScript reducer ([`reducer.ts:738`](../apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts)) and mirrored Rust `split_clip` ([`reduce.rs:210-213`](../rust/engine/crates/octavius-core/src/reducer/reduce.rs)); this is an edit command, not a preview-render request. The earlier current-source run did not perform a coordinate/cut comparison, so this is a source-supported mechanism, not a measured reproduction.

**Professional reference:** [Premiere's Razor guide](https://helpx.adobe.com/premiere/desktop/edit-projects/trim-clips/cut-clips.html) says select the point on the clip where the split should occur; [Resolve's editor guide](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-16-Beginners-Guide.pdf?_v=1601447820000#page=141) describes Razor Edit Mode and positioning the playhead at the intended edit; [Final Cut Pro's Blade guide](https://support.apple.com/en-md/guide/final-cut-pro/ver4e30479/12.4/mac/26.6) states the edit point appears where clicked, at the skimmer frame. Octavius's click path can use an unrelated playhead frame, so that path violates the expected click-position contract. This may share UI event latency with Issue 1, but the fallback bug is independently visible in source.

**Proposed fix scope:** Compute the clicked frame synchronously from the click event and clip rectangle in `timeline-clip-interactions.ts`; use hover only for visual feedback. Preserve explicit frame rounding and endpoint guards, then check TypeScript/Rust split parity and linked-group handling. No source edit made.

**User report:** Timeline tools do not work precisely on the video. Example: wanting a
cut at a specific time (e.g. one minute), clicking the clip with the cut tool —
sometimes it cuts, sometimes it doesn't. Same pattern as Issue 1: sometimes the
command takes, sometimes not.

**Evidence:** user observation.

**Investigation needed:**

- Reproduce: cut tool on clip, click position vs resulting cut position; zoom level
  dependence; click target (clip body vs ruler).
- Check shared input path with Issue 1 (pointer/keyboard handling, focus, stalls)
  before treating as separate defects.

## Issue 7 — Minimized inbuilt browser leaves floating pill over timeline

**Status (current source): Reproduced in the user's screenshot; code-confirmed and reference-checked. No new UI trial after user stopped computer interaction.**

**Current code and gap:** `BrowserAgentWindow` renders a fixed, bottom-centred pill whenever the workspace is hidden and the native browser reports `status.running`; the exact reported string occurs in source ([`browser-agent-window.tsx:293-319`](../apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx)). Thus the overlay is intentional in current code and directly violates the user's zero-overlay requirement. `minimized` and `closed` both set `visible=false` and call `setEmbeddedVisible(false)` while preserving the native session ([`browser-agent-window.tsx:205-238`](../apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx)). `closeBrowserWorkspace()` merely clears React open/minimized flags; `restoreBrowserWorkspace()` shows the same live browser ([`workspace-visibility.ts:112-131`](../apps/editor-ui/src/features/browser-agent/workspace-visibility.ts)). This contradicts the required close → new session behavior. Window → Browser toggles these same helpers ([`menu-bar.tsx:665`](../apps/editor-ui/src/features/editor/menu-bar.tsx)). The native close button's `exists=false` path is recognized separately, but the panel X/menu close path is not equivalent. This feature has no preview/export renderer path.

**Professional reference:** [Adobe Premiere's panel guide](https://helpx.adobe.com/ca/premiere/desktop/get-started/tour-the-workspace/customize-panels.html) says a closed panel is removed from the layout and the other groups resize. [Chrome's window guide](https://support.google.com/chrome/answer/2391819) distinguishes minimized windows, which remain present in task switching, from closed windows/tabs. Those controls are more directly analogous to this embedded Chromium browser than a video renderer reference; the user's requested semantics are explicit and stronger than the generic panel guidance.

**Proposed fix scope:** Remove the hidden-state pill branch in `browser-agent-window.tsx`. Keep minimize as native hide with the existing session. Make panel X and Window-menu close call a native browser-session close/destroy API, then ensure a later open creates a new native session and updates `workspace-visibility.ts`/status polling. Check that agent-owned browser work receives a clear close event. No source edit made.

**User report:** The editor has an inbuilt Chromium browser used inside the editor to
fetch extra media/search (including for the agent's search/navigation); it is part of
the editor, not external. When this browser is minimized, a floating pill appears just
above the timeline ("Browser — session still running · show", visible in user
screenshot over the timeline). This is irritating and creates a bad user experience.

**Required behavior (user-specified):**

- Minimize must completely hide the browser — no floating pill/artifact over the timeline.
- A reopen option must restore the **exact same browser session**, because the browser
  was minimized, not closed.
- If the user actually **closed** the browser, reopening starts a **new session**
  (normal computer-browser minimize vs close semantics).

**Evidence:** user screenshot showing pill `Browser — session still running · show`
overlaid at the timeline header.

**Investigation needed:**

- Trace browser window/component lifecycle: minimize vs close states, session retention.
- Find the component rendering the pill; check intended vs actual minimize behavior.
- Win condition: minimize leaves zero overlay; reopen-from-minimized restores same
  session (same page/state); reopen-after-close starts fresh session.

## Issue 8 — Text/caption options and presets not producing intended output

**Status (current source): Concrete text-preset mismatches code-confirmed; professional reference checked; preview/export pixels not measured after user stopped computer interaction.**

**Data before conclusion:** The Edit Text panel's `Elegant` preset thumbnail uses `fontStyle: italic` but its apply function writes `fontStyle: "normal"`; its active check ignores style altogether ([`text-section.tsx:39-46`](../apps/editor-ui/src/features/editor/panels/components/text-section.tsx)). `Red Border` advertises `borderWidth: 2` in its thumbnail but applies an effect stroke of width **4**; `Glow Border` advertises width **1** and applies **2** ([`text-section.tsx:49-54`](../apps/editor-ui/src/features/editor/panels/components/text-section.tsx)). `Title` previews `letterSpacing: 0.06em` but its apply function does not set letter spacing ([`text-section.tsx:40`](../apps/editor-ui/src/features/editor/panels/components/text-section.tsx)). These are exact definition-to-applied-state contradictions and plausibly explain a look that differs from the picker even before any renderer runs. The six typography quick styles set mainly color/weight/case; none sets `fontSize` or `fontFamily`, so applying one will preserve the prior 80/88 px size and selected face rather than produce a complete title layout. The preset click invokes `preset.apply(details, onPropertyChange)` ([`text-section.tsx:498-505,525-532`](../apps/editor-ui/src/features/editor/panels/components/text-section.tsx)); panel edits become clip updates and are then serialized for native export ([`snapshot.ts:342-359`](../apps/editor-ui/src/features/editor/render/export/snapshot.ts)). The separate floating legacy text preset picker now maps background/stroke/shadow to canonical detail keys ([`text-preset-picker.tsx:149-251`](../apps/editor-ui/src/features/editor/control-item/floating-controls/text-preset-picker.tsx)); that does not correct the Edit panel's quick-style contradictions. Caption template application is a separate pipeline, so these findings do not prove the caption presets wrong.

**Professional reference:** [Premiere's style-parameter table](https://helpx.adobe.com/uk/premiere/desktop/add-text-images/stylize-text/style-parameters-when-applying-from-style-browser.html) explicitly includes font style, size, fill and stroke as style attributes. [Final Cut Pro's preset guide](https://support.apple.com/en-ca/guide/final-cut-pro/verc5832fb0c/mac) distinguishes saved format attributes (font, size, alignment, tracking) from appearance attributes (color, outline, glow, shadow); this is an example of making a partial preset's scope explicit. [Resolve's title Inspector guide](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveEditorsGuide.pdf#page=142) shows title template parameters such as font, size and color exposed for editing. Octavius's quick styles can be partial by design, but their thumbnails and applied values must agree, and users need a clear distinction between a partial treatment and a complete preset.

**Proposed fix scope:** Correct the exact preview/apply pairs in `panels/components/text-section.tsx`, make the intended parameter set explicit for each quick style, and batch updates where one click currently sends several property commands. Audit caption template definitions and `caption-template-apply.ts` separately, then compare canonical clip details to preview and export typography at one fixed frame before changing Rust typography rendering. No source edit made.

**User report:** The text/caption editing options (Effect Controls → Text/Subtitle
panels) are doubted. How it is supposed to work: caption/text **presets** were created
and are directly linked to these editing options — all text/subtitle controls are
connected, so applying a preset should update these options accordingly, and the
result should look the way the preset intends. In practice the preset result looks
wrong / not as intended. Task: thorough investigation **with appropriate data backing**
of whether the controls are actually connected end-to-end, because appropriate outputs
are not being obtained.

**Evidence:** user screenshots — Text panel with Text Box ("New Text", on-timeline
"T1" text clip, "New Text" rendered in Program Monitor), Font Inter, Weight 400,
Face Regular, Size 80 px; Presets: TITLE, Heading, Subtitle, Body, IMPACT, Elegant;
Treatments: Bold White, UPPERCASE, Glow Border, Yellow Highlight, Red Border; Format:
B/I, U/S, Align, Case "As Typed"; Colors: Fill `#ffffff`. Second crop: Size 88 px,
Transform, Layout (Mode: Break, Break: Centre, Isolate Power Word on, Balance Lines on,
Power Size 50%), Format Case "uppercase", Colors Fill `#FFFFFF`, Gradient/Background
off, Effects (Text Shadow/Glow/Stroke off), CLIP INFO.

**Investigation needed (data-backed, end-to-end):**

- For at least one preset per category: preset definition → which control values it
  sets → clip/text state after application → preview render → export render.
  Record actual values at each hop; find where the chain breaks (preset not writing,
  controls not bound, state not reaching renderer, or renderer ignoring fields).
- Check screenshot-visible fields specifically: Size (80 vs 88 px after preset),
  Case (As Typed vs uppercase), Fill, Face/Weight — do displayed control values match
  rendered output?
- Win condition: applying a preset deterministically sets the documented controls and
  preview/export match the preset's intended look.

---

## Issue 9 — Sequence Settings updation doubtful (FPS / resolution / aspect)

**Status (current source): Code-confirmed propagation paths; reference-checked; no 30→60 fps or geometry output measurement after user stopped computer interaction.**

**Current path:** Apply in `SequenceSettingsDialog` validates a rational frame rate, dimensions and pixel aspect, then dispatches one `SET_SEQUENCE_SETTINGS` command; Cancel dispatches nothing and the dialog says clip positions/durations are preserved ([`sequence-settings-dialog.tsx:63-114`](../apps/editor-ui/src/features/editor/settings/sequence-settings-dialog.tsx)). TypeScript updates root sequence canvas/fps/timebase/pixel aspect ([`reducer.ts:1665-1683`](../apps/editor-ui/src/features/editor/engine/engine-core/reducer.ts)); the Rust mirror updates the same fields ([`reduce.rs:512-537`](../rust/engine/crates/octavius-core/src/reducer/reduce.rs)). The timeline ruler subscribes to `selectFps` and formats tick labels with it ([`ruler.tsx:51-58,157,228`](../apps/editor-ui/src/features/editor/timeline/ruler.tsx)); the Program Monitor scene uses `selectCanvasSize` ([`scene.tsx:73`](../apps/editor-ui/src/features/editor/scene/scene.tsx)); export snapshots take root sequence width/height and exact rational fps to compute frame count ([`snapshot.ts:90-115`](../apps/editor-ui/src/features/editor/render/export/snapshot.ts)). So the questioned fields are wired into those consumers in current source. The ruler's horizontal scale is milliseconds per pixel, so changing fps need not change the spacing of one-second ticks; it changes frame/timecode conversion. The current source preserves clip millisecond positions through a frame-rate change, which may shift their frame indices after rounding.

**Professional reference:** [Premiere's Sequence Settings guide](https://helpx.adobe.com/premiere/desktop/edit-projects/change-clip-sequence/change-sequence-settings.html) allows editing frame size and timebase on existing sequences; its [settings reference](https://helpx.adobe.com/premiere/desktop/edit-projects/change-clip-sequence/sequence-settings-reference.html) distinguishes sequence frame size, pixel aspect and preview settings. [Final Cut Pro's guide](https://support.apple.com/en-tm/guide/final-cut-pro/ver3363b44e/mac) warns that changing frame rate may shift edit points; its [project settings page](https://support.apple.com/en-bh/guide/final-cut-pro/ver1b946a4ff/12.4/mac/26.6) says frame rate cannot change unless the timeline is empty. [Resolve's beginner guide](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-18-Beginners-Guide.pdf?_v=1678777212000#page=276) likewise restricts changing timeline frame rate after clips exist. Thus Octavius's editable populated-timeline fps is a deliberate but potentially surprising contract; it needs a clear policy for retiming/rounding, not an assumed immediate visual scale change.

**Gap and fix scope:** Source wiring contradicts a claim that the dialog is merely display-only, but source cannot prove frame-exact preview/export or pixel-aspect display. Specify whether clip boundaries stay at absolute milliseconds or frame numbers, warn about rounding on populated timelines, and audit pixel aspect application in preview and export. Candidate files: `sequence-settings-dialog.tsx`, `engine-core/reducer.ts`, native `reduce.rs`, ruler, scene and export snapshot. No source edit made.

**User report:** Highly doubtful about Sequence Settings updation. If sequence settings
are updated, does the timeline/time scale switch appropriately? Example given: set a
60 FPS timeline — does the time scale update according to that? Same doubt for aspect
ratio and resolution: does the preview support a sudden sequence change?

**Evidence:** user screenshots of the Sequence Settings area (first message set).
Specific dialog values from those screenshots to be re-confirmed during investigation.

**Investigation needed (data-backed):**

- Change FPS (e.g. 30 → 60): verify ruler ticks/timecode, clip durations in frames,
  playhead stepping, sequence duration readout, and export frame rate/duration.
- Change resolution and aspect ratio: verify Program Monitor canvas size/aspect,
  clip fit/scale behavior, preview render dimensions, and export dimensions.
- Check whether sequence fps/resolution/width/height are the single source of truth
  for timeline and preview, or whether parts keep stale initial-project values.
- Win condition: after a settings change, timeline scale, preview geometry, and export
  all reflect the new sequence settings without restart/reopen tricks.

## Issue 10 — Navbar menu options doubted

**Status (current source): Menu catalogue/handler audit code-confirmed and reference-checked; shortcuts and effects not live-tested after user stopped computer interaction.** The photographed menu is the merged `menu-bar.tsx` base plus `menu-adoption/catalog.ts`, not just the base list ([`menu-bar.tsx:1158-1169`](../apps/editor-ui/src/features/editor/menu-bar.tsx), [`catalog.ts:47-220`](../apps/editor-ui/src/features/editor/menu-adoption/catalog.ts)).

**Concrete source results, data before conclusion:** `File → Save a Copy` calls the same native save-picker and `octavius_project_save` as Save As ([`useMenuAdoptions.tsx:136-147`](../apps/editor-ui/src/features/editor/menu-adoption/useMenuAdoptions.tsx)); native `save_project_to_path_async` then sets `current_project_path` to that chosen path ([`project.rs:148-174`](../apps/desktop/src-tauri/src/commands/project.rs)). Thus it writes a copy but **also switches the current project's subsequent Save destination**. A conventional Save a Copy should leave the current project association unchanged. `File → Get Media File Properties` displays only clip name/type/track/duration in a notice, without reading source codec, dimensions, rate or file metadata ([`useMenuAdoptions.tsx:153-157`](../apps/editor-ui/src/features/editor/menu-adoption/useMenuAdoptions.tsx)). `Clip → Speed/Duration` is wired through the adopted row to a numeric speed prompt and `setPlaybackRate` ([`useMenuAdoptions.tsx:211-219`](../apps/editor-ui/src/features/editor/menu-adoption/useMenuAdoptions.tsx)); the older base handler's notice at `menu-bar.tsx:822-824` is replaced and should not be treated as the active behavior. `Sequence → Add Edit`/All Tracks creates split commands, `Extract` uses ripple-delete, `Lift` is explicitly disabled due absent safe range-edit command, and `Render Previews In-to-Out` reaches the native cache path described under Issue 5 ([`actions.ts:44-71`](../apps/editor-ui/src/features/editor/menu-adoption/actions.ts), [`catalog.ts:172-209`](../apps/editor-ui/src/features/editor/menu-adoption/catalog.ts)). `Clip → Scale to Frame Size` uses **cover**, `Fit` uses **contain**, and `Fill` uses cover with a centering offset ([`actions.ts:142-169`](../apps/editor-ui/src/features/editor/menu-adoption/actions.ts)); the distinction between Scale and Fill is consequently unclear and needs geometry review. `Markers → Previous` calls `goToPreviousMarker()` **twice** per click, a definite miswire that can skip one marker ([`menu-bar.tsx:1045-1048`](../apps/editor-ui/src/features/editor/menu-bar.tsx)). Disabled entries include `Lift` and base `Remove Edit`; other photographed rows have capability gates, not necessarily permanent dead states ([`catalog.ts:47-220`](../apps/editor-ui/src/features/editor/menu-adoption/catalog.ts)). The `shortcut` string is display metadata in the menu row; the code shown here does not by itself prove the keybinding exists. Core editing actions dispatch to the TypeScript engine and native mirror; save and preview-render have dedicated Tauri IPC. Most menu items do not directly enter the export renderer.

**Professional reference:** [Premiere's default shortcut table](https://helpx.adobe.com/premiere/desktop/get-started/keyboard-shortcuts/default-keyboard-shortcuts.html) defines Add Edit `Ctrl+K`, Add Edit to All Tracks `Ctrl+Shift+K`, Render Effects In to Out `Enter`, Speed/Duration `Ctrl+R`, and separate Lift/Extract operations. [Adobe's render guide](https://helpx.adobe.com/si/premiere/desktop/render-and-export/render-sequences-for-playback/render-a-section-of-a-sequence.html) clarifies the Enter command renders red sections, whereas Render In to Out also includes yellow; Octavius labels Enter as Render Previews In-to-Out, so its scope must be judged against its own label. [Final Cut Pro's command-set guide](https://support.apple.com/en-kz/guide/final-cut-pro/ver761c9236/12.4/mac/26.6) and [Resolve's keyboard customization guide](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveReferenceManual.pdf#page=122) show that displayed shortcuts should be tied to real, discoverable commands; they do not require Premiere's exact key map.

**Fix scope:** Split native Save Copy from Save As so it does not update `current_project_path`; replace the properties toast with actual media metadata or relabel it; remove the duplicate Previous Marker call; verify Scale/Fit/Fill math against image geometry; audit each adopted `shortcut` against the registered keyboard handlers and grey out any unsupported operation. Relevant files: `menu-adoption/useMenuAdoptions.tsx`, `menu-adoption/actions.ts`, `menu-bar.tsx`, `commands/project.rs`, shortcut registry. No source edit made.

**User report:** Highly doubtful about the navbar (menu bar) options — it feels like
they will not handle their job appropriately. Photos provided of each menu.

**Evidence (user screenshots, enabled state as photographed):**

- **File:** New ▸, Open Project… (Ctrl+O), Open Recent ▸, Save (Ctrl+S), Save As…,
  Save a Copy… (Ctrl+Alt+S), Save All, Import… (Ctrl+I), Export ▸,
  Export Interchange ▸, Get Media File Properties for Selection… (Ctrl+Shift+H),
  Project Settings… enabled. Greyed: Open Production…, Open Team Project…, Close,
  Close Project, Close All Projects, Save as Template…, Revert, Link Media,
  Make Offline, Import Recent File.
- **Edit:** Undo (Ctrl+Z), Redo (Ctrl+Shift+Z), Cut (Ctrl+X), Copy (Ctrl+C),
  Paste (Ctrl+V), Remove Attributes…, Clear (Delete), Ripple Delete (Shift+Delete),
  Select All Matching, Find Next, Duplicate (Ctrl+Shift+/), Select All (Ctrl+A),
  Deselect All (Ctrl+Shift+A), Mark In (Shift+I), Mark Out (Shift+O),
  Clear In and Out (Shift+P), Find (Ctrl+F), Preferences… (Ctrl+,) enabled.
  Greyed: Paste Insert, Paste Attributes…
- **Clip:** Rename…, Speed/Duration… (Ctrl+R), Time Interpolation ▸, Enable ✓,
  Label ▸, Add Track…, Scale to Frame Size, Fit to Frame, Fill Frame enabled.
  Greyed: Unlink (Ctrl+Shift+L), Make Subclip… (Ctrl+U), Link (Ctrl+L), Nest…,
  Audio Gain… (G), Extract Audio, Rotoscope Subject…
- **Sequence:** Sequence Settings…, Add Edit (Ctrl+K), Add Edit to All Tracks
  (Ctrl+Shift+K), Extract, Go to Gap ▸, Add Tracks…, Delete Tracks…,
  Render Previews In-to-Out (Enter), Cancel Preview Render,
  Snap in Timeline ✓ (S), Apply Video Transition… (Ctrl+D) enabled.
  Greyed: Lift, Close Gap, Remove Edit, Remove All Edits.
- **Markers:** Add Marker (M), Mark Clip (X), Mark Selection (/),
  Add Range Marker (Ctrl+Shift+M) enabled. Greyed: Clear In, Clear Out, Go to In,
  Go to Out, Clear Selected Marker (Alt+M), Clear All Markers,
  Add Chapter Marker…, Go To Next Marker (Shift+M), Go To Previous Marker (Ctrl+Shift+M),
  Edit Marker, Delete Selected Marker (Delete).

**Cross-links to other issues:** Sequence → Render Previews In-to-Out is the entry
point for Issue 5 (pre-bake); Sequence → Add/Delete Tracks relates to Issue 2;
Edit → Mark In/Out relates to Issue 5; menu shortcuts relate to the intermittency
in Issues 1 and 6.

**Investigation needed:**

- Per-item audit: handler exists? Dispatch path (frontend state and/or native IPC)?
  Enabled-state logic — legitimately contextual, or permanently dead?
- Spot-test high-value items in the live app and record actual effect vs menu label:
  Add Edit / Add Edit to All Tracks, Lift, Extract, Render Previews In-to-Out,
  Speed/Duration, Scale to Frame Size / Fit to Frame / Fill Frame, Undo/Redo,
  Mark In/Out, Add Marker family, Save a Copy, Get Media File Properties.
- Verify photographed shortcuts actually fire (and whether focus/intermittency from
  Issues 1/6 affects them).
- Win condition: every enabled item performs its labelled job; every greyed item is
  greyed for a correct contextual reason; dead items are listed explicitly.

---

## Issue 11 — Export speed slow; export settings (format/codec) fidelity doubted

**Status (current source): Config/encoder path and two concrete UI-contract gaps code-confirmed; professional reference checked; export-speed and requested-setting fidelity unmeasured after user stopped computer interaction.** The handoff's valid five-second H.264 MP4 proves only that one simple path encoded; it does not establish 4K speed, preset correctness or bitrate fidelity.

**Current path and data:** Export presets and saved presets update a canonical `ExportConfiguration` and are coerced against shell-reported capabilities ([`export-presets.ts:84-186`](../apps/editor-ui/src/features/editor/render/export/export-presets.ts), [`use-export-workspace.ts:115-129,174-211`](../apps/editor-ui/src/features/editor/export-workspace/use-export-workspace.ts)). The workspace passes the entire config, exact rational frame rate, dimensions, container, codec and audio codec to `octavius_export_start` ([`export-client.ts:121-156`](../apps/editor-ui/src/features/editor/export-workspace/export-client.ts), [`use-export-workspace.ts:213-238`](../apps/editor-ui/src/features/editor/export-workspace/use-export-workspace.ts)). The native runtime builds an encoder request with profile, level, CBR/VBR/CQ, target/max bitrate, buffer and GOP ([`pipeline.rs:745-770`](../rust/export/crates/runtime/src/pipeline.rs)); the native H.264 adapter maps profile, level, rate mode and bitrate to its encoder ([`adapter.rs:135-165`](../rust/export/crates/h264-backend/src/adapter.rs)). The FFmpeg/muxer path maps CBR/VBR to `-b:v`, `-minrate`, `-maxrate` and `-bufsize` ([`rate_control.rs:145-185`](../rust/export/crates/muxer/src/rate_control.rs)). Thus these controls are more than labels, but actual output equality still requires ffprobe. Two source-level gaps are concrete: (1) `Queue` and `Export` both immediately call `startExport(args)`; `Queue` merely opens the queue panel afterward, so it does not defer rendering ([`use-export-workspace.ts:213-238`](../apps/editor-ui/src/features/editor/export-workspace/use-export-workspace.ts)). (2) The native H.264 adapter receives `buffer_kb` but does not use it in `build_config`, so the Buffer Size UI is ineffective on that backend ([`adapter.rs:135-165`](../rust/export/crates/h264-backend/src/adapter.rs)); the FFmpeg path does use it. Estimated size is explicitly approximate for VBR/CQ, with VBR using a 70% target + 30% max heuristic, not an encoder promise ([`estimate.ts:56-91`](../apps/editor-ui/src/features/editor/export-workspace/estimate.ts)). The diagnostic launch set `OCTAVIUS_HWACCEL=none`, so no comparative export-speed conclusion can be drawn from it.

**Professional reference:** [Adobe's export settings guide](https://helpx.adobe.com/premiere/desktop/render-and-export/export-files/overview-of-export-settings.html) defines Format/Codec, CBR/VBR, Target and Maximum Bitrate as encoder settings; [Adobe's encoding guide](https://helpx.adobe.com/premiere/desktop/render-and-export/export-files/video-encoding-settings.html) distinguishes hardware from software encoding and notes hardware availability depends on settings. [Resolve's Deliver page manual](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveReferenceManual.pdf#page=49) explicitly separates adding jobs to a render queue from rendering them and lets each job have its own settings. [Final Cut Pro's export destination guide](https://support.apple.com/en-eg/guide/final-cut-pro/ver13664388c/mac) makes codec/format choices destination-dependent. The Octavius capability-filtered format list follows that general model; the immediate Queue execution does not match a deferred render queue.

**Fix scope:** Separate enqueue from start in `use-export-workspace.ts`/native export jobs; either wire `buffer_kb` into native H.264 rate control or mark the field unavailable for that backend. Later verify one short clip per offered container/codec with ffprobe for codec, dimensions, rational fps, duration, profile and bitrate, and profile software versus hardware export on identical material before optimizing speed. No source edit made.

**User report:** The handling of export speed is on the lower side — not that fast.
Also the export sequence/settings: is it able to export the way we want? Is it able to
implement all the export settings — video formats or the codec?

**Evidence:** user observation from use, plus user screenshot of the full Export
workspace (2026-12-12). In this diag session, a 5-second 1920×1080 solid-matte export
produced a valid H.264 MP4 (pixel-verified), but export speed and settings fidelity
were not measured/checked against requested settings.

**Export workspace as photographed (all of this is in question):**

- Presets list: Custom, YouTube, Instagram / Reels, TikTok, Vimeo, Broadcast,
  Archive / Master, Saved Presets ▸; "+ New Preset" button.
- Tabs: Video (active), Audio, Color, Advanced.
- Video → Format: MP4; Codec: H.264 / AVC; Profile: High; Level: 4.2.
- Video → Output: Resolution 1080 × 1920 (9:16) with lock icon; Frame Rate 30 fps.
- Video → Bitrate: Rate Control CBR / VBR (selected) / CQ; Target Bitrate 16 Mbps;
  Max Bitrate 24 Mbps; Buffer Size 32000 Kb.
- Footer: Estimated size ~23.1 MB; Duration 00:00:10.00; Queue and Export buttons.
- Center preview: black with "Waiting for the native renderer…"; timeline summary
  reads 1080 × 1920 source timeline, 30 fps (9:16), Stereo · — kHz, 00:00:10.00.

**Investigation additions from this screenshot:**

- Each preset (YouTube, Instagram/Reels, TikTok, Vimeo, Broadcast, Archive/Master):
  does selecting it actually set resolution/codec/profile/bitrate correctly?
- Format / Codec / Profile / Level dropdowns: do changes reach the native encoder
  arguments, or are they display-only?
- Rate Control (CBR/VBR/CQ) + Target/Max/Buffer: verify against actual encoded
  bitrate and file size (ffprobe), and against the ~23.1 MB estimate shown.
- Audio, Color, Advanced tabs: same wiring audit (not photographed yet).
- Queue vs Export: queue behavior, and speed of each path.
- "Waiting for the native renderer…" preview state: when does the export preview
  become ready, and does it affect perceived export speed?

**Investigation variables to control:**

- The diag runtime launches set `OCTAVIUS_HWACCEL=none` (software decode), which
  directly affects both preview and export speed. Speed must be measured with and
  without hardware acceleration before concluding the exporter itself is slow.
- Machine context: 8 GB RAM, GTX 1650 available; parallel rustc jobs are capped
  (`.cargo/config` jobs=1), and concurrent app instances would distort timings.

**Investigation needed (data-backed):**

- Timed exports of a fixed short timeline; record wall-clock time, settings chosen,
  and peak memory. Compare software vs hardware accel paths.
- Settings fidelity: export with deliberately varied settings (format/container,
  codec, resolution, frame rate) and probe outputs (ffprobe) — codec name, width/height,
  fps, duration must match what was requested in the export dialog/sequence settings.
- Check which export-dialog controls are wired to the native exporter vs ignored/defaulted.
- Win condition: export speed measured and bottlenecks identified (decode, effects,
  encode, or settings path); every offered format/codec setting either works as
  labelled or is explicitly listed as not implemented.

---

## Agent observations during the same session (not user-reported defects)

- **Save As first attempt timed out** in the diag desktop app:
  `Native command "octavius_project_io_begin" timed out after 60000ms`.
  Immediate retry succeeded ("Project saved (251811 bytes)"). One-off stall;
  root cause unknown; UI→native save path can stall >60s under load. Recorded
  here so it is not forgotten; needs correlation if it recurs.
- **Preview decode timeouts** repeating during 4K playback testing (see Issue 1):
  `GStreamer stream read timed out … fallback=create_blank_texture`, with repeated
  resource-governor reclamation. May also relate to Issue 6 intermittency.
- **Program Monitor overlay label:** a tiny dark label at the bottom edge of the
  Program Monitor (circled by user in screenshot) is preview-only; pixel-checked
  absent from exported frame at the same position. Cosmetic monitor overlay,
  not an export defect.
- **Shared preview-cache index changed before this session** (2026-12-12 17:18,
  unidentified run): recorded hash `5551C9F6…` → `76E6B29F…` (same size).
  Original UAT project hash `8814C4F0…` unchanged throughout. Isolated diag runs
  afterwards did not change the real index (verified repeatedly).

## Session context for future examination

- Runtime path used for this session: Tauri dev shell serving a production build
  (`next start`, port 3212) from `codex/phase2b-color-matte` @ `188b9d771`
  (code = Phase 2B commit `9b3701d`). Installed-bundle verification remains separate.
- Phase 2A (Project Name) and Phase 2B (Color Matte) both passed desktop runtime
  verification in this session (see chat report 2026-12-12); details in
  `docs/PHASE_2_DESKTOP_RUNTIME_ATTEMPT.md` lineage.
- This file is the tracking artifact for Issues 1–11. Update status per issue as
  investigation proceeds; do not delete issues — mark outcomes.

## Handoff to Codex — investigation driver (2026-12-12)

**Decision (user):** Codex drives the investigation of Issues 1–11, because Codex can
browse/web-search and aggregate, and the user wants each issue compared against exact
professional-editor reference behavior/data (Adobe Premiere Pro, DaVinci Resolve,
Final Cut Pro). OpenCode session: paused after setting up runtime + this tracker.
Codex may also **add a small number of additional issues** it identifies during
comparison, appended in the same format (user report vs reference behavior kept distinct).

**Investigate against current source only.** The installed/old EXE predates current
code and settings changes; findings against it are invalid. Current source of truth
for this workstream: this worktree (`codex/phase2b-color-matte` @ `188b9d771`,
code = Phase 2B `9b3701d`). Do not use the main checkout (`chore/batch-457-commits`)
for these issues — it lacks the Phase 2B media-drop/color changes in its tree.

**Proven runtime recipe (OpenCode, 2026-12-12 — reuse this, do not reinvent):**

1. Worktree `node_modules` junction was replaced with a real install
   (`pnpm install --frozen-lockfile`, lockfile unchanged). Turbopack panics on the
   old junction; **webpack production build is proven**:
   `tsc -p ../../connector/tsconfig.json` then `next build --webpack`
   (env: `NEXT_TELEMETRY_DISABLED=1`, `NODE_OPTIONS=--max-old-space-size=2560`),
   then assemble `out/` exactly as `apps/editor-ui/scripts/build-tauri.mjs` does.
   Build ≈ 74 s compile + 55 s TypeScript on this 8 GB machine.
2. Launch (from `apps/desktop`): `pnpm exec tauri dev --config
   C:\Users\jishu\.codex\diagnostics\octavius-phase2-20261212\tauri.phase2prod.conf.json`
   (identifier `studio.octavius.editor.phase2diag20261212`, devUrl port 3212 whose
   `beforeDevCommand` runs `next start` on the production build — **no live dev
   compile**, which OOMs; see `docs/PHASE_2_DESKTOP_RUNTIME_ATTEMPT.md`).
3. Required env for launch: `LIBCLANG_PATH` from the project's own resolver
   (`apps/desktop/scripts/libclang-path.mjs` → currently
   `…\AppData\Roaming\Python\Python312\site-packages\clang\native`; stale Temp paths
   fail bindgen); PATH prepended with GStreamer SDK `bin`
   (`…\Programs\gstreamer\1.0\msvc_x86_64\bin`, else `STATUS_DLL_NOT_FOUND`) and
   `%USERPROFILE%\.cargo\bin` (else tauri CLI cannot find cargo via Start-Process);
   `OCTAVIUS_HWACCEL=none` (note: affects preview/export speed — control for Issue 11);
   telemetry off. `.cargo/config` already caps cargo jobs=1;
   `CARGO_TARGET_DIR=D:\octavius-tauri-target`. First shell link ≈ 2–4 min.
4. Isolation truths (verified): preview cache, WebView2 profile, and TEMP follow env
   redirection into the diag root; **Tauri app-data does NOT follow `APPDATA`** — it
   resolves by known-folder + identifier to
   `%APPDATA%\studio.octavius.editor.phase2diag20261212\` (separate folder; original
   profile untouched). Verify the real shared-cache hash before and after every run.
5. Baselines at handoff: original UAT project SHA-256
   `8814C4F0…FDD0CA5` (must never change); real shared preview-cache index currently
   `76E6B29F…EB96C4` (changed 17:18 by an unidentified pre-handoff run from the
   recorded `5551C9F6…`; size unchanged; diag runs did not change it afterwards).
6. Live evidence already captured: repeated GStreamer decode timeouts + resource
   governor pressure during 4K playback (Issue 1/6 hypotheses); one 60 s Save As IPC
   timeout followed by successful retry (see agent observations). Logs from the
   proven runs are in the diag dir (`tauri-prod*.log`).

**Per-issue investigation standard (user requirement):** for each issue — (a) reproduce
on current source, (b) gather data (values, logs, file hashes, pixel/probe output),
(c) record the professional-editor reference behavior with sources (Premiere Pro /
DaVinci Resolve / Final Cut), (d) state gap precisely, (e) propose fix scope.
Update this file's status per issue. No source modifications without user approval
per issue, unless the user directs otherwise in the Codex session.
