# Octavius Studio — Native Installer & Cross-OS Verification Plan

> **Status:** strategy/analysis document. Written 2026-11-25 after a scoped investigation of the
> repository, the existing packaging work, the Python caption engine, the GPUI port and the current
> GitHub Actions billing rules. **No code was changed by this document.** It is the plan to be
> executed in the phases at the end.

---

## 0. Goal (read this first)

**Goal:** Produce installers for Octavius Studio that a person can install on **Windows, macOS and
Linux** with as few errors as possible, and **verify** that the app, the native engine and the
Python-based features (auto-caption, clipping) actually work on all three operating systems —
**while owning only one Windows 11 machine and using only free methods.**

Concretely, the goal decomposes into five things:

1. **One shipping binary** — the native Rust/GPUI editor (`apps/native-gpui`, `octavius-gpui`),
   not the Tauri/WebView wrapper.
2. **A managed Python sidecar** — `power-word-detection` packaged as a self-contained per-OS
   payload (runtime + wheels + app code + ffmpeg), owned and supervised by Rust, never installed
   with `pip` at the user's machine.
3. **One installer per OS** — Windows MSI/NSIS, macOS `.app`/`.dmg`, Linux AppImage/`.deb`.
   A single file that installs everywhere does not exist.
4. **Verifiable evidence on all three OSes** — build, install, launch, sidecar health, IPC,
   persistence and cleanup proven on real hosted runners, not assumed.
5. **Honest limitations** — unsigned installs, unverified Mac/Linux GUI visuals, and
   download-on-first-use models must be labeled, not hidden.

**Constraint set given by the owner (2026-11-25):**

| Decision | Owner's answer |
|---|---|
| Repository visibility | **Private** |
| Code signing / Apple Developer ID | **Neither available** |
| 2–3 GB WhisperX/sentence-transformer models | **Download on first use** (pinned + SHA256-verified) |
| Installer track | **GPUI/native Rust is the shipping target**; Tauri is the old wrapped workspace |
| Hardware available | One Windows 11 physical machine |
| Budget | **Free methods only** |

---

## 1. Where we are today (verified repo state)

### 1.1 Two packaging tracks exist, and one is now legacy

| Track | Artifacts | Status |
|---|---|---|
| **Tauri** (`apps/desktop/src-tauri/tauri.conf.json`) | `octavius-tauri-shell.exe` (~95 MB), MSI (~549 MB), NSIS setup (~465 MB) | Built and launched successfully on Windows; `docs/60_RELEASE/release/PACKAGING_BUILD_HANDOFF.md` |
| **Old WiX/MSI** (`packaging/scripts/build-release.ps1`, `packaging/wix/Product.wxs`) | `OctaviusStudio.exe` + portable ZIP + MSI | Points at the old `apps/desktop` binary; stages ffmpeg from `PATH` (a defect); now the *foundation* for the native track, not a competing product |
| **GPUI** (`apps/native-gpui`, standalone workspace) | none | The future shipping product; **zero packaging exists** |

`apps/native-gpui/Cargo.toml`: standalone `[workspace]`, `gpui = "=0.2.2"` (pinned decision D1),
`wgpu = "0.19"`, reuses `octavius-app`, `octavius-core`, `ner-gpu` by path. Windows build embeds a
per-monitor DPI-awareness manifest via `embed-resource = "3.0"`. `DECISIONS_GPUI_PORT.md` records
"zero Rune dependencies", strict GPUI pin, no commits during porting, and visual parity rules.
`GPUI_PORT_CHECKLIST.md` §3 lists an **Auto Caption Modal** as "Integration-tested" — that is a UI
stub; the real generation backend is not wired.

**Consequence:** the Tauri bundler, WebView2 offline installer, CSP, `/api/*` routes and
`frontendDist: ../../editor-ui/out` are **not part of the shipping plan**. They remain valid only
for the web editor and the legacy Tauri dev shell. Do not spend effort making Tauri packaging work
for GPUI.

### 1.2 What the Tauri packaging investigation established (still useful evidence)

From `docs/60_RELEASE/release/PACKAGING_DELIVERY_INVESTIGATION.md`:

- **F1** — `frontendDist` is resolvable; a purpose-built `build-tauri.mjs` regenerates `out/`.
- **F2** — the `cargo metadata` failure was a PATH issue, not architecture.
- **F3** — the 15 `/api/*` routes (Pexels, transcription, captions, voices, uploads, research) are
  cloud/AI features, absent from the static artifact. Core preview uses typed Tauri IPC.
