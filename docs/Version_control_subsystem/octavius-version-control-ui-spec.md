# Project Octavius — Version Control Timeline
## Complete UI/UX Specification for AI Agent Implementation

**Document purpose:** This is the complete, implementation-ready specification for the Version Control Timeline system in Project Octavius. Every panel, button, state, interaction, edge case, and visual detail is described here. An AI agent should be able to build the full interface from this document alone.

**Scope:** Single-user only. No collaboration features. All version control is visual — zero commands, zero terminology borrowed from Git, zero technical jargon exposed to the user.

**Language philosophy:** Never use the words "commit," "branch," "merge," "HEAD," "revert," "cherry-pick," or "diff" in the UI. Replace them with plain human language:
- Commit → Save Version
- Branch → Version Line
- Merge → Combine
- Cherry-pick → Bring this change over
- Diff → Compare
- Revert → Undo this save's changes
- Hard reset → Go back to this version
- HEAD → Current

---

## 1. DESIGN SYSTEM

### 1.1 Color Palette

```
Background (editor base):     #0E0E10   — near-black, the editor canvas backdrop
Surface primary:              #1A1A1F   — panels, sidebars
Surface secondary:            #222228   — cards, version nodes
Surface elevated:             #2C2C35   — modals, dropdowns, tooltips
Border subtle:                #2E2E38   — hairline separators
Border default:               #3E3E4C   — panel edges
Border strong:                #5A5A70   — active elements, focus rings

Accent primary:               #7C6AFE   — purple; main interactive color (save buttons, active nodes, CTA)
Accent secondary:             #4ECDC4   — teal; current version line / main timeline
Accent tertiary:              #FF6B6B   — coral/red; destructive actions, conflict states
Accent success:               #51CF66   — green; milestone tags, exported states
Accent warning:               #FFD43B   — amber; unsaved changes indicator, warnings

Text primary:                 #F0EFF5   — main readable text
Text secondary:               #9998AC   — labels, metadata, timestamps
Text muted:                   #5E5D6E   — placeholder text, disabled states
Text on accent:               #FFFFFF   — text placed on colored backgrounds

Version line colors (for each user-created version line):
  Line 1 (default/main):      #4ECDC4   — teal
  Line 2:                     #7C6AFE   — purple
  Line 3:                     #FF9F43   — orange
  Line 4:                     #FF6B9D   — pink
  Line 5:                     #54A0FF   — blue
  Line 6:                     #5F27CD   — deep violet
  (Cycle back after 6)
```

### 1.2 Typography

```
Primary typeface:   Inter (weights: 300, 400, 500, 600)
Monospace:          JetBrains Mono (for timestamps, version IDs only)

Scale:
  Display:   24px / 600 weight / letter-spacing -0.3px
  Heading:   18px / 500 weight / letter-spacing -0.2px
  Body:      14px / 400 weight / line-height 1.6
  Label:     12px / 500 weight / letter-spacing 0.2px / uppercase: never
  Micro:     11px / 400 weight / color: text-secondary (metadata only)
  Mono:      12px / JetBrains Mono / color: text-secondary
```

### 1.3 Spacing and Radius

```
Base unit: 4px
Spacing scale: 4, 8, 12, 16, 20, 24, 32, 40, 48

Border radius:
  Small (buttons, tags, chips):   6px
  Default (cards, panels):        10px
  Large (modals, drawers):        14px
  Circular (node dots):           50%
```

### 1.4 Elevation and Shadow

```
Panel shadow (floating drawers):   0 8px 32px rgba(0,0,0,0.4)
Modal shadow:                      0 16px 64px rgba(0,0,0,0.6)
Tooltip shadow:                    0 4px 16px rgba(0,0,0,0.3)
Node glow (active version):        0 0 0 3px rgba(124,106,254,0.35)
```

### 1.5 Motion

```
Micro transitions:     150ms ease-out   (hover states, toggle switches)
Panel transitions:     220ms ease-out   (sliding panels, drawers)
Modal transitions:     280ms ease-out   (appear/disappear)
Node animations:       300ms spring     (new version node appearing)
Branch line drawing:   400ms ease-in-out (new branch line animating in)
```

---

## 2. GLOBAL LAYOUT — WHERE VERSION CONTROL LIVES

The editor has 5 main zones. Version control components appear in zones 3, 4, and 5.

```
┌──────────────────────────────────────────────────────────────────┐
│  ZONE 1: Top Menu Bar                                            │
│  [Project name] [File] [Edit] [View] ................. [Save ▼]  │
├──────────────┬───────────────────────────────────┬───────────────┤
│              │                                   │               │
│  ZONE 2:     │   ZONE 3: Preview / Canvas        │  ZONE 5:      │
│  Media       │                                   │  Version      │
│  Browser     │                                   │  History      │
│              │                                   │  Panel        │
│              │                                   │  (collapsible)│
├──────────────┴───────────────────────────────────┴───────────────┤
│  ZONE 4: Timeline + Version Track                                │
│  [Version Line selector] ──────────────────────────────────────  │
│  [Track 1 ──────────────────────────────────────────────────────]│
│  [Track 2 ──────────────────────────────────────────────────────]│
└──────────────────────────────────────────────────────────────────┘
```

**Zone 4 (Timeline)** has a special row at the very top — the **Version Track** — that sits above all editing tracks. This is always visible and cannot be hidden. It shows version save nodes as dots on a horizontal rail.

**Zone 5 (Version History Panel)** is a collapsible right sidebar, 300px wide when open. Toggled via a button in the top bar or keyboard shortcut. When collapsed, it shrinks to a 40px icon strip.

---

## 3. TOP MENU BAR — VERSION CONTROL ELEMENTS

### 3.1 Save Button (Primary CTA)

Located in the top-right area of the menu bar. This is the most important version control element.

