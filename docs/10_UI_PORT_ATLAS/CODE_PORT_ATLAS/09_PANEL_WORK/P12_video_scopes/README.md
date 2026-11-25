# P12 — Video scopes (work index)

## 1. Read

`video-scopes-panel/part_01.tsx`, `research/05_SCOPES.md:37-288`, Rust `ui/scopes_model.rs`,
`shell.rs:776-876`, `geometry.rs:51-55`.

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P12_video_scopes_check.json`; `R27_scopes_compare.json`
(React rect `[80,80,600,500]`) and capture `S084_video_scopes_window.png`.

## 3. Implemented

- `ui/scopes_model.rs` (63): exact title, 4-card order/tags, 6 px padding/gap, plus typed
  `card_size(window_w, window_h)` and `card_origin(index, w, h)` for the 2×2 grid.
- The shell overlay keeps the measured floating window and four plainly marked placeholder bodies;
  no fake frame analysis is claimed.

## 4. Verified

`../verify/P12_video_scopes_test.txt` — one mutation RED/GREEN; full suite `156 passed; 0 failed`.

## 5. Compared

Reuses `R27_scopes_compare.json` (indicative only). No chrome geometry changed.

## 6. Independent audit

`INDEPENDENT_AUDIT.md` — analysis bodies Deferred by user decision; chrome contract verified.

## 7. Deferred / limitations

Native frame sampling, waveform/RGB parade/vectorscope/histogram computation and GPU shader scope
rendering are all Deferred; the four cards remain labelled placeholders.
