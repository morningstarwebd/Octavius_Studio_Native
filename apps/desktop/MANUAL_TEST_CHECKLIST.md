# Manual side-by-side test — web (localhost:3000) vs Tauri shell (same URL, native window)

> Phase 1 rule: FIRST priority is preserving the exact vis behaviors.
> Do NOT fix, migrate, or rewire anything while testing. Record only.
> The diff report at the bottom decides what gets implemented.

## Setup

- [ ] `pnpm --dir apps/editor-ui dev` → reference UI at http://localhost:3000
- [ ] `pnpm --dir apps/desktop dev` → same UI in the Tauri window
- [ ] Same fixture project loaded in both (same clips, tracks, transitions)
- [ ] Same viewport size (1600×900) for both windows

## A. Playback

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| A1 | Play / pause (space + transport buttons) | | | |
| A2 | Scrub playhead on ruler (drag) | | | |
| A3 | Step frame fwd/back | | | |
| A4 | Playback rate change | | | |
| A5 | Loop mark-in/out region | | | |
| A6 | Audio stays in sync ~10s | | | |
| A7 | Preview transport timecode `MM:SS:mmm\|F:N` | | | |

## B. Timeline edits

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| B1 | Select clip (click), multi-select | | | |
| B2 | Drag clip horizontally (move) | | | |
| B3 | Drag clip across lanes / new-track ghost | | | |
| B4 | Trim left/right edge (incl. shift = full recovery) | | | |
| B5 | Razor split at playhead / at click | | | |
| B6 | Ripple delete | | | |
| B7 | Undo / redo (120-step history) | | | |
| B8 | Zoom slider + fit, scroll/pan | | | |
| B9 | Markers add / drag / seek | | | |
| B10 | Track lock / mute / hide, add / delete track | | | |
| B11 | Copy / cut / paste at playhead | | | |

## C. Transitions

| # | Flow | Web result | Tauri result | Match? |
|---|---|---|---|---|
| C1 | Open transition picker, all entries render | | | |
| C2 | Drag/apply transition onto cut | | | |
| C3 | Bridge renders on timeline + resize handles | | | |
| C4 | Inspector: duration / alignment / easing | | | |
| C5 | Preview plays through transition without flash | | | |
| C6 | Undo removes transition cleanly | | | |

## D. Panels / chrome (visual parity sweep)

| # | Area | Web | Tauri | Match? |
|---|---|---|---|---|
| D1 | Navbar / menubar / toolbars | | | |
| D2 | Source + Project panels | | | |
| D3 | Preview + keyframes | | | |
| D4 | Effect Controls / text / subtitle tabs | | | |
| D5 | Transition panel | | | |
| D6 | Notices / dialogs / shortcuts modal | | | |
| D7 | Panel expand (genie) / fullscreen / resize | | | |

## Diff report (fill AFTER testing — this drives what gets built)

### What's broken (Tauri diverges from web)

| ID | Area | Repro (3 steps max) | Expected (web) | Actual (Tauri) | Screenshot |
|----|------|---------------------|----------------|----------------|------------|
| X1 | | | | | |

### Likely requires native Rust or Tauri API

| ID | Broken item | Native surface needed | Existing crate to reuse | Notes |
|----|-------------|----------------------|-------------------------|-------|
| R1 | e.g. file import via `<input type=file>` | `octavius_pick_media` + `octavius_probe_media` | `octavius-media`, `rfd` | |
| R2 | e.g. export routing | `routeExport` → Tauri command | `ner-*`, `export_manager` | |
| R3 | e.g. project persistence (OPFS/localStorage) | FS + sqlite via Tauri | `persistence_ops` | |

### Verdict

- [ ] Parity holds → proceed to wire read-only bridges (probe/status) first
- [ ] Parity broken → list blockers above, fix shell before any UI wiring
- [ ] Decision: what to implement next (one line):
