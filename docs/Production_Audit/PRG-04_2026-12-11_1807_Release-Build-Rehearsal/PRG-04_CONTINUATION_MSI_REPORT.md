# PRG-04 Continuation — MSI Staging Correction, MSI Build, Install & Launch Verification

| Field | Value |
|---|---|
| Authorization | PRG-04 continuation: minimal staging filename correction + MSI → install → installed-app launch only; no WiX configuration changes, no unrelated fixes |
| Date | 2026-12-11 |
| Report created | 2026-12-11 18:27:31 +05:30 (IST) |
| Status | **Staging fix applied · MSI built+validated · Installed · Installed-app launch FAILED (independent blocker: MSI package incompleteness) · Export completion still unqualified** |
| Next step | Fix requires separate authorization (§4). No further task started. |

## 1. Staging contract inspected

- `packaging/wix/Product.wxs:14` — `Source="$(var.SourceDir)\OctaviusStudio.exe"`
  (KeyPath), shortcut target `[INSTALLFOLDER]OctaviusStudio.exe` (`:38`).
- `build-release.ps1` step 3 staged the Cargo leaf name
  `octavius-tauri-shell.exe` (`Copy-Item $Exe -Destination $StageDir`),
  and both ZIP assertions asserted that leaf name. Step 1 already renamed
  the `dist\` copy to `OctaviusStudio.exe`; the stage copy never was.
- Pester suite already expected `OctaviusStudio.exe` in ZIPs
  (`build-release.Tests.ps1:76,81`) — alignment direction confirmed.

## 2. Correction applied (only file: `packaging/scripts/build-release.ps1`)

| Hunk | Change |
|---|---|
| Stage copy | `Copy-Item $Exe -Destination (Join-Path $StageDir "OctaviusStudio.exe")` |
| Staged assert | `Assert-RequiredFile (Join-Path $StageDir "OctaviusStudio.exe") "staged application executable"` |
| ZIP assertions (steps 3+6) | `(Split-Path $Exe -Leaf)` → `"OctaviusStudio.exe"` (not weakened — same required-entry strength, corrected name) |
| VERSION line | `Exe: OctaviusStudio.exe` |

No WXS changes, no identity changes, no other script changes.
Focused verification: Pester `build-release.Tests.ps1` **15/15 pass**
(rerun after correction, executed).

## 3. Release re-run (cached Cargo reused)

Command (pinned PATH front: FFmpeg 8.1.2 dir, GStreamer bin, WiX 3.14.1 dir):

```text
powershell -ExecutionPolicy Bypass -File packaging\scripts\build-release.ps1
→ cargo release (incremental, cached) OK
→ GStreamer staging OK · ZIP OK · candle OK · light OK "Release complete: full (ZIP + MSI)"
```

Artifacts (`dist\`, git HEAD `010c4505c`, dirty tree as before):

| Artifact | Size | SHA256 |
|---|---|---|
| `OctaviusStudio-0.2.0-windows-x64.msi` | 122,994,688 B | `D075B48926B7F2E6AE27A2FED8748F9D4EDB3ACC856D02A74A522B33D2360104` |
| `OctaviusStudio-0.2.0-windows-x64.zip` | 703,213,741 B | `64CD1D5660B02FBB20DBC3C489ACF39B3B913DB25E1606E6DFD9A81A324B0625` |
| `OctaviusStudio.exe` | 102,018,048 B | `1F38F5B875A35AD0985ECEA2BFA139D7BCA6FCFC34B1E2F7A0B3A268B869CDD8` |

`VERSION.txt` + `SHA256SUMS.txt` written by script step 5 and
**independently re-verified**: exe/ZIP/MSI hashes match recomputation;
ffmpeg/ffprobe lines match the pinned source binaries
(`1326DDE4…`/`B49CCC7C…`, §PRG-04 preflight). ZIP now contains
`OctaviusStudio.exe` at root (assertions enforced name).

## 4. Install result — and the independent blocker that stops launch

**Install: succeeded** (elevated `msiexec /i … /quiet /norestart`, exit 0;
first silent attempt failed 1603 `MSI_LUA: silent, no credential elevation
possible` for the per-machine package — retried elevated, log
`%TEMP%\opencode\prg04-install2.log` returning 0).
Installed to `C:\Program Files (x86)\OctaviusStudio\` (32-bit package
redirection — WXS has no x64 platform declaration; noted, not fixed here
as WiX configuration is out of scope).

Installed contents (verified): **only 3 files** — `OctaviusStudio.exe`,
`ffmpeg.exe`, `ffprobe.exe`.

**Launch: FAILED, twice.** Installed exe with clean PATH: process
appears windowless (no MainWindowTitle, CPU ~0), no CDP listener, then
exits silently. Diagnostic relaunch with GStreamer SDK bin on PATH:
same failure. No Application Error event recorded. Attribution by
elimination: the portable stage (same exe + co-located GStreamer DLLs +
`gstreamer-runtime\` + `browser\`) launches perfectly (PRG-04 §3); the
MSI installs none of those — `Product.wxs` contains no harvest/file
entries for the ~170 co-located DLLs, `gstreamer-runtime\`, or
`browser\` (the `:18-23` comment claims harvesting that does not exist
in the file; Tauri `bundle.resources` in `tauri.conf.json:43-47` applies
only to the Tauri bundler path this script bypasses). The installed
binary therefore cannot resolve its static GStreamer imports / runtime
resources on a clean machine. This is **blocker #2, independent of the
staging-name fix**, and fixing it requires WiX configuration changes
(harvest or explicit file groups + x64 platform) — explicitly outside
this authorization ("Do not change … WiX configuration"). **Stopped
here per instructions; installed copy left in place for inspection.**

## 5. Qualification matrix (updated)

| Item | Status |
|---|---|
| Staging filename defect | **Source-fixed** (script rename + assertions aligned; Pester 15/15 executed) |
| MSI artifact | **Produced + checksum-validated** (122,994,688 B, `D075B489…`) |
| MSI install | **Succeeded** (elevated; x86-folder placement noted) |
| Installed-app launch | **Failed** — package incompleteness (§4), needs WiX-scoped authorization |
| Portable ZIP launch (prior stage) | Verified (PRG-04 first report) |
| Export completion | **Still unverified** (PRG-02 gap preserved; untouched by this task) |
| Release-qualified | **No** |

## 6. Requested next authorization (not started)

WiX packaging completion as its own scoped item: install co-located
GStreamer DLLs + `gstreamer-runtime\` + `browser\` (explicit groups or
heat harvest), declare x64 package platform, rebuild MSI, reinstall,
launch smoke (embedded UI + IPC + stream attach). Estimated scope:
`Product.wxs` only + script re-run. F-05 and export-engine work remain
separate, untouched.
