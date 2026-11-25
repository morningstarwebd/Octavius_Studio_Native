# Preview Time & Memory Optimisation — Revised Implementation Plan (v5.1 — frozen)

| Field | Value |
|---|---|
| Version | 5.1 (frozen; two narrow corrections from fifth review — §2.4; v5 content otherwise preserved) |
| Status | **PLAN ONLY — not implemented, no files changed, no tests run, no commits made** |
| Objective | Reduce preview time and memory **without** changing the UI, ORPV v2, the native renderer, or export independence |
| Scope | `apps/desktop/src-tauri` preview pipeline, `rust/export` readback, `apps/editor-ui` preview canvas contracts |
| Review disposition | Architecture approved; five specification corrections required — all incorporated in §2.2 |
| Conventions | Every claim is source-backed with `file:line`. Evidence states (skill §16): `Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented` |

> The `docs/AGENTS.md` "autonomous execution / commit" directive is unrelated to this task and is explicitly disregarded. The only line-limit checker in this repository is a Python maintenance script (see §7.3).

---

## 1. Verified baseline facts (source-backed)

### 1.1 Fact 1 — the "render at 720p instead of 4K" cap is already implemented and persistent

`apps/editor-ui/src/features/editor/player/preview-quality.ts:37-45,78-80`:

```ts
export type PreviewQualityMode = "performance" | "balanced" | "quality" | "full";
export const PREVIEW_QUALITY_CAPS: Record<PreviewQualityMode, number | null> = {
    performance: 960, balanced: 1280, quality: 1920, full: null,
};
export const DEFAULT_PREVIEW_QUALITY: PreviewQualityMode = "balanced";
const STORAGE_KEY = "octavius.preview.quality";
```

Applied at `apps/editor-ui/src/features/editor/scene/native-preview-surface.tsx:291-301`:

```ts
// Adaptive preview resolution: cap the delivered frame to the active
// quality mode. Without this, expanded mode asked the shell for up to
// 3840×2160 transport frames for a 720p sequence — render, readback,
// IPC and texture-upload costs all scaled with the viewport and playback
// lagged catastrophically. The cap preserves aspect and never touches
// the sequence or export.
const capped = applyPreviewQualityCap(w, h, previewQuality);
const width = capped.width;
const height = capped.height;
const timer = window.setTimeout(() => resizeNativePreview(width, height), RESIZE_DEBOUNCE_MS);
```

Native hardware cap: `apps/desktop/src-tauri/src/state/transport.rs:544-571` (`adaptive_preview_longest_edge()` → 1920 / 1280 / 640 by GPU+RAM, overridable by `OCTAVIUS_PREVIEW_LONGEST_EDGE` / `OCTAVIUS_PREVIEW_BUDGET`).

**Decision:** do not reimplement this. The UI owns quality-mode policy; native only enforces a hardware ceiling (§5.2).

### 1.2 Fact 2 — SharedBuffer is contract-blocked

`apps/editor-ui/tests/webgpu-preview-contract.test.ts:80-93`:

```ts
test("the canvas never mounts video elements or the SharedBuffer path", () => {
    const src = code(CANVAS_SRC);
    for (const forbidden of [
        "HTMLVideoElement", "SharedBuffer", "CreateSharedBuffer",
        "PostSharedBufferToScript", "<video",
    ]) {
        assert.ok(!src.includes(forbidden), `canvas must not reference ${forbidden}`);
    }
});
```

Also `tests/shared-preview-rate.test.ts:13` and `tests/native-preview-shared-contract.test.ts:13,18`. Raw COM APIs exist in the pinned `webview2-com-sys 0.38.2` but are all `unsafe`; the path was retired in Phase 5 (`native-preview.ts:69-110`).

**Decision:** deferred, conditional (§5.7). It is **one possible future transport alternative, not the only remaining lever** (§5.5.4).

### 1.3 Fact 3 — the two full-frame copies are precisely located

**Copy 1 — GPU readback → owned CPU RGBA Vec**, `rust/export/crates/gpu/src/executor/passes.rs:671-676`:

```rust
let data = buffer_slice.get_mapped_range();
let mut rgba = Vec::with_capacity((row_pitch * readback_h) as usize); // ALLOCATION + destination
for row in 0..readback_h as usize {
    let offset = row * padded_row_pitch as usize;
    rgba.extend_from_slice(&data[offset..offset + row_pitch as usize]); // full-frame COPY
}
```

**Copy 2 — CPU RGBA → ORPV message Vec**, `apps/desktop/src-tauri/src/frame_stream.rs:209-222`:

```rust
let mut message = Vec::with_capacity(HEADER_LEN + pixels.len());       // ALLOCATION
write_header(&mut message, width, height, FLAG_GPU_READBACK, identity, sequence);
message.extend_from_slice(pixels);                                     // full-frame COPY
let sent = matches!(channel.send(InvokeResponseBody::Raw(message)), Ok(())); // takes ownership
```

`RenderedFrame.rgba: Vec<u8>` is declared at `apps/desktop/src-tauri/src/preview_pipeline/snapshot.rs:72-94`.

### 1.4 Fact 4 — frame ownership is a borrow from a ring slot (the critical constraint)

`apps/desktop/src-tauri/src/preview_loop/delivery.rs:111,211-228`:

```rust
let (frame, descriptor, coalesced) = state.preview_delivery.take_latest_blocking(); // frame owned by ring slot
...
state.preview_tap.tap_with_context(&frame, &descriptor, ...);           // borrow #1
...
let (outcome, sequence) = state.frame_stream.send_frame_with_composition(
    &frame, &identity, &state.presentation_sidecar, composition.clone(), // borrow #2 -> &[u8]
);
```

`InvokeResponseBody::Raw(message)` consumes the Vec (`frame_stream.rs:222`), so a conventional native buffer pool cannot reclaim it. Restructuring this is the central investigation (§5.5).

### 1.5 Numerical correction

- 1280×720 = 921,600 px; 3840×2160 = 8,294,400 px → **9× fewer pixels**, not 4×.
- 1920×1080 = 2,073,600 px → **4× fewer pixels** than 4K.

---

## 2. Review disposition