**Normal state:**
```
[ ↑ Save Version ]
```
- Background: accent-primary (#7C6AFE)
- Text: "Save Version" — 14px, 500 weight, white
- Icon: upward arrow or cloud-upload icon (16px), left of text
- Border radius: 6px
- Padding: 8px 16px
- Always visible, always in the same position

**Unsaved changes state:**
```
[ ↑ Save Version  •  ]
```
- A small amber dot (8px circle, #FFD43B) appears at the top-right corner of the button
- The button gets a subtle amber glow: box-shadow: 0 0 0 2px rgba(255, 212, 59, 0.3)
- The amber dot pulses with a very slow (3s) opacity animation between 0.6 and 1.0 to signal "you have unsaved changes"
- Tooltip on hover: "You have unsaved changes"

**Clicking the Save Version button:**
Opens the **Save Version Dialog** (see Section 7.1). Does NOT save immediately — always shows the dialog so the user can optionally add a note.

**Right-click or dropdown arrow on Save Version button:**
Shows a small dropdown:
```
┌─────────────────────────────────────┐
│  ↑  Save Version...         Ctrl+S  │
│  ⚡  Quick Save (no note)  Ctrl+Alt+S│
│  ─────────────────────────────────  │
│  ↩  View Version History            │
└─────────────────────────────────────┘
```
- "Save Version..." → opens full Save Version Dialog
- "Quick Save (no note)" → creates a version snapshot instantly with an auto-generated name, no dialog, shows a small toast notification confirming the save
- "View Version History" → opens/focuses the Version History Panel (Zone 5)

### 3.2 Version Line Selector (Branch Switcher)

Located in the top menu bar, left of the Save button. This is always visible.

**Visual:**
```
[ ● Main  ▾ ]
```
- A colored dot (12px) matching the current version line's color
- The version line name next to it
- A small chevron-down indicating it's a dropdown
- Background: surface-secondary (#222228)
- Border: 1px solid border-default
- Border radius: 6px
- Padding: 6px 12px

**On click — dropdown opens:**
```
┌──────────────────────────────────────────┐
│  Your version lines                      │
│  ─────────────────────────────────────   │
│  ● Main                        (current) │
│  ● Social Cut                            │
│  ● Director's Version                   │
│  ● Client Review Draft                  │
│  ─────────────────────────────────────   │
│  + Create new version line               │
│  ⊙ Manage version lines...              │
└──────────────────────────────────────────┘
```
- Each line item has the colored dot, the name, and if it's the current one, a "(current)" label in text-muted
- Clicking a line item triggers a version line switch (see Section 9)
- "Create new version line" → opens the New Version Line dialog (see Section 9.2)
- "Manage version lines..." → opens the Version Lines Management panel (see Section 9.5)

### 3.3 Current Version Indicator

Located immediately to the left of the Version Line Selector. Always visible.

```
  v12  ·  2 hours ago
```
- "v12" in JetBrains Mono, 12px, text-secondary — the current version number
- "·" separator
- "2 hours ago" — relative timestamp, updates live, text-muted
- Clicking this focuses and highlights the current version node in the Version History Panel

---

## 4. VERSION TRACK (Zone 4 — Top Row of Timeline)

The Version Track is a dedicated horizontal rail that sits at the very top of the timeline editor, above all video/audio tracks. It is always visible.

### 4.1 Version Track Visual Structure

```
Height: 32px
Background: surface-primary (#1A1A1F)
Top border: 1px solid border-subtle
Bottom border: 1px solid border-default (separating it from the first edit track below)
```

**Contents of the Version Track:**
- A horizontal line (the "rail") running the full width, vertically centered at 16px
- The rail color matches the current version line's color, at 30% opacity
- Version save nodes appear as dots on this rail, positioned at the timecode where they were saved

### 4.2 Version Save Nodes (Dots on the Rail)

Each saved version appears as a dot on the rail.

**Normal node:**
- Circle, 10px diameter
- Fill: current version line's color
- Border: 2px solid surface-primary (creates an apparent gap, like a ring)

**Current version node (the latest/HEAD):**
- Circle, 14px diameter
- Fill: accent-primary (#7C6AFE)
- Glow: 0 0 0 3px rgba(124,106,254,0.25)
- Slight pulse animation (scale 1.0 → 1.08 → 1.0, 2s loop)

**Milestone-tagged node:**
- Circle, 12px diameter
- Fill: accent-success (#51CF66)
- Star icon (★) in white, 8px, centered inside the dot
- No pulse

**Hover state on any node:**
Shows a tooltip immediately above the dot:
```
┌──────────────────────────────┐
│  v8  ·  Yesterday 4:32 PM   │
│  "Color grade adjustments"  │
│  ── ── ── ── ── ── ──       │
│  3 clips changed             │
│  Audio: 2 tracks adjusted    │
└──────────────────────────────┘
```
- Tooltip has surface-elevated background, 10px radius, panel shadow
- Version number in mono, timestamp, user note (if any), and a brief auto-generated diff summary
- Appears 200ms after hover begins

**Left-click on a node:**
Opens the **Version Node Context Actions** popup (see Section 4.3)

**The rail between nodes:**
The line connecting nodes is drawn between them. If there are multiple version lines, additional rails appear below the main rail, one per active version line, each in its own color. Each rail occupies 32px of height (so the Version Track grows taller with more version lines).

### 4.3 Version Node Context Actions Popup

When a user left-clicks a version node on the rail, a small floating action panel appears near the node:

```
┌───────────────────────────────────────────┐
│  v8 — "Color grade adjustments"           │
│  Yesterday at 4:32 PM                     │
│  ─────────────────────────────────────    │
│  ▶  Preview this version                  │
│  ↙  Go back to this version               │
│  ↗  Continue editing from here            │
│  🔀  Bring a change from here...          │
│  ★  Mark as milestone                     │
│  ⇄  Compare with current                  │
│  ─────────────────────────────────────    │
│  ✕  Delete this version                   │
└───────────────────────────────────────────┘
```

**"Preview this version"** → Enters Preview Mode for this version (Section 10)
**"Go back to this version"** → Triggers the Go Back confirmation flow (Section 11)
**"Continue editing from here"** → Creates a new version line starting from this node (Section 9.2 shortcut)
**"Bring a change from here..."** → Opens Cherry-Pick flow (Section 13)
**"Mark as milestone"** → Opens milestone naming dialog (Section 8)
**"Compare with current"** → Opens the Compare/Diff view (Section 12)
**"Delete this version"** → Opens deletion confirmation (Section 14.2)

The popup closes when clicking anywhere outside it or pressing Escape.

---

## 5. VERSION HISTORY PANEL (Zone 5 — Right Sidebar)

This is the main version control workspace. It is a 300px wide panel that slides in from the right edge.

### 5.1 Panel Header

```
┌──────────────────────────────────────┐
│  Version History              ✕  ⊙  │
└──────────────────────────────────────┘
```
- Title "Version History" — 14px, 500 weight
- ✕ button: collapses the panel
- ⊙ settings button: opens Version History Settings (see Section 5.5)

### 5.2 Version Line Tabs

Below the header, a horizontal tab strip showing all version lines:

```
┌─────────────────────────────────────────────────┐
│  ● Main    ● Social Cut   ● Director's  +       │
└─────────────────────────────────────────────────┘
```
- Each tab has a colored dot + the name
- Active tab has an underline in the version line's color, text is text-primary weight 500
- Inactive tabs are text-secondary
- The "+" at the end opens the New Version Line dialog
- If more tabs than can fit, they scroll horizontally within the strip (no overflow dots, just smooth scroll)
- The active tab always scrolls into view

### 5.3 Version List (The Core of the Panel)

Below the tabs, a scrollable list of version saves for the selected version line, ordered newest to oldest.

**Each version entry in the list:**

```
┌──────────────────────────────────────────┐
│  ●  v12               2 hours ago       │
│     "Color grade final pass"            │
│     ── ── ── ── ── ── ── ── ──          │
│     3 clips  ·  2 audio  ·  1 effect   │
└──────────────────────────────────────────┘
```

Anatomy of each version entry card:
- **Left colored dot** (10px): version line color. The current version's dot is larger (14px) and in accent-primary with a subtle glow.
- **Version number**: "v12" in JetBrains Mono, 12px, text-secondary
- **Timestamp**: right-aligned, relative ("2 hours ago", "Yesterday 4:32 PM", "Nov 2"), text-muted, 11px
- **User note** (if exists): 13px, text-primary, max 2 lines, ellipsis overflow
- **If no note**: shows auto-generated name in italics, text-secondary ("Quick save · auto-named")
- **Diff summary line**: a row of small tags showing what changed — "3 clips · 2 audio · 1 effect" — text-muted, 11px
- **Bottom separator**: 1px border-subtle between entries
- **Entry height**: 72px (with note) or 56px (without note)

**Current version entry** (most recent / HEAD):
- Background: slightly lighter than other entries (surface-secondary)
- A small pill badge top-right: "Current" in accent-primary color
- The version number is accent-primary color

**Milestone entry:**
- A small green star icon (★) next to the version number
- The milestone name appears below the version number in accent-success color, 11px

**Hover state:**
- Background lightens subtly: rgba(255,255,255,0.04)
- A ••• (three-dot) menu icon appears at the far right of the entry

**Click on a version entry:**
- The entry gets a left-border highlight in accent-primary (3px)
- Expands to show the full action panel inline (see Section 5.4)
- Does NOT immediately do anything to the timeline — this is just selection/inspection

**••• Menu on each entry:**
Same options as the Version Node Context Actions popup (Section 4.3).

### 5.4 Expanded Version Entry

When a version entry is clicked and selected, it expands in place:

```
┌──────────────────────────────────────────────┐
│  ●  v12               2 hours ago  [Current] │
│     "Color grade final pass"                │
│     ── ── ── ── ── ── ── ── ── ── ── ──     │
│     WHAT CHANGED                            │
│     • Clip "Interview_03" color adjusted    │
│     • Clip "BRoll_07" trimmed +2.3s         │
│     • Master audio level −1.5dB             │
│     ── ── ── ── ── ── ── ── ── ── ── ──     │
│  [▶ Preview]  [⇄ Compare]  [••• More]       │
└──────────────────────────────────────────────┘
```
- "What Changed" section: a bullet list of auto-generated change descriptions (max 5 bullets, then "+ 3 more changes" link that expands further)
- Action buttons row at the bottom:
  - **[▶ Preview]**: enters Preview Mode
  - **[⇄ Compare]**: opens Compare view
  - **[••• More]**: opens the same dropdown as the ••• menu (all other actions)

### 5.5 Search and Filter (Within Panel)

At the top of the version list, a subtle search row:

```
  🔍  Search versions...           ▽ Filter
```
- Search field: searches version notes and auto-generated change descriptions
- Filter dropdown:
  ```
  ┌──────────────────────────┐
  │  All versions            │
  │  ── ── ── ── ── ──       │
  │  ✓  Milestones only      │
  │     This week            │
  │     This month           │
  │  ── ── ── ── ── ──       │
  │  By change type:         │
  │     Clip changes         │
  │     Audio changes        │
  │     Effect changes       │
  └──────────────────────────┘
  ```

### 5.6 Empty State (No Versions Yet)

When a project has never been saved as a version:

```
    ┌────────────────────────────────┐
    │                                │
    │        ↑                       │
    │   No versions yet              │
    │                                │
    │   Save your first version to   │
    │   start tracking your history. │
    │                                │
    │   [ Save First Version ]       │
    │                                │
    └────────────────────────────────┘
```
- Centered in the panel
- The "Save First Version" button uses accent-primary styling
- Clicking it opens the Save Version Dialog

### 5.7 Version History Settings (⊙ button)

A small dropdown that appears when clicking the settings icon in the panel header:

```
┌─────────────────────────────────────────┐
│  History settings                       │
│  ─────────────────────────────────────  │
│  Auto-save versions                     │
│  ● Off  ○ Every 15 min  ○ Every hour    │
│  ─────────────────────────────────────  │
│  Auto-save on export    [Toggle: ON]    │
│  ─────────────────────────────────────  │
│  Show diff summaries    [Toggle: ON]    │
│  ─────────────────────────────────────  │
│  Storage used: 2.4 GB                   │
│  [Optimize project storage...]         │
└─────────────────────────────────────────┘
```

---

## 6. THE VERSION TREE VIEW (Full Graph)

Accessible via a toggle button in the Version History Panel header (a small "tree" icon button). This switches the panel from the list view to a visual tree/graph view showing all version lines and their relationships.

### 6.1 Layout

The tree view renders a vertical graph where:
- Time flows top-to-bottom (newest at top)
- Each version line is a vertical column
- Version saves are circles (nodes) on each column
- Lines connect parent→child relationships
- Branch-off points show where a version line was created from another

```
  Main       Social Cut   Director's
  (teal)     (purple)     (orange)

    ●  v13 (Current)
    │
    ●  v12
    │  ╲
    ●  v11 ●  s1
    │       │
    ●  v10  ●  s2 (Current)
    │  ╲
    ●  v9   ●  d1
    │        │
    ●  v8    ●  d2 (Current)
    │
    ★  v7  ← Milestone: "Client Review"
    │
    ●  v6
```

### 6.2 Node Styles in Tree View

- Same dot conventions as the Version Track (Section 4.2)
- Each column's nodes and connecting line are in the version line's color
- Branch-off lines (diagonal) are drawn as curved bezier paths in a mid-gray (#3E3E4C)
- Milestone nodes (★) are green and slightly larger
- The current node on each line has a glow
- The currently active version line's column is visually emphasized: its rail line is full opacity, others are at 50% opacity

### 6.3 Interaction in Tree View

- **Hover over any node**: same tooltip as Section 4.2
- **Click any node**: same context actions popup as Section 4.3
- **Click a column header**: switches the active version line to that column
- **Zoom controls** (bottom-right corner of tree view): + / − / Fit All buttons to adjust the zoom level of the graph
- **Pan**: Click and drag on empty space to pan the graph

### 6.4 Combine (Merge) Button in Tree View

When in tree view, a special action becomes available. When a user hovers over the **current node** of a non-active version line, a small "→ Combine into Main" button appears next to it. Clicking it starts the Combine flow (Section 12 — Merge).

---

## 7. SAVE VERSION DIALOG

This is the dialog shown when the user clicks "Save Version" or presses Ctrl+S.

### 7.1 Dialog Design

```
┌─────────────────────────────────────────────────────────┐
│                                                         │
│   Save a new version                            ✕       │
│                                                         │
│   ┌─── Timeline snapshot preview ──────────────────┐   │
│   │  [thumbnail of timeline at current playhead]   │   │
│   └────────────────────────────────────────────────┘   │
│                                                         │
│   Add a note  (optional)                                │
│   ┌────────────────────────────────────────────────┐   │
│   │  Describe what you changed...                  │   │
│   └────────────────────────────────────────────────┘   │
│                                                         │
│   Saving to:  ● Main  (version 13)                      │
│                                                         │
│   [ Cancel ]                  [ Save Version ]          │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

**Dialog dimensions:** 480px wide, auto height
**Overlay backdrop:** rgba(0,0,0,0.6) blur(4px)

**Thumbnail preview:**
- 100% width of the dialog content area
- Aspect ratio: 16:9, capped at 160px height
- Shows the first frame of the current timeline (or the frame at the playhead)
- Has a subtle rounded border (10px radius)

**Note field:**
- Placeholder: "Describe what you changed..."
- Max length: 200 characters
- Character counter appears in bottom-right corner of field when typing (e.g., "45/200")
- Single line by default, expands to 2 lines if needed
- Pressing Enter when field is empty and dialog is open → triggers Save (same as clicking Save Version button)
- Pressing Escape → cancels dialog

**Saving to indicator:**
- Shows colored dot + current version line name + upcoming version number
- "Saving to: ● Main (version 13)"
- Small and informational — text-secondary, 12px

**Buttons:**
- "Cancel": ghost button, text-secondary, no border
- "Save Version": filled button, accent-primary background, white text

**After clicking Save Version:**
- Dialog closes immediately
- A small toast notification slides in from the bottom-right: "Version 13 saved ✓" with the version line color as a left border accent
- The new version node animates into place on the Version Track (spring animation, 300ms)
- The Version History Panel updates if it's open

### 7.2 Quick Save (No Dialog)

Triggered by Ctrl+Alt+S or the dropdown option "Quick Save."
- No dialog shown
- An auto-generated note is created: "Quick save — [time]" (e.g., "Quick save — 4:32 PM")
- Toast notification: "Quick save — v13 ✓"
- Everything else same as a normal save

---

## 8. MILESTONE DIALOG

### 8.1 Mark as Milestone

Triggered from the ••• menu on any version entry, or from the node context popup. This does NOT create a new version — it tags an existing one.

```
┌─────────────────────────────────────────────────────┐
│                                                     │
│   ★  Mark as milestone                      ✕      │
│                                                     │
│   Version 9  ·  November 1 at 11:45 AM             │
│   "Color grade pass 2"                             │
│                                                     │
│   Milestone name                                    │
│   ┌─────────────────────────────────────────────┐  │
│   │  e.g. Client Review, Final Delivery...      │  │
│   └─────────────────────────────────────────────┘  │
│                                                     │
│   [ Cancel ]                    [ Save Milestone ] │
│                                                     │
└─────────────────────────────────────────────────────┘
```

**Milestone name field:**
- Required (Save Milestone button is disabled until at least 1 character entered)
- Max 50 characters
- Suggestions appear as the user types (based on previously used milestone names): "Client Review v1", "Final Delivery", etc.

**After saving:**
- The version node on the Version Track changes to a star dot (green)
- The version entry in the history panel shows the star icon and milestone name
- Toast: "★ Milestone 'Client Review' marked"

### 8.2 Milestone Tooltip in History

Milestone versions get a special display in the version list:

```
┌──────────────────────────────────────────┐
│  ★  v9               Nov 1, 11:45 AM    │
│     CLIENT REVIEW V1 (milestone)        │
│     "Color grade pass 2"               │
│     ── ── ── ── ── ── ── ── ──          │
│     3 clips  ·  1 audio  ·  0 effects  │
└──────────────────────────────────────────┘
```

Milestone name is displayed in accent-success color, 11px, weight 500, above the user note.

---

## 9. VERSION LINES (BRANCHES)

### 9.1 The Concept — Explained Without Git Terms

In the UI, "version lines" are described as: "A version line is a separate copy of your timeline that you can edit independently. Use version lines when you want to try something different without affecting your main work."

Never say "branch." Always say "version line."

### 9.2 Creating a New Version Line

Can be triggered from:
- The Version Line Selector dropdown → "+ Create new version line"
- The ••• tab in the Version History Panel tabs → "+"
- Right-clicking any version node → "Continue editing from here" (auto-names it)
- The Version Tree View → contextual button on any node

**New Version Line Dialog:**

```
┌─────────────────────────────────────────────────────────┐
│                                                         │
│   Create a new version line                    ✕        │
│                                                         │
│   Name                                                  │
│   ┌────────────────────────────────────────────────┐   │
│   │  e.g. Social Cut, Director's Version...        │   │
│   └────────────────────────────────────────────────┘   │
│                                                         │
│   Starting from:                                        │
│   ┌────────────────────────────────────────────────┐   │
│   │  ●  Main  —  v12 (current)            ▾        │   │
│   └────────────────────────────────────────────────┘   │
│                                                         │
│   ● Start from the latest (v12)                         │
│   ○ Start from a specific saved version                 │
│                                                         │
│   Color                                                 │
│   ●  ●  ●  ●  ●  ●   (6 color swatches)                │
│                                                         │
│   [ Cancel ]              [ Create version line ]       │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

**Name field:** Required. Shows error state if name already exists: "A version line with this name already exists. Try a different name."

**Starting from:**
- Default is the current active version (most common use case)
- If "Start from a specific saved version" is selected, a version picker appears below it: a scrollable list of all saves from all version lines, each showing version number + note + timestamp

**Color swatches:** 6 preset colors (the version line color palette from Section 1.1). The first unused color is pre-selected. If all 6 are in use, the system cycles. User can click any swatch to choose.

**After creating:**
- The dialog closes
- The Version Line Selector in the top bar updates to show the new line as active
- The Version Track adds a new rail for this line
- The history panel switches to show this new (empty) line
- The new version line tab appears in the History Panel tabs
- A subtle animation draws the new branch line on the Version Track from its origin point

### 9.3 Switching Version Lines (Changing Active Branch)

Triggered from the Version Line Selector dropdown in the top bar.

**If there are no unsaved changes:**
- The switch happens with a smooth crossfade (220ms) on the timeline
- The timeline content visually swaps to the selected version line's latest state
- The Version Line Selector updates
- The History Panel switches to the new line's tab
- A toast: "Switched to ● Social Cut"

**If there ARE unsaved changes:**
An interruption dialog appears before switching:

```
┌─────────────────────────────────────────────────────────┐
│                                                         │
│   You have unsaved changes                      ✕       │
│                                                         │
│   Switching to "Social Cut" without saving will         │
│   discard your unsaved work on "Main."                  │
│                                                         │
│   [ Discard changes ]    [ Save first, then switch ]    │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

- "Discard changes": switches immediately, changes lost (this is the only destructive action here with no further confirmation because it's recoverable — the last version save is always intact)
- "Save first, then switch": opens the Save Version Dialog (Section 7.1), and after saving, automatically performs the switch

### 9.4 Version Line Switch — Loading State

On large projects (timeline > 2 hours of footage, or many effects), switching may take 1-3 seconds. During this time:

- The timeline area shows an overlay: a thin progress bar across the full width at the very top of the timeline editor, in the target version line's color
- The Version Line Selector shows a subtle spinner next to the name
- The timeline content is blurred (filter: blur(3px)) during the load
- The overlay and blur clear when loading is complete
- If loading takes > 5 seconds, a message appears: "Loading a large project — almost there..."

### 9.5 Manage Version Lines Panel

Accessible from "Manage version lines..." in the Version Line Selector dropdown.

Opens as a modal (not a sidebar).

```
┌────────────────────────────────────────────────────────────────┐
│  Manage version lines                                    ✕     │
│  ─────────────────────────────────────────────────────────     │
│                                                                │
│  ● Main                                                        │
│    5 versions  ·  Last edited 2 hours ago          [Rename]   │
│    ────────────────────────────────────────────────────────    │
│  ● Social Cut                                                  │
│    3 versions  ·  Last edited yesterday            [Rename]   │
│    [Set as main]                                              │
│    ────────────────────────────────────────────────────────    │
│  ● Director's Version                                          │
│    8 versions  ·  Last edited 3 days ago           [Rename]   │
│    ─ No activity in 7 days. Archive or delete?                │
│    [Archive]  [Delete]                                        │
│                                                                │
│  + Create new version line                                     │
│                                                                │
└────────────────────────────────────────────────────────────────┘
```

**For each version line:**
- Colored dot + name
- Version count + last edited timestamp
- [Rename] button → inline text edit of the name
- [Set as main] button → only shown on non-main lines; sets this as the "main" reference line (renames the color association, does not delete the old main)
- If the line has had no saves in 7+ days: a soft warning row appears with [Archive] and [Delete] options

**[Archive] action:**
- Archives the version line: it disappears from the main switcher dropdown but can be accessed via "Show archived lines"
- Does NOT delete any data
- Instant, no confirmation needed (reversible)

**[Delete] action:**
- Opens a confirmation:
  ```
  ┌───────────────────────────────────────────────────────────┐
  │  Delete "Director's Version"?                    ✕        │
  │                                                           │
  │  This will permanently delete all 8 saved versions        │
  │  on this line. This cannot be undone.                     │
  │                                                           │
  │  [ Cancel ]              [ Delete version line ]          │
  └───────────────────────────────────────────────────────────┘
  ```
- If the line has a milestone-tagged version: additional warning text: "This line contains 1 milestone ('Client Review'). It will also be deleted."
- The delete button in the confirmation is styled in accent-tertiary (#FF6B6B) to signal danger

### 9.6 Version Lines — What the User Sees When a Line Has No Saves Yet

If a version line was just created and hasn't been saved yet:

In the History Panel, the version list shows:
```
  ┌────────────────────────────────────────────┐
  │                                            │
  │   This version line is empty.              │
  │                                            │
  │   Start editing and save a version         │
  │   to build your history here.              │
  │                                            │
  │   [ Save First Version ]                  │
  │                                            │
  └────────────────────────────────────────────┘
```

---

## 10. PREVIEW MODE (Time Travel — Read Only)

Triggered when a user clicks "Preview this version" from any version node action.

### 10.1 Entering Preview Mode

**What happens:**
1. The timeline loads the state of the selected version
2. A prominent preview banner appears at the very top of the editor (above the top menu bar), 40px tall:

```
┌─────────────────────────────────────────────────────────────────┐
│  👁  Previewing  v8 — "Color grade adjustments" — Nov 1, 4:32PM  │
│         [ ← Back to current ]    [ Edit from here → ]           │
└─────────────────────────────────────────────────────────────────┘
```
- Background: #2C2033 (a dark muted purple distinct from normal surfaces)
- Eye icon on the left
- Version info: version number, note, timestamp
- "← Back to current" button: exits preview mode, restores the latest version
- "Edit from here →" button: creates a new version line starting from this preview state (opens New Version Line dialog)

3. All editing controls in the editor are disabled: tracks are locked, clips cannot be dragged, trim handles don't appear
4. The timeline gets a subtle overlay border: 2px inset border in the preview banner's color (#2C2033)
5. The cursor changes to a "view" cursor (eye icon) when hovering over the timeline

### 10.2 What IS Available in Preview Mode

- Full playback (play, pause, scrub)
- Zoom in/out on the timeline
- The version history panel (can browse other versions)
- The compare button (can compare this version with others)
- Export from this version (see Section 10.3)

### 10.3 Export from Preview Mode

A special "Export this version" button appears in the preview banner's right side:

```
[ ↓ Export this version ]
```

Clicking this opens the standard export dialog, pre-labeled: "Exporting: v8 — Nov 1, 4:32 PM" so the user knows exactly which version they're exporting.

The export queue entry also records which version number was exported.

### 10.4 If the User Tries to Edit in Preview Mode

If the user clicks on a clip, tries to drag, or presses any edit shortcut:

A gentle non-disruptive banner appears at the bottom of the timeline (like a toast, but persistent until dismissed):

```
  👁 You're previewing an older version — edits are paused.
  [ Edit from here (creates new version line) ]   [ Back to current ]    ✕
```

This appears only once per preview session (not on every failed edit attempt). Subsequent attempts are silently ignored.

### 10.5 Exiting Preview Mode

- Clicking "← Back to current" in the preview banner
- Clicking the "✕" in the bottom toast
- Pressing Escape
- Switching version lines

All of these restore the current HEAD state with a smooth crossfade.

---

## 11. GO BACK TO THIS VERSION (Hard Rollback)

This is the most dangerous action in the system. It destroys all versions after the selected one.

### 11.1 Triggering the Flow

From the version node context actions: "↙ Go back to this version"

### 11.2 Step 1 — First Warning Dialog

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   ⚠  Go back to version 8?                         ✕       │
│                                                             │
│   This will remove versions 9 through 13 on "Main."        │
│   You'll be editing from v8 ("Color grade adjustments")     │
│   as if versions 9–13 never existed.                        │
│                                                             │
│   Before you do this, you could:                            │
│   → Save a snapshot of current work first                   │
│   → Or create a version line from current, then go back     │
│                                                             │
│   [ Cancel ]   [ Preserve current, then go back ]   [ Go back ] │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

**"Preserve current, then go back"** (the recommended path):
- Creates a version line from the current HEAD automatically (prompts for a name)
- Then performs the rollback on main
- This way, no history is actually lost — it's just on a new version line

**"Go back"** (the destructive path):
- Proceeds to Step 2

### 11.3 Step 2 — Confirmation for Destructive Path

Only shown if the user clicks "Go back" in Step 1 (the destructive option):

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   Are you sure? This cannot be undone.              ✕       │
│                                                             │
│   Versions 9–13 on "Main" will be permanently deleted.      │
│                                                             │
│   ⚠ This includes 1 milestone: "Client Review v2"          │
│   (milestone warning only shown if applicable)              │
│                                                             │
│   [ Cancel ]                          [ Yes, go back ]      │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

The "Yes, go back" button:
- Is styled in accent-tertiary (#FF6B6B) — red/danger
- Has a 2-second delay before becoming clickable (a progress ring fills around it) — preventing accidental clicks. A label under the button reads: "Button becomes active in 2s..."
- After 2 seconds, the ring completes and the button is clickable

### 11.4 After Rollback

- Timeline loads the v8 state
- The version track shows only up to v8, the later nodes are gone
- The history panel reflects the new state
- Toast: "Rolled back to v8 — 'Color grade adjustments'"
- The current version indicator in the top bar updates to show v8

### 11.5 Special Rule — Block Rollback on Delivered Milestones

If the target version or any version between target and current has been tagged with a milestone that contains the word "Delivered" or "Final" (case-insensitive), the "Go back" option is replaced with a locked state:

```
  ↙ Go back to this version
    ⊘ Blocked — version 11 is tagged "Final Delivery"
```

Clicking the locked state shows a small tooltip: "You've marked a version as 'Final Delivery.' To go back past it, remove that milestone first." This is a safety net, not a hard lock — the user can always remove the milestone tag if they truly want to.

---

## 12. COMBINE (MERGE) FLOW

### 12.1 What "Combine" Means to the User

Never say "merge." The UI says: "Bring changes from one version line into another."

This is accessible from:
- The ••• menu in the Version Line Selector → "Combine a version line into this one..."
- The Version Tree View → "→ Combine into [target]" button
- The Version History Panel header → "⊕ Combine" button (shown when multiple version lines exist)

### 12.2 Step 1 — Choose What to Combine

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   Combine version lines                             ✕       │
│                                                             │
│   Bring changes from:                                       │
│   ┌───────────────────────────────────────────────────┐    │
│   │  ● Social Cut                               ▾     │    │
│   └───────────────────────────────────────────────────┘    │
│                                                             │
│   Into:                                                     │
│   ┌───────────────────────────────────────────────────┐    │
│   │  ● Main (current)                           ▾     │    │
│   └───────────────────────────────────────────────────┘    │
│                                                             │
│   [ Cancel ]                              [ Preview →  ]    │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

"Into" field defaults to the currently active version line.

### 12.3 Step 2 — Conflict Detection

After clicking "Preview →", the system analyzes the two version lines and checks for conflicts.

**Case A — No conflicts detected:**

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   ✓  Ready to combine                               ✕       │
│                                                             │
│   Changes from "Social Cut" that will be applied to "Main": │
│                                                             │
│   • Clip "Intro_v2.mp4" replaced with "Intro_v3.mp4"       │
│   • Music track volume increased from −6dB to −3dB         │
│   • Color grade removed from clip "Broll_04"               │
│                                                             │
│   No conflicts found.                                       │
│                                                             │
│   [ Cancel ]          [ Combine now ]                       │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

The change list is human-readable auto-generated descriptions.
"Combine now" is styled in accent-primary.

**Case B — Conflicts found:**

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   ⚠  Review conflicts before combining             ✕        │
│                                                             │
│   2 parts of the timeline were changed differently on both  │
│   version lines. You'll need to choose which version to use │
│   for each one.                                             │
│                                                             │
│   ✓  3 changes can be applied automatically                 │
│   ⚠  2 changes need your decision                          │
│                                                             │
│   [ Cancel ]                 [ Review conflicts →  ]         │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 12.4 Conflict Resolution UI

This is a full-panel experience, opening in a modal that takes up most of the screen.

**Layout:**
```
┌─────────────────────────────────────────────────────────────────┐
│  Resolve conflicts  ·  2 remaining                         ✕    │
│  ─────────────────────────────────────────────────────────────  │
│                                                                 │
│  Conflict 1 of 2                                                │
│  ─────────────────────────────────────────────────────────────  │
│                                                                 │
│  Clip "Interview_05" — this clip was changed differently on     │
│  both version lines.                                            │
│                                                                 │
│  ┌─────────────────────────────┐  ┌──────────────────────────┐ │
│  │  ● Main version             │  │  ● Social Cut version     │ │
│  │  Duration: 0:45             │  │  Duration: 0:32           │ │
│  │  Color: Original            │  │  Color: Graded (warm)     │ │
│  │  Trimmed: Start +0.5s       │  │  Trimmed: Start +2.1s     │ │
│  │                             │  │                           │ │
│  │  [▶ Preview this]           │  │  [▶ Preview this]         │ │
│  │                             │  │                           │ │
│  │  [ Use Main version ]       │  │  [ Use Social version ]   │ │
│  └─────────────────────────────┘  └──────────────────────────┘ │
│                                                                 │
│  Or: [ Skip this conflict — decide later ]                      │
│                                                                 │
│  ─────────────────────────────────────────────────────────────  │
│  Progress: ●●○  (1 resolved, 1 remaining)                      │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

**For each conflict:**
- A plain-language description of what the conflict is
- Two cards side by side: one for each version line's state
- Each card shows: key metadata about the clip/element in that state
- Each card has a "▶ Preview this" button — clicking it plays that version of the segment in the preview monitor
- Each card has a "Use [Line] version" button — clicking it selects that version and advances to the next conflict
- "Skip this conflict — decide later": marks it as unresolved and moves to the next one. After all conflicts are reviewed, skipped ones are listed and must be resolved before the combine can complete.

**After all conflicts are resolved:**

```
┌───────────────────────────────────────────────┐
│                                               │
│  ✓  All conflicts resolved                    │
│                                               │
│  Ready to combine "Social Cut" into "Main."   │
│                                               │
│  [ Go back ]            [ Combine now ]       │
│                                               │
└───────────────────────────────────────────────┘
```

### 12.5 After Combine Completes

- The combine creates a new version save on the target line automatically
- The Save Version Dialog appears pre-filled: "Merged in: Social Cut — [timestamp]" (user can edit the note)
- After saving: toast: "● Social Cut combined into ● Main — v14 created"
- The Version Track shows the new node on main's rail
- The tree view shows the merge connection line between the source line's last node and the new node on main

---

## 13. BRING A CHANGE OVER (CHERRY-PICK)

"Bring a change over" is what cherry-pick is called in the UI.

### 13.1 Accessing the Feature

From the version node context actions popup: "🔀 Bring a change from here..."

This selects a SPECIFIC version save (not an entire version line) and applies only its changes.

### 13.2 The Dialog

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   Bring changes from v8 into current                ✕       │
│                                                             │
│   Source: v8 — "Color grade adjustments" (Social Cut)       │
│   Destination: ● Main — v13 (current)                       │
│                                                             │
│   Changes in v8 that will be applied:                       │
│   ─────────────────────────────────────────────────────     │
│   ✓  Color grade on "Interview_03" (warm preset)            │
│   ✓  Volume on music track: −6dB → −3dB                     │
│   ⚠  "Broll_07" was trimmed — this clip does not exist      │
│      on Main. Skip or add it?    [ Skip ]  [ Add clip ]     │
│                                                             │
│   [ Cancel ]                      [ Apply these changes ]   │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

**For missing asset warnings (⚠):**
- Inline resolution per item, not a separate screen
- "Skip": that specific change is excluded from the apply
- "Add clip": opens the media browser to let the user locate/relink the missing clip

**"Apply these changes" button:** disabled until all ⚠ items are resolved (either skipped or handled).

**After applying:**
- A new version save is automatically triggered (or user is prompted to save)
- Toast: "Changes from v8 (Social Cut) applied to Main — save a version to keep them"
- The amber unsaved indicator appears on the Save button

---

## 14. COMPARE VIEW (DIFF)

### 14.1 Accessing Compare

From:
- The expanded version entry in the History Panel → "⇄ Compare" button
- The version node context popup → "⇄ Compare with current"
- Keyboard: Select two versions (Shift+Click in History Panel) → Compare button activates

### 14.2 Compare UI

The compare view opens as an overlay on the timeline. The timeline stays in place but gets a visual diff layer on top.

**Top bar changes:**

A compare bar replaces the preview banner:
```
┌────────────────────────────────────────────────────────────────────┐
│  ⇄ Comparing:  v8 "Color grade"  ↔  v13 "Final export" (current)  │
│  [← Previous change]  [Next change →]  [1 of 5 changes]  [✕ Close] │
└────────────────────────────────────────────────────────────────────┘
```

**Timeline diff overlay:**

On the timeline, clips and regions are highlighted:
- **Green overlay** (rgba(81,207,102,0.25)): elements that were ADDED between v8 and v13
- **Red overlay** (rgba(255,107,107,0.25)): elements that were REMOVED between v8 and v13
- **Yellow outline** (2px border, rgba(255,212,59,0.8)): elements that were MODIFIED (moved, trimmed, effect changed)

Each highlighted element has a small badge:
- Green: "Added in v13"
- Red: "Removed after v8"
- Yellow: shows the specific change, e.g., "Trimmed −2.3s"

### 14.3 Change Navigation

The "← Previous change" / "Next change →" buttons in the compare bar navigate between changed elements. When navigating:
- The timeline scrubs to the timecode of that change
- The changed element pulses briefly (scale up and back, 300ms)
- The counter "1 of 5 changes" updates

### 14.4 Summary Panel During Compare

A small floating panel (240px wide) appears in the bottom-right corner:

```
┌──────────────────────────────┐
│  5 differences found         │
│  ───────────────────────────  │
│  ✚ 1 clip added              │
│  ✖ 2 clips removed           │
│  ✎ 2 clips modified          │
│  ───────────────────────────  │
│  Audio: 1 track changed      │
│  Effects: no changes         │
└──────────────────────────────┘
```

### 14.5 Compare Between Version Lines

The compare tool can compare versions on different version lines. When the user selects one version from Main and one from Social Cut, the compare bar shows both version line color dots:

```
  ⇄ Comparing:  ● Main v8  ↔  ● Social Cut s4
```

---

## 15. UNDO THIS SAVE'S CHANGES (REVERT)

This is the "revert" feature — it undoes what a specific version save introduced, without destroying the history after it.

### 15.1 Accessing the Feature

From the version node context actions popup (usually only visible on non-current versions):
"↩ Undo this save's changes"

### 15.2 The Dialog

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   Undo v9's changes?                                ✕       │
│                                                             │
│   "Removed intro sequence"  ·  Nov 1 at 9:14 AM            │
│                                                             │
│   This will create a new version that reverses what v9      │
│   changed — without affecting anything that happened after. │
│                                                             │
│   Changes that will be reversed:                            │
│   • Intro sequence (5 clips) will be restored               │
│   • Transition at 0:05 will be restored                     │
│                                                             │
│   ⚠  This might cause 1 conflict with later changes.        │
│      You'll be able to review it before anything is saved.  │
│                                                             │
│   [ Cancel ]                  [ Undo these changes ]         │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

The conflict warning only shows if the revert is predicted to conflict with later saves. If no conflicts, the ⚠ row is omitted.

### 15.3 After Undo

- If no conflicts: a new version save is automatically triggered. The Save Version Dialog appears pre-filled: "Undid v9: 'Removed intro sequence'" — user can edit the note. After saving: toast: "Changes from v9 reversed — v14 created."
- If conflicts: the Conflict Resolution UI from Section 12.4 is shown before saving.

---

## 16. EXPORT FROM ANY VERSION

### 16.1 Accessing

From the version node context popup: available on all versions, not just the current one.
Button: "↓ Export this version"

Also accessible:
- In Preview Mode (see Section 10.3)
- From the ••• menu on any history panel entry

### 16.2 Export Dialog

Standard export dialog with one addition at the top:

```
  Exporting: v8 — "Color grade adjustments" — Nov 1, 4:32 PM
  (This is not your current version)
```

The "not your current version" note is shown in accent-warning color when the version being exported is not the current HEAD, so the user is always aware.

### 16.3 Export Queue Metadata

Each entry in the export queue (if the editor has one) shows:
- File name
- Status
- Version information: "v8 — 'Color grade adjustments'" in text-muted below the file name

---

## 17. AUTO-SAVE VERSIONS

### 17.1 If Auto-Save is Enabled

Auto-save versions are created automatically by the system (not by user action). They appear in the Version History Panel with a distinct visual treatment:

```
┌──────────────────────────────────────────┐
│  ○  v11               Nov 1, 3:00 PM    │  ← hollow dot
│     Auto-saved · 3:00 PM                │  ← italics, text-muted
│     2 clips  ·  1 audio                 │
└──────────────────────────────────────────┘
```

- The dot is hollow (ring style) instead of filled — visually differentiating auto-saves from manual saves
- The note always reads "Auto-saved · [time]" in italics
- They are slightly smaller in height (48px vs 72px)

### 17.2 Auto-Save Indicator in Timeline

When an auto-save is in progress, a small indicator appears in the bottom-left corner of the editor:

```
  ○ Auto-saving...
```
- Small spinner, 12px
- Text-muted color
- Disappears after 1.5s when complete (no toast needed for auto-saves)

### 17.3 Suppressing Auto-Save Clutter

By default, auto-saves are shown but visually de-emphasized (smaller, hollow dots, gray text). The user can toggle "Show auto-saves in history" in the Version History Settings (Section 5.7) to hide them entirely while still keeping them in storage.

---

## 18. STORAGE MANAGEMENT

### 18.1 Storage Indicator

Shown in Version History Settings (Section 5.7): "Storage used: 2.4 GB"

If storage exceeds 80% of a threshold:
- The storage line turns amber
- A nudge appears: "Your project is using a lot of space. Optimize?"

### 18.2 Optimize Project Storage Dialog

```
┌────────────────────────────────────────────────────────────┐
│  Optimize project storage                           ✕      │
│                                                            │
│  Current size: 4.1 GB                                      │
│  Estimated after optimization: 2.2 GB                      │
│                                                            │
│  Optimization will:                                        │
│  • Compress redundant data in version history              │
│  • Remove auto-saves older than 30 days                    │
│  • No versions, milestones, or notes will be deleted       │
│                                                            │
│  This runs in the background and may take a few minutes.   │
│                                                            │
│  [ Cancel ]                       [ Optimize ]            │
│                                                            │
└────────────────────────────────────────────────────────────┘
```

During optimization, a small persistent status bar at the bottom of the screen shows progress. The editor remains fully usable during optimization.

---

## 19. TOAST NOTIFICATIONS — COMPLETE REFERENCE

All toasts slide in from the bottom-right, 320px wide, auto-dismiss after 4s (except errors which persist until dismissed).

| Action | Toast message | Style |
|---|---|---|
| Save Version | "✓ Version 13 saved — Main" | Left border: version line color |
| Quick Save | "⚡ Quick save — v13" | Left border: version line color |
| Create version line | "● Social Cut created" | Left border: new line's color |
| Switch version line | "Switched to ● Social Cut" | Left border: new line's color |
| Rollback complete | "↩ Rolled back to v8" | Left border: warning amber |
| Combine complete | "● Social Cut combined → Main (v14)" | Left border: accent-primary |
| Cherry-pick applied | "Changes from v8 applied" | Left border: accent-primary |
| Mark milestone | "★ Milestone 'Client Review' saved" | Left border: accent-success |
| Auto-save | (no toast — inline indicator only) | — |
| Revert complete | "Changes from v9 reversed — v14 created" | Left border: accent-primary |
| Version line deleted | "● Director's Version deleted" | Left border: accent-tertiary |
| Error (general) | "Something went wrong. Try again." | Left border: accent-tertiary, persists |

---

## 20. KEYBOARD SHORTCUTS

All shortcuts should be discoverable via a "?" help overlay (standard pattern).

| Action | Shortcut |
|---|---|
| Save Version (with dialog) | Ctrl+S / Cmd+S |
| Quick Save (no dialog) | Ctrl+Alt+S / Cmd+Alt+S |
| Toggle Version History Panel | Ctrl+Shift+H / Cmd+Shift+H |
| Switch to next version line | Ctrl+] / Cmd+] |
| Switch to previous version line | Ctrl+[ / Cmd+[ |
| Compare current with previous | Ctrl+Shift+D / Cmd+Shift+D |
| Exit Preview Mode / Compare Mode | Escape |
| Open Version Line Selector | Ctrl+Shift+L / Cmd+Shift+L |

Shortcuts are shown next to their actions in all dropdown menus (right-aligned, text-muted).

---

## 21. ONBOARDING — FIRST-TIME USER EXPERIENCE

When a user opens a project and the version history panel is opened for the first time (detected via a local preference flag), a single non-intrusive tooltip appears on the Save Version button:

```
  ↑ Save Version
  ┌───────────────────────────────────────────┐
  │  New: Version History                     │
  │  Every save creates a restore point.      │
  │  Your work is always safe to experiment.  │
  │  [ Got it ]                              │
  └───────────────────────────────────────────┘
```

- Arrow pointing at the Save Version button
- Appears once, never again after dismissal
- "Got it" dismisses it

No forced tutorial. No walkthrough. No blockers. The UI should be self-explanatory enough that the above single tooltip is all the onboarding needed.

---

## 22. EDGE CASE HANDLING — COMPLETE REFERENCE

| Scenario | What the UI shows |
|---|---|
| User switches version line with unsaved changes | Interruption dialog: save first or discard |
| User tries to edit in Preview Mode | Bottom toast with options, edit is silently blocked |
| User tries to delete a version line with unmerged changes | Warning dialog listing what will be lost |
| User tries to hard-rollback past a "delivered" milestone | Lock state on the option, tooltip explaining how to unlock |
| Cherry-pick references a missing clip | Inline ⚠ in the cherry-pick dialog with Skip or Add options |
| Merge creates conflicts | Step-by-step conflict resolution UI, no auto-resolution |
| Merge into a version line behind its branch point | Warning: "You're combining into an older state. Consider reviewing the history first." |
| Version line with no saves yet | Empty state with "Save First Version" prompt |
| Large project branch switch taking > 5s | Progress bar, blurred timeline, "almost there" message |
| Project storage > 80% threshold | Amber warning in history settings, optimize prompt |
| Auto-save fails | Silent retry × 3, then persistent error toast |
| Version note longer than 200 chars | Character counter turns red, "Save Version" button disabled |
| Duplicate version line name | Inline error under the name field in the dialog |
| User clicks "Optimize" while on slow disk | Progress shown, operation can be cancelled |
| Export from a non-current version | Yellow note in export dialog: "Not your current version" |
| Revert creates conflicts with later saves | Conflict resolution UI shown before save completes |
| All 6 version line colors in use | Cycles back to color 1 (teal), user can still change it |
| User tries to cherry-pick from the currently active version line | Not offered in the UI — the option is hidden for nodes on the current line |

---

## 23. TERMINOLOGY MAP (UI COPY GUIDE)

Use only the left column in the interface. Never use the right column.

| Say this | Never say this |
|---|---|
| Save Version | Commit |
| Version History | Commit history / Log |
| Version line | Branch |
| Create a version line | Branch off |
| Combine | Merge |
| Go back to this version | Reset / Hard reset |
| Undo this save's changes | Revert |
| Bring a change over | Cherry-pick |
| Compare | Diff |
| Current | HEAD |
| Version 13 | HEAD~2 |
| Milestone | Tag |
| Preview this version | Checkout |

---

*End of specification. This document covers all single-user version control UI for Project Octavius. Multi-user collaboration is out of scope and documented separately.*
