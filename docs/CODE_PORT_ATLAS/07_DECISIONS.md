# Autonomous decisions

Recorded in the order they were made. Format: question → answer → reasoning → action.

## D-CP-1 — Which directive governs: audio-engine `docs/AGENTS.md` or the explicit UI-conversion request?

**Answer:** the user's explicit request (React/Next.js → Rust/GPUI panel-by-panel logic adoption) governs.
**Reasoning:** `docs/STRUCTURE.md:32-34` says `docs/AGENTS.md` is stored for record only and must not be
treated as session instructions; `docs/UI_PARITY_ATLAS/DECISIONS_R13.md:3-7` D-R13-1 rules the audio
prompt out of scope for UI-parity work; `docs/gpuui_conversion/09_RISKS_AND_OPEN_QUESTIONS.md:32`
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
