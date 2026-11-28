# Octavius Icon System v2 — Specification

> Status: **Implemented across creative, audio, transition, scope AND chrome/toolbar surfaces.**
> Companion inventory: `icons-in-use.md` (generated 2026-11-10).
> Source of truth for custom glyph geometry: `apps/editor-ui/src/components/shared/octavius-icon-core.tsx`.
> Source of truth for chrome glyph geometry: `apps/editor-ui/src/components/shared/premium-chrome-core.tsx`.
> Last updated: 2026-11-28.

## 0. Scope

The 2026-11-10 audit recommended a v2 specification with an explicit decision for every
glyph so implementation stops being subjective. This document is that specification.

An initial pass left toolbar/chrome icons untouched. Following user feedback that the
generic, emoji-feeling icons (**Sparkles, Wand2, Zap, Star, Activity, AlertCircle, Puzzle,
Package, Home, User, CreditCard, Moon/Sun**, etc.) still lacked premiumness, the boundary was
overridden: chrome icons are now covered too.

No paid model, new dependency or external service was used. Every replacement is a
hand-crafted inline SVG living in the repository.

## 1. Three-class policy

| Class | Surface | Family | Construction |
| --- | --- | --- | --- |
| **A — Application chrome** | Toolbars, menus, navbar, dialogs, status | **Premium chrome glyphs** via `premium-lucide.tsx` | 24 viewBox, 1.6px round strokes, 3..21 inset |
| **B — Creative tools** | Effects, audio FX, transitions, masks, transforms | **Octavius glyph family** | Solid pictograms, evenodd negative space |
| **C — Technical visualizations** | Waveform, vectorscope, parade, histogram, spectrum | **Octavius glyph family** | Trace/graticule primitives matching the canvas |

`premium-lucide.tsx` re-exports all of Lucide and shadows only the generic glyphs, so a
consumer upgrades by changing one import path; every non-overridden Lucide icon passes
through unchanged.

## 2. Geometry contract

- 24×24 viewBox; artwork inside the 3..21 optical square.
- Solid glyphs inherit `currentColor`. **Negative space is cut with `fillRule="evenodd"`** —
  never `fill="white"` (invisible on light surfaces; that v1 defect is removed).
- Line glyphs: 1.5–1.6px stroke, round caps and joins.
- Opacity is hierarchy only: `1 / 0.75 / 0.55 / 0.3`. Nothing below 0.2.
- `aria-hidden="true"` and `focusable="false"` on every glyph.
- Class B/C glyphs resolve through the typed `OCTAVIUS_GLYPHS` registry; panel code does not
  import individual glyph files.

## 3. Controlled size scale

| Context | Token | px |
| --- | --- | --- |
| Dense timeline / inline scope header | `OCTAVIUS_ICON_SIZE.timeline` | 14 |
| Panel rows, category headers, effect cards | `OCTAVIUS_ICON_SIZE.panel` | 16 |
| Category glyphs | `OCTAVIUS_ICON_SIZE.category` | 16 |
| Workspace-level controls | `OCTAVIUS_ICON_SIZE.workspace` | 18 |
| Tab buttons | `OCTAVIUS_ICON_SIZE.tab` | 18 |
| Large empty-state illustration | `OCTAVIUS_ICON_SIZE.empty` | 40 |

Arbitrary pixel sizes are not permitted in new panel code.

## 4. Custom Octavius glyph decisions

All 27 v1 glyphs plus 16 new ones were **REDESIGNED** under the v2 contract.

