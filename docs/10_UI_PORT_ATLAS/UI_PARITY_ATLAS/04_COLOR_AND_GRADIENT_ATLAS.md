# 04 — COLOR AND GRADIENT ATLAS (React → GPUI parity)

Documentation only. No source files were modified. Every claim below carries a
`file:line` citation. Where a research document disagrees with the live source,
**the source wins** (explicit conflicts are called out in §2.5).

## 0. Sources and method

| Source | Role |
|---|---|
| `apps/editor-ui/src/app/globals.css` (1007 lines) | CSS token definitions, component overrides, scrollbar/cursor rules |
| `apps/editor-ui/src/components/color-picker/colorpicker.css` (147 lines) | The only other CSS file under `apps/editor-ui/src` (glob `**/*.css`) |
| `apps/editor-ui/src/components/color-picker/constants.ts`, `gradient-panel/*`, `color-panel/*`, `utils/*` | Literal gradient strings used by the colour picker |
| `apps/editor-ui/src/features/editor/**/*.tsx` (grep-verified) | Inline colour/gradient overrides and `--peg-delay` styles |
| `apps/native-gpui/src/design_tokens.rs` | GPUI-side token constants (verbatim CSS copies, per its header) |
| `apps/native-gpui/src/geometry.rs` | Expansion geometry constants (mirrors motion source) |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/05_SCOPES.md`, `06_ANIMATIONS.md`, `07_CONTROLS.md`, `08_MENUS_TOOLBARS.md` | Source-derived per-component colour inventory |
| `docs/10_UI_PORT_ATLAS/all-about-front-end/ALL_ABOUT_FRONTEND.md` | Geometry/colour master; z-index map |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/19_FRONTEND_MIND_MAP.md`, `14_VISUAL_PARITY_PROGRESS.md`, `PROGRESS_LOG.md` | GPUI 0.2.2 traps and honest parity limits |

No `tailwind.config.*` exists under `apps/editor-ui` (glob returned no files), and no
compiled CSS exists under `apps/editor-ui/out/_next/static/css/` in this checkout.
Tailwind v4 is imported at `apps/editor-ui/src/app/globals.css:1` with `tw-animate-css`
at `:2`; all theme tokens therefore live in CSS, not a JS config.

---

## 1. Complete token table

### 1.1 Core theme tokens — `:root` (`globals.css:96-170`, repeated in `.dark` at `:200-256`)

| Token | Exact value | Semantic role | Definition / where used |
|---|---|---|---|
| `--background` | `#101014` | App / body background | `globals.css:117`, `:202`; `body` at `:264`; `.studio-shell` at `:531`; `.pc-app-bg` at `:301` |
| `--foreground` | `#E6E6EC` | Primary text on dark surfaces | `globals.css:118`, `:203`; `body` at `:264` |
| `--card` | `#17171C` | Panel / card surface | `globals.css:119`, `:204`; `.studio-panel` at `:538` |
| `--card-foreground` | `#E6E6EC` | Text on card | `globals.css:120`, `:205` |
| `--popover` | `#202027` | Popover / menu / input surface | `globals.css:121`, `:206`; menus `08_MENUS_TOOLBARS.md:228` |
| `--popover-foreground` | `#E6E6EC` | Text on popover | `globals.css:122`, `:207` |
| `--primary` | `#A78BFA` | Violet accent (buttons, rings, active tabs, charts) | `globals.css:123`, `:208`; primary button `:320` |
| `--primary-foreground` | `#1B1430` | Text on violet accent | `globals.css:124`, `:209`; primary button `:321` |
| `--secondary` | `#1E1E26` | Secondary surface | `globals.css:125`, `:210` |
| `--secondary-foreground` | `#E6E6EC` | Text on secondary | `globals.css:126`, `:211` |
| `--muted` | `#1B1B21` | Muted surface / slider track base | `globals.css:127`, `:212`; `.studio-tabbar` `:546` |
| `--muted-foreground` | `#9999A6` | Secondary text / ghost labels | `globals.css:128`, `:213`; ghost button `:354` |
| `--accent` | `#292932` | Hover surface | `globals.css:129`, `:214`; secondary/outline hover `:341`, `:351` |
| `--accent-foreground` | `#E6E6EC` | Text on accent surface | `globals.css:130`, `:215` |
| `--destructive` | `#ff6b61` | Destructive / error | `globals.css:131`, `:216` |
| `--destructive-foreground` | `#fff4f2` | Text on destructive | `globals.css:132` **and duplicate** `:149`, `:217`, `:234` |
| `--border` | `#34343E` | Default border | `globals.css:133`, `:218`; universal `* { @apply border-border }` `:261` |
| `--input` | `#202027` | Input / select background | `globals.css:134`, `:219`; `:365` |
| `--ring` | `#A78BFA` | Focus ring | `globals.css:135`, `:220`; universal outline ring `:261` |
| `--chart-1` | `#A78BFA` | Chart series 1 (accent violet) | `globals.css:136`, `:221` |
| `--chart-2` | `#7C5CFF` | Chart series 2 (deep violet) | `globals.css:137`, `:222` |
| `--chart-3` | `#54E3A8` | Chart series 3 (green) | `globals.css:138`, `:223` |
| `--chart-4` | `#ff6b61` | Chart series 4 (error red) | `globals.css:139`, `:224` |
| `--chart-5` | `#d2c4b3` | Chart series 5 (sand) | `globals.css:140`, `:225` |
| `--sidebar` | `#14141A` | Sidebar surface | `globals.css:141`, `:226` |
| `--sidebar-foreground` | `#E6E6EC` | Sidebar text | `globals.css:142`, `:227` |
| `--sidebar-primary` | `#A78BFA` | Sidebar accent | `globals.css:143`, `:228` |
| `--sidebar-primary-foreground` | `#1B1430` | Text on sidebar accent | `globals.css:144`, `:229` |
| `--sidebar-accent` | `#202027` | Sidebar hover surface | `globals.css:145`, `:230` |
| `--sidebar-accent-foreground` | `#E6E6EC` | Text on sidebar hover | `globals.css:146`, `:231` |
| `--sidebar-border` | `#34343E` | Sidebar border | `globals.css:147`, `:232` |
| `--sidebar-ring` | `#A78BFA` | Sidebar focus ring | `globals.css:148`, `:233` |
| `--shadow-color` | `#000000` | Shadow base colour | `globals.css:153`, `:239` |
| `--shadow-opacity` | `0.4` | Shadow alpha | `globals.css:154`, `:240` |
| `--card-track` / `--color-track` | `#202027` | Track surface alias (theme alias at `:87`) | `globals.css:170`, `:256`, `:87` |
| `--radius`, `--font-*`, `--shadow-*`, `--tracking-*`, `--spacing` | non-colour | See `globals.css:97-169` / `:235-255` | — |

