# Bucket 2 — must fix, never remove

These are the places where the README contradicts the goal **because the product is not
ready yet**. Removing or disabling them would make the app look healthier while hiding a
real defect. The engineering standard forbids weakening validation to obtain a green
result, so every row below is a fix item.

Nothing in this file was changed. Each item needs its own verified work cycle.

---

## Release blockers

### 1. Bridge-wiring gate fails — `:1575-1597`, `:1717`

**What:** `node verify/bridge-wiring-gate.mjs --recount` reports **56 problems**:
34 UI invokes missing from the wired-surface allow-list, 3 events without entries,
8 stale entries, 8 entries without a provable contract test.

**Why it conflicts:** a mandatory CI gate is red. You cannot claim a verified native
build from source while the gate that checks UI-to-native wiring is failing.

**Fix:** reconcile `verify/bridge-wiring-allowlist.json`; add real contract tests that
quote the surface. Adding entries without contracts is explicitly not a fix.

**Safe to remove:** **No.** Deleting the gate is weakening validation.

---

### 2. Release script cannot build — `:1720`

**What:** `packaging/scripts/build-release.ps1` runs
`cargo build --release --bin OctaviusStudio` from `apps/desktop`, which has no
`Cargo.toml`; the only bin is `octavius-tauri-shell`.

**Why it conflicts:** the documented "build from source" path cannot produce an exe.

**Fix:** point the script at the real bin and workspace.

**Safe to remove:** **No.** This is the build itself.

---

### 3. MSI omits the browser runtime — `:1721`

**What:** the script stages Chromium into the ZIP, but `Product.wxs:13-26` installs only
three files: exe, ffmpeg, ffprobe.

**Why it conflicts:** an installed "native software" copy cannot run the browser agent
or any Chromium-backed surface.

**Fix:** add the staged Chromium tree to the installer payload.

**Safe to remove:** **No.** Removing the browser would destroy a user feature.

---

### 4. Fresh clone has no Chromium binary — `:1566-1569`, `:1729`

**What:** only `manifest.json` and `README.txt` are committed (`.gitignore:201-206`);
`build.rs:3-18` fails the build if the staged runtime or FFmpeg is incomplete.

**Why it conflicts:** "built from source" fails on a clean machine, which is precisely
the end user described in the goal.

**Fix:** document the staging step or commit a bootstrap that fetches the pinned,
SHA-256-checked runtime.

**Safe to remove:** **No.** Removing the build-failure guard would produce a broken app
that fails at runtime instead of build time.

---

## Correctness gates

### 5. Preview parity proof unrecorded — `:100`, `:1473`

**What:** `preview_default.rs:86` is `PREVIEW_DEFAULT = NativeOnly` and `:94` is
`PROOF_RECORDED = false`. The guard at `:113-139` rejects flipping the flag alone.

**Why it conflicts:** native preview is the default in the shipped app but the GATE 2
parity proof has not been recorded. The end user could see pixels that differ from the
export.

**Fix:** run the proof run (`verify/capture-preview.mjs` per the README), record the
evidence, then flip the policy through the guarded path.

**Safe to remove:** **No.** The flag exists to stop an unearned "proven" claim.

---

### 6. Built-in VCS is off in the shell — `:738`, `:1476`, `:1718`

**What:** `state/core.rs:34` is `VCS_ENABLED = false`; 34 VCS commands are registered
but `ensure_vcs_engine` returns "disabled in this build". The candidate-project pipeline
is library-only — no shell caller of `save_candidate_version` / `write_candidate`.

**Why it conflicts:** version control is listed as an implemented feature, yet the end
user of the compiled app cannot use it.

**Fix:** enable the switch and wire the candidate pipeline through the publication gate,
or intentionally defer it with honest UI text. Either way this is a decision and a fix,
not a deletion.

**Safe to remove:** **No.** Deleting VCS would destroy a feature.

---

### 7. Manual acceptance never performed — `:1733`

**What:** 12 click-through scenarios are written but were never executed against a built app.

**Why it conflicts:** there is no evidence the compiled product works for a real user.

**Fix:** execute the scenarios on a real build and record results.

**Safe to remove:** **No.** Deleting the checklist deletes the evidence plan.

---

## Housekeeping that blocks a distributable product

| # | README anchor | Problem | Fix | Safe to remove? |
|---|---|---|---|---|
| 8 | `:1730` | No root `LICENSE` tracked, though both Cargo workspaces declare MIT | Add the license file | No |
| 9 | `:1781-1782` | `docs/release/README.txt` referenced by the release script does not exist; copy step silently skips it | Fix the path or add the file | No |
| 10 | `:1643-1645` | `canonical-parity.yml` path filters name files that are now directories, so checks may not trigger | Update filters to directories | No |
| 11 | `:1722` | `pnpm test` relies on shell glob expansion; CI bypasses the script and nested goldens are excluded | Fix the script to be shell-independent | No |

---

## Rule applied throughout

An incomplete feature, a red gate, or a disabled switch is **deferred work**, not
clutter. The test for removability was always: *"would an end user lose a capability or
would we simply stop seeing a problem?"* If the answer is the second one, the item stays
and gets fixed.
