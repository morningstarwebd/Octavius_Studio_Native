# Porting the donor's transitions

This is the working guide for porting a donor transition module from
`filmcraft-main/filmcraft-main/crates/render/src/transitions/` into
`rust/export/crates/renderer/src/vendor/transitions/`.

Every ported module is a **donor-faithful** copy: the donor's maths is
transcribed, not re-derived. The only adaptations are the ones listed under
"THE ADAPTATIONS" below, and each one is documented in the file's header.

---

## THE ADAPTATIONS (the complete list)

| Donor | Octavius | Why |
|---|---|---|
| `Image` — linear-light premultiplied `f32` RGBA | `Frame` — sRGB `u8` straight alpha on the wire, decoded to linear premultiplied on access | Octavius's buffers are sRGB u8. The bridge is `decode`/`encode` in `vendor/transitions/mod.rs` |
| `Image::sample_bilinear` / `sample_bilinear_clamped` / `get_clamped` | `Frame::sample_bilinear` / `sample_bilinear_clamped` / `get_clamped` | verbatim, including the +0.5 pixel-centre convention and the clamp-before-floor |
| `Tx { e, a, b, p, w, h, wf, hf, scale }` | `Tx { kind, p, params, w, h, wf, hf, scale }` + `Ctx { tx, a, b }` | the donor reads a typed `EffectInstance`; ours is a flat `HashMap<String, f64>` |
| `t.sa(x, y)`, `t.sb`, `t.sac`, `t.sbc`, `t.pa`, `t.pb` | `c.sa(x, y)`, `c.sb`, `c.sac`, `c.sbc`, `c.pa`, `c.pb` | `Ctx` derefs to `Tx`, so `c.num(...)` still works |
| `paint(w, h, f) -> Image` | `paint(w, h, f) -> Vec<f32>` | flat linear-premultiplied RGBA, 4 values per pixel |
| `Image::new(w, h)` | `vec![0.0f32; w * h * 4]` | ditto |
| `rayon` parallelism | sequential loops | the vendored modules are sequential (documented per file) |
| `tx.scale` (working pixels per authored pixel) | `1.0` | Octavius's kernels run at the clip's own raster resolution |
| `tx.e.param(id)` / the definition default | `tx.num(id)` etc. with `donor_default(kind, id)` | see "PARAMETERS" below |

**Everything else is verbatim.** Do not "improve" the donor's maths, do not
change its constants, and do not restructure its loops.

---

## PARAMETERS

The donor's parameter accessors fall back to the **DEFINITION default**
when the instance lacks the param (`e.param(id).or_else(def default)`).
Octavius's transition parameters are a flat map that simply omits anything
the panel did not send, so **an absent param must read the donor's default,
not 0**.

`vendor/transitions/mod.rs::donor_default(kind, id)` holds that table. It is
keyed by `(donor transition id, parameter id)` and matches EITHER spelling
(`burn_alpha` / `burn-alpha`).

**When you port a transition, add its definition defaults to that table.**
The donor's definitions live in
`filmcraft-main/filmcraft-main/crates/project/src/vtransition.rs` — the
`tr("id", "Name", FAMILY, m, vec![ ... ])` calls. The defaults are in the
`num(...)`, `colour(...)`, `ch(...)`, `b(...)`, `ang(...)` helpers.

The accessors on `Tx`:

| donor | ours | returns |
|---|---|---|
| `t.num(id)` | `t.num(id)` | `f32` — the raw value, or the definition default, or 0 |
| `t.frac(id)` | `t.frac(id)` | `f32` — a PERCENTAGE as 0..1 (`num / 100`) |
| `t.px(id)` | `t.px(id)` | `f32` — a pixel size in working pixels (`num.max(0) * scale`) |
| `t.choice(id)` | `t.choice(id)` | `u32` — the choice INDEX |
| `t.flag(id)` | `t.flag(id)` | `bool` |
| `t.color(id)` | `t.color(id)` | `[f32; 4]` — opaque linear-light RGBA |
| `t.center()` | `t.center()` | `(f32, f32)` — the frame centre |
| `t.seed()` | `t.seed()` | `u32` |
| `t.dir()` | `t.dir()` | `(f32, f32)` — the `direction` unit vector |
| `t.travel()` | `t.travel()` | `f32` — the frame extent along the travel direction |
| `t.unit()` | `t.unit()` | `f32` — `hf / 1080` |

**Colour keys.** Octavius's canonical transition colour convention is
`{key}R` / `{key}G` / `{key}B` with 0..1 channels, in DISPLAY space
(`octavius-core/src/transitions.rs:264-282`). `Tx::color` reads THAT
convention. The donor's own colour params are stored display-encoded, so no
extra conversion is needed.

---

## THE SHARED HELPERS

Already in `vendor/transitions/mod.rs` — use them, do not re-implement:

`mix`, `over`, `scale4`, `add_light`, `luma`, `perceptual_luma`,
`smoothstep`, `bell`, `mid_mix`, `hash`, `vnoise`, `fbm`, `decode`, `encode`.

`vendor/transitions/frame.rs` — `Frame`, `Ctx`, `paint`.

---

