# TXT-032E evidence index

All paths under `docs/text-subtitle-workstream/evidence/` unless noted.
Hashes are SHA-256 (full unless `[:12]` noted).

## TXT-032E new artifacts
| Artifact | Notes |
|---|---|
| `TXT-032E-perf.json` | 12 runs (1/2/3/5 layers ×3): DOM, heap, reflow, anim frames |
| `TXT-032E-dock-N{1,2,3,5}.png` | Dock screenshots per layer-count fixture |
| `TXT-032E-cards-N{2,5}.png` | Animation cards captures (layered copies at tile scale) |
| `TXT-032E-dock-{equal,both,single}-crop.png` | Visual inspection crops |
| `TXT-032E-native-grid-crop.png` | Native HD asc crop (blue inner + yellow outer rings) |
| `TXT-032E-export-grid-crop.png` | Export decoded crop (blue+yellow+glow) |
| `TXT-032E-baseline-identity-0311537b6b40.json` | Frozen baseline snapshot (pre external-rebuild BUILD_ID) |

## Carried key visual evidence (re-inspected in WP1)
| Artifact | Hash[:12] / identity |
|---|---|
| `TXT-032D-dock-asc.png` = `TXT-032D-dock-desc.png` | `21C6D1FE6D24` identical |
| `TXT-032D-dock.json` | DOM copies + selection per variant |
| `TXT-032D-dock-asc-crop.png` | asc dock crop |
| `txt032b-native-out/typo-grid-t1000.rgba` = desc | `176B0ED7CD76` identical |
| `txt032a-native-out/typo-grid-t1000.rgba` (pre-fix asc) | `9BEA5BCA274C` blue=0 |
| `txt032b-export-out/typo-grid.mp4` = desc | `E58533372EAA29F9` identical |
| `txt031-export-out/frames/typo-grid-t1000.png` (pre-fix) | `063C59BC170C` blue=0 |
| `TXT-029-typography-grid.png` (pre-fix browser) | `B84CEBD43F8A` |
| `TXT-032C-variants.json`, `TXT-032C-dock-asc.png` | Pre-fix browser variant matrix |
| `TXT-032B-red.log`, `TXT-032B-green.log`, `TXT-032B-pixels.log` | Painter red/green + pixel logs |
| `TXT-031-export-run.log`, `TXT-030-tauri-build.log` | Export run + libclang blocker logs |

## Spec / certification integrity
| Artifact | SHA-256 |
|---|---|
| `specs/canonical-text-schema/caption-template-suite.json` | `75EC58B513971BC4A8DD742543C17CBB5AFB5D66C77037AF66256A54C28CD7C2` |
| Certification `final.mp4` (rust/export/tests/fixtures/certification/typography/) | `FB9FA8445C0B6A5B…` |
| Certification manifest | `C4D1D9E9FE76CED3…` |
