# Timeline Media Boundary Fixes — Complete Engineering Log

## Project Context

The editor uses a media-following playback architecture:

* Timeline playhead drives media.
* Video and audio clips are mounted/unmounted dynamically.
* Cuts, split clips, transitions, cached-frame handoffs, and replay loops all require ownership transfer between media elements.
* The core objective was:

> Ensure that crossing a cut never shows black frames, wrong frames, previous frames, next frames, flashes, jumps, overlaps, replay stalls, or audio glitches.

---

# Phase 0 — Initial Symptoms

Observed issues:

### Video

* Black frame at cuts
* Previous-frame flash
* Next-frame flash
* Random frame glimpse
* Jump at split clips
* Replay loop stall
* Transition glitches
* Visual overlap between clips

### Playback

* Fail-open oscillation
* Media lag
* Cut instability
* Inconsistent ownership transfer

### Audio

* Small audio discontinuity when crossing cuts
* Rare crack/pop-like sound

---

# Investigation Strategy

Instead of immediately changing behavior, extensive instrumentation was added.

Major diagnostics added:

```text
[Cut:SEAM-CANDIDATE]
[Cut:SEAM-HOLD]
[Cut:FRAME-WINDOW]
[Cut:ROOT-CAUSE-SNAPSHOT]
[Playback:LOOP-STATE]
[Playback:STARTUP]
[Merge:BOUNDARY]
[PAINTABILITY TIMEOUT]
```

These logs allowed every frame around a cut to be inspected.

---

# Discovery 1 — Split Clip Replay Bug

## Root Cause

A clip split into two pieces:

```text
Original:
[A]

Split:
[A1][A2]
```

Composition layer merged them into:

```text
[A1+A2]
```

Only:

```text
.video-A1
```

actually existed.

However:

```ts
use-media-pacing.ts
```

still treated:

```text
A1 → A2
```

as a real seam.

Result:

### Seam Hold Triggered Incorrectly

System attempted:

```text
probe(.video-A2)
```

which didn't exist.

Result:

```text
realElementExists = false
```

leading to:

* replay stalls
* fail-open behavior
* fake seam handling
* jump artifacts

---

# Fix 1 — Merge-Aware Seam Suppression

### Added

```ts
merge-boundaries.ts
```

Contains:

```ts
mergedInternalBoundaryIds
```

---

### composition.tsx

Tracks:

```ts
b.id
```

for every merged clip pair.

Example:

```text
A1 + A2
```

stores:

```text
A2
```

as an internal boundary.

---

### use-media-pacing.ts

Now ignores seams where:

```ts
mergedInternalBoundaryIds.has(id)
```

Result:

### Fixed

* replay stalls
* fail-open loops
* split-clip seam misidentification

---

# Discovery 2 — Decode Readiness Race

Logs showed:

```text
proxyReady = true
realReadyState = 0
videoWidth = 0
```

yet seam release occurred.

Meaning:

System crossed into Clip B because proxy media was ready even though real DOM media could not paint.

---

## Previous Logic

```ts
incomingRelease =
  realReady || proxyReady;
```

Problem:

```text
proxyReady
```

was treated as sufficient.

---

### Observed Symptoms

```text
incomingCurrentTimeMs = null
videoWidth = 0
readyState = 0
```

Yet clip became visible.

Result:

* black flashes
* wrong frame glimpses
* first-frame glitches

---

# Fix 2 — Paintability Model

Created:

```ts
canPaintFrame()
```

in:

```ts
get-clip-source.ts
```

---

### Definition

Video is paintable only when:

```ts
readyState >= 2
videoWidth > 0
videoHeight > 0
!seeking
currentTime valid
```

---

### New Rule

Visibility ownership transfer requires:

```ts
canPaintFrame()
```

instead of:

```ts
proxyReady
```

---

# Discovery 3 — Cached → Live Handoff Timer

Previous behavior:

```ts
setTimeout(350ms)
```

released cached frame.

Problem:

Timer had no relationship to actual decode state.

Possible outcomes:

### Too Early

```text
black frame
```

### Too Late

```text
double frame
```

---

# Fix 3 — Paintability-Gated Handoff

Changed:

```text
release after 350ms
```

to:

```text
release after
canPaintFrame()
for 2 consecutive frames
```

---

### Safety Net

Added:

```text
1000ms timeout
```

only for dead-source protection.

Not part of normal flow.

---

# Discovery 4 — Incoming Identity Mismatch

Two systems disagreed about the incoming clip.

---

### Composition

Selected:

```text
latest clip start
(max-from)
```

---

### Detector

Selected:

```text
first clip found
```

in object order.

---

Result:

```text
Composition: B
Detector: A
Gate: A
```

This meant:

```text
canPaintFrame(A)
```

was being checked instead of:

```text
canPaintFrame(B)
```

---

# Fix 4 — Unified Incoming Selection

