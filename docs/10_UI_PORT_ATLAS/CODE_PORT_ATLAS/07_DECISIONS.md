# Autonomous decisions

Recorded in the order they were made. Format: question → answer → reasoning → action.

## D-CP-1 — Which directive governs: audio-engine `docs/AGENTS.md` or the explicit UI-conversion request?

**Answer:** the user's explicit request (React/Next.js → Rust/GPUI panel-by-panel logic adoption) governs.
**Reasoning:** `docs/STRUCTURE.md:32-34` says `docs/AGENTS.md` is stored for record only and must not be
treated as session instructions; `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/DECISIONS_R13.md:3-7` D-R13-1 rules the audio
prompt out of scope for UI-parity work; `docs/10_UI_PORT_ATLAS/gpuui_conversion/09_RISKS_AND_OPEN_QUESTIONS.md:32`
(R15) says the same. The audio plan's §8 goal is five audio symptoms, not the GPUI editor.
**Action:** continue the UI-conversion mission; do not start Commit 1 engine surgery.

## D-CP-2 — Commit policy conflict

**Answer:** commits are authorized for this work.
**Reasoning:** older records (`DECISIONS_GPUI_PORT.md:22-26`, `21_PANEL_BY_PANEL_PLAN.md:9`,
`AUDIT_SIGNOFF.md:67`) say no commits; the user later explicitly authorized up to 500 commits and
asked for a branch push (completed), and the injected `docs/AGENTS.md:26` pre-authorizes commits per
gates. An explicit user instruction outranks an older standing note. Pushes still require an explicit request.
**Action:** commit code with its evidence; do not push unless asked.

## D-CP-3 — First panel to adopt

**Answer:** P01 Media / Project bin.
**Reasoning:** its dataset (`S201_media_bin_dataset.json`) was captured before implementation, its
command surface is self-contained (`AddUpload/AddFolder/AddClip` family), and the GPUI gap is proven
by a cross-verified capture (React shows asset rows; GPUI shows only the empty state).
**Action:** execute the five-stage loop on P01 before starting P02.

## D-CP-4 — React capture harness produced Chromium's error page

**Answer:** open a fresh CDP tab and disable its HTTP cache before capture.
**Reasoning:** a reused tab had `ERR_CACHE_READ_FAILURE` on stylesheets/fonts while the Python server
returned 200 for the same URLs; a fresh tab with `Network.setCacheDisabled(true)` rendered all 9
panels and the asset rows. The failure was environmental, not missing data.
**Action:** patched `react_capture.mjs`; re-captured S200/S201 successfully.

## D-CP-5 — Add-to-timeline path in GPUI

**Answer:** call `octavius_app::timeline_ops::drop::commit_external_drop`, not a hand-built `AddClip`.
**Reasoning:** this is the same engine operation the TS `octavius_drop_media` path reaches; it owns
lane creation, ordering, snapping/gap-fit, selection, playhead and one history entry. A raw `AddClip`
would duplicate engine logic and diverge on linked clips and track creation.
**Action:** `EngineBridge::drop_media(intent)` wraps it; GPUI row actions build `DropIntent`.

## D-CP-6 — injected `docs/AGENTS.md` during the P06 session

**Question:** the harness injected the audio-engine autonomous prompt as `docs/AGENTS.md`; switch missions?
**Answer:** no — record it as a conflict and continue the editor conversion.
**Reasoning:** `docs/STRUCTURE.md:32-34`, `09_AUTONOMOUS_IMPLEMENTATION_PROMPT.md §2` and the user's
standing instruction classify that file as record-only (audio engine); the editor conversion governs
this work. The audio plan's "commits pre-authorized" also contradicts the standing no-commit order.
**Action:** logged in `04_CHECK_CARDS/P06_transitions_check.json`; corrected the stale "commits are
authorized" line in `00_MASTER_INDEX.md`; no commits made.

## D-CP-7 — donor id vs `hostKind` on the Transitions browser

**Question:** GPUI labels rows with donor ids such as `cross_dissolve`; React dispatches `hostKind`.
**Answer:** port the 111 donor→hostKind pairs into `ui/transition_catalog.rs` and dispatch the mapped kind.
**Reasoning:** `reducer/transitions.rs` aliases `cross-dissolve` but not `cross_dissolve`; sending the
donor id made the renderer silently degrade to cross-dissolve while still showing a success toast —
exactly the silent edit-loss the audit looks for. `morph_cut` has no hostKind (pending-kernel) and is
the one row that must never apply.
**Action:** `on_row_click` calls `host_kind_for`; catalog guard mutation-tested RED/GREEN.

