# Property Ownership Matrix

Date: 2026-12-07 · HEAD `b4c943ded` · No shared file modified.
Labels: [S] source-inspected, [R] executed, [A] assumed/unverified, [P] proposed.
"Owner (now)" is what the code shows; "Owner (target)" is the proposal, not implemented.

| Property family | Owner (now) | Storage | Writers | Readers | Validation | Preview | Native/export | Undo |
|---|---|---|---|---|---|---|---|---|
| Project caption records | VCS `CaptionAdapter` [S] | `Project.captions` map | none found in editor [S] | CaptionAdapter | id/timing/text/words/language/speaker/style (`caption.rs:140-245`) | none | none | VCS history |
| Caption clip identity/track | `Clip` + `Track` [S] | clips/tracks maps | add/remove/link commands | timeline, VCS | VCS relationship closure | timeline | export graph | Rust store |
| Caption timing | `Clip.display/trim` [S] | clip fields | timeline trim, UPDATE_CLIP | timeline, export | VCS time checks | yes | yes | facade/Rust |
| Word list/timings | `details.words` (+ `metadata.words` copy) [S] | details bag | textarea retokenize, transcription, AI tools | CaptionPreview, export IR | only `word` string checked (`validate.rs:474-484`) | yes | yes | facade |
| Word identity | none today [S] | none | none | none | none | none | none | n/a |
| Line identity/overrides | none [S] | none (selection only) | none | none | none | selection UI | none | n/a |
| Word-level overrides | details bag [S] | 21 `word*` maps | Subtitle edit, templates, presets | CaptionPreview, export | 6 maps only (`validate.rs:335-342`) | yes | yes | facade |
| Global caption style | details bag [S] | flat keys | Text/Subtitle sections, presets | preview, export | partial | yes | yes | facade |
| Per-caption style | details bag [S] | flat keys | panels | preview, export | partial | yes | yes | facade |
| Typography/fonts | details + `project.fonts` [S] | `fontFamily/fontUrl`, font registry | pickers, presets | font store, preview, export | TextAdapter shape+reference (`text.rs:199-237`) | yes | yes | facade/VCS |
| Fill/gradient | details [S] | `color`, `textGradient`, legacy gradient keys | Colors sections, presets | preview, export | none for gradient shape | yes | yes | facade |
| Background/box | details [S] | `box*`, legacy `backgroundColor/borderWidth/boxShadow` | Background section, presets | preview, export | numeric finiteness only | yes | yes | facade |
| Effects | details [S] | `effects.*` layers, legacy `glow/boxShadow/borderWidth`, per-word effect maps | Effects section, presets | preview, export | none | yes | yes | facade |
| Transform | `clip.transform` [S] | clip field | updateTransform, scene drag, keyframes | timeline, preview, VCS `ClipTransformAdapter` | VCS owns 15 paths | yes | yes | Rust store |
| Transform aliases | details [S] | `xPos/yPos/scaleX/scaleY/rotation/anchor` | dead/legacy controls | some preview paths | none | partial | unverified | facade |
| Animation | details [S] | `animation`, `animations.{in,out}`, `animationDuration`, `perWordStaggerMs` | gallery, templates | preview gallery, export | none | yes | yes | facade |
| Keyframes | keyframe store [S] | separate tracks by clip+property | TransformSection | evaluator | VCS `KeyframeAdapter` | Transform section | evaluated before IR | separate store |
| Karaoke timing | details words + colors [S] | word timings, `activeColor/activeFillColor` | auto-caption, templates | CaptionPreview, export | none | yes | yes | facade |

Duplicated ownership: fill/gradient (2-3 carriers), background (3), effects (3 + per-word), transform (2), animation (2), opacity (3), words (2), caption records (2 stores).
Conflicting writes: direct `UPDATE_CLIP` vs facade vs legacy event bus (see DECISION_REPORT_PHASE1 §9; `caption-preset-picker.tsx:185-191`, `caption-words.tsx:392-397`).
G9 still blocks any change to the shared Project/command/undo contract [S: state-machinery register].
