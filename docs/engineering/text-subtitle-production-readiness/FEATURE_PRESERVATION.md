# Feature Preservation

Status vocabulary: Preserved · Repaired · Improved · Migrated · Not verified · Blocked.

| Feature | Status | Evidence |
|---|---|---|
| Text panel sections (text, font, weight, face, size, presets, treatments, format, colors, effects, background, transform, animations) | Preserved | `panels/text-properties-panel.tsx:155-195` |
| Text presets (14) and caption templates (30) | Preserved | `text-preset-picker.tsx:37-141`, `caption-templates.ts` |
| Animation gallery (12) | Preserved | `animation-gallery-panel/part_01.tsx:17-30` |
| Animation picker lifecycle | **Repaired** | hooks violation, undefined ids, wrong map/path, in/out overwrite |
| Caption preset picker group handling | **Repaired** | undefined ids/data, shared preset mutation |
| Caption creation track type | **Repaired** | `menu-item/texts.tsx` |
| Caption regroup panel robustness | **Repaired** | NaN width, null context, metadata access, undefined groups |
| Applied template label | **Repaired** | trigger now shows the applied template name |
| Per-word styling (21 maps) | Not verified at runtime | Static paths read; no runtime test |
| Karaoke / word behaviour | Not verified at runtime | Templates + renderer paths exist |
| Auto-caption (native) | Not verified at runtime | Requires desktop shell + installed model |
| Multi-selection editing | Blocked (partial) | Broadcast works; mixed-value display not implemented |
| Stable word identity | Blocked | Needs canonical model in shared contract |
| SRT export | Preserved | `package_job.rs:230-233` |
| SRT/VTT import | Not implemented | Phase 5 |
| Offline font resolution | Not implemented | Hardcoded remote URLs remain |
| Keyframes on text transform | Preserved | `transform-section.tsx:58-94` |
| Keyframes on caption styling | Not implemented | Caption panel has no keyframe path |
| Dead legacy UIs (~4k lines) | Deferred | Must verify import graph before deletion |