### 1.2 `@theme inline` colour aliases (`globals.css:11-91`)

`--color-background`, `--color-foreground`, `--color-background-subtle`, `--color-sidebar-*`,
`--color-chart-1..5`, `--color-ring`, `--color-input`, `--color-border`, `--color-destructive`,
`--color-accent*`, `--color-muted*`, `--color-secondary*`, `--color-primary*`, `--color-popover*`,
`--color-card*`, `--color-destructive-foreground` (`:85`), `--color-shadow-color` (`:84`) and
`--color-track` (`:87`) are aliases of §1.1 tokens (`globals.css:13-45,84-87`); they carry no
new values.

The lime ramp is declared directly in Oklch (not hex), and is the only non-hex/rgba colour
token family in the theme:

| Token | Exact value | Source |
|---|---|---|
| `--color-lime-50` … `--color-lime-950` | `oklch(98.6% 0.031 120.757)`, `oklch(96.7% 0.067 122.328)`, `oklch(93.8% 0.127 124.321)`, `oklch(89.7% 0.196 126.665)`, `oklch(84.1% 0.238 128.85)`, `oklch(76.8% 0.233 130.85)`, `oklch(64.8% 0.2 131.684)`, `oklch(53.2% 0.157 131.589)`, `oklch(45.3% 0.124 130.933)`, `oklch(40.5% 0.101 131.063)`, `oklch(27.4% 0.072 132.109)` | `globals.css:46-56` |

### 1.3 Octavius custom semantic tokens (`globals.css:172-197`)

| Token | Exact value | Semantic role | Source / usage |
|---|---|---|---|
| `--pc-bg-base` | `#101014` | Base background | `globals.css:173` |
| `--pc-bg-deep` | `#0E0E12` | Deeper stage / preview scratch | `globals.css:174` |
| `--pc-bg-elevated` | `#17171C` | Raised surface | `globals.css:175` |
| `--pc-surface-1` | `#17171C` | Surface tier 1 | `globals.css:176`; utility `:557` |
| `--pc-surface-2` | `#1D1D24` | Surface tier 2 | `globals.css:177`; utility `:558` |
| `--pc-surface-3` | `#202027` | Surface tier 3 | `globals.css:178`; utility `:559` |
| `--pc-surface-hover` | `#292932` | Hover surface | `globals.css:179` |
| `--pc-border` | `#34343E` | Border | `globals.css:180`; utility `:564` |
| `--pc-border-strong` | `#3F3F4B` | Strong border / hover border | `globals.css:181`; utility `:565`; button hover `:342`, `:351` |
| `--pc-text-primary` | `#E6E6EC` | Primary text | `globals.css:182`; utility `:560`; headings `:287` |
| `--pc-text-secondary` | `#9999A6` | Secondary text | `globals.css:183`; utility `:561` |
| `--pc-text-muted` | `#6E6E79` | Placeholder / inactive | `globals.css:184`; utility `:562`; placeholder `:382` |
| `--pc-accent` | `#A78BFA` | Accent (text utility) | `globals.css:185`; utility `:563` |
| `--pc-accent-strong` | `#B4A0FB` | Accent hover | `globals.css:186`; primary button hover `:326`, download hover `:584` |
| `--pc-accent-soft` | `#C4B5FD` | Accent soft text | `globals.css:187` |
| `--pc-accent-deep` | `#7C5CFF` | Accent deep | `globals.css:188`; matches `--chart-2` `:137` |
| `--pc-accent-glow` | `rgba(167, 139, 250, 0.16)` | Accent halo | `globals.css:189` |
| `--pc-slider-track` | `#34343E` | Slider track | `globals.css:190`; `:423` |
| `--pc-clip-video` | `#8B6FE8` | Video clip fill | `globals.css:191` |
| `--pc-clip-audio` | `#5B7290` | Audio clip fill | `globals.css:192` |
| `--pc-playhead` | `#EF4444` | Playhead red | `globals.css:193`; `ALL_ABOUT_FRONTEND.md:367` |
| `--pc-inset-highlight` | `rgba(255, 255, 255, 0.02)` | Inset highlight | `globals.css:194`; utility `:566-568` uses `0.03` |
| `--pc-shadow` | `0 2px 10px rgba(0, 0, 0, 0.3)` | Medium shadow | `globals.css:195`; utility `:569` |
| `--pc-shadow-soft` | `0 1px 4px rgba(0, 0, 0, 0.25)` | Soft shadow | `globals.css:196`; utility `:570` |
| `--pc-shadow-strong` | `0 8px 28px rgba(0, 0, 0, 0.5)` | Strong shadow | `globals.css:197`; utility `:571` |

