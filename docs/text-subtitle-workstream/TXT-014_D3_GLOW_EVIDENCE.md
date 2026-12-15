# TXT-014 — D3 Glow Evidence (measured vs predicted)

Evidence-only investigation. **No glow formula, preset, fixture or renderer
code was changed.** Formulas were frozen at identity `d2c7253117e1`
(BUILD_ID `0PiHoUjwH60e_rjvZlhTD`, HEAD `1b45ba323787`); source reads below
are predictions, browser captures/computed styles are measurements, and
native/export pixels are **NOT TESTED**.

## Question

TXT-011 D3 asserted a glow-stack split from code traces alone. This slice
tests whether the split produces measurably different output on the same
fixture, and whether any surface fails to paint glow at all.

## Source-level predictions (frozen formulas)

| Surface | Formula (local CSS px) | Source |
|---|---|---|
| Dock `CaptionPreview` (captions) | `r = min(blur,14)*intensity + spread`, passes `r`, `r*0.4` | `panels/caption-preview.tsx:327-331` (global), `:307-310` (per-word) |
| Player resolver → animation cards | `r = blur*intensity + spread` (no clamp), passes `r`, `r*0.5` | `player/styles/part_01.ts:234-237`; cards via `panels/utils/animation-preview-style.ts:54-70` |
| Rust IR, caption clips | `min(blur,14)*intensity + spread`, entries `r`, `r*0.4`, amount=opacity | `text_render_ir/builder.rs:714,723` |
| Rust IR, plain-text clips | `blur*intensity + spread`, entries `r`, `r*0.5` | `builder.rs:714,723` |

Rust rasterises each IR entry as an independent gaussian
(`sigma = radius*scale/2`, `text_renderer/word_run.rs` per TXT-011 map) —
pixel outcome **NOT TESTED** (no native session).

## Fixture (single discriminating family)

One caption clip seeded in-session (persisted-state read-back verified after
every reload): text `"I"`, Inter 400, `fontSize 80`, fill `#FFFFFF`, box
background off, no stroke/shadow/legacy glow keys. One glow layer,
`color #FF0000` (red channel = glow proxy outside the white glyph):

| Fixture | blur | intensity | spread | opacity | Predicted dock/Rust-caption | Predicted player/Rust-plain |
|---|---|---|---|---|---|---|
| F-G1 | 30 | 2.0 | 6 | 0.7 | 34 / 13.6 | 66 / 33 |
| F-G2 | 8 | 1.0 | 0 | 1.0 | 8 / 3.2 | 8 / 4.0 |

F-G1 discriminates the 14-clamp (34 vs 66). F-G2 sits below the clamp and
isolates the secondary factor (×0.4 vs ×0.5).

## Capture conditions

- Production build (Next `:3100`), headless Edge 159.0.4402.55 via CDP,
  viewport 1600×1000, `deviceScaleFactor 1`. Same session recipe as
  TXT-001/TXT-012 (CDP browser-input pipeline; desktop physical OS pointer
  inaccessible in this environment — stated limitation, not OS-pointer
  evidence).
- Dock surface: Subtitle panel → Edit tab → `CaptionPreview` word span.
  Its panel `fitScale` transform visually scales the 80px local font to a
  ~21px cap-height glyph (glow radii are in local px and scale with it).
- Cards surface: Subtitle panel → Animations tab. Cards auto-play RAF
  animations; captures marked *settled* waited 6.5s so non-loop cards stop
  at progress=1 (verified: identical rects + `opacity 1` across two probes
  800ms apart). Unsettled first-pass card captures are superseded (below).
- Pixel method: horizontal scanline through the glyph stem mid-height,
  red channel minus ring background, 3px smoothing; distances d50/d25/d10
  = first crossing below 50%/25%/10% of peak. Dock profiles mask the blue
  selected-word border pixels. Glyph sizes are small (dock cap 21px,
  cards cap ~10px), so near-field (d50) resolution is coarse — tails and
  presence/absence are the reliable discriminators.

## Measured: applied style stacks (DOM computed `text-shadow`)

Direct browser observation of what each surface actually applies (local px):

| Fixture | Dock (observed) | Cards/player (observed) |
|---|---|---|
| F-G1 | `rgba(255,0,0,0.7) 34px, 13.6px` | `rgba(255,0,0,0.7) 66px, 33px` |
| F-G2 | `rgb(255,0,0) 8px, 3.2px` | `rgb(255,0,0) 8px, 4px` |

Both match their source predictions exactly — the split is in the applied
styles, not merely in unread code.

## Measured: pixels

