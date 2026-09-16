# cycle-22 — N0–N13 COMPLETE FIDELITY AUDIT

Status: **AUDIT COMPLETE — NOTHING FIXED. N14/N15 NOT STARTED.**

This cycle adds no implementation. It establishes the trustworthy baseline that
cycle-23 must fix against.

Authority:
- frozen behavioural source: `D:\Octavius_Studio_Native\video-editor`
- native app: `D:\Octavius_Studio_Native\video-editor-native`
- native runtime (reused, frozen): `D:\Octavius_Studio_Native\native-export-runtime`
- converter: `D:\Octavius_Studio_Native\typescript-to-rust`

## 1. Deliverables

| Artefact | Purpose |
|---|---|
| `docs/native/N0_N13_FIDELITY_AUDIT.json` | machine-readable, 267 findings × 15 fields + measured counts + node verdicts + silent-failure list + corrections to delegated claims |
| `docs/native/N0_N13_FIDELITY_AUDIT.md` | human-readable report: verdict table, totals, top findings, screenshot classification, unverified list, fix order |
| `docs/native/CHECKPOINTS/cycle-22-n0-n13-fidelity-audit.md` | this file |
| `tools/audit/` | raw evidence + re-runnable tools |

Re-runnable evidence tools (read-only, no implementation touched):

```bash
python tools/audit/diff_commands.py           # TS reducer cases vs Rust EditorCommand variants
python tools/audit/compare_effect_registry.py # TS VIDEO_EFFECTS vs effects_registry.rs, field by field
python tools/audit/aggregate_audit.py         # rebuild docs/native/N0_N13_FIDELITY_AUDIT.json
```

## 2. Method

For every node, four paths were traced independently:

```
TypeScript source -> native Rust -> native UI/controller -> evaluator/runtime -> observable result
```

Math was re-derived rather than trusted: time/frame conversion, snapping,
collision, trim, ripple, transition overlap/progress/easing, keyframe
interpolation and presets, mask flattening, audio gain, export frame timing.
Registry counts were extracted from the TS source and diffed against the
generated Rust registries field-by-field (id, kind, name, category, control
keys, labels, defaults, min/max/step, order) — count equality was never accepted
as proof. Tests were read and judged for what they actually prove, not for
whether they are green.

## 3. Verdict

```
N0  -> VERIFIED_EQUIVALENT
N1  -> FUNCTIONAL_DISCREPANCY
N2  -> VERIFIED_WITH_INTENTIONAL_DIVERGENCE
N3  -> FUNCTIONAL_DISCREPANCY
N4  -> FUNCTIONAL_DISCREPANCY
N5  -> FUNCTIONAL_DISCREPANCY
N6  -> FUNCTIONAL_DISCREPANCY
N7  -> FUNCTIONAL_DISCREPANCY
N8  -> FUNCTIONAL_DISCREPANCY
N9  -> FUNCTIONAL_DISCREPANCY
N10 -> FUNCTIONAL_DISCREPANCY
N11 -> FUNCTIONAL_DISCREPANCY
N12 -> FUNCTIONAL_DISCREPANCY
N13 -> BLOCKED
```

Totals: 267 audited · 143 equivalent · 23 intentional · 84 functional
discrepancy · 9 visual discrepancy · 7 unverified · 1 blocked.
By severity: **3 BLOCKER · 32 HIGH · 46 MEDIUM · 60 LOW · 126 INFO**.
78 zero-silent-failure records.

## 4. Measured counts (from source, not prose)

| Quantity | Value |
|---|---|
| TS reducer `case` statements | 85 |
| Rust `EditorCommand` variants | 83 (missing exactly `SET_PLAYER_REF`, `SET_SCENE_MOVEABLE_REF`) |
| TS exported command factories | 113 (`extract-command-inventory.cjs` reports 98 — it only counts statically scannable emissions) |
| TS effect entries / Rust effect entries | 46 / 46, order identical, **0** field diffs |
| TS transition entries | 67 = 52 enabled + 15 disabled (Rust identical) |
| CPU-implemented transition kinds | 32 |
| **Enabled transitions degrading to cross-dissolve** | **24 of 52** |
| TS UI primitives / native | 37 / 22 |
| TS media extension hints / native | 45 / 16 |
| Native Slint callbacks declared | 58 |

## 5. Blocking findings

**BLOCKER — keyframe timestamp domain (N11, surfaced from N5).**
`ui/main.slint:651` passes the raw timeline playhead into `keyframe-add`;
`keyframe_ops.rs:51-101` stores it verbatim. TS uses
`getClipLocalTimeMs = max(0, timelineTime - clip.display.from)`
(`engine/clip-time.ts:39-44`). Every user-created keyframe on a clip that does
not start at 0 lands in the wrong domain and fires late or never. This also
falsifies the `SET_PLAYER_REF -> RESOLVED_BY_NATIVE_ARCHITECTURE` claim for the
`getTimelineTimeMs` consumer. `tests/keyframe_panel.rs` bypasses the Slint call
site, which is why the suite stays green.