Shadow tokens in `:root` (all use `hsl(0 0% 0% / 0.4)` / `/0.5`):
`--shadow-2xs` … `--shadow-2xl` at `globals.css:161-168` (repeated `:247-254`).

### 1.4 GPUI token constants (`apps/native-gpui/src/design_tokens.rs`)

Header rule: "Values are copied verbatim from `apps/editor-ui/src/app/globals.css`. No panel
module may contain a raw hex colour" (`design_tokens.rs:1-3`). All constructors use
`gpui::rgb(HEX)` (`:42-113`), which is opaque — see §5.

| Constant | Exact hex | Role / where used | Source |
|---|---|---|---|
| `BACKGROUND_HEX` | `0x101014` | app background | `:7`, test `:128` |
| `FOREGROUND_HEX` | `0xE6E6EC` | primary text | `:8`, `:129` |
| `MUTED_FOREGROUND_HEX` | `0x9999A6` | muted text | `:9`, `:130` |
| `CARD_HEX` | `0x17171C` | card surface | `:10`, `:131` |
| `POPOVER_HEX` | `0x202027` | popover surface | `:11`, `:132` |
| `SECONDARY_HEX` | `0x1E1E26` | secondary surface | `:12`, `:133` |
| `MUTED_HEX` | `0x1B1B21` | muted surface | `:13`, `:134` |
| `BORDER_HEX` | `0x34343E` | border | `:14`, `:135` |
| `INPUT_HEX` | `0x202027` | input surface | `:15`, `:136` |
| `PRIMARY_HEX` | `0xA78BFA` | accent | `:16`, `:137` |
| `DESTRUCTIVE_HEX` | `0xff6b61` | error | `:17`, `:138` |
| `ACCENT_DEEP_HEX` | `0x7C5CFF` | deep accent | `:18`, `:139` |
| `PLAYHEAD_HEX` | `0xEF4444` | playhead | `:19`, `:140` |
| `STAGE_HEX` | `0x0A0A0D` | video stage / ruler surface | `:20-21`, `:141` |
| `PANEL_MUTED_HEX` | `0x141419` | timeline chrome / tool rail | `:22-23`, `:142` |
| `MUTED_DIM_HEX` | `0x6E6E79` | placeholders / inactive labels | `:24-25`, `:143` |
| `TOOL_ICON_HEX` | `0x9A9AA3` | inactive toolbar icons | `:26-27`, `:144` |
| `TOOL_BUTTON_BG_HEX` | `0x1B1B22` | media-toolbar button | `:28-29`, `:145` |
| `MEDIA_TOOLBAR_HEX` | `0x0D0E0F` | media-toolbar bar (`bg-[#0d0e0f]/95`) | `:30-31`, `:146` |
| `TIMELINE_SURFACE_HEX` | `0x0B0C0C` | timeline (`bg-[#0b0c0c]`) | `:32-33`, `:147` |
| `RULER_LABEL_HEX` | `0xB9B9C4` | ruler labels | `:34-35`, `:148` |
| `SCOPES_BG_HEX` | `0x111214` | Video Scopes window | `:36-37`, `:149` |
| `EXPORT_BG_HEX` | `0xA78BFA` | Export button bg | `:38-39`, `:150` |
| `EXPORT_TEXT_HEX` | `0x1B1430` | Export button text | `:38-40`, `:151` |

Non-colour constants: `CONTROL_TEXT_PX = 11`, `INPUT_TEXT_PX = 12`,
`PANEL_RADIUS_PX = 8` (`design_tokens.rs:115-120`, tests `:154-159`).

---

## 2. Colour roles and per-component overrides

### 2.1 Background / surface

| Surface | Hex / rgba | Source |
|---|---|---|
| App background / shell | `#101014` | `globals.css:117,301,531`; `ALL_ABOUT_FRONTEND.md:108` |
| Deep stage / scopes inner | `#0E0E12`; `#0D0E10`; `#07080c` | `globals.css:174`; `05_SCOPES.md:374,470,478` |
| Navbar / card surface | `#17171C` | `globals.css:119,538`; `ALL_ABOUT_FRONTEND.md:211` |
| Popover / menu / input | `#202027` | `globals.css:121,134,365`; `ALL_ABOUT_FRONTEND.md:492` |
| Muted panel / tool rail | `#141419` | `globals.css:542`; `design_tokens.rs:23`; `ALL_ABOUT_FRONTEND.md:344` |
| Sidebar / export popover | `#14141A` | `globals.css:141`; `ALL_ABOUT_FRONTEND.md:539` |
| Studio tabbar / floating shell | `#1B1B21` / `#18181D` | `globals.css:546`; `06_ANIMATIONS.md:332` |
| Media toolbar bar / button | `#0d0e0f`/95, `#1B1B22` | `08_MENUS_TOOLBARS.md:686,679`; `design_tokens.rs:29,31` |
| Timeline surface | `#0b0c0c` | `design_tokens.rs:33` |
| Video Scopes window | `#111214` | `05_SCOPES.md:82,86`; `design_tokens.rs:37` |
| FX surfaces | card `#151720`, elevated `#1B1E28`, graph `#0D0E14`, input `#1B1E28`, meterBg `#14151D` | `07_CONTROLS.md:738-740` |
| Color-workspace scope cards | outer `#0a0b10`, header `#12131a`, plot `#07080c` | `05_SCOPES.md:470-478` |

### 2.2 Borders

