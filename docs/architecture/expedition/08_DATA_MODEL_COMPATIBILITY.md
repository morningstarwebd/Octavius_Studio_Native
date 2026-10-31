# 08. DATA MODEL AND CONTRACT COMPATIBILITY

**Document ID:** `EXPEDITION-DOC-08`  
**Investigation Type:** Contract Mapping, Schema Diffs & Interoperability Analysis  
**Mode:** READ-ONLY — NO IMPLEMENTATION  
**Primary Project:** Octavius Studio Native  
**Reference Project:** FilmCraft  
**Date of Audit:** October 2026  

---

## 1. Fundamental Model Architectures

Before any functional consolidation can occur, we must establish the mathematical and structural compatibility between Octavius Studio's data contracts (governed by `apps/editor-ui` and mirrored in `octavius-core`) and FilmCraft's data contracts (`filmcraft-project`).

```mermaid
classDiagram
    class OctaviusProject {
        +String id
        +String name
        +HashMap~String, Track~ tracks
        +HashMap~String, Clip~ clips
        +Vec~String~ trackOrder
        +HashMap~String, Vec~KeyframeTrack~~ keyframesByClip
        +UiState ui
    }

    class FilmCraftProject {
        +Bin root_bin
        +BTreeMap~ItemId, ProjectItem~ items
        +ItemId active_sequence
    }

    class OctaviusClip {
        +String id
        +ClipType clip_type
        +String track_id
        +TimeRange display (ms: f64)
        +TimeRange trim (ms: f64)
        +Transform transform
        +JsonValue details
        +Vec~AppliedEffect~ applied_effects
    }

    class FilmCraftTrackItem {
        +ClipId id
        +ItemId item
        +Tick start (i64)
        +Tick duration (i64)
        +Tick source_in (i64)
        +f64 speed
        +Vec~EffectInstance~ effects
        +Vec~Marker~ markers
    }

    OctaviusProject ..> FilmCraftProject : "Adapter Bridge"
    OctaviusClip ..> FilmCraftTrackItem : "Field Mapping"
```

---

## 2. Side-by-Side Schema Analysis

### 1. Timebase and Timestamp Representation

| Property / Trait | Octavius Studio Contract | FilmCraft Contract | Compatibility Assessment |
|---|---|---|---|
| **Base Representation** | `f64` (Floating-point milliseconds) | `Tick(i64)` (Exact integer sequence ticks) | **Requires Substantial Adaptation** |
| **Tick Density** | $1 \text{ ms} = 1.0$ | $1 \text{ second} = 254,016,000,000 \text{ ticks}$ | Mathematical conversion: $\text{ticks} = (\text{ms} \times 254,016,000.0).\text{round}()$ |
| **Clip Timeline Range** | `display: TimeRange { from: f64, to: f64 }` | `start: Tick`, `duration: Tick` (`end = start + duration`) | `start = from * K`, `duration = (to - from) * K` |
| **Source Trim Range** | `trim: TimeRange { from: f64, to: f64 }` | `source_in: Tick` (`source_out = source_in + duration * speed`) | `source_in = trim.from * K` |
| **Rounding & Drift** | Potential sub-pixel rounding drift after multiple cuts | Absolutely zero drift; exact integer quantization across all NTSC/PAL/film framerates | FilmCraft is mathematically sounder; adapter must round to nearest tick |

---

### 2. Identifiers and Entity Relationships

| Identifier Type | Octavius Studio Model | FilmCraft Model | Compatibility Assessment |
|---|---|---|---|
| **Clip ID** | `String` (e.g. `"clip-550e8400-e29b-..."`) | `ClipId(pub u64)` | **Compatible with Small Adapters** (Bi-directional lookup table / hash map) |
| **Track ID** | `String` (e.g. `"track-v1"`) | `TrackId(pub u64)` | Bi-directional `String <-> u64` ID map |
| **Asset / Item ID** | `String` (e.g. `"asset-123"`) | `ItemId(pub u64)` | Bi-directional `String <-> u64` ID map |
| **Transition ID** | `String` | `TransitionId(pub u64)` | Bi-directional `String <-> u64` ID map |
| **Hierarchy** | Flat Maps (`HashMap<String, Clip>`, `tracks`) | Hierarchical Bin Tree (`Bin`, `BinEntry`) + Flat Item Map | Bins map cleanly to Octavius `ProjectFolder` entities |

---

### 3. Spatial Transform Conventions

