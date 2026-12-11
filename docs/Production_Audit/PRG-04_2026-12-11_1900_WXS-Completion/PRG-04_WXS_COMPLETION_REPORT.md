# PRG-04 WXS Completion — MSI Runtime Dependency Packaging

| Field | Value |
|---|---|
| Authorization | PRG-04 WXS completion: harvest/install co-located DLLs + GStreamer runtime + browser runtime; verify x64 before declaring; rebuild → inspect MSI file table → install → installed-app launch smoke |
| Date | 2026-12-11 |
| Report created | 2026-12-11 19:20:59 +05:30 (IST) |
| Status | **Installed-app launch VERIFIED · MSI contents complete · One residual anomaly (install folder) · Export completion still unqualified** |
| Next step | Awaiting review. No further task started. |

## 1. Architecture verification (precondition for x64)

PE machine checks executed: `OctaviusStudio.exe` **0x8664 (x64)**,
FFmpeg **0x8664**, GStreamer SDK is `msvc_x86_64`, Chromium win64
(manifest). Complete dependency set is x64-compatible → `Platform="x64"`
declared. (Dark decompile of final MSI confirms `Platform="x64"`.)

## 2. Changes (packaging only; no application source)

| File | Change |
|---|---|
| `packaging/wix/Product.wxs` | `Platform="x64"` on Package; `<ComponentGroupRef Id="PackageFiles"/>` in Feature; stale harvest comment replaced with accurate description. Product/UpgradeCode identity unchanged |
| `packaging/wix/harvest-filter.xsl` (new) | Heat transform: drops harvested duplicates of the 3 explicitly-declared files (whole-component match) + any empty components |
| `packaging/scripts/build-release.ps1` | Step 4: resolve `heat.exe` (preflight + step-local fail-fast), `heat dir $StageDir -cg PackageFiles -dr INSTALLFOLDER -srd -sreg -ag -var var.SourceDir -t harvest-filter.xsl`; candle compiles `Product.wxs + Harvest.wxs` (`-o "$WixOut\"`); light links both wixobjs. Prior staging-fix hunks unchanged |

Mandatory-set basis: the harvest source is the script's own curated
stage dir (the portable layout that launches verified) — no SDK trees,
no `target/` outputs, no dev artifacts beyond what step 2/2b/3 stage.
Pester suite re-run green (15/15) after script changes; PowerShell parse
clean. Two in-flight defects were caught during the runs and fixed
within scope: candle multi-file output-dir trailing `\`, and XSL
empty-component shells (LGHT0230) — both are harvest-integration details
of this authorized change, recorded here rather than silently absorbed.

## 3. Rebuild + MSI validation

Release re-run (exit path: `Release complete: full (ZIP + MSI)`):

| Artifact | Size | SHA256 |
|---|---|---|
| `OctaviusStudio-0.2.0-windows-x64.msi` | 640,246,200 B | `57BDD91806EE490420BD5894FF7243811A4D372562009701360EEE782AFC39E7` |
| ZIP (unchanged identity) | 703,213,744 B | per `SHA256SUMS.txt` (script-regenerated) |
| `OctaviusStudio.exe` | 102,018,048 B | per `SHA256SUMS.txt` |

**MSI File-table inspection (WindowsInstaller COM): 1,234 files** —
`OctaviusStudio.exe`, `ffmpeg.exe`, `gstreamer-1.0-0.dll`,
`gstcoreelements.dll`, `browser\chrome.exe`, `icudtl.dat` all present.
Installed tree afterwards: **1,234 files, 2,094,738,894 B** — exact match.

## 4. Install + installed-app launch (executed)

- Old x86 install uninstalled (exit 0), new MSI installed elevated
  (exit 0, `%TEMP%\opencode\prg04-install-x64.log`).
- **Final location: `C:\Program Files (x86)\OctaviusStudio\`** —
  residual anomaly: package declares `Platform="x64"` (dark-verified)
  yet `INSTALLFOLDER` resolved to the (x86) folder
  (`WIN64DUALFOLDERS` substitution-blocked notes in log). Functional
  impact: none observed (x64 binary runs from x86-named dir), recorded
  as a packaging residual for a future scoped look — not forced here.
- Launch with **clean system PATH** (no GStreamer/FFmpeg SDK entries —
  dependencies resolved from the installed package): window titled
  `Octavius Studio`, embedded UI at `http://tauri.localhost/`,
  CDP `Runtime.evaluate` responsive.
- IPC smoke: `octavius_preview_stream_status → ok:true` (preview stream
  attached from installed runtime), `octavius_playback_get_transport`
  responds (sequence 0, paused). GStreamer/browser runtimes resolved
  from installed files (no SDK PATH reliance; process shut down after).

## 5. Qualification matrix (updated)

| Item | Status |
|---|---|
| MSI staging filename (prior blocker #1) | Fixed (continuation report) |
| MSI runtime contents (blocker #2) | **Fixed** — File table 1,234 files; installed tree matches |
| MSI platform declaration | x64 declared + dark-verified; install-folder anomaly residual (above) |
| Installed-app launch + IPC + stream attach | **Executed ✓** (embedded UI, clean PATH) |
| Portable ZIP launch | Verified (PRG-04 first report) |
| Export completion | **Still unverified** — PRG-02 gap preserved; installed launch does not qualify export |
| Release-qualified | **No** (installed launch ≠ full workflow; F-05 + export outstanding) |

**Stopping here. Awaiting review.**