| # | Review item (v1 review) | Decision | Where |
|---|---|---|---|
| 1 | Don't rebuild existing preview-quality system | Accepted | §1.1, no work item |
| 2 | Add native-side resolution safety cap | Accepted with conditions | §5.2, §6 |
| 3 | Use `Arc` for immutable composition identity | Accepted | §5.3.1 |
| 4 | Preserve ORPV v2 and native renderer | Accepted | §3, §8 |
| 5 | Defer SharedBuffer | Accepted | §5.7 |
| 6 | Preserve separate CPU/GPU memory budgets | Accepted | §5.6, §8 |
| 7 | Keep export independent | Accepted | §8 |
| 8 | `Raw(message)` consumes the Vec | Accepted | §1.3–1.4, §5.5 |
| A | Measure the two full-frame copies separately | Accepted | §3, §3.2, §4 |
| B | 2b does not eliminate a copy | Accepted | §5.4 |
| C | Phase 1 boundary tests + cap policy | Accepted | §5.2, §6 |
| D | Phase 3 stays deferred | Accepted | §5.7 |
| — | Memory ledger, 3 resolutions, cold+warm | Accepted | §4, §4.2 |
| — | Frame-buffer ownership investigation | Accepted | §5.5 |
| — | Before/after measurements, not just green tests | Accepted | §7.2 |
| — | Python checker exception | Accepted | §7.3 |

### 2.1 v3 corrections — mapped to actions

| Code | Correction | Action |
|---|---|---|
| A | Square test wrong — cap is maximum, never upscale | §6.4 case 4 `1080×1080 → 1080×1080`; never-upscale rule in §6.2–6.3 |
| B | Native must not duplicate UI quality policy | §5.2 responsibility split; `cap_dimensions(w,h,max_edge)` unchanged; invalid-input policy in §6.3 |
| C | Contiguous readback needs mapped-length validation | §5.4 `expected_len = row_pitch × readback_h`, exact `&data[..expected_len]`, typed error |
| D | Ownership investigation must not assume answer | §5.5.1–5.5.2: 72-byte-headroom representation, pixel-only accessor, mandatory checks, design proposal before code |
| E | SharedBuffer not the only remaining lever | §5.5.4 softened conclusion |
| F | Cache limits must not increase without evidence | §5.6 rewrite in v4 (§2.2 item 2) |
| G | Phase 0 must prove production-path coverage | §4.2 six requirements |
| H | Ownership investigation as decision gate | §5.5 exit gate, Checklist F11 |

### 2.2 v4 corrections (third review) — mapped to actions

| # | Correction required | Action in this document |
|---|---|---|
| 1 | Rounding formula mathematically wrong; ultrawide expectation wrong | §6.2/§6.3 replaced with `floor((d_old·E_eff + E_req/2)/E_req)` in u64/u128; §6.4 case 3 corrected to **1280×536**; rounding rule and tests now agree |
| 2 | Cache-budget contradiction — default vs adaptive tiers | §5.6 rewritten: preserve 60/128 MiB default **and** existing 120/512 MiB & 60/256 MiB RAM tiers; upper bounds = existing supported maximums (120 frames / 512 MiB), never lower; inspect actual callers before choosing |
| 3 | Phase 0 conflates measurement with instrumentation | §3.2 and §4 define four distinct measurements; `readback_us` verified as **total** readback (`core.rs:310-317,337-344`), not isolated CPU copy; `orpv_payload(wire_bytes)` records bytes, not duration — new timer required around `extend_from_slice` |
| 4 | Benchmark edge values ambiguous | §4.1 and §7.1 use longest edges **1280 / 1920 / 3840** (verified `ab_4k_preview.rs:121`: `raster_scale = edge/3840`); harness must confirm ORPV header contains delivered dims |
| 5 | JS typed-array views counted as full-frame copies | §4 ledger splits IPC ArrayBuffer allocation, view objects, actual byte copies, and texture upload |

### 2.3 v5 corrections (fourth review) — mapped to actions

| # | Correction required | Action in this document |
|---|---|---|
| 1 | Hostile-dimension handling can distort aspect ratio | §6.3 rewritten: validate **both original dimensions**, derive scale from the **original** longest edge, scale both dims by the same ratio with wide arithmetic, **never independently clamp an axis**; §6.4 adds hostile rectangular cases (99999×50000 → 1920×960 at cap 1920) and an extreme-aspect rejection case |
| 2 | RAM-tier thresholds overlap / precedence undefined | §5.6 now documents the actual first-match-wins `if / else if / else` ordering at `state/core.rs:321-334` (≥14 GB → 120/512 MiB; 7–14 GB → 60/256 MiB; <7 GB → 60/128 MiB) and records the source-comment drift |
| 3 | `expected_len` snippet not overflow-safe despite checklist | §5.4 code now uses `checked_mul(u128)` + `usize::try_from` with project typed errors on failure; validated length used for both range check and slice |
| — | Phase 0 must **trace and demonstrate** both production call paths | §4.2 requirements 1–2 and §5.1 exit gate strengthened: a harness name or green run is not proof; both `readback_texture` and `FrameStream::send_frame_with_composition` must be traced before the baseline is called production-representative |

### 2.4 v5.1 corrections (fifth review — frozen)

| # | Correction required | Action in this document |
|---|---|---|
| 1 | §6.2 `E_requested` contradicted §6.3 by mentioning pre-clamping | §6.2 now defines `E_requested = max(original_width, original_height)` **after validation, with no pre-clamping**; formula, worked examples and §6.4 cases use that definition consistently |
| 2 | Invalid-input behaviour not expressible with a plain tuple | §6.3.1 defines `CapOutcome { Unchanged, Capped, Invalid(CapInvalid) }`, the exact `preview_configure` fail-closed contract, explicit `(0,0)` vs partial-zero/below-min/rounded-below-min handling, and the `Result<PreviewConfig, PreviewCapError>` IPC-shape check |
| — | Checklist C duplicate `C12` | final guard-rail entry renumbered to `C13`; typed-contract items added as `C14`–`C15` |

No architectural changes, no new phases, no settled decisions reopened.

---

## 3. Full-frame copies and measurement definitions

Distinguish four cost classes. Do **not** sum all per-stage sizes and call the result "peak RAM".

| Cost | Meaning | Example |
|---|---|---|
| **Allocation** | reserving memory | `Vec::with_capacity` at `passes.rs:672`, `frame_stream.rs:209` |
| **Copy** | moving pixel data between buffers | the two full-frame copies in §1.3 |
| **Retention** | keeping buffers alive | ring slots, frame cache, sidecar |
| **Upload** | CPU → GPU transfer | `writeTexture` / `texSubImage2D` |

### 3.1 Copy arithmetic at three resolutions (RGBA8, 4 bytes/pixel)

| Config | Pixels | Bytes/frame | One copy | Two copies/frame | Two copies @ 30 fps |
|---|---:|---:|---:|---:|---:|
| 1280×720 | 921,600 | 3,686,400 (3.52 MiB) | 3.52 MiB | 7.03 MiB | ~211 MiB/s |
| 1920×1080 | 2,073,600 | 8,294,400 (7.91 MiB) | 7.91 MiB | 15.82 MiB | ~474 MiB/s |
| 3840×2160 | 8,294,400 | 33,177,600 (31.64 MiB) | 31.64 MiB | 63.28 MiB | ~1.90 GiB/s |