| Transform Field | Octavius Contract (`octavius_core::model::Transform`) | FilmCraft Contract (`filmcraft_project::EffectInstance`) | Adaptation Strategy |
|---|---|---|---|
| **Position X / Y** | `x: f64`, `y: f64` (Pixels or percent offset) | `Motion` effect -> `Position` (`ParamValue::Vec2(Vec2 { x, y })`) | Direct 1:1 scalar mapping into `Motion` effect instance |
| **Scale X / Y** | `scale_x: f64`, `scale_y: f64` (Factor: $1.0 = 100\%$) | `Scale` ($100.0 = 100\%$) / `Scale Width` | Scale factor multiplier: $\text{FilmCraft} = \text{Octavius} \times 100.0$ |
| **Rotation** | `rotate: f64` (Degrees) | `Rotation` (Degrees: $0.0 \dots 360.0$) | Direct 1:1 match |
| **Opacity** | `opacity: f64` ($0.0 \dots 1.0$) | `Opacity` effect -> `Opacity` ($0.0 \dots 100.0\%$) | Scale factor: $\text{FilmCraft} = \text{Octavius} \times 100.0$ |
| **Anchor Point** | `anchor_x: f64`, `anchor_y: f64` ($0.0 \dots 1.0$ fraction) | `Anchor Point` (`ParamValue::Vec2`) in pixels | Convert normalized fraction to source raster pixels |

---

### 4. Keyframe Architecture & Storage

| Dimension | Octavius Studio Model | FilmCraft Model | Compatibility Assessment |
|---|---|---|---|
| **Storage Location** | Side-table: `project.keyframes_by_clip: HashMap<String, Vec<KeyframeTrack>>` | Embedded: `EffectInstance.params.get("opacity").keyframes: Vec<Keyframe>` | **Requires Substantial Adaptation** |
| **Timestamp Reference** | Clip-local milliseconds ($0.0 = \text{clip display.from}$) | Media ticks (`source_in` relative) | `kf_tick = clip.source_in + (kf_ms * speed * K)` |
| **Value Representation** | `serde_json::Value` (Generic JSON scalar) | Strongly typed `ParamValue` (`Float`, `Vec2`, `Color`, `Path`) | Typed parsing required at adapter boundary |
| **Interpolation Types** | String: `"linear"`, `"bezier"`, `"easeIn"`, `"easeOut"`, `"hold"` | Enum: `Linear`, `Hold`, `Bezier`, `AutoBezier`, `ContinuousBezier`, `EaseIn`, `EaseOut` | Enum variant mapping (1:1 semantic equivalence) |
| **Bezier Handles** | `KeyframeHandle { in: [f64; 2], out: [f64; 2] }` | `in_influence: f64`, `out_influence: f64` ($0.0 \dots 1.0$) | Direct conversion from cubic Bezier handle vectors to temporal influence |

---

### 5. Video Effects and Parameters

| Subsystem | Octavius Studio (`AppliedEffect`) | FilmCraft (`EffectInstance`) | Compatibility Assessment |
|---|---|---|---|
| **Effect Identity** | `kind: String` (e.g. `"gaussian-blur"`) | `effect: String` (e.g. `"fast_blur"`) | **Compatible with Small Adapters** (Slug alias mapping) |
| **Parameters** | `params: serde_json::Value` (Flat JSON object) | `params: BTreeMap<String, Param>` | Adapter packs/unpacks JSON fields into `Param` structs |
| **Default Fallbacks** | Defaults missing; omitted keys default to 0.0 | Explicit `donor_default(kind, id)` table | Octavius already uses FilmCraft defaults (`VENDOR.md`) |
| **Enablement** | `enabled: bool` | `enabled: bool` | Direct 1:1 match |

---

### 6. Transitions

| Subsystem | Octavius Studio (`Transition`) | FilmCraft (`Transition`) | Compatibility Assessment |
|---|---|---|---|
| **Placement** | `placement: TransitionPlacement` | Cut position: `start: Tick`, `duration: Tick` | Direct translation of cut range |
| **Alignment** | `alignment: "center" \| "start" \| "end"` | `TransitionAlign::CenterAtCut \| StartAtCut \| EndAtCut` | Direct enum mapping |
| **Outgoing / Incoming** | `outgoingClipId: String?`, `incomingClipId: String?` | `from: Option<ClipId>`, `to: Option<ClipId>` | Direct ID translation |
| **Effect Kind** | `kind: String` (e.g. `"cross-dissolve"`) | `effect: EffectInstance` | Direct translation |

