# Dataset index — created before implementation

Rule: no panel is implemented from memory. Every dataset below was captured from the deployed
built export `apps/editor-ui/out` at `http://127.0.0.1:3000` before the corresponding GPUI edit.

| ID | Panel / surface | React capture | Measurement | GPUI baseline | Notes |
|---|---|---|---|---|---|
| S200 | full editor with fixture | `UI_PARITY_ATLAS/captures/react/S200_media_assets_dataset.png` | `UI_PARITY_ATLAS/measurements/S200_media_assets_dataset.json` | — | provenance for all panel rects |
| S201 | Media bin internals | `UI_PARITY_ATLAS/captures/react/S201_media_bin_dataset.png` | `UI_PARITY_ATLAS/measurements/S201_media_bin_dataset.json` | `G200_p01_media_base_1600x900.png` | exact rows, groups, toolbar rects and strings |

## Capture commands

```powershell
# server (already running)
python -m http.server 3000 --bind 127.0.0.1 --directory apps/editor-ui/out

# React: fresh CDP tab, cache disabled, realistic acs_project_v1 fixture injected
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs <scenario> <Sxx_name> 1600 900

# GPUI: one verify state per run (never two in one loop)
& verify\capture-native.ps1 -Exe D:\octavius-tauri-target\debug\octavius-gpui.exe `
  -Width 1600 -Height 900 -Out docs\UI_PARITY_ATLAS\captures\gpui\<Gxx_name>.png `
  -Scenario <state> -SettleMs 2500
```

## Fixture contract (must hold for comparability)

- `details.src` is a non-`blob:` URL (`http://127.0.0.1:3000/__audit/test-video.mp4`).
- `mediaAssets` is an **array**, not an object.
- text clips use `text://`, caption clips use `caption://`.
- 3 uploads: 2 video (`0:06 · 1280×720`, `0:05 · 1280×720`) and 1 audio (`0:08`).
- Group headers: `VIDEOS (2)`, `AUDIO (1)`; panel rect `(0, 558.2, 396 × 337.8)`.
