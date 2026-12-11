# PRG-04 — Release-Build Rehearsal (Production Frontend → ZIP/MSI → Install)

| Field | Value |
|---|---|
| Scope | Pin FFmpeg/FFprobe; production frontend build; MSI via existing release workflow; validate contents/checksums; install + launch packaged app; record exact commands/versions/identities/failures |
| Date | 2026-12-11 |
| Report created | 2026-12-11 18:07:20 +05:30 (IST) |
| Status | **Partial: frontend + release binary + portable ZIP verified live · MSI/install BLOCKED by script staging defect (fix requires separate authorization) · Export completion still unqualified** |
| Next step | Authorization requested for the §4 staging fix, then re-run script steps 3–6 + install/launch. No other task started. |

## 1. Preflight and pinned tool identities

| Tool | Pinned path (this rehearsal) | Version | SHA256 |
|---|---|---|---|
| FFmpeg | `C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe` (PATH-front for resolution) | 8.1.2-essentials_build-www.gyan.dev | `1326DDE4C84FF1F96FE6B8916C5BED29E163E9B5DCCF995F6F3DB069D143EC5E` |
| FFprobe | same dir | 8.1.2-essentials_build-www.gyan.dev | `B49CCC7C6547B141AD5A2F6EC69CC04323D7133D7704D70B331B904C63EECB07` |
| WiX Toolset | `%TEMP%\opencode\wix314\` (fetched `wix314-binaries.zip` from wixtoolset/wix3 releases; portable binaries, no system install) | 3.14.1.8722 (`candle`/`light` verified) | n/a (temp-extracted) |
| GStreamer SDK | `C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64` (script default) | 1.28.9 | staged + required-file asserted by script |
| Chromium browser runtime | `apps/desktop/src-tauri/browser-runtime/` (manifest-pinned) | 157.0.8090.0 | manifest `5C6D8B95…C9F1` == actual `chrome.exe` SHA256 ✓; all `requiredFiles` present ✓ |
| Cargo target | `D:\octavius-tauri-target` (machine `CARGO_TARGET_DIR`) | — | free disk D: ~60 GB |

Pinning note: versions/paths/hashes above are the rehearsal pin. The
script still resolves FFmpeg by PATH and records hashes it stages
(step 5, not reached — see §4); hardcoding pins inside the script is a
separate decision, not made here (no source changes under PRG-04).

## 2. Stage results

| Stage | Command | Result |
|---|---|---|
| 0 Preflight (script step 0) | via release script | ffmpeg/ffprobe resolved from pinned PATH front; WiX found after Stage-A fetch; GStreamer default path present |
| 1 Frontend production build | `pnpm --dir apps/editor-ui build:tauri` (`NODE_OPTIONS=--max-old-space-size=8192`) | ✓ Next production build + `out/` artifact produced (no dev server involved) |
| 2 Release binary | script step 1: `cargo build --release --features tauri/custom-protocol` | ✓ 32m30s; `octavius-tauri-shell.exe` 102,018,048 B → `dist\OctaviusStudio.exe` SHA256 `834F7D9AC0119A3C9FD98766CCE9B826289ECC562711299A036E5EF364EA94A0` |
| 3a GStreamer staging | script step 2b | ✓ required files asserted (coreelements/playback/app/videoconvertscale/plugin-scanner) |
| 3b Portable ZIP | script step 3 | ✓ `dist\OctaviusStudio-0.2.0-windows-x64.zip` 703,213,754 B, SHA256 `086D57BFBD65DED82B3307FC83B650370F59D726AD7647790CD76D72EB154C8C`; **1,239 entries independently verified**: app exe, ffmpeg.exe, ffprobe.exe, co-located `gstreamer-1.0-0.dll`, `gstreamer-runtime\bin\…`, `browser\chrome.exe` all present |
| 3c MSI | script step 4: candle ✓ → light ✗ | ✗ **LGHT0103** — see §4 (script threw; steps 5–6 VERSION/SHA256SUMS not written) |
| 4 Install (`msiexec`) | — | **Blocked**: no MSI artifact exists (`Test-Path dist\*.msi = False`) |
| 5 Launch packaged app | staged portable exe launched directly | ✓ see §3 |

## 3. Packaged-app launch evidence (portable stage, production frontend)

Launched `dist\OctaviusStudio-0.2.0-windows-x64\octavius-tauri-shell.exe`
(co-located GStreamer DLLs, pinned FFmpeg on PATH) with CDP
`--remote-debugging-port=9224`:

- Page: `http://tauri.localhost/` — **embedded production frontend**
  (no dev server; this is the PRG-02 dev-mode instability bypassed).
