# Schema guide — how to read and extend the maps

Every JSON file under `02_REACT_FRONTEND_MAP/`, `03_GPUI_FRONTEND_MAP/`, `04_SUPERIMPOSITION/` and
`05_VERIFICATION_SYSTEM/` declares:

```json
{
  "schemaVersion": 1,
  "mapId": "...",
  "generatedAt": "...",
  "sourceOfTruth": { "appearance": "...", "behaviour": "...", "correctness": "..." },
  "coverage": { "filesTotal": 0, "filesFullyRead": 0, ... },
  "entries": [ { "id": "...", "kind": "...", "name": "...", "evidence": [...] } ]
}
```

## Entry kinds

| kind | Used for |
|---|---|
| `component` | A React component or GPUI render module |
| `element` | A concrete UI element with a measured rect |
| `drawer` | Overlay: menus, context menus, dialogs, popovers, rail drawers |
| `panel` | A top-level surface (source, media, timeline, inspector, monitors) |
| `interaction` | Click / double-click / hover / drag / keyboard / scroll behaviour |
| `animation` | A timed transition with duration, easing and trigger |
| `stateOwner` | The store that owns a piece of truth |
| `bridgeCommand` | A TS→Rust IPC command or Rust→GPUI dispatch |
| `stub` | Present but non-functional by design (must be preserved) |
| `gap` | Present in web, absent or partial in GPUI |
| `comparison` | A superimposition verdict for one surface |
| `detectionRule` | A behavioural-logging rule in the verification system |

## Discipline

- `evidence` is mandatory and must have at least one reference. `kind` is one of
  `source | measurement | capture | test | decision | doc`.
- Set `inferred: true` when a claim is not directly observed in a file or measurement. Inferred
  entries are never used as acceptance proof.
- `status` values: `present | stub | missing | deferred | approximation | unknown`.
  `deferred` means out of scope by user decision, not a defect.
- `children`, `interactions`, `animations`, `backendCommands` are id references, which makes the
  maps traversable as a graph rather than a flat list.

## Extending

When adding a new map, copy this contract exactly. Do not introduce new entry kinds without
updating `analysis.schema.json` and every consumer. Bump `schemaVersion` only when the shape of
existing entries changes.
