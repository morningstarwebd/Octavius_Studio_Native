# 02 - Authoritative Contracts

**Purpose:** define, for each domain, the single owner, the invariants, the boundary types and the gate that proves the owner satisfies the contract. A competing implementation is replaced only after this contract exists and the owner passes it (assessment rule: never replace code merely because it looks duplicated).

Contracts: **Time · Media · Rendering · Capability · Persistence · Dispatch · Audio**.

---

## C1 - Time

**Owner:** `octavius-core::temporal` (rational time) plus one conversion module.

**Invariants**
1. The engine stores rational time (numerator/denominator), never floats, for timeline positions.
2. The IPC/snapshot wire carries f64 milliseconds only; no seconds, no frame indices.
3. Every conversion crossing a boundary goes through one module with explicit typed domains: `SourceMs`, `DisplayMs`, `FrameIndex`.
4. Media duration is stored in milliseconds with a unit type (kills the seconds-into-`duration_ms` class, D-22).
5. All 8 supported frame rates round-trip through the golden matrix exactly.

**Boundary types**
```rust
#[repr(transparent)] pub struct SourceMs(pub f64);
#[repr(transparent)] pub struct DisplayMs(pub f64);
#[repr(transparent)] pub struct FrameIndex(pub u64);
```

**Gate:** golden conversion matrix (8 rates × source/display/frame), plus a property test that `to_frames(to_ms(n)) == n` where the rate divides exactly.

**Current violations:** D-07 (three display→source mappings), D-22 (seconds stored as ms), keyframe domain mixing.

---

## C2 - Media

**Owner:** the media registry, with exactly three levels (assessment correction 5):

```rust
pub struct MediaBlob {          // physical bytes - content identity lives here
    pub content_hash: String,   // sha256
    pub physical_path: PathBuf,
    pub byte_length: u64,
}

pub struct MediaAsset {         // logical asset - may share a blob
    pub asset_id: String,
    pub blob_id: String,
    pub metadata: MediaMetadata, // probe result, codec, duration (ms), dimensions...
    pub provenance: Provenance,  // where it came from
    pub source_asset_id: Option<String>,
    pub derivation_type: Option<DerivationType>, // extracted audio, proxy, ...
}

pub struct MediaReference {     // who uses it
    pub project_id: String,
    pub asset_id: String,
    pub owner_type: OwnerType,   // clip, vcs snapshot, history entry...
    pub owner_id: String,
}
```

**Invariants**
1. One registry is authoritative; `uploads`, `assets` and `ui.folderVideos` become views over it.
2. Two assets may share one blob (identical bytes, different provenance or metadata) - content hash is **not** the identity of an asset.
3. Deleting an asset removes it only when no `MediaReference` remains; GC frees a blob when no asset references it.
4. The TS mirror never replaces a full asset with a partial record (D-23/MEDIA-N1).
5. A failed import leaves no stored bytes.
6. The probe contract has one shape shared by native and TS.

**Gate:** reopen round-trip preserving every field; duplicate import creates one blob and the expected assets; delete+GC frees bytes; failed import leaves none.

---

## C3 - Rendering

**Owner:** one semantic evaluation (`EvaluationEngine`) feeding one canonical graph; execution backends are qualified.

**Invariants**
1. **Semantic oracle first (correction 2).** Correctness is defined by analytically calculated fixtures, not by whichever backend exists:
   - Background opaque blue `(0,0,1,1)`;
   - Foreground opaque red at opacity 0.5, normal blend;
   - Expected `out_a = 0.5 + 1·0.5 = 1`, `out_rgb = (1·0.5 + 0·0.5, 0, 0·0.5 + 1·0.5) = (0.5, 0, 0.5)`;
   - Every backend must match `(0.5, 0, 0.5, 1)` within 1 LSB.
   The CPU renderer is the reference only for operations whose correctness is established by such a fixture.
