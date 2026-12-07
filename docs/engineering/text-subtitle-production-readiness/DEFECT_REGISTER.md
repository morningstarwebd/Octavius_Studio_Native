# Defect Register

| ID | Severity | Description | Root cause | Affected files | Fix | Verification | Remaining risk |
|---|---|---|---|---|---|---|---|
| D1 | High | Hook called inside `.map` in the animation picker | `React.useMemo` in a callback | `floating-controls/animation-caption.tsx` | Plain style object | `tsc --noEmit`: no diagnostics for the file | None known |
| D2 | High | `captionItemIds` set to `undefined`, later `.some` crashes | Optional group result assigned directly | same + `caption-preset-picker.tsx`, `preset-caption.tsx` | Default to `[]` | static + typecheck | Runtime not exercised |
| D3 | High | Active-animation check never matched | Read `item.animations`, map only held the active clip | `floating-controls/animation-caption.tsx` | Full caption map + `details.animations` | static | Runtime not exercised |
| D4 | High | Applying "in" erased "out" animation | Shallow details merge replaced `animations` | same | Merge existing animations per clip | static | Runtime not exercised |
| D5 | High | Caption created on a video track | Fallback `createTrack` mapped caption to `video` | `menu-item/texts.tsx` | Caption group/type mapped to subtitle/caption | static | Runtime not exercised |
| D6 | Medium | Shared preset constant mutated on click | `preset.boxShadow = …` | `floating-controls/caption-preset-picker.tsx` | Copy the preset | static | None known |
| D7 | Medium | NaN max width / null 2d context / metadata crash in regroup | Unchecked optional values | `common/caption-words.tsx` | Guards + finite width fallback | static | Runtime not exercised |
| D8 | Low | Production debug logging | Leftover `console.log` | `caption-words.tsx`, `menu-item/captions.tsx` | Removed | static | None |
| D9 | High | Preset trigger always showed "None" | Hardcoded label | `common/preset-caption.tsx` | Read `appliedTemplateId` | static | Runtime not exercised |
| O1 | High | Multi-selection displays first caption's values | `details` from first clip, writes to all | `panels/subtitle-edit-panel.tsx:48-72` | Not fixed | Phase 0 evidence | Silent misrepresentation remains |
| O2 | High | Word overrides keyed by array index | No stable word id | 21 maps | Not fixed (blocked on shared model) | Phase 0 evidence | Styling shifts after text edits |
| O3 | High | Preset/regroup delete and recreate clips | Legacy `LAYER_DELETE`/`ADD_ITEMS` | `caption-preset-picker.tsx`, `caption-words.tsx` | Not fixed | Phase 0 evidence | Identity/keyframe/selection loss |
| O4 | High | Validation covers 6 of 21+ word maps | Mirrored partial lists | `validate.rs:335-351`, `snapshot-validator/part_01.ts:75-83` | Not fixed | Phase 0 evidence | Invalid data reaches export |
| O5 | Medium | Caption preset library empty | `STYLE_CAPTION_PRESETS = []` | `caption-preset-picker.tsx:56` | Not fixed | Phase 0 evidence | Empty UI presented as feature |
| O6 | Medium | Dead "Target Mode" select | No handler | `subtitle-typography.tsx:116-124` | Not fixed | Phase 0 evidence | Misleading control |
| O7 | Medium | Remote Google Fonts URLs | Hardcoded CDN | `use-auto-caption.ts:100`, others | Not fixed | Phase 0 evidence | Offline failure |
