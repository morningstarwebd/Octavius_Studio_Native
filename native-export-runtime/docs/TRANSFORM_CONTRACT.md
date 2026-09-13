# Canonical Transform & Layout Contract (v4)

Single source of truth for how clip transforms and text/caption layout are
interpreted across every consumer: the editor preview (DOM), the browser
canvas2d export, and the native export runtime (Rust evaluator + GPU/CPU
renderers). Every renderer derives the same geometry from the same snapshot
fields. There is exactly one geometry pipeline and exactly one transform
model.

This document supersedes the older coordinate claims in `SNAPSHOT_AUDIT.md`
("x/y is the center position") and earlier drafts of this document ("x/y is
the canvas-absolute anchor position"). Those described early renderers and do
not match the editor preview, the browser export, or the native runtime.

---

## 1. Pipeline order

Geometry always flows through exactly one order:

```
Scene
  → Shared Layout Engine      (TS impl + Rust impl, one spec)
  → LayoutResult              (measured box, baseline, bounds, words, metrics, pivot)
  → RenderGraph               (transport only — never mutates geometry)
  → CPU / GPU renderer        (pure consumer — derives nothing)
  → Encoder
```

**Transform happens after typography, never before.** The stored transform is
applied to the *measured* layout box, so changing text content changes the
box/bounds — never the stored position.

## 2. The stored transform

`transform.x` and `transform.y` are the **object's position** (the editor's
translate value). They are:

- **Stable** — never re-derived from, nor invalidated by, typography. Editing
  text, changing font/weight/wrapping/language changes the measured box and
  bounds, but never `x`/`y`.
- **Passed through unchanged** — the native-export adapter performs **no
  coordinate conversion** (`+halfW/+halfH` is forbidden).
- **Interpreted by the layout engine**, not hard-coded per clip type. The
  layout engine defines their geometric meaning identically for every clip.

### 2.1 Geometric meaning (derived by the layout engine, identical everywhere)

For a measured layout box `(box_width, box_height)`:

```
box_top_left = (x, y)                                  // box placement
pivot        = (x + box_width  * anchorX,              // transform-origin
                y + box_height * anchorY)
canvas_pos(q) = pivot + scale·rotate·(q_boxlocal + (x, y) - pivot)
```

`anchorX`/`anchorY` are normalized (0–1) within the layout box. `scaleX`/
`scaleY` scale about the pivot (CSS `transform-origin` semantics, translate
applied unscaled).

For media/image/video/shape the layout box is the full canvas (or
`details.width/height`). For text/caption the layout box is the **measured
content box** (see §3). The formula above is the same for every clip type.

## 3. LayoutResult — the single immutable geometry artifact

The layout engine emits a complete layout object for every clip:

```
LayoutResult {
  version: u32,          // layout_version — bump on any wrapping/measure rule change
  box_width: f64,        // measured content box (text) / canvas-or-details box (media)
  box_height: f64,
  baseline: f64,         // distance from box top to first-line baseline (text only)
  content_bounds: Bounds // canvas-absolute (x0,y0,x1,y1), incl. stroke/shadow pad
  words: Vec<WordLayout> // center-point convention; empty for media
  line_metrics: Vec<LineMetrics>, // per-line height/width/startX
  pivot: (f64, f64),     // (x + box_width*anchorX, y + box_height*anchorY) — resolved ONCE
}
```

> **Immutability.** After `build_layout()` returns, no downstream stage may
> modify word positions, box size, baseline, pivot, content bounds, or line
> metrics. They are read-only. A stage that needs a different position must
> re-run the layout engine — it must never mutate `LayoutResult`.
>
> `layout_version` makes old snapshots distinguishable if wrapping/measure
> rules change, enabling clean migration.

## 4. Geometry vs styling

Geometry and appearance evolve independently and must never invalidate each
other:

```
TextGeometry   → LayoutResult  (box, bounds, words, metrics, pivot)
TextStyle      → colors, stroke, shadow, glow, gradients, opacity, padding
```

Theme switching, caption presets, animation presets, and selection outlines
change styling only — never geometry.

## 5. Layout ownership

> The **layout engine** (evaluation layer) is solely responsible for
> measuring, wrapping, alignment, line breaks, line height, word positions,
> baseline, layout box, and pivot. It is the only place geometry is computed.
>
> The **renderer** is solely responsible for glyph rasterization, blending,
> transforms, and compositing. It must never recompute alignment, wrapping,
> centering, line spacing, pivot, or glyph positions.