2. **Group semantics (correction 3).** A compound clip is a nested render subgraph with an explicit group-composite boundary. Parent opacity, transform, mask and effects apply once to the combined result. Flattening into ordinary clips is allowed only if the contract is proved to be simple layer expansion.
3. **Hidden means no pixels.** A hidden video track contributes nothing to preview or export; a muted track contributes no audio. One gate in evaluation serves both.
4. **Every GPU clip type passes the oracle or routes explicitly to CPU.** No blank-node fallback.
5. **Delivery validation compares against the render specification** (correction 6): decoded export frames within an explicit lossy-encode tolerance of expected frames; audio compared by samples, timing and channel layout - not a non-silence test.
6. **Oversized-frame policy (correction 7):** one frame larger than the in-flight gate is admitted only when the queue is empty; another oversized frame is not admitted until the first is acknowledged or released; an absolute memory budget rejects anything larger; the normal in-flight limit applies afterwards.

**Gate:** analytical fixtures per clip type; group-semantics fixture (overlapping children + parent opacity/transform/mask); hidden/muted fixture; GPU-vs-oracle and CPU-vs-oracle; negative delivery fixtures.

**Note on the professional comparison:** Kdenlive keeps its own editing/project representation over MLT's render representation (assessment correction 1). That is the precedent for Octavius: an editing model is legitimate; a second *authority* that can silently disagree is not.

---

## C4 - Capability

**Owner:** one generated capability table consumed by preflight, GPU executor, CPU executor and UI.

**Per entry (assessment correction 4):**

```rust
pub struct Capability {
    pub kind: String,            // canonical id
    pub string_id: &'static str,  // serialized name(s)
    pub execution: Backend,      // Cpu | Gpu | CpuAndGpu
    pub profile: Profile,         // Rgba8 | Fp16 | Both
    pub input_formats: BitFlags, // pixel formats accepted
    pub output_format: PixelFormat,
    pub alpha: AlphaRequirement, // None | Straight | Premultiplied
    pub mask_support: bool,
    pub keyframe_support: bool,
    pub preview: bool,           // available in preview
    pub export: bool,            // available in export
    pub hardware: HardwareTier,  // None | GpuVendor(vendors) | ...
    pub fallback: Fallback,       // Cpu | Reject | Approximate(tolerance)
    pub cacheable: bool,         // deterministic output
}
```

**Invariants**
1. `kind → string` and `string → kind` are generated from the same table; exhaustive round-trip for every entry.
2. Preflight, executors and UI availability are derived - never hand-maintained lists.
3. An entry that an executor cannot run is rejected before rendering, never mid-export.
4. The partition of effect kinds is exhaustive: every `EffectKind` has exactly one entry.

**Gate:** exhaustive round-trip test; preflight-rejection test for every non-executable combination; hostile parameter fixture (finite/range).

**Current violations:** D-16 (23 unreachable `from_str` arms, compiler-confirmed), R-N7, five disagreeing allowlists, missing `verify/promote.mjs`.

---

## C5 - Persistence

**Owner:** declared authority per purpose.

| Mechanism | Purpose |
|---|---|
| User project file | Document of record - versioned envelope with schema version and migration policy |
| Recovery journal | Crash snapshots only |
| VCS | Explicit history - reachable and qualified, or removed |
| LocalStorage | Last-resort fallback with one documented precedence |
| Undo history | In-session only |

**Invariants**
1. Unknown fields are preserved or rejected loudly - never silently dropped on re-save (D-29).
2. Decode→encode is idempotent under the shared canonicalization; the VCS snapshot, disk file and in-memory project agree bit-for-bit or the invariant test explains which representation is wrong (NEW-02).
3. Every store replacement (restore/combine/recover) checks an expected revision (D-30).
4. One switch source enables VCS and recovery (D-27).

**Gate:** unknown-field round-trip; three-representation agreement; restore-during-edit race; new-project-then-save does not overwrite the previous file.

---

## C6 - Dispatch

**Owner:** one command entry (`octavius_dispatch_fenced`) with explicit operation classes.

**Invariants**
1. Every mutation - including clipboard, VCS and persistence - is ordered through the mailbox behind in-flight edits.
2. Native dispatch returns the **minted ids** (or ids are deterministic from inputs), and the TS mirror reconciles against them; deleting an unknown id declines instead of reporting success (TL-N01).
3. Undo/redo is declined while a batch gesture is open (D-04).
4. A fenced receipt is recorded only for an operation that actually committed.

**Gate:** split → delete → hydrate does not resurrect; batch undo history test; id reconciliation contract test.

---

## C7 - Audio