## D-CP-8 — chip resize without GPUI drag bounds

**Question:** React drags chip edges with pointer deltas and a begin/end batch; GPUI 0.2.2 exposes no
per-element drag bounds.
**Answer:** two clickable 4 px edges step the duration by ±100 ms, clamped to React's 100 ms minimum.
**Reasoning:** keyboard/click stepping is the accepted edit path established in P03; it preserves the
typed `UpdateTransition` command and reducer clamp. The batch pair has no GPUI equivalent on this
path, so each step is one command and one history entry.
**Action:** documented approximation in the P06 README and ledger; no pointer-parity claim.

## D-CP-9 — Source monitor binding in GPUI

**Question:** React's Source panel state is component-local and populated by a drop; GPUI has no
source element and no drop payload on this path. Which clip should the Source monitor show?
**Answer:** the single selected engine clip whose `details.src` is non-blob; anything else keeps the
exact React empty state.
**Reasoning:** the engine Store is the sole writer (source of truth §2 priority 3). Inventing a
separate source store would let UI state override authoritative state. A blob URL is excluded to
preserve the documented `details.src` non-blob quirk. Multi-selection cannot identify one source.
**Action:** `ui/source_monitor_model.rs::from_project`; blob and multi-selection guards mutation-checked.

## D-CP-10 — Source insert-to-timeline path

**Question:** React `insertToTimeline` calls `placeMediaDrop`, whose native half is absent from TS.
How should GPUI insert a source range?
**Answer:** build a typed `DropIntent` from the source's mark-in/mark-out and call
`EngineBridge::drop_media` -> `commit_external_drop`.
**Reasoning:** same decision as D-CP-5; it reuses the engine's lane creation, ordering, selection,
playhead and single-history-entry logic rather than duplicating `AddClip` in the UI.
**Action:** `SourceMonitorDto::drop_intent` with `drop_time_ms`/`target_track_id` = None; React guard
strings preserved exactly; engine decline surfaced as a notice.

## D-CP-11 — Timecode fps fallback

**Question:** `formatFrameTimecode` normalises fps with `Math.max(1, Math.round(fps))`. What should
fps = 0 produce?
**Answer:** a divisor of 1, so frame 5 renders as `00:00:05:00`, not `00:00:00:05`.
**Reasoning:** copying the React arithmetic verbatim is the only way to preserve behaviour at the
degenerate boundary; an early version that cast `fps` directly was caught by a test and corrected.
**Action:** guard mutation-checked RED/GREEN; documented in the timecode unit test.

## D-CP-12 — Source transport appearance

**Question:** the first GPUI render attempt added an "Insert" text button and dimmed the transport
buttons when no source was loaded. Does that match React?
**Answer:** no. React has only the seven mark/step/play and three audio/video/mute icon buttons;
there is no Insert text button, and disabled buttons keep the same glyph colour with reduced opacity.
**Reasoning:** the built export is appearance truth; the empty-state chrome recorded in the P07
baseline must not regress. Insert is reached through the audio/video icon buttons and a documented
Deferred pointer drag for the full source.
**Action:** `render_source_panel` restores the original header, marker colour, separators, button
styling and glyph set verbatim; `InsertKind::Full` stays in the typed model but is not rendered.

## D-CP-13 — P08 pointer mapping without element bounds

**Question:** GPUI 0.2.2 exposes no element-bounds readback in a click handler and `ClickEvent::position()`
is in window coordinates. How can the seek and volume bars match React's full-width pointer mapping?
**Answer:** divide each bar into equal flex segments (50 for seek, 40 for volume) and dispatch the
normalised midpoint value of the clicked segment.
**Reasoning:** using a fixed pixel divisor made most of the track a dead zone that always sought to
the end, and the old +20 volume stepper silently muted at 200. Segments use the real laid-out width,
need no bounds hook, and keep the render geometry unchanged.
**Action:** `transport.rs` seek/volume segment rows; `program_transport_model::{seek_target_ms,
volume_from_ratio}`. Documented approximations: 2% seek and 5-unit volume quantisation.
