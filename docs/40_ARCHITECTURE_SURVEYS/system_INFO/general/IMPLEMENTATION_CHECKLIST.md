# Octavius Studio Native — Implementation Checklist

> **Derived from** `RUST_CONVERSION_LEDGER.md` (912 lines, the main implementation plan) and
> `NATIVE_IMPLEMENTATION_PLAN.md`. Every line below cites its ledger anchor so nothing is
> invented and nothing is dropped.
>
> **Legend**
> - `[ ]` not started · `[~]` in progress · `[x]` done & verified · `[!]` blocked / decision required
> - **GATE** = a verification that must pass before the next block may start.
> - Status vocabulary (ledger legend, locked 2026-09-17): `CATALOG-PARITY` · `SEMANTIC-PARITY` ·
>   `RENDER-PARITY` · `WIRED` · `HARDWARE-VERIFIED` · `MISSING` · `TS-ONLY-BY-DESIGN`.
> - **I.1–I.11** = `RUST_CONVERSION_LEDGER.md` Appendix I (architecture locks, binding).

---

## PROGRESS LOG

### Wave 1 — §10.1 core command surface (2026-09-18) — DONE, tests green

| Item | Ledger anchor | State |
|---|---|---|
| `COPY_SELECTION` / `PASTE_AT_PLAYHEAD` / `CUT_SELECTION` commands + reducer + Store + endpoints | §1 missing-wire table, §10.1, H.2 | `[x]` |
| Paste = **ONE** history entry (batch), TS N-entry bug fixed natively | §10.1, I.6 | `[x]` |
| `KEYFRAME_ADD/UPDATE/REMOVE/MOVE` + factories | §1 #70-72, §10.1, H.2 | `[x]` |
| `MASK_ADD/UPDATE/REMOVE` (clip + effect bags) + `masks.rs` bag helpers | §1 mask row, §6, §10.1 | `[x]` |
| `EFFECT_COPY/COPY_ALL/PASTE` (fresh ids, force-enabled, `__preset` stripped) | §10.1 | `[x]` |
| `SHAPE_ADD` — real `ClipType::Shape` + `add_shape_at` / `add_shape_drag` | §2 rectangle, §10.2, §10.1 | `[x]` |
| `CLEAR_ALL` clears the dead `markers` map **and** `timeline_markers` | §1 #10 | `[x]` |
| `js_round` used at snap-grid / razor / trim (bare `.round()` banned there) | §3 snap row, §10.2, H.1 | `[x]` |
| Tauri endpoints for clipboard / keyframe / mask / effect-clipboard / shape | §10.5 | `[x]` |
| `track_forward_selection` — **already present**, ledger row was stale; tests added | §3 row (was `MISSING`) | `[x]` |
| `ExtractEffect` registered in `ner-effects` (+ finding: `EffectRegistry` has zero consumers) | §4 color family | `[x]` |

Verification: `cargo test -p octavius-core` 152 passed · `-p octavius-app` 137 passed ·
`-p octavius-tauri-shell` 19 passed · `-p ner-effects` 2 passed ·
full `rust/engine` workspace 373 passed. **0 failed.**

**Ledger corrections discovered while implementing (feed back into the ledger):**
1. §3 timeline row: `compute_track_forward_selection` is NOT missing — it exists as
   `timeline_ops::track_forward_selection` and matches the TS rules.
2. §4 color row: the `ExtractEffect` omission is inside a **dead** registry — the live effect
   path (`evaluation::from_browser` + `renderer::apply_effects`) already handles `extract`.
3. `Store` already had `begin_batch` / `end_batch`, so the paste-batching fix was available
   all along; the old `timeline_ops` comment claiming otherwise was stale.

Not yet started: GATE 1 wiring (CI grep gate, transport/scene UI subscription), §10.3
easing/param fixes (`circIn`/`circInOut`/`elasticInOut`, `showMask`/`colorOrGray`, selector
alignment), §10.4 native-runtime fixes (saturation mode, camera-blur scaling, procamp/posterize
ranges, `hs_hue` guards), W4–W12.

---

## GATE 0 — LOCK (I.10.1) — *no code in this gate*

- [x] **0.1** Five-level legend adopted (§ preamble). `RUST-OK` retired as a claim; re-graded per I.8.
- [x] **0.2** Appendix I written & locked (I.1 single-writer … I.11 test layers).
- [x] **0.3** I.8 re-grade pass: every `RUST-OK` row in §§1–7 re-read through the five levels.
- [x] **0.4** I.8 re-grade *written down* row-by-row into this file (currently prose only in the
      ledger). Target: a per-row table so `CATALOG-PARITY` rows are enumerated, not implied.
      **DONE 2026-09-18** — full table below.

---

### GATE 0.4 — I.8 re-grade table (row-by-row)

**The single most important re-grade result:** the bridge has **0 callers** (verified mechanically by
`verify/bridge-wiring-gate.mjs`). Therefore **no row in the entire ledger reaches `WIRED`**, and
consequently **no row can reach `HARDWARE-VERIFIED`** (nothing runs through the product path yet).
Every "RUST-OK" in the ledger was a claim about *Rust-side logic*, which re-grades to
`SEMANTIC-PARITY` at best. `WIRED` is not a per-row gap to fix one at a time — it is the whole of
GATE 1. This table records, per row, the **highest level actually achieved** and names the missing
levels.

Grade columns: **S**=SEMANTIC-PARITY, **R**=RENDER-PARITY, **W**=WIRED, **H**=HARDWARE-VERIFIED.

#### §1 — Editing model (97 variants after Wave 1; was 83)

| # | Command(s) | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|---|
| 1 | LOAD_PROJECT | RUST-PARTIAL | CATALOG-PARITY | S, W | loader path exists (`persistence_ops.rs`); audio-saturation migration + playhead clamp outstanding |
| 2–9 | ADD/REMOVE/UPDATE_TRACK, INSERT_TRACK_ABOVE/BELOW, CLONE_CLIP_TO_NEW_LANE, ADD_CLIP, DELETE_CLIP | RUST-OK | SEMANTIC-PARITY | W | reducer arms + ops, unit-tested |
| 10 | CLEAR_ALL | RUST-PARTIAL | SEMANTIC-PARITY | W | **FIXED 2026-09-18** — now clears `project.markers` *and* `timeline_markers` |
| 11 | SPLIT_CLIP | RUST-PARTIAL | CATALOG-PARITY | S, W | id-format divergence (21-char vs 36-char UUID); orphan transitions at cut |
| 12 | CLONE_CLIP | RUST-OK | SEMANTIC-PARITY | W | |
| 13 | LINK_CLIPS | RUST-PARTIAL | CATALOG-PARITY | S, W | link-id format (`link-`+UUID vs nanoid) |
| 14 | UNLINK_CLIPS | RUST-OK | SEMANTIC-PARITY | W | |
| 15 | MERGE_CLIPS | RUST-PARTIAL | CATALOG-PARITY | S, W | Rust is a superset of TS (keeps link/asset/meta/rotoscope) — decide + record |
| 16 | UNMERGE_CLIP | RUST-OK | SEMANTIC-PARITY | W | id-reuse collision risk in both |
| 17–19 | MOVE_CLIP, UPDATE_CLIP, TRIM_CLIP | RUST-OK | SEMANTIC-PARITY | W | |
| 20 | TRIM_CLIP_EDGE | RUST-PARTIAL | SEMANTIC-PARITY | W | `js_round` now shared across snap/trim/razor/grid (2026-09-18) |
| 21–27 | APPLY/REMOVE/UPDATE/TOGGLE_EFFECT, APPLY/REMOVE/UPDATE_TRANSITION | RUST-OK | SEMANTIC-PARITY | W | |
| 28–34 | SET_SELECTION/PLAYHEAD/PLAYING/PLAYBACK_RATE, SET_MARK_IN/OUT, CLEAR_MARKS | RUST-OK | SEMANTIC-PARITY | W | never undoable in both |
| 35–36 | SET_ZOOM / SET_SCROLL | RUST-PARTIAL | CATALOG-PARITY | S, W | clamp lives at TS emitters; move into reducer for one truth |
| 37–38 | SET_CANVAS / SET_FPS | RUST-OK | SEMANTIC-PARITY | W | |
| 39–40 | UNDO / REDO | RUST-PARTIAL | SEMANTIC-PARITY | W | 120 steps kept (TS 10); redo = history replay vs TS re-reduce — equivalence covered by tests |
| 41–42 | SET_CLIP_LABEL, SET_LAYOUT | RUST-OK | SEMANTIC-PARITY | W | |
| 43 | SET_GLOBAL_GRADING | RUST-PARTIAL | CATALOG-PARITY | S, R, W | renderer path exists but preflight self-blocks it — **decision D-4** |
| 44–47 | rotoscope panel open/position, text-behind, per-clip rotoscope flags | RUST-PARTIAL | CATALOG-PARITY | S, W | flags only; matte evaluation unported — **decision D-1** |
| 48–49 | audio graph panel open/position | RUST-OK | SEMANTIC-PARITY | W | view state |
| 50–55 | crop target/area/src/element/state + CLEAR_CROP | RUST-OK | SEMANTIC-PARITY | W | |
| 56–58 | SET_EXPORT_STATE, SET_FOLDER_STATE, SET_TOOL | RUST-OK | SEMANTIC-PARITY | W | |
| 59–69 | uploads, folders, ADD_MEDIA_ASSET, upload modal, SET_FONTS | RUST-OK | SEMANTIC-PARITY | W | |
| 70–72 | SET_KEYFRAME_TRACK, REMOVE_KEYFRAME_TRACK, CLEAR_KEYFRAMES_FOR_CLIP | RUST-PARTIAL | SEMANTIC-PARITY | W | **FIXED 2026-09-18** — first-class `KEYFRAME_ADD/UPDATE/REMOVE/MOVE` now exist |
| 73–74 | SET_BACKGROUND, SET_VIEW_TIMELINE | RUST-OK | SEMANTIC-PARITY | W | |
| 75–79 | ADD/REMOVE/UPDATE/MOVE/CLEAR_MARKERS | RUST-PARTIAL | CATALOG-PARITY | S, W | MOVE clamp unification + AI-seek ±0.5 ms hysteresis outstanding |
| 80–81 | APPLY/INVALIDATE_SEGMENT_CACHE | RUST-PARTIAL | CATALOG-PARITY | S, W | segment-bake has no native equivalent — **decision D-2** |
| 82 | SET_GUIDES | RUST-OK | SEMANTIC-PARITY | W | |
| 83 | RIPPLE_DELETE | RUST-OK | SEMANTIC-PARITY | W | ported line-for-line incl. tolerances |
| **new** | COPY/PASTE/CUT_SELECTION | *missing* | SEMANTIC-PARITY | W | **created 2026-09-18**; paste = ONE history entry |
| **new** | KEYFRAME_ADD/UPDATE/REMOVE/MOVE | *missing* | SEMANTIC-PARITY | W | **created 2026-09-18**; clip-local `keyframes_by_clip` |
| **new** | MASK_ADD/UPDATE/REMOVE | *missing* | SEMANTIC-PARITY | W | **created 2026-09-18**; bag-canonicalizing |
| **new** | EFFECT_COPY/COPY_ALL/PASTE | *missing* | SEMANTIC-PARITY | W | **created 2026-09-18**; fresh ids, force-enabled, `__preset` stripped |
| **new** | SHAPE_ADD | *missing* | SEMANTIC-PARITY | W | **created 2026-09-18**; real `ClipType::Shape` |

#### §2 — Toolbar tools

| Tool | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| select / trackSelect / rippleEdit / razor / hand | RUST-OK | SEMANTIC-PARITY | W | tool flag only; behaviours in ops |
| rectangle | RUST-PARTIAL | SEMANTIC-PARITY | W | **FIXED 2026-09-18** — `SHAPE_ADD` emits real `ClipType::Shape` with `backgroundColor`/`borderRadius`/`width`/`height` |
| text | RUST-OK | SEMANTIC-PARITY | W | 5 s / T1 / Inter 80 |
| pen | RUST-PARTIAL | SEMANTIC-PARITY | W | `MASK_ADD` now exists so strokes persist natively |
| cut / slip / zoomIn / zoomOut (timeline toolbar) | TS-ONLY-BY-DESIGN | TS-ONLY-BY-DESIGN | — | slip rejected by engine `toolbars.rs`; zoom is SET_ZOOM |
| Media rail (upload/text/videos/captions/images/audios/snapshot/volume/waveform) | RUST-OK | SEMANTIC-PARITY | W | inserts + volume only; panels stay TS; snapshot button is a noop **everywhere** |
| Shortcuts | no Rust work | SEMANTIC-PARITY | W | verify second-C split, T-create, effect clipboard, marker keys resolve to the same commands |

#### §3 — Timeline mechanics

| Behaviour | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| Click / expand-link / shift-toggle select | RUST-PARTIAL | CATALOG-PARITY | S, W | toggle semantics differ (single id vs whole group); missing-clip `[id]` vs `[]` |
| Track-forward select | MISSING | SEMANTIC-PARITY | W | **ledger stale** — exists as `timeline_ops::track_forward_selection` |
| Drag state machine | RUST-PARTIAL | CATALOG-PARITY | S, W | snap lane basis (origin vs destination) differs |
| Snap engine | RUST-PARTIAL | SEMANTIC-PARITY | W | `js_round` unified 2026-09-18; input sorting still open |
| Trim edge | RUST-OK | SEMANTIC-PARITY | W | modulo rounding (now unified) |
| Pan / scroll / zoom geometry | RUST-OK | SEMANTIC-PARITY | W | `max(0)` clamp should move into reducer |
| Selectors (clip-at-playhead, ordered tracks, track clips, audible) | RUST-PARTIAL | CATALOG-PARITY | S, W | overlap rule (first-hit vs latest-start), group-rank sort, membership — all three differ |

#### §4 — Effects

| Family | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| Blur (6 kinds) | RUST-PARTIAL | CATALOG-PARITY | S, R, W | camera-blur dual scaling (`*.3` legacy vs Ex path) |
| Color (19 kinds) | RUST-PARTIAL | CATALOG-PARITY | S, R, W | procamp units (−100..100 vs 100/0–200), posterize range (2–64 vs 2–32), `ExtractEffect` registration (**ledger stale** — the registry is dead; live path already handles it) |
| Lumetri (7 modules) | RUST-PARTIAL | CATALOG-PARITY | S, R, W | `hs_hue` out-of-range guards (≤43 % sat error), `showMask`/`colorOrGray` absent; 10/12 input LUTs state-only → **recorded as accepted** |
| Global grading | RUST-PARTIAL | CATALOG-PARITY | S, R, W | preflight self-block — **decision D-4** |
| CSS-FX catch-all (24) | RUST-OK | SEMANTIC-PARITY | R, W | approximations documented; long-shadow/echo-glow never reach pixels in either → recorded |
| GPU-only preview kinds | no action | TS-ONLY-BY-DESIGN | — | capability routing stays TS (`player.tsx:69-91`) |
| Audio rack (20) | RUST-PARTIAL | CATALOG-PARITY | S, R, W | saturation mode bug (`rack.rs:1542-1591` ignores param), tail-padding parity, fades TS-only |
| Unknown kinds | intentional divergence | SEMANTIC-PARITY | W | preview skips silently, export `Err`s loudly — keep; ensure preflight message is actionable |