**Owner:** the streaming rack primitives in `ner-audio`.

**Invariants**
1. Preview and export share the same streaming resampler (flushed, delay-compensated) and the same stateful effect chain.
2. Window boundaries preserve effect state or crossfade explicitly.
3. One unit convention for volume automation (no 100× discontinuity).
4. Device callback writes the real channel count and mapping.
5. Session preparation meets an agreed budget measured by a regression test.
6. Legacy `CpalSink` (`cpal_impl` module, `Cpal` variant, its never-enabled feature) is removed **only once the C7 revision's proof exists**; `NullSink`/`PreviewAudioSink` stay.

**Gate:** prep-time budget; reverb continuity across a window boundary; mono/6-channel callback coverage; volume-ramp golden; seek latency.

---

## Cross-contract rule

When two contracts meet (e.g. Media × Persistence for VCS snapshots, Rendering × Capability for preflight), the meeting point is named in the implementation plan and gets its own integration test. No contract may assume another's guarantee without a test at the boundary.

---

## Contract revisions (accepted from the specification review)

These tighten the contracts above. Where an original sentence and a revision conflict, the revision wins.

### C1 - Time

1. **IPC precision policy.** f64 milliseconds cannot represent every rational timestamp exactly (e.g. 24000/1001 rates). Define the conversion and precision policy explicitly, including the maximum error bound on the wire.
2. **Rounding policy.** Specify floor/ceil/nearest-frame, tie-breaking and boundary behaviour for every conversion. Callers do not choose their own rounding.
3. **Validated boundary types.** `SourceMs`/`DisplayMs`/`FrameIndex` must reject NaN, infinity, negative values where invalid, and overflow at construction.
4. **Property-test scope.** Exact round-trip only where mathematically possible; a defined error bound everywhere else.
5. One conversion policy covering rational frame rate, source/display mapping, speed/reverse, frame boundaries, rounding and precision.

### C2 - Media

1. **Transactional import** - failure at any step leaves no orphaned file and no partially registered asset.
2. **Crash-safe deletion** - reference removal and GC must not race with project saves, undo history, VCS snapshots or recovery.
3. **Reference reconciliation** - references are rebuilt or validated when projects, histories and VCS snapshots are opened, restored or deleted.
4. **Physical storage policy** - define whether `physical_path` is an internal content-addressed path or a mutable path; a user moving an original file must not silently invalidate the registry.
5. UI folders, collections, search indexes and temporary upload state are **views or workflows**, not competing authorities.

### C3 - Rendering

1. **Colour model.** Define straight vs premultiplied alpha at each graph boundary, linear-light vs encoded compositing, transfer functions, intermediate precision/rounding, and the representation each backend (CPU, GPU/RGBA8, GPU/FP16) returns. Without this, two backends can differ while both "satisfy" the formula.
2. **Oracle coverage.** The red-over-blue fixture is the starting point, not the whole oracle. Add transform, crop, mask, blend modes, colour conversion, effect ordering, clipping and transitions.
3. **Nested group evaluation.** Specify child time mapping, nested compounds, group bounds (children vs parent), offscreen surface allocation/release/caching, where parent effects execute, cache identity, and preview/export representation. A group boundary is not an ordinary layer.
4. **Preview/export semantic equality.** Both consume the same authoritative render specification; differences in timing, parameters, frame selection or colour processing must be tested.
5. **CPU fallback.** A GPU-unsupported effect must execute through a semantically equivalent fallback or produce an explicit user-visible unsupported result - never silently disappear.

### C4 - Capability

1. Add to the schema: parameter schema and valid ranges; required input and supported output properties; colour-space and alpha compatibility; resource/memory requirements; hardware/driver constraints; determinism conditions (cacheable only for a particular backend/profile); exact vs approximate fallback with allowed error; nested-group and animated-parameter support.
2. `kind` is the canonical semantic identifier; `string_id` represents serialized names and legacy aliases. Do not conflate them.
3. A `CpuAndGpu` entry is accepted only when **both** implementations pass the same semantic fixtures - not merely because both contain code.
4. The registry is checked against the real executor registration and dispatch paths, not only against another list generated from the same file.

### C5 - Persistence

