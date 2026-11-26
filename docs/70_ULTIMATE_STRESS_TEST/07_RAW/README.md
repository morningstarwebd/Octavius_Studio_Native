# 07_RAW — captured evidence only

This is the evidence vault. Nothing here is invented, simulated, rewritten or deleted
after capture. Every file is hashed in `../05_CAPTURE/EVIDENCE_MANIFEST.md`.

## Layout

| Folder | Contents |
|---|---|
| `<RUN>/logs/` | process stdout/stderr, renderer console, WS frames, transcripts, generation log |
| `<RUN>/steps/` | one JSON per executed step |
| `<RUN>/captures/` | screenshots, including full beyond-viewport timeline captures |
| `<RUN>/traces/` | CDP tracing output per phase |
| `<RUN>/snapshots/` | `pre_test/`, `CK0`–`CK7`, `final/` — project, store, perf probe, trace + `.sha256` |
| `<RUN>/exports/` | real export outputs, connector ZIPs, native temp copies + `.sha256` |
| `<RUN>/media/` | generated M01–M48 and `probe/`, `failed/`, `corrupt/` |

## Rules

- Run id: `ULT-<YYYYMMDD>-<HHMMSS>-<lane>`; resumes append `-R2`, `-R3`.
- Media binaries are **not committed** (GitHub 100 MB limit) but are hashed and listed.
- Failed captures are kept as `FAILED_<name>.txt`; never silently omitted.
- Redaction for published reports is done on a **copy**; originals remain untouched.
- No `%TEMP%`/ignored-path artifact is allowed to remain only outside this tree. Native
  temp staging is copied here before teardown with its original path recorded.
- This directory is the answer to "we don't want anything outside our eyes": if it is
  not here and in the manifest, it did not happen.