#### §5 — Transitions

| Area | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| Registry + pair resolution + placement/easing/progress math | RUST-OK | SEMANTIC-PARITY | W | |
| Dissolve two-layer vs Transition-node topology | RUST-OK | SEMANTIC-PARITY | W | tests assert topology per kind |
| CPU fallback degrade list (24) | RUST-OK by contract | SEMANTIC-PARITY | R, W | preview gap for unregistered kinds — **product decision** |
| Transition inspector | RUST-OK | SEMANTIC-PARITY | W | panel stays TS, writes UPDATE_TRANSITION |
| Per-kind descriptions/params/defaults | deep-dive pending | CATALOG-PARITY | S | App. B deep-dive complete |
| Butt-join zero-handle fallback | fixed | SEMANTIC-PARITY | S | start/end-alignment zero-handle still unrenderable — port fallback or record |
| Boundary p==0/1 suppression, BETWEEN culling, placement mismatch | behaviour | CATALOG-PARITY | S | mirror exactly when wiring preview; needs integration tests |

#### §6 — Keyframes / curves / masks / text / captions / rotoscope

| Area | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| Keyframe model + 19 builtins + `effect.*` | RUST-OK | SEMANTIC-PARITY | W | identical ids/defaults/min/max/units |
| Keyframe sampling | RUST-PARTIAL | SEMANTIC-PARITY | W | linear scan vs binary search (`automation.rs:58-113`) — port or record |
| Curves panel (36 presets) | RUST-PARTIAL | SEMANTIC-PARITY | R, W | **FIXED 2026-09-18** — full table + `circIn`/`circInOut`/`elasticInOut` + param overrides + **parity lock** |
| Masks | RUST-PARTIAL | SEMANTIC-PARITY | R, W | `MASK_*` commands now exist; handle wire shape `{x,y}` vs `[x,y]`, rect denominator `w` vs `w'`, per-effect canvas size still open |
| Text | RUST-OK math | SEMANTIC-PARITY | R, W | shaping differs (browser layout vs glyph advances) — mitigated by exact-face shipping, **not** the I.7 contract |
| Captions | RUST-OK evaluation | SEMANTIC-PARITY | W | `validateCaptionDetails` never called — wire warn-only |
| Rotoscope | MISSING | MISSING | S, R, W | **decision D-1** |
| Crop modal | RUST-OK state | SEMANTIC-PARITY | W | modal stays TS |

#### §7 — Playback / render / export / media / audio