| Border | Hex / rgba | Source |
|---|---|---|
| Default | `#34343E` | `globals.css:133,261,338,347,366,388`; `ALL_ABOUT_FRONTEND.md:183` |
| Strong / hover | `#3F3F4B` | `globals.css:181,342,351` |
| Muted panel border | `#2E2E37` | `globals.css:543`; `ALL_ABOUT_FRONTEND.md:344` |
| Floating shell / menus | `rgba(255,255,255,0.10)` / `border-white/10` | `06_ANIMATIONS.md:332-334`; `08_MENUS_TOOLBARS.md:228` |
| Menu separators / tool separators | `rgba(255,255,255,0.04)`–`0.06` | `08_MENUS_TOOLBARS.md:62,679,789-790`; `07_CONTROLS.md:430-431` |
| FX borders | card `rgba(231,232,239,0.07)`, secondary `0.045`, field `0.06` | `07_CONTROLS.md:741-743,759-765` |
| Selection rings | `rgba(167,139,250,0.4)` (panel), `0.45` (scopes), `0.35` (gallery card) | `06_ANIMATIONS.md:356,359`; `05_SCOPES.md:92-94`; `06_ANIMATIONS.md:729` |
| Ruler grid | `rgba(255,255,255,0.22/0.10/0.05)` major/medium/minor | `ALL_ABOUT_FRONTEND.md:362`; `05_SCOPES.md:375-376` |

### 2.3 Text

| Text role | Hex / rgba | Source |
|---|---|---|
| Primary | `#E6E6EC` | `globals.css:118,287,337,367` |
| Secondary / muted | `#9999A6` | `globals.css:128,354,404`; `design_tokens.rs:9` |
| Placeholder / disabled-dim | `#6E6E79` | `globals.css:184,382`; `design_tokens.rs:25` |
| Ruler labels | `#B9B9C4` | `design_tokens.rs:35`; `ALL_ABOUT_FRONTEND.md:361` |
| FX label / meta / value / axis / group / disabled | `#A9ACB9`, `#858A99`, `#EDEEF3`, `#767B89`, `#6F7480`, `#565B68` | `07_CONTROLS.md:752-753` |
| Terminal / VCS muted | `#A0A0B0`, `#757582` | `08_MENUS_TOOLBARS.md:122-127` |
| Scope labels | `rgba(255,255,255,0.38)` (shared), `0.35` (card variant) | `05_SCOPES.md:377,499` |

### 2.4 Accent (violet `#A78BFA` family) and state colours

| Accent token / use | Exact value | Source |
|---|---|---|
| `--primary` / `--ring` / `--chart-1` / `--pc-accent` | `#A78BFA` | `globals.css:123,135,136,185` |
| `--pc-accent-strong` (hover) | `#B4A0FB` | `globals.css:186`; `:326,584` |
| `--pc-accent-soft` | `#C4B5FD` | `globals.css:187`; rotary readout `07_CONTROLS.md:706-709` |
| `--pc-accent-deep` / `--chart-2` | `#7C5CFF` | `globals.css:137,188` |
| `--pc-accent-glow` | `rgba(167,139,250,0.16)` | `globals.css:189` |
| Accent translucent steps used by components | `0.08`, `0.10`, `0.12`, `0.15`, `0.16`, `0.28`, `0.3`, `0.35`, `0.4`, `0.45`, `0.5`, `0.55`, `0.6`, `0.7`, `0.85`, `0.9`, `0.95` | `globals.css:357,376,378,376-378`; `07_CONTROLS.md:339-341,743-745`; `06_ANIMATIONS.md:705,729,785,787`; `08_MENUS_TOOLBARS.md:682,742` |
| Active tab underline | `box-shadow: inset 0 -2px 0 #A78BFA` | `globals.css:393-399`; Project tab `border-primary` at `project-panel.tsx:964-978` |
| Video clip / audio clip / playhead | `#8B6FE8`, `#5B7290`, `#EF4444` | `globals.css:191-193`; `ALL_ABOUT_FRONTEND.md:367` |
| Error / destructive | `#ff6b61`, foreground `#fff4f2` | `globals.css:131-132` |
| Success | `#54E3A8` (chart-3), `#34D399` rotary animated dot, `#22c55e` meter/histogram | `globals.css:138`; `07_CONTROLS.md:588-591`; `sidebar-panels.tsx:246` |
| Warning | `#E9B45B` (FX), `#d2c4b3` (chart-5), `bg-amber-400` VCS dot | `07_CONTROLS.md:748`; `globals.css:140`; `08_MENUS_TOOLBARS.md:126` |

**State matrix (source-verified):**

| State | Colour / treatment | Source |
|---|---|---|
| hover, button secondary/outline | bg `#292932`, border `#3F3F4B` | `globals.css:340-343,349-352` |
| hover, ghost button | bg `rgba(255,255,255,0.04)`, text `#E6E6EC` | `globals.css:356-359` |
| hover, tabs trigger | bg `rgba(255,255,255,0.03)`, text `#E6E6EC` | `globals.css:413-416` |
| hover, primary button | bg `#B4A0FB` | `globals.css:325-328` |
| focus, input | border `rgba(167,139,250,0.55)`, shadow `0 0 0 1px rgba(167,139,250,0.3)` | `globals.css:373-379` |
| focus, numeric field | border `rgba(167,139,250,0.55)`, bg `rgba(167,139,250,0.08)` | `07_CONTROLS.md:265-269` |
| focus, interpolation select | border `rgba(167,139,250,0.6)` | `07_CONTROLS.md:476-478` |
| active/selected tab | inset violet underline / `border-primary` | `globals.css:393-399`; `project-panel.tsx:964-978` |
| disabled | `opacity-40/45/50` on native colours; `disabled:text-white/30` numeric | `07_CONTROLS.md:269,342,571`; `components/ui/button.tsx:8` (`disabled:opacity-50` via `buttonVariants`) |
| error/destructive | `#ff6b61`, `hover:bg-destructive/20` | `globals.css:131`; `08_MENUS_TOOLBARS.md:834` |
| success | `#54E3A8` / emerald dot | `globals.css:138`; `08_MENUS_TOOLBARS.md:758` |