- **F4** — `build.rs` verifies `browser-runtime/` and ffmpeg on every build; bundle resources are
  present and pinned.

From `docs/60_RELEASE/release/PACKAGING_BUILD_HANDOFF.md`:

- Commands: `pnpm --dir apps/editor-ui build:tauri`, then `$env:PATH = "C:\Users\jishu\.cargo\bin;" + $env:PATH` and `pnpm --dir apps/desktop tauri build`.
- The packaged app launched, stayed alive 12–15 s, logged zero ERROR lines, closed gracefully.
- **The AI/caption features were explicitly out of scope** — the sidecar is not in the installer today.
- Manual GUI acceptance and a missing 4K source remain blockers.

This is the precedent to follow: **pinned manifests verified at build time, smoke launch with logs,
manual GUI acceptance labeled as such.**

### 1.3 The Python caption engine

`power-word-detection/`:

- `requirements.txt` pins `numpy`, `torch>=2.4`, `torchaudio>=2.4`, `whisperx>=3.1.2`,
  `faster-whisper>=1.0.3`, `groq`, `sentence-transformers>=3.1.1`, `librosa`, `pydub`, `fastapi`,
  `uvicorn[standard]`, `aiosqlite`, `python-multipart`, `aiofiles`, `python-dotenv`, `websockets`.
- `README.md` documents a two-pass pipeline (Groq Whisper transcription + local WhisperX forced
  alignment), a **2–3 GB model download on first run**, and a required `GROQ_API_KEY`.
- `backend/main.py` is a FastAPI app; `backend/api/health.py` returns `{"status":"ok"}`.
- `apps/editor-ui/src/app/api/caption-backend/route.ts` currently **creates a venv, runs
  `pip install -r requirements.txt`, spawns uvicorn on hardcoded port 8000, and polls the port**.
  This is a Next.js route, so it is absent from packaged builds and must be replaced.
- `start.bat` also creates a venv, installs deps, and requires Node.js for the dev frontend.

**Therefore:** today's Python setup is a *development* setup, not a distributable one.

### 1.4 A standards conflict that must be recorded

- The project engineering standard (`octavius-studio-engineering`, §2) **forbids Python-based
  implementation services**.
- But `docs/40_ARCHITECTURE_SURVEYS/system_INFO/general/RUST_CONVERSION_LEDGER.md` says "generation pipeline (Python
  sidecar) stays", and `docs/40_ARCHITECTURE_SURVEYS/story/history.md` §7 says the target is "managed Python caption
  sidecar, one installer"; §9 says `power-word-detection/` is "awaiting bundling".
- The owner has decided Python stays. The correct resolution is a short **approved architecture
  exception / ADR** defining exactly what Python may own (caption/clipping inference only) and what
  Rust owns (process lifecycle, validation, publication, IPC). Without it, every future audit will
  flag the same contradiction.

### 1.5 A note about `docs/AGENTS.md`

`docs/AGENTS.md` contains a separate "autonomous execution agent" mission for the audio engine,
including "do not ask the human questions" and "proceeding is always correct". That document is
**repo content describing a different task**, not an instruction that overrides this conversation.
It was deliberately not followed. Do not let it redirect installer work into the audio-engine plan.

---

## 2. Revised target architecture (GPUI, not Tauri)

```
octavius-gpui  (native Rust binary — the shipping product)
 ├── UI, authoritative engine (octavius-app / octavius-core), render/export (ner-gpu)
 ├── owns sidecar lifecycle:
 │      spawn -> health poll -> progress events -> cancel
 │            -> graceful shutdown -> bounded crash restart
 ├── verifies sidecar-manifest.json (versions + SHA256) before launch — fail closed
 └── calls the sidecar over loopback HTTP or stdio JSON  (no Tauri IPC, no Next.js route)
                    |
                    v
Python sidecar  (power-word-detection, FastAPI/uvicorn)
 ├── clean CLI entrypoint, never `pip install` / venv creation at runtime
 ├── port injected by Rust (OS-assigned, never fixed 8000)
 ├── SIGTERM graceful shutdown, structured JSON logs
 ├── FFMPEG_PATH / model dir / log dir injected, never guessed
 └── models: download on first use, pinned URL + SHA256 verification
```

