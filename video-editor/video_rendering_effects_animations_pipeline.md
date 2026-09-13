# Video Rendering Pipeline — Effects, Animations, Transitions, Compositing, and Native Export

## Purpose

This document explains the current mental model for how visual features are applied to video, image, text, caption, and other timeline layers in the editor, and how those same visual semantics should be reproduced by the native Rust/wgpu exporter.

The central idea is:

> The browser preview uses several different rendering technologies to produce one final image. CSS, WebGL, browser typography, animations, transitions, and compositing are not one system. They operate at different layers of the rendering process.

For native export, the exact browser technologies do not need to be reused. The **visual semantics and final result** must be reproduced.

---

# 1. High-Level Pipeline

A simplified browser-side rendering flow is:

```text
Timeline / Editor State
        ↓
Frame Evaluation
        ↓
Concrete state for current frame
        ↓
Media / Text / Graphics
        ↓
Transforms
        ↓
Effects
        ↓
Transitions
        ↓
Layer Compositing
        ↓
Final Browser Preview
```

A video begins as decoded media:

```text
Video File
    ↓
Browser Video Decoder
    ↓
Raw Video Frame
    ↓
Rendering Operations
    ↓
Final Visible Frame
```

The rendering operations may be implemented with CSS, WebGL, DOM/browser text rendering, Canvas, or other browser technologies.

---

# 2. CSS Effects

Some effects can be applied through browser CSS.

Typical examples include:

```text
Brightness
Contrast
Saturation
Blur
```

Conceptually, the browser may receive something equivalent to:

```css
filter:
    brightness(...)
    contrast(...)
    saturate(...)
    blur(...);
```

For example:

```text
Video
 ↓
Brightness
 ↓
Contrast
 ↓
Saturation
 ↓
Blur
 ↓
Visible result
```

The important point is that JavaScript does not necessarily process every pixel itself.

Instead, the application tells the browser which CSS filter values should apply, and the browser performs the rendering.

Example state:

```text
Brightness = 120%
Contrast   = 110%
Saturation = 80%
Blur       = 5px
```

The browser interprets those values and produces the filtered video.

---

# 3. WebGL Effects

More sophisticated effects may use WebGL.

WebGL works differently from ordinary CSS filters.

The video frame is treated as a GPU texture:

```text
Video Frame
     ↓
GPU Texture
     ↓
WebGL Shader
     ↓
Pixel / Texture Processing
     ↓
Rendered Texture
```

A shader is a small GPU program.

Conceptually:

```text
Read source pixel / texture coordinate
              ↓
Run effect mathematics
              ↓
Calculate modified pixel
              ↓
Write output
```

This makes effects possible that go substantially beyond standard CSS filters.

Examples can include:

```text
Glitch
Pixelation
Distortion
Wave
Chromatic aberration
Noise
Lens effects
Stylized color processing
Other custom shader effects
```

A distortion shader, for example, might modify texture coordinates before sampling the video:

```text
Original UV coordinates
        ↓
Distortion mathematics
        ↓
Modified UV coordinates
        ↓
Sample video texture
        ↓
Output pixel
```

Therefore:

```text
CSS Effect
    ↓
Browser provides the filtering implementation

WebGL Effect
    ↓
Application-provided shader defines GPU pixel processing
```

---

# 4. CSS and WebGL Can Affect the Same Clip

A single clip can potentially contain multiple categories of processing.

For example:

```text
Position animation
Scale animation

Brightness
Contrast
Blur

WebGL glitch effect
```

Conceptually, the resulting processing could resemble:

```text
Video
  ↓
WebGL Effect
  ↓
CSS Filters
  ↓
Transform
  ↓
Browser Composition
  ↓
Final Preview
```

However, the **actual ordering must be determined from the existing preview implementation**.

It must not be guessed.

For example:

```text
Blur → Glitch
```

may produce a different image from:

```text
Glitch → Blur
```

Therefore effect ordering is part of the editor's canonical visual semantics and must be preserved by native export.

---

# 5. Animations Are Not Necessarily Pixel Effects

Animations generally belong to a different layer of the system.

Their primary job is to determine **how values change over time**.

Example:

```text
Scale Animation

Frame 0  → 100%
Frame 15 → 125%
Frame 30 → 150%
```

At a particular frame, the evaluation engine calculates the concrete value.

For example:

```text
Frame 17:

scale = 1.2867
```

The renderer does not need to independently evaluate the animation again.

The architecture is:

```text
Animation / Keyframes
        ↓
Evaluation Engine
        ↓
Concrete value for current frame
        ↓
Renderer
```

The renderer might receive:

```text
position = (423.7, 217.4)
scale    = 1.2867
rotation = 13.2°
opacity  = 0.84
```

It does not need the original keyframe timeline if evaluation has already resolved it.

---

# 6. Animation Presets

Animation presets follow essentially the same principle.

Consider a hypothetical `Zoom In` preset:

```text
0%
scale   = 0.5
opacity = 0

50%
scale   = 0.8
opacity = 0.6

100%
scale   = 1.0
opacity = 1
```

At a particular frame:

```text
Animation Preset
       ↓
Evaluation
       ↓
scale   = 0.67
opacity = 0.34
       ↓
Renderer
```

At the next frame:

```text
scale   = 0.70
opacity = 0.39
```

The renderer does not necessarily care whether those values originated from:

- manual keyframes,
- an animation preset,
- another animation system,
- or static clip properties.

By rendering time, they should be concrete values.

---

# 7. Effects Can Also Be Animated

Effects and animation can work together.

For example:

```text
Blur Animation

0 sec → 0px
1 sec → 30px
```

Evaluation could produce:

```text
Frame 0:
blur = 0

Frame 15:
blur = 15

Frame 30:
blur = 30
```

The effect renderer then receives the evaluated blur radius.

The same concept applies to a WebGL effect.

Example:

```text
Glitch Intensity

0 sec → 0
1 sec → 100
```

At a particular frame:

```text
glitchIntensity = 63.4
```

That value can become a shader parameter:

```text
Video Texture
      +
glitchIntensity = 63.4
      ↓
WebGL Shader
      ↓
Modified Texture
```

Therefore animation and rendering technology are separate concerns.

Animation determines **what the parameter value is at a particular time**.

The rendering system determines **how that value changes the pixels**.

---

# 8. Keyframes

Keyframes should remain upstream of the renderer.

Example:

```text
0 ms    → X = 0
500 ms  → X = 300
1000 ms → X = 700
```

At one particular output frame, evaluation might calculate:

```text
X = 241.73
```

The renderer should receive:

```text
x = 241.73
```

rather than independently processing the keyframe curve.

The same rule applies to:

```text
Position
Scale
Rotation
Opacity
Effect parameters
Transition progress
Volume
Other animated properties
```

This prevents the GPU renderer from becoming a second timeline/evaluation engine.

---

# 9. Transitions

Transitions differ from ordinary single-input effects.

A normal effect can conceptually operate on one image:

```text
Video A
   ↓
Effect
   ↓
Output
```

A transition generally needs two rendered inputs:

```text
Outgoing Video A ────┐
                     │
                     ├── Transition Operation → Output
                     │
Incoming Video B ────┘

progress = 0.43
```

A simple dissolve can conceptually be represented as:

```text
Output =
A × (1 - progress)
+
B × progress
```

Therefore:

```text
progress = 0.0
→ A

progress = 0.5
→ mixture of A and B

progress = 1.0
→ B
```

A more complex GPU transition still follows the same architectural pattern:

```text
Outgoing Texture
Incoming Texture
Transition Progress
Transition Parameters
        │
        ▼
Transition Shader
        │
        ▼
Output Texture
```

Transition progress should normally be evaluated before the RenderGraph is executed.

---

# 10. Compositing

Individual layers eventually need to be combined.

Example timeline:

```text
V3    Text
V2    Overlay Video
V1    Main Video
```

After individual layer rendering:

```text
V1 Rendered Texture ──────┐
                          │
V2 Rendered Texture ──────┼──► Layer Compositor
                          │
Text Rendered Texture ────┘
                               │
                               ▼
                           Final Frame
```

Compositing must account for things such as:

```text
Layer order
Opacity
Alpha
Blend modes
Transforms
Masks
Transparent regions
```