### 2.5 Source-over-doc conflict resolved

`07_CONTROLS.md:46` calls the accent hover bright `#C4B2FF`, but the live CSS defines the
accent hover as `--pc-accent-strong: #B4A0FB` (`globals.css:186`) and uses it at
`globals.css:326,584`; `--pc-accent-soft` is `#C4B5FD` (`globals.css:187`). The source
values above are authoritative. Likewise the shell is documented as "flat graphite, no
gradients" (`globals.css:529`) even though gradients exist in the DAW fader and colour
picker (§3) — the comment applies to `.studio-shell` only.

### 2.6 Per-component colour overrides (not theme tokens)

| Component | Exact colours | Source |
|---|---|---|
| DAW fader track | `#101116`, inset `#292C37`, inset shadow `rgba(0,0,0,0.6)` | `globals.css:461-468` |
| DAW fader cap | border `#454A5A`, highlight line `#C9CBD4` | `globals.css:474-497` |
| Volumetric meter | `#22c55e` → `#eab308` → `#ef4444` | `sidebar-panels.tsx:246`; `ALL_ABOUT_FRONTEND.md:605` |
| Volume slider portal | bg `#15151B`, border `rgba(255,255,255,0.09)`, text `#F2F0F5`, track `rgba(255,255,255,0.12)`, unity tick `rgba(255,255,255,0.28)`, thumb `#F2F0F5` | `08_MENUS_TOOLBARS.md:733-744` |
| Media tool button | border `rgba(255,255,255,0.06)`, bg `#1B1B22`, text `#9A9AA3`, hover `#25252D`, active `#292932` + ring `rgba(167,139,250,0.4)` | `08_MENUS_TOOLBARS.md:679-682,794-795` |
| Editing rail | bg `#141419`, border `#2E2E37`, active `#292932` | `08_MENUS_TOOLBARS.md:787-795` |
| Param stopwatch | `text-[#A78BFA] hover:text-[#C4B2FF] bg-[#A78BFA]/10 hover:bg-[#A78BFA]/15`; animated `#A78BFA/60`; off `white/25` | `07_CONTROLS.md:339-342` |
| Rotary knob | radial body `#33343B → #232329 → #141419`, track `rgba(255,255,255,0.08)`, value arc `#A78BFA`, pointer `#E9E9EE`, hub `#0C0C0F`, animated dot `#34D399` | `07_CONTROLS.md:577-591` |
| FX tokens | primary `#A78BFA`, dark `#7448D8`, soft `rgba(167,139,250,0.16)`, signal input `rgba(133,138,153,0.70)`, output `rgba(167,139,250,0.95)`, clipping `#F06C72`, active `#55D6A0`, eqBands `[#A58CFF,#8FA7D9,#9BAE8B,#B99E77,#A98FAE]` | `07_CONTROLS.md:743-757` |
| Audio scope dry/wet | dry `rgba(148,163,184,0.55)`, wet `rgba(34,211,238,0.9)` (cyan — deliberately outside the violet family) | `04_AUDIO_GRAPHS.md:279` (indexed in `docs/10_UI_PORT_ATLAS/gpuui_conversion/`) |
| Scope colours | BG `rgb(13,14,16)`; waveform cloud `rgb(64,228,128)`; parade `rgb(238,82,82)/rgb(82,224,110)/rgb(86,150,244)`; histogram fills `rgba(238,82,82,0.48)`, `rgba(82,224,110,0.48)`, `rgba(86,150,244,0.48)`, `rgba(255,255,255,0.35)` | `05_SCOPES.md:374-396,404,454-457` |
| Vectorscope targets | `#e08a8a`, `#8ad0a0`, `#8aa8e0`, `#66c9c9`, `#d08ad0`, `#d0c88a` | `05_SCOPES.md:428-433` |
| Colour-workspace histogram | `rgba(239,68,68,0.65)/#ef4444`, `rgba(34,197,94,0.55)/#22c55e`, `rgba(37,99,235,0.65)/#3b82f6` | `05_SCOPES.md:559-561` |
| False-color IRE bands | `(239,68,68)`, `(245,158,11)`, `(251,113,133)`, `(34,197,94)`, `(6,182,212)`, `(59,130,246)`, `(126,34,206)` | `05_SCOPES.md:602-610` |
| CIE triangle gradient | `rgba(37,99,235,0.85)` → `rgba(6,182,212,0.85)` → `rgba(34,197,94,0.85)` → `rgba(234,179,8,0.85)` → `rgba(239,68,68,0.85)` | `05_SCOPES.md:587-589` |
| Selection overlay (canvas) | `rgba(0,216,214,0.1)` fill, `rgba(0,216,214,1)` border; guide lines `#00d8d6` @ 0.8 | `globals.css:587-590,613-623,697-707` |
| Export button | bg `#A78BFA`, text `#1B1430`, hover `#B4A0FB`, border `rgba(27,20,48,0.4)` | `08_MENUS_TOOLBARS.md:160-162`; `navbar.tsx:608` |
| Genie host / scrim / close | host transparent+z5; scrim `rgba(0,0,0,0.4)` + 6px blur; close bg `rgba(0,0,0,0.5)` → hover `rgba(167,139,250,0.4)` | `06_ANIMATIONS.md:169,340-344,364`; `resizable-panel-wrapper.tsx:83,131` |

---

## 3. Every gradient