**HIGH — 24 of 52 enabled transitions do not render (N7).** `ner-gpu` is not a
dependency of any native crate; the CPU renderer implements 32 kinds and
everything else falls through to `_ => cross-dissolve`
(`renderer/src/lib.rs:2907`) with a log line only.

**HIGH — transition easing math (N7).** `apply_easing` uses CSS cubic-bezier
where TS uses exact polynomials, and `ease-in-out-cubic` + `spring` are silent
linear passthroughs. At `raw=0.25` TS `ease-in-out-cubic` = 0.0625 vs native
0.25.

**HIGH — Source and Project panels are label-only stubs (N1).**
`ui/main.slint:520,530` contain one `Text` each, commented as if they were the
ported N5/N12 panels. No media import entry point exists anywhere in the app.

**HIGH — export fails in a clean environment (N13).**
`cargo test -p octavius-desktop --test export_panel` fails with
`ffmpeg not found for muxing`. ffmpeg is not on the Windows PATH the process
inherits, is not bundled, and `OCTAVIUS_FFMPEG` is never set.

**HIGH — persistence format is an invention (N12).** Native writes
`{schemaVersion, project}`; TS writes the bare project to `acs_project_v1`.
Mutually unreadable, which contradicts the "TS-identical project JSON" goal. The
module docstring cites `engine/persistence/*` and `loader.ts`, neither of which
exists in the frozen repo.

**HIGH — cold-open defaults (N3).** `create_empty_project` seeds landscape
1920×1080, zero tracks, zoom 1.0; TS seeds portrait 1080×1920, paired V1+A1,
zoom 0.1, transparent background, full guides object.

**HIGH — the suite is not green.** Two failing targets, not one:
`render.rs:114` (known) and `export_panel.rs:119` (previously undisclosed).

## 6. Verified equivalent (abridged)

Effect registry (46/46, zero diffs) · transition registry (67, 52/15) ·
keyframe interpolation and preset easing (coefficient-exact) · magnetic snap
engine (constants, thresholds, nearest search, hysteresis, quadratic pull,
collision tie-break) · `SEGMENTS_PER_CURVE = 32` · preview/export parity by
construction (single `render_monitor_with_providers` authority) · audio effect
routing into the real `AudioMixer` rack · N8 registries (991/187/124/30/12/61,
order-identical) · history divergence documented at `history.rs:3-9`.

## 7. Corrections issued to earlier/delegated findings

1. "Lane group order inverted vs TS `GROUP_ORDER`" — **wrong**. `GROUP_ORDER`
   drives `selectOrderedTracks`, not the lane stack. The visible order comes from
   `getTrackGroups` (`timeline.tsx:151-171`), which native matches. Only the
   per-group `reverse()` for non-audio groups is missing → MEDIUM.
2. "Default zoom 10× off" — confirmed, re-homed N4 → N3.
3. "Bare-key shortcuts missing / 13 dead callbacks" — confirmed, re-homed N4 →
   N14 (not started).
4. "`getTimelineTimeMs` clip-local conversion missing" — confirmed, re-homed
   N5 → N11 and promoted to BLOCKER.

## 8. Explicitly unverified

N5 playback clock quantisation and end-stop value, `resolved_controls` vs TS
`resolveParameters`; N6 effect pixel fidelity where the TS CSS path is itself an
approximation, keyframed effect-param property keys, per-effect spatial masks;
N7 `reverse` (state-only) and direction semantics for degraded kinds; N8
`flip`/`flipEntry` degradation acceptance and per-word caption timing; N9
`showMask` default conflict inside the frozen source. Several findings cannot be
visually confirmed from the supplied static screenshots and need new captures
(two-track lane order, keyframe-on-offset-clip, frame-by-frame transition).

## 9. Gate

**N0–N13 baseline: FAILED.** The migration is not yet source-faithful: every node
except N0/N2 contains at least one proven behavioural divergence, three of them
user-visible or ship-blocking.

Next cycle must fix, in this order:
1. keyframe timestamp domain (BLOCKER)
2. ffmpeg resolution/bundling, then re-run export in a clean shell
3. cold-open defaults
4. Source + Project panels
5. transition easing polynomials + `ease-in-out-cubic`/`spring`
6. decide and document the 24 degraded transitions
7. persistence envelope → bare-project JSON; remove fabricated citations
8. `CLEAR_ALL` marker field; intra-group lane reverse; audio volume units; media
   extension table + magic bytes

Then re-run this audit to establish the new baseline. Do not start N14/N15 before
step 2 and step 3 are closed.
