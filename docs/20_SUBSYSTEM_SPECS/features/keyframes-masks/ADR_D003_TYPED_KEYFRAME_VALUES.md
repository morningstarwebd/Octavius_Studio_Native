# ADR D-003 — Typed keyframe values in the export protocol

**Status:** Approved by owner with conditions (2026-11-27); implemented across Rust protocol/runtime/evaluator, TS writer/types and connector in one coordinated change. No project schema migration. See `KEYFRAME_MODERNIZATION_CHECKLIST.md` for evidence.
**Date:** 2026-11-27
**Owner area:** export protocol / snapshot / keyframe value model
**Related:** `KEYFRAME_MODERNIZATION_SPEC.md` §13 D-003, `KEYFRAME_MODERNIZATION_CHECKLIST.md`

---

## 1. Decision in one paragraph

Add an **optional, additive typed payload** to the existing export `Keyframe` structure and keep the current numeric `value: f64` as the scalar projection. Do not widen `value`, do not bump `SNAPSHOT_VERSION`, and do not create a second value type system. The typed payload must be produced by the existing canonicalizer, carried verbatim through the runtime projection, interpreted consistently by Rust evaluator, WASM math, React editor and connector, and preserved (not dropped) on serialization. Values unsupported by the evaluator must be rejected or explicitly held — never silently turned into `0`, an empty object, or a default interpolation.

---

## 2. Current data structures and call-site evidence

### 2.1 Wire / protocol owner

- `rust/export/crates/protocol/src/snapshot.rs:3-6` — `SNAPSHOT_VERSION: u32 = 2`.
- `:69-102` — `ExportSnapshot`, `version: u32`, `evaluator_version: u32`, `scene_revision: u32`, `keyframes_by_clip` at `:93-94`.
- `:268-279` — `ExportKeyframeTrack { property, keyframes, default_value: f64, value_type_name: Option<String> }`. This is the only type hint, and it is a free-form string.
- `:281-282` — `KeyframeHandle = [f64; 2]`.
- `:284-330` — `Keyframe { id: String, time: f64, value: f64, interpolation: String, handles, outgoing/incoming_interpolation, out_handle, in_handle, preset_id, preset_params }`. Additive fields already use `#[serde(default, alias = ..., skip_serializing_if = "Option::is_none")]` — the pattern to follow.
- No `deny_unknown_fields` anywhere in the protocol; unknown JSON keys are currently **dropped**, not preserved.

### 2.2 Runtime projection

- `rust/export/crates/snapshot/src/project_state.rs:154-174` — runtime `KeyframeTrack { property, keyframes, default_value }` and `Keyframe { time, value: f64, interpolation, handles, preset }`.
- `:312-349` — conversion copies `value: k.value` verbatim (`:328`) but **never reads `kt.value_type_name`** (track built `:321-343`).
- `:176-185` — `from_snapshot` runs `validate_snapshot` and bails on structural errors.

### 2.3 Evaluator / sampler

- `rust/export/crates/curves/src/sampler.rs:10-19` — `CurveKeyframe.value: f64`.
- `:57-82` — `sample_track` performs scalar lerp `a.value + (b.value - a.value) * progressed` at `:81`. It cannot interpolate color, vector, bool, text, curve points or paths.
- `rust/export/crates/curves-wasm/src/lib.rs:7-9,21-131` — WASM ABI is numeric only (`f64`/`u32`), exporting preset/bezier math. **No keyframe payload crosses WASM**, so this ADR needs no ABI change.

### 2.4 Producer / editor mirrors

- `rust/engine/crates/octavius-core/src/keyframes.rs:649-703` — `canonical_keyframe_tracks` is the single dispatcher.
- `:634-647` — `number_value()` maps `Value::Number → f64`, `String → parse`, `Bool → 1/0`, everything else → **0** (the defect this ADR must remove).
- `:705-737` — `emit_canonical` builds `ner_snapshot::Keyframe { value: number_value(&k.value) * scale, ... }` at `:718` and copies handles/preset at `:720-733`, but drops `track.value_type_name`.
- TS editor: `render/export/types.ts:215,236,253-259` — `ExportKeyValue = number | string | boolean`; `valueTypeName?: string`.
- TS writer: `render/export/snapshot-canonicalize.ts:101-123` — `toNumber(v) = typeof v === "number" ? v : Number(v) || 0` at `:102-103`; emits `value` at `:109`, copies handles/preset at `:111-118`, `valueTypeName` at `:121`, and preserves tracks it does not recognize at `:239-244`.
- TS evaluator: `engine/keyframe-engine/part_01.ts:36-38,87-100,245-303` — already has typed `KeyValue`, `KeyValueTypeName = "number"|"color"|"boolean"|"enum"`, `inferValueTypeName`, `isDiscrete`, and `sampleKeyValue` with discrete hold (`:278-281`) and per-channel hex color interpolation (`:287-298`).
- Connector mirror: `connector/src/types/snapshot.ts:4-7,102-142` — manually kept in sync; classifier consumes values as `unknown` (`classifier/rules.ts:72`, `classifier.ts:239`).

