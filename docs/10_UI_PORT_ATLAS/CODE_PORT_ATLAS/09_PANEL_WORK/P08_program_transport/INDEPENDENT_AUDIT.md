# P08 — Independent audit and remediation

## Verdict

Initial audit: **FAIL** (1 high, 1 medium, 1 low). All three findings were remediated; the affected
guards were mutation-checked RED→GREEN.

## Findings

| # | Severity | Finding | Remediation |
|---|---|---|---|
| 1 | HIGH | `last_nonzero_volume` was updated only when `apply_volume` was clicked, so an external volume change (timeline/Effect Controls) or a no-op click left a stale cache; unmute silently wrote the wrong percent. | `program_transport_model::remembered_volume(current, previous)` mirrors React's render-time ref update; `render` refreshes it from engine-derived volume every frame; `apply_volume` no longer mutates it. Two unit tests cover tracking. |
| 2 | MEDIUM | Click-to-seek divided window coordinates by a fixed 120 px, making ~92% of the track a dead zone that always jumped to the end. | Replaced with 50 equal flex segments spanning the full visible track; each dispatches `seek_target_ms((i+0.5)/50, total)`. No window-coordinate arithmetic. 2% quantisation is a documented approximation. |
| 3 | LOW | The volume bar was a +20 wrap stepper, not React's absolute 0–200 slider; clicking at 200 silently muted. | Replaced with 40 absolute segments dispatching `volume_from_ratio((i+0.5)/40)`; wrap removed. 5-unit quantisation documented. |

## Housekeeping fixed

- `07_DECISIONS.md` gained ADR D-CP-13 for the segment-based mapping.
- README §7 lists both quantisation approximations.
- All files remain ≤320 lines.

## Residual limitations

Native transport/audio drivers, real preview frames, display-mode/guides/quality/scale bodies,
and GPUI click-driver E2E remain Deferred. Timecode stays pre-existing `MM:SS`.