For example:

```text
V2 opacity = 50%
```

means V2 must be combined with the content underneath it rather than simply replacing it.

Correct individual clip rendering is therefore not enough. The compositor itself must also be correct.

---

# 11. Text and Captions

Text is another rendering category.

Browser text can involve:

```text
Text String
    ↓
Font Resolution
    ↓
Text Shaping / Layout
    ↓
Glyph Rendering
    ↓
Styling
    ↓
Transform
    ↓
Animation
    ↓
Composition
```

Rendering:

```text
HELLO WORLD
```

requires much more information than the string itself.

Potential properties include:

```text
Font family
Font file
Weight
Style
Size
Kerning
Letter spacing
Line height
Alignment
Wrapping
Stroke
Shadow
Background
Position
Scale
Rotation
Opacity
```

If the text is animated:

```text
Text Animation
      ↓
Evaluation
      ↓
Concrete text state for current frame
      ↓
Typography Renderer
      ↓
Rendered Text Texture
      ↓
Compositor
```

Captions follow the same broad idea, but their state can additionally depend on:

```text
Caption timing
Active subtitle segment
Word timing
Word-level animation
Highlight state
Caption animation
```

Native typography must eventually reproduce the browser preview's intended layout and appearance rather than silently substituting different font behavior.

---

# 12. Browser Preview as a Collection of Rendering Systems

The browser preview should not be thought of as one single rendering technology.

A better model is:

```text
                         Editor State
                              │
                       Frame Evaluation
                              │
             ┌────────────────┼────────────────┐
             │                │                │
             ▼                ▼                ▼
        Video / DOM         WebGL             Text
             │                │                │
        CSS Filters        Shaders      Browser Typography
             │                │                │
             └────────────────┼────────────────┘
                              │
                        Compositing
                              │
                              ▼
                       Browser Preview
```

Depending on the feature, the browser can use:

```text
React / Remotion
DOM
CSS
Canvas
WebGL
Browser typography
Browser media playback
```

These technologies collectively produce the preview frame.

The browser preview remains the visual authority.

---

# 13. Native Rust Export Does Not Literally Reuse CSS or WebGL

The native Rust renderer does not need to run browser CSS.

Likewise, wgpu does not literally execute WebGL.

Instead, native export should reproduce the same semantics using native rendering technologies.

Conceptually:

```text
BROWSER                         NATIVE RUST / WGPU

CSS brightness       ───────►   WGSL brightness operation
CSS contrast         ───────►   WGSL contrast operation
CSS saturation       ───────►   WGSL saturation operation
CSS blur             ───────►   WGSL blur implementation

WebGL GLSL shader    ───────►   Semantically ported WGSL shader

CSS transform        ───────►   GPU transform operation

Browser compositing  ───────►   GPU compositor

WebGL transition     ───────►   WGSL transition

Browser text         ───────►   Native typography system
```

The implementation technology changes.

The intended visual meaning must not.

---

# 14. WebGL → WGSL Migration

Existing WebGL effects should be semantically ported rather than approximately recreated.

For every shader migration, important behavior includes:

```text
Parameter semantics
Parameter ranges
Identity/default values
Units
UV coordinate system
Origin/orientation
Texture sampling
Filtering
Wrapping
Edge behavior
Precision
Clamping
Color-space behavior
Alpha behavior
Effect ordering
```

The goal is not merely:

```text
GLSL syntax → WGSL syntax
```

The goal is:

```text
Existing browser shader behavior
             ↓
Equivalent native GPU behavior
             ↓
Browser/native visual parity
```

---

# 15. Example: One Clip Through the Complete System

Consider a clip containing:

```text
Position animation
Scale animation

Brightness = 120%
Contrast   = 110%
Blur       = 4px

WebGL glitch effect
Animated glitch intensity

Dissolve transition

Opacity = 80%
```

At output frame 137, evaluation might produce:

```text
sourceTime       = 4.28333 sec

position         = (327.4, 184.2)
scale            = 1.173
rotation         = 0
opacity          = 0.80

brightness       = 1.20
contrast         = 1.10
blur             = 4.0

glitchIntensity  = 0.637

transition:
    type          = dissolve
    progress      = 0.428
```