### 2.5 Non-scalar values in practice today

| Domain | Current representation | Risk |
|---|---|---|
| Effect params (scalar) | `effect.{id}.{param}` f64 tracks | fine |
| Boolean / enum effect params | raw `false`/`true` in TS canonicalizer (`keyframe-canonicalize-effects.test.ts:128-141`) | would fail Rust `f64` decode |
| Color keyframes | `#rrggbb` string, per-channel interpolation in TS (`part_01.ts:102-117,287-298`) | collapses to 0 in Rust |
| Masks | six scalar channels `mask.{id}.{a|b|c|d|tx|ty}` (`snapshot.rs:40-42`) | fine, but geometry is `details` JSON |
| Curves (Lumetri) | point arrays in effect `params` JSON (`from_browser.rs:162-190`), not keyframes | outside keyframe model |
| Text / caption | clip type + `details`, no text keyframe value | outside keyframe model |

---

## 3. Proposed additive representation

Add to `Keyframe` in `protocol/src/snapshot.rs`, following the existing additive-field pattern:

```rust
#[serde(default, skip_serializing_if = "Option::is_none", alias = "typedValue")]
pub typed_value: Option<TypedKeyValue>,

#[serde(flatten)]
pub extra: HashMap<String, serde_json::Value>,
```

`TypedKeyValue` is an enum in the **protocol crate** (one owner), with variants:

```text
Number(f64) | Vec2([f64; 2]) | Vec3([f64; 3]) | Color([f32; 4])
Bool(bool) | Choice(u32) | Text(String)
Curve(Vec<[f32; 2]>) | Path(/* existing Bézier path form */)
Unknown(serde_json::Value)   // forward compatibility, preserved verbatim
```

Rules:

1. `value: f64` **remains** and is the scalar projection for `Number`; for other variants it is a best-effort numeric projection, never the authority.
2. `value_type_name` remains a wire string for compatibility, but is validated against the known set; unknown strings are preserved, not normalized.
3. `extra` is a `#[serde(flatten)]` bag so unknown fields from a newer writer survive a round trip through this reader.
4. Interpolation stays a separate field. Discrete domains (`Bool`, `Choice`, `Text`) are evaluated with hold semantics by the typed sampler.

---

## 4. One owner chain

| Layer | File | Responsibility |
|---|---|---|
| Wire | `protocol/src/snapshot.rs` | Defines `TypedKeyValue`, `typed_value`, `extra`; canonical name constants stay here |
| Runtime | `snapshot/src/project_state.rs:154-174,312-349` | Carries the payload into runtime `Keyframe`/`KeyframeTrack`; stops dropping `value_type_name` |
| Producer | `octavius-core/src/keyframes.rs:649-737` | `canonical_keyframe_tracks` / `emit_canonical` populate the payload from the editor model; `number_value()` no longer used for non-scalar domains |
| TS writer | `render/export/snapshot-canonicalize.ts:101-123` | Emits the same shape as a projection, spreads unknown keys through |
| TS evaluator / UI | `engine/keyframe-engine/part_01.ts:245-303` | `sampleKeyValue` already typed; align its semantics with Rust typed sampling |
| Connector | `connector/src/types/snapshot.ts` | Manually synced mirror; classifier treats values as `unknown`, so it will not reject the new field |
| WASM | `curves-wasm/src/lib.rs` | Unchanged: numeric easing/bezier math only |

**Do not** add a second typed-value model in `ner-curves`; `CurveKeyframe` stays scalar. Add a typed sampling entry point that delegates easing progress to `ner_curves::segment_progress` and applies the result component-wise to Vec/Color/Path, with hold for discrete domains.

---

## 5. Versioning, capability negotiation and compatibility

- `SNAPSHOT_VERSION` stays `2`. The new field is optional with a default, so old readers ignore it and old projects load unchanged. A breaking change would bump the version and be caught by the hard equality gate in `snapshot/validate.rs:112-118`.
- `SCHEMA_VERSION = 1` handshake in `protocol/src/messages.rs:17-18,79` is advertised but **never checked** (gap audit `native-export-technology-gap-audit.md:156,278,286`). Do not rely on it for typed-value negotiation.
- Capability detection is **presence-based**: a reader that sees `typed_value` uses it; otherwise it falls back to `value: f64`. Add a capability entry to `protocol/src/capabilities.rs:5-48` only if the runtime needs to advertise the feature; no handshake change is required.
- Because old readers silently drop unknown fields, the Rust writer, TS writer and connector mirror must ship in the same release. This is a release-coordination constraint, not a schema gate.
- Project-file format (`octavius-format/src/lib.rs:28-40,139-223`) needs **no migration**: optional field, default on absence, lenient unknown keys (`gate2.rs:447-474` proves unknown top-level keys are tolerated).
- VCS canonical identity: optional typed fields must be excluded from content-addressed canonical bytes until explicitly versioned, so historical object hashes and byte-identical preservation tests (`keyframe_adapter_test.rs:151-250`) remain valid.