CSS gradients occur only in the DAW fader and the colour picker; the app shell is
explicitly flat (`globals.css:529`). Additional gradients are produced by Tailwind
utilities, inline canvas drawing, and the injected keyframe CSS.

### 3.1 Literal CSS gradient strings

| # | Exact gradient string | Where used | GPUI 0.2.2 approximation |
|---|---|---|---|
| 1 | `linear-gradient(180deg, #3A3E4C 0%, #262A35 55%, #1E222C 100%)` | DAW fader thumb, `globals.css:478` | No direct `Div` gradient; approximate with 3 stacked solid bands (top `#3A3E4C`, mid `#262A35`, bottom `#1E222C`) or a pre-rasterised strip. `14_VISUAL_PARITY_PROGRESS.md:102-103` states gradients are approximated with solid tokens. |
| 2 | `linear-gradient(180deg, #454A5A 0%, #2E323F 55%, #242834 100%)` | DAW fader thumb hover, `globals.css:485` | Same 3-band approximation. |
| 3 | `linear-gradient(0deg, rgb(255, 177, 153) 0%, rgb(255, 8, 68) 100%)` | colour-picker preset, `components/color-picker/constants.ts:14` | Solid accent or generated image; picker is a data surface, not chrome. |
| 4 | `linear-gradient(270deg, rgb(251, 171, 126) 8.00%, rgb(247, 206, 104) 92.00%)` | `constants.ts:15` | As above. |
| 5 | `linear-gradient(315deg, rgb(150, 230, 161) 8.00%, rgb(212, 252, 121) 92.00%)` | `constants.ts:16` | As above. |
| 6 | `linear-gradient(to left, rgb(249, 240, 71) 0%, rgb(15, 216, 80) 100%)` | `constants.ts:17` | As above. |
| 7 | `linear-gradient(315deg, rgb(194, 233, 251) 8.00%, rgb(161, 196, 253) 92.00%)` | `constants.ts:18` | As above. |
| 8 | `linear-gradient(0deg, rgb(0, 198, 251) 0%, rgb(0, 91, 234) 100%)` | `constants.ts:19` | As above. |
| 9 | `linear-gradient(0deg, rgb(167, 166, 203) 0%, rgb(137, 137, 186) 51.00%, rgb(137, 137, 186) 100%)` | `constants.ts:20` | As above. |
| 10 | `linear-gradient(0deg, rgb(80, 82, 133) 0%, rgb(88, 94, 146) 15.0%, rgb(101, 104, 159) 28.00%, rgb(116, 116, 176) 43.00%, rgb(126, 126, 187) 57.00%, rgb(131, 137, 199) 71.00%, rgb(151, 149, 212) 82.00%, rgb(162, 161, 220) 92.00%, rgb(181, 174, 228) 100%)` | `constants.ts:21` | As above. |
| 11 | `linear-gradient(270deg, rgb(255, 126, 179) 0%, rgb(255, 117, 140) 100%)` | `constants.ts:22` | As above. |
| 12 | `linear-gradient(90deg, rgb(120, 115, 245) 0%, rgb(236, 119, 171) 100%)` | `constants.ts:23` | As above. |
| 13 | `linear-gradient(45deg, #2e266f 0.00%, #9664dd38 100.00%)` | `constants.ts:24` | As above (second stop carries 0x38 alpha). |
| 14 | `radial-gradient(circle at center, yellow 0%, #009966 50%, purple 100%)` | `constants.ts:25` | As above. |
| 15 | `linear-gradient(to bottom, transparent 0%, #000000 100%)` | colour-picker saturation/value board, `color-panel/board.tsx:34` | Solid black overlay with alpha ramp approximated by stacked bands. |
| 16 | `linear-gradient(to right, #ffffff 0%, transparent 100%)` | colour-picker saturation board, `color-panel/board.tsx:45` | As above. |
| 17 | `linear-gradient(to right, transparent, black)` | alpha board base, `color-panel/alpha.tsx:19` | As above. |
| 18 | `linear-gradient(to right, ${rgbaColor(...)} …)` (runtime-generated) | alpha board overlay, `color-panel/alpha.tsx:148` | Data-driven; port as generated solid swatches. |
| 19 | `linear-gradient(to right, ${({ stops }) => stops})` (runtime stops) | gradient marker strip, `gradient-panel/Markers.tsx:15` | Data-driven; approximate with swatches. |
| 20 | `linear-gradient(...)` (runtime via `getGradient`) | `gradient-panel/index.tsx:285-288`, `gradient/index.tsx:116`, `utils/getGradient.ts:14,23,33` | Data-driven. |
| 21 | `linear-gradient(180deg, rgba(6, 6, 6, 1) 0.0%, rgba(183, 80, 174, 0.92) 100.0%)` | default parsed gradient, `utils/parseGradient.ts:33` | As above. |
| 22 | `linear-gradient(180deg, rgba(6, 6, 6, 1) 0.0%, ${rgbaStr} 100.0%)` | generated default, `utils/parseGradient.ts:54` | As above. |
| 23 | `linear-gradient(90deg, rgba(167,139,250,0.45), rgba(167,139,250,0.9))` | inspector animation slider fill, `06_ANIMATIONS.md:785` | Two-band solid approximation (`0xA78BFA73` → `0xA78BFAE6`-equivalent by the `0xRRGGBBAA` rule); no direct CSS-gradient property. |
| 24 | `linear-gradient(to top, #22c55e 0%, #22c55e 50%, #eab308 75%, #ef4444 100%)` | waveform/volume meter, `sidebar-panels.tsx:246` | 4-band stacked solid meter (matches `ALL_ABOUT_FRONTEND.md:605`). |
| 25 | `bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444]` (Tailwind) | audio analysis meter, `analysis-dock.tsx:135` | 3-band solid approximation. |
| 26 | `bg-gradient-to-r from-[#55D6A0]/80 via-[#E9B45B]/80 to-[#F06C72]/80` (Tailwind) | stereo correlation bar, `analysis-dock.tsx:186` | 3-band solid approximation. |
| 27 | `bg-gradient-to-t from-black/80 to-transparent` (Tailwind) | upload thumbnail scrim, `uploads.tsx:269,289` | Single translucent black overlay (`0x000000CC` → transparent not expressible; approximate with a mid-alpha solid). |
| 28 | `bg-gradient-to-r from-black/50 via-black/30 to-transparent` and `bg-gradient-to-l …` | horizontal-scroll fade edges, `horizontal-scroll.tsx:76,81` (template at `:60-61`) | Approximate with one translucent black edge band; `z-20` translation by tree order. |
| 29 | `bg-linear-to-r|l from-card to-transparent` (Tailwind v4) | menu rail fade overlays, `08_MENUS_TOOLBARS.md:491-493` | Solid `#17171C` translucent edge band. |
| 30 | `linear-gradient(transparent,transparent),linear-gradient(white,white)` (mask) and `linear-gradient(to_left,var(--color-from),var(--color-to),transparent)` (after) | border-beam component, `components/ui/border-beam.tsx:41,44` | Impossible as CSS mask/offset-path; approximate with a static 1px violet edge. |
| 31 | radial gradient (`cx=38% cy=34% r=75%`): `#33343B` 0%, `#232329` 55%, `#141419` 100% | rotary knob body, `07_CONTROLS.md:577-579` | Pre-rasterised knob image (closest achievable), else solid `#232329` disc. |
| 32 | radial gradient (golden bloom): `rgba(255,255,255,0.95)` 0, `rgba(254,240,138,0.85)` 0.2, `rgba(245,158,11,0.55)` 0.5, `rgba(245,158,11,0)` 1 | vectorscope centre, `05_SCOPES.md:542-545` | Canvas/Skia custom paint required; otherwise solid amber dot. |
| 33 | Rec.709 triangle gradient `rgba(37,99,235,0.85)` → `rgba(6,182,212,0.85)` → `rgba(34,197,94,0.85)` → `rgba(234,179,8,0.85)` → `rgba(239,68,68,0.85)` | CIE gamut scope, `05_SCOPES.md:587-589` | Custom paint; otherwise flat `#34D399` triangle. |
| 34 | radial gradient `#eab308` → `#22c55e` → transparent; `#0284c7` background | false-color fallback frame, `05_SCOPES.md:612-615` | Custom paint; otherwise solid background. |
| 35 | vertical gradient `rgba(167,139,250,0.30)` → `0.10` → `0.30` | EQ cascade fill, `04_AUDIO_GRAPHS.md:295` | Solid `rgba(167,139,250,0.17)` fill. |
| 36 | radial gradients `rgba(217,178,255,0.5)` → `rgba(166,92,255,0.22)` → `rgba(139,67,220,0)` and centre glow `rgba(232,202,255,0.9)` → `rgba(189,120,255,0.45)` → `rgba(155,82,255,0)` | reverb/goniometer, `04_AUDIO_GRAPHS.md:216,259-260` | Custom paint; otherwise solid violet glow approximation. |
| 37 | per-word gradient `linear-gradient(${angle??90}deg, ${colorA||"#ffffff"}, ${colorB||"#c4b5fd"})` or radial | subtitle text gradient, `02_SUBTITLES.md:368,387,396` | Video-content data model: port as serialised gradient stops + frame evaluator; not GPUI chrome. |