## THE FILE SHAPE

Every ported module looks like this:

```rust
//! Vendored donor <NAME> transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/<file>.rs`
//! (N lines, full file).
//!
//! ADAPTATION
//! ----------
//! <the adaptations from the table above, specific to this file>
//!
//! The donor's maths is verbatim.
//!
//! License: MIT OR Apache-2.0, (c) 2026 ArtCraft Team and the FilmCraft
//! contributors.

use super::{Ctx, mix, paint, smoothstep};

/// The donor's `apply`: returns `Some` for the kinds this file owns.
pub fn apply(id: &str, c: &Ctx<'_>) -> Option<Vec<f32>> {
    match id {
        "donor_kind" => Some(donor_kind(c)),
        _ => None,
    }
}

/// <the donor's kernel, transcribed>
fn donor_kind(c: &Ctx<'_>) -> Vec<f32> {
    paint(c.w, c.h, |x, y| { ... })
}
```

**The kind ids.** The donor's ids are snake_case (`dissolve_mosaic`). The
renderer dispatches on Octavius's kebab-case kind (`dissolve-mosaic`). The
`apply` function must match the DONOR's id, and the RENDERER maps the
Octavius kind to the donor id. Keep one mapping table — in
`rust/export/crates/evaluation/src/types.rs` next to the alias resolver —
and make both sides use it.

---

## THE DISPATCH

`vendor/transitions/mod.rs::apply_frame(id, ctx)` tries each module in the
donor's own order. The renderer calls it from `apply_transition_frame`.

For a kind to be reachable, THREE registries must list it:

1. `rust/export/crates/evaluation/src/types.rs`
   - `CPU_IMPLEMENTED_TRANSITION_KINDS` — the CPU has a kernel.
   - `SUPPORTED_TRANSITION_KINDS` — the GPU has a WGSL shader. **A CPU-only
     port must NOT be added here.** Put it in `CPU_ONLY_TRANSITION_KINDS`
     instead (it must be a subset of `CPU_IMPLEMENTED_TRANSITION_KINDS` and
     disjoint from `SUPPORTED_TRANSITION_KINDS`).
   - `VERIFIED_TRANSITION_KINDS` — the render is verified.
2. `rust/export/crates/evaluation/src/transition_catalog.rs`
   - `KNOWN_TRANSITIONS` — the `(kind, family)` pair.
3. `rust/export/crates/preflight/src/capability.rs` derives its registries
   from the lists above, so nothing to do there.

The preflight registry derives from `CPU_IMPLEMENTED_TRANSITION_KINDS`, the
GPU registry from `SUPPORTED_TRANSITION_KINDS` / `VERIFIED_TRANSITION_KINDS`.
The export's GPU gate (`runtime/src/job.rs`) checks
`CPU_IMPLEMENTED_TRANSITION_KINDS`, so a CPU-only kind does not demand a GPU.

---

## THE CATALOGUE

`apps/editor-ui/src/features/editor/data/adopted-transitions.ts` — the
Adopted panel's catalogue. Every ported transition gets a row:

- `ready(...)` — a donor-faithful kernel that renders in the preview AND
  exports. The note must be TRUE against the code: name the donor file and
  the line range, and say what the adaptation is.
- `partial(...)` — applicable via a host kind, with a documented difference.
- `pending(...)` — no kernel yet.

The row's `hostKind` is the Octavius kind the panel applies.

---

## THE TESTS

Every ported module gets tests:

1. **A contract test per kind**: `p = 0` is exactly A, `p = 1` is exactly B,
   the output is finite, and it changes continuously near both ends. (The
   donor's own `transitions/tests.rs` has this contract for every
   transition — copy its shape.)
2. **An algorithmic assertion** per kernel where the maths is distinctive
   (the donor's own test file has one per transition — port those too).
3. **A mode-independent bound** on the cost, because a debug build is
   15–25× slower than a release build.

Put the module's tests in the module's own `#[cfg(test)] mod tests`.

---

## THE PROVENANCE

Add a row to `rust/export/crates/renderer/src/vendor/VENDOR.md`'s
provenance table: the vendored file, the donor source, the upstream lines,
the licence.

---

## THE CI GATES (they will fail if you skip a step)

`rust/export/tests/tests/transition_panel_parity.rs`:

- every `CPU_IMPLEMENTED_TRANSITION_KINDS` entry must be in
  `SUPPORTED_TRANSITION_KINDS` **or** `CPU_ONLY_TRANSITION_KINDS`, and the
  two tiers must be disjoint;
- every panel kind must be GPU-supported AND verified;
- the Adopted panel's `ready` rows must name a kind the renderer dispatches.

`rust/export/crates/preflight/tests/export_capability_parity.rs`:

- every capability-visible video effect kind must be dispatchable.

`apps/editor-ui/tests/`: the Adopted catalogue's `ready` rows must name a
dispatched, preflight-supported kind.

Run:

```
cd rust/export; cargo test -p ner-preflight -p ner-renderer -p ner-evaluation --lib
cd apps/desktop/src-tauri; cargo test --lib -j 6
cd apps/editor-ui; node --import tsx --test tests/*.test.ts
```