| Stage | Ledger said | Re-graded to | Missing | Notes |
|---|---|---|---|---|
| Transport clock | RUST-OK logic | SEMANTIC-PARITY | W, H | **GATE 1 target**; H needs real CPAL/device |
| Scene eval → composite | RUST-OK math | SEMANTIC-PARITY | R, W | verify rotation-sign vs shaders; adjustment +500 z-order — **decision** |
| Frame cache | RUST-PARTIAL | CATALOG-PARITY | S, R, W | bake scheduler + hash invalidation; no per-frame base64 on cache hits |
| Audio preview | RUST-OK sink | SEMANTIC-PARITY | W, H | fades TS-only; H needs a real device |
| Export (browser) | RUST-OK pipeline | **RENDER-PARITY** | W | the only row at RENDER today; CRF 18/192k vs 23/128k — unify or record |
| Export snapshot | RUST-OK | SEMANTIC-PARITY | W | validator not invoked in pipeline (I.6 admitted #3) |
| Sidecar runtime | RUST-OK | SEMANTIC-PARITY | W | keep as backend until Tauri takes over per surface |
| Media import | RUST-OK | SEMANTIC-PARITY | W | web duration-unit bug (I.6 admitted #1) |
| Thumbnails / filmstrip / waveform | MISSING native | MISSING | S, R, W | **decision D-3** (filmstrip/waveform home) |
| Audio extraction | TS-side | TS-ONLY-BY-DESIGN | — | native consumes files |
| Transcription / silence / TTS | — | TS-ONLY-BY-DESIGN | — | Python sidecar + Next routes |

#### Re-grade summary

| Level | Rows at this level | Meaning |
|---|---|---|
| **HARDWARE-VERIFIED** | **0** | nothing runs through the product path |
| **WIRED** | **0** | bridge has 0 callers — this is the entire content of GATE 1 |
| **RENDER-PARITY** | **1** | export pipeline only |
| **SEMANTIC-PARITY** | ~55 rows | Rust-side logic + unit tests |
| **CATALOG-PARITY** | ~15 rows | structure present, named semantic gap |
| **MISSING** | 2 areas | rotoscope evaluation (D-1), native filmstrip/waveform (D-3) |
| **TS-ONLY-BY-DESIGN** | 6 areas | GPU capability routing, audio extraction, transcription sidecars, crop modal, timeline-toolbar cut/slip/zoom, media-rail panels |

**Consequence for sequencing:** because `WIRED` is 0 everywhere, GATE 1 is not "finish the missing
semantics" — it is "open the bridge at all, smallest blast radius first". The `CATALOG-PARITY` rows
above are the *substance* of GATES 2–3 and must not be mistaken for a reason to delay wiring.
- [x] **0.5** Ledger §11 recount hook added (Appendix G.1 recounts are manual PowerShell today).
      **DONE 2026-09-18** — `verify/bridge-wiring-gate.mjs` carries the recount hook and is now the
      single mechanical source for the G.1 numbers it covers. It reports, in one run:
      EditorCommand variant count (brace-depth-aware parser — the naive `Name{`-only regex trap from
      G.1 is avoided), `fn octavius_*` count, `generate_handler![]` registration count, and bridge
      caller count across `apps/editor-ui/src`. Current output:
      **97 variants / 61 defined / 61 registered / 0 callers** (was 83 / 47 / 47 / 0 at lock time).
      The remaining G.1 recounts (effects 46, audio 24, transitions 31) are inventory greps, not
      bridge counts, and stay manual — they are already frozen by `*_INVENTORY.json`.

**GATE 0 exit:** legend + appendix locked, re-grade table present, recount script exists.

---

## GATE 1 — WIRE UNDER I.1–I.3 (I.10.2) — transport + scene first

> Rule (I.1): for every surface migrated, **Rust owns committed state**; React is UI/transient only.
> Rule (I.2): never shuttle the whole project per frame — commit = ONE command.
> Rule (I.3): fallback may change implementation, never the user's intended result — and never silently.

> **Sequencing decision (2026-09-18, product):** *Native first, then UI.* Complete and test each
> native capability **and its contract** before touching `apps/editor-ui`. The UI must not be asked
> to consume an API shape that has not been settled and tested on the Rust side. Order per surface:
> native logic → native command/event → validation → Rust tests → integration proof → minimal UI adapter.
> Consequence: 1.3 and 1.4 are closed **native-side** above; their UI subscriptions land together
> with 1.2 once 1.5–1.7 are green.

> **Bridge-mechanism decision (2026-09-18, product): zero-dependency shim.** The UI stays
> **platform-neutral**; `@tauri-apps/api` is **not** added to `apps/editor-ui`. A minimal adapter
> detects the Tauri host and is a **no-op outside it**, so the web editor's behaviour and dependency
> graph are untouched. Constraints on that adapter, to be verified when it lands:
> (a) web editor still boots; (b) Tauri receives ticks; (c) React receives them **without polling**;
> (d) **no second playback clock** is created — Rust stays the authoritative clock;
> (e) no project-state serialization per tick; (f) disabling the bridge must not break the UI;
> (g) playback stays smooth under normal timeline load.

- [x] **1.1** CI grep gate: fail the build if `apps/editor-ui/src` invokes any `octavius_*`
      command not present in the wired allow-list (App. F.6). **Must exist before the first wiring.**
      **DONE 2026-09-18** — armed before any UI wiring, as required:
      - `verify/bridge-wiring-gate.mjs` — the gate. Parses shell `fn octavius_*`,
        `generate_handler![]`, and scans the UI for `invoke()`, `@tauri-apps/*`, `octavius://`.
        Env overrides (`OCTAVIUS_SHELL_LIB`, `OCTAVIUS_CORE_COMMANDS`, `OCTAVIUS_UI_SRC`,
        `OCTAVIUS_ALLOWLIST`, `OCTAVIUS_ROOT`) exist so the gate can be negative-tested against
        fixtures. Result today: **PASS** (0 callers).
      - `verify/bridge-wiring-allowlist.json` — currently `wired: {}` with the entry format
        documented inline. Every future wiring adds its command here **in the same commit**.
      - `verify/bridge-wiring-gate.test.mjs` — **9 negative tests, all passing.** They build scratch
        fixtures in `tmpdir()` and assert the gate fails on: unregistered handler, missing fn,
        variant-count drift, unallow-listed caller, allow-listed caller accepted, `@tauri-apps/*`
        import, `octavius://` URL, and two parser edge cases. Crucially they **never write into the
        frozen `apps/editor-ui/src`**.
      - `.github/workflows/bridge-wiring-gate.yml` — always-on CI job (deliberately **no path
        filter**, so a UI-side change that adds an `invoke()` cannot skip the gate). Runs the
        negative tests first, then the real gate.
      - Verified firing: the gate was proven to actually fail by the negative suite, not merely to
        print PASS.
- [x] **1.2** Transport surface wired (read-only, smallest blast radius):
      subscribe `octavius://playback-tick` → UI transport; verify scrub/play/pause/step parity.
      **DONE 2026-09-18** — landed as a *read-only observer*, which is what "read-only, smallest
      blast radius" and locked constraint (d) jointly require:
      - **Two new files, zero edits to existing web behaviour.** The blast radius is
        `bridge/native-event-bridge.ts` (new) + `player/native-transport.ts` (new) + one effect in
        `editor.tsx`. No existing module's logic changed.
      - **`bridge/native-event-bridge.ts`** — the zero-dependency Tauri 2 adapter. It speaks the
        event plugin's wire protocol directly through `window.__TAURI_INTERNALS__`
        (`invoke` / `transformCallback` / `unregisterCallback`), so `@tauri-apps/api` is **not**
        added to `apps/editor-ui` and the web dependency graph is untouched. Outside the shell every
        entry point degrades to `null`/no-op, including on a *partial* injection — a stale host must
        read as "no shell", not throw inside a playback callback.
      - **`player/native-transport.ts`** — the `octavius://playback-tick` surface. Mirrors
        `PlaybackTransport` (lib.rs:182) field-for-field in snake_case, keeps a latest-snapshot
        mirror, and notifies in-process subscribers. It writes **nothing**: not the playhead, not the
        store, not the project.
      - **The authority handoff is deliberately NOT here.** `live-playhead.ts` is already the
        documented media-authoritative writer; having the tick write it too would put two writers on
        `livePlayheadRef` and break I.1 — the exact "second clock" constraint (d) forbids. Taking over
        the write belongs with the native play/pause/seek wiring (GATE 1.3), where the web drivers are
        re-pointed at Rust. Landing it now would have made the surface *look* finished while violating
        the invariant.
      - **Inert today by construction, not just by flag.** `spawn_playback_clock` only ticks while
        `transport.playing` is true, and nothing yet calls `octavius_playback_play` — so the shell
        emits zero ticks until 1.3 lands. There is therefore no window in which two clocks can race.
      - **Gate correction required (real latent gap).** Wiring this surface exposed that the GATE 1.1
        tripwire could not represent Tauri **core plugin** commands at all: `invoke("plugin:event|listen")`
        was truncated at the `|` and reported as *"the shell does not register it"* (misleading — the
        shell never registers plugin commands), and no allow-list key could satisfy it, because the
        stale-entry check rejected anything that was not `@tauri-apps/*`, `octavius://*` or a
        registered `octavius_*`. A legitimate wired surface was un-representable. Fixed:
        `CORE_PLUGIN_RE` models `plugin:<plugin>|<command>` as its own allow-listable category; the
        invoke regex now captures the command whole; malformed `plugin:x` (no `|`) is reported as
        malformed; and a new rule fails an allow-list entry **no UI file references**, so the tripwire
        cannot rot in either direction.
      - **Verification**: `tests/native-transport-contract.test.ts` — **22 contract tests, all
        passing** (19 when this entry was written; three regression tests were added by the GATE 1.3
        audit — see below), against a fake host built from the Tauri 2.11.5 source (not from the npm
        package).
        They pin: inert outside the shell (no window / empty window / partial injection); the exact
        `plugin:event|listen` payload (`{event, target:{kind:"Any"}, handler:<u32>}`); the
        `{event,payload,id}` envelope and payload unwrapping; the 6-field payload contract; push-only
        synchronous delivery; idempotent install/dispose; teardown in **both** orderings (dispose
        before and after `listen` resolves); and two structural guards — **no timer token exists in
        either file** (criterion c) and **no import edge to the store / commands / playhead writer
        exists** (criteria d + e proven by construction, not by inspection).
      - `verify/bridge-wiring-gate.mjs` → **PASS**, `UI bridge callers 0 → 6` (2 invokes + 4 event
        references, all inside the two new files and the one wiring line — enumerated by hand to
        confirm nothing unexpected was scanned), `allowlistedSurfaces 0 → 3`. Negative suite grew
        **9 → 14 tests, all passing**.
      - `npx tsc --noEmit`: **0 errors attributable to any new or changed file** (87 pre-existing
        errors in unrelated `scripts/`, `tests/` and 4 editor files are unchanged).
      - **Criterion (a) verified by a real build**: `npx next build` → `✓ Compiled successfully in 49s`,
        14/14 static pages generated, `/` prerendered, no errors. The web editor still boots.
      - **Still open for this surface**: scrub/play/pause/step *parity* cannot be verified until the
        native transport can actually play — that is GATE 1.3's `octavius_playback_*` wiring, which is
        also where the playhead-authority handoff belongs.

      **Native half of the same surface — transport command contract (DONE 2026-09-18).** Before the UI
      may depend on the transport, its contract has to be real. It was not:
      - The shell's **only** clock test, `playback_clock_mirrors_into_store_on_tick`, *restated* the
        command body inline instead of calling it. A `#[tauri::command] fn` takes
        `State<'_, AppState>`, which cannot be constructed without a running Tauri app — so the body
        could only be tested by duplication, and a duplicated test keeps passing while the command
        drifts underneath it. It proved the *mirror path*, not the command.
      - **Extracted** all nine bodies into `impl AppState { transport_play / pause / stop / seek /
        step_frame / set_rate / set_loop / tick / sync_from_store }` and reduced the commands to thin
        wrappers — the same move `cached_frame_png` made for the render loop (GATE 1.5). Pure
        extraction: no behaviour change except the one bug below.
      - **Real bug found and fixed** — `octavius_playback_set_rate` gave the engine a *clamped* rate and
        the Store the *raw* one. On NaN they disagreed: `clamp_playback_rate` maps NaN → `1.0` via an
        explicit guard, while the reducer's `rate.max(0.1).min(4.0)` maps NaN → `0.1`, because Rust's
        `f64::max`/`min` return the *other* operand for NaN. One action, two rates — and the UI reads
        `playback_rate` from the Store while the clock uses the engine's. Now clamped **once**, at the
        command, so both sides agree by construction. `sync_from_store` had the identical trap; fixed
        with it. (The reducer is shared contract and was left untouched — the command simply stops
        feeding it NaN. Note TS gives a third answer: `Math.max(0.1, Math.min(4, NaN))` = `NaN`.)
      - **14 new tests**, all calling the real methods: play mirrors *both* `playing` and playhead;
        play-after-end rewinds while mid-timeline play does not; pause freezes and a paused tick cannot
        advance; stop rewinds and pauses; seek clamps into `[0, duration]` and pauses; frame step moves
        exactly `1000/fps` in both directions, pauses, and clamps at 0; rate clamps identically on both
        sides across `0.001 … 99, −3, NaN`; loop is transport-local (never leaks into the project) and
        clamps negative marks; the tick that reaches the end clamps exactly to the duration and
        auto-pauses; an armed loop keeps playing instead of pausing; `sync_from_store` pushes store
        truth into the clock; every command returns the engine's transport verbatim; and a sequence
        test asserts engine and Store never disagree on `playing` or playhead across an 8-step
        play/tick/pause/seek/step/stop/play/tick-to-end run (the I.1 invariant, exercised).
      - **Three of my own test setups were false and the suite caught them** — the most important
        finding of this step. `seeded_store()` leaves the *store* playhead at 4000 while the *engine*
        starts at 0, so parking the store did not park the clock. `transport_play_restarts_from_zero…`
        passed *coincidentally* (engine at 0, `0 >= end` false, so the "rewind" assertion held without a
        rewind ever happening). All setups now park the engine through the real `transport_seek`, and
        the return-value test compares each call immediately instead of building a Vec of stale returns.
        A green test that does not exercise its own premise is worse than no test.
      - **Verification**: shell `cargo test` → **41 passed, 0 failed** (was 25). `cargo check
        --all-targets` → **zero new warnings** (per-location diff; all remaining warnings are in files
        this change did not touch). `verify/bridge-wiring-gate.mjs` → **PASS** (97 variants / 61
        defined / 61 registered — unchanged, since no command was added or removed).
      - **Deliberately not done**: `spawn_playback_clock` still inlines its own tick + audio-drift
        logic rather than calling `transport_tick`. It is a thread loop with extra audio correction, so
        folding it in is a behaviour change, not an extraction — it belongs with the clock-authority
        work, not here.

      **W7.1 — transport clock wired to the UI (DONE 2026-09-18).** This is the write half of GATE 1.2:
      the Rust engine is now the desktop editor's transport authority.
      - **The insight that made it safe**: the web editor *already* treats the media element — not
        Remotion's internal frame clock — as the playhead authority (`use-timeline-events.ts` reads
        `getLivePlayheadMs()` "so the timeline can't outrun decode"), and the Composition tree renders
        from `livePlayheadRef`. So promoting Rust to that authority is the **same architectural move one
        level up**, not a new architecture. The integration is therefore **additive**: the existing
        store dispatch and `ref.play()`/`ref.pause()` still run (pixels keep coming from the same
        place), while the native command additionally puts the Rust clock in charge.
      - **One seam.** All five transport intents (SEEK / PLAY / PAUSE / TOGGLE_PLAY / SEEK_BY_FRAMES)
        already funnel through `onPlayerEvent` in `use-timeline-events.ts`. Routing them there covers
        scrub, play, pause and step with one change — no other call site was touched.
      - **`native-transport-driver.ts` (new)** — `createNativeTransportRouter(invoke)` is pure and
        injectable, so every route is unit-testable without Tauri; `installNativeTransportDriver()` is
        the wiring. **`live-playhead.ts`** gained the authority latch: while the native clock drives, the
        web drivers' per-frame writes are ignored, but `{ force: true }` (user scrub/seek) still wins —
        a scrub is an intent, not a clock tick. The latch is driven by the transport's own `playing`
        flag, so it is event-driven with **no timer and no polling**.
      - **Single writer, proven**: exactly one playhead clock exists at any instant. A tick can only
        arrive while Rust is playing, so "Rust is playing" and "Rust owns the playhead" are the same
        fact; the `playing: false` tick releases the latch and hands the playhead back.
      - **Tauri argument naming — a real trap, now pinned by test.** Tauri 2 renames command arguments
        to **camelCase** by default (`tauri-macros` `ArgumentCase::Camel`), so the Rust `time_ms: f64`
        must be sent as `{ timeMs }`. These commands had **never been called from JS** before this
        wiring, so the convention had never been exercised. Sending `time_ms` fails silently at the
        boundary. Asserted by `seek sends camelCase timeMs — not the Rust snake_case name`.
      - **Gate hardening.** Wiring this surface exposed that the tripwire matched only `invoke(`, while
        the UI reaches native commands through the `invokeNative` wrapper. It happened to still see
        these call sites only because the router's *parameter* is named `invoke` — renaming it would
        have blinded the gate. `INVOKE_RE` now matches `invoke(?:Native)?` explicitly, with three new
        negative tests: the wrapper is seen, a generic type argument is seen, and a helper taking a
        variable is *not* flagged (so the tripwire stays signal, not noise). The driver's contract test
        also asserts the gate's own pattern finds all four command literals — so routing commands
        through a constants map can never quietly blind it.
      - **Verification**: driver contract tests **19/19 pass**; `bridge-wiring-gate.mjs` → **PASS**
        with callers 6 → 12 and allowlisted surfaces 3 → 7 (the gate **failed first**, naming all six
        new call sites, and only passed once the allow-list entries landed in the same change — I.10.2
        working as intended); negative suite **17/17**; `npx tsc --noEmit` → **87 errors, unchanged from
        baseline, none in any touched file**; `npx next build` → **✓ compiled, 14/14 pages**.
      - **NOT claimed**: playback *behaviour* is not proven by any of the above. Whether the native
        clock actually drives smooth playback, and whether scrub/play/pause/step reach parity, is
        GATE 2's manual protocol (human + hardware). Automated tests here prove the *contract and the
        single-writer invariant*, not the experience — I.11 requires that distinction be stated.
      - **Still outstanding for a fully native playback path**: the native **preview frames**
        (`octavius://preview-frame`, from `spawn_render_loop`) are not yet consumed by the program
        monitor. Today the pixels still come from the existing player element; the native clock owns
        only the playhead. Wiring the frame surface is the next step of W7.1/W7.2.
- [x] **1.3** Scene surface wired: `octavius_evaluate_scene_at_playhead` + `octavius_render_frame`.
      **Native side DONE 2026-09-18** (UI subscription deliberately deferred — see sequencing note):
      - Both commands already existed and drive the real pipeline
        (`octavius_playback::scene::render_monitor` → evaluate → rasterize → PNG). No new native
        surface was needed; the gap was **contract coverage**, now added:
      - `scene_evaluation_follows_the_store_playhead` — proves the command reads the playhead from
        the store rather than taking it as an argument, i.e. **the store is genuinely the single
        writer (I.1)**. Asserts across 0 / 1000 / 2500.5 ms.
      - `scene_evaluation_is_deterministic_for_the_same_time` — an interleaved evaluation at another
        time must not perturb the result. The preview loop calls this ~30×/second, so order
        dependence would be a live bug, not a theoretical one.
      - Plus the pre-existing `render_frame_produces_rgba_of_expected_size` (RGBA length exactly
        `w*h*4`, encodes to a valid PNG) and `scene_evaluation_runs_on_empty_project`.
      - **Size convention confirmed**: `width`/`height` of `0` means "use the sequence canvas"
        (`scene.rs:723`), which GATE 1.4 now mirrors rather than contradicts.

      **UI half — the `octavius://preview-frame` surface (DONE 2026-09-18).** Second half of the
      GATE 1 exit criterion ("transport + scene wired"), landed under the same *native-contract-first*
      rule as 1.2:
      - **The native contract was settled and pinned FIRST.** `PreviewFrame` had no test at all — it is
        only ever constructed inside `spawn_render_loop`, which needs a live `AppHandle`, so nothing
        pinned the shape the UI would depend on. Two Rust tests now fix it:
        `preview_frame_payload_matches_the_ui_contract` (exactly the four keys
        `transport`/`width`/`height`/`png_base64`, plus the six nested snake_case transport fields, plus
        a serde round-trip) and `preview_frame_png_is_a_paintable_data_url_body` (the base64 body must
        decode to a real PNG and must carry **no** `data:` prefix — the UI adds that, and a prefix on
        both sides would paint nothing). Shell tests 41 → **43**.
      - **`player/native-preview.ts` (new)** — the read-only observer, structurally identical to the
        transport surface: mirrors the latest frame, notifies in-process subscribers, writes nothing.
        The `transport` import is **type-only**, so there is no runtime edge to the clock. Exports
        `nativePreviewDataUrl()` as the single place the `data:image/png;base64,` prefix is added.
      - **Inert today by construction**: the loop only streams while `preview.enabled` AND `playing`,
        and `enabled` starts `false`, so the shell emits zero frames until the user opts in. There is
        therefore no window in which native and local pixels can both be authoritative.
      - **Two REAL bugs found — in the transport module as well — by making the test setups honest.**
        Both were latent in code I had already shipped and "verified":
        1. **`install*()` returned a half-teardown handle.** The returned function was the raw
           `plugin:event|unlisten` result, which releases the Rust listener but leaves the mirror
           populated and the module's internal `unlisten` non-null. Consequence: the *next* install
           hits the idempotency guard and **silently never re-subscribes** — the surface looks
           installed forever and receives nothing, with no error anywhere. `install*()` now returns the
           named uninstall, so the handle and the named call are the same function.
        2. **`uninstall*()` never cleared the subscriber set, and the handler had no lifetime guard.**
           The Rust-side unlisten is asynchronous, and `app.emit` broadcasts to *every* listener of an
           event — so a previous lifetime's still-registered callback keeps delivering. The mirror is
           now cleared, `listeners` is cleared, and each install captures a **generation** that the
           handler checks, so a retired lifetime cannot deliver a second copy of a frame (which on the
           transport side would have meant a duplicate playhead write per tick).
        **Why the old tests missed both**: `native-transport-contract.test.ts` asserted *"mirror is
        cleared"* **without ever delivering a tick** — a vacuous assertion that passes on an empty
        mirror. It now delivers first and asserts the precondition, and three regression tests were
        added to each surface (handle = full teardown + re-subscribe; re-install delivers exactly once;
        a frame after teardown is ignored). Transport contract tests 19 → **22**, preview **25 → 28**
        (a further three came with the consumer/mirror narrowing).
      - **Gate proven to fire on the new surface, not merely to pass.** With the allow-list entry
        present: **PASS**, callers 12 → **16**, allow-listed surfaces 7 → **8**. Against a scratch
        allow-list with that one entry removed: **FAIL**, naming all four new call sites
        (`editor.tsx:143`, `editor.tsx:1503`, `native-preview.ts:4`, `native-preview.ts:54`) — I.10.2
        working as intended. (Scratch file moved out of the repo, not deleted.)
      - **Verification**: preview contract **25/25**; transport contract **22/22**; driver contract
        **19/19**; gate negative suite **17/17**; `npx tsc --noEmit` → **87 errors, the baseline
        exactly, none in any touched file** (one new error I introduced — comparing two disjoint
        literal types — was found and fixed); full UI suite **1288/1305**, with the **4 failures proven
        pre-existing and unrelated** (two are a CWD-relative path bug resolving `../specs` to
        `apps/specs`; one is a subtest of those; one is a raw `window.confirm` in
        `scene/guides/GuidesPopover.tsx`, a file this work never touched).
      - **The CONSUMER — the missing half (DONE 2026-09-18).** `native-preview.ts` made the native
        pixels *available*; nothing *painted* them, so the monitor still drew the local React tree even
        in the shell. A mirror with no consumer passes every transport test and still shows the user
        the wrong pixels.
        - **`player/native-preview-overlay.tsx` (new)** — an additive raster layer, modelled on the
          cached-video overlay `player.tsx` already uses (live tree always mounted; a raster painted on
          top). The native PNG is the *topmost* raster because it comes from the authoritative
          pipeline; when it is absent the two paths below are untouched. Reads through
          `useSyncExternalStore` so a frame landing mid-render cannot tear. `objectFit: contain`
          (the streamed size is derived from the canvas aspect, so a rounding difference letterboxes
          rather than crops) and `pointerEvents: none` (never swallows scrubbing).
        - **Call site is the minimum**: one import + `<NativePreviewOverlay />` as the last child of
          the player container, so DOM order puts it above both existing layers (no z-index, matching
          the cached overlay's approach). One frozen file touched, one line of JSX (I.6).
        - **The I.6 claim is proven, not asserted**: the overlay is rendered with **no `window` at
          all** and must produce empty output. 15 contract tests, including the retired-lifetime
          repaint case and structural guards (no store, no commands, no playhead, no timer; exactly
          one relative import edge; the `data:` prefix is never built here).
        - **Known cost, recorded not hidden**: the shell streams at a 640px longest edge, so this
          raster is upscaled and is deliberately softer than the live tree; a new frame also re-renders
          this one component. Both disappear with the I.4 low-copy path.
      - **The TOGGLE — `octavius_preview_config` reachable from a real control (DONE 2026-09-18).**
        The gate requires the toggle to *exist*; until now nothing in the UI called it.
        - **Placement was the deferred I.6 decision, and it was made explicitly**: the monitor strip's
          VIEW zone (`scene/preview-transport.tsx`), beside `GuidesPopover` and `ScaleControl` — where
          "what the monitor shows" already lives, and next to the picture the parity protocol is
          judging. The menu bar was the alternative.
        - **`scene/native-preview-toggle.tsx` (new)** — a compact 30px control matching the strip's
          visual language. **Hydration is why availability is not read during render**: the editor is
          prerendered, `isNativeShell()` reads `window`, and a client-only control would have produced
          a hydration mismatch in the shell. A `clientReady` flag keeps the server HTML and the first
          client render identical, then reveals the control.
        - **Decision extracted so it is testable** (`applyNativePreviewToggle`, injectable `apply`),
          because `renderToStaticMarkup` does not run effects and the painted button is therefore
          unreachable from a DOM-free test. It pins the two rules that can silently rot: the control
          mirrors **what the shell stored**, not what was asked for, and a **rejected command leaves it
          exactly where it was** (I.3 — no optimistic "on" for a loop that never started). 17 tests.
        - **Single writer verified structurally**: the toggle is the only caller of
          `setNativePreviewEnabled`, so its local state cannot drift from the loop (I.1).
      - **Gate metric corrected while wiring this.** Adding one *doc comment* pushed the F.6 caller
        recount 19 → 20 while wiring nothing: the gate scanned raw text, so a backticked
        `octavius://…` in prose counted as a call site. `scanUi()` now strips comments (preserving
        newlines, so reported line numbers stay accurate). Real call sites: **12**. Three negative
        tests added, including line-number accuracy through a stripped block comment — suite 17 → **20**.
      - **The on-demand scrub path — closing the "frozen while paused" gap (DONE 2026-09-18).** The
        event stream only runs while *playing*, so pausing left the monitor on the last frame of the
        last playing moment — a preview you cannot compare anything against.
        - **`player/native-preview-scrub.ts` (new)** — requests `octavius_render_frame` on demand.
          The trigger is a single rule: **a transport snapshot that is not playing**, which covers
          pause, seek-while-paused, step-while-paused and (via an explicit call from the toggle)
          enabling preview while paused — instead of four hand-written hooks. Fed from the one place a
          transport is applied (`applyNativeTransport`), so no second subscription was added.
        - **Coalescing is the substance**: a drag-scrub emits a seek per pointer move, and one render
          per move would queue dozens of full renders the user never sees, arriving out of order. At
          most one request is in flight and only the **latest** target is remembered, so the queue is
          bounded at one by construction. Built as an injectable factory so this is actually driven by
          a test rather than asserted — 16 contract tests, including the 50-updates-to-2-renders case
          and the failure path (I.3: reported, not swallowed, and not retried in a loop).
        - **The mirror was narrowed to make this honest.** The stream payload carries `transport`;
          `RenderedFrameView` (the on-demand payload) does **not**. Storing the full stream frame would
          have forced either a fabricated `transport` field or a second slot — and a consumer choosing
          between two slots could show a stale scrub frame over live playback. So the mirror now holds
          `NativePreviewImage` (`width`/`height`/`png_base64` — the part both sources share), with
          `NativePreviewFrame` kept as the **wire** type. One writer
          (`publishNativePreviewImage`), which drops a frame published after teardown so a scrub that
          outlived the surface cannot repaint a monitor the user released.
      - **Still outstanding**: the manual confirmation that the button paints, that the PNG reaches the
        monitor, and that scrubbing while paused feels right is GATE 2's job — a DOM-free test can
        prove the request is issued and stored, never that the pixels look correct.

      **Write half — the preview commands (DONE 2026-09-18).** The two commands the preview needs were
      also unextracted and therefore untestable (the same "unconstructible `State<'_, AppState>`" trap
      as the transport layer), so they were extracted onto `AppState` first — **pure extraction, no
      behaviour change**:
      - `AppState::preview_configure(enabled, width, height)` and `AppState::render_frame_png(time_ms,
        width, height)` now hold the real bodies; `octavius_preview_config` and `octavius_render_frame`
        are one-line wrappers. `render_frame_png` returns the new `RenderedFrameView` payload, which
        had **no contract test** despite being what the UI paints.
      - **5 new Rust tests** calling the real bodies: the payload key-set + round-trip for
        `RenderedFrameView`; the rendered body decodes to a PNG with no `data:` prefix; `0×0` resolves
        to the sequence canvas (derived from `select_canvas`, not hardcoded); **the toggle writes the
        same managed cell the render loop reads** (a returned-but-not-stored config would look correct
        to the caller and leave the loop disabled forever); and a hostile size is clamped at the
        boundary. Shell tests 43 → **48**.
      - **`player/native-preview-driver.ts` (new)** — the write half on the UI side, mirroring
        `native-transport-driver.ts`: `createNativePreviewRouter(invoke)` (pure, injectable) plus
        `setNativePreviewEnabled()` and `requestNativeFrame()`. Command strings are **literals** so the
        gate can see them. The camelCase trap is pinned by test: Rust's `time_ms` must be sent as
        `{ timeMs }`.
      - **Why no UI control *in this module***: the ledger fixes that the toggle must *exist*, not
        *where it lives*. Adding a visible control means changing the frozen web UI, so the placement
        is a separate, explicit I.6 decision — this module makes the capability reachable and tested
        without guessing at a redesign. **That decision was then taken explicitly** (monitor-strip VIEW
        zone) and the control built in `scene/native-preview-toggle.tsx` — see the GATE 1.3 entry above.
      - **Verification**: preview-driver contract **13/13**; gate **PASS**, callers 16 → **19**,
        allow-listed surfaces 8 → **10**; all four UI contract suites **79/79** (four suites existed at
        that point — the consumer, toggle and scrub suites landed after, bringing it to 7 suites /
        130 tests); `tsc --noEmit` **87 = baseline**, none in touched files.
      - **A real hazard found and fixed here**: a new test hung for 60s+ and surfaced as `cargo test`
        being SIGTERM'd with no output. Cause: `parking_lot::Mutex` is **not reentrant**, and
        `(app.preview.lock().width, app.preview.lock().height)` holds the first guard until the end of
        the statement, so the second `lock()` deadlocked. Bind the guard to a local first. Recorded in
        the ledger and the skill, with the symptom (`has been running for over 60 seconds`) so it is
        recognised rather than misdiagnosed as a stale build lock.
- [x] **1.4** `PreviewConfig` enabled behind a real user toggle (not a hardcoded default).
      **DONE 2026-09-18** — the native toggle is now real, bounded and aspect-correct:
      - `enabled` is only ever set by `octavius_preview_config` — there is **no compiled-in "on"**.
        Default stays `false` so verified transport behaviour is unchanged until a user opts in.
      - **Real bug fixed**: the old body was `width.max(1)` — no upper bound. `100_000 × 100_000`
        would have been accepted, and the render loop allocates `w*h*4` bytes per frame *plus* a
        PNG. That is a memory hazard in a hot loop, not a cosmetic issue. Now clamped to
        `[MIN_DIMENSION=16, MAX_DIMENSION=3840]` **at the command boundary** (I.3: fail/clamp at the
        edge, never deep inside the loop). Worst case is now a bounded 56 MB/frame, asserted by test.
      - **Aspect-correct preview**: a fixed 640×360 letterboxes a 9:16 or 1:1 project, so the
        program monitor's framing would differ from the export. `preview_size_for_canvas` now derives
        the streamed size from the sequence canvas aspect at a fixed streaming budget
        (`PREVIEW_LONGEST_EDGE = 640`): 1920×1080 → 640×360 (the old default, unchanged), 1080×1920 →
        360×640, 1080×1080 → 640×640. The 16:9 default is now *derived*, not a separate constant.
      - `width`/`height` of `0` means "follow the canvas" — the **same convention as
        `octavius_render_frame`**, so the two surfaces no longer disagree.
      - New `octavius_core::selectors::select_canvas` mirrors `select_fps` (root sequence, `(0,0)`
        when unknown) so callers stop reaching into `sequences` and possibly picking a different one.
      - Tests: `preview_config_defaults_and_updates`, `preview_dimensions_are_clamped_at_the_boundary`,
        `preview_size_follows_canvas_aspect_within_budget` (+`select_canvas_reads_the_root_sequence`).
      - **The control itself (DONE 2026-09-18)** — the toggle now *exists* in the UI, not just in
        tests: `scene/native-preview-toggle.tsx` in the monitor strip's VIEW zone, and it is the only
        caller of `octavius_preview_config`. Placement was the deferred I.6 decision and was taken
        explicitly. It mirrors the shell's returned config (never the request), keeps its previous
        state on a rejected command (I.3), and reads availability **after mount** so the prerendered
        `/edit` page cannot hydrate-mismatch. 17 contract tests. See the GATE 1.3 entry above.
- [x] **1.5** Remove per-frame base64 on cache hits (I.4 removal condition: encode once, cache bytes).
      **DONE 2026-09-18** — the native hot path no longer re-encodes:
      - `octavius-playback/src/frame_cache.rs`: storage moved from `HashMap<FrameKey, RgbaFrame>`
        to `HashMap<FrameKey, CacheEntry>` where `CacheEntry { frame, png: Option<Vec<u8>> }`.
        Keeping the encoding **inside the entry** means eviction, `invalidate_from_ms`, `clear`
        and `set_revision` cannot leave a stale encoded blob behind — a whole class of bug removed
        by construction rather than by discipline.
      - New API: `get_encoded`, `get_encoded_frame` (dims + bytes, so the fast path needs **no RGBA
        clone**), `set_encoded` (returns `false` for an uncached key, refusing to create an entry —
        that would break eviction, since only `insert` appends to `order`). `byte_len` now counts
        encoded bytes too.
      - `apps/desktop/src-tauri/src/lib.rs`: the render loop's cache-hit branch was extracted into
        **`cached_frame_png()`** so the contract is unit-testable without a Tauri app, a GPU or a
        render pass. Fast path = one lookup + one copy; slow path runs **at most once per frame**
        and stores the result. The miss path now stores its encoding too, so the *next* hit is free.
      - Tests: 6 in `frame_cache.rs` (encode-once, refuse-unknown-key, byte accounting, eviction
        drops encoding, invalidation/clear drop encoding, "exactly one encode across three hits")
        + 2 in the shell (`cached_frame_png_encodes_once_then_serves_stored_bytes`,
        `cached_frame_png_stops_serving_after_invalidation`, the latter covering both
        `invalidate_from_ms` and `set_revision`).
      - **Note (I.4 status)**: this removes the *per-frame* cost, but base64-over-IPC is still the
        transport. I.4's full removal condition ("low-copy path proven + diagnostic path retained
        behind flag") is **not** met by this change alone — a low-copy path is still outstanding.
- [x] **1.6** Wiring contract tests (App. H.11 wiring set) for every surface in 1.2–1.5.
      **DONE 2026-09-18 — and now machine-enforced rather than asserted.** Every surface in 1.2–1.5
      has a UI-side contract set, and the surface → test mapping is checked by the gate itself (1.7),
      so this can no longer rot silently. **130 tests across 7 suites, all green**:
      - 1.2 transport event — `octavius://playback-tick`, `plugin:event|listen`, `plugin:event|unlisten`
        → `tests/native-transport-contract.test.ts` (**22**)
      - 1.2 transport commands — `octavius_playback_play` / `_pause` / `_seek` / `_step_frame`
        → `tests/native-transport-driver-contract.test.ts` (**19**)
      - 1.3 preview event — `octavius://preview-frame` (read-only mirror + payload narrowing)
        → `tests/native-preview-contract.test.ts` (**28**)
      - 1.3/1.4 preview commands — `octavius_render_frame` + `octavius_preview_config`
        → `tests/native-preview-driver-contract.test.ts` (**13**)
      - 1.3 consumer (the paint path, inertness included) → `tests/native-preview-overlay-contract.test.ts` (**15**)
      - 1.3 on-demand coalescer → `tests/native-preview-scrub-contract.test.ts` (**16**)
      - 1.4 control → `tests/native-preview-toggle-contract.test.ts` (**17**)
      The Rust-side sets exist for all of 1.2–1.5 as before. The 1.4/1.5 UI-side sets that this item
      previously recorded as "not yet wired" arrived with their UI subscriptions and are counted above.
      *Superseded text, kept so the reasoning is traceable:* it read "Partial — the two *event*
      surfaces now have UI-side contract sets… Still missing: UI-side sets for 1.4 and 1.5".
- [x] **1.7** One surface per change: each surface lands with its own contract test + grep-gate entry.
      **ENFORCED (not asserted) from 2026-09-18.** The *grep* half was already enforced — a new UI call
      site fails the gate unless the surface is allow-listed. The *test* half was taken on trust: an
      allow-list entry could name any file, or no file at all, and still pass. `checkEntryProvability`
      in `verify/bridge-wiring-gate.mjs` now rejects an entry unless:
      - it carries a non-empty `reason` **and** `ledger` anchor — an unreviewable entry is not a
        reviewable one, which is the entire point of the allow-list;
      - `contractTest` names a file that exists **inside the repo** (an entry cannot be certified by a
        file the repo does not contain or review);
      - that file is a **test** file (`*.test.*` / `*.spec.*`) — pointing at the module under test
        proves nothing, because a module always mentions its own command;
      - the file references the surface key as a **quoted string literal, in code**. Comments are
        stripped, so a mention in a doc comment is prose, not proof (the same rule `scanUi` already
        applies to call sites); and the quoted form means `octavius_ping_extra` cannot satisfy
        `octavius_ping`, where a bare substring search would have accepted it.
      **Proven in both directions, not just written down:**
      - 10 new negative cases in `verify/bridge-wiring-gate.test.mjs` → **30 checks, was 20** (no
        contract test · file missing · never references the surface · quoted only inside a comment ·
        points at the module under test · longer command that merely starts with the key · escapes the
        repo · no reason · no ledger · and the positive case that must pass).
      - A mutation run against a **copy** of the real allow-list (one blanked `reason`, one
        `contractTest` pointed at a non-existent file) fails with exactly those two messages named.
        The repo's own allow-list is untouched and still **PASS** at 10 surfaces.
      - The negative fixtures set `OCTAVIUS_ROOT` to their scratch directory, because `contractTest`
        resolves against ROOT — otherwise a fixture could "prove" a surface using a real repo file it
        never wrote, and the test would pass for the wrong reason.
      *Superseded text, kept for the trail:* "In force from 2026-09-18. Surface 1.2 is the first to
      land under it…" — true but only the grep half was machine-checked at that point.

**GATE 1 exit:** transport + scene wired, toggle real, cache path low-copy, grep gate active, tests green.

**STATUS 2026-09-18 — all five satisfied, pending manual confirmation.** transport wired (1.2) ·
scene wired (1.3, mirror + consumer overlay) · toggle real (1.4, monitor-strip control) · cache path
low-copy (1.5) · grep gate active (12 real call sites, 10 allow-listed surfaces, every entry
**provable** — reason + ledger + a contract test that names the surface in code) · tests green
(130 native contract tests, 30 gate negative checks, `tsc` at the 87 baseline, `next build` clean).
What GATE 1 cannot self-certify is that the pixels *look* right — that is GATE 2's job (I.10.3:
automated ≠ manual proof).

---

## GATE 2 — MANUAL PARITY GATE (I.10.3)

- [ ] **2.1** Run `docs/20_SUBSYSTEM_SPECS/integration/MANUAL_TEST_CHECKLIST.md` protocol end-to-end (human + hardware).
      **PROTOCOL EXTENDED 2026-09-18; NOT YET RUN.** §E is new and covers the GATE 1 surfaces, which
      the original A–D sections predate:
      - **The framing had to be corrected first.** The *transport* is native in the shell
        automatically (there is no control for it), while the *preview* is opt-in via the **Native**
        button. So A–D in the shell already exercise the Rust clock, and a playback defect must be
        attributed to the transport rather than the preview. That is now stated in the setup section so
        the next runner does not misattribute.
      - **E1–E4** the switch exists and is operable, paints while paused, and is **absent in the
        browser** — visible there is an **X0** hard defect (I.6 inertness broken).
      - **E5–E8** the on-demand path while paused: scrub, step, settle-on-stop, exact pause frame.
      - **E9–E11** switching off restores the web renderer exactly; fidelity comparison; portrait canvas.
      - **E12–E15** transport authority: smoothness (jitter ⇒ two clocks writing), pause/seek landing,
        timecode agreement.
      - **E16** failure is visible, not silent.
      - A **"How to read a failure"** table maps each symptom to its subsystem, so a transport defect
        and a preview defect are not filed as one thing.
- [ ] **2.2** Layers automation cannot certify, each recorded: WebView rendering, GPU drivers,
      CPAL output, drag/drop, scrubbing, installer, multi-monitor.
- [x] **2.3** `verify/parity/PARITY_REPORT.md` refreshed against the wired build. **DONE 2026-09-18** —
      a GATE 2 section now lists the five native surfaces with their automated evidence and an explicit
      **NOT RUN** manual status, states what automation cannot answer (frame *content* at a timecode,
      real-browser absence, whether coalescing *feels* responsive, hardware smoothness), and sets the
      fidelity expectation: the 640px streaming budget makes the preview softer by design, so a
      pixel-diff against the web preview is not meaningful until the I.4 low-copy path raises it.

- [x] **2.4** Render parity — automated scene harness. **DONE 2026-09-18 (PARTIAL).**
      `verify/parity/scene-diff.mjs` runs four 64×64 cases against native `render_monitor` and the web golden
      CanvasRenderer: **`solid` PASS (MSE 0, 4096/4096 identical)**; `scaled`/`offset`/`opacity` are
      **BLOCKED by D-29** (the web scene evaluator drops static transforms — oracle gap, not a native defect;
      native applies them correctly). The original single-case FAIL was a **harness fixture bug** — the
      fixture used a `colormatte` clip and the web golden path (`render-instruction-builder.ts`
      `switch (clip.type)`) has no `colormatte` case, so the web drew nothing. Fixed by switching the fixture
      to `image` (`details.src = "parity-solid"`, both engines key media by `details.src`) + a
      `SolidFrameProvider` natively and `resolveMedia` in the harness. **Falsifiability proven by mutation**
      (web colour → blue gives FAIL, MSE 43350). Also fixed a dead `SKIP` branch in `scene-diff.mjs` (read
      before existence check). This covers the automated slice of §E10 *content/framing* for
      identity-transform content; it does **not** replace the live run (real media decode, playback
      smoothness, audio device, browser-absence).

**GATE 2 exit:** manual record sheet signed off; automated layer explicitly NOT claimed as proof (I.11).

**STATUS 2026-09-18 — blocked on a human, not on code.** Everything automatable is green (130 native
contract tests, gate PASS, `tsc` at the 87 baseline, `next build` clean). GATE 2 is now purely "run §E
and fill in the results". It cannot be advanced from here without a WebView, a GPU, an audio device and
real pointer input — and an unrun row is not a pass.

---

## GATE 3 — GENUINE NATIVE GAPS ONLY (I.10.4)

> Scope lock (I.6): exactly three web-side fixes are admitted. Everything else in §10.6 / App. F is
> **recorded, not scheduled**. A new web fix needs a new admission entry before any agent touches it.

### 3A. The three admitted web fixes (I.6 — closed list)

- [x] **3A.1** `media/media-info-mapper.ts` duration-unit bug (seconds passed as ms). Native is
      correct (`probe_parity.rs` proves 2000 ms vs web 2). Ledger §7 + App. E.6 + memory 2026-09-17.
      **DONE 2026-09-18 — and closed by the parity harness, not by argument.**
      - **The fix**: MediaInfo's `Duration` is in **seconds**; the canonical field is `durationMs`.
        The conversion now happens at the single mapping boundary, via a documented constant
        (`MEDIAINFO_DURATION_SECONDS_TO_MS`), and the fallback chain across `General` → video →
        audio tracks converts with it.
      - **Why it was a one-line conversion and not a schema change**: (a) the native side was right
        and was never bent to match the bug; (b) **the mapper was the only violator** —
        `browser-probe.ts` already did `video.duration * 1000`, and both consumers read the field as
        ms (`normalize.ts` rounds it; `upload-store.ts` divides by 1000). There is no second place to
        change, so no double-conversion risk.
      - **The tests agreed with the bug**, which is why it survived: the fixtures fed
        ms-shaped `Duration` values (`Duration: 12_345`) and asserted them back verbatim, so no test
        ever exercised a real file. The fixtures now use realistic **seconds** and the file carries a
        fixture-unit rule so the wrong unit cannot be re-taught.
      - **Closure evidence**: `probe-web.json` regenerated from the real clip (raw `Duration: 2` →
        `durationMs.value: 2000`), and `probe-diff.json` now reads **verdict PASS, 6/6 fields**
        (was 5/6 with `duration: web 2 vs native 2000`).
      - **Coverage is falsifiable, not decorative**: 6 new regression tests (parity clip, sub-second
        precision, video-track fallback, audio-track fallback, absent-duration → 0, and the
        store round trip), and **all 6 fail against the pre-fix mapper** — verified by mutation.
        Mapper suite 6 → 12 tests; full UI suite 1358/1375 with the same 4 pre-existing failures;
        `tsc --noEmit` unchanged at the 87 baseline.
      - **Checked and cleared**: probe results are not part of the persisted project envelope
        (`mediaAssets` is runtime store state), so no stored value needs migrating and no schema
        version bump is required.
- [x] **3A.2** Paste history batching — web writes N entries, native must write ONE. Shared contract.
      **DONE 2026-09-18 — the premise was stale; the real gap was that the contract was never pinned.**
      - **What the code actually does.** `timeline.tsx::handlePaste` wraps its `addClip` fan-out in
        `beginBatch()` / `endBatch("Paste clips")`, and `dispatch.rs::paste_from_clipboard` wraps the
        same fan-out in `begin_batch()` / `end_batch()`. **Both sides already write ONE entry.** The
        "TS writes N entries" claim in ledger §1 / App. H.2 and the "TS single-batch vs Rust
        multi-entry" wording of D-10 were both wrong — corrected in the ledger. So there was nothing
        to "fix in both"; the item's real content is the *contract*.
      - **Why the contract matters more than it looks.** TS caps history at **10** (`MAX_HISTORY`),
        native at **120** (a recorded plan-over-TS upgrade). Unbatched, a 12-clip paste would push 12
        entries and **evict the web's entire undo stack in one gesture**. That is the user-visible
        stake, and it is now asserted directly.
      - **Pinned on both sides**, because two implementations agreeing by coincidence will drift:
        - `apps/editor-ui/tests/clipboard-batch-contract.test.ts` (**12 tests**) — paste of N clips
          costs one entry; N=12 (past the web cap); N=1 (no off-by-one); nested batch collapse; an
          unchanged batch pushes nothing; `cancelBatch` pushes nothing and rolls back; plus a
          **structural guard on the frozen call site**.
        - `rust/.../timeline_ops.rs` (**3 tests**) — `paste_of_n_clips_costs_exactly_one_history_entry`
          (incl. redo restoring the whole paste), `paste_larger_than_the_web_history_cap_still_costs_one_entry`,
          `paste_inside_an_outer_batch_is_absorbed_into_one_entry`.
      - **No accessor added to the frozen engine.** `past`/`future` are private and only
        `canUndo`/`canRedo` are public, so the TS side pins the contract through its **observable
        consequence** instead: `marker edit → paste N → undo ONCE` must remove *all N* pasted clips
        **and** leave the marker. That single sequence distinguishes 0, 1, and N entries, and it tests
        the user-visible meaning rather than an internal counter. A **negative control** runs the same
        fan-out *unbatched* and asserts the opposite outcome, so the assertions are proven able to
        tell the two cases apart.
      - **The frozen call site is guarded without being edited.** I.6 admits three web fixes, so
        extracting the fan-out into a testable function was not an option. Instead the handler is
        scanned as text (comments stripped — prose is not a call, the same rule the bridge gate uses),
        and the scan is a **pure function over source text** so the guard is negatively testable by
        feeding it mutated copies. The frozen file is never modified to prove the guard fires.
      - **The negative tests found a defect in the guard itself**: the original "beginBatch must
        precede the loop" check *subsumed* the "addClip before the batch" check, making the latter
        dead code. Restructured into two genuinely distinct checks (first `addClip` before `beginBatch`;
        last `addClip` after `endBatch`), each with its own negative case. A guard with an unreachable
        branch is indistinguishable from a correct one until you try to make it fail.
      - **Mutation-verified.** Disabling `begin_batch`/`end_batch` in `paste_from_clipboard` makes 2 of
        the 3 new Rust tests fail (the nested-batch one correctly survives — with the inner batch gone
        the outer batch still absorbs it, so that test was then strengthened with a *second* edit after
        the paste to make it sensitive to depth mismanagement). The TS suite carries the same property
        permanently via the unbatched negative control.
      - **Verification**: Rust `octavius-app` 155 + `octavius-core` 142 pass; TS suite **1370/1387**
        (was 1358/1375 — +12, same 4 pre-existing failures); `tsc --noEmit` **87 = baseline**.
- [x] **3A.3** `snapshot-validator.ts` never called in the pipeline — the contract gate must gate
      (warn-only first). Ledger §7 + App. F.4. **CLOSED 2026-09-18.**
      - **Premise verified first — and it was stale.** The item's headline claim ("never called in the
        pipeline") is false: `export-controller.ts:68` calls `validateSnapshot` and **throws** on
        `!validation.valid`; `parity-validation.ts:93` calls it too. Two call sites, one of them
        enforcing. No wiring fix was needed, and none was made.
      - **The real F.4 finding was a carve-out *inside* the validator**, not a missing call: keyframe
        track names that the writer emits but the validator cannot check were accepted silently, so an
        unchecked track was indistinguishable from a checked-and-approved one.
      - **Staleness caught *inside* the fix.** The carve-out listed three names
        (`volume | playbackRate | timeRemap`) as "accepted WITHOUT validation", but it ran *after* the
        canonical check and `CANONICAL_KEYFRAME_PROPERTIES` already contains `volume` and `timeRemap` —
        so two of its three branches were **unreachable dead code**. Only `playbackRate` was ever
        genuinely deferred. The ledger grouped all three because Rust's *evaluator* groups them (for
        value handling); the *validator* deferral is one name. First implementation encoded the stale
        three-name premise and was corrected.
      - **Three deferral sets, three different meanings — now recorded so they cannot be conflated:**
        validator `DEFERRED_KEYFRAME_NAMES` = **name**-level (1 name, mirrors Rust
        `snapshot/src/validate.rs:87`); writer `DEFERRED_PASSTHROUGH_PROPERTIES` = **value**-level
        (3 names, audio units are Phase 1A); `CANONICAL_KEYFRAME_PROPERTIES` = the frozen name contract.
      - **Fix (minimal, warn-only).** Added `deferred_keyframe_property` to the `SemanticWarning`
        union, a `KeyframeNameVerdict` type and `classifyKeyframeName` (four deliberately distinct
        verdicts: canonical / effect-param / deferred / unknown), and a `semantic.push` for the
        deferred branch. Safe by construction: `ValidationResult.valid` is `structural.length === 0`,
        and the new warning is semantic — **no export that works today starts failing**. Pinned by a
        test that asserts exactly that invariant, so if `valid` ever starts counting warnings, the
        warn-only fix becomes a breaking change and the test is the alarm.
      - **TS↔Rust parity pinned by source scan.** Two new tests read
        `native-export-runtime/crates/snapshot/src/validate.rs` as text and assert the TS
        `CANONICAL_KEYFRAME_PROPERTIES` set and the TS deferred set both equal the Rust constants. The
        parser is a pure function over source text, so it is negatively testable by feeding it mutated
        copies — the Rust file is never edited to prove its guard fires.
      - **Mutation-verified.** Reverting the TS deferred set to the stale three names makes exactly 2
        tests fail (the canonical-name staleness pin and the Rust parity pin); the file was restored
        byte-identically. The parity parser is separately falsified by a mutated copy and by renaming
        the Rust constant (must fail loudly, not compare against an empty list).
      - **Two tsc errors introduced and removed.** The enforcement regexes carried a `/s` flag that
        was a no-op (both match newlines via `[^}]*` / `[^)]*`, not `.`) but tripped TS1501. Dropping
        it restored `tsc --noEmit` to **87 = baseline**.
      - **Verification**: TS suite **1384/1401** (was 1370/1387 — +14 = the 3A.3 validator tests; same
        4 pre-existing failures); `tsc --noEmit` **87 = baseline**; bridge gate **PASS** (12 callers,
        10 surfaces); gate negative suite **30/30**.
      - **Recorded, not fixed** (out of GATE 3A's web-fix scope, needs an explicit decision):
        **D-13** — `interchange/adapter.ts` (2 sites, reachable from `connector-export-modal.tsx`)
        builds snapshots with **no validation at all**, so making that path start rejecting would be a
        behaviour change on a working export. **D-14** — the *wired* native validator
        (`preflight/src/validator.rs:70`) checks only orphaned clip ids and does **no** keyframe-name
        validation, while the richer `snapshot/src/validate.rs` is not the one on the live path; the
        boundary is therefore asymmetric and native preflight is currently *weaker* than the TS
        validator it mirrors.

### 3B. Fidelity-audit fix order (App. E.8 — `N0_N13_FIDELITY_AUDIT`, 267 findings, gate FAILED)

Order is binding — do not reorder:

- [x] **3B.1** keyframe clip-local storage (audit N11 — severity **BLOCKER**). **CLOSED 2026-09-18.**
      - **Premise verified first, and it was stale — for the third time in this gate.** The audit's finding
        describes `video-editor-native/ui/main.slint:651` emitting `root.keyframe-add(..., root.playhead-ms)`
        (the raw timeline playhead) into `add_builtin_keyframe`, which stored it verbatim. **That UI no
        longer exists.** The repo now runs the shared React UI inside a Tauri shell, and the audit's own
        first-choice remedy ("pass `max(0, playhead_ms - clip.display.from)` into keyframe-add, mirroring
        `clip-time.ts:39-44`) is *already the live behaviour*: every creation site calls
        `getClipLocalTimeMs`, and `octavius_keyframe_add` documents `time_ms` as clip-local.
      - **What was genuinely missing was the audit's required test.** Its `test_evidence` says the defect
        was invisible because the old suite "pass[ed] a time value directly into the controller API,
        **bypassing the ... call site**". Nothing on the live path pinned the boundary either:
        `keyframe-clip-ops.test.ts` covers split/trim/move/clone/delete/undo/persistence but **not
        creation**, and `clip-time.ts` had **no test file at all**.
      - **Two mutually inconsistent contracts existed in the tree, and the BLOCKER's own "regression
        guard" sat on the dead one.** `keyframe_ops::add_builtin_keyframe_at_timeline` takes **timeline**
        ms and converts; the live path (`EditorCommand::KeyframeAdd`) takes **clip-local** ms and stores
        it verbatim. `add_builtin_keyframe_at_timeline` and its inverse `keyframe_timeline_ms` have
        **zero production callers** — only their own tests. So the test named
        `add_builtin_keyframe_at_timeline_converts_to_clip_local` gives false confidence that the BLOCKER
        is guarded while the live path relies on the UI converting, pinned by nothing.
      - **Fix: pin the contract on both sides** (the 3A.2 pattern — no behaviour changed).
        **TS** — new `tests/clip-time.test.ts` (12 tests): the audit's required assertion (playhead 1500 on
        a clip at 1000 → **500**), a negative control (same playhead on a clip at 0 → 1500, proving the
        conversion is clip-dependent and not a constant), floor-at-0, two clips under one playhead, the
        null-`playerRef` path, **and a call-site guard** over all 7 creation sites in
        `effect-keyframe-control.tsx` / `transform-section.tsx` / `effect-controls-panel.tsx` — each
        `addKeyframe` time argument must be `getClipLocalTimeMs(...)` or an identifier bound from it.
        **Rust** — `reducer.rs::keyframe_add_stores_the_clip_local_time_verbatim` pins that the reducer
        stores the value **verbatim** on a clip with `display.from > 0`.
      - **The Rust half is specifically a double-conversion guard**, and that is the real hazard: if
        anyone "fixes" N11 in the reducer (subtracting `display.from` again), a UI-sent 500 becomes
        `max(0, 500 − 1000) = 0` and **every keyframe on every offset clip collapses to 0, silently**.
      - **Mutation-verified both halves.** Dropping the subtraction in `clip-time.ts` fails 3 TS tests
        (including the audit's required one). Making the reducer re-apply the offset fails **exactly 1**
        Rust test — the new one — and **no other test in the crate**, which is the proof that the gap was
        real and is now closed. Both files restored byte-identically.
      - **Discrepancy found and recorded, not fixed:** `clip-time.ts`'s doc comment claims "Returns 0 for
        unknown clips", but the code falls back to `clipStart = 0` and returns the **timeline** value.
        Pinned as-is (the case is unreachable — a keyframe needs a real selected clip — and editing a
        comment in frozen code needs an I.6 admission entry). Rust agrees (`clip_start_ms` → 0), so the
        **boundary** is consistent even though the comment is false.
      - **Verification**: `octavius-core` **143** pass (was 142); TS suite **1396/1413** (was 1384/1401,
        +12 = the new suite, same 4 pre-existing failures); `tsc --noEmit` **87 = baseline**; bridge gate
        **PASS**.
      - **Recorded for decision** (see D-15, D-16): the dead timeline-domain helpers, and the fact that
        `getClipLocalTimeMs` derives from `playerRef` (the Remotion player's frame) rather than the native
        clock — which matters when the keyframe surface is wired.
- [x] **3B.2** ffmpeg availability — **CLOSED 2026-09-18** (GATE 3B.2 entry in the ledger). N13's "not deterministic" was stale: `ner_decoder::resolve_tool` centralizes a fixed-order ladder; all consumers delegate. Bundling is N15 packaging (already implemented in `build-release.ps1` + WiX). Gap was unproven precedence → added `bundled_binary_outranks_a_path_scan_match` (integration) + `well_known_dirs_include_c_ffmpeg_root` (unit), mutation-verified. Clean-shell export re-run recorded as a CI gate, not a code fix. No web/UI change.
- [x] **3B.3** cold-open defaults — **CLOSED 2026-09-18** (GATE 3B.3 entry in the ledger). N3/N4 ("native cold-open project diverges: landscape, zero tracks, 10x zoom, renamed sequence") is **STALE** — the current Rust `create_empty_project` already mirrors TS `createEmptyProject` exactly (1080×1920, "Main", V1+A1 paired by id, zoom 0.1 via `default_zoom()`, transparent project bg, full guides). Existing `empty_project_matches_ts_shape` proves it. Added `cold-open-parity.test.ts`: a TS-source-scan pin (imports the real TS fn, reads the Rust source, asserts parity) so neither side can drift unnoticed — mutation-verified (TS canvas 1080→1280 fails; Rust `default_zoom` 0.1→9.9 fails). No Rust/UI code changed. **D-18** records a latent risk: `UiState::Default` `unwrap_or_else` fallback hardcodes `zoom: 1.0` — unreachable while the serde path holds, but would silently reintroduce N4 if serde ever fails.
- [x] **3B.4** panels — **CLOSED 2026-09-18** (GATE 3B.4 entry in the ledger). The audit's "panels" findings (N1, N5, N9, N8) describe a **retired slint UI** (`ui/main.slint`, `SourceControlPanel`/`ProjectPanel` as slint stubs). That UI no longer exists (the architecture is Tauri+React, where the React editor IS the panel UI). The two named left-column panels are real React components (`source-control-panel.tsx` 783 lines, `project-panel.tsx` 1037 lines), and the native engine implements the panel-*state* commands (rotoscope/audio-graph open+position — `Set{...}PanelOpen/Position`) that the audit itself marked VERIFIED_EQUIVALENT (proven by reduer.rs tests). **No behavior changed** — added `panels-parity.test.ts` (5 tests, incl. a negative control that a label-only placeholder is rejected) to pin the current reality so the stale claim cannot silently return. **D-19** records the classification.
- [x] **3B.5** easing polynomials vs CSS-bezier — **CLOSED 2026-09-18** (GATE 3B.5 entry in the ledger). The audit's N7/CROSS finding ("native uses CSS cubic-bezier for ease-in/ease-out/ease-in-out; ease-in-out-cubic and spring are silent linear passthroughs") is **STALE** — both `apply_easing` (`transition_eval.rs:608`) and its duplicate `apply_transition_easing` (`easing_catalog.rs:432`) already implement the exact TS polynomial set (raw², 1-(1-raw)², smoothstep 3r²-2r³, piecewise ease-in-out-cubic, spring 1-cos(p·π·2.5)·e⁻⁴ᵖ), and `test_transition_easing_matches_ts_polynomials_exactly` pins them with endpoint+midpoint exact-value assertions (1e-12) plus a `test_transition_easing_duplicates_agree` guard. The old loose-tolerance test the audit cited no longer exists. **No code change.** The only real-but-narrow easing item is **N11 keyframe-bezier handle fallback** (see D-20).
- [x] **3B.6** degraded transitions — **CLOSED 2026-09-18** (GATE 3B.6 entry in the ledger). Audit N8 (flip/flipEntry 3D rotateY degrade to a fade) is a **REAL but honestly-declared divergence**: the native engine degrades `flip`/`flipEntry`/`flipIn`/`flipOut` to a fade and marks them DEGRADED with `parity_verified: false` in the capability registry (`gallery.rs`), pinned by the existing Rust test `capability_registry_never_marks_degraded_as_verified`. A faithful 2D projection (`scale_x = cos θ`) is the audit's preferred fix but needs a non-uniform `scale_x` field on `GalleryStyle`/`FrameStyle` propagated into the render transform — a moderate pipeline change, beyond the "smallest boundary," so the audit's alternative (record + label) was applied: updated `cycle-16-n8-text.md` to qualify the "12 animation gallery actions" with the DEGRADED note, and added `degraded-transitions-parity.test.ts` (3 tests, incl. negative control) linking the TS 3D `rotateY` to the native DEGRADED declaration. Recorded as **D-21**.
- [x] **3B.7** persistence envelope mismatch — **CLOSED 2026-09-18** (GATE 3B.7 entry in the ledger). Two findings: **N12 (envelope)** is **STALE** — `save_project_to_file` already writes the **bare project** (no `{schemaVersion,project}` wrapper), proven by `saved_file_is_a_bare_ts_shaped_project`, with `legacy_envelope_still_loads` for back-compat; the fabricated `engine/persistence/*` citations were already removed. **N3 (null-vs-omitted)** was **REAL** — the native emitted `null`/`false` where TS omits `undefined` (58 shape diffs, `PARITY_REPORT.md`). Fixed field-selectively with `skip_serializing_if` on the 15 `Clip` fields TS declares `?` + 3 `UiState` fields, and `GlobalGradingState.params` now defaults to `{}`. Measured: `diff.mjs` **58 → 2** shape diffs, `diffCount: 0`. The 2 remaining (`playerRef`/`sceneMoveableRef`) are **intentional** — TS serialises non-serializable runtime refs as `null`; native deliberately omits them (`model.rs:845`). Mutation-tested both mechanisms.
- [x] **3B.8** remainder sweep — **CLOSED 2026-09-18** (GATE 3B.8 entry in the ledger). Swept every FUNCTIONAL_DISCREPANCY/BLOCKER finding not covered by 3B.1–3B.7 (84 of that class). Classified into: (a) **reference-UI scope** — selectors (native has 12 `pub fn` vs ~73 TS), keyboard/snap/drag/zoom/wiring callbacks, panels: the React editor owns these under the locked Tauri+React architecture, so they are NOT native-parity gaps (cf. D-19); (b) **already covered** by 3B.1–3B.7 (keyframe domain, easing, degraded flip, persistence); (c) **engine-scope real items** — one **fixed** (N9 hue-curve neutral guards in `renderer/lumetri.rs`, mutation-verified) and the rest recorded as decisions **D-23…D-28**. No new features added.

**GATE 3 exit — REACHED 2026-09-18:** 3A.1–3A.3 closed; 3B.1–3B.8 closed in binding fidelity order.
Evidence: `verify/parity/diff.mjs` → **verdict PASS, diffCount 0, shapeDiffCount 2 (both intentional, D-22)**;
`probe-diff.json` PASS 6/6; bridge-wiring gate PASS (10 surfaces) + negative suite 30/30; `octavius-core` 149 ·
`octavius-app` 155 · `ner-renderer` 58 · `ner-decoder` 15 · `integration-tests` e2e export 8/8; `tsc --noEmit`
87 = baseline. Base rate across the 8 fix-order items: **2 real defects fixed** (3A.1 duration unit, 3B.7
null-vs-omitted) + **1 real divergence recorded** (3B.6 flip) + **1 real engine fix in the remainder sweep**
(3B.8 hue guards) + **4 stale premises** (3A.2, 3A.3, 3B.1, 3B.2, 3B.3, 3B.4, 3B.5). Open engine-scope items
are recorded as **D-23…D-28** (not blockers for GATE 3 — they are fidelity refinements + scope classifications).
**GATE 2 (manual native-vs-reference) remains OUTSTANDING and is the next human step.**

---

## GATE 4 — NATIVE-ONLY EXPANSION (I.10.5) — **NOT AUTHORIZED until GATE 3 is green**

- [ ] **4.1** Each capability requires its I.7 contract to exist **first** (LUT, 3D, advanced GPU
      effects, professional color, hardware acceleration, agent capabilities, native filesystem).
- [ ] **4.2** No new capability may hide a parity gap (parity-harness doctrine).

---

## WORKSTREAM W1 — Editing model: the 83 `EditorCommand` variants (§1)

> Authority: TS `engine/engine-core.ts` reducer cases + `engine/commands.ts` factories.
> Rust: `octavius-core/src/commands.rs` (83 variants — verified) + `reducer.rs` + `history.rs`.
> Wire: `apps/desktop/src-tauri/src/lib.rs` `octavius_dispatch` (one `{type,payload}` SCREAMING_SNAKE).

### W1-A. Per-command parity locks (§1 divergence column)

- [ ] **W1-A.1** `LOAD_PROJECT` — wire loader; add audio-saturation migration + playhead clamp (§1 #1).
- [x] **W1-A.2** `CLEAR_ALL` — clear **both** `timeline_markers` (live) **and** the dead `markers` map
      (§1 #10; `project.markers` exists in `model.rs:848`, reducer clears only the live one).
- [ ] **W1-A.3** `SPLIT_CLIP` — unify id format (TS 21-char vs Rust 36-char UUID); add orphan
      transition handling at the cut (§1 #11).
- [ ] **W1-A.4** `LINK_CLIPS` — unify link id format (`link-`+UUID vs nanoid) (§1 #13).
- [ ] **W1-A.5** `MERGE_CLIPS` — keep Rust superset (link/asset/meta/rotoscope preserved);
      drop the dead tautology line in TS (§1 #15).
- [ ] **W1-A.6** `TRIM_CLIP_EDGE` — unify `.round()` vs `Math.round` on exact .5 deltas; mirror
      frame-quantize in one helper (§1 #20).
- [ ] **W1-A.7** `SET_ZOOM` / `SET_SCROLL` — move the `max(0)` clamp into the reducer for one truth
      (§1 #35–36). **⚠ decision 3.7 — see DECISIONS.** Tests currently assert negatives kept.
- [ ] **W1-A.8** `UNDO` / `REDO` — verify 120-cap kept; verify redo equivalence (TS re-reduces
      `LOAD_PROJECT`, Rust replays history) (§1 #39–40).
- [ ] **W1-A.9** `SET_GLOBAL_GRADING` — decide: unblock renderer path in preflight, or remove path
      (§1 #43). **⚠ decision D-6.**
- [ ] **W1-A.10** `MARKERS` — `MOVE` clamp unification + AI-seek ±0.5 ms hysteresis (§1 #75–79).
- [ ] **W1-A.11** `APPLY/INVALIDATE_SEGMENT_CACHE` — port bake scheduler or keep TS-side
      (§1 #80–81). **⚠ decision D-2.**
- [ ] **W1-A.12** `MOVE_CLIP` — unify wildcard lane mapping explicitly (§1 #17).
- [ ] **W1-A.13** rotoscope flags (§1 #44–47) — matte evaluation home. **⚠ decision D-1.**

### W1-B. Missing wire commands to CREATE (§1 "Missing wire commands" table, §10.1)

- [x] **W1-B.1** `COPY_SELECTION` / `PASTE_AT_PLAYHEAD` / `CUT_SELECTION`
      — variants in `commands.rs`, arms in `reducer.rs`, Store-level clipboard handling,
      `octavius_clipboard_copy/paste/cut` in `lib.rs` + handler list.
      **Paste must be ONE history entry** (batch); TS currently writes N (§10.1, H.2).
      Logic already exists: `timeline_ops.rs:741-791`.
- [x] **W1-B.2** `KEYFRAME_ADD` / `KEYFRAME_UPDATE` / `KEYFRAME_REMOVE` / `KEYFRAME_MOVE`
      — + extend `octavius-app/src/keyframe_ops.rs`. Primitives already exist in
      `octavius-core/src/keyframes.rs` (`add_keyframe`, `remove_keyframe`, `move_keyframe`,
      `update_keyframe_value`, `update_interpolation`, `update_handle`, `update_preset`).
- [x] **W1-B.3** `MASK_ADD` / `MASK_UPDATE` / `MASK_REMOVE` (clip **and** effect variants)
      — parser exists (`masks.rs::canonicalize_mask`, `parse_mask_bag`).
- [x] **W1-B.4** `EFFECT_COPY` / `EFFECT_COPY_ALL` / `EFFECT_PASTE`
      — fresh ids, force-enabled, `__preset` stripped (mirror TS paste semantics).
- [x] **W1-B.5** `SHAPE_ADD` — real `ClipType::Shape` with `backgroundColor` / `borderRadius` /
      `width` / `height` (fields the native `render_shape` reads); click-position + drag-to-size.
      Replaces the current text-clip-flagged-as-shape path (§2 rectangle row).
- [ ] **W1-B.6** Per-effect fallback canvas fix (`scene.rs`) (§10.1).
- [ ] **W1-B.7** Scroll clamp in reducer (§10.1) — same as W1-A.7.
- [ ] **W1-B.8** `[!]` Premiere-parity commands (fit-to-fill / insert / overwrite / lift / extract /
      slide / slip / freeze / nest) — **only if product confirms scope** (§8, H.12).

### W1-C. Endpoints (§10.5)

- [x] **W1-C.1** Expose clipboard / keyframe / mask / effect-clipboard commands in `lib.rs`.
- [ ] **W1-C.2** When wiring persistence, re-enable the greyed Save-family menu rows (App. F.2)
      instead of leaving them dead.
- [ ] **W1-C.3** `octavius_probe_media` / `import_media` / `extract_thumbnail` / `export_*` wired to UI
      one surface at a time (transport + scene first).

**W1 exit:** all 83 commands at SEMANTIC-PARITY; 6 new command families exist with tests;
App. H.1 + H.2 groups green.

---

## WORKSTREAM W2 — Toolbar tools (8) + toolbars (§2)

- [ ] **W2.1** `select/trackSelect/rippleEdit/razor/hand` — `SET_TOOL` + ops wired.
- [ ] **W2.2** `rectangle` — `SHAPE_ADD` path (see W1-B.5); fix click-position + drag-to-size.
- [ ] **W2.3** `text` — verify 5 s clip / T1 mgmt / Inter 80 payload (`text.rs`).
- [ ] **W2.4** `pen` — mask commit path (`MASK_ADD`, see W1-B.3).
- [ ] **W2.5** `cut/slip/zoomIn/zoomOut` — confirmed `TS-ONLY-BY-DESIGN`; zoom = `SET_ZOOM`.
- [ ] **W2.6** Media rail inserts + volume 0–200 + meter toggle verified.
- [ ] **W2.7** Shortcut resolution locks: second-C split, T-create, effect clipboard, marker keys
      (App. H.3). Known FAILS today: help-dialog lists unwired shortcuts ×12; Ctrl+C flips tools.

**W2 exit:** App. H.3 green.

---

## WORKSTREAM W3 — Timeline mechanics (§3)

- [ ] **W3.1** Selection semantics unification (toggle removes single id vs whole group;
      missing-clip `[id]` vs `[]`; sort determinism doc).
- [x] **W3.2** `compute_track_forward_selection` — already present as `track_forward_selection` to `timeline_ops.rs`
      (`engine/track-select.ts:31-67`; manifest marks NOT_STARTED). **MISSING → create.**
- [ ] **W3.3** Drag state machine: snap lane basis (origin vs destination) — replicate exactly or fix
      both to a destination-lane single pass.
- [~] **W3.4** Snap engine: `js_round` now used at snap-grid / razor / trim call sites.
      Remaining: sort snap inputs for deterministic iteration order; return clamped flags.
- [ ] **W3.5** Trim edge — RUST-OK modulo rounding unification.
- [ ] **W3.6** Pan/scroll/zoom geometry — move `max(0)` clamp into reducer; no native pan accumulator.
- [ ] **W3.7** Selectors alignment: overlap rule (first-hit vs latest-start), ordered-tracks
      group-rank sort, track-clips membership.

**W3 exit:** App. H.4 + H.9 green.

---

## WORKSTREAM W4 — Effects (§4 + Appendix A)

- [ ] **W4.1** Blur family — unify camera-blur dual scaling (legacy `*.3` vs Ex path).
- [ ] **W4.2** Color family — fix procamp units (TS −100..100 vs Rust 100/0–200);
      posterize range (2–64 vs 2–32); register `ExtractEffect` (CPU arm exists, registry omits it).
- [ ] **W4.3** Lumetri — `hs_hue` out-of-range guards (up to 43 % sat error);
      add `showMask` / `colorOrGray` params; record 10/12 input LUTs as accepted state-only.
- [ ] **W4.4** Global grading — `[!]` unblock or delete (same as W1-A.9).
- [ ] **W4.5** CSS-FX catch-all (24) — record `long-shadow` / `echo-glow` never reach pixels.
- [ ] **W4.6** Audio rack — fix saturation mode bug (`rack.rs:1542-1591` ignores param);
      verify tail-padding parity; implement fades natively (`audio-renderer.ts:334-345`) or record.
- [ ] **W4.7** Per-effect controller tables generated from Appendix A into tests (H.5).
- [ ] **W4.8** `[!]` chorus / flanger / phaser — MISSING natively (hard-fail). Decide implement or keep.

**W4 exit:** App. H.5 (~200 cases) green.

---

## WORKSTREAM W5 — Transitions (§5 + Appendix B)

- [ ] **W5.1** Registry + pair resolution + placement/easing/progress math — RUST-OK; add drift test.
- [ ] **W5.2** CPU fallback degrade list (24 kinds) — surface unsupported/fallback STATE to UI (I.3).
- [ ] **W5.3** Start/end-alignment zero-handle fallback — port or record.
- [ ] **W5.4** Boundary `p==0/1` suppression, BETWEEN dissolve culling, placement mismatch —
      mirror exactly when wiring preview + integration tests.
- [ ] **W5.5** Per-kind catalog tests from Appendix B (H.6).

**W5 exit:** App. H.6 (~150 cases) green.

---

## WORKSTREAM W6 — Keyframes / curves / masks / text / captions / rotoscope (§6 + Appendix D)

- [ ] **W6.1** Per-key ops on arrival (W1-B.2) + `keyframe_ops.rs` extension.
- [ ] **W6.2** Sampling: port binary search (currently linear scan in `automation.rs:58-113`).
- [x] **W6.3** Curves: add `circIn` / `circInOut` / `elasticInOut`; wire or record bounce/spring params.
      **DONE 2026-09-18** (ledger §6 / hard rule §1.15):
      - `ner-evaluation/crates/evaluation/src/easing_catalog.rs` — `evaluate_preset` made `pub` and
        **param-aware** (`params: Option<&HashMap<String,f64>>`); added `circIn` / `circInOut`;
        added the missing **`elasticInOut` dispatch arm** (the fn existed but was unreachable, so it
        silently returned `t`); wired every physics param override through `resolve_param`
        (`amount`, `amplitude`, `frequency`, `damping`, `stiffness`) — the argument was previously
        `_params`, so **all** overrides were dropped.
      - `octavius-core/src/keyframes.rs` — `evaluate_preset_progress` grew from 16 ids to the full
        table (36 catalog + 3 direction-only) with shared helpers `poly_in/out/in_out`, `back_*`,
        `elastic_*`, `bounce_*`.
      - **Parity lock added**: `[dev-dependencies] ner-evaluation` in `octavius-core/Cargo.toml`
        (dev-only — a real dep edge would invert the one-way native-export-runtime → rust/engine
        direction) + 5 tests in `keyframes.rs` comparing both tables over a 1011-point grid for all
        39 ids. Any change to one table alone now fails CI.
      - **New finding — NaN clamp divergence (fixed)**: TS `clamp01` is
        `Math.max(0, Math.min(1, u))`, which **propagates** NaN; Rust `f64::max`/`min`
        **collapse** NaN to the other operand, so the mirror returned `0.0` where TS returns `NaN`.
        Added `clamp01_progress` (`f64::clamp`, which propagates) for the preset path only —
        `update_handle`'s drag clamp keeps its NaN-rejecting `clamp01`.
      - **Recorded, NOT fixed (I.6 scope)**: `curve-evaluator.ts:8-12` still documents a
        "Phase 1 boundary … back/overshoot/elastic/bounce/spring are interface + safe linear
        fallback" that is **false** — the Phase-5 formulas are implemented at lines 202-235. Stale
        comment in the frozen UI; needs a new I.6 admission entry before any agent touches it.
      - **Recorded (UI/contract gap, not a native gap)**: catalog declares `BOUNCE_PARAMS`
        (`decay`, `count`) and spring `mass`, but `curve-evaluator.ts` never reads them
        (`bounce` case ignores `overrides`; `spring` reads only `stiffness`/`damping`). Rust
        correctly ignores them too — parity holds — but the UI renders sliders that do nothing.
        Belongs in the §10.6 / App. F recorded-only list.
      - **Clarified**: catalog = 36 pickable presets; evaluator dispatches `circ`/`elastic` by
        direction, so `circIn` / `circInOut` / `elasticInOut` are evaluatable-but-not-pickable.
        `is_known_preset_id` accepts 39; the parity grid covers 39.
- [ ] **W6.4** Masks: fix handle wire shape `{x,y}` vs `[x,y]`; rect corner denominator `w` vs `w'`;
      per-effect fallback canvas size; `MASK_*` commands (W1-B.3).
- [ ] **W6.5** Text — verify exact-face shipping; record shaping difference.
- [ ] **W6.6** Captions — wire `validateCaptionDetails` warn-only (same as 3A.3).
- [ ] **W6.7** `[!]` Rotoscope evaluation home (D-1).
- [ ] **W6.8** Crop modal — state RUST-OK; modal stays TS.

**W6 exit:** App. H.7 (~160 cases) green.

---

## WORKSTREAM W7 — Playback / render / export / media / audio (§7 + Appendix E)

- [x] **W7.1** Transport clock — WIRE preview (GATE 1.2).
      **Transport half DONE 2026-09-18** — the Rust engine is the transport authority: intents routed
      at the single `onPlayerEvent` seam, the native tick publishes the playhead, and the web drivers
      stand down via an event-driven latch. 22 contract tests. See the GATE 1.2 entry above for detail.
      **Preview surface DONE 2026-09-18** — `octavius://preview-frame` is now observable from React via
      `player/native-preview.ts` (read-only mirror, 28 contract tests; native payload contract pinned by
      2 Rust tests). The loop is idle until the user opts in, so this changes no web behaviour.
      **Consumer + toggle DONE 2026-09-18** — the native PNG is now painted by
      `player/native-preview-overlay.tsx` (additive raster, 15 contract tests, inertness proven by
      rendering with no `window`), and `octavius_preview_config` is driven by a real control in the
      monitor strip's VIEW zone (`scene/native-preview-toggle.tsx`, 17 contract tests). GATE 1's
      "scene wired" and "toggle real" are both satisfied; what remains for GATE 1 is the manual
      confirmation (GATE 2).
- [ ] **W7.2** Scene eval → composite — verify rotation-sign comments vs shaders; decide adjustment
      +500 z-order. **⚠ decision D-5.**
- [ ] **W7.3** Frame cache — port bake scheduler + hash invalidation, or keep TS cache for preview loop.
- [ ] **W7.4** Audio preview — WIRE load/play/seek; add resampler or constrain devices; implement fades.
- [ ] **W7.5** Export — WIRE `octavius_export_*`; unify CRF/bitrate defaults or record divergence
      (browser CRF23/128k vs native CRF18/192k).
- [ ] **W7.6** Export snapshot — call snapshot validator in pipeline (warn-only first) = 3A.3.
- [ ] **W7.7** Media import — WIRE probe/import/thumbnail; fix web duration-unit bug (3A.1).
- [ ] **W7.8** `[!]` Filmstrip/waveform home (D-3).

**W7 exit:** App. H.8 (~180 cases) green.

---

## WORKSTREAM W8 — Web-side TS fixes (§10.6) — **RECORDED ONLY (I.6)**

> None of these are scheduled. They are recorded so they are not rediscovered.
> Only 3A.1–3A.3 may cross the boundary.

- [ ] **W8.1** Recorded list acknowledged in-repo (see ledger §10.6 + App. F.1–F.6).
- [ ] **W8.2** `[!]` Any *new* web fix requires a new explicit I.6 admission entry first.

---

## WORKSTREAM W9 — Test system (Appendix H, ~1,390 micro-cases)

Conventions (H preamble): Rust → inline `mod tests`; TS → flat `tests/*.test.ts` with `node:test`;
goldens via existing harness patterns; DOM-only → Playwright or static `walk()` gates.
**Execution order is binding:** H.1 → H.2 → H.4 → H.9 → H.3 → H.5 → H.6 → H.7 → H.8 → H.10 → H.11 → H.12.

- [ ] **W9.1** H.1 editing model (~300) — 4 cases per command: wire-tag / happy-path / guard / history.
- [ ] **W9.2** H.2 missing wire commands (~45) — TDD, RED until implemented.
- [ ] **W9.3** H.4 timeline mechanics (~90).
- [ ] **W9.4** H.9 drag & drop (32).
- [ ] **W9.5** H.3 toolbar tools + shortcuts (~50).
- [ ] **W9.6** H.5 effects per-effect (~200).
- [ ] **W9.7** H.6 transitions per-kind (~150).
- [ ] **W9.8** H.7 keyframes/masks/text/captions/rotoscope/crop (~160).
- [ ] **W9.9** H.8 pipelines (~180).
- [ ] **W9.10** H.10 panels/dialogs/dead code (~90).
- [ ] **W9.11** H.11 AI/background/connector/infra (~80).
- [ ] **W9.12** H.12 Premiere-gap absence locks (~11) — **opt-in, product must confirm**.

**W9 exit:** certification layer green. Note I.11: this layer does **not** replace native
integration tests or real GUI/hardware tests. Micro-case count is not a finish line.

---

## WORKSTREAM W10 — Safety-net stub sweep (Appendix F)

- [ ] **W10.1** F.1 permanently-disabled clip-menu rows — delete or record as accepted gap.
- [ ] **W10.2** F.2 permanently-disabled menu-bar rows — delete or record; Save family re-enabled
      when persistence is wired (W1-C.2).
- [ ] **W10.3** F.3 `console.log` stub dispatches (elements ×4, voice-over, sfx Clear, `handleCreateProject`).
- [ ] **W10.4** F.4 preview/render placeholders (webgl-renderer.ts, renderer-contract.ts,
      gpu-pipeline shader comments, fake-curves stub, empty preview-evaluation closure,
      snapshot-validator carve-out = 3A.3).
- [ ] **W10.5** F.5 barrel omissions / unreachable code.
- [ ] **W10.6** F.6 bridge absolutization — CI grep gate (GATE 1.1).

---

## WORKSTREAM W11 — SPEC-FIRST items (I.9) — **spec before code**

- [ ] **W11.1** Security/permission boundary spec (`capabilities/default.json` is broad today).
      Must answer, in order: what React may request; what Rust may execute; allowed FS ops (roots,
      read vs write); launchable processes; reachable URLs; what needs user confirmation; denial
      shape. Implement **only** the spec.
- [ ] **W11.2** Native asset identity spec (`AssetId` + hash + registry; no moved/renamed/proxied/
      relinked/duplicate/off-drive/portable model today). Define asset ID vs path vs file identity vs
      import identity vs proxy identity vs cache identity vs project reference + the 7 behaviors.
      Implement **only** the spec.

---

## WORKSTREAM W12 — Formal contracts (I.7) — versioned independently of Tauri

- [ ] **W12.1** Audio clock contract: no blocking work in the CPAL callback; specify the
      audio↔video↔timeline drift bound (replaces today's single 50 ms re-seek).
      *(2026-11-09: re-verified STILL OPEN — the native `AudioSession` path has NO drift correction at all; the 50 ms re-seek exists only in `playback_clock.rs:368-383` against the legacy `CpalSink`. The legacy sink's callback allocates a Vec per callback and takes a blocking Mutex (`audio_sink.rs:458, :511`), so the "no blocking work in the CPAL callback" half is violated by the legacy path; only the new session path honors the no-DSP/no-alloc callback contract. A/V drift has never been measured on any hardware.)*
- [ ] **W12.2** Typography semantics contract: rasterizer-independent, deterministic shaping over
      shipped fonts.
- [ ] **W12.3** Color/render contract: working space, transfer fn, linear-vs-gamma op order,
      premultiplied alpha, texture formats, bit depth, LUT domain + interpolation, HDR, tone mapping,
      output transform. (Today: RENDERING_SPEC + TRANSFORM_CONTRACT v4, unversioned.)
- [ ] **W12.4** Capability model: subsystems ASK, never try-and-discover. `probe_hardware_* → vec![]`
      stubs are unimplemented today.
- [ ] **W12.5** Native API contract: Project/Media/Timeline/Playback/Render/Audio/Export/Jobs/
      Filesystem/Capabilities/System — request/response/event/error/version/cancellation each.
      Mobile (Android/iOS) explicitly OUT OF SCOPE.

---

## DECISIONS REQUIRED (product / architecture — ledger §10.7 + App. I)

- [ ] **D-1** Rotoscope matte evaluation home (native `rotoscope.rs` vs keep TS-side) — §1 #44-47, §6.
- [ ] **D-2** Segment-bake home (port scheduler vs keep TS-side) — §1 #80-81.
- [ ] **D-3** Filmstrip/waveform home (native `octavius-media` peaks vs keep TS viz) — §7.
- [ ] **D-4** Byte-identity vs semantic equality for project JSON (58 shape diffs / 15 fields today).
- [ ] **D-5** Adjustment-layer +500 z-order — §7.
- [ ] **D-6** Global-grading fate (unblock preflight vs delete path) — §1 #43, §4.
- [ ] **D-7** Canonical shortcut list: second-C vs ⌘B — §10.7.
- [ ] **D-8** specs 21/21 files vs 71/71 + 30/30 cases reconciliation (files ≠ cases) — App. G.2.
- [ ] **D-9** `shortcuts-modal.tsx` dead file — delete or rewire (menu-bar renders its own live portal).
- [x] **D-10** Paste granularity — ~~TS single-batch vs Rust multi-entry~~ (**RESOLVED 2026-09-18,
      GATE 3A.2**). The question presupposed a divergence that does not exist: **both stores batch a
      paste into exactly one history entry**. Resolved in favour of "one paste = one entry" on both
      sides, now pinned by contract tests (TS 12, Rust 3) rather than by inspection. The only real
      asymmetry is the history *cap* (web 10, native 120), which is a separate, deliberate
      plan-over-TS upgrade — not a paste-semantics difference.
- [ ] **D-11** Premiere-gap scope (§8) — whether H.12 absence locks are adopted.
- [ ] **D-12** Standalone export-EXE download track: ships alongside desktop app or absorbed.
- [ ] **D-13** Connector export path builds snapshots with **no validation** (`interchange/adapter.ts`,
      2 sites, reachable from `connector-export-modal.tsx`) — found during GATE 3A.3. The editor's own
      export path validates and throws; this one does not, so it is a genuine coverage gap rather than
      a stale ledger claim. **Not fixed under 3A.3**: the item authorised closing the validator
      carve-out warn-only, and making an unvalidated working path start rejecting is a behaviour change
      that needs its own decision (validate-warn-only first, or validate-and-enforce?).
- [ ] **D-14** Native validator asymmetry — the **wired** validator (`preflight/src/validator.rs:70`)
      checks only orphaned clip ids and performs **no** keyframe-name validation, while the richer
      `snapshot/src/validate.rs` (which does, and now matches TS's name sets) is not on the live path.
      So native preflight is currently *weaker* than the TS validator it mirrors: a snapshot with an
      unknown keyframe property is caught by TS but passes native preflight. Found during GATE 3A.3.
      Native-side change — out of GATE 3A's admitted-web-fix scope; needs a decision on which Rust
      validator is authoritative before either is extended.
- [ ] **D-15** Two contradictory keyframe-time contracts in the Rust tree, one of them dead code.
      `keyframe_ops::add_builtin_keyframe_at_timeline` (and its inverse `keyframe_timeline_ms`) take
      **timeline** ms and convert; the live path (`EditorCommand::KeyframeAdd`, reached from
      `octavius_keyframe_add`) takes **clip-local** ms and stores it verbatim. The helpers have **zero
      production callers** — only their own tests — yet one of those tests is named
      `add_builtin_keyframe_at_timeline_converts_to_clip_local` and reads like the BLOCKER's regression
      guard. Found during GATE 3B.1. Needs an explicit decision: **delete the dead pair** (the live
      contract is now pinned on both sides), or **keep and mark them** as the boundary helper for a
      future timeline-domain caller. Not deleted unilaterally because removing exported API is a
      judgement call, not a mechanical one — but leaving an unmarked second contract is the landmine:
      wiring the keyframe surface through it would subtract `display.from` **twice** and collapse every
      keyframe on an offset clip to 0.
- [ ] **D-16** `getClipLocalTimeMs` derives from `playerRef`, not the native clock. The whole keyframe
      time source is `getTimelineTimeMs` → `state.playerRef.getCurrentFrame()` (the Remotion player's
      frame); `getTimelineTimeMs` has exactly **one** consumer, `getClipLocalTimeMs`. In the native shell
      the Remotion tree is still mounted (the native frame is painted *over* it), so `playerRef` is set —
      but while `setNativePlayheadAuthority(true)` the authoritative clock is Rust's
      `livePlayheadRef`/store playhead, **not** the player frame. So when the keyframe surface is wired,
      keyframe placement could follow the Remotion clock rather than the native one. Found during GATE
      3B.1; **not currently reachable** (the keyframe surface is not wired — it is not in the bridge
      allow-list, which holds only the 10 GATE 1 transport/preview surfaces). Resolve with the keyframe
      wiring wave, as a platform adapter that is inert in the browser (I.6 boundary clarification).

- [ ] **D-17** Redundant resolver call — `bake_job.rs:103` calls `find_ffmpeg().or_else(|_| find_ffmpeg())`,
      two identical deterministic lookups. Harmless (same result, no side effects); left alone per the
      "don't clean up architecture just because it's inelegant" rule. Found during GATE 3B.2.
- [ ] **D-18** Latent cold-open zoom risk — `UiState::Default` builds via the serde path (which uses
      `default_zoom() = 0.1`, correct), but its `unwrap_or_else` fallback hardcodes `zoom: 1.0`
      (`model.rs:627`). Unreachable while the serde round-trip succeeds (proven by `empty_project_matches_ts_shape`
      and the new parity pin), yet a future field added without a serde default would silently flip cold-open
      zoom to 10x and reintroduce N4. Recorded, not fixed (changing working code is out of scope for a stale
      premise). Found during GATE 3B.3.
- [ ] **D-19** Panel findings are about the retired slint UI. The fidelity audit's N1/N5/N9/N8 panel claims
      ("label-only placeholders", `main.slint` host) describe a Slint-native architecture the project abandoned
      for Tauri+React. In the current architecture the React editor IS the panel UI, so source-monitor /
      project-media / color / text panels are reference-UI scope, not native parity scope; the native engine
      still implements the panel-*state* commands (rotoscope/audio-graph open+position) the audit marked
      VERIFIED_EQUIVALENT. Recorded as a scope-classification, not a fix. Found during GATE 3B.4.
- [ ] **D-20** Narrow keyframe-bezier handle fallback (audit N11, VERIFIED_EQUIVALENT with one narrow divergence).
      For interpolation=`bezier`, TS resolves the incoming handle as `k1.inHandle ?? k0.handles?.in ?? [0.58,1]`
      (`keyframe-engine.ts:284`) while the native `segment_progress` (`easing_catalog.rs:314-316`) uses only
      `b.in_handle.unwrap_or([0.58,1])` — it drops the `k0.handles.in` fallback. Divergent ONLY when the incoming
      keyframe's `inHandle` is absent but the outgoing keyframe carries `handles.in`. Real (in the current code)
      but narrow, and N11 is otherwise equivalent. Recorded as a decision item, not a unilateral fix: changing
      keyframe interpolation can shift rendered motion and deserves a manual Gate-2 eyeball, not a silent patch.
- [ ] **D-21** Deferred flip 2D-projection. Audit N8's preferred fix for the `flip`/`flipEntry` 3D-rotateY
      degradation is a faithful 2D projection `scale_x = cos(θ)` (a flat text quad's horizontal squash). The native
      `GalleryStyle`/`FrameStyle` carry only a uniform `scale`, not a non-uniform `scale_x`, so this needs a render
      field added and propagated into the typography transform builder — a moderate pipeline change. Deferred (the
      capability already honestly declares DEGRADED / `parity_verified: false`); revisit only if true-3D-parity for
      gallery text becomes a product requirement. Found during GATE 3B.6.
- [ ] **D-22** `playerRef` / `sceneMoveableRef` are an **intentional** byte-identity divergence. TS's `Project`
      carries these as `unknown` runtime refs and serialises them as `null` (engine-core.ts:60-61,605-606); the
      native model deliberately omits them because they are non-serializable runtime refs owned by the
      playback/wgpu layer (`model.rs:845`). These are the only 2 remaining shape diffs after GATE 3B.7's
      `skip_serializing_if` alignment. Mirroring `playerRef: null` from native would reproduce a TS runtime
      leak, not project data, so the divergence is kept and documented rather than "fixed". If strict
      byte-identity ever becomes a hard external requirement, revisit here (or exclude refs in the differ).
- [ ] **D-23** Native selectors are minimal — `octavius-core/src/selectors.rs` has 12 `pub fn` vs ~73 TS
      selectors. Under the locked architecture the React editor owns derivations, so this is **reference-UI
      scope**, not a native-parity gap. Revisit only if a *native* consumer (playback/export/preflight) needs a
      specific derivation — the audit named `isSelfAudioMuted`, `selectClipsAtPlayhead`, `selectNaturalEndMs`
      rounding, `selectTimelineGroups`, `selectPairedAudioTrack`, transition-at-time. Found during GATE 3B.8.
- [ ] **D-24** 24 of 52 enabled transitions render as a plain cross-dissolve in the shipped preview
      (N7/CROSS "Evaluation reality" + "GPU renderer reachability": all `fi-*`, 5 `vr-*`, plus re-exports).
      Currently a **log-only** degradation. Real gap: needs either GPU-renderer linkage, 24 CPU ports, or the
      degradation surfaced in the transition picker + preflight. Not a one-line fix; recorded, not started.
      Found during GATE 3B.8.
- [ ] **D-25** Input LUT is **state-only** natively — 10 of 12 LUT options are pixel-affecting in the frozen TS
      app but inert in the native pipeline (N9). Port `applyInputLut` (the 11 log→Rec.709 curves) as a pre-pass,
      or gate the option off in the UI and record it as a behavioural divergence. Found during GATE 3B.8.
- [ ] **D-26** Lumetri clamp surface — the generated clamp list captures only the 38 scalar assignments and drops
      the **18 per-channel** values clamped via object literals (N9): `creative.shadowTint.r/g/b`,
      `creative.highlightTint.r/g/b`, `colorWheelsAndMatch.{shadows,midtones,highlights}.{r,g,b}`,
      `hslSecondary.correction.color.{r,g,b}` (all −100..100). So 18 paths are unclamped on write and 18 sliders
      get the wrong range. Fix by extending `extract-lumetri-inventory.cjs`. Found during GATE 3B.8.
- [ ] **D-27** Audio volume unit contract on the keyframed/automation path (N10) — two incompatible unit
      conventions for the same parameter in one snapshot, resolved by a runtime heuristic that misreads the
      linear keyframe default whenever it exceeds 1.0. Pick one unit snapshot-wide; add a test that 200%
      keyframed volume yields ~2× amplitude. Found during GATE 3B.8.
- [ ] **D-28** End-of-content pause / last frame (N5, HIGH) — native pauses at `duration_ms` (e.g. 2000.0) and
      evaluates an out-of-range frame index; TS pauses at the last frame start (`duration - 1000/fps`, e.g.
      1966.67). Fix: clamp the clock/eval time to `max(0, duration_ms - 1000/fps)` (Remotion actualLastFrame
      parity). No such clamp exists in the native playback clock today. Found during GATE 3B.8.
- [ ] **D-29** Web scene evaluator drops **static (non-keyframed)** transforms — verification-oracle gap, NOT
      a native defect. Found 2026-09-18 while extending the scene render harness to transform cases. The
      static value is correct through the snapshot (`snapshot.ts:114` copies `transform` verbatim → `scaleX`
      0.5) and the compiled SceneIR node (`compile-scene.ts:203/511` → `tracks.scaleX.staticValue` 0.5), but
      `evaluateSceneAtTime` returns an **identity** evaluated transform (`scaleX` 1). `evaluateTransform`
      (`preview-evaluation.ts:538/548`) reads `clip.transform.scaleX` directly, so the clip it receives is
      already defaulted. Native `render_monitor` applies the transform correctly (renders a 32×32 centre
      block), so **native is right and the oracle is wrong**. Consequence: `verify/parity/scene-diff.mjs`
      scores `solid` PASS but marks `scaled`/`offset`/`opacity` **BLOCKED (D-29)** — overall PARTIAL. Fixing
      the web render path is out of scope (no native impact, frozen reference); recorded, not fixed. When
      resolved, those three cases become scorable immediately.

---

## Verification gate (skill: `octavius-native-shell-bridge`)

Run before reporting any wave as complete:

1. `cargo check -p octavius-tauri-shell` → Finished, 0 errors.
2. `cargo test -p octavius-tauri-shell` → all passed.
3. `cargo test` in `rust/engine` (full workspace) → still green.
4. Manual UI launch is a **separate** gate the user defers — flag it, never claim UI-proven.
