# Octavius Studio — Editor UI Architecture (`apps/editor-ui`)

Octavius Studio's web and desktop frontend is built on **Next.js**, **React 19**, and a high-performance **Engine-First architecture** with bidirectional native IPC communication to the Rust backend (`apps/desktop` and `rust/engine`).

---

## 🏗️ Modular Architecture & Directory Structure

All frontend sub-systems are modularized by domain and bounded context. Every domain catalog decomposes large monoliths into submodules with zero runtime or contract degradation.

```
apps/editor-ui/src/
├── api/                                    # Frontend API & bridge routing layer
├── components/                             # Global reusable UI primitives (shadcn/Radix)
└── features/
    ├── browser-agent/                      # Embedded Chromium automation & interactive viewer
    └── editor/
        ├── ai/                             # Agent X AI assistant & tool execution
        │   └── capability-map/             # Domain capability catalogs
        │       ├── categories/             # timeline, media-effects, text-captions, project-system, research-browser
        │       ├── registry.ts             # Capability catalog lookup
        │       └── types.ts                # Tool and parameter schemas
        ├── audio/                          # Web Audio DSP graphs, analysis engine, & measurement
        │   ├── automation/                 # Parameter automation curves & lane bindings
        │   ├── dsp/                        # Biquad math & worklet processors
        │   ├── graph/                      # Declarative audio graph compiler & validator
        │   └── measure/                    # LUFS, RMS, True-Peak, & SNR analysis
        ├── bridge/                         # Native Rust IPC communication layer
        │   ├── dispatch-facade.ts          # THE ONE write path: guarantees JS & Rust stay in step
        │   ├── native-content-driver.ts    # Native project commands & batch execution
        │   ├── native-persistence-client.ts# Native file system project load/save
        │   └── native-event-bridge.ts      # Tauri event listeners & shell detection
        ├── data/                           # Media & effect registries
        │   ├── audio-effects/              # Modular DSP effect categories
        │   │   ├── categories/             # volume, eq, dynamics, cleanup, spatial, delay-reverb, creative
        │   │   ├── presets.ts              # Multi-effect rack recipes
        │   │   └── registry.ts             # Master audio effect registry
        │   ├── fonts/                      # Font family catalogs
        │   │   ├── sans-serif/             # 5 partition catalogs
        │   │   ├── serif/                  # 2 partition catalogs
        │   │   └── [display, handwriting, monospace].ts
        │   └── video-effects/              # 12 domain video effect categories
        │       ├── categories/             # adjust, blur, color, keying, distort, film-impact, stylize, lights, generate, transform, time, utility
        │       └── registry.ts             # Video effect dictionary & presets
        ├── engine/                         # Core editing state machine
        │   ├── engine-core/                # Reducer, store, commands, factories, types
        │   ├── selectors.ts                # Memoized project selectors
        │   └── time-scale.ts               # Sub-millisecond timeline geometry & zoom mapping
        ├── panels/                         # Dockable editor workspaces
        │   ├── components/                 # Panel widgets & controls
        │   │   ├── audio-effect-graph/     # Real-time DSP response & transfer curve renderers
        │   │   ├── effect-color-control.tsx# Color picker with OK/Cancel confirmation
        │   │   ├── effect-section.tsx      # Accordion property sections
        │   │   └── clip-info-section.tsx   # Metadata & timecode readouts
        │   └── effect-controls-panel.tsx   # Inspected clip properties & applied effects
        ├── player/                         # Hybrid WebGL & native video playback loop
        │   ├── live-playhead.ts            # High-rate hardware-synced playhead
        │   ├── native-audio-driver.ts      # Low-latency native audio transport
        │   └── native-transport-driver.ts  # Rust engine playback clock bridge
        ├── render/                         # WebGL2 compositing & shader engines
        │   ├── gpu-video-wrapper/          # Video layer WebGL pipeline (textures, uniforms, upload, mega-shader)
        │   └── transition-shaders/         # GLSL transition shader families (dissolve, wipes, slides, motion, distort, lights, transforms, vr)
        └── timeline/                       # Interactive multi-track timeline UI
            ├── items/                      # Timeline clips & handles
            ├── timeline-constants.ts       # Track geometry & height tokens
            └── timeline.tsx                # Multi-track container, ruler, & placement
```

---

## ⚡ Native Rust IPC Bridge (`apps/editor-ui/src/features/editor/bridge/`)

Octavius Studio implements **The One Write Path** (`dispatch-facade.ts`):
1. **Unified Dispatch**: Every user gesture, undo/redo action, and AI tool execution dispatches through `useEngineDispatch()`.
2. **Native Content Driver**: Translates `EditorCommand` into native IPC commands (`octavius_dispatch`, `octavius_batch_begin`, `octavius_batch_end`) via Tauri IPC (`@tauri-apps/api/core`).
3. **Native Authority Hydration**: State reconciliation syncs authoritative Rust snapshots into the client store without losing UI-local ephemeral state.
4. **Transport & Clock**: High-rate playhead scrubbing and audio clocks are driven natively by Rust (`octavius_playback_play`, `octavius_playback_pause`, `octavius_playback_seek`) with sub-millisecond pacing.

---

## 🛠️ Build & Verification Workflows

### Prerequisites
- Node.js >= 20
- pnpm >= 9

### Commands

```bash
# Install dependencies
pnpm install

# Run development server
pnpm dev

# Type-check TypeScript codebase
pnpm typecheck

# Type-check browser-specific configuration
pnpm typecheck:browser

# Run contract test suites
pnpm test

# Run full production build
pnpm build
```
