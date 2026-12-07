# Architecture — Text & Subtitle Production Readiness

## Domain boundaries

- **Text domain:** general text/graphic layers, typography, layout, transform, background, effects, animation, keyframes.
- **Caption domain:** caption tracks, timed cues, words, stable word/line identity, word/line overrides, caption style, templates, caption animation, subtitle operations, interchange.
- Shared: typography primitives, fills, box/background, effect layers, transform math, animation primitives, font resolution, rendering evaluation.

They share primitives, not a single model. `Clip.details` remains the transport bag until the canonical model lands.

## Property ownership (target)

| Property | Owner |
|---|---|
| Position / rotation / scale / opacity / anchor | `clip.transform` (keyframed) |
| Font family / face / size / weight | `typography` |
| Text gradient | `fill` |
| Text background | `background` |
| Shadow / glow / stroke / outline | typed effect layers |
| Animation | `animation` (one discriminated union) |
| Per-word styling | word override model keyed by stable word id |
| Per-line styling | line override model |
| Caption timing | timeline-native time (ticks) |
| Caption track membership | `Track.clipIds` (authoritative), `Clip.trackId` (projection) |
| Top-level caption records | `Project.captions` — deprecate as read-preserve; never merge with clip details |

Legacy aliases (`details.glow`, `details.boxShadow`, `details.borderWidth`, `details.backgroundColor`, `details.xPos/yPos/...`, `details.animation(s)`, `gradientEnabled/gradientStops`) are read during migration and retired only after dual-write proof.

## Mutation architecture

`dispatch-facade.ts` is the documented single dispatch boundary and stays authoritative:

```
UI control -> local draft -> typed intent -> dispatchEditorCommands (one gesture)
  -> TS optimistic preview (no history under native authority)
  -> Rust validate + apply in one transaction (one undo entry)
  -> hydrate/ack -> preview
```

No persistent edit may bypass the facade. Legacy `LAYER_DELETE` + `ADD_ITEMS` preset/regroup paths must be replaced by in-place semantic commands.

## REST decision (deviation from the proposed plan, justified)

Evidence: no REST editing API exists; the approved contract is Tauri `invoke` plus the dispatch facade, and Rust already owns undo under native authority (`dispatch-facade.ts:223-231`). Introducing a loopback HTTP server now would duplicate that contract without solving a demonstrated problem, and would add auth/CORS/lifecycle risk.

Decision: define the **application-service contract transport-agnostically** (typed command DTOs, revision, idempotency key, typed errors, batch = one transaction). Tauri remains the transport until a concrete requirement (remote clients, plugin API, multi-process) justifies HTTP. If REST is later added, the Phase 0 proposal (loopback, per-launch token, origin allowlist, request limits) applies.

## Rendering

One canonical evaluation contract: extend `text_render_ir` (do not replace), add a serializable `ResolvedTextStyleV1`, make the DOM preview consume it for layout only, and extend `parity.rs`/`consumption.rs` into CI parity fixtures. Keep `text_renderer` and `typography_eval`.

## Source references

Full Phase 0 report: delivered in the session; key files `panels/subtitle-edit-panel.tsx`, `panels/caption-preview.tsx`, `player/styles/part_01.ts`, `text_render_ir/`, `typography_eval/`, `adapter/{caption,text}.rs`.

> **Status 2026-12-07:** INVESTIGATION COMPLETE — INTEGRATION BLOCKED BY G9. The exact decisions required from the state-machinery owner are in `G9_DECISION_REQUEST.md`. Text & Subtitle is **not** production-ready.