Notice that the animation system has now been reduced to concrete values.

The RenderGraph could then conceptually represent:

```text
Media
  │
  ▼
Transform
  │
  ▼
EffectStack
  ├── Brightness 1.20
  ├── Contrast 1.10
  ├── Blur 4.0
  └── Glitch 0.637
  │
  ▼
Transition
  │
  ▼
Composite
  │
  ▼
Output
```

wgpu is responsible for actually executing those rendering operations on GPU textures.

---

# 16. The Three-Layer Mental Model

The easiest way to understand the entire architecture is to separate it into three questions.

## Layer 1 — What should happen?

This includes:

```text
Timeline
Keyframes
Animation presets
Transitions
Clip timing
Effect parameter animation
Source-time mapping
```

These belong primarily to **Evaluation**.

```text
Editable Project State
        ↓
Evaluation Engine
```

---

## Layer 2 — What must be drawn for this frame?

Evaluation produces concrete values.

For example:

```text
sourceTime = 4.28333

x = 327.4
y = 184.2
scale = 1.173
rotation = 13.2
opacity = 0.80

blur = 4.0
brightness = 1.20

glitchIntensity = 0.637

transitionProgress = 0.428
```

These become the frame's rendering instructions.

```text
EvaluatedFrame
      ↓
RenderGraph
```

The RenderGraph represents **one already-evaluated frame**.

It should not become another timeline engine.

---

## Layer 3 — How are the pixels actually created?

The browser may use:

```text
CSS
WebGL
DOM
Canvas
Browser typography
```

The native exporter may use:

```text
wgpu
WGSL
Native typography
Native decoding
Native compositing
```

So:

```text
                   SAME SEMANTICS

Browser Renderer                  Native Renderer
────────────────                  ───────────────

CSS                    ↔          WGSL
WebGL / GLSL           ↔          wgpu / WGSL
Browser compositor     ↔          GPU compositor
Browser typography     ↔          Native typography
```

The rendering technology can differ.

The intended frame should not.

---

# 17. Native Export Architecture

The production architecture is:

```text
Editor
(read-only visual authority)
        │
        ▼
Export Snapshot
        │
        ▼
ProjectState
        │
        ▼
Evaluation Engine
        │
        ▼
EvaluatedFrame
        │
        ▼
RenderGraph
(one already-evaluated frame)
        │
        ▼
Render Pipeline
   ┌────┴────┐
   ▼         ▼
GPU/wgpu    CPU
PRIMARY     FALLBACK
   │
   ▼
Rendered Frames
   │
   ├── Audio Pipeline
   │
   ▼
Encoder
   │
   ▼
Muxer
   │
   ▼
MP4
```

The browser preview is the visual reference.

The native GPU renderer is the production target.

The CPU renderer is fallback and diagnostic infrastructure.

---

# 18. Current GPU Implementation Problem

The architecture itself is largely established.

The current major problem is that many RenderGraph operations are not yet genuinely executed by the wgpu backend.

The audit reported behavior approximately equivalent to:

```text
Media        → implemented
SolidColor   → implemented

Transform    → passthrough / incomplete
Crop         → passthrough / incomplete
EffectStack  → passthrough / incomplete
Mask         → passthrough / incomplete
Adjustment   → passthrough / incomplete
Output       → passthrough / incomplete

Transition   → effectively returns input A

Text         → blank texture

Composite    → effectively returns first layer
```

Therefore the system can correctly determine:

```text
rotation = 25°
blur = 4
brightness = 1.2
opacity = 0.7
```

and correctly create conceptual RenderGraph instructions:

```text
Media
 ↓
Transform
 ↓
Effects
 ↓
Composite
```

while the GPU executor still effectively performs:

```text
Media
 ↓
Transform → do nothing
 ↓
Effects → do nothing
 ↓
Composite → return incomplete layer
 ↓
Incorrect / raw-looking output
```

This explains why architecture can appear correct while exported pixels remain wrong.

The rendering instructions exist, but the GPU backend still needs to execute them properly.

---

# 19. GPU Completion Requirements

The wgpu renderer ultimately needs real execution for:

```text
Media
Transform
Crop
EffectStack
Color grading
Transition
Composite
Masks
Adjustment layers
Text
Captions
Graphics
Output
```

WGSL source strings alone are not sufficient.

Real GPU execution requires infrastructure such as:

```text
Shader modules
Render/compute pipelines
Bind-group layouts
Bind groups
Uniform buffers
Textures
Samplers
Intermediate textures
Render targets
Render passes
Texture reuse
```

---

# 20. GPU Safety During Migration

Until the GPU backend supports every capability required by a project, unsupported features must not silently disappear.

The intended policy is:

```text
Project
   ↓
Capability Preflight
   ↓
Can GPU render everything required?
       │
   ┌───┴───┐
  YES      NO
   │        │
   ▼        ▼
 GPU      Whole CPU fallback
Export    or explicit error
```

Avoid silent output such as:

```text
GPU supports media
but ignores blur
but ignores transition
but drops text
→ reports successful export
```

That is visually corrupt even if the MP4 itself is technically valid.

---

# 21. Why Effect Order Matters

Rendering operations are generally not interchangeable.

For example:

```text
Blur → Transform
```

can differ from:

```text
Transform → Blur
```

Likewise:

```text
Brightness → Glitch
```

can differ from:

```text
Glitch → Brightness
```

And:

```text
Effect → Transition
```

can differ from:

```text
Transition → Effect
```

Therefore the native renderer must reproduce the actual semantic ordering used by the browser preview.

The existing browser implementation must be inspected when that ordering is not already explicitly represented.

---

# 22. Final Conceptual Diagram

The complete mental model is:

```text
                         EDITOR PROJECT
                              │
                              ▼
                    TIMELINE / ANIMATION
                              │
                              │
                 keyframes, presets, timing
                              │
                              ▼
                         EVALUATION
                              │
                              │
                   concrete frame values
                              │
                              ▼
                       EVALUATED FRAME
                              │
                              ▼
                         RENDER GRAPH
                              │
          ┌───────────────────┼────────────────────┐
          │                   │                    │
          ▼                   ▼                    ▼
      Transform           Effect Stack        Typography
          │                   │                    │
          │          ┌────────┴────────┐           │
          │          ▼                 ▼           │
          │     CSS-equivalent      WebGL/WGSL     │
          │        effects            effects      │
          │          │                 │           │
          └──────────┴────────┬────────┴───────────┘
                             │
                             ▼
                         Transition
                             │
                             ▼
                         Composite
                             │
                             ▼
                           Output
                             │
                             ▼
                       Rendered Frame
                             │
                             ▼
                          Encoder
                             │
                             ▼
                           Muxer
                             │
                             ▼
                            MP4
```

---

# 23. Core Rules

The rendering architecture can be summarized by these rules:

1. **Browser preview is the visual authority.**
2. **CSS, WebGL, typography, animation, transitions, and compositing are different rendering concerns.**
3. **Animations and keyframes primarily resolve values over time.**
4. **Evaluation should resolve those values before rendering.**
5. **RenderGraph represents one already-evaluated frame.**
6. **The GPU renderer must not become a second timeline engine.**
7. **CSS effects must be reproduced natively rather than requiring CSS in Rust.**
8. **WebGL shaders should be semantically ported to WGSL.**
9. **Effect ordering is part of visual correctness.**
10. **Transitions generally operate on two rendered inputs plus evaluated progress.**
11. **Compositing combines all rendered layers in the correct order.**
12. **Typography is a dedicated rendering problem and cannot simply be treated as another CSS filter.**
13. **Different browser/native technologies are acceptable; different visual semantics are not.**
14. **Unsupported GPU features must never silently disappear.**
15. **Native correctness must ultimately be verified against browser-preview reference frames.**

---

# 24. One-Sentence Summary

> The editor first evaluates timeline state, keyframes, presets, transitions, and animated parameters into concrete values for a specific frame; the browser then turns those values into pixels using technologies such as CSS, WebGL, DOM/browser typography, and compositing, while the native Rust exporter must consume the same evaluated semantics through RenderGraph and reproduce the same final pixels using wgpu/WGSL, native typography, GPU compositing, and native media infrastructure.