### 3.2 Four distinct measurements (v4 correction 3)

| Measurement | What it must measure | Source / required instrumentation |
|---|---|---|
| **Readback stage duration** | total `readback_texture` time (GPU staging + map + row copy) | `core.rs:310-317,337-344` wraps the whole call in `t_readback` → `node_timings.readback_us` (`types.rs:228`). Verified: this is **total**, not isolated CPU copy |
| **CPU readback copy duration** | time spent copying mapped bytes into the owned RGBA Vec only (`passes.rs:671-677`) | **must add a separate timer** inside `readback_texture` around the `extend_from_slice` loop; do not reuse `readback_us` |
| **ORPV copy duration** | time in `message.extend_from_slice(pixels)` only (`frame_stream.rs:218`) | **must add a timer** around that call. `orpv_payload(wire_bytes)` at `:222-224` records **bytes**, not duration |
| **ORPV wire bytes** | actual `message.len()` including the 72-byte ORPV header | existing `wire_bytes` at `frame_stream.rs:221`; preserved literal required by `presentation_instrumentation_tests.rs:8-10` |

Also separate **GPU readback/staging** (`get_mapped_range`, buffer map/unmap, `copy_texture_to_buffer` at `passes.rs:576-612`) from the **CPU memory copy** (`extend_from_slice`). They are different operations with different costs. If an existing metric measures the complete operation, it must not be reported as an isolated CPU-copy duration.

Instrumentation added in Phase 0 must not change production behaviour and must preserve the pinned source strings `"orpv_payload(wire_bytes)"` and `"let wire_bytes = message.len() as u64"`.

---

## 4. Memory / copy / retention / upload ledger

Fill with measured values at 1280×720, 1920×1080, 3840×2160, cold and warm:

| Stage | What to measure | Source / hook | Cost class |
|---|---|---|---|
| GPU render target | texture dimensions, format, allocated bytes | `rust/export/crates/gpu`; `resource_budget.rs:26` GPU texture budget 256 MiB | Allocation / retention (VRAM) |
| GPU readback | buffer size, `READBACK_RING_CAPACITY=4` (`readback_ring.rs:31`), slot lifetime, GPU staging time | `readback_ring.rs:71-127`, `passes.rs:576-612` | GPU staging / retention |
| CPU RGBA buffer | allocation bytes, **CPU readback copy duration (§3.2)**, lifetime, owner | `passes.rs:671-677`, `snapshot.rs:78` | Allocation + **Copy 1** + retention |
| Preview ring | occupied slots × `w×h×4`, retained bytes | `ring.rs:7-15` cap 4 (max 8) | Retention |
| ORPV message | allocation size, **ORPV copy duration (§3.2)**, `wire_bytes` incl. header | `frame_stream.rs:209-224` | Allocation + **Copy 2** |
| **Incoming IPC ArrayBuffer** | allocation and ownership of the message arriving in JS | `webgpu-preview-canvas.tsx:121-162` `parseFrame` | Allocation / ownership |
| **JS view objects** | `Uint8Array`/`DataView`/`subarray` object allocations — **views over existing bytes, NOT backing-frame copies** | `parseFrame:125-134`, `computeBlitUniforms` | Small object allocation |
| **Actual JS byte copy** | only if a real full-frame copy occurs — `Uint8Array.from(message as number[])` at `:129` (array fallback path) | `parseFrame:128-129` | Copy (conditional) |
| WebGPU/WebGL texture | dimensions, format, texture allocation + upload duration | `preview-blit-renderers.ts:125-158,322-337,467-477` | Allocation + Upload |

**Rule:** typed-array/DataView views must not be counted as additional full-frame buffers. Only the ArrayBuffer allocation itself and any genuine byte-copy path count.

### 4.1 Baseline harness and correct edge values (v4 correction 4)

The harness accepts a **longest-edge** value, verified at `apps/desktop/src-tauri/src/tests/ab_4k_preview.rs:121`:

```rust
let raster_scale = (edge as f64) / 3840.0_f64;
```

Therefore the correct values for the three target landscape resolutions are:

| Target resolution | Correct `OCTAVIUS_AB_EDGE` (longest edge) | NOT this vertical dimension |
|---|---:|---:|
| 1280×720 | **1280** | ~~720~~ |
| 1920×1080 | **1920** | ~~1080~~ |
| 3840×2160 | **3840** | ~~2160~~ |

Command per resolution:

