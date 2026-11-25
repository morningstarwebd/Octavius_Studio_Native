# Octavius Studio — Installer and Testing Plan (in simple words)

This file explains the same plan as `NATIVE_INSTALLER_AND_CROSS_OS_VERIFICATION_PLAN.md`,
but in plain everyday language. The detailed file is kept for the actual work. Nothing is
removed — only the words are simpler.

---

## 1. The goal — what we are trying to do

We want to give people a way to **install Octavius Studio** on a Windows computer, a Mac, or a
Linux computer, and we want to **check that it really works** on all three.

We only have **one Windows 11 computer**. We do not have a Mac or a Linux laptop. We also want to
use **only free tools**.

So the goal is:

1. Make **one real program** — the new native Rust/GPUI editor — the thing we ship.
2. Pack the **Python caption feature** (auto-captions and clipping) into the installer, so the user
   does not have to install Python or type commands.
3. Make **one installer for each operating system**: Windows, macOS, Linux. One single file that
   installs on all three does not exist — anyone who says otherwise is wrong.
4. **Prove** that the install, the start-up, and the caption feature work on all three systems.
5. Be **honest** about what we could not check.

### The choices you already made

| Question | Your answer |
|---|---|
| Is the GitHub repository public or private? | Private |
| Do you have a Windows signing certificate and an Apple Developer account? | No, not yet |
| How should the big AI models (2–3 GB) be delivered? | Download them the first time they are needed |
| Which app is the real product now? | The native Rust/GPUI app; the Tauri web-wrapper is old |
| What hardware do we have? | Only one Windows 11 machine |
| Money for tools? | Free methods only |

---

## 2. Where we are today

### 2.1 There are two old packaging attempts, and one new direction

- **Tauri version:** a web view wrapped inside a desktop window. It was built on Windows and it did
  start successfully. Its files are in the handoff document. It is now the **old** path.
- **Old WiX/MSI version:** a script that builds an installer. It has a bug — it looks for ffmpeg on
  the computer's PATH instead of using the ffmpeg we ship. We can reuse this script for the new
  native app after fixing it.
- **New GPUI version:** a pure Rust program in `apps/native-gpui`. This is the **real product**. It
  has **no installer at all yet**. So packaging work starts here.

The Tauri settings about WebView2, web assets and web API routes are **not part of the new product**.
Do not waste time making them work for GPUI.

### 2.2 What the earlier Windows build taught us

A document called `PACKAGING_BUILD_HANDOFF.md` records a real Windows build. Useful lessons:

- The app stayed open for 12–15 seconds, logged no errors, and closed cleanly.
- The AI/caption features were **left out** of that build. So we have never shipped captions yet.
- Keep the good habit: **check pinned files before building, do a launch smoke test, save the logs,
  and say clearly which tests a human had to do by hand.**

### 2.3 The Python caption part is big and needs care

The folder `power-word-detection` is the caption engine. It uses heavy libraries: torch, whisperx,
faster-whisper, sentence-transformers, librosa, Groq. It downloads **2–3 GB of AI models** the first
time it runs, and it needs a **Groq API key**.

Today it is started by a web route (`caption-backend/route.ts`) that creates a Python virtual
environment, installs packages with `pip`, starts a server on port 8000, and waits for it. That is
a **development setup**, not something we can give to a user.

So we must change it: the Rust program will start and stop the Python part itself, and the user will
never run `pip`.

### 2.4 A rule conflict we must write down

The project rules say "do not build features with Python." But two project documents say the caption
generation part **stays in Python** and should be bundled. You decided Python stays.

The fix is to write a short **decision note** that says exactly: Python is allowed to do caption and
clipping inference only; Rust owns everything else (starting/stopping Python, checking files,
saving projects, talking to the UI). Without this note, later reviews will keep flagging it.

### 2.5 One document that is not our task

`docs/AGENTS.md` contains instructions for a different job (an audio-engine mission). It says "never
ask the user questions." That document is just repo content for another task. It does not override
our work here. We did not follow it.

---

## 3. The new design (simple picture)

```
The native Octavius program (Rust/GPUI)
  - draws the editor and does the video/audio work
  - starts the Python caption worker when needed
  - checks that every bundled file is the right one before starting
  - stops the Python worker when the app closes
  - if the Python worker crashes, restarts it a limited number of times
  - talks to Python over a local connection inside the computer
        |
        v
The Python caption worker
  - starts through one simple command; no pip, no virtual environment setup
  - gets its port number and file paths from the Rust program
  - stops cleanly when asked
  - writes clear logs
  - downloads the AI models on first use, checks they are correct
```

Next to the program we ship a folder containing:

- the Python runtime (Python itself, already prepared for each operating system),
- all the Python libraries already installed,
- the caption engine code,
- ffmpeg and ffprobe,
- a small **file list** (`sidecar-manifest.json`) with version numbers and SHA256 fingerprints.

Before starting the Python worker, Rust compares the real files with that list. If anything is
missing or wrong, it refuses to start and shows a clear error. That is safer than silently using a
broken setup.

**Why not turn Python into one single .exe file?** Because tools like torch and whisperx often break
when frozen that way. Shipping a ready-made folder with Python inside is much more reliable.

---

## 4. The installers

| Computer | Installer we will make | Notes |
|---|---|---|
| Windows | NSIS `setup.exe` (main) and/or WiX MSI | Fix the old script: point it at the new Rust program and use the ffmpeg we bundle, not one found on the computer |
| macOS | `.app` inside a `.dmg` | Two builds: one for Intel Macs, one for Apple Silicon Macs. Apple will block unsigned apps unless the user overrides |
| Linux | AppImage (main), plus `.deb` as a backup | AppImage needs FUSE on some systems; the backup helps those systems |

We keep **one** installer track. The Tauri installer work becomes history only.

Things that can break on another operating system and must be checked in CI:

- Linux needs some system libraries to build GPUI (Wayland, X11, XKB, ALSA).
- macOS needs Python libraries built for the correct chip (Intel vs Apple Silicon).
- Windows uses backslashes in paths; Linux and macOS use slashes and capital letters matter.

---

## 5. How we deliver the big AI models

You chose: **download them the first time they are needed.**

Rules:

- Write down the exact model names, download addresses and SHA256 fingerprints in the manifest.
- Download into a folder belonging to the **user**, not the install folder. This avoids permission
  errors on all three systems.
- Check the fingerprint. If it is wrong, delete the file and show a clear error. Never silently use
  a bad file.
- Show a clear "downloading models" message with Cancel and Retry.
- Never put the Groq API key inside the app. The user enters it in settings.
- Later we can make a separate large offline installer that includes the models.

---

## 6. How to test other systems with only one Windows computer

### 6.1 The main idea

Your Windows computer is only one data point. The real proof for Mac and Linux comes from
**computers at GitHub that run automatically for us**. We do not have to buy those computers.

### 6.2 Free virtual machines you can use here

| Tool | Costs money? | What it does | Limit |
|---|---|---|---|
| WSL2 | Free, already in Windows 11 | Fast way to build for Linux and test the Python part | No screen, not a real installer test |
| VirtualBox | Free | A full Ubuntu computer inside your computer | Slower |
| VMware Player | Free for personal use | Same, faster | Not for commercial product work |
| Hyper-V | Free if you have Windows 11 Pro/Enterprise | Best speed | Not on Windows 11 Home |
| Docker | Free | Checks Linux builds | Not an installer or screen test |

**A macOS virtual machine on Windows is not a legal or practical option.** Do not try. GitHub's Mac
computers are the only free practical way.

### 6.3 GitHub's free allowance (checked from GitHub's own docs in 2026)

A **private GitHub repository gets $12 of free computing each month.** It is counted in dollars,
not minutes. The prices taken from that $12 are:

| Computer type | Price per minute | What $12 buys |
|---|---|---|
| Small Linux (`ubuntu-slim`) | $0.002 | about 6,000 minutes |
| Normal Linux (`ubuntu-latest`) | $0.006 | about 2,000 minutes |
| Windows | $0.010 | about 1,200 minutes |
| **macOS** | **$0.062** | **about 193 minutes** |

Two important free facts:

- **Runners on your own computer are completely free** and do not use the $12. We can install the
  free GitHub runner on your Windows machine and run Windows checks as often as we like.
- Public repositories get free unlimited runners — but ours is private, so this does not help.

**Careful with saved files:** a free private repository only gets **500 MB of saved test files**.
Our installers will be much bigger than that. So we upload only the small test report and logs, and
put the big installers somewhere else. Delete saved files after each run.

### 6.4 When to run which checks (free-safe plan)

| When | What runs | Cost |
|---|---|---|
| Every change/PR | Small Linux checks, normal Linux build + test, and Windows on **your own free runner** | Almost nothing |
| On a release, or once a month by hand | Mac Intel build + test, and Mac Apple Silicon build + test, with caching so each finishes in 10–15 minutes | about $1.25–$1.85 per run |

**Never run the Mac job on every change** — it would use up the whole $12 in a few days.

### 6.5 The self-test (no clicking needed)

The project rules say not to automate the graphical interface. So we add a test mode that runs with
no screen: `OCTAVIUS_SELF_TEST=1 octavius-gpui`. It writes a small JSON report and exits with code 0
when everything passes. It checks:

1. the file list exists, every SHA256 fingerprint is correct, nothing says `REPLACE_ME`;
2. ffmpeg and ffprobe run and report their version;
3. the bundled Python can import torch and whisperx (this catches wrong-chip libraries);
4. the Python worker starts on a free port and its `/health` answer says "ok";
5. a small made-up audio file goes through the real caption pipeline in dry-run mode — no API key,
   no internet;
6. a project is created, saved, reopened, and checked for damage;
7. the app closes and leaves **no Python processes behind**;
8. we kill the Python worker and confirm the app restarts it a limited number of times.

This gives us real proof on Windows, Linux, Intel Mac and Apple Silicon Mac without touching the GUI.

### 6.6 What we cannot prove for free

| Thing | Honest answer |
|---|---|
| Install, start, worker, saving on Windows/Linux/Mac | We can prove it with the tests above |
| How the Mac/Linux **screen** looks | We cannot check without a human on that system |
| Real graphics card, sound hardware, 4K video tests | Windows by hand only; the 4K file is still missing |
| "Installs with no warnings at all" | We cannot say this without paid signing |
| Windows signing certificate / Apple notarization | Not free. The free SignPath option is only for open-source projects; ours is private |

Until we pay for signing, we must document the override steps: on Windows click "More info → Run
anyway"; on macOS run `xattr -d com.apple.quarantine ...` or right-click and choose Open.

---

## 7. The work, step by step

1. **Write the decisions down.** GPUI is the product; Python is allowed only for caption/clipping;
   models download on first use; unsigned for now; free-only CI schedule; one installer track.
2. **Make the Python part ready to ship.** One simple start command, no `pip` at run time, clean
   stop, clear logs, dry-run test mode, file list. Finished when its tests pass offline.
3. **Connect it to the Rust program.** Start it, watch it, restart it if needed, verify files, and
   make the Auto Caption window actually generate captions. Finished when a Windows manual test
   really produces captions.
4. **Build the installers.** Fix the Windows script, add the Mac app/dmg and the Linux AppImage/deb.
   Finished when Windows builds and CI produces Mac/Linux files.
5. **Add the automatic checks.** Cheap checks on every change; Mac checks on releases and once a
   month. Finished when all jobs are green and reports are saved.
6. **Prepare the release.** Write the unsigned warnings, do the Windows manual test, ask testers on
   Mac/Linux if possible, and publish with a clear list of limitations.

---

## 8. How to report results

Use these words honestly, never just "done":

`Implemented` · `Unit-tested` · `Contract-tested` · `Integration-tested` · `E2E-tested` ·
`Independently audited` · `Deferred` · `Not implemented`

For this project:

- Automatic self-test → **Integration-tested** on four systems.
- Windows manual screen test → **E2E-tested on Windows only**.
- Mac/Linux screen test → **Deferred** until someone with that computer tests it.
- Signed installer → **Deferred** because we have no certificate.

Always show the actual test report. Never say "works everywhere" when no runner checked it.

---

## 9. Where the evidence lives

| File | Why we mention it |
|---|---|
| `apps/native-gpui/Cargo.toml` | Shows the new Rust program and its pinned libraries |
| `DECISIONS_GPUI_PORT.md` | Decisions made for the GPUI port |
| `GPUI_PORT_CHECKLIST.md` | Shows the Auto Caption window is only a UI stub |
| `docs/60_RELEASE/release/PACKAGING_DELIVERY_INVESTIGATION.md` | Earlier Windows packaging findings |
| `docs/60_RELEASE/release/PACKAGING_BUILD_HANDOFF.md` | Earlier Windows build, launch test, AI features missing |
| `apps/desktop/src-tauri/tauri.conf.json` | Old Tauri settings (legacy now) |
| `packaging/scripts/build-release.ps1`, `packaging/wix/Product.wxs` | Old Windows installer script to fix and reuse |
| `power-word-detection/README.md`, `requirements.txt` | Heavy libraries, model downloads, API key |
| `apps/editor-ui/src/app/api/caption-backend/route.ts` | Old web way of starting Python, to replace |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/general/RUST_CONVERSION_LEDGER.md` | Says the Python caption part stays |
| `docs/40_ARCHITECTURE_SURVEYS/story/history.md` | Says a managed Python caption sidecar is the target |
| `docs/AGENTS.md` | A different task's instructions — not ours |
| `.github/workflows/` | Existing automatic-check files to extend |
| GitHub Actions billing and runner docs (read 2026-11-25) | The $12, $0.062/min, 500 MB and free-runner facts |
