Yes. In fact, given your goal, **UI fidelity needs to be part of the same remediation cycle**, not something postponed until N14/N15.

The correct target is now:

> **Behavioral parity + functional parity + visual/UI parity + interaction parity**, while still allowing the native implementation to use Slint instead of React/DOM.

So I would modify the previous prompt rather than creating a separate UI phase. The agent should fix each functional discrepancy **and simultaneously compare the corresponding native UI against the frozen web UI**.

Use this replacement directive:

# CYCLE-23 — COMPLETE N0–N13 REMEDIATION

## FUNCTIONAL + BEHAVIORAL + UI + VISUAL FIDELITY

The N0–N13 audit is complete and has FAILED the fidelity gate.

Do NOT start N14 or N15.

This cycle is now the **complete remediation pass for everything already implemented in N0–N13**.

The objective is not merely to make the Rust implementation function.

The objective is to make the native editor reproduce the frozen TypeScript editor's:

- functionality;
- behavior;
- state;
- mathematics;
- rendering;
- interactions;
- panel behavior;
- controls;
- layouts;
- visual hierarchy;
- navigation;
- feedback;
- keyboard/mouse behavior;
- and end-user experience.

The native technology remains Rust + Slint.

We are NOT translating React/DOM literally.

We ARE reproducing the resulting product behavior and experience.

---

# AUTHORITATIVE SOURCES

Frozen web editor:

`D:\Octavius_Studio_Native\video-editor`

Native application:

`D:\Octavius_Studio_Native\video-editor-native`

Native runtime:

`D:\Octavius_Studio_Native\native-export-runtime`

TypeScript→Rust converter:

`D:\Octavius_Studio_Native\typescript-to-rust`

The frozen TypeScript application is the behavioral and visual reference.

The supplied screenshots and panel descriptions are additional visual/reference evidence.

---

# CORE RULE

For every N0–N13 feature:

```text
FROZEN TS
    ↓
SOURCE BEHAVIOR
    ↓
RUST IMPLEMENTATION
    ↓
NATIVE UI
    ↓
RUNTIME / EVALUATION
    ↓
VISIBLE RESULT
```

All six layers must agree.

Do not consider a feature complete merely because the Rust state exists.

Do not consider a feature complete merely because a test passes.

Do not consider a panel complete merely because it renders.

Do not consider a visual match complete merely because it looks approximately similar.

---

# IMPORTANT — TTR POLICY

For applicable TypeScript logic:

1. Attempt TTR first.
2. If TTR supports the source, use its output.
3. If TTR fails because the source is outside its strict dialect, perform the minimum semantic adaptation required.
4. Verify the adaptation against the original TypeScript.
5. Never alter behavior simply to make conversion easier.

Do NOT translate React/TSX presentation literally.

Extract its behavior, state transitions, event semantics, geometry, and UI contract into Rust/Slint.

---

# PHASE A — FIX THE PROVEN FUNCTIONAL DEFECTS

Use the existing:

`docs/native/N0_N13_FIDELITY_AUDIT.json`

as the remediation backlog.

Do not invent a new feature list.

Fix all genuine N0–N13 functional discrepancies.

Prioritize:

1. keyframe timestamp domain;
2. deterministic export/FFmpeg resolution;
3. cold-open defaults;
4. Source panel;
5. Project/Media panel;
6. transition easing mathematics;
7. all currently degraded enabled transitions;
8. persistence compatibility;
9. remaining command/state discrepancies;
10. remaining media/audio/color/keyframe discrepancies.

For every fix:

```text
source verified
→ implementation corrected
→ test added
→ integration verified
→ visual behavior verified
```

---

# PHASE B — COMPLETE UI FIDELITY AUDIT

Now perform the same level of analysis for the UI.

Use the screenshots and panel descriptions I provide.

Compare the frozen web editor and native application panel-by-panel.

Do not focus only on colors.

Audit:

- panel existence;
- panel hierarchy;
- panel placement;
- panel dimensions;
- panel resizing;
- panel visibility;
- tab behavior;
- drawers;
- dialogs;
- menus;
- context menus;
- toolbar structure;
- navbar;
- menubar;
- timeline;
- source monitor;
- program monitor;
- project/media browser;
- effects panel;
- transitions panel;
- text panel;
- subtitle panel;
- audio panel;
- color panel;
- keyframe panel;
- inspector/effect controls;
- transport;
- rulers;
- tracks;
- headers;
- scroll areas;
- status/notice areas.