```
OCTAVIUS_AB_MEDIA=<4k.mp4> OCTAVIUS_AB_EDGE=<1280|1920|3840> OCTAVIUS_AB_FRAMES=20 OCTAVIUS_AB_RUNS=5 `
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --lib ab_4k_live_path -- --ignored --nocapture
```

**Delivered-dimension proof:** the harness must log/record the ORPV header `width`/`height` actually produced (`preview_identity.rs:111-134`, parsed at `webgpu-preview-canvas.tsx:139-140`) and confirm they match the target. Requested edge ≠ delivered edge must not be assumed.

### 4.2 Phase 0 production-path coverage requirements

1. **Trace and demonstrate** that the harness reaches the production `readback_texture` path (`passes.rs:557-691`) and its real mapped-memory copy (`passes.rs:671-677`) — not a synthetic equivalent. The harness name or a green run is not proof; record the traced call chain.
2. **Trace and demonstrate** that the measured ORPV copy is the real `FrameStream::send_frame_with_composition` → `send_rgba_with_composition` → `send_rgba_inner` → `frame_stream.rs:218` copy, not a stand-in; record that call chain too.
3. Record **actual output dimensions from ORPV header**, not requested values (§4.1).
4. Define cold (fresh process / fresh decoder window) and warm (Nth frame after prime) explicitly, consistently across resolutions.
5. Record allocation-site invocation counts separately from global allocator statistics.
6. Record buffer lifetime and overlap; peak memory depends on overlap, not summed sizes.

---

## 5. Revised phase plan

### 5.1 Phase 0 — Baseline and memory ledger (APPROVE with benchmark correction)

- **Objective:** establish measured costs before any edit.
- **Activities:** satisfy §4.2 and §4.1; add the §3.2 timing instrumentation; fill §4 ledger at all three resolutions, cold and warm; record Copy 1 and Copy 2 **durations** separately from byte counters.
- **No production code changes** other than behaviour-preserving instrumentation.
- **Exit gate:** both production call chains traced and demonstrated (§4.2.1–2); ledger complete; delivered dimensions proven from the ORPV header; guard tests green. A harness name or a successful benchmark run alone does not satisfy this gate.
- **Evidence status:** `Not implemented (plan only)`.

### 5.2 Phase 1 — Native resolution safety (APPROVE with rounding corrections)

- **Objective:** enforce hardware ceiling at native boundary **without changing frontend quality-mode semantics**.
- **Evidence:** `state/transport.rs:574-605` explicit branch at `:599` honours sizes up to 3840.
- **Responsibility split:** frontend applies quality mode → native receives **requested dimensions only** → native applies hardware ceiling → native **never increases** requested dimensions. Native has no quality-mode enum.
- **Function in new module:** `cap_dimensions(width, height, max_edge) -> CapOutcome` (typed outcome per §6.3.1) in new `state/preview_cap.rs` (≤100 lines). The caller `preview_configure` consumes the outcome per the §6.3.1 table; wrap the derived (`:575-597`) and explicit (`:599`) branches. Do not substitute a fabricated size on invalid input.
- **Consumers to verify:** live config (`transport.rs:601-606`), live raster (`render.rs:355`), still/scrub (`state/render.rs:264-269`), proxy bake (`service.rs:552`), cache key (`render.rs:466`).
- **Do not touch** governor (`governor.rs:4-9`) or `DRAG_MIN_RASTER_SCALE=0.25` (`render.rs:367`).
- **Must stay green:** `preview_dimensions_are_clamped_at_the_boundary`, `preview_size_follows_canvas_aspect_within_budget`, `preview_config_writes_the_state_the_render_loop_reads`, `preview_config_clamps_a_hostile_size_at_the_boundary`.

### 5.3 Phase 2 — Small allocation reductions (APPROVE conditionally)

#### 5.3.1 Arc identity (APPROVE)
- `sidecar.rs:29,58-65` deep-clones Vec-bearing `CompositionIdentity` every frame; store `Arc`, return `Option<Arc<...>>`, update two call sites. Contained to 105-line file. Removes one small clone — **no full-frame copy removed**.
- **Must stay green:** `sidecar_register_lookup_and_exact_ack`, `sidecar_capacity_evicts_bounded_and_fails_closed`, `sidecar_expiry_is_separate_from_ack`, two `monitor_presentation_integration_tests`.

#### 5.3.2 Cached uniform array (APPROVE conditionally)
- `preview-blit-renderers.ts:54-59` allocates `Float32Array` per frame; cache per renderer instance with `.set()`. Leave bind-group/encoder churn unless measured.
- Verify WebGPU `writeTexture` `bytesPerRow` alignment before touching `uploadPadded` at `:136-139`. **Do not change on assumption.**
- **Must stay green:** `webgpu-preview-contract.test.ts` (11), `preview-frame-identity.test.ts` (11), `native-readback-cost-contract.test.ts`.

### 5.4 Phase 3 — Readback CPU optimisation (APPROVE; not copy elimination)

- `passes.rs:671-677` always loops rows. Add length validation and contiguous branch:

```rust
// Wide, checked arithmetic — casting to usize first does NOT make the
// multiplication overflow-safe and cannot repair an already-overflowed value.
let expected_len_wide = (row_pitch as u128)
    .checked_mul(readback_h as u128)
    .ok_or_else(|| /* project typed error: readback length multiplication overflow */)?;
let expected_len = usize::try_from(expected_len_wide)
    .map_err(|_| /* project typed error: readback length exceeds usize */)?;

if padded_row_pitch == row_pitch {
    if (data.len() as u128) < expected_len_wide {
        return Err(/* project typed error: mapped range shorter than expected payload */);
    }
    rgba.extend_from_slice(&data[..expected_len]);   // validated length only
} else {
    for row in 0..readback_h as usize { /* existing row-by-row unpadding */ }
}
```

- Still **allocates the destination Vec** and **copies the mapped bytes** — a **CPU optimisation only**.
- Verify `row_pitch`/`padded_row_pitch` at `passes.rs:576-587`; drop if never equal on target.
- **Must stay green:** `readback_ring.rs:165,182,189,199` and GPU execution tests.
- Measure **CPU readback copy duration** (§3.2) before/after.

### 5.5 Phase 4 — Frame-buffer ownership investigation (STRONGLY APPROVED — decision gate)

Investigation with written Adopt/Reject verdict, not code. Must not assume SharedBuffer, alter ORPV v2, or rewrite the renderer. **Do not authorise an ownership rewrite based on the diagram alone.**

**Question:** can the existing GPU readback allocation travel through the preview ring and become the ORPV message without another full-frame allocation/copy?

#### 5.5.1 Required representation proposal
```
Owned frame allocation
┌─────────────────────┬───────────────────────────────┐
│ 72-byte headroom    │ RGBA pixel data               │
└─────────────────────┴───────────────────────────────┘
          ↑                          ↑
     ORPV header                Pixel slice
