# Runtime DLL Load Errors - Registry

**Date:** 2026-12-22
**Executable:** `D:\octavius-tauri-target\debug\octavius-tauri-shell.exe`
**Source:** 8 Windows "System Error" dialogs supplied as screenshots
**Dialog title:** `octavius-tauri-shell.exe - System Error`
**Dialog text:** `The code execution cannot proceed because <DLL> was not found. Reinstalling the program may fix this problem.`

Each unique missing DLL is assigned a stable identifier so it can be referenced in issues, logs and later work.

## Registry

| GUID | Missing DLL | Occurrences | Owning component |
|---|---|---|---|
| `ed364ec3-18a9-4b5a-baff-c099f1ecdcbb` | `gobject-2.0-0.dll` | 2 | GLib (GObject) - GStreamer dependency |
| `0d8c3517-c84c-43b4-b541-023e85e9d4ef` | `gstreamer-1.0-0.dll` | 2 | GStreamer core |
| `236ddbec-5f12-446a-8a2f-233e8a484bb0` | `gstbase-1.0-0.dll` | 2 | GStreamer base library |
| `7a77beb4-1412-4f00-90dc-0d5420efea44` | `gstvideo-1.0-0.dll` | 2 | GStreamer video library |

Occurrence order in the supplied screenshots: gobject, gstvideo, gstreamer, gstbase, gstvideo, gstreamer, gstbase, gobject.

## Evidence collected on this host

| Check | Result |
|---|---|
| GStreamer install directory `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin` exists | **yes** |
| `gobject-2.0-0.dll` present there | **yes** |
| `gstreamer-1.0-0.dll` present there | **yes** |
| `gstbase-1.0-0.dll` present there | **yes** |
| `gstvideo-1.0-0.dll` present there | **yes** |
| GStreamer `bin` on the current process `PATH` | **no** |
| Shell executable last built | 2026-12-21 21:49 |

## Diagnosis

The DLLs are not missing from the machine - they are missing from the process's DLL search path. `octavius-tauri-shell.exe` loads GStreamer/GLib at process start, and the Windows loader resolves those imports before any application code runs. When the shell is launched directly (or from a terminal whose `PATH` lacks the GStreamer `bin` directory), the loader fails and Windows shows one dialog per unresolved import.

The desktop launcher (`run-tauri-gstreamer.ps1`) prepends the GStreamer `bin` directory to `PATH`, which is why the same executable starts correctly through the launcher and fails when started directly.

This is a packaging/runtime-environment defect, unrelated to the numerical contracts in `docs/unification/`.

## Resolution

**Immediate (no code change):** start the shell through the launcher, or set `PATH` to include the GStreamer `bin` directory before launching.

```powershell
$env:PATH = "C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64\bin;$env:PATH"
```

**Durable (implementation options):**
1. Bundle the required GStreamer runtime DLLs next to the executable (or in a `lib` directory registered via the application manifest), so the product does not depend on a machine-wide install.
2. If GStreamer is optional at runtime, load it explicitly (`LoadLibrary`) behind a fallback and show an application-level error instead of letting the OS loader fail with a system dialog.

## Open questions

- Which of these imports are static (link-time) versus delay-loaded - the dialogs prove static resolution at startup, but the exact import table has not been inspected.
- Whether the packaged/release build bundles the GStreamer runtime or expects the machine-wide install.

## Status

Open. Not fixed in code. The document records the identifiers and the verified evidence only.