1. **Nested unknown-field preservation.** `#[serde(flatten)]` at the envelope level does not preserve unknown fields inside `Project`, tracks, clips, effects and other nested structures. Define a forward-compatibility strategy for the entire document - preserve at each relevant level or reject unsupported schema versions explicitly.
2. **Two equalities.** Byte equality (serialized bytes identical) and canonical semantic equality (same meaning after canonicalization). The latter is the general invariant across memory, disk and VCS; byte equality is required only where the serialization contract genuinely guarantees it.
3. **VCS and crash recovery are separate capabilities** even if one configuration source is authoritative. They need not share one boolean.

### C6 - Dispatch

1. `IdMapping { temporary_id → authoritative_id }` - explicit mappings, not a bare list of minted ids.
2. **Atomicity:** define whether a batch commits entirely or can partially commit; the receipt must describe the actual outcome.
3. **Revision and idempotency:** the receipt identifies the operation and committed revision; retries must not apply the same mutation twice.
4. The batch guard covers **undo and redo**, with tests for both.

### C7 - Audio

1. **Real-time safety in the device callback:** no unbounded allocation, no blocking locks or filesystem operations, no unpredictable work that can cause underruns.
2. Channel layout and mapping are explicit, never inferred from a channel count alone.
3. **Preparation-time budget has an actual agreed number**, a fixed test project and a repeatable measurement method - set from the measured baseline, not invented. (The withdrawn "34 s" figure is never used.)
4. `CpalSink` removal stays conditional on proving no active caller or required device path depends on it. Do not remove a working implementation merely because its feature is disabled.

---

## Reconciliation additions (final consistency pass)

### C1 - precision policy (completes the time contract)

| Concern | Policy |
|---|---|
| Supported range | `|t| ≤ 2^42 ms` (≈ 4.4×10¹² ms ≈ 139 years), declared and enforced by the boundary types; values outside are rejected. |
| Internal representation | `RationalTime { numerator: i64, denominator: u64 }`, always reduced, denominator non-zero. |
| Wire representation | f64 milliseconds only, rounded to the nearest microsecond, ties to even. |
| Complete wire error | `|w_µs − t_µs| ≤ 1.7383 µs` at the supported maximum, decomposed over the actual sequence: quantization 0.5 + integer→f64 **0** (exact, since `US_MAX = 4.398×10^15 < 2^53`) + division by 1000 0.4883 + multiplication by 1000 0.25 + final rounding 0.5. Measured maximum error 0.5 µs over 420 samples. The earlier 0.5 µs claim is withdrawn - it fails across the i64 range (half-ULP reaches 1000 µs near 9.2×10¹⁵ ms); the range is declared instead. |
| Frame semantics | Authoritative mapping is exact rational containment: `frame = floor(t × rate)`. Frame n covers `[n/rate, (n+1)/rate)`. No bias, no epsilon. |
| Wire timestamps | An external f64 timestamp is uncertain. The conversion returns a set: `FrameResult::Certain(n)` or `FrameResult::Ambiguous { lower, upper }` with bounds `floor((x ∓ band))`, `band = 1.7383 µs × rate` (the proven error bound, not a policy margin). The true frame is always inside the set - proved below, with the 420-sample test kept as regression evidence only. |
| Ambiguity resolution | An uncertain timestamp is never silently advanced. A consumer that needs one frame uses `lower` (containment - never the next frame) or requires the producer to send the exact rational time / frame index. Boundary-snap actions ("go to next edit") are explicit user-visible decisions. Timeline, playback, seek and rendering share the same `FrameResult`; editing commands carry frame indices, not approximated timestamps. |
| Checked conversion | i128 intermediates via `checked_add`/`checked_mul`; `i64::try_from` with a typed error; frame rate validated at **runtime** (denominator non-zero, numerator non-zero, rate inside the supported domain) - never by `debug_assert!` alone. |
| Negative preroll | `SourceMs` may be negative only in the explicit preroll domain; `div_euclid` gives floor semantics; tested at −1, −19, −41708 and −1,000,000 µs. |
| Fractional rates | `FrameRate { numerator, denominator }` (e.g. 24000/1001). f64 fps never enters the engine. |
| Speed / reverse | `source = trim.from + (display - clip.start) × speed`; reverse: `source = trim.to - (display - clip.start) × |speed|`. Computed in rational, converted once at the boundary. |
| Negative values | `DisplayMs::new` rejects negatives; source time may be negative only inside an explicit preroll domain and is clamped at the seek boundary. |
| Overflow | i128 intermediates; reject values outside the supported range at construction. |
| Property tests | Retained script `docs/unification/tests/check_numerics.py`: true frame always in the candidate set, complete error bound, exact rational containment, certainty inside a frame, ambiguity at boundaries, negative fixtures for the old epsilon rule and for a +2 µs bias, independent integer formulation, i64 fit. Result: 53 checks, 0 failures. |