## 6. RenderGraph — transport layer only

The RenderGraph **only transports** the already-resolved geometry. It SHALL
NOT measure, align, wrap, compute pivot, or compute bounds. Think of it as
serialization: it carries `LayoutResult` fields verbatim (words, bounds,
pivot, box, baseline) plus the resolved `TransformSpec` for media.

## 7. Coordinate spaces

| Space | Meaning of `(x, y)` | Produced by |
|---|---|---|
| **Editor Space** | The object's position (translate) in the DOM preview. Box = `details.width || canvasW` × `max-content`; transform `translate(x,y) scale(s) rotate(r)` about `transform-origin: anchorX%×anchorY%`. | `player/items/*` (DOM preview) |
| **Snapshot Space** | Same as Editor Space — `transform.x/y` carried verbatim, no conversion. | `render/export/snapshot.ts`, adapter |
| **Canonical Space** | The contract (§2). `x/y` = object position; box top-left and pivot derived by the layout engine. | shared layout engine spec |
| **RenderGraph Space** | Concrete floats already evaluated: `LayoutResult` fields (words, bounds, pivot), resolved `TransformSpec` (pivot, source anchor). No derivation. | evaluation → render-graph |
| **Raster Space** | Texture-local pixels inside the `bounds`-sized buffer. | renderers |

The only boundary conversions are:
- **Snapshot → Canonical**: identity for `x/y` (adapter does nothing).
- **Canonical → RenderGraph**: the layout engine materializes `LayoutResult`.
- **RenderGraph → Raster**: executor offset into the small buffer only.

## 8. Clip type must not change the contract

The transform means the same thing for `text`, `caption`, `image`, `video`,
`shape`, and any future sticker/overlay. Media places its box at `(x, y)`
with the pivot at `(x + anchorX*boxW, y + anchorY*boxH)`; text/caption
resolve to the identical model via `LayoutResult`.

If one clip type needs special handling, that is a contract violation — fix
the type's derivation, not the transform.

## 9. Forbidden

**Renderer:**
- measuring text
- computing line height
- computing wrapping
- computing alignment
- computing pivot
- computing bounds

**GPU:**
- computing anchor
- performing layout
- performing typography

**RenderGraph:**
- mutating geometry

**Adapter:**
- converting coordinates

**Preview:**
- preview-only layout rules

> All geometry originates exclusively from the layout engine.

## 10. Parity gate (mandatory)

For the same snapshot, the TS and Rust evaluators MUST produce identical:

- `box_width`, `box_height`
- `pivot`
- `baseline`
- `content_bounds`
- `line_count`, `word_count`
- word `width` / `height` / centers
- `layout_version`
- the deterministic **`LayoutHash`** (SHA-256 over box, pivot, baseline,
  line metrics, words)

If the hashes differ, the build fails. See
`specs/canonical-text-schema/` and `tests/tests/canonical_parity_test.rs`.

## 11. Status (violations closed)

The prior violations are resolved by this document:

1. ~~Evaluator ignores `clip.transform` for text.~~ → The layout engine
   consumes the transform after measuring the content box (§2).
2. ~~Adapter `+halfW/+halfH` is only correct for full-canvas boxes.~~ → The
   adapter does no coordinate conversion at all (§2).
3. ~~Browser canvas2d export scales about the canvas center.~~ → The browser
   export scales about the pivot, matching the DOM preview (§2.1).
4. ~~`SNAPSHOT_AUDIT.md` §1 stale center-origin claim.~~ → Superseded by this
   document; `SNAPSHOT_AUDIT.md` points here.

Media transform geometry is now resolved in the builder (RenderGraph
transport-only contract, §6): the Transform node carries the box-local pivot
(`anchor × box_size`), the composite layer carries the object's top-left
`dest_rect`, and the CPU renderer places media at `transform.x/y` directly.
Before this, the CPU `composite_clip` interpreted `x/y` as the anchor point
(`origin = x - anchor_px`), placing a full-canvas clip's top-left at
`(-boxW/2, -boxH/2)`.

Remaining open items (tracked separately):
- Applying scale to rasterized text glyphs (the deferred text-transform
  iteration) — the pivot for that transform is already resolved by the layout
  engine.
- Rotation may paint outside the composite `dest_rect` bbox (rect placement
  clips the rotated corners).
- Great Vibes font download failure (font pipeline, unrelated to geometry).
