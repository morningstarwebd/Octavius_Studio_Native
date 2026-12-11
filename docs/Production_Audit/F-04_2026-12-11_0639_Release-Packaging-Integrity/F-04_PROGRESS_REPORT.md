# F-04 Progress Report — Release Packaging Must Not Silently Produce Incomplete Deliverables

| Field | Value |
|---|---|
| Implementation | F-04 (from `Audit_03.md`) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 06:39:42 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (Pester, executed) · NOT release-qualified** (no production release build performed) |
| Next step | Awaiting review. Next per sequence: F-07. Not started. |

## 1. Exact root cause

`packaging/scripts/build-release.ps1`:

- **Step 2 (old lines 36–44):** FFmpeg/FFprobe discovery was warning-only.
  Missing tools printed a WARNING and the build continued; step 3 then
  conditionally copied them (`if ($Ffmpeg)`) — producing a "successful" ZIP
  with no media runtime for a clean machine.
- **Step 4 (old lines 141–158):** MSI creation was gated on
  `candle/light + ffmpeg + ffprobe` all present; otherwise it printed SKIP
  and exited 0. A release run therefore appeared successful as ZIP-only
  even when an MSI was expected and WiX was simply unavailable.
- Checksums recorded `(absent)` for missing tools instead of failing;
  no post-packaging validation proved the ZIP contents.

## 2. Required vs optional artifacts (determined from script/docs)

**Mandatory in every release** (script already treats the last two as
throw-on-missing; audit + runtime evidence make the first group mandatory):
`OctaviusStudio.exe`, **FFmpeg + FFprobe bundled in ZIP (and MSI)**,
GStreamer runtime (staged; throw-on-missing, pre-existing), pinned browser
runtime (throw-on-incomplete, pre-existing), portable ZIP, `VERSION.txt`,
`SHA256SUMS.txt`.

**MSI:** the script's intent was always to build it (unconditional step 4);
it is now mandatory **by default**, kindled only by the new explicit
`-SkipMsi` switch (ZIP-only mode, loudly labelled in banner, VERSION.txt,
summary, and mode line) — requirement 9: optional modes explicit and
distinguishable, never silent.

## 3. Fix

- **Preflight (new step 0, before Cargo):** `Resolve-RequiredCommand` throws
  (non-zero exit) naming any missing ffmpeg/ffprobe; WiX asserted via
  `Assert-WixTools` unless `-SkipMsi`. Fail-fast instead of building for
  ten minutes then warning.
- **Staging:** copies unconditional; staged files asserted present/non-empty.
- **Cargo:** explicit `$LASTEXITCODE` check (stale exe can no longer mask a
  failed build).
- **ZIP:** post-creation `Assert-ZipContains` reopens the archive and proves
  entries for the executable + ffmpeg + ffprobe — staging intent is no
  longer taken as evidence.
- **MSI:** default required — WiX missing fails preflight; candle/light
  failures throw (pre-existing); product asserted present/non-empty.
  `-SkipMsi` is the only skip path and is labelled everywhere.
- **Final validation (step 6):** dist exe, ZIP existence/entries, MSI
  existence (when required) + exact artifact paths/sizes reported;
  `VERSION.txt` gains `Mode:` and `MSI SHA256:` lines; SHA256SUMS lists
  ffmpeg/ffprobe unconditionally (they are required now).
- **Structure:** flow wrapped in `Invoke-ReleaseBuild`; dot-sourcing defines
  helpers without running a release (entry-point guard) — enables unit
  tests without a production build. Naming/architecture conventions
  (`OctaviusStudio-$Version-windows-x64.{zip,msi}`, dist layout) unchanged.

## 4. Exact changes

| File | Change |
|---|---|
| `packaging/scripts/build-release.ps1` (+133/−28) | `-SkipMsi` param; helpers (`Assert-RequiredFile`, `Resolve-RequiredCommand`, `Assert-WixTools`, `Get-ReleaseMode`, `Assert-ZipContains`); preflight; unconditional staging + asserts; ZIP entry validation; MSI gate; final validation + reporting; entry-point guard |
| `packaging/scripts/build-release.Tests.ps1` (new) | 15 Pester tests (v3 syntax) |

## 5. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Inspect script + invokers + docs | Only invocation convention `-Version`; mandatory set determined (§2) |
| 2 | Implement preflight/gates/validation/guard | Complete |
| 3 | Dot-source smoke check | Helpers defined, release not run; mode strings correct |
| 4 | Pester run 1 | 13/15 — failures: Pester 3.4 `Should Throw "*pattern*"` literal-match quirk (test-side); shared ZIP stage fixture leaked ffprobe into negative case (test-side); subprocess stderr became terminating RemoteException under `$ErrorActionPreference=Stop` (test-side) |
| 5 | Fix tests (captured-message matches, per-test temp dirs, Start-Process redirects) | — |
| 6 | Pester run 2 | **15/15 pass** |

**Total attempts: 6.** No production build run; no dependencies installed.

Coverage vs brief: present→ZIP-both ✓ (unit entry proof) · ffmpeg missing ✓ ·
ffprobe missing ✓ · ZIP failure/empty detected ✓ · MSI+WiX-available must
produce (helper + assert; full MSI compile not run — would need WiX +
production staging) · MSI-requested/WiX-absent explicit failure ✓ (helper +
preflight semantics; machine genuinely lacks WiX) · explicit ZIP-only mode ✓ ·
final validation missing/empty ✓ · end-to-end subprocess exit≠0 naming
ffmpeg with empty PATH ✓ (proves `-File` entry point + preflight ordering).

## 6. Remaining packaging risks (recorded)

1. **FFmpeg discovery is still PATH-based** (docs plan wants pinned/bundled
   staging): presence is now enforced, but *which* ffmpeg (version/licence
   build) is not pinned by this script. Pre-existing; separate hardening item.
2. **MSI build itself untested end-to-end here** (WiX absent on this machine;
   candle/light invocation unchanged except gating/asserts). Release
   qualification still requires one real run on a WiX-equipped machine.
3. **Compress-Archive `$LASTEXITCODE` check is vestigial** (cmdlet failures
   throw under `Stop`); the ZIP-entry reopen validation is the real guard.
4. GStreamer/browser staging remain throw-on-missing (unchanged); their
   post-staging asserts predate F-04.
5. `tauri/custom-protocol` step-1 flag and other build-content issues are
   outside F-04 scope (see Audit_03 lineage), untouched.

## 7. State summary (eight-state rule)

Implemented (**source-fixed**) · Unit-tested: **executed, 15/15 Pester pass
incl. subprocess preflight failure** · Contract-tested: n/a (no prior
packaging tests existed) · Integration-tested: partial (script entry point
exercised to preflight failure; no full release) · E2E-tested: no ·
Independently audited: no · Deferred: §6 items · **Not release-qualified: yes
— no production release build was run.**

**Stopping here. F-07 not started, pending review.**