Rust form (runtime rate validation, checked arithmetic, explicit uncertainty):

```rust
pub enum FrameResult {
    Certain(i64),
    Ambiguous { lower: i64, upper: i64 },
}

impl FrameRate {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, TimeError> {
        if numerator == 0 || denominator == 0 {
            return Err(TimeError::InvalidFrameRate { numerator, denominator });
        }
        // Supported domain: (1/1000, 1000] frames per second, rational.
        if u64::from(numerator) * 1000 < u64::from(denominator)
            || u64::from(numerator) > u64::from(denominator) * 1000
        {
            return Err(TimeError::UnsupportedFrameRate { numerator, denominator });
        }
        Ok(Self { numerator, denominator })
    }
}

pub fn frame_from_wire(wire_us: i64, rate: FrameRate) -> Result<FrameResult, TimeError> {
    let den = 1_000_000i128
        .checked_mul(i128::from(rate.denominator))
        .ok_or(TimeError::Overflow)?;
    let x = i128::from(wire_us)
        .checked_mul(i128::from(rate.numerator))
        .ok_or(TimeError::Overflow)?;
    // band = ceil(1.7383 us * rate) in the same scaled units as x / den
    let band_num = 17383i128
        .checked_mul(i128::from(rate.numerator))
        .ok_or(TimeError::Overflow)?;
    let band_den = 10_000_000_000i128
        .checked_mul(i128::from(rate.denominator))
        .ok_or(TimeError::Overflow)?;
    let band = (band_num + band_den - 1) / band_den;
    let lower = i64::try_from((x - band).div_euclid(den)).map_err(|_| TimeError::FrameOutOfRange)?;
    let upper = i64::try_from((x + band).div_euclid(den)).map_err(|_| TimeError::FrameOutOfRange)?;
    Ok(if lower == upper {
        FrameResult::Certain(lower)
    } else {
        FrameResult::Ambiguous { lower, upper }
    })
}
```

#### C1 derivation 1 - complete reconstruction error (normative)

Sequence: exact rational seconds → integer µs → f64 → ms → wire → f64 → integer µs.

| Step | Operation | Error | Exactness condition / proof |
|---|---|---|---|
| 1 | `q = round(t·10^6)` | ≤ 0.5 µs | Ties-to-even; the bound includes ties. |
| 2 | `f64(q)` | **0** | Exact iff `|q| ≤ 2^53`. Domain `|t| ≤ 2^42 ms` gives `|q| ≤ 2^42·1000 = 4.398×10^15 < 2^53 = 9.007×10^15`. **Exact.** |
| 3 | `w = fl(q/1000)` | ≤ ½·ulp(w) | Correctly rounded division. At the domain edge `w ≤ 2^42 ms`, `ulp = 2^-10 ms`, so ≤ `2^-11 ms = 0.4883 µs`. |
| 4 | wire transmission | 0 | The f64 is the wire value; no additional rounding. |
| 5 | `p = fl(w·1000)` | ≤ ½·ulp(p) | Correctly rounded multiply. `q < 2^52` and `|p − q| < 0.49`, so `p < 2^52` and `ulp(p) = 0.5 µs` → ≤ `0.25 µs`. |
| 6 | `w_us = round(p)` | ≤ 0.5 µs | Ties-to-even. |
| | **Total** | **≤ 0.5 + 0 + 0.4883 + 0.25 + 0.5 = 1.7383 µs** | Sum of per-operation worst cases, each proven above. |

The `1.7383 µs` bound is therefore valid for the complete sequence over the declared range - not a sum of assumed bounds. It is a bound, not a tight value: the measured maximum is 0.5 µs.

