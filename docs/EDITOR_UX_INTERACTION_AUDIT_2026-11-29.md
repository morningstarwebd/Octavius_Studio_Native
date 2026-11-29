# Source Monitor / Preview Monitor / Timeline — UX interaction audit (2026-11-29)

## Scope

React editor only (`apps/editor-ui/src`). Read-only audits covered the Source
Monitor, Program/Preview monitor, timeline, panel chrome and shared CSS, then
fixes were applied and independently audited. Native transport/Rust was not
changed; the preview-monitor ↔ timeline sequential transport (Rust clock +
mirrored playhead + seek sessions) was deliberately left intact.

## Confirmed bugs and fixes

### 1. Play/pause and shortcuts (one key drove up to three surfaces)

- Three independent `window.keydown` listeners (Source controller, timeline
  header, marker store) handled Space/arrows/I/O/M. `preventDefault()` in one
  listener cannot stop another listener on the same target: with Source
  selected, Space drove the source element **and** the native Program clock,
  I/O set both source marks and sequence marks, M added a source **and** a
  sequence marker. Recording's capture-phase `space` binding added a fourth
  writer that bypassed the native transport entirely.
- New pure arbitration module
  `apps/editor-ui/src/features/editor/hooks/surface-shortcut-guard.ts` gives
  every surface one rule: Source owns the keys while `selectedPanel ===
  "source"`, Program owns them otherwise; modified/repeated/text-field events
  are rejected. All four handlers now consult it. Source claims keys with
  `stopImmediatePropagation()`.
- Marker shortcuts are now installed **inside** the panel-selection provider
  (`editor.tsx` `WorkspaceProvider`) instead of in `EditorShell`, which was
  outside the provider and therefore always saw `selectedPanel === null`.
- Hiding the Source panel while selected used to strand every surface; the
  controller now releases ownership on unmount.
- `insertToTimeline` no longer steals keyboard ownership from Program, so
  editing into the timeline leaves preview/timeline transport sequential.
- Recording `space` now drives the native clock **and** audio sink and is
  silent while Source owns the keyboard.

### 2. Stacked / clipped menus

- Expanded monitors are native `popover` top-layer elements; dropdowns,
  popovers and selects portaled to `document.body` painted behind them no
  matter their z-index. New `layout/menu-portal.ts` registers an owned,
  priority-aware portal container; the wrapper supplies a dedicated top-layer
  popover for expanded monitors and the expansion layer for floating panels.
  All three Radix primitives portal into it at `z-[10060]`.
- Timeline media toolbar menus were clipped by its `overflow-x-auto` scroll
  container; all four (Videos/Images/Audio/Waveform) now use a fixed-position
  portal anchored to their button, with the anchor refreshed on scroll/resize.
- Marker name pills were clipped by the ruler's `overflow:hidden`; the expanded
  ruler now allows the tooltip to escape while the collapsed ruler still clips.
- Removed the inert 6 px "resize" strip that swallowed clicks at the timeline's
  right edge.
- Trimmed the global 30 px input rule so compact inputs (e.g. the Effect
  Controls hex field) keep their authored height.

### 3. Source Monitor interaction

- Audio sources mounted no media element at all, so transport, In/Out,
  markers and the waveform playhead were inert. An `<audio>` element now
  provides the same time authority as video.
- Pointer-down on the waveform/guides started a second media-drag session and
  stole the child's pointer capture, turning scrubs into accidental drops.
  Interactive targets are now excluded from the drag gesture; picture drag-to-
  timeline is preserved.
- Inclusive/exclusive In/Out disagreement: the panel reported 21 selected
  frames while Insert/Overwrite placed 20, and In == Out was rejected. Both
  paths now use the same inclusive frame basis, single-frame selections are
  valid, the last-frame Out is capped to the media duration, and inverted
  marks clear the stale opposite mark.
- End-of-media loop restarts now keep `playing` true so the timecode RAF keeps
  running, and the Out wrap is clamped to duration.
- New drops reset guides, zoom and display mode; non-media clip types are
  rejected instead of showing an inert transport.
- Double-clicking transport buttons/scrubbers no longer expands the panel.
- Unsupported "Extract video" now shows the same busy spinner as audio.

### 4. Timeline

- Diagonal wheel scrolling applied the opposite axis's delta; it now scrolls
  the axis the user moved.
- Caption regeneration deleted generated captions from *other* sources that
  merely shared the time span; deletion is now keyed on source name as well.

## Verification

- `npx tsc --noEmit` — 0 errors.
- Targeted tests (`surface-shortcut-guard`, `source-monitor-model`,
  `source-monitor-edit-contract`, `transport-entrypoint-parity-contract`) —
  24 passed / 0 failed.
- Full `npm test` — 3841 total, 3831 passed, 10 failed on the clean run; the
  same 10 failures were present before this batch and are in unrelated files.
  One run under memory pressure produced Node OOM errors, and another run had
  one extra flaky failure in `tests/perf-probe.test.ts`; that file passes
  11/11 when run alone.
- Independent read-only audit found four regressions in the first pass
  (stale selection, portal singleton race, disabled source drag, last-frame
  Out); all were remediated as described above.

## Status / limitations

Implemented · Unit-tested · Contract-tested · Independently audited ·
Not E2E-tested (no GUI click-driver run in this session) · No commit made.

Known remaining items (out of scope, not claimed fixed): navbar menus still
sit in the shell's isolated stacking context behind body-level floating
panels; `body[data-tool]` cursor rules lose to descendants' own `cursor`;
the reference grid / custom zoom controls in Preview are dead UI; track-header
resize knobs are clipped. No native code changed.