---

## 6. Migration and rollback

- **Migration:** none required for existing projects. Absent `typed_value` means "use scalar `value`".
- **Rollback:** stop emitting `typed_value`. Readers fall back to `value`; no project data is rewritten. If a project was saved while the field was emitted, removing the emitter does not delete the stored field — it remains inert.
- **No destructive rewrite** of `keyframesByClip` or legacy `project.keyframes` at any point.

---

## 7. Round-trip and discriminating tests

### What exists today (and what it proves)

| Test | Proves | Does not prove |
|---|---|---|
| `keyframe-clip-ops.test.ts:206-230` | Editor store JSON round-trip preserves `keyframesByClip` and `outHandle` | Export canonicalization, Rust decode, WASM |
| `keyframe-canonicalize-effects.test.ts:42-198` | TS canonicalization preserves handles, presets, dotted effect paths, raw booleans, mask channels | Rust `f64` decode of booleans/colors |
| `keyframe-evaluator.test.ts:147-203` | TS evaluator holds discrete values, interpolates hex color per channel | Those values surviving export protocol |
| `easing-parity.test.ts:33-54` | WASM matches Rust easing for 39 presets | Keyframe payloads or value types |
| `ipc_clipboard_tests.rs:58-91` | Scalar keyframe add/update/move/remove via IPC | Typed payloads |
| `project_compatibility_test.rs:292-364` | Save/load byte stability; version gates | Export v2 typed payloads |
| `keyframe_adapter_test.rs:151-250` | VCS byte-identical keyframe lifecycle, fresh process | Export/WASM/React legs |

**Gap:** no end-to-end test covers editor → canonical snapshot → Rust protocol decode → typed evaluation → preview/export → connector with a color, bool, enum, curve or path keyframe.

### Required new tests before implementation is accepted

1. **Wire compatibility:** old v2 snapshot without `typed_value` decodes and samples identically to today; new snapshot with `typed_value` decodes in both old-style readers (field ignored) and new readers (field used).
2. **Structurally verbatim unknown fields:** a `Keyframe` with `extra` keys and an unknown typed payload survives protocol → runtime → protocol round trip with its values, type tag and structure intact. JSON key order is not part of the contract (`serde_json::Value` uses a `BTreeMap` here), so "byte-for-byte" is not claimed (A-16).
3. **No silent zeroing:** a color keyframe `#336699` and a boolean keyframe `false` survive `emit_canonical` → protocol → runtime with their typed payload; a guard test that would fail if `number_value()` were used.
4. **Discrete hold:** `Bool`/`Choice`/`Text` tracks hold between keys in Rust typed sampler, matching TS `sampleKeyValue`.
5. **Per-channel color:** Rust typed sampler matches TS hex-color interpolation at several sample times within a declared tolerance.
6. **Canonical identity:** adding an optional typed field does not change content-addressed hashes of existing VCS objects.
7. **End-to-end:** real project with scalar, color and bool keyframes → editor canonicalization → Rust snapshot → evaluator → preview path and export path produce the same sampled values; connector consumes the snapshot without rejecting it.
8. **Mutation checks:** break the field propagation in `project_state.rs`, `emit_canonical`, and the TS writer one at a time; each corresponding test must redden.

---

## 8. Consequences and non-goals

**Accepted:** typed values survive all boundaries; no silent zeroing; backward-compatible wire; one value model.

**Rejected:** widening `value` to a union; bumping `SNAPSHOT_VERSION` for an additive field; a WASM payload ABI; a second evaluator.

**Deferred:** full Path interpolation across differing vertex counts (current Rust/TS treat mismatched component counts as hold); text animation keyframes; connector XMEML keyframe fidelity (still V1.1).

**Risk:** old readers drop unknown fields. Release coordination across Rust/TS/connector is mandatory; document this in the implementation report.

---

## 9. Approval gate

Approved and applied. `SNAPSHOT_VERSION` stayed at 2; compatibility is presence-based and covered by `d003_legacy_scalar_payload_still_decodes_and_samples` and the typed round-trip tests. Unknown type tags and extra fields are preserved verbatim by custom serde impls. Phase 2 remains blocked pending acceptance of the full round trip and overwrite-tail fix.