#### C1 derivation 2 - universal uncertainty-set containment (normative)

Let `r` be the frame rate (frames/s), `t` the true time, `w` the wire time with `|w − t| ≤ E`, `E = 1.7383 µs` (derivation 1). Define `x = w·r`, `B = E·r`, `lower = floor(x − B)`, `upper = floor(x + B)`, and the true frame `F = floor(t·r)`.

1. From `|w − t| ≤ E`: `x − B ≤ t·r ≤ x + B`.
2. `floor` is monotone non-decreasing over the reals, so `floor(x − B) ≤ floor(t·r) ≤ floor(x + B)`.
3. Therefore `lower ≤ F ≤ upper` for **every** supported timestamp, frame rate and preroll value. ∎

Consequences:
- `Certain(n)` is returned only when `lower = upper`, which forces `F = n` - a single frame is returned only when it is uniquely identified.
- `Ambiguous { lower, upper }` carries both candidates; the API cannot silently select one. Consumers use `lower` for containment or supply exact rational time.
- **Endpoints and inclusivity:** frame `n` covers the half-open interval `[n/r, (n+1)/r)` - closed at the left, open at the right - so an exact boundary belongs to `n`. The candidate interval `[lower, upper]` is inclusive at both ends.
- **Negative timestamps:** floor is monotone on all reals and `div_euclid` implements it, so the proof is sign-independent; `DisplayMs` rejects negatives at the type boundary while `SourceMs` permits them only in the preroll domain.
- **Overflow limits:** `|w_us| ≤ 2^52` and `rate.num ≤ 1000·rate.den`, so all intermediate products fit i128 (≤ 1.1×10^20 ≪ 1.7×10^38); `i64::try_from` rejects any frame outside i64 (supported maximum ≈ 2.64×10^11).
- **Unsupported rates:** `FrameRate::new` rejects zero/negative/out-of-domain rates with typed errors before any computation; no frame is produced.

The 420-sample script check is regression evidence for this proof, not the proof itself.

### C3 - colour model (completes the rendering contract)