```
The frame must expose a **pixel-only slice** via accessor while retaining ownership of the whole allocation. Header written into prefix immediately before IPC.

#### 5.5.2 Mandatory checks before any ownership code
- `RenderedFrame` pixel offset / accessor design (`snapshot.rs:72-94`).
- All pixel consumers use the accessor, not byte 0 (`render.rs`, `state/render.rs`, `preview_tap`, `frame_stream.rs:194-218`).
- `preview_tap.tap_with_context` completes before ownership moves (`delivery.rs:211`).
- Ring release after Vec move — `Option<Vec<u8>>`? refilling? (`ring.rs:245-270,561-577`).
- Still and historical paths keep current ownership semantics.

#### 5.5.3 Question set
- Q1. Is the 72-byte-headroom representation viable per §5.5.2?
- Q2. Can `send_rgba*` take an owned `Vec<u8>`? Enumerate all call sites incl. 6 inline tests (`frame_stream.rs:263-442`).
- Q3. Ring / `Option<Vec<u8>>` implications.
- Q4. Tap lifetime after send.
- Q5. Tauri `InvokeResponseBody::Raw(Vec<u8>)` contiguous requirement — verify pinned Tauri.
- Q6. Minimum safe design preserving ORPV v2 (72-byte header + contiguous RGBA).

#### 5.5.4 Deliverable and conclusion
Written design proposal + call-site inventory, then **Adopt** (exact change list) or **Reject** (blocking constraints) verdict in Appendix C. SharedBuffer remains **one possible future transport alternative**; rejecting headroom does **not** rule out other ORPV-compatible ownership designs (different frame representation, reusable readback destination, move-based transport construction).

**Exit gate:** written verdict before **any copy-related code** (Checklist F11).

### 5.6 Phase 5 — Cache-bound hardening (CORRECTED: preserve adaptive RAM tiers)

- **Documented configuration (do not change any of these):**

| Precedence | Condition (`state/core.rs:321-334`) | Frame capacity | Byte budget | Source |
|---:|---|---:|---:|---|
| 1st (checked first) | `ram_bytes >= 14 GiB` | 120 | 512 MiB | `state/core.rs:321-324` |
| 2nd (`else if`) | `ram_bytes >= 7 GiB` (i.e. 7–14 GiB) | 60 | 256 MiB | `state/core.rs:325-328` |
| 3rd (`else`) | `ram_bytes < 7 GiB` | 60 | 128 MiB (defaults) | `state/core.rs:329-334` |
| Standalone default | not RAM-tiered (e.g. no `AppState` tier path) | 60 | 128 MiB | `frame_cache.rs:118,135` |

**Effective precedence (do not reinterpret):** the branches are a single first-match-wins `if / else if / else` chain, so a 10 GiB host takes the **second** branch (60 / 256 MiB), not the first and not the default. The `else` branch therefore means `< 7 GiB`, not `< 8 GiB` — the source comment at `state/core.rs:329` says "< 8 GB RAM", which is **comment drift against the actual `>= 7 GB` predicate**; document it, do not silently change the condition.

- **Hazard:** `frame_cache.rs:156-179` clamps only `.max(1)` — no upper ceiling — and `commands/cache.rs:46-47` (`octavius_cache_set_capacity`, allowlisted) can set any runtime value.
- **Corrected policy:** distinguish **default** (60/128 MiB) from **maximum already-supported adaptive configuration** (120 frames / 512 MiB). Preserve existing RAM-tier behaviour. Introduce upper bounds that prevent values **exceeding the existing supported limits** — 120 frames and 512 MiB. **Do not lower the ceiling to 60/128 MiB** (that would silently remove existing higher-memory configurations) and do not increase any limit.
- **Mandatory pre-step:** inspect actual callers of `with_byte_budget`, `set_capacity`, `set_byte_budget` (`frame_cache.rs:156-231`, `state/core.rs:321-334`, `commands/cache.rs:46-47`, `native-cache-contract.test.ts:62`) before choosing the exact bounds.
- **Ring memory note (payload sizes, NOT measured peak):** 8 slots × frame = 28.13 MiB @720p, 63.28 MiB @1080p, 253.13 MiB @4K. Ring capacity and cache limits must be considered together.
- **Must stay green:** `state_cache_tests.rs:233-241` (hardcodes 60/120), `the_byte_budget_evicts_before_the_count_capacity_does`, `the_cpu_and_gpu_budgets_are_separate_constants` (`frame_cache.rs:428,493`), `native-cache-contract.test.ts:62`.

### 5.7 Phase 6 — SharedBuffer transport (DEFERRED)

Reopen only if §5.5 reports unavoidable copies and §5.1 shows they dominate. Requirements: unsafe COM bridge; native↔JS lifetime/sync; ack/cancellation (`sidecar.rs:69-91`, `preview_stream.rs:99-127`); three contract-test changes; N14/N23 main-thread fixes; independent audit. Still does not eliminate the final browser GPU upload; prior ORPV copy ≈124 µs.

### 5.8 Explicit non-change
Native ORPV message pooling not attempted: `Raw(message)` consumes the Vec (`frame_stream.rs:222`). Revisited only via §5.5.

---

## 6. Cap algorithm, integer rounding and test matrix

### 6.1 Responsibility split
Frontend selects quality mode → produces requested dimensions. Native `cap_dimensions(w,h,max_edge)` receives **requested dimensions only**; applies hardware ceiling; never upscales; no quality-mode knowledge.

### 6.2 Correct integer scaling formula (v4 correction 1)

Let:
- `d_old` = an input dimension (width or height),
- `E_requested = max(original_width, original_height)` **after input validation, with no dimension or longest-edge pre-clamping** (v5.1 correction),
- `E_effective = min(E_requested, E_hardware)`.

These definitions are used consistently by the formula, by §6.3, and by every worked example and §6.4 test case. No step clamps `E_requested` to a maximum before computing the scale; hostile large dimensions are handled by the uniform-scale policy in §6.3.

If `E_requested <= E_effective`: **no scaling** (never upscale).

Otherwise, for each dimension:

```
d_new = floor( (d_old · E_effective + E_requested / 2) / E_requested )
```

**Use `u64` or `u128` for the multiplication** — never multiply hostile `u32` dimensions with `u32` arithmetic. `E_requested / 2` is integer division (round-half-up bias for the scaled result).

Worked check — ultrawide 3440×1440, `E_effective=1280`, `E_requested=3440`:
```
width  = floor((3440·1280 + 1720)/3440) = floor(4404920/3440) = 1280
height = floor((1440·1280 + 1720)/3440) = floor(1844920/3440) = floor(536.31…) = 536
```
→ **1280×536**, matching §6.4 case 3. (The previous v3 formula `(x*E+E/2)/E` merely rounded `x` and produced 535 — incorrect.)

### 6.3 Deterministic rounding and invalid-input policy
- **Rounding:** the §6.2 integer formula only — round-half-up, wide arithmetic, reproducible across platforms. The formula and every expected test value must agree before implementation.
**Hostile-input policy operates on the dimensions themselves, not just `E_requested` (v5 correction 1):**

1. **Validate both original dimensions.** Zero, or either dimension `< MIN_DIMENSION (16)`, is invalid — fail closed / deterministic fallback to the derive branch. Never upscale a small input to 16.
2. **Compute the scale from the original longest edge and the effective hardware cap** using u128 arithmetic — do **not** pre-clamp `E_requested` to 3840 and do not clamp an axis independently. `E_hardware` arrives already clamped to `[16,3840]` by `adaptive_preview_longest_edge()` (`transport.rs:549`).
3. **Scale both original dimensions by the same ratio** using the §6.2 formula. A hostile 99999×50000 with cap 1920 yields 1920×960 (aspect preserved), never a square.
4. **Validate the results, do not independently clamp an axis.** Require both results in `[MIN_DIMENSION, MAX_DIMENSION]`; if the short edge rounds below 16 for an extreme aspect, **fail closed** rather than clamping it up (clamping would distort aspect or upscale).
5. **Never upscale:** if `E_requested <= E_effective`, return the validated originals unchanged.

- **Zero `(0,0)`:** handled by existing derive branch (`transport.rs:575-597`); cap function not called with `(0,0)` from that branch.
- **One dimension zero:** invalid — fail closed / deterministic fallback to derive; never produce a zero-sized transport.
- **Extreme aspect:** after uniform scaling, if either result falls outside `[16,3840]`, fail closed rather than distort.
- **Cap is a maximum, not a target — NEVER upscale.**

#### 6.3.1 Invalid-input contract between `cap_dimensions` and `preview_configure` (v5.1 correction 2)

A plain `(u32, u32)` cannot tell the caller whether the input was invalid or whether scaling occurred. The function signature is therefore **typed**, not a bare tuple:

```rust
pub(crate) enum CapOutcome {
    Unchanged { width: u32, height: u32 },   // valid; E_requested <= E_effective
    Capped    { width: u32, height: u32 },   // valid; uniform §6.2 scaling applied
    Invalid(CapInvalid),                     // must never reach the renderer
}

