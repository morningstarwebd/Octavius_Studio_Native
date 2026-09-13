# Octavius Connector — standalone link interface

Standalone connector between **Octavius Studio** (browser editor) and **Premiere Pro / DaVinci Resolve**.

> Octavius Studio is the source of truth. Premiere and Resolve are destinations that receive
> a reconstructed/editable timeline wherever possible and baked visual representations wherever necessary.

## Architecture

```
ExportSnapshot  (canonical, versioned)
      │
      ▼
TransferPlan    (conceptual center — not XML-specific)
      ├── destination: premiere | resolve
      ├── objects: TransferDecision[]   (NATIVE | TRANSLATE | BAKE | MANUAL, each with reason)
      ├── bakeGroups: BakeGroup[]       (CLIP_BAKE | TRANSITION_BAKE | OVERLAY_BAKE | FULL_COMPOSITE_BAKE, overlap-merged)
      ├── textPlans: TextPlan[]         (caption→both, text→baked)
      └── warnings: TransferWarning[]
      │
      ├──► xmeml-writer   project.xml  (FCP7 XML v5 — imports into both NLEs)
      ├──► srt-writer     captions.srt (only caption clips, word-level timings)
      ├──► bake jobs      baked/R-XXX.mov (pruned snapshot → existing Rust renderer → ProRes 4444 alpha)
      └──► manifest       manifest.json (authoritative audit layer, SHA-256 media identity)
```

## Package layout

```
<project>.zip
├── project.xml
├── captions.srt        (if any caption clips)
├── manifest.json
├── media/<hash8>_<filename>   (originals, SHA-256 identity; filename collisions disambiguated)
└── baked/R-XXX.mov            (alpha ProRes 4444 renders, one per BakeGroup)
```

## Usage

```ts
import { classify, buildPackage } from "./src/index.js"; // or "@octavius/connector" after build

const snapshot: ExportSnapshot = createExportSnapshot(); // from video-editor

const plan = classify(snapshot, { destination: "premiere" });
// plan.objects → each clip/transition has transfer + reason + bakeGroupId
// plan.bakeGroups → overlap-merged render jobs
// plan.warnings → human-readable issues

const pkg = buildPackage(snapshot, plan);
// pkg.files → [{path:"project.xml"}, {path:"manifest.json"}, {path:"captions.srt"}]
// pkg.manifest → authoritative JSON
// pkg.xmeml, pkg.srt → raw strings
// pkg.rootName → stable zip root folder name
```

The caller writes `pkg.files` to disk and fetches real media bytes into `media/` and rendered bakes into `baked/` (via the native runtime's `package.submit` / `bake.submit` jobs).

## Text semantics

| Object | SRT | Baked | Notes |
|---|---|---|---|
| `caption` (subtitle group) | ✅ | ✅ | Dual representation: editable + visual fidelity |
| `text` | ❌ | ✅ | Visual only |
| `motion-graphic` | ❌ | ✅ | Visual only |

## Two modes

- **Universal (V1):** no plugin required — ZIP → File → Import XML in Premiere/Resolve.
- **Integrated (future V2):** thin CEP/UXP panel (Premiere) / scripting API (Resolve) that reads `service.json` (`native-export-runtime/crates/bootstrap`), calls the same connector service, and drives the host app import/relink.

## Invariant

Every object in the snapshot gets exactly one `TransferDecision`. `assertPlanCoverage` enforces this; nothing disappears silently. Violations throw.

## Milestones

- **M0:** classifier + manifest + srt (pure TS) ← current
- **M1:** xmeml writer + real Premiere/Resolve fixture gate
- **M2:** native-runtime `package.submit` / `bake.submit` + zip
- **M3:** selective baking (alpha ProRes 4444)
- **M4:** one-click UX
- **M5:** 5-archetype × 2-NLE matrix
