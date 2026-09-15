# Cycle 03 — N2 batch 1 (2026-09-15)

## Done
- primitives.slint rebuilt TS-exact (13 controls, each geometry comment cites
  its TS class source); kit self-test row inside MainWindow instantiates every
  primitive (invisible 0×0) → tree-shake-safe compile+layout gate.
- toolbars.slint TS colors (rail active gradient #25252D→#1D1D23 +
  rgba(180,150,255,.35) ring; media #1B1B22 buttons; meter gradients).
- notices.slint TS-exact (card 340/popover/border/h-7 buttons/backdrop rules).
- theme.slint from globals.css (tokens + studio-panel + tabbar gradients).
- ui_tokens.rs: numeric contract (button/input/checkbox/switch/slider/tabs/
  tooltip/dialog/notice/toolbars/navbar/meters/breakpoints/colors) + tests.
- colorpicker.rs: ALL 13 utils + helpers.ts + constants (DEFAULT_COLORS 24,
  RADIALS_POS 9) + tinycolor-min parse/format + validGradient + indexActiveTag.
  Test-caught subtleties: alpha-value branch order, onlyDigits(3-then-strip),
  onlyLatins(7), hex8 alpha round, rgbaToHex pad, gradient position /100².

## Verification
- cargo test --workspace: 62 green (35 app incl 14 colorpicker + 9 kit gate,
  16 core, media, playback, bin).
- Runtime: shell unchanged (kit row invisible; measured parity holds).
- video-editor/ git-clean (frozen).

## Next (N2 remaining)
N2-ICONS (Lucide vectors from shared/icons.tsx + octavius-icons.tsx +
lucide imports), color-picker visual UI (board/alpha/ribbon/gradient
markers + solid/gradient tabs panels + colorpicker.css→tokens), ui batch 2
(dropdown/popover/select/scroll/resizable/drawer/accordion/textarea/toggle*/
sonner/avatar/card/copy-button/…), shared/drag-data payloads, uploads.tsx.