pub(crate) enum CapInvalid {
    BothZero,            // (0,0) — informational; never passed here by the caller
    PartialZero,         // (width,0) or (0,height) — invalid explicit dimension
    BelowMinimum,        // either original dimension < 16
    RoundedBelowMinimum, // uniform scaling produced a short edge < 16 (extreme aspect)
}

pub(crate) fn cap_dimensions(width: u32, height: u32, max_edge: u32) -> CapOutcome;
```

Caller contract in `preview_configure` (`state/transport.rs:574-617`):

| `CapOutcome` | Caller behaviour |
|---|---|
| `Unchanged{..}` / `Capped{..}` | publish `PreviewConfig { enabled, width, height }` (`transport.rs:601-606`), bump preview generation (`:609`), warm GPU if enabled (`:613-615`) — exactly as today |
| `Invalid(_)` | **fail closed**: do **not** publish a `PreviewConfig`, do **not** bump generation, do **not** start a render, retain the previously published config, and surface a typed error to `octavius_preview_config` (`commands/preview.rs:615-622`) |

Explicit distinctions required of the contract:
- **`(0,0)`** is handled by the existing derive branch (`transport.rs:575-597`); `cap_dimensions` is never called with it. It is *not* treated as an invalid explicit request.
- **`(width,0)` / `(0,height)`** are invalid explicit dimensions → `CapInvalid::PartialZero`.
- **Below-minimum** originals → `CapInvalid::BelowMinimum`; no upscaling.
- **Extreme aspect** whose uniform-scaled short edge falls below 16 → `CapInvalid::RoundedBelowMinimum`; no axis clamp.
- The caller must **never** substitute a fabricated size (e.g. `max(16, x)`) that could be mistaken for a valid preview size.

`octavius_preview_config` currently returns `PreviewConfig` (not `Result`). To surface `Invalid` without a silent fallback, its return type must become `Result<PreviewConfig, PreviewCapError>` (and `preview_configure` must return the same). This is an IPC-visible shape change: before implementation, verify the impact on `apps/editor-ui/tests/native-preview-driver-contract.test.ts` and `verify/bridge-wiring-allowlist.json`. If the team chooses not to change the IPC shape, that alternative must be recorded as an explicit architecture decision — the coder must not silently retain the previous config and call it success.

### 6.4 Test matrix (17 cases; expected values use §6.2 formula and §6.3 hostile policy)

| # | Case | Input | Expected |
|---|---|---|---|
| 1 | landscape 1080p | 1920×1080, cap 1280 | 1280×720 |
| 2 | portrait 1080p | 1080×1920, cap 1280 | 720×1280 |
| 3 | **ultrawide (corrected)** | 3440×1440, cap 1280 | **1280×536** |
| 4 | square | 1080×1080, cap 1280 | 1080×1080 — no upscale |
| 5 | small explicit | 320×240, cap 1280 | 320×240 |
| 6 | zero dimensions | (0,0) | derive branch |
| 7 | performance cap | 3840×2160, cap 960 | 960×540 |
| 8 | quality cap | 3840×2160, cap 1920 | 1920×1080 |
| 9 | full under hardware cap | 3840×2160, hardware 1280 | 1280×720 |
| 10 | hardware override | env edge=640 | ≤640 longest edge |
| 11 | explicit 3840 under 1280 hardware | 3840×2160 | 1280×720 |
| 12 | hostile square | 99999×99999, cap 1920 | 1920×1920 — original aspect preserved |
| 13 | **hostile rectangle (v5)** | 99999×50000, cap 1920 | **1920×960** — uniform scale, not 3840×3840 |
| 14 | hostile rectangle, portrait | 50000×99999, cap 1280 | 640×1280 — uniform scale |
| 15 | extreme aspect rejection | 3840×16, cap 1280 | scaled short edge <16 → fail closed, no axis clamp |
| 16 | one dimension zero | 1920×0 | deterministic invalid-input rule |
| 17 | below minimum | 8×8 | deterministic invalid-input rule, no upscale/distortion |

---

## 7. Verification ladder

### 7.1 Exact commands (tiered per skill §11.5)

```
0. BASELINE (Phase 0) — per longest edge 1280 / 1920 / 3840:
   OCTAVIUS_AB_MEDIA=<4k.mp4> OCTAVIUS_AB_EDGE=<1280|1920|3840> OCTAVIUS_AB_FRAMES=20 OCTAVIUS_AB_RUNS=5 `
     cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --lib ab_4k_live_path -- --ignored --nocapture
   (also: confirm ORPV header reports the delivered target dimensions — §4.1)

1. cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml
2. cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib frame_stream -- --nocapture
3. cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib preview_ring -- --nocapture
4. cargo test --manifest-path rust/engine/Cargo.toml -p octavius-playback --lib frame_cache
5. cargo test --lib --manifest-path apps/desktop/src-tauri/Cargo.toml --no-default-features -- `
     --skip preview_pipeline::tests::waker_wakes_parked_waiter
6. cargo test --manifest-path rust/engine/Cargo.toml -p octavius-playback -p octavius-core -p octavius-app
7. pnpm --dir apps/editor-ui test   (focused: webgpu-preview-contract, preview-frame-identity, preview-quality,
                                     native-cache-contract, shared-preview-rate, native-preview-shared-contract)
