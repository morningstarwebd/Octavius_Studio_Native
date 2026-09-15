# N5–N15 checklists (seeds; expanded when each node opens)

## N5 Scene+Player
Sources: scene/* + player/* (§3). Dest: wgpu program + monitors + transport +
octavius-playback frame path. Acceptance: sample frame parity + in/out + loop.

## N6 Effects
Sources: data/video-effects.ts (52) + effects-tab + effect-controls-panel +
panels/components/* + property-registry. Chain: registry→browser→add→controls→
command→eval→renderer. Acceptance: count test (52) + every entry renders.

## N7 Transitions
Sources: data/video-transitions.ts (39) + transitions/* + player/transitions/** +
transition-panel + render/transition-*. Chain: registry→picker→apply→bridge→
inspector→render→preview→serialize→undo. Acceptance: 39 + shader 106/13 tests.

## N8 Text/captions/fonts/animations
Sources: text/subtitle/caption panels + player text/caption items + fonts (12 cats/
100+) + caption-templates (30) + animated presets (42+). Acceptance: template +
per-word round-trip.

## N9 Color+scopes
Sources: color-workspace (20) + scopes + grading/* + lumetri (7 modules).
Acceptance: grading round-trip + scopes render (~30fps).

## N10 Audio
Sources: audio/**/* + audio-graph/monitor/scope + audio-effects (51) + presets.
WebAudio→native sink; DSP reused. Acceptance: preset + graph validation + meter.

## N11 Keyframes/curves/masks/crop
Sources: keyframe-panel/engine + curves/**/* + mask/crop contexts + stores.
Acceptance: playback-synced eval test.

## N12 Media/import/probe
Sources: media/**/* + asset browsers + project-panel + uploads + stores.
Native FS + rfd replace OPFS/URL-blob. Acceptance: import→probe→drop for
mp4/webm/mp3/wav/ogg/jpg/png/svg/gif/webp.

## N13 Render/export bridge (bind only)
Sources: render/* + export/* + export-v2/* + preview-cache invalidation +
native-export-adapter + use-native-runtime + setup modal + queue panel.
Dest: call frozen pipeline. Acceptance: sample export + progress/queue tests.

## N14 Menus/shortcuts/drag/drop/resize
Sources: menu-bar items + shortcuts-modal + use-shortcuts + pointer-drag +
tool-behavior + drag-data/draggable + droppable + resizable + context menus.
Acceptance: shortcut matrix + drag/resize parity tests.

## N15 Harden+pack
Sources: verify/ + scripts/ + connector/ + packaging/. Dest: release .exe +
installer. Acceptance: cold-open sample, edit→preview→export loop, 60fps
timeline, scopes ~30fps, cargo test + verify/ green.
