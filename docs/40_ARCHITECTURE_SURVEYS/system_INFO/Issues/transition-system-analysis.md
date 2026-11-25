# Transition System Analysis

**Date**: 2026-08-12

## Technology Stack

- **Rendering**: WebGL2 via custom `TransitionEngine` (lazy-compiled GLSL shaders)
- **Animation/Video**: Remotion framework for video processing
- **Language**: TypeScript + React
- **Shaders**: GLSL fragment shaders per transition type (one shader per kind)
- **Build**: Vite-based React project

## Transition Categories & Count

From `video-transitions.ts`, transitions are organized into 13 categories:

| Category | Count | Transitions |
|----------|-------|-------------|
| `dissolve` | 7 | Cross dissolve, additive dissolve, dip to black/white, film dissolve, morph cut, non-additive dissolve |
| `film-impact-animation` | 9 | FI: Block motion, flip, fold, pop, pull, spin, spring, travel, typewriter |
| `film-impact-distortions` | 9 | Earthquake, flicker, glass, glitch, grunge, kaleidoscope, liquid distortion, TV power, VHS damage |
| `film-impact-essentials` | 16 | Blur dissolve, blur to color, burn alpha/chroma, chaos, clock wipe impact, dissolve impact, flash, frame, linear wipe impact, luma fade, mosaic impact, neon wipe, push impact, roll, star wipe, stretch |
| `film-impact-lights` | 11 | Chroma leak, directional blur, flare, glow, lens blur, light leak, light sweep, soft wipe, solarize, stripe, zoom blur |
| `film-impact-smart-tools` | 4 | Motion camera, motion tween, shape flow, text animator |
| `film-impact-transformers` | 12 | 3D roll, 3D spin, film roll, louver, mirror, page peel impact, panel wipe, plateau wipe, slice, split impact, stretch wipe, wave |
| `immersive-video` | 8 | VR chroma leaks, gradient wipe, iris wipe, light leaks, light rays, mobius zoom, random blocks, spherical blur |
| `iris` | 4 | Iris box, cross, diamond, round |
| `page-peel` | 2 | Page peel, page turn |
| `slide` | 6+ | Band slide, center split, push, slide (4 directions), whip |
| `wipe` | 16+ | Band wipe, barn doors, checker wipe, checkerboard, clock wipe, inset, paint splatter, pinwheel, radial wipe, random blocks, random wipe, spiral boxes, venetian blinds, wedge wipe, zig-zag blocks |
| `zoom` | 1 | Cross zoom |

**Total: 83+ unique transition kinds**

## Transition Definition Structure (`VideoTransitionDef`)

Each transition has:
- `id`: string (e.g., `"t-additive-dissolve"`)
- `kind`: string mapping to GLSL shader (e.g., `"additive-dissolve"`)
- `name`: display name
- `category`: one of the 13 categories
- `description`: human-readable purpose
- `defaultDuration`: in seconds (typically 0.5s)
- `hasDirection`: boolean (slide/wipe have direction controls)
- `controls`: array of `TransitionControl` with:
  - `key`, `label`, `type` (`range`/`color`/`select`/`toggle`)
  - `default`, `min`, `max`, `step`, `unit`, `options`
- `preview`: URL to preview image from imagekit.io

## Key Functional Areas

### 1. Overlap Computation (`transition-overlap.ts`)

- Computes `presentationWindow` (both clips visible in DOM)
- Computes `renderWindow` (blending geometry with handle clamping)
- Handles 3 alignment modes: `start`, `center`, `end`
- `clampTransitionDuration()` bounds duration to available handles
- `getEffectiveTransitionSources()` is the single source of truth for handle semantics

### 2. Instance Model (`transition-instance.ts`)

- Deterministic IDs: `${transitionId}__${outgoingId}__${incomingId}`
- `TransitionInstance` is immutable with all `readonly` fields
- Integrates with `TransitionOverlap` and `TransitionContext`
- `createTransitionInstance()` factory function

### 3. Context Evaluation (`transition-context.ts`)

- `TransitionContext` holds: transition ref, clips, overlap, time, render size, fps
- `evaluateProgress(easing)` returns 0-1 progress with easing applied
- `computeIncomingSourceTimeAt()` is the authoritative function for incoming clip source time
- `buildAdjustedOutgoing()` and `buildAdjustedIncoming()` must be used consistently

### 4. WebGL Rendering (`transition-engine.ts`)

- Each transition kind has a cached GLSL program
- `execute(kind, texA, texB, progress, size, easing, controls)` renders transition
- Reuses textures/framebuffers across frames
- `hasTransition(kind)` checks if shader is registered
- Default uniforms per shader (exposure, softness, direction, etc.)

### 5. 2D Canvas Executor (`transition-executor.ts`)

- Canvas-based fallback renderer
- Handles: cross-dissolve/fade, slide, wipe, iris, clock-wipe, push
- `TRANSITION_DURATION_MAP` maps kinds to default milliseconds
- Default durations: dissolve 500ms, slide 400ms, wipe 500ms, iris 600ms

## Bug/Issue Analysis Areas

### High Priority - Likely Bug Sources:

1. **`transition-executor.ts` default case** (line 83-84):
   ```typescript
   default:
     this.executeDissolve(ctx, input, easing, size);
   ```
   - Falls through to dissolve for unrecognized transition kinds
   - Could silently misrender many transition types

2. **`TRANSITION_DURATION_MAP` incomplete** (lines 382-395):
   - Missing many transition kinds (immersive, film-impact, iris, page-peel, etc.)
   - `getDefaultTransitionDuration()` returns 500 as fallback for unknown kinds

3. **Shader kind mapping mismatch**:
   - `transitions.ts` TRANSITIONS array has `kind: "fade"`, `"slide"`, `"wipe"`, etc.
   - `video-transitions.ts` VIDEO_TRANSITIONS uses `kind: "cross-dissolve"`, `"fade"`, `"dip-to-black"`, etc.
   - `transition-engine.ts` `getProgram(kind)` looks up by kind string against shader registry
   - Inconsistent kind naming could cause "no shader registered" errors

4. **IRIS transitions in UI but not in default duration map**:
   - IRIS_BOX, IRIS_CROSS, IRIS_DIAMOND, IRIS_ROUND defined in shaders
   - But not in `TRANSITION_DURATION_MAP` - falls back to 500ms

5. **Film Impact transitions** - many have `u_intensity` control (0-100%)
   - Shaders expect specific uniform names
   - Must ensure params are correctly forwarded from UI controls

### Medium Priority:

6. **`computeRenderWindow()` edge cases**:
   - When `isRenderable` is false, returns `status: "unrenderable"` with duration 0
   - Callers must handle this gracefully (hard cut, skip, etc.)

7. **Handle computation assumptions**:
   - `transition-overlap.ts` assumes constant playback rate
   - Speed ramps, reverse playback, and arbitrary time remapping not supported
   - Comment explicitly states this limitation

8. **Morph cut displacement map**:
   - Uses `u_displacement` shader uniform
   - Must ensure displacement map is properly provided as `extraTexture`

## Usability & UX

- **Transition Panel** (`transition-panel.tsx`):
  - Two tabs: Transition + Keyframes
  - Category browser with search
  - Per-transition custom controls (range, color, select, toggle)
  - Handle warning when clips don't have enough media

- **Apply Flow** (`transition-browser`):
  - Prompt for "place" (start/end/between/auto)
  - Validates clips on same track for BETWEEN transitions
  - Checks for overlapping transitions
  - Validates available handles before applying

- **Preview**: Uses `TransitionExecutor` (2D canvas) for real-time preview