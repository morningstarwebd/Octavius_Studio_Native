# N4 Timeline checklist — `timeline/*` + markers + zoom/scroll/snap/drag/trim

Sources: timeline.tsx (2600), header.tsx, track-headers.tsx, ruler.tsx, playhead.tsx,
selection-manager.ts, scroll-sync.ts, clip-clipboard.ts, clip-context-menu.tsx,
context-menu.tsx, add/delete-tracks modals, auto-cut-silence-panel, auto-caption-modal,
preview-cache-bar.tsx, track-preview-lane/manager, decibel-meter, fade-curve,
interactive-waveform, new-track-drop-resolver, controls/*, items/*, timeline-markers.tsx,
use-timeline-events.ts, useRippleDelete.ts.
Destination: `ui/timeline.slint` + interaction module + `timeline.rs` bridge.

- [ ] px-per-ms math; ruler redraw on scrollLeft; lanes/headers/ruler/playhead/cache-bar sharing
- [ ] Snap (magnetic zone/collision/guidelines → boundaries/playhead/markers/edges)
- [ ] Drag/drop, razor/ripple/rolling/slip/slide/rate-stretch; lock/hide/mute
- [ ] 24–72px track resize; zoom slider/log + fit; timecode MM:SS:mmm|F:N
- [ ] Mark-in/out loop/clamp/persist/export-range; markers (10 colors + notes)
- [ ] Waveforms, fade curves, clip labels ≥40px, transition bridges + resize
- [ ] Linked-group move/enable/delete; cache colors (green/yellow/red); menus/modals
- [ ] Acceptance: scripted edit → identical project JSON + undo depth