- Title `Octavius Studio`; process responsive.
- IPC: `octavius_preview_stream_status → ok:true` (preview stream attached);
  `octavius_playback_get_transport` → sequence 0, paused, playhead 0.

This qualifies launch of the **portable** artifact only. MSI install +
installed-app launch remain blocked (§4). Export completion was **not**
attempted or qualified in PRG-04 (per scope note).

## 4. Blocker: script staging name mismatch (source defect — fix NOT made)

`light.exe` failed: `LGHT0103: cannot find '...\OctaviusStudio-0.2.0-windows-x64\OctaviusStudio.exe'`.

Root cause (source-proven): `packaging/wix/Product.wxs:14` references
`$(var.SourceDir)\OctaviusStudio.exe`, and the Start-menu shortcut targets
`[INSTALLFOLDER]OctaviusStudio.exe` (`:38`). But script step 3 stages the
cargo leaf name: `Copy-Item $Exe -Destination $StageDir` (`build-release.ps1:151`)
→ stage contains `octavius-tauri-shell.exe`. (Step 1 `:104` correctly
renames the `dist\` copy; the stage copy was never renamed.) The MSI has
therefore **never been buildable** through this script — consistent with
F-04's record that MSI compile was untested end-to-end. The ZIP's internal
`Assert-ZipContains` passes because it asserts the leaf name it staged.

Per PRG-04 constraints this was **not** fixed or worked around ad-hoc
(no manual rename + hand-run candle/light). **Requested authorization:**
one-line staging fix (`Copy-Item $Exe -Destination (Join-Path $StageDir "OctaviusStudio.exe")`,
plus align `Assert-ZipContains` expectations), then re-run script
(steps 3–6 only are affected; cargo release is cached) → MSI →
install → installed-app launch smoke. Estimated narrow follow-up.

## 5. Exact execution record

```text
WiX:  Invoke-WebRequest https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip
      → %TEMP%\opencode\wix314\ (candle 3.14.1.8722 verified)
FE:   $env:NODE_OPTIONS=--max-old-space-size=8192; pnpm --dir apps/editor-ui build:tauri   ✓
Rel:  $env:LIBCLANG_PATH=<python-clang native>; PATH=ffmpeg-8.1.2 bin;gstreamer bin;wix314;…
      powershell -ExecutionPolicy Bypass -File packaging\scripts\build-release.ps1        (default Version 0.2.0, full mode)
      → cargo release 32m30s ✓ · GStreamer staging ✓ · ZIP ✓ (703,213,754 B) · candle ✓ · light ✗ LGHT0103 (script exit 1)
Artifacts: dist\OctaviusStudio.exe 102,018,048 B sha256 834F7D9A…; dist\OctaviusStudio-0.2.0-windows-x64.zip sha256 086D57BF…
Git HEAD at build: 010c4505c (working tree dirty — build includes all uncommitted campaign changes)
Not produced: MSI, VERSION.txt, SHA256SUMS.txt (script step 5 unreached)
```

## 6. Qualification status

| Label | Status |
|---|---|
| Production frontend build | **Verified executed** (embedded `tauri.localhost` launch) |
| Portable ZIP artifact | **Produced + contents verified + launched** |
| MSI artifact / install | **Blocked** (§4 defect; authorization requested) |
| Runtime-qualified (packaged app) | **Partial** — portable launch/IPC only; installed-app + export completion unqualified |
| Release-qualified | **No** |

**Outstanding (unchanged):** PRG-02 export-completion gap — a packaged-app
run must still demonstrate import → edit → play → **completed export with
verified output** before export can be called qualified. PRG-04 progress
on packaging does not close it.

**Stopping here. Awaiting authorization for the §4 staging fix.**
