# TXT-033 — Dependency map

## Nodes

| ID | Item | Type |
|---|---|---|
| B1 | Font-size/fill controls runtime drive | Qualification gap (harness) |
| B2 | Browser monitor caption surface | Architecture / product decision |
| N2 | Timed-core colour semantics (dock static vs timed) | Confirm-by-decision |
| N3 | libclang missing → Tauri shell cannot build | Environment blocker |
| N4 | Embedded frontend freshness | Process (resolved by rebuild; must re-rebuild per session) |
| GUI | Tauri GUI qualification session | Blocked by N3 (+N4 process) |
| CARDS | Animation-card visual qualification limits | Physical (tile scale) |
| PERF | App-level temporal before/after baseline | Process (artifact preservation) |

## Edges (A → B means A blocks or informs B)

- **N3 → GUI → B2-shipping-path:** the Tauri GUI session is the only
  route that renders monitor text in the shipping app. Unblocking N3
  supersedes B2 for Tauri; B2 remains open only for browser-build support.
- **N4 → GUI:** frontend must be rebuilt at session time (cheap,
  scripted: `pnpm build:tauri`); currently satisfied.
- **B2-decision → N2:** if a browser timed monitor is ever built, it must
  implement the timed colour ladder (Rust port exists); dock-static
  confirmation (N2) is independent and can close without B2.
- **B1 → (nothing):** driveable today with corrected harness steps
  (aria-label + popover). No dependencies.
- **CARDS → (nothing):** dock-scale evidence (TXT-032D) already covers
  the same resolver/copies; cards add only tile-scale presentation.
- **PERF-protocol → future slices:** artifact preservation (copy
  `.next`+`out/` before any rebuild) unblocks all future app-level
  before/after claims; retroactively unavailable for TXT-032D.
- **GUI → B1-native:** B1 controls should also be driven once in the
  native webview during GUI qualification (same probe, different host).

## Critical path

```
N3 env fix ──► shell build ──► GUI session (covers B2-shipping, B1-native, monitor pixels)
                     ▲
N4 rebuild-at-session ┘

B2 product decision ──► (browser supported? ──yes──► TS compositor investigation [major])
                     └─no──► close as by-design (browser = dev-only monitor)

B1 drive (independent, cheap) ──► closes B1 browser-runtime gap
N2 confirm (independent, cheap) ──► closes N2
PERF protocol (independent, process) ──► future baselines preserved
CARDS: accept PARTIAL-by-design (no path needed)
```

## Shared prerequisites (do once, benefit many)

1. **CDP drive harness v2** (aria-label/popover-aware, selection-verified):
   serves B1 and GUI+B1-native.
2. **Artifact preservation protocol** (snapshot `.next`+`out/`+BUILD_ID
   before rebuilds): serves PERF and all future browser qualifications.
3. **Environment**: libclang/LLVM (serves N3→GUI; also unblocks any
   whisper-dependent build work).