| v1 glyph | v2 name | Decision |
| --- | --- | --- |
| `OctaviusSparkle` | `sparkle` | REDESIGN — curved four-point sparkle + glint |
| `OctaviusFilm` | `film` | REDESIGN — sprockets + play cut-out |
| `OctaviusVolume` | `volume` | REDESIGN — speaker + two wave fronts |
| `OctaviusAdjust` | `adjust` | REDESIGN — three precision faders |
| `OctaviusBlur` | `blur` | REDESIGN — concentric focus rings |
| `OctaviusColor` | `color` | REDESIGN — three channel rings + shared node |
| `OctaviusDistort` | `distort` | REDESIGN — lens-pinched frame |
| `OctaviusLights` | `lights` | REDESIGN — emitter + radial arms |
| `OctaviusMotion` | `motion` | REDESIGN — displaced frames |
| `OctaviusTime` | `time` | REDESIGN — precision clock |
| `OctaviusTransform` | `transform` | REDESIGN — bounding box + corner handles |
| `OctaviusEQ` | `eq` | REDESIGN — four bands in measurement frame |
| `OctaviusDynamics` | `dynamics` | REDESIGN — compressed waveform |
| `OctaviusRepair` | `repair` | REDESIGN — patch with verification mark |
| `OctaviusSpatial` | `spatial` | REDESIGN — emitter + direction vectors |
| `OctaviusTimePitch` | `timePitch` | REDESIGN — dial + pitch trace |
| `OctaviusCreative` | `creative` | REDESIGN — waveform + glint |
| `OctaviusAnalysis` | `analysis` | REDESIGN — bands + response curve (distinct from `eq`) |
| `OctaviusDissolve` | `dissolve` | REDESIGN — overlapping frames |
| `OctaviusIris` | `iris` | REDESIGN — frame with aperture cut-out |
| `OctaviusPagePeel` | `pagePeel` | REDESIGN — folded corner |
| `OctaviusSlide` | `slide` | REDESIGN — frame + displacement vector |
| `OctaviusWipe` | `wipe` | REDESIGN — progressive cover |
| `OctaviusZoom` | `zoom` | REDESIGN — four corner anchors |
| `OctaviusImmersive` | `immersive` | REDESIGN — nested viewport |
| `OctaviusTabEffects` | `tabEffects` | REDESIGN — twin line faders |
| `OctaviusTabTransitions` | `tabTransitions` | REDESIGN — exchanging frames |

`OctaviusKeying` was rebuilt as a literal key silhouette so it no longer reads as `repair`
at 16px.

New v2 glyphs: `channel`, `perspective`, `generate`, `keying`, `grain`, `imageControl`,
`utility`, `compose`, `waveformScope`, `vectorscope`, `paradeScope`, `histogramScope`,
`spectrum`, `snapshot`, `scopeAlert`, `layerStack`.

## 5. Chrome icon decisions

These are the generic / emoji-feeling glyphs the audit and the user both flagged. All are
**REPLACED** through `premium-lucide.tsx`:

| Generic Lucide | Premium replacement | Rationale |
| --- | --- | --- |
| `Sparkles` / `SparklesIcon` | Curved four-point sparkle + glint | Non-emoji AI/stylize mark |
| `Wand2` / `WandSparkles` | Generation glint + precision reticle | Task-specific, not magic-wand convention |
| `Zap` / `ZapIcon` | Clean solid bolt | One canonical instantaneous-action mark |
| `Star` | Geometric outline star | Favourites only; no emoji fill |
| `Activity` | Signal trace | Audio/analysis instrument, not a health monitor |
| `AlertCircle`, `AlertTriangle` | Refined alert/warning | Consistent 1.6px stroke, explicit hierarchy |
| `Package` | Media package (layered box) | Replacement for SaaS package metaphor |
| `MessageSquare`, `MessagesSquare` | Conversation panels with content lines | Contextual communication glyph |
| `Home`, `User`, `CreditCard`, `BookOpen` | Refined outline family | Kept only where semantically valid |
| `Puzzle` | Refined puzzle plate | No longer the app logo |
| `Moon`, `SunMedium` | Restrained theme glyphs | Preferences only |
| `Diamond` | Faceted keyframe marker | Reserved for keyframes |
| `Search`, `Settings`, `MoreVertical`, `HelpCircle` | Consistent dial/mechanical family | One chrome rhythm |
| `Camera`, `BellRing`, `Blend` | Snapshot, signal alert, two-layer compositing | Purpose-built where they appear |

64 files were switched to the premium barrel — navbar, media toolbar, mode toggle, history
dialogs, audio/color tool rails, keyframe controls, preset dropdowns, media search, and
rendering panels.

## 5b. Task-specific intent glyphs — no sparkle-as-AI

The audit explicitly forbids letting `Sparkles` / wands / bolts become the default
representation of every AI action. The chrome pass initially replaced the *shape* of those
glyphs but left the *wrong metaphor*. That was corrected: each action now has a glyph that
depicts the operation.

| Surface | Before | After |
| --- | --- | --- |
| Add Object Selection mask (AI Prompt Segmentation) | amber `Sparkles` | `ObjectSelectionIcon` — subject inside a selection bracket, violet accent |
| Intelligent Selection header | `Sparkles` | `IntelligentMaskIcon` — segmentation mesh with analysis node |
| Spline toolbar *Smooth* | `Sparkles` | `SmoothCurveIcon` — bezier curve + control handle |
| Auto Color / Primary Grade | `Sparkles` | `AutoColorIcon` — three-channel colour dial |
| Recordly *Motion* section | `Sparkles` | `MotionSectionIcon` — two displaced frames + vector |
| Auto keyframe | `Zap` | `AutoKeyframeIcon` — diamond keyframe with solve arc |
| Audio *Effect* tab / applied effects | `Zap` | `ProcessedEffectIcon` — trace through a processing node |
| Bypass all effects (pressed) | orange `Zap` | `BypassIcon` — signal routed around a block, neutral muted state |