---

# UI CONTROL FIDELITY

For every visible control verify:

- control exists;
- correct label;
- correct icon;
- correct position;
- correct size;
- correct enabled/disabled state;
- correct default state;
- correct hover state;
- correct pressed state;
- correct selected state;
- correct focus behavior;
- correct tooltip where applicable;
- correct keyboard interaction;
- correct mouse interaction;
- correct resulting command/state mutation.

A button that looks correct but dispatches the wrong command is a failure.

A button that works correctly but is missing/incorrect visually is also a failure.

---

# PANEL-BY-PANEL VERIFICATION

For every panel supplied in the reference material:

```text
WEB PANEL
→ identify every element
→ identify every action
→ identify every state
→ identify every interaction
→ identify its TS implementation
→ identify native implementation
→ compare
→ correct discrepancy
→ test
→ screenshot/visual verification
```

Do not only verify the main panel.

Include:

- subpanels;
- tabs;
- drawers;
- dropdowns;
- sliders;
- numeric controls;
- checkboxes;
- switches;
- color pickers;
- curve editors;
- lists;
- thumbnails;
- context menus;
- action buttons;
- keyboard shortcuts;
- resize handles.

---

# VISUAL GEOMETRY

Measure the screenshots where possible.

Compare:

- window dimensions;
- panel widths;
- panel heights;
- spacing;
- padding;
- margins;
- alignment;
- typography;
- icon dimensions;
- control dimensions;
- timeline geometry;
- ruler positions;
- track heights;
- playhead position;
- monitor aspect ratio;
- media thumbnail dimensions.

Do not guess if measurable evidence exists.

Use the actual native rendered window for comparison.

---

# DESIGN SYSTEM

Compare the native implementation against the frozen design system:

- typography;
- font sizes;
- weights;
- line heights;
- border radii;
- borders;
- shadows;
- separators;
- backgrounds;
- surfaces;
- spacing;
- iconography;
- controls;
- states;
- color tokens.

Where the existing native token system is already intended to mirror the web implementation, correct the token rather than introducing one-off styling.

Avoid unnecessary duplicated styles.

---

# INTERACTION FIDELITY

Visual similarity is insufficient.

Verify real interaction sequences.

Examples:

```text
click panel
→ state changes
→ correct panel remains active

select clip
→ selection state changes
→ inspector changes
→ timeline reflects selection

change effect parameter
→ command
→ reducer
→ evaluation
→ preview changes

add keyframe
→ correct local time
→ keyframe appears
→ playback evaluates it

drag timeline object
→ live projection
→ snap
→ collision
→ linked movement
→ release
→ history

open project
→ media appears
→ project state restored

export
→ real render
→ real audio
→ real mux
```

Test complete sequences, not isolated controls.

---

# SCREENSHOT DIFFERENCE CLASSIFICATION

For every screenshot discrepancy classify it as exactly one of:

```text
FUNCTIONAL
STATE
GEOMETRY
RENDERING
TYPOGRAPHY
ICONOGRAPHY
SPACING
COLOR/THEME
MISSING_CONTROL
MISSING_PANEL
INTERACTION
INTENTIONAL_NATIVE_DIFFERENCE
UNVERIFIED
```

Do not dismiss discrepancies as "UI polish" when they are caused by missing functionality.

---

# RENDERING FIDELITY

Where UI or media output is rendered:

- use real native window screenshots;
- compare against the corresponding web state;
- use pixel comparison where meaningful;
- inspect significant differences;
- determine whether the difference originates from UI geometry, state, evaluator, renderer, or styling.

For video/effects/transitions/color/keyframes:

**pixel-level evidence takes priority over visual opinion.**

---

# EFFECT / TRANSITION / COLOR UI

For every effect, transition, and color feature already migrated:

Verify both:

```text
CONTROL
+
ACTUAL RESULT
```

For example:

```text
slider position
→ parameter value
→ Rust state
→ evaluator
→ rendered pixels
```

A correct-looking slider connected to an incorrect evaluator is a failure.