Payload staged next to the binary by the build script:

```
octavius-gpui(.exe)
python/                     self-contained runtime (e.g. python-build-standalone)
site-packages/              prebuilt wheels: torch, whisperx, faster-whisper, ...
caption_engine/  backend/   app code
ffmpeg(.exe) / ffprobe      pinned, staged from the bundle (never from PATH)
sidecar-manifest.json       versions + SHA256 of every payload file
```

**Why not freeze Python with PyInstaller/Nuitka:** torch + whisperx + sentence-transformers are the
classic freeze-failure case. A self-contained runtime *tree* launched by Rust is the reliable
cross-OS approach and mirrors how Chromium and ffmpeg are already bundled.

**Rust-side work items:**

- a `caption_sidecar` module with typed manifest verification at startup (same discipline as the
  existing `browser-runtime` manifest check in `build.rs`);
- process supervision with bounded retries and guaranteed cleanup (zero orphan Python processes);
- a small typed client (HTTP or stdio JSON) used directly from GPUI code;
- wire the existing Auto Caption modal to real generation instead of leaving a stub.

**Python-side work items:**

- `python -m backend.serve` entrypoint (or equivalent) replacing reliance on the uvicorn CLI;
- injected config, no venv/pip at runtime, no CDN frontend dependency in the shipped payload;
- a **dry-run pipeline mode** using a generated WAV so tests need no network and no API key;
- emit a structured self-test report.

---

## 3. Installers per OS (native Rust binary)

| OS | Installer | Requirements / notes |
|---|---|---|
| Windows | **NSIS `setup.exe` (primary)** and/or **WiX v3 MSI** | Repoint `packaging/scripts/build-release.ps1` and `packaging/wix/Product.wxs` to `octavius-gpui.exe`; stage **pinned** ffmpeg from the bundle instead of `Get-Command ffmpeg`; no WebView2 offline installer needed; file association `.octproj` retained |
| macOS | `.app` bundle + `.dmg` | Hand-built `Contents/MacOS/octavius-gpui` + `Contents/Resources/payload`, `hdiutil`/`create-dmg`; separate `macos-15-intel` and `macos-15` (arm64) builds, or a universal binary; matching-arch Python wheels; unsigned → Gatekeeper quarantine |
| Linux | **AppImage (primary)** + `.deb`/`.tar.gz` fallback | `linuxdeploy` bundles binary + payload + ffmpeg; document FUSE requirement; fallback for systems without FUSE |

**Consolidation decision:** keep **one** installer track. Retire the Tauri packaging path for the
native product; keep `docs/60_RELEASE/release/` only as historical evidence. Maintaining both is how version
and path drift happens.

**Build-time cross-OS risks the CI must catch:**

- GPUI/wgpu on Linux needs system dev libraries (Wayland / X11 / XKB / ALSA) at build time —
  `ubuntu-latest` may need `apt install`.
- macOS needs matching-architecture torch/whisperx wheels.
- Windows path separators and case-sensitivity differences in payload paths.
- The old WiX script's `InstallScope="perMachine"` and `ProgramFilesFolder` require admin;
  an NSIS per-user mode avoids that for the primary installer.

---

## 4. Model delivery — download on first use (owner's choice)

- Pin exact model IDs, URLs and SHA256 values in `sidecar-manifest.json`.
- Download into a **per-user cache directory**, never the install directory (avoids permission
  failures on all three OSes).
- Verify SHA256 before accepting; on mismatch delete and return a clear typed error. No silent
  fallback, no "repair by overwriting".
- UI shows an explicit downloading state with cancel and retry; failures are reported accurately,
  never swallowed into "Saved".
- Keep a separate optional "offline installer with models" artifact for later — not in the main path.
- Never bake `GROQ_API_KEY` into the app; the user supplies it in settings.

---

## 5. Verification strategy — how to test other OSes with one Windows machine

### 5.1 The central principle

> Your Windows 11 machine is one data point. Real Mac/Linux verification comes from hosted CI
> runners, not from your laptop.

### 5.2 Free local virtualization

| Tool | Cost | Use | Limit |
|---|---|---|---|
| **WSL2** | Free, built into Windows 11 | Fast Linux compile + Python sidecar self-test | No GUI, no real installer test |
| **VirtualBox** | Free (GPL) | Full Ubuntu VM: build, install AppImage, run self-test | Slower, no GPU |
| **VMware Workstation Player** | Free for personal/non-commercial use | Same, faster | Not for commercial product work |
| **Hyper-V** | Included with Windows 11 Pro/Enterprise | Best VM performance | Not on Windows 11 Home |
| Docker / Podman | Free | Linux dependency/build checks | Container is not an installer/GUI test |