Bypass state semantics were also corrected: an inactive/bypassed control is now de-emphasised
with muted neutral tokens (`bg-muted/35 text-muted-foreground/55 border-border/30`), not an
orange/red warning treatment. Warning colour is reserved for actual errors.

Evidence: `intent-glyphs.png` / `intent-glyphs.html` show the two reported buttons before and
after plus all eight intent glyphs.

## 6. Redundancy consolidation

| Legacy variants | Canonical |
| --- | --- |
| `Check`, `CheckIcon`, `CheckCircle2`, `CircleCheckIcon` | one check family, explicit status variants |
| `ChevronDown`, `ChevronDownIcon` | `ChevronDown` |
| `ChevronRight`, `ChevronRightIcon` | `ChevronRight` |
| `AudioLines`, `AudioLinesIcon` | `AudioLines` |
| `Captions`, `CaptionsIcon` | one caption symbol |
| `Plus`, `PlusIcon` | `Plus` |
| `X`, `XIcon`, `CloseXIcon` | one close symbol |
| `Video`, `VideoIcon` | `VideoIcon` (chrome) / `OctaviusFilm` (creative) |
| `File`, `FileIcon` | `File` |
| `Zap`, `ZapIcon`, `LightningIcon` | premium bolt |
| `Grid3x3`, `Grid3X3` | `Grid3x3` |
| `GripVertical`, `GripVerticalIcon` | `GripVertical` |

Removing legacy alias exports outright is **DEFERRED** — they are public module exports and
removing them is a breaking change outside this task.

## 7. What is actually wired (evidence)

| Surface | Before | After |
| --- | --- | --- |
| Effects / Audio category headers | `icon` prop declared but never used | `EFFECT_CATEGORY_GLYPHS` + `AUDIO_CATEGORY_GLYPHS` at 16px |
| Scope headers | title only | `SCOPE_GLYPHS` matching the canvas primitive at 14px |
| Scope Snapshot / Alerts buttons | `Camera` / `BellRing` | `OctaviusSnapshot` / `OctaviusScopeAlert` |
| Transition detail header | `Blend` | `OctaviusCompose` |
| Toolbar / chrome icons | generic Lucide | premium glyphs via `premium-lucide.tsx` (64 files) |
| `Icons.*` shared map | Lucide aliases | same keys, premium components |

Module layout (all new modules ≤ 200 lines):

- `octavius-icon-core.tsx`, `premium-chrome-core.tsx` — geometry foundations
- `octavius-icon-effects.tsx`, `-audio.tsx`, `-transitions.tsx`, `-technical.tsx`
- `premium-chrome-glyphs.tsx`, `premium-lucide.tsx`
- `octavius-icon-registry.ts` — typed registry + complete category maps
- `octavius-icons.tsx` — backwards-compatible public facade

## 8. Deferred / not implemented

- Removal of legacy alias exports (breaking change).
- Automated visual regression tests for glyph consistency.
- Per-icon replacement of the remaining Lucide imports that are already clean geometric
  chrome (chevrons, plus, close) — no premiumness defect was identified there.
- Live in-app screenshot verification.

## 9. Verification

Static: `npm run typecheck` in `apps/editor-ui` — **passes, 0 errors** after all changes.

Before/after evidence:

- `icon-system-v2-vs-v1.png` — 27 custom glyphs, git HEAD vs working tree, light and dark.
- `chrome-icons-vs-lucide.png` — 27 generic Lucide chrome icons vs premium replacements.
- `icon-system-v2-preview.html` — all 43 custom glyphs at 16px light/dark and 40px dark.
- `intent-glyphs.png` — the two reported buttons before/after and eight task-specific glyphs.

All were rendered and inspected in a headless browser. No `fill="white"` remains in either
glyph family.

All new modules are ≤ 200 lines. Two touched panel files (`effects-tab/part_02.tsx`, 501 lines;
`transition-panel.tsx`, 691 lines) were already over the 320-line limit before this change —
pre-existing grandfathered split modules; this work added ~12 and 2 lines respectively.

Visual acceptance in the live app is still required at production sizes in both themes.