A mathematically correct evaluator behind an incorrect control is also a failure.

---

# KEYFRAME UI

Verify:

- keyframe creation;
- displayed keyframe position;
- clip-local timestamp;
- list/curve representation;
- selection;
- deletion;
- interpolation controls;
- easing;
- property binding;
- frame-to-frame evaluation.

Include clips whose timeline start is not zero.

---

# SOURCE / PROJECT UI

These are currently known high-severity gaps.

They must become actual functional native panels, not placeholders.

The Project panel must operate on real native media.

The Source panel must operate on actual source media and source transport.

No mock data.

No label-only placeholders.

---

# NO FAKE PARITY

Never achieve parity by:

- hiding unsupported controls;
- disabling features;
- replacing an effect with another effect;
- replacing a transition with cross-dissolve;
- hardcoding screenshot-specific positions;
- hardcoding test values;
- weakening tolerances;
- ignoring failed operations;
- silently falling back.

If something truly cannot be reproduced, mark it:

`INTENTIONAL_NATIVE_DIFFERENCE`

or

`UNVERIFIED`

with evidence.

Do not conceal it.

---

# REGRESSION PROTECTION

Every UI correction must preserve the existing N0–N13 functionality.

Run the relevant tests after each subsystem.

Then run the complete workspace suite.

Existing failures must remain explicitly identified.

Do not convert failures into passes by modifying the test expectations without proving the underlying behavior changed correctly.

---

# FINAL END-TO-END VERIFICATION

After remediation, execute the complete native workflow:

```text
cold launch
→ create/open project
→ import media
→ project/media panel
→ source panel
→ timeline
→ selection
→ move
→ trim
→ split
→ ripple
→ effects
→ transitions
→ text
→ subtitles
→ color
→ audio
→ keyframes
→ masks/crop
→ playback
→ seek
→ save
→ close
→ reopen
→ verify state
→ preview
→ export
→ verify exported media
```

Compare every relevant stage against the frozen web editor.

---

# REQUIRED EVIDENCE

Update/create:

```text
docs/native/N0_N13_FIDELITY_REMEDIATION.json
docs/native/N0_N13_FIDELITY_REMEDIATION.md
docs/native/CHECKPOINTS/cycle-23-n0-n13-remediation.md
```

For every corrected item record:

```text
node
feature
TS source
Rust source
UI source
original discrepancy
correction
test
runtime evidence
visual evidence
status
```

For every unresolved item record:

```text
reason
evidence
severity
exact affected functionality
```

---

# FINAL GATE

Do NOT move to N14/N15 after merely fixing the largest issues.

First regenerate the complete N0–N13 audit.

The desired state is:

```text
SOURCE
  ↓
RUST
  ↓
UI
  ↓
RUNTIME
  ↓
OUTPUT
```

with demonstrable parity.

The final audit must explicitly identify anything still different.

The goal is not "Rust code that resembles the web editor."

The goal is:

**A native Rust/Slint editor that behaves like the frozen TypeScript editor, exposes the same functionality, performs the same operations, produces equivalent state and rendering, and provides the same user workflow and interaction model, while allowing native-specific implementation underneath.**

Only after this N0–N13 remediation baseline is demonstrably clean should N14/N15 begin.

**Start the remediation now. Do not return a plan. Execute the work continuously and record evidence as you go.**

One important distinction: **we don't need to demand that the native UI be literally pixel-identical to the React DOM implementation**. Your actual end goal is stronger in a more useful sense: the user should be able to perform the same operations, encounter the same states and controls, and get the same results, while the native implementation can have different underlying layout technology.

And because you're going to provide screenshots, this cycle can now establish **two independent parity axes**:

```text
N0–N13
                       │
          ┌────────────┴────────────┐
          ↓                         ↓
   BEHAVIORAL PARITY           VISUAL/UI PARITY
          │                         │
   TS → Rust → Runtime       Web screenshot → Native
          │                         │
          └────────────┬────────────┘
                       ↓
              INTEGRATED PARITY
                       ↓
              REAL USER WORKFLOW
                       ↓
              N14 → N15
```

That is the right point to spend the time now. Otherwise you'd risk polishing N14/N15 around functionality that the audit has already demonstrated is still divergent.



