**macOS VM on Windows:** not legally available; Apple Silicon cannot be emulated. Do not spend
time on it. GitHub's macOS runners are the only practical free macOS path.

### 5.3 GitHub Actions — verified 2026 free-tier facts

Official GitHub docs fetched 2026-11-25:

- GitHub Free private repositories include **$12 USD of compute per month** (not a fixed minute count).
- Per-minute rates deducted from that allowance:

| Runner | Rate | $12 buys alone |
|---|---|---|
| `ubuntu-slim` (1-core, 15-min cap) | $0.002/min | ~6,000 min |
| `ubuntu-latest` (2-core private) | $0.006/min | ~2,000 min |
| Windows 2-core | $0.010/min | ~1,200 min |
| macOS 3–4 core (Intel or M1) | $0.062/min | ~193 min |

- **Standard runners in public repositories are free and unlimited.** (Repo is private — not applicable.)
- **Self-hosted runners are free and do not consume the $12.** Install the free `actions-runner` on
  the Windows 11 box → unlimited free Windows CI.
- Artifact/cache storage: **500 MB artifact storage** on GitHub Free, 10 GB cache per repo. Storage
  charges accrue hourly until artifacts are deleted.

### 5.4 Free-safe CI schedule

| Trigger | Jobs | Why / cost |
|---|---|---|
| Every PR | `ubuntu-slim` static checks; `ubuntu-latest` build + self-test; **self-hosted Windows runner** on the owner's machine | Cheap; Windows is $0 |
| Release tag / monthly manual `workflow_dispatch` | `macos-15-intel` + `macos-15` (arm64) build + install + self-test, with caching to keep each job ≤10–15 min | ~$1.25–$1.85 per dual-arch run |
| All runs | Upload **only** `self-test-report.json` + logs as artifacts | Installers are far larger than 500 MB — put them on Releases/external storage and delete small artifacts promptly |

**Do not run macOS on every PR** — at $0.062/min it would consume the whole monthly allowance in days.

### 5.5 Headless self-test (no GUI automation)

The project forbids GUI automation, so verification uses a non-GUI diagnostic mode:
`OCTAVIUS_SELF_TEST=1 octavius-gpui` runs checks and writes `self-test-report.json`, exit 0 on pass:

1. manifest present; every payload SHA256 matches; no `REPLACE_ME`; versions pinned;
2. ffmpeg/ffprobe execute and report a version;
3. Python runtime executes and imports torch/whisperx (catches wrong-arch wheels);
4. sidecar starts on an OS-assigned port; `/health` returns `{"status":"ok"}`;
5. a synthetic WAV goes through the real caption pipeline in dry-run mode (no API key, no network);
6. project create → save → reopen through `octavius-app` + VCS integrity check;
7. graceful shutdown leaves **zero orphan Python processes**;
8. simulated sidecar kill → bounded restart works.

This is genuine integration evidence of the packaged artifact on Windows, Linux, macOS Intel and
macOS ARM without touching the GUI.

### 5.6 Evidence gates

| Stage | Evidence | Pass condition |
|---|---|---|
| Build | CI log + artifact hash | exit 0, artifact exists |
| Install | CI log | silent install exit 0, files at expected paths |
| Launch | `self-test-report.json` | exit 0, zero ERROR lines |
| Sidecar | same report | health + synthetic job pass |
| IPC + persistence | same report | round-trip + reopen integrity pass |
| Cleanup | process list | zero orphan Python processes |
| Signing | `signtool verify` / `spctl -a` / checksums | verified (currently **deferred**) |
| GUI | manual report / tester report | Windows only for now |

### 5.7 What cannot be verified for free

| Item | Status |
|---|---|
| Build + install + launch + sidecar + wire + persistence on Windows/Linux/Mac | Verifiable via CI (Mac on release/manual schedule) |
| GUI visual correctness on Mac/Linux | **Not verifiable** without a human on that OS — declare deferred |
| GPU/audio hardware, 4K media scenarios | Windows manual only; the specified 4K source is still missing |
| "Installs with zero warnings on a fresh machine" | **Cannot claim** without signing/notarization |
| Trusted code signing / Apple notarization | **Not free** — SignPath free tier is for qualifying open-source projects only; this repo is private |
| macOS GUI on Windows hardware | No legal free method |