---

### 7. Audio Subsystem and Channel Mapping

| Subsystem | Octavius Model | FilmCraft Model | Compatibility Assessment |
|---|---|---|---|
| **Volume Model** | `details.volume`: Percent $0 \dots 200$, unity $= 100$ | `gain_db: f64` (Audio Gain dialog) + `Volume` effect ($0 \dots 100\%$) | $\text{gain\_db} = 20.0 \times \log_{10}(\text{volume} / 100.0)$ |
| **Fades** | `details.audio.fadeInMs`, `fadeOutMs` | Transition on audio cut (`Crossfade`) or volume keyframes | Convert linear fade ms to volume envelope keyframes |
| **Channel Routing** | Implicit Stereo (2 channels) | Explicit `AudioChannelMap` (Mono, Stereo, 5.1, Adaptive) | Default mapping treats stereo as 2-channel pair |

---

### 8. Captions and Subtitles

| Subsystem | Octavius Model | FilmCraft Model | Compatibility Assessment |
|---|---|---|---|
| **Data Format** | Rich JSON in `Clip.details`: words, timestamps, karaoke styles | `CaptionTrack`, `Caption`, `CaptionStyle`, `CaptionFormat` | **Requires Substantial Adaptation** |
| **Styling** | Web CSS typography, bounce animations, power-word tags | Broadcast CEA-608/708 styling, justification, positioning | Octavius kinetic captions ride as custom metadata; standard text maps to `Caption` |

---

### 9. Masks and Rotoscope Mattes

| Subsystem | Octavius Model | FilmCraft Model | Compatibility Assessment |
|---|---|---|---|
| **Mask Geometry** | `details.mask`: `"type"` (`oval`, `rect`, `custom`), `path: [[x,y]]` | `Mask`: `path: Param(MaskPath)`, `feather`, `opacity`, `expansion` | Normalized fractions ($0 \dots 1$) translate directly to Bezier `MaskPath` |
| **Rotoscope Mattes** | `rotoscope_matte_set_id`, `version`, `quality` | Not supported in FilmCraft | **Octavius-Exclusive Extension** (Must be retained in project model) |

---

## 3. Master Data Model Compatibility Summary

| Model Entity | Octavius Representation | FilmCraft Representation | Compatibility Verdict | Migration Strategy |
|---|---|---|---|---|
| **Timebase** | `f64` milliseconds | `Tick(i64)` integer ticks | **Require Substantial Adaptation** | Bidirectional IPC Adapter ($1 \text{ ms} = 254,016,000 \text{ ticks}$) |
| **Entity IDs** | `String` (UUID / slug) | `u64` newtypes (`ClipId`, etc.) | **Compatible with Small Adapters** | Bi-directional Session Lookup Map |
| **Project Document** | `Project` (flat tracks/clips) | `Project` (tree of bins + items) | **Compatible with Small Adapters** | Adapt sequences to root bin items |
| **Track Structure** | Flat array with `TrackGroup` | `Vec<Track>` typed (`Video`/`Audio`) | **Directly Compatible** | Map `TrackGroup` to `TrackKind` |
| **Spatial Transform**| `Transform` struct | `Motion` & `Opacity` effect instances| **Directly Compatible** | Direct scalar field mapping |
| **Keyframes** | `HashMap<Clip, KeyframeTrack>` | Embedded in `Param` on effects | **Require Substantial Adaptation** | Serialize/deserialize adapter between formats |
| **Effects** | `AppliedEffect` (JSON params) | `EffectInstance` (Typed `Param`) | **Compatible with Small Adapters** | Convert JSON object to `ParamValue` map |
| **Transitions** | `Transition` record | `Transition` on sequence track | **Directly Compatible** | 1:1 semantic translation |
| **Volume & Audio** | Percent ($0 \dots 200$) in `details` | `gain_db: f64` + `Volume` effect | **Directly Compatible** | Linear percentage to dB conversion |
| **Captions** | JSON details + power words | `CaptionTrack` + broadcast formats | **Require Substantial Adaptation** | Preserve power-words in metadata; map text to `Caption` |
| **Rotoscope Mattes**| Clip fields + disk textures | Not supported | **Exclusive to Octavius** | Preserve Octavius fields as non-destructive extensions |
| **Screen Capture** | Win32 GDI / DXGI telemetry | Not supported | **Exclusive to Octavius** | Preserve telemetry as clip metadata |