**Summary:** GPUI 0.2.2 `Div` styling has no CSS-gradient equivalent in this codebase;
the shipped GPUI shell explicitly "approximates gradients with solid tokens"
(`14_VISUAL_PARITY_PROGRESS.md:102-103`). Canvas-drawn gradients (scopes, meters, graphs)
remain feasible only if a custom paint path is added; otherwise they degrade to banded
solids. No GPUI source file under `apps/native-gpui/src` declares a gradient painter
(grep for `gradient|linear_gradient` found only text labels such as
`ui/subtitle_tab.rs:113` and `ui/transitions_panel.rs:101,129`).

---

## 4. Full z-index ladder

Source: `ALL_ABOUT_FRONTEND.md:173-196` (live DOM measurement) plus motion-source
citations. GPUI 0.2.2 has **no CSS `z-index`**; stacking is tree traversal order — later
siblings paint over earlier ones (`PROGRESS_LOG.md:189-201`), so each CSS layer below must
be reproduced by explicit child ordering in `AppShell::render` (GPUI layer table at
`PROGRESS_LOG.md:192-201`).

| z-index | Layer / components | Citation |
|---:|---|---|
| `auto` (from parent) | All in-layout panels inside `[data-genie-layout-root]` (`z-index:0`) | `ALL_ABOUT_FRONTEND.md:177`; `globals.css:108-110` (layout root in §2.1) |
| `1` | `.studio-shell` root isolation (`isolation:isolate`), direct children raised to `z-index:1` | `ALL_ABOUT_FRONTEND.md:178`; `globals.css:300-308` |
| `5` | Selected timeline clip; also the genie overlay host inside the navbar context | `ALL_ABOUT_FRONTEND.md:179`; `06_ANIMATIONS.md:169` |
| `10` | Moveable scene `e/w` resize controls | `ALL_ABOUT_FRONTEND.md:180`; `globals.css:657-666` |
| `20` | "Program Monitor" label above preview canvas | `ALL_ABOUT_FRONTEND.md:181,282-283` |
| `30 / 50` | Timeline playhead / overlays | `ALL_ABOUT_FRONTEND.md:182`; `research/10_TIMELINE.md:136` |
| `50` | Panel selection ring, timeline resize edge, toolbar popover dropdowns, `EditorTool` active ring | `ALL_ABOUT_FRONTEND.md:183`; `06_ANIMATIONS.md:356-359`; `editor-areas.tsx:110`; `08_MENUS_TOOLBARS.md:794-795` |
| `100` | Video Scopes floating window (`fixed z-[100]` at 80,80) | `ALL_ABOUT_FRONTEND.md:184,424-426`; `05_SCOPES.md:82-87` |
| `200` | Navbar (above all normal panels so menus are not clipped) | `ALL_ABOUT_FRONTEND.md:185,109`; `08_MENUS_TOOLBARS.md:61-63` |
| `250 / 251` | Export popover / export-type submenu | `ALL_ABOUT_FRONTEND.md:186,537-542`; `08_MENUS_TOOLBARS.md:164,169` |
| `300` | shadcn Dialog overlay + content | `components/ui/dialog.tsx:41,63` |
| `500 / 600` | History workspace modal / history dialogs | `history/history-workspace-modal.tsx:321`, `history/combine-dialog.tsx:149`, `history/save-version-dialog.tsx:91`, `history/create-branch-dialog.tsx:92` |
| `9998` | Expanded-panel scrim (`fixed inset-0 bg-black/40 backdrop-blur-[6px]`) | `ALL_ABOUT_FRONTEND.md:187`; `06_ANIMATIONS.md:340-344`; `resizable-panel-wrapper.tsx:83` |
| `9999` | Expanded / floating panel (`fixed`, centred; timeline 1440×700) | `ALL_ABOUT_FRONTEND.md:188,473-481`; `06_ANIMATIONS.md:332-335`; `resizable-panel-wrapper.tsx:68-74` |
| `10000` | Menu header dropdowns (File…Help) and expanded-panel close button; also Moveable scene controls from `globals.css` (separate subsystem) | `ALL_ABOUT_FRONTEND.md:189,193`; `08_MENUS_TOOLBARS.md:228,250`; `resizable-panel-wrapper.tsx:123`; `globals.css:630-644` |
| `10000` (tooltip layer) | disabled-item custom tooltip `z-[10001]` in menu rows | `08_MENUS_TOOLBARS.md:243-245` |
| `10001` | Timeline clip/context menu (`fixed z-[10001] min-w-[220px]`) | `ALL_ABOUT_FRONTEND.md:190,555-559`; `08_MENUS_TOOLBARS.md:414-420` |
| `10002` | effect-controls popovers | `research/03_EFFECT_CONTROLS.md:61` |
| `10010` | Media-toolbar volume-slider portal | `ALL_ABOUT_FRONTEND.md:191,544-553`; `08_MENUS_TOOLBARS.md:728-729` |
| `10050` | timeline overlay class | `research/10_TIMELINE.md:136` |
| `10060` | Modal overlays (Keyboard Shortcuts, Find) | `ALL_ABOUT_FRONTEND.md:192,518-524`; `08_MENUS_TOOLBARS.md:414-420` |
| `10080` | VCS recovery dialog | `history/recovery-dialog.tsx:168` |

**GPUI mapping** (`PROGRESS_LOG.md:192-201`): Layer 0 workspace base; Layer 1 timeline
internals (lanes < clips < labels < trim handles z20 < playhead z50); Layer 2 resize
dividers; Layer 3 menu rails drawer (z40 equivalent); Layer 4 Video Scopes (z100); Layer 5
modal expansion with `0x00000066` scrim (z500 equivalent); Layer 6 dropdown menus (z1000);
Layer 7 Win32 video surface (owned `WS_POPUP`, outside GPUI's swapchain). The Win32 popup
is fail-closed hidden when scopes/menus are open or a panel is expanded
(`PROGRESS_LOG.md:203-214`).

---

## 5. The `rgba()` notation trap in GPUI 0.2.2

1. In GPUI 0.2.2 an RGBA colour literal is **`0xRRGGBBAA`**, not CSS `rgba(r,g,b,a)`
   and not `0xAARRGGBB`. The repo's own known-traps list records that "cyan borders came
   from `0x10FFFFFF`" — i.e. an alpha byte written in the high position
   (`19_FRONTEND_MIND_MAP.md:152,156`).
2. `Rgba` has **no `.opacity()` helper**; write the literal, e.g.
   `gpui::rgba(0xA78BFA26)` (`19_FRONTEND_MIND_MAP.md:158`).
3. `apps/native-gpui/src/design_tokens.rs` uses `gpui::rgb(HEX)` for **every** token
   (`design_tokens.rs:42-113`), so all GPUI tokens are fully opaque. Any alpha used in
   React (e.g. `rgba(167,139,250,0.4)` selection ring at `06_ANIMATIONS.md:356-359`) must
   be added as a new `0xA78BFA66`-style literal — do not reuse `primary()`.
4. Conversion rule (derived from the `0xRRGGBBAA` layout at `19_FRONTEND_MIND_MAP.md:156`):
   alpha byte ≈ `round(a × 255)`. Examples: CSS `rgba(0,0,0,0.4)` → `0x00000066`;
   `rgba(167,139,250,0.4)` → `0xA78BFA66`; `rgba(255,255,255,0.04)` → `0xFFFFFF0A`.
   These are computed conversions, not values read from source.
5. Related 0.2.2 traps relevant to colour/motion layering: no `on_double_click` (use
   `on_mouse_down` + `click_count == 2`, `19_FRONTEND_MIND_MAP.md:157`), scroll containers
   need `.id(...)`, and `viewport_size()` is device px while `px()` is logical
   (`19_FRONTEND_MIND_MAP.md:159-160`).
