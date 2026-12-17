# EXECUTION ORDER 01 — COMPLETION REPORT

**Batch:** Baseline + first dead-code removal — unused Transit DAW engine, cpal fork preserved.
**Scope rule:** code-level evidence only. No claim below rests on project documentation; documentation was inspected only to find references that could break (tests, packaging, scripts).
**Branch / base:** `rename/catalogue-rebrand` at `838c75a0fca3c4835f96d9fd8f5b0b683313a178`
**Commit:** `0ce17d349fd7cfddb7dd56130178859d8ad7d155`

All raw evidence is under `docs/architecture-replacement-audit/baseline/` (untracked).

**Closure update:** the three items left open by review (full post-change playback suite, CI gates, editor cold-start smoke) are addressed in `EXECUTION_01_CLOSURE_ADDENDUM.md`; §§6–8 below retain the original as-run record and are superseded where the addendum says so.

---

## 0. Part A rule compliance (short)

| Rule | How it was applied |
|---|---|
| One owner per responsibility ≠ identical execution loop | Not triggered; no subsystem was re-architected in this batch. |
| GStreamer owns decode, not the editing clock / every scheduler | Decoder, preview, timeline untouched. |
| GPU-first ≠ GPU-only; classify CPU code first | No CPU renderer/compositor code touched. |
| Explicit Skia Paragraph vs Rustybuzz/ICU4X ownership | Text rendering untouched. |
| GStreamer buffer ≠ rendered-preview cache | Preview cache untouched. |
| Asset store separate from Git history | No persistence/VCS/LFS work. |
| Keep portable manifest; no SQLite without demonstrated advantage | No persistence change. |
| Unregistered ≠ dead | Before deletion, every transit crate was checked against Rust imports/qualified paths, crate manifests, workspace globs, build scripts, shell + export manifests, TS sources, tests, scripts, CI workflows and packaging config. All 32 crates had zero product dependency edges; only workspace membership and two unused shell dependency lines existed. `craft-docpath` (Octavius-owned, MIT OR Apache-2.0) was verified to have zero dependants in any manifest or source before removal. |
| Line count is not evidence | Counts are reported for accounting only; the deletion decision rests on the dependency/reference graph. |
| Every deletion states removed + remaining responsibilities | Section 3/4 below. |

---

## 1. Baseline evidence (recorded before any edit)

### 1.1 Repository and environment

