# Decisions recorded during autonomous R13 execution (2026-11-24)

**D-R13-1 — Conflicting autonomous prompts.**
- *Question:* `docs/AGENTS.md` contains an autonomous prompt for audio-engine latency/effects parity with pre-authorized git commits, while the active user request is the UI-parity loop (volumes 10/11) for the React→GPUI editor. Which is authoritative?
- *Answer:* The user's explicit in-conversation request (UI parity, no commits) is authoritative. The `AGENTS.md` audio prompt is out of scope for this task.
- *Reasoning:* A repo file describing a different subsystem cannot override an explicit, current user instruction. Committing was explicitly not authorized by the user.
- *Proceed:* Recorded here; continued UI-parity loop; no commit/push.

**D-R13-2 — Recursion limit while expanding `#[test]`.**
- *Question:* A 531-line `text_tab.rs` failed `cargo test` with `recursion limit reached while expanding #[test]`.
- *Answer:* Split by responsibility into `text_tab_model.rs` (DTO + strings + tests), `text_tab_sections.rs` (presentational helpers) and `text_tab.rs` (composition).
- *Reasoning:* The file also violated the ≤320-line rule; decomposition fixes both rather than raising the crate recursion limit.
- *Proceed:* New sizes 174 / 280 / 173 lines. `cargo check` and targeted tests green.

**D-R13-3 — `LoadProject` cannot seed the verify fixture.**
- *Question:* The `text_tab` verify state dispatched `LoadProject(create_test_project(...))` but the panel stayed empty.
- *Answer:* `LoadProject` returns `false` in `octavius-core/src/reducer/reduce.rs` ("full replace handled by loader"); the fixture must be loaded by `EngineBridge::new` via `OCTAVIUS_GPUI_DEMO`.
- *Reasoning:* Verified in source. No privileged write path added.
- *Proceed:* Removed the no-op dispatch; capture launched with `OCTAVIUS_GPUI_DEMO=1`.

**D-R13-4 — Capture recorded the wrong window.**
- *Question:* `capture-native.ps1` produced a browser screenshot because `CopyFromScreen` records whatever is topmost over the GPUI window rectangle.
- *Answer:* Use `PrintWindow(hWnd, hdc, 2)` (PW_RENDERFULLCONTENT) as the primary capture path; keep `CopyFromScreen` only as fallback. `SetForegroundWindow` is unreliable under Windows foreground-lock.
- *Reasoning:* PrintWindow renders the target even when occluded; no user process needs to be killed.
- *Proceed:* Patched `verify/capture-native.ps1`; correct GPUI window captured.

**D-R13-5 — GPUI client/layout offset.**
- *Question:* GPUI client capture is 1539×844 while the logical viewport is 1600×900; the right sidebar's right-aligned values fall outside the captured client.
- *Answer:* For the `text_tab` verify state only, widen the right column and add the AI-chat column to push it inward. Record the offset; do not alter production splits.
- *Reasoning:* The crop parity is explicitly indicative/triaging; geometry ≤1 px must be proven from measurement JSON, not from a resampled screenshot.
- *Proceed:* `R13_check.json` and the ledger record the limitation; no `Implemented` claim.

**D-R13-6 — Icon approximation.**
- *Question:* React uses Lucide align icons; GPUI 0.2.2 has no Lucide set.
- *Answer:* Approximate with text glyphs and record the deviation.
- *Reasoning:* GPUI-impossible exactness must be recorded, never claimed.
- *Proceed:* `ALIGN_GLYPHS` in `text_tab_model.rs`; deviation in `R13_check.json`.