| Property | Definition |
|---|---|
| Primaries | sRGB and BT.709 share primaries (D65). Never interchangeable with a different matrix or transfer. |
| Source decode - sRGB still | Full-range encoded RGB → sRGB EOTF → linear. No matrix. |
| Source decode - BT.709 video | Limited-range normalisation (Y 16-235, C 16-240) → BT.709 matrix (`Kr=0.2126`, `Kb=0.0722`) → R'G'B' → inverse BT.709 OETF → linear. Full range: no 16-235 scaling, same matrix. |
| Source decode - BT.601 video | Same shape with `Kr=0.299`, `Kb=0.114` for SD. |
| Metadata selection | Declared stream metadata first (`color_primaries`, `color_transfer`, `color_space`/matrix, `color_range`, `chroma_location`). If absent: container metadata. If absent: codec/profile conventions (documented table per codec). If still unknown: the import operation's declared default with a user-visible warning, recorded in the asset provenance for diagnostics and relinking. Contradictory metadata is rejected or resolved by explicit user choice - never silently BT.709. |
| Supported combinations | Matrix/transfer/primaries combinations are enumerated; unsupported ones (e.g. Rec.2020 primaries with an SDR transfer, PQ/HLG) are rejected explicitly and never coerced to BT.709. |
| Bit depth | Code-value normalisation per bit depth: limited 8/10/12-bit tables (16/219/128/224 · 64/876/512/896 · 256/3504/2048/3584); full range `Y/(2^n−1)`, chroma `(C − 2^(n−1))/(2^n−1)`. The 8-bit full-range chroma span is [−128, 127] - a documented asymmetry of the convention. Unsupported depths are rejected explicitly. |
| Chroma handling | Supported subsampling: 4:2:0, 4:2:2, 4:4:4 at 8/10/12-bit; others (4:1:1, 4:4:0) rejected explicitly. Siting from metadata (`chroma_location`), else the codec convention table - never from resolution alone. Upsample to 4:4:4 before the matrix: replication for left siting, separable bilinear with edge clamp for centred siting. Fixture: chroma `[0.2, 0.6]` → centred `[0.2, 0.4, 0.6, 0.6]`, left `[0.2, 0.2, 0.6, 0.6]`. Original metadata is preserved in the asset record. |
| Working representation | Linear-light, BT.709/sRGB primaries, D65, scene-referred; `f32` on CPU, declared per backend. |
| BT.1886 (display only) | `L = a · max(V + b, 0)^2.4` with `a, b` derived from measured black/white luminance - not universally `V^2.4`. Verified: black 0.1 / white 100 gives 21.6 at encoded 0.5 vs 0.1895 for `V^2.4`. Never used to decode source media. |
| Display output | UI/stills: sRGB inverse EOTF, full range. Calibrated video monitor: declared display EOTF (BT.1886) with its black/white luminance. |
| Delivery output | Declared transfer + matrix + range per output contract: sRGB full for stills/UI, BT.709 limited for video delivery. |
| Alpha | Straight at graph boundaries; premultiplied only inside the compositor. |
| Intermediate precision | CPU `f32`; GPU/RGBA8 8-bit storage with 32-bit math; GPU/FP16 16-bit float storage. |
| HDR / SDR | SDR only; no PQ/HLG implementation in this programme. |
| RGBA8 acceptance | Integer channel comparison: ≤ 1 LSB (1/255), independent of the FP16 rules. |
| FP16 domains | RGB: finite scene-linear values in `[-65504, 65504]` - negative overshoot and values > 1.0 are valid where the renderer permits them. Alpha: `[0, 1]`. |
| FP16 hard failures | NaN or Inf in either value; `|v| > 65504`; alpha outside `[0, 1]`. |
| FP16 RGB acceptance | `|a − e| ≤ 1e-5` OR (same sign AND FP16 ULP distance ≤ 2). |
| FP16 alpha acceptance | expected ∈ {0, 1} → exact; otherwise ULP distance ≤ 1. |
| ULP distance | `|order(fp16(a)) − order(fp16(e))|`, where `order` maps the FP16 bit pattern to a monotonic integer across ±0 and the finite range (sign-magnitude aware). Computed on actual FP16 representable values, not an exponent formula. |
| Justification | One FP16 ULP at 1.0 is 9.77e-4 ≈ 0.25 of an 8-bit LSB. RGB allows 2 ULPs for one rounding per operand; alpha is a coverage weight - 1 ULP, exact endpoints. Tolerances are analytic, never tuned to pass a test. **Scope:** this is a comparison policy, not proof of CPU/GPU rendering parity - parity requires the same oracle fixtures on both backends. The oracle value is f64 and its own error is far below one FP16 ULP; the ULP distance is computed on the FP16 rounding of both values, while the absolute check uses the unrounded difference. |
| FP16 tolerance scope | RGB 2-ULP and alpha 1-ULP are **representation-level comparison rules, not universal CPU/GPU parity guarantees**. Permitted comparison domain: signed zero, subnormals, normal values, exponent transitions, `|v| ≤ 65504` for RGB, `[0,1]` for alpha; NaN, Inf and out-of-domain values are invalid rather than tolerated. Operation-specific CPU/GPU parity requires separate tests with tolerances justified by that operation. Tolerances are never widened to obtain passing tests. |
| Lossy delivery | Codec-specific tolerance declared by the delivery oracle. |
| Preview vs export | Same render specification; different consumers may not define their own colour processing. |

### C4 - executor registration verification

- Each executor exposes a probe returning the operations it actually registers.
- A test enumerates the probes from the real registry - not from the generated table - and asserts set equality with the capability table for each backend and profile.
- A dispatch test issues every declared operation through the real dispatcher and asserts it resolves to the declared executor.
- Parameter validation is derived from the entry's parameter schema.

### C5 - persistence and media migration acceptance

- Old project files (bare JSON v1 and envelope v1) open and preserve their data.
- Older VCS snapshots (created before the media registry) restore with media references rebuilt, or with an explicit missing-media report.
- Interrupted migration: the previous file is intact and rollback succeeds; no partially written file remains.
- Missing media becomes an explicit offline asset, never a silently dropped row.
- Duplicate media becomes one blob with the expected assets.
- A recovery journal from an older version opens or is explicitly rejected - never silently discarded.
- Save order: write temp → validate → atomic replace; the previous file survives until the new one is validated.