| Item | Value |
|---|---|
| HEAD | `838c75a0fca3c4835f96d9fd8f5b0b683313a178` |
| Branch | `rename/catalogue-rebrand` |
| `git status --short` before edits | only `?? docs/architecture-replacement-audit/`, `?? docs/quality-audit/`, `?? packaging/output.msi` (no modified tracked files) |
| OS | Windows 10.0.26300.9974, 8 logical CPUs, 8,419,024,896 bytes RAM |
| Disk | D: 69.99 GB free at start (60 GB at end) |
| Toolchain | rustc 1.97.1, cargo 1.97.1, Node v22.23.4, pnpm 10.30.2, npm 10.9.9 |
| Cargo config (`.cargo/config.toml`) | `[build] jobs = 1`; env `CARGO_TARGET_DIR=D:\octavius-tauri-target`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`; GStreamer env vars |
| Toolchain file | `rust-toolchain.toml`: stable, rustfmt + clippy, target `x86_64-pc-windows-msvc` |
| libclang | Environment `LIBCLANG_PATH` points at a **missing** directory (`...\Temp\octavius-tools\libclang\libclang-18.1.1.data\platlib\clang\native`). A working `libclang.dll` (83,988,992 bytes) exists at `C:\Users\jishu\AppData\Roaming\Python\Python312\site-packages\clang\native`; all shell builds/tests used `LIBCLANG_PATH` pointing there. |
| Workspaces | `rust/engine` (47 members before), `rust/export` (20 members, path-dep only), `apps/desktop/src-tauri` (own workspace, 1 member) |

### 1.2 Workspace membership and dependency graphs (before)

| Artifact | Result |
|---|---|
| `engine_metadata_before.json` | 47 workspace members = 15 product crates + 31 `transit-*` + `craft-docpath` |
| `shell_metadata_before.json` | 1 member `octavius-tauri-shell`; dependency edges to `transit-audio-backend`, `transit-audio-wasapi` |
| `engine_tree_before.txt` | 1,497 lines; 124 lines mention `transit-` |
| `shell_tree_before.txt` | 2,008 lines; 4 lines mention `transit-` (`transit-audio-backend`, `transit-audio-wasapi`, `transit-rt`, edge) |
| `export_tree_before.txt` | 1,271 lines; no Transit references |
| `rust/engine/Cargo.lock` | 617 packages; 33 = `cpal` + `craft-docpath` + 31 `transit-*` |
| `apps/desktop/src-tauri/Cargo.lock` | 905 packages; 4 = `cpal` + `transit-audio-backend` + `transit-audio-wasapi` + `transit-rt` |

Reference checks before deletion (all `git grep`, tracked files):

- No Rust/TS source outside `rust/engine/vendor/transit` imports or calls `transit_*` / `craft_docpath`.
- No crate manifest in `rust/engine/crates/*` or `rust/export/crates/*` depends on any `transit-*` or `craft-docpath`.
- Shell `Cargo.toml` declared `transit-audio-backend` and `transit-audio-wasapi` (lines 114–115) with **zero** code references.
- No CI workflow (`.github/workflows/bridge-wiring-gate.yml`, `canonical-parity.yml`), packaging config (`tauri.conf.json` resources = browser-runtime, ffmpeg, gstreamer-runtime), script, or test referenced the Transit crates.
- The only non-doc, non-vendor references were: the two shell dependency lines, the two `[patch.crates-io]` paths, `rust/engine/Cargo.toml` members, `.gitignore` comment, and the attribution test/fixture pinning `rust/engine/vendor/transit/TRANSIT-ATTRIBUTION.md` (hash + required `# Attribution`).
- cpal consumers: `rust/engine/crates/octavius-playback/Cargo.toml` (`cpal = { workspace = true, optional = true }`, feature `audio-device = ["cpal"]`); code uses `cpal::default_host()`, `default_output_device()`, `build_output_stream` in `audio_session.rs` and `audio_sink.rs`. Shell enables `octavius-playback` feature `audio-device`.

### 1.3 Baseline commands and results

| Check | Command | Baseline result | Log |
|---|---|---|---|
| Editor typecheck | `pnpm --dir apps/editor-ui typecheck` | exit 0 | `editor_typecheck_before.txt` |
| Editor tests | `pnpm --dir apps/editor-ui test` | exit 1 — tests 4144, suites 54, pass 4115, **fail 29** (pre-existing) | `editor_test_before.txt` |
| Shell build, attempt 1 | `cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml` | exit 101 — `whisper-rs-sys v0.13.1` build script failed in bindgen: libclang not found (env path missing); 511 crates compiled first | `shell_build_before.log` |
| Shell build, retry | same with `LIBCLANG_PATH=<python clang native>` | **exit 0**, `Finished dev profile in 14m 56s`; 60 warning lines, `octavius-tauri-shell (lib) generated 6 warnings` | `shell_build_before_retry.log` |
| Playback tests | `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-playback --features audio-device` | exit 101 — **253 tests: 242 passed, 10 failed, 1 ignored**, finished in 626.72 s (pre-existing failures, listed below) | `engine_playback_test_before.log` |
| Audio-device smoke | standalone temp crate using `cpal = { path = .../rust/engine/vendor/transit/crates/cpal }` | **exit 0**, real WASAPI device opened, stream built/played/dropped | `audio_device_smoke_before.log` |

Baseline playback test first attempt failed at build with a stale target-cache artifact (`libzerocopy-0f8e6898bd92d9f3.rmeta` missing while compiling `half`). Repaired with `cargo clean -p zerocopy@0.8.57 --manifest-path rust/engine/Cargo.toml` and re-run; this was an environment cache issue, not a code failure.

**Pre-existing playback test failures (10, all present before any edit):**
1. `audio_session::sample_format_tests::every_sample_format_receives_identical_f32_math`
2. `audio_session::tests::batch_2b_stage_b_streaming_benchmark`
3. `audio_session::tests::deterministic_batch_7_preview_and_export_acceptance`
4. `audio_session::tests::stage_e_seek_to_destination_matches_continuous_playback_across_chains`
5. `export_chain::tests::export_project_to_mp4_smoke_runs_through`
6. `export_chain::tests::export_with_progress_reports_monotonic_frame_counts`
7. `scene::tests::auto_gpu_policy_initializes_once_and_reports_the_backend_that_rendered`
8. `scene::tests::device_loss_recovers_across_the_shared_boundary`
9. `scene::tests::shared_policy_reuses_a_warm_device_without_cold_init`
10. `transition_chain::tests::registry_kinds_resolve_through_aliases_in_evaluation`

**Pre-existing editor test failures (29):** recorded verbatim in `editor_test_before.txt` (`not ok` lines 1–29), including `tests\caption-creation-cp-honesty.test.ts` (file-level ENOENT on `src/features/editor/hooks/use-auto-caption.ts`) and `attribution and license files are present with their original contents` (fails on missing `filmcraft-main/ATTRIBUTION.md`). None are caused by this batch.

Baseline was established, so the deletion proceeded.

---

## 2. Corrected deletion accounting (Part B)

Metric definitions: **files** = tracked files at HEAD; **text lines** = `git diff --numstat` deleted lines for text files (no newline bytes in binaries); **binary files** = files git reports as binary; **Rust lines** = `.rs` files only.

| Category | Files | Text lines | Binary | Rust lines | Notes |
|---|---:|---:|---:|---:|---|
| Entirely unused code — 31 `transit-*` crates + `craft-docpath` (32 crates) | 1,551 | 485,937 | 15 | 363,939 | Zero product references/edges (section 1.2). Includes vendored C sources, Opus C sources, test fixtures/corpora. |
| Entirely unused declared shell dependencies | 2 manifest lines | — | — | — | `transit-audio-backend`, `transit-audio-wasapi` (plus transitive `transit-rt` dropped from shell lock). |
| Single-replaceable-call-site code | 0 | 0 | 0 | 0 | None. |
| Unique product functionality | 0 | 0 | 0 | 0 | None; no product code imported Transit. |
| Code requiring architectural replacement | 0 | 0 | 0 | 0 | None in this batch. |
| Documentation removed | 1 | 383 | 0 | 0 | Upstream `Readme.md`. |
| Generated/historical repository data | 6 untracked ignored files | 1,251 | — | — | `rust/engine/vendor/transit/logs/*.log`, never tracked; deleted from worktree only. `analysis-output/` historical reports left untouched. |
| **Total removed (tracked)** | **1,552** | **486,320** | **15** | **363,939** | 1,551 crate files + `Readme.md`; 1,218 `.rs` files removed. |
| Retained: cpal fork (relocated) | 89 | — | — | 15,198 (55 `.rs` files) | ~17.1k all-file lines; content byte-identical (digest below). |
| Retained: Transit attribution/licence records | 4 | 482 | 0 | 0 | `TRANSIT-ATTRIBUTION.md`, `TRANSIT-NOTICE.md`, `TRANSIT-LICENSE-MIT`, `TRANSIT-LICENSE-APACHE`. |

Gross tracked tree at HEAD: 1,645 files; 1,273 `.rs` files / 379,137 `.rs` lines. Net removed: **1,552 files, 486,320 text lines, 15 binary fixtures, 363,939 Rust lines**. Retained from the tree: 93 files (89 cpal + 4 attribution records). The earlier "478k" figure is superseded by these measured numbers.

**Not claiming "zero behaviour change" as proven.** The evidence supports: zero reachable product code paths referenced the removed crates (static reference/dependency analysis), and builds/smoke/audio tests below pass with identical outcomes. A full end-to-end editor playback session was not run in this batch.

Per-crate breakdown: `baseline/transit_removal_accounting.tsv` (33 rows).

---

## 3. Exact removal list (Part D)

### 3.1 Manifests modified (8 inserted lines total)

`rust/engine/Cargo.toml`
- Removed workspace members `"vendor/transit/crates/transit-*"` and `"vendor/transit/crates/craft-docpath"` plus the Transit comment block (6 lines).
- `[patch.crates-io] cpal`: `"vendor/transit/crates/cpal"` → `"../vendor/cpal"`; comment rewritten (4 lines).
- Members after: 15 product crates.

`apps/desktop/src-tauri/Cargo.toml`
- Removed lines:
  - `transit-audio-backend = { path = "../../../rust/engine/vendor/transit/crates/transit-audio-backend" }`
  - `transit-audio-wasapi = { path = "../../../rust/engine/vendor/transit/crates/transit-audio-wasapi" }`
- `[patch.crates-io] cpal`: `"../../../rust/engine/vendor/transit/crates/cpal"` → `"../../../rust/vendor/cpal"`; comment rewritten (4 lines).

### 3.2 Tracked files deleted (1,552)

- 31 `transit-*` crates and `craft-docpath` under `rust/engine/vendor/transit/crates/` — 1,551 files, 485,937 text lines, 15 binary fixtures, 363,939 Rust lines. Per-crate:
  - `craft-docpath` 3 / 1,047; `transit-au-host` 6 / 2,167; `transit-audio-asio` 16 / 8,743; `transit-audio-backend` 4 / 1,483; `transit-audio-io` 26 / 6,348; `transit-audio-jack` 16 / 5,149; `transit-audio-wasapi` 15 / 6,242; `transit-clap-host` 40 / 10,650; `transit-dsp` 99 / 27,556; `transit-engine` 211 / 63,715; `transit-granular` 22 / 4,269; `transit-instrument-core` 11 / 1,763; `transit-macro-osc` 116 / 20,488; `transit-math` 29 / 8,635; `transit-midi` 11 / 2,367; `transit-midi-io` 15 / 3,348; `transit-mix` 165 / 47,442; `transit-modal-voice` 29 / 13,940; `transit-model` 84 / 60,565; `transit-modulator` 19 / 3,461; `transit-opus` 216 / 66,300; `transit-parametric-eq` 38 / 5,403; `transit-playback` 113 / 49,407; `transit-plugin-host` 16 / 4,381; `transit-random-sequencer` 30 / 7,561; `transit-resonator` 26 / 4,844; `transit-rt` 50 / 17,026; `transit-sampler-core` 27 / 6,133; `transit-test-support` 2 / 175; `transit-texture` 34 / 9,253; `transit-time` 7 / 1,400; `transit-vst3-host` 55 / 15,137. (files / newline-count lines; authoritative text-line split in TSV.)
- `rust/engine/vendor/transit/Readme.md` — 1 file, 383 lines.

### 3.3 Untracked generated files deleted

- `rust/engine/vendor/transit/logs/` — 6 git-ignored `*.log` files, 1,251 lines (historical test logs; not in git, no commit impact).
- Empty directory `rust/engine/vendor/transit/crates/` removed.

### 3.4 Lock files (regenerated by cargo, deletions only)

- `rust/engine/Cargo.lock`: 617 → 550 packages; **-706 lines, 0 added**.
- `apps/desktop/src-tauri/Cargo.lock`: 905 → 899 packages; **-57 lines, 0 added**.
- `cpal` remains in both locks at `0.16.0` with the same dependency list.

### 3.5 What was NOT touched

All product crates and their sources (`octavius-core`, `octavius-format`, `octavius-vcs`, `octavius-app`, `octavius-media`, `octavius-playback` incl. `audio_session.rs`/`audio_sink.rs`, `octavius-preview-cache`, `soundcraft-dsp`, `craft-media`, `craft-xml`, `craft-audio`, `rnnoise`, `octavius-audio-lab-core`, `octavius-captions`, `octavius-clipping`), `rust/export` (20 crates), all GStreamer/FFmpeg decode paths, AudioSession/AudioMixer logic, text rendering, transition/effect registries, preview cache/presentation, VCS/SQLite/persistence, caption alignment, masking/ORT, `verify/`, `connector/`, existing project files/user media, docs, `.gitignore`, `tools/`, `analysis-output/`.

---

## 4. Exact retention list (Part D)

### 4.1 cpal fork — relocated, byte-identical

- **From:** `rust/engine/vendor/transit/crates/cpal/`
- **To:** `rust/vendor/cpal/` (89 tracked files: 55 `.rs`, 15,198 Rust lines; includes `asio-sys/`, `examples/` incl. `wasapi_priority_observation.rs`, `build.rs`, `Cargo.toml`, `LICENSE`, docs).
- **Content verification:** sorted POSIX relative path + NUL + bytes + NUL, SHA-256 over all 89 files (portable across OSes; the CI gate in `scripts/ci/vendored-deps-gate.mjs` pins this value):
  - before (HEAD~1, old path): `68c8340e83662d78eb13e20f83eb152148dfc080f2de58a99a0f7ff5aa0d8108`
  - after (`rust/vendor/cpal`): `68c8340e83662d78eb13e20f83eb152148dfc080f2de58a99a0f7ff5aa0d8108`
  - `baseline/cpal_tree_digest_before.txt`, `cpal_tree_digest_after.txt`.
- Not upgraded, not rewritten; package name `cpal`, version `0.16.0`, features, dependencies, `asio-sys` optional dep, and WASAPI fork code unchanged. Git records 89 pure renames (0 content diff).
- Referenced through `[patch.crates-io]` in `rust/engine/Cargo.toml` (`../vendor/cpal`) and `apps/desktop/src-tauri/Cargo.toml` (`../../../rust/vendor/cpal`).
- **Remaining responsibilities:** cpal remains the native output-device boundary for `octavius-playback` (feature `audio-device`): `default_host()` → `default_output_device()` → `build_output_stream()` in `audio_session.rs` and `audio_sink.rs`. All playback and audio-device interfaces unchanged.

### 4.2 Transit attribution/licence records retained (not code)

- `rust/engine/vendor/transit/TRANSIT-ATTRIBUTION.md` (159 lines), `TRANSIT-NOTICE.md` (125), `TRANSIT-LICENSE-APACHE` (177), `TRANSIT-LICENSE-MIT` (21).
- Reason: `apps/editor-ui/tests/third-party-attribution-preservation.test.ts` requires `TRANSIT-ATTRIBUTION.md` to exist with `# Attribution` and compares its SHA-256 against `apps/editor-ui/tests/fixtures/naming/attribution-baseline.json` (hash `1343464ae5a68d91…`). Removing them would introduce a new test failure and delete licence records; editing the test/baseline was out of scope. Files are unchanged (git shows no modification).
- **Remaining responsibility:** legal/attribution record only; no build or runtime role.

---

## 5. Dependency graph before / after

| Graph | Before | After |
|---|---|---|
| `rust/engine` workspace members | 47 (15 product + 31 `transit-*` + `craft-docpath`) | **15 product crates** (`octavius-core`, `octavius-format`, `octavius-vcs`, `octavius-app`, `octavius-media`, `octavius-playback`, `octavius-preview-cache`, `soundcraft-dsp`, `craft-media`, `craft-xml`, `craft-audio`, `rnnoise`, `octavius-audio-lab-core`, `octavius-captions`, `octavius-clipping`) |
| `cargo tree --workspace` engine | 1,497 lines; 124 `transit-` mentions | **1,198 lines; 0 `transit` mentions** (`engine_tree_after.txt`) |
| `apps/desktop/src-tauri` workspace | 1 member; deps on `transit-audio-backend`, `transit-audio-wasapi` | 1 member; **no Transit deps** (`shell_metadata_after.json`) |
| `cargo tree --workspace` shell | 2,008 lines; 4 `transit-` mentions | **1,999 lines; 0 `transit` mentions** (`shell_tree_after.txt`) |
| `rust/export` workspace | 20 members; no Transit | unchanged (no after snapshot needed; nothing edited) |
| cpal resolution (shell, full metadata) | `rust/engine/vendor/transit/crates/cpal/Cargo.toml` | **`rust/vendor/cpal/Cargo.toml`** |
| cpal resolution (engine, `audio-device` enabled) | same old path | **`rust/vendor/cpal/Cargo.toml`** (confirmed by compile of `octavius-playback` tests) |
| `rust/engine/Cargo.lock` | 617 packages | 550 packages (-67) |
| `apps/desktop/src-tauri/Cargo.lock` | 905 packages | 899 packages (-6) |

Residual references (intentional, out of scope): `.gitignore:120` comment; `Readme.md:1031,1493`; `docs/20_SUBSYSTEM_SPECS/audio/{THIRD-PARTY-NOTICES,TRANSIT_INTEGRATION,AUDIO_INTEGRATION_PLAN}.md`; `tools/analyze_repo.py:81` classification prefix; `analysis-output/*` historical reports; retained `TRANSIT-ATTRIBUTION.md` text mentioning removed crates. No source, manifest, test, CI, or packaging reference to Transit crates remains.

---

## 6. Build and test results (before → after)

| Check | Before | After |
|---|---|---|
| `cargo metadata` engine | 47 members, resolves | **15 members, resolves** |
| `cargo metadata` shell | 1 member, resolves | **1 member, resolves** |
| `cargo tree` engine / shell | pass, transit present | **pass, no transit** |
| Tauri shell build (`cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`, `LIBCLANG_PATH` override) | exit 0 (14m 56s; 60 warning lines; 6 shell lib warnings) | **exit 0 (13m 11s; 60 warning lines; 6 shell lib warnings)** — `shell_build_after.log` |
| Editor typecheck | exit 0 | **exit 0** — `editor_typecheck_after.txt` |
| Editor tests | exit 1; 4144 tests / 54 suites / 4115 pass / 29 fail | **exit 1; 4144 tests / 54 suites / 4115 pass / 29 fail — identical 29 failing test names** (rerun `editor_test_after_rerun.txt`). First after-run (`editor_test_after.txt`) showed runner flakiness: 4140/4111 with the same 29 distinct names plus one duplicated TAP line from interleaved parallel output; the clean rerun matched baseline exactly. |
| Playback tests, audio-focused subset (`--lib audio -- --test-threads=4`) | 94 of 253 tests match filter; the 4 audio failures below are a subset of the 10 baseline failures | **94 run: 89 passed, 4 failed, 1 ignored, 159 filtered out (535.63 s)** — failing names exactly the same 4 audio tests: `every_sample_format_receives_identical_f32_math`, `batch_2b_stage_b_streaming_benchmark`, `deterministic_batch_7_preview_and_export_acceptance`, `stage_e_seek_to_destination_matches_continuous_playback_across_chains` (`engine_playback_test_after_audio.log`) |
| Playback tests, full 253-test suite after change | 253: 242 pass / 10 fail / 1 ignored (626.72 s) | **Could not complete on this host after the change** — see limitation below. No assertion changed vs baseline: failures seen before the host OOM were the same pre-existing failures. |
| Audio-device smoke test | exit 0, identical output | **exit 0, identical output** |

### Environment limitation on the full post-change playback suite

Three attempts to rerun the complete 253-test `octavius-playback` suite after the change all hit **host memory exhaustion** on this 8 GB machine (free physical memory observed 1.3–2.0 GB; `.cargo/config.toml` already documents this box's memory ceiling):

1. 8 test threads (default), concurrent with the editor suite: aborted with `memory allocation of 8294400 bytes failed`, exit code `0xc0000409` (`STATUS_STACK_BUFFER_OVERRUN`) after 265 of 278 test result lines; failing tests observed were the same pre-existing ones.
2. 8 test threads alone: same abort near the end of the run.
3. 4 test threads (`RUST_TEST_THREADS=4`) alone: same abort earlier (186 test lines).
4. 1 test thread: stopped manually — the suite's long real-time audio tests made serial execution impractical.

The audio-focused subset (94 tests, including every `audio_session`/`audio_export`/`audio_chain` test that exercises cpal and playback) completed cleanly with the same 4 pre-existing failures. The abort was an allocator failure in the test process, not a test assertion or product panic. Full-suite parity after the change is therefore **unverified on this host**; it should be rerun on a host with more free memory (or with `--skip` for the heavy preview/render modules).

---

## 7. Runtime verification results

**Windows audio-device initialization smoke test** (standalone temp harness at `%TEMP%\octavius-audio-smoke`, not part of the repo; uses the same cpal entry points as `octavius-playback`: `default_host()` → `default_output_device()` → `default_output_config()` → `build_output_stream()` → `play()` → drop; outputs silence; 100 ms).

Before relocation (cpal at `rust/engine/vendor/transit/crates/cpal`), `audio_device_smoke_before.log`:

```
default_host=Wasapi
available_hosts=[Wasapi]
default_output_device=Ok("Speakers (Realtek(R) Audio)")
default_output_config=SupportedStreamConfig { channels: 2, sample_rate: SampleRate(48000), buffer_size: Range { min: 0, max: 4294967295 }, sample_format: F32 }
build_output_stream=OK
play=OK
stream_dropped=OK
smoke before exit=0
```

After relocation (cpal at `rust/vendor/cpal`, loaded via the same `[patch.crates-io]` mechanism), `audio_device_smoke_after.log`: **byte-for-byte identical output, exit 0**.

This confirms on real hardware: WASAPI host selected, default output device enumerated with the same name, default config 48 kHz stereo F32, output stream built, started and dropped without error. It does **not** exercise the full Octavius editor UI, `AudioSession` mixing, or long-running playback; no claim beyond this smoke test is made.

---

## 8. Remaining risks and unverified items

1. **Full playback suite after change unverified on this host** (host OOM; see section 6). Relevant audio subset matches baseline; shell builds; smoke matches.
2. **Environment default `LIBCLANG_PATH` is broken** (points to a deleted temp directory), so `whisper-rs-sys` fails in a plain shell. All shell builds used the Python `clang\native` override. This is pre-existing and unrelated to this batch.
3. **Relocation mechanics:** `rust/vendor/cpal` works through `[patch.crates-io]` in both workspaces (verified). A *direct* path dependency on `rust/vendor/cpal` from an external standalone package hits the tracked empty root `Cargo.toml` (repo root has an empty tracked `Cargo.toml`; cargo's upward workspace search fails with "manifest is missing either a `[package]` or a `[workspace]`"). The repo's own builds use the patch tables and are unaffected; the pre-move location had an equivalent constraint (inside the engine workspace tree). No repo file was changed for this.
4. **Attribution records retained:** the attribution test and its baseline JSON still pin `rust/engine/vendor/transit/TRANSIT-ATTRIBUTION.md`. If a later batch deletes it, it must also update `third-party-attribution-preservation.test.ts`, `attribution-baseline.json`, and `docs/20_SUBSYSTEM_SPECS/audio/THIRD-PARTY-NOTICES.md` together (reviewed change).
5. **Stale documentation references** to removed crates remain in `docs/20_SUBSYSTEM_SPECS/audio/*`, `Readme.md`, `.gitignore` comment, `tools/analyze_repo.py`, `analysis-output/*`, and `docs/architecture-replacement-audit/*`. Documentation was deliberately not edited in this batch.
6. **Lock regeneration network use:** `cargo metadata` resolved the full cross-platform graph and downloaded some non-Windows target crates; lock diffs are deletions only (0 added lines).
7. **Not run:** `cargo check-engine` / `cargo test-engine` for all 47→15 workspace members (full engine workspace compile/test was not a working gate in this environment and transit crates are removed); `rust/export` build/tests (untouched); clippy/fmt; `verify/` tooling; packaging/MSI build. Shell build + playback audio tests + editor typecheck/tests + smoke were the verification set.
8. **No product behaviour was intentionally changed**, but per Part B the batch does not claim a proven "zero behaviour change"; evidence is static reference analysis + the checks above.

---

## 9. Commit ID and working-tree status

- **Commit:** `0ce17d349fd7cfddb7dd56130178859d8ad7d155`
  `chore(engine): remove unused vendored Transit DAW, retain cpal fork`
  Branch `rename/catalogue-rebrand`; 1,645 files changed in commit stat (1,552 deletions + 89 renames + 4 modified: 2 manifests, 2 locks; 8 inserted lines are manifest comment replacements).
- **Working tree:** no modified/staged tracked files remaining. Untracked only:
  - `docs/architecture-replacement-audit/` (this report + baseline evidence + earlier audit reports)
  - `docs/quality-audit/` (pre-existing, not created in this batch)
  - `packaging/output.msi` (pre-existing)
- **Not pushed.** Next batch not started, per instruction; awaiting architectural review.

### Baseline artifact index (`docs/architecture-replacement-audit/baseline/`)

`engine_metadata_before.json`, `export_metadata_before.json`, `shell_metadata_before.json`, `engine_tree_before.txt`, `export_tree_before.txt`, `shell_tree_before.txt`, `editor_typecheck_before.txt`, `editor_test_before.txt`, `shell_build_before.log`, `shell_build_before_retry.log`, `engine_playback_test_before.log`, `audio_device_smoke_before.log`, `cpal_tree_digest_before.txt`, `cpal_tree_digest_after.txt`, `engine_metadata_after.json`, `shell_metadata_after.json`, `engine_tree_after.txt`, `shell_tree_after.txt`, `editor_typecheck_after.txt`, `editor_test_after.txt`, `editor_test_after_rerun.txt`, `shell_build_after.log`, `engine_playback_test_after_audio.log`, `engine_playback_test_after_full_attempts.md`, `engine_playback_test_after_serial_partial.log`, `audio_device_smoke_after.log`, `transit_removal_accounting.tsv`.
