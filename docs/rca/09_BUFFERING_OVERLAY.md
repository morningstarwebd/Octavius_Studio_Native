# DEF-UAT-08 — Program Monitor buffering overlay

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-08

## 2. Original observed behaviour

Buffering preview banner persisted or overlapped/doubled while Program Monitor was visible.

## 3. Reproduction procedure

Load and play a short clip, seek, pause and resume; capture stream status, frame-present timestamps and overlay DOM state when text persists.

## 4. Reproduction result

Historical repeated screenshots B12/B18/B23; no synchronized frame/status trace.

## 5. Relevant source files and exact function names

`player/native-preview.ts` `getPreviewSurfaceState`; `scene/native-preview-surface.tsx` `bannerFor`, `useBlockingReason`, `NativePreviewSurface`; `player/webgpu-preview-state.ts` stream snapshot; native preview stream/reader commands.

## 6. Execution flow

Native frame delivery → WebGPU presentation timestamp → liveness calculation → `waiting`/`live` state → overlay render; diagnostic reason arrives asynchronously.

## 7. Authoritative state owner

Presented-frame timestamp and stream state determine surface status; native preview pipeline owns frame production.

## 8. Technical evidence

`getPreviewSurfaceState` returns `waiting` when last presented frame ages past threshold; `NativePreviewSurface` renders banner for every non-live state. UAT screenshots do not timestamp native frame delivery vs banner state.

## 9. Exact root cause

INCONCLUSIVE. A stale liveness timestamp can explain persistent banner, but actual delayed frame production or duplicate overlay source has not been isolated.

## 10. Why the root cause produces the observed symptom

Any transition to `waiting` renders “Buffering preview…”, including when the last frame is still displayed elsewhere.

## 11. Proposed minimal correction

Record state transitions and frame age; adjust the precise status/overlay rule after proving whether stream is ready.

## 12. Potential side effects and dependent modules

Seek/preroll, WebGPU delivery, native child surface, error reporting.

## 13. Required regression tests

Normal playback, seek, pause, delayed frame, decoder failure, stale async event; overlay and pixels at each state.

## 14. Remaining uncertainties

Frame timestamps, overlay DOM multiplicity, installed preview mode.