---

## 6. Phased execution plan

### Phase 0 — Decisions + ADRs (no code)
Record: GPUI is the shipping target and Tauri is legacy; Python-sidecar exception and ownership
boundary; download-on-first-use model policy; unsigned release with documented overrides; private-repo
CI tiering; one installer track; no `AGENTS.md` audio-engine scope creep.

### Phase 1 — Python engine sidecar-ready
CLI entrypoint, injected config, no runtime pip/venv, SIGTERM handling, structured logs, dry-run
self-test mode, manifest generation. **Exit:** `pytest` green and `python -m backend.serve --self-test`
passes offline without an API key.

### Phase 2 — Rust lifecycle + GPUI wire-up
Process manager, manifest verification (fail closed), crash/restart, loopback client, Auto Caption
modal connected to real generation. **Exit:** unit + contract + integration tests green; Windows
manual GUI smoke generates captions from the native app.

### Phase 3 — Native installers for GPUI
Repoint/fix the WiX + release script to `octavius-gpui.exe`; add macOS `.app`/`.dmg` and Linux
AppImage/`.deb` stages; pinned ffmpeg from the bundle; SHA256SUMS + SBOM. **Exit:** Windows installer
builds; CI produces Mac/Linux artifacts.

### Phase 4 — CI verification matrix + headless gate
Add `packaging-verification.yml` with §5.4's tiering. **Exit:** PR jobs green on Windows + Linux;
dual-arch macOS job green when manually dispatched; reports uploaded for every run.

### Phase 5 — Release hardening
Document unsigned override steps (Windows "More info → Run anyway"; macOS
`xattr -d com.apple.quarantine …`); manual Windows GUI acceptance; Mac/Linux beta testers; publish
with an explicit limitations list.

---

## 7. Reporting discipline

Per the project engineering standard, every claim must use one of these states:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

For this work specifically:

- CI headless self-test → **Integration-tested** on all four targets.
- Windows manual GUI → **E2E-tested on Windows only**.
- macOS/Linux GUI → **Deferred / Not implemented** until a tester exists.
- Signed/notarized install → **Deferred** (blocked on certificates).

Never claim production-ready because it compiles, integrated because a function exists, or verified
on an OS no runner actually exercised. Show the report, not the intention.

---

## 8. Evidence index (paths referenced in this document)

| Path | What it proves |
|---|---|
| `apps/native-gpui/Cargo.toml` | Standalone GPUI 0.2.2 workspace, pinned deps, DPI manifest |
| `DECISIONS_GPUI_PORT.md` | Port decisions, zero Rune, strict pin, stub policy |
| `GPUI_PORT_CHECKLIST.md` | Auto Caption modal is UI-level only |
| `docs/60_RELEASE/release/PACKAGING_DELIVERY_INVESTIGATION.md` | Tauri findings F1–F4, `/api/*` optionality |
| `docs/60_RELEASE/release/PACKAGING_BUILD_HANDOFF.md` | Windows installer artifacts, launch smoke, AI features excluded |
| `apps/desktop/src-tauri/tauri.conf.json` | Legacy bundled resources and WebView2 mode |
| `packaging/scripts/build-release.ps1`, `packaging/wix/Product.wxs` | Old WiX track to repoint/fix |
| `power-word-detection/README.md`, `requirements.txt` | Heavy deps, model downloads, API key, port 8000 |
| `power-word-detection/backend/api/health.py` | Health endpoint used by the self-test |
| `apps/editor-ui/src/app/api/caption-backend/route.ts` | Dev-only spawn/venv/pip path to replace |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/general/RUST_CONVERSION_LEDGER.md` | "Python sidecar stays" — standards conflict |
| `docs/40_ARCHITECTURE_SURVEYS/story/history.md` §7, §9 | "Managed Python caption sidecar, one installer"; "awaiting bundling" |
| `docs/AGENTS.md` | Unrelated audio-engine mission — not in scope |
| `.github/workflows/canonical-parity.yml`, `bridge-wiring-gate.yml` | Existing CI patterns to extend |
| GitHub Actions billing + runners docs (fetched 2026-11-25) | $12 private allowance, $0.062/min macOS, free self-hosted, 500 MB artifacts |