| Fixture / surface | Peak red (above bg) | d50 | d25 | d10 (tail extent) | Reading |
|---|---|---|---|---|---|
| F-G1 dock (cap 21px) | +20 | 5px | 6px | **20px** | Faint halo present; long low tail |
| F-G2 dock (cap 21px) | +32 | 5px | 5px | **6px** | Stronger peak, tail ends ~3× sooner |
| F-G1 cards settled (cap 10px) | **+1 (none)** | — | — | — | **No measurable glow painted** |
| F-G2 cards settled (cap 10px) | +28 | 4px | 5.5px | 8px | Glow present, matches 8px radius |

Dock F-G1 vs F-G2: identical d50 (near-field saturated by AA/second pass at
these glyph sizes) but the tail differs decisively (d10 20px vs 6px),
consistent with local radii 34 vs 8 under the panel fitScale transform.
Peak intensity inverts (F-G2 higher) because opacity 1.0 vs 0.7 and energy
concentration at small radius — peak alone must not be read as radius.

### Browser probe (mechanism for the F-G1 cards result)

Synthetic spans on black (`D3-browserprobe.png`), same stacks:

| Span | Peak red | d50 | d10 |
|---|---|---|---|
| 13px, 66/33 @0.7 | **1 (none)** | — | — |
| 13px, 8/4 @1.0 | 39 | 4px | 8px |
| 80px, 66/33 @0.7 | 38 | 21px | 47px |
| 80px, 8/4 @1.0 | 114 | 4px | 8px |

Headless Edge/Chromium in this environment does **not paint** a 66px
text-shadow blur on 13px text (computed style still reports the stack),
while the identical stack paints broadly on 80px text. Cards render at
13px (`animPreviewFontSizePx`, 80×0.16), so the player-resolver's F-G1 glow
is invisible in cards even though its computed stack is 66/33. This is
measured browser behaviour, not a card-code suppression (the synthetic
span reproduces it with no card ancestry).

## Verdict on D3

**Confirmed as a real output difference, stronger than the code trace
suggested:**

1. Dock and player/card apply different radii for the same fixture
   (F-G1: 34/13.6 vs 66/33 — observed in DOM, not just predicted).
2. At clip scale the player radius would paint a much broader glow
   (probe 80px: d10 47px for 66px stack vs dock-local 34px stack tail).
3. At card tile scale (13px) the player F-G1 glow vanishes entirely in
   this browser — card previews can show *no* glow where dock/export show
   a wide one. Any future parity fix must decide card intent explicitly
   (scale radius to tile, clamp, or accept invisibility); silently
   mirroring the resolver formula into cards does not create visible parity.
4. F-G2's secondary-factor split (×0.4 vs ×0.5) is confirmed in applied
   stacks (3.2px vs 4px) but is **below pixel resolution** at both glyph
   sizes measured (d50 identical; tails dominated by the primary pass).
   Not claimed as pixel-proven.
5. Rust caption/plain IR radii remain **predictions** (`builder.rs:714,723`
   mirror dock/player respectively). Native preview and export pixels:
   **NOT TESTED** — no native session was run for this slice, and golden
   frames carry no disabled/extreme-blur glow fixture.

No formula change is recommended by this slice alone. The correction
decision (which surface is canonical, and tile-scale handling per finding
3) belongs to a separately authorised implementation slice with its own
screenshots at clip scale.

## Captures (evidence/)

| File | Surface | SHA-256 |
|---|---|---|
| `D3-FG1-dock.png` | Dock F-G1 | `21FB350D9A266668F7026B99DEEC46C8241DA21DADB8A1872BB22FDE9E1D854D` |
| `D3-FG2-dock.png` | Dock F-G2 | `C4AF68135AC73538A65B49E7652DA475C1F303A6931F89DE74B45494008E08E0` |
| `D3-FG1-cards-settled.png` | Cards F-G1 settled | `07EF4187139C912E9AFBA34BF27E132A9E748C3621C0CFA5E553266FDAC8ABBA` |
| `D3-FG2-cards-settled.png` | Cards F-G2 settled | `0C19C9E69113EEC97505B2DBF1168D4CBC9F836734F2D2B0420FF5C37185B167` |
| `D3-browserprobe.png` | Synthetic span probe | `846AF9D10B4DE07BAA3793721874A75134991F029C0F10189506761EBAC8FF82` |
| `D3-FG1-cards.png`, `D3-FG2-cards.png` | Cards, unsettled first pass | superseded by settled captures (animation phase arbitrary) |

Reproduction: seed the fixture clip in persisted state, verify read-back
after reload (editor autosave can overwrite a seed written immediately
before navigation — retry until read-back matches), open Subtitle panel,
capture Edit tab (dock) and Animations tab after ≥6.5s settle (cards) at
1600×1000 DSF 1, read computed `text-shadow` on the word span, then scan
the stem mid-row red channel as described.