8. node verify/bridge-wiring-gate.mjs
9. LINE LIMITS — see §7.3
```

Baseline (last recorded, `docs/30_PREVIEW_PERFORMANCE/preview-performance/PREVIEW_REPAIR_TEST_LEDGER.md:138`): desktop lib suite **1141 passed / 0 failed / 1 ignored / 1 filtered**. Known flake: `preview_pipeline/tests.rs:1739`. Report exact counts; never infer or round.

### 7.2 Before/after performance comparisons

Green tests alone insufficient. For each adopted phase record before/after p50/p95/max at all three resolutions, cold and warm, for: total readback duration; **CPU readback copy duration**; **ORPV copy duration**; ORPV wire bytes; allocation-site counts; delivered dimensions; overlap-aware peak CPU/GPU memory.

### 7.3 Line-limit tooling exception
- Prescribed checker `python rust/engine/crates/octavius-vcs/scripts/check_line_limits.py` exists.
- No Node/Rust line-limit checker in repo; Biome is lint/format only.
- **Decision:** document Python script as explicit approved exception; adding a Node checker is a separate approved tooling task.
- New logic in focused ≤320-line modules; grandfathered files get surgical edits.

---

## 8. Risk register

| Risk | Guard |
|---|---|
| ORPV header/layout changed | `header_layout_matches_the_v2_contract`, `preview_frame_payload_matches_the_ui_contract`, `preview-frame-identity.test.ts` |
| Instrumented expressions renamed | `presentation_instrumentation_tests.rs:8-10` |
| SharedBuffer strings reintroduced | `webgpu-preview-contract.test.ts:80-93` |
| Governor changed | 6 governor tests in `browser_perception_tests.rs` |
| CPU budget = GPU budget | `the_cpu_and_gpu_budgets_are_separate_constants` |
| **Rounding formula / test expectation mismatch** | §6.2 u64/u128 formula + §6.4 values computed from it; case 3 = 536 |
| **Adaptive RAM tiers removed by clamping** | §5.6 preserves 120/512 MiB and 60/256 MiB; upper bound = existing max only |
| **Total readback reported as CPU copy** | §3.2 four distinct measurement definitions |
| **ORPV bytes reported as duration** | §3.2 new timer around `frame_stream.rs:218` |
| **Wrong benchmark resolution** | §4.1 longest edges 1280/1920/3840 + delivered-header proof |
| **JS views counted as frame copies** | §4 ledger row split |
| **Hostile rectangle distorted into a square** | §6.3 dimension-based hostile policy; §6.4 cases 12–15 incl. 99999×50000 → 1920×960 |
| **RAM-tier precedence silently reinterpreted** | §5.6 first-match-wins `if / else if / else` at `state/core.rs:321-334`; source-comment drift recorded |
| **`expected_len` overflow in boundary validation** | §5.4 `checked_mul(u128)` + `usize::try_from` + typed errors |
| Unrepresentative Phase 0 | §4.2 requirements 1–2 require traced call chains, not a harness name or green run |
| Silent edit loss / state divergence | no state-model changes; VCS publication gate untouched |
| Claiming memory saved without evidence | §3.2, §4.2, §7.2 |
| **§6.2 / §6.3 definition contradiction** | §6.2 defines `E_requested` from originals with no pre-clamp; all examples and tests use that definition |
| **Invalid size silently published as valid** | §6.3.1 typed `CapOutcome`; `Invalid` fails closed with no publication/generation bump; driver-contract + allowlist check |

---

## 9. Master checklists

### Checklist A — Pre-implementation
- [ ] A1. Confirm plan-only; no code changes yet.
- [ ] A2. Confirm `docs/AGENTS.md` directive disregarded.
- [ ] A3. Confirm effective quality mode from `localStorage["octavius.preview.quality"]`.
- [ ] A4. Confirm hardware cap from `adaptive_preview_longest_edge()`.
- [ ] A5. Confirm 4K test media exists.
- [ ] A6. Record baseline guard-suite result verbatim.
- [ ] A7. Approve §7.3 line-limit exception in writing.

### Checklist B — Phase 0 baseline & ledger
- [ ] B1. Use longest edges **1280 / 1920 / 3840** (not 720/1080/2160).
- [ ] B2. **Trace and record the call chain proving the harness reaches production `readback_texture` and its real mapped-memory copy** — a harness name or green run is not proof.
- [ ] B3. **Trace and record the call chain proving the measured copy is real `FrameStream::send_frame_with_composition` → `send_rgba_inner` → `frame_stream.rs:218`** — not a stand-in.
- [ ] B4. Record **actual delivered dimensions from ORPV header**, not requested.
- [ ] B5. Define cold vs warm explicitly; apply consistently.
- [ ] B6. Add timer for **CPU readback copy** independent of `readback_us`.
- [ ] B7. Add timer for **ORPV copy** around `frame_stream.rs:218`; keep `wire_bytes` byte counter separate.
- [ ] B8. Record total readback, CPU copy, ORPV copy, and wire bytes as four distinct values.
- [ ] B9. Record allocation-site invocation counts separately from global stats.
- [ ] B10. Record buffer lifetime/overlap; do not sum sizes as peak RAM.
- [ ] B11. Count JS typed-array views as view objects, **not** full-frame buffers.
- [ ] B12. Fill §4 ledger; confirm §3.1 arithmetic within tolerance; save to Appendix B.

### Checklist C — Phase 1 native cap
- [ ] C1. Create `state/preview_cap.rs` (≤100 lines).
- [ ] C2. Native receives requested dims only — no quality-mode enum.
- [ ] C3. Frontend quality semantics unchanged.
- [ ] C4. `E_effective = min(E_requested, E_hardware)`; never upscale.
- [ ] C5. **Use §6.2 integer formula with u64/u128** — no float scaling, no u32 multiplication of hostile dims.
- [ ] C6. Two-line wrap covers derived and explicit branches.
- [ ] C7. Verify five consumers receive capped size.
- [ ] C8. Governor and `DRAG_MIN_RASTER_SCALE=0.25` untouched.
- [ ] C9. Deterministic invalid-input policy implemented.
- [ ] C10. **Ultrawide expects 1280×536; square expects 1080×1080.**
- [ ] C11. All 17 §6.4 cases pass; formula, hostile-input policy and expectations agree.
- [ ] C12. Hostile rectangle 99999×50000 → 1920×960 (aspect preserved, never square).
- [ ] C13. Guard-rail tests pass.
- [ ] C14. **Typed outcome contract implemented** (`Unchanged` / `Capped` / `Invalid`); invalid inputs fail closed with no publication, no generation bump and no fabricated size (§6.3.1).
- [ ] C15. `(0,0)` stays on the derive branch; partial-zero, below-minimum and rounded-below-minimum produce distinct `CapInvalid` variants; IPC `Result` shape impact checked against driver contract tests and bridge allowlist (§6.3.1).

### Checklist D — Phase 2 small allocations
- [ ] D1. `Arc<CompositionIdentity>` in sidecar; two call sites updated.
- [ ] D2. Sidecar + integration tests pass.
- [ ] D3. Confirm `writeTexture` alignment before touching `uploadPadded`.
- [ ] D4. `Float32Array` cached with `.set()`.
- [ ] D5. Contract tests pass; report as small-allocation removal only.

### Checklist E — Phase 3 readback
- [ ] E1. Verify pitch derivation at `passes.rs:576-587`.
- [ ] E2. `expected_len` computed with **checked wide arithmetic** (`checked_mul(u128)`) and `usize::try_from`; multiplication/conversion failure returns project typed error. Casting operands to `usize` alone is not sufficient.
- [ ] E3. Mapped range validated against the **validated wide length**; exact `&data[..expected_len]` copied; project typed error on short range.
- [ ] E4. Contiguous branch only if pitch condition is real.
- [ ] E5. `readback_ring` + GPU execution tests pass.
- [ ] E6. **CPU readback copy duration (§3.2) measured before/after.**
- [ ] E7. Document: CPU optimisation only — Copy 1 still allocates and copies.

### Checklist F — Phase 4 ownership investigation (DECISION GATE)
- [ ] F1. Trace full chain with current line numbers.
- [ ] F2. Write 72-byte-headroom representation proposal.
- [ ] F3. Confirm pixel-only accessor design in `RenderedFrame`.
- [ ] F4. Inventory all pixel consumers; confirm accessor use.
- [ ] F5. Confirm tap completes before ownership moves.
- [ ] F6. Confirm ring release after Vec move.
- [ ] F7. Confirm still/historical paths unchanged.
- [ ] F8. Answer Q2 with complete call-site list incl. 6 inline tests.
- [ ] F9. Answer Q3–Q5 with evidence.
- [ ] F10. Answer Q6 (minimum safe design preserving ORPV v2).
- [ ] F11. **Written Adopt/Reject verdict in Appendix C before any copy-related code.**
- [ ] F12. If Reject: document blocking constraints + other ORPV-compatible designs not ruled out.
- [ ] F13. If Adopt: focused tests designed first; §4 ledger re-measured.
- [ ] F14. No SharedBuffer assumed; ORPV v2/renderer unchanged; rewrite not authorised by diagram alone.

### Checklist G — Phase 5 cache bounds
- [ ] G1. **Inspect actual callers** of `with_byte_budget`, `set_capacity`, `set_byte_budget`.
- [ ] G2. **Preserve 60/128 default AND 120/512 and 60/256 adaptive tiers, with the actual first-match-wins precedence at `state/core.rs:321-334`** (≥14 GiB → 120/512; 7–14 GiB → 60/256; <7 GiB → 60/128). Record the `<8 GB` source-comment drift; do not change the predicate.
- [ ] G3. Upper bounds = existing supported maximums (120 frames / 512 MiB) only — never lower, never raise.
- [ ] G4. Add bounds via small helper module.
- [ ] G5. CPU budget distinct from GPU texture budget.
- [ ] G6. Ring/cache considered together with §5.6 payload table labelled payload-not-peak.
- [ ] G7. `state_cache_tests.rs:233-241`, `frame_cache.rs:428,493`, `native-cache-contract.test.ts:62` pass.

### Checklist H — Phase 6 SharedBuffer gate (deferred)
- [ ] H1. Ownership verdict says copies unavoidable AND measurements show they dominate.
- [ ] H2. Architecture decision approved for three contract-test changes.
- [ ] H3. Unsafe COM bridge design reviewed.
- [ ] H4. Ack/cancellation correctness specified.
- [ ] H5. N14/N23 main-thread fixes planned.
- [ ] H6. Independent audit scheduled.
- [ ] H7. Acknowledge final browser GPU upload remains.

### Checklist I — Final acceptance
- [ ] I1. Every adopted phase has before/after §7.2 measurements, not just green tests.
- [ ] I2. Full §7.1 ladder with exact counts.
- [ ] I3. Line-limit check under §7.3 exception; new modules ≤320 lines.
- [ ] I4. Bridge-wiring gate passes, no new unwired commands.
- [ ] I5. ORPV v2, renderer, UI, export independence, quality semantics, adaptive RAM tiers unchanged.
- [ ] I6. Each item reported at true evidence state (skill §16).
- [ ] I7. Known limitations and remaining work recorded here before completion.

---

## 10. Evidence status and effort summary

| Phase | Effort | Evidence status at plan time |
|---|---|---|
| Resolution cap (already shipped) | 0 | `Implemented · Contract-tested` |
| Phase 0 baseline & ledger | 1 d (timing instrumentation + production-path proof) | `Not implemented (plan only)` |
| Phase 1 native cap | 0.5 d | `Not implemented (plan only)` |
| Phase 2 small allocations | 0.5–1 d | `Not implemented (plan only)` |
| Phase 3 readback | 0.5 d | `Not implemented (plan only)` |
| Phase 4 ownership investigation (gate) | 1–2 d | `Not implemented (plan only)` |
| Phase 5 cache bounds | 0.5 d | `Not implemented (plan only)` |
| Phase 6 SharedBuffer | 1–2 w + audit | `Deferred` |

**Committed work: ~4–5.5 days.** Highest-value deliverable remains the Phase 4 verdict on whether the readback allocation can travel through the ring and become the ORPV message without another full-frame copy.

**Final note:** the architecture is approved; these are specification corrections, not a redesign. Implementation remains unauthorised until §2.2 items are accepted and Phase 0 completes.

---

## Appendix B — Phase 0 measurement ledger (to be filled during implementation)

| Measurement | 720p cold | 720p warm | 1080p cold | 1080p warm | 4K cold | 4K warm |
|---|---|---|---|---|---|---|
| Target dims (requested) | | | | | | |
| **Delivered dims (ORPV header)** | | | | | | |
| GPU render target bytes | | | | | | |
| GPU readback buffer bytes / staging time | | | | | | |
| CPU RGBA allocation bytes / count | | | | | | |
| **CPU readback copy duration p50/p95** | | | | | | |
| Total readback duration p50/p95 | | | | | | |
| Ring retained bytes / slots | | | | | | |
| ORPV message bytes (incl. 72B header) / alloc count | | | | | | |
| **ORPV copy duration p50/p95** | | | | | | |
| IPC ArrayBuffer allocation (JS) | | | | | | |
| JS view objects (not frame copies) | | | | | | |
| Actual JS byte-copy path used? | | | | | | |
| WebGPU/WebGL texture + upload µs | | | | | | |
| Peak CPU memory (overlap-aware) | | | | | | |
| Peak GPU memory (overlap-aware) | | | | | | |

## Appendix C — Phase 4 ownership verdict (to be filled during implementation)

- Representation proposal:
- Pixel accessor design (`RenderedFrame` offset):
- Pixel-consumer inventory (file:line):
- Tap-before-move confirmation:
- Ring release / `Option<Vec<u8>>` decision:
- Still / historical path impact:
- Q1–Q6 answers with evidence:
- **VERDICT:** `Adopt` (change list) / `Reject` (blocking constraints + other ORPV-compatible designs not ruled out):
- Auditor / date:
