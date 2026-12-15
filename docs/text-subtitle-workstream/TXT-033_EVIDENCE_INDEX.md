# TXT-033 evidence index

Baseline: identity `0f55079575b8` snapshot `evidence/TXT-033-baseline-identity-0f55079575b8.json`.

## This slice (read-only; no new runtime captures)
| Artifact | Role |
|---|---|
| `TXT-033_BACKLOG_AUDIT.md` | Per-workstream audit (B1/B2/N2/N3/N4/cards/perf) |
| `TXT-033_DEPENDENCY_MAP.md` | Dependency graph + critical path |
| `TXT-033_DISCREPANCY_MATRIX.md` | Dimension matrix + severity/decision flags |
| `TXT-033_EXECUTION_PLAN.md` | Phased plan (decision/investigation/impl/qualification) |
| Source traces (inline file:line in audit) | text-section.tsx, colors-section.tsx, subtitle-edit-panel.tsx, scene.tsx, native-preview-surface.tsx, word_resolve.rs, src-tauri/Cargo.toml, out/ marker scan |

## Carried evidence referenced (hashes/dims recorded at origin slices)
| Artifact | Origin |
|---|---|
| `evidence/TXT-029-probe.json`, `TXT-029-retry*.json`, dock/monitor PNGs | B1/B2 browser evidence |
| `evidence/txt030-native-out*/manifest.json`, `txt032b-native-out/` | Native library renders |
| `evidence/txt031-export-out/`, `txt032b-export-out/` (MP4+ffprobe+frames) | Export evidence |
| `evidence/TXT-032D-dock.json` + `TXT-032D-dock-*.png` | Browser layered-stroke variants |
| `evidence/TXT-032E-perf.json`, `TXT-032E-cards-N*.png`, `TXT-032E-dock-N*.png` | Performance + cards |
| `evidence/TXT-030-tauri-build.log` | libclang blocker (N3) |
| `evidence/TXT-032E-panel-removed.png` | Bottom panel absence (post-rebuild) |
| `docs/text-subtitle-workstream/TXT-032A_N1_INVESTIGATION.md` … `TXT-032E_FINAL_LIFECYCLE_QUALIFICATION.md` | Lifecycle records A–E |
| Golden spec SHA-256 | `75EC58B513971BC4A8DD742543C17CBB5AFB5D66C77037AF66256A54C28CD7C2` |
| Certification fixture set | TXT-025 regenerated; hashes unchanged at 032D close |