Player detector changed to match composition:

```text
max-from clip
```

Every subsystem now agrees.

Added logging:

```text
compositionIncomingId
detectorIncomingId
gateClipId
```

Verification:

```text
All three identical
```

after fix.

---

# Discovery 5 — Audio Contaminating Visibility Diagnostics

Top layer diagnostic used:

```text
all active clips
```

including:

```text
audio clips
```

Audio sometimes won:

```text
z-index = 101
```

making diagnostics meaningless.

---

# Fix 5 — Visual-Only Top Layer Calculation

Restricted top-layer ownership to:

```text
video
image
colormatte
adjustment
text
caption
shape
```

Added:

```text
topPixelType
topPixelIsOutgoingOrIncoming
```

---

# Discovery 6 — Remaining Glimpse

After all previous fixes:

* no replay stall
* no cold decode reveal
* no identity mismatch

Yet:

```text
single rogue frame
```

still appeared.

---

### Logs Revealed

Outgoing clip:

```text
topPixel = A
```

Correct.

However:

```text
outgoingSeeking = true
```

during hold.

And:

```text
canPaintFrameOut = false
```

for one frame.

---

# Root Cause

Outgoing clamp code continuously executed:

```ts
video.currentTime = target
```

during hold.

This caused:

```text
seek
→ seeking=true
→ canPaintFrame=false
```

exactly when A was supposed to protect the cut.

---

# Fix 6 — Remove Seek Storm

Introduced:

```ts
clampSeekedRef
```

Only one seek allowed per hold.

Added telemetry:

```text
clampSeekCount
clampSeekingNow
```

---

# Discovery 7 — Even Single Seek Was Wrong

New logs showed:

```text
clampSeekCount = 1
```

followed by:

```text
outgoingSeeking=true
```

and

```text
currentTime jump
```

The one seek itself caused the artifact.

---

# Fix 7 — Seek-Free Hold (Phase 3b)

Removed clamp seeking entirely.

Old behavior:

```ts
currentTime = lastFrame
```

New behavior:

```text
Pause playback.
Leave frame exactly where it already is.
```

Freeze-by-pause.

No seeking.

No currentTime forcing.

---

### Result

Outgoing clip remains:

```text
paintable
stable
visible
```

throughout hold.

---

# Audio Investigation

After video issues were mostly solved:

Remaining issue:

```text
tiny audio hiccup
```

at cuts.

---

## Important Discovery

Audio is not independent.

When a video clip is split:

```text
Video A → Video B
```

the editor also creates:

```text
Audio A → Audio B
```

Therefore every cut becomes:

```text
video seam
+
audio seam
```

---

### Added Audio Diagnostics

Created:

```ts
probeAudioClipDom()
```

Added to frame-window logs:

```text
audioOutCurrentTimeMs
audioInCurrentTimeMs

audioOutPaused
audioInPaused

audioOutReadyState
audioInReadyState

audioOutRemainingMs
audioInElapsedMs
```

Purpose:

Determine whether audio issue is:

1. Timestamp gap
2. Hold pause
3. Decoder artifact

---

# Architectural Changes Made

## New Concepts Introduced

### Merge Boundary Awareness

```ts
mergedInternalBoundaryIds
```

---

### Paintability Model

```ts
canPaintFrame()
```

---

### Visual Ownership Diagnostics

```text
topPixelClipId
topPixelType
```

---

### Unified Incoming Identity

```text
compositionIncomingId
detectorIncomingId
gateClipId
```

---

### Audio Probing

```ts
probeAudioClipDom()
```

---

### Paintability Timeout

```text
[PAINTABILITY TIMEOUT]
```

---

# Issues Successfully Eliminated

### Fixed

✅ Replay stall on split clips
✅ Fail-open oscillation
✅ Internal merged seam misdetection
✅ Cold decode reveal
✅ readyState=0 visibility transfers
✅ videoWidth=0 visibility transfers
✅ Incoming identity mismatch
✅ Audio polluting diagnostics
✅ Clamp seek storm
✅ Single-seek ownership hole
✅ CurrentTime wandering at cuts
✅ Most black-frame scenarios
✅ Most previous-frame flashes
✅ Most next-frame flashes

---

# Remaining Work

### Mostly Solved

⚠ Tiny visual jitter at cuts

### Under Investigation

⚠ Small audio discontinuity at audio seam

### Not Yet Addressed

⚠ Transition compositor ownership path
⚠ Cross-track z-order guarantees
⚠ 40–80ms RAF frame skips
⚠ Store listener performance (~150 listeners)

---

# Final Architectural Principle

The entire fix journey converged on one rule:

> A media source must never become visible merely because it exists, is mounted, or is preloaded. It becomes eligible for ownership transfer only when it can actually paint a valid frame.

That principle led to:

```ts
canPaintFrame()
```

becoming the central ownership-transfer gate across the editor.
